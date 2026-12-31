//! All games in memory. No sockets here: players are connection ids with a queue of outgoing messages.
//! The server is authoritative: it stamps every action with the room's clock, applies it, and tells everybody.
//! A seat (slot) is a player's place from the lobby to the finale; slot 0 is the host. Which era a slot works in is drawn at the start.
use axum::extract::ws::Utf8Bytes;
use cutaway_sim::{Action, Chapter, Era, Game, Stamped, wire::*};
use serde::Serialize;
use std::{collections::HashMap, panic::{AssertUnwindSafe, catch_unwind}, time::{Duration, Instant}};
use tokio::sync::mpsc;

pub type Conn = u64;
pub type Out = mpsc::Sender<Utf8Bytes>;
const CHECK: Duration = Duration::from_secs(5);

pub struct Rooms { map: HashMap<String, Room>, /// where each seated connection plays
    seated: HashMap<Conn, String>, max: usize, keep_empty: Duration }
struct Room { key: String, game: Game, /// game clock in ms; stands still while nobody is connected
    ms: f64, seen: Instant, began: bool, seats: Vec<Place>, empty: Instant, check: Instant,
    /// The host's era, when a saved game goes on.
    keep_era: Option<Era>, countdown: Option<Instant>, shown: Option<u8>,
    /// Restored after a restart: players coming back tell which era they had.
    rebuilt: bool }
struct Place { player: Option<Player>, /// stays after a player drops out of a running game
    name: Option<String>, ready: bool, era: Era }
impl Default for Place { fn default() -> Self { Self { player: None, name: None, ready: false, era: Era::Curator } } }
struct Player { conn: Conn, out: Out }

/// A player whose queue is full is not reading any more: closing the queue ends their connection.
fn send(p: &mut Option<Player>, m: Utf8Bytes) { if p.as_ref().is_some_and(|x| x.out.try_send(m).is_err()) { *p = None; } }
pub fn json(m: &ToPlayer) -> Utf8Bytes { serde_json::to_string(m).unwrap_or_default().into() }
fn random() -> u64 { getrandom::u64().expect("the system has random numbers") }

impl Room {
    fn new(key: String, game: Game, began: bool, keep_era: Option<Era>) -> Self {
        let now = Instant::now();
        let seats = (0..game.case.seats()).map(|_| Place::default()).collect();
        Self { key, ms: game.now as f64, game, seen: now, began, seats, empty: now, check: now, keep_era, countdown: None, shown: None, rebuilt: false }
    }
    fn present(&self) -> Vec<bool> { self.seats.iter().map(|p| p.player.is_some()).collect() }
    fn occupied(&self) -> bool { self.seats.iter().any(|p| p.player.is_some()) }
    fn stamp(&mut self) -> u64 {
        let now = Instant::now();
        if self.began && self.occupied() { self.ms += (now - self.seen).as_secs_f64() * 1000.0; }
        self.seen = now;
        self.ms as u64 + 1
    }
    /// Err: the rules choked on this game, which only a tampered one can do.
    fn apply(&mut self, era: Era, action: Action, by: Option<u8>) -> Result<(), Deny> {
        let s = Stamped { t: self.stamp(), era, action };
        let game = &mut self.game;
        catch_unwind(AssertUnwindSafe(|| { game.apply(&s); })).map_err(|_| Deny::BadGame)?;
        self.tell(&ToPlayer::Applied(s, by));
        Ok(())
    }
    fn tell(&mut self, m: &ToPlayer) { let m = json(m); for p in &mut self.seats { send(&mut p.player, m.clone()); } }
    fn say(&mut self, slot: usize, m: &ToPlayer) { send(&mut self.seats[slot].player, json(m)); }
    fn snapshot(&mut self, slot: usize) { let m = ToPlayer::Snapshot { game: Box::new(self.game.clone()), your_era: self.seats[slot].era }; self.say(slot, &m); }
    /// Who is here, for everybody. In the lobby any company counts as a partner; in the game it takes somebody in the other era.
    fn partners(&mut self) {
        for i in 0..self.seats.len() {
            let there = self.seats.iter().enumerate().any(|(j, p)| j != i && p.player.is_some() && (!self.began || p.era != self.seats[i].era));
            self.say(i, &ToPlayer::Partner(there));
        }
        if !self.began { return; }
        let crew = self.seats.iter().enumerate().filter_map(|(i, p)| Some(Mate { slot: i as u8, name: p.name.clone()?, era: p.era, here: p.player.is_some() })).collect();
        self.tell(&ToPlayer::Crew(crew));
    }
    fn left(&self) -> Option<u8> {
        self.countdown.map(|at| at.saturating_duration_since(Instant::now()).as_secs_f32().ceil().clamp(1.0, READY_SECS as f32) as u8)
    }
    fn lobby(&self, code: &str, slot: usize) -> Lobby {
        Lobby { code: code.into(), case: self.game.case, mode: self.game.mode, you: slot as u8, host: slot == 0, names: self.seats.iter().map(|p| p.name.clone()).collect(), ready: self.seats.iter().map(|p| p.ready).collect(),
            seed: self.game.seed, relaxed: self.game.relaxed, countdown: self.left(), continued: self.keep_era.is_some() }
    }
    fn tell_lobby(&mut self, code: &str) {
        if self.began { return; }
        for i in 0..self.seats.len() { let m = ToPlayer::Lobby(self.lobby(code, i)); self.say(i, &m); }
        self.shown = self.left();
    }
    /// The countdown runs while the host and enough others are here and all of them are ready.
    fn arm(&mut self) {
        let here = || self.seats.iter().filter(|p| p.player.is_some());
        if self.seats[0].player.is_some() && here().count() >= self.game.case.case().players[0] as usize && here().all(|p| p.ready) {
            if self.countdown.is_none() { self.countdown = Some(Instant::now() + Duration::from_secs(READY_SECS as u64)); }
        } else { self.countdown = None; self.shown = None; }
    }
    fn unready(&mut self) { for p in &mut self.seats { p.ready = false; } }
    /// The host works in `host`, and the others alternate: whoever is here first, then the free seats.
    fn draw_eras(&mut self, host: Era) {
        let mut order: Vec<usize> = (1..self.seats.len()).collect();
        order.sort_by_key(|i| self.seats[*i].player.is_none());
        self.seats[0].era = host;
        for (n, i) in order.into_iter().enumerate() { self.seats[i].era = if n % 2 == 0 { host.other() } else { host }; }
    }
    fn seat(&self, code: &str, slot: usize) -> Seat {
        let era = if self.began { self.seats[slot].era } else { self.keep_era.unwrap_or(Era::Curator) };
        Seat { code: code.into(), key: self.key.clone(), era, owner: slot == 0, began: self.began, slot: slot as u8 }
    }
    /// Everybody gets their seat and the whole game: at the start, and for another shift.
    fn deal(&mut self, code: &str) {
        for i in 0..self.seats.len() { let seat = ToPlayer::Seat(self.seat(code, i)); self.say(i, &seat); self.snapshot(i); }
        self.partners();
    }
    fn slot_of(&self, conn: Conn) -> Option<usize> { self.seats.iter().position(|p| p.player.as_ref().is_some_and(|p| p.conn == conn)) }
    /// The seat for somebody who only has the code. In a running game: the era with fewer people, and rather a new seat than that of
    /// a player who may come back. The host's seat is kept for them while everybody is in the lobby.
    fn free(&self) -> Option<usize> {
        let free = (0..self.seats.len()).filter(|i| self.seats[*i].player.is_none());
        if !self.began { return free.filter(|i| *i > 0).min(); }
        let crowd = |e: Era| self.seats.iter().filter(|p| p.player.is_some() && p.era == e).count();
        free.min_by_key(|i| { let p = &self.seats[*i]; (crowd(p.era), *i == 0, p.name.is_some(), *i) })
    }
}

/// Games come from players' machines, so they may be nonsense: make sure one survives the basics.
fn plausible(g: &Game) -> bool {
    g.now < 1 << 50 && catch_unwind(AssertUnwindSafe(|| { let mut g = g.clone(); g.apply(&Stamped { t: g.now + 1, era: Era::Curator, action: Action::Tick }); serde_json::to_vec(&g).map_or(usize::MAX, |v| v.len()) })).is_ok_and(|n| n < MAX_MESSAGE / 2)
}

impl Rooms {
    pub fn new(max: usize, keep_empty: Duration) -> Self { Self { map: HashMap::new(), seated: HashMap::new(), max, keep_empty } }
    pub fn is_seated(&self, conn: Conn) -> bool { self.seated.contains_key(&conn) }

    fn sit(&mut self, code: &str, slot: usize, name: String, conn: Conn, out: Out) {
        let Some(r) = self.map.get_mut(code) else { return };
        r.stamp(); // while still empty, so that the time nobody was there does not count
        let p = &mut r.seats[slot];
        if let Some(old) = p.player.replace(Player { conn, out }) { self.seated.remove(&old.conn); }
        self.seated.insert(conn, code.into());
        p.name = Some(clean_name(&name));
        p.ready = false;
        r.arm();
        let seat = ToPlayer::Seat(r.seat(code, slot));
        r.say(slot, &seat);
        if r.began { r.snapshot(slot); } else { r.tell_lobby(code); }
        r.partners();
    }
    pub fn create(&mut self, game: Game, name: String, era: Option<Era>, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        if self.map.len() >= self.max { return Err(Deny::ServerFull); }
        if !game.unlocked() { return Err(Deny::Locked); }
        if !plausible(&game) { return Err(Deny::BadGame); }
        let code = loop { let c = code_from(random()); if !self.map.contains_key(&c) { break c; } };
        self.map.insert(code.clone(), Room::new(format!("{:016x}{:016x}", random(), random()), game, false, era));
        self.sit(&code, 0, name, conn, out);
        Ok(())
    }
    pub fn join(&mut self, code: &str, name: String, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        let r = self.map.get(code).ok_or(Deny::NoSuchRoom)?;
        let slot = r.free().ok_or(Deny::Full)?;
        self.sit(code, slot, name, conn, out);
        Ok(())
    }
    pub fn rejoin(&mut self, s: Seat, game: Option<Game>, name: String, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        match self.map.get(&s.code) {
            Some(r) if r.key != s.key => return Err(Deny::NoSuchRoom),
            // With the room's key you get your own seat back even if the old connection still looks alive.
            Some(_) => {}
            None => {
                let game = game.ok_or(Deny::NoSuchRoom)?;
                if self.map.len() >= self.max { return Err(Deny::ServerFull); }
                if !game.unlocked() { return Err(Deny::Locked); }
                if parse_code(&s.code).as_ref() != Some(&s.code) || s.key.len() != 32 || !plausible(&game) { return Err(Deny::BadGame); }
                let mut r = Room::new(s.key, game, s.began, None);
                // The others usually alternate; whoever comes back corrects their own seat below.
                r.draw_eras(if s.slot % 2 == 0 { s.era } else { s.era.other() });
                r.rebuilt = true;
                self.map.insert(s.code.clone(), r);
            }
        }
        let Some(r) = self.map.get_mut(&s.code) else { return Err(Deny::NoSuchRoom) };
        let slot = (s.slot as usize).min(r.seats.len() - 1);
        if r.rebuilt && s.began { r.seats[slot].era = s.era; }
        self.sit(&s.code, slot, name, conn, out);
        Ok(())
    }
    fn start(&mut self, code: &str) -> Result<(), Deny> {
        let Some(r) = self.map.get_mut(code) else { return Ok(()) };
        if r.began { return Ok(()); }
        r.stamp();
        r.began = true;
        r.countdown = None;
        let host = r.keep_era.unwrap_or_else(|| if random() % 2 == 0 { Era::Curator } else { Era::Archivist });
        r.draw_eras(host);
        r.unready();
        r.deal(code);
        Ok(())
    }
    /// Everything a seated player can do.
    pub fn act(&mut self, conn: Conn, m: ToServer) -> Result<(), Deny> {
        let Some(code) = self.seated.get(&conn).cloned() else { return Ok(()) };
        let Some(r) = self.map.get_mut(&code) else { return Ok(()) };
        let Some(slot) = r.slot_of(conn) else { return Ok(()) };
        let era = r.seats[slot].era;
        let done = match m {
            ToServer::Begin if !r.began && slot == 0 => { let _ = r; return self.start(&code); }
            ToServer::Ready(v) if !r.began => { r.seats[slot].ready = v; r.arm(); r.tell_lobby(&code); Ok(()) }
            ToServer::Setup { seed, relaxed, case, mode } if !r.began && slot == 0 && r.keep_era.is_none() => {
                let mut game = Game::new(seed);
                (game.relaxed, game.sync_secs, game.case, game.mode) = (relaxed, r.game.sync_secs, case, mode);
                if !game.unlocked() || r.seats.iter().skip(case.seats()).any(|p| p.player.is_some()) { return Ok(()); }
                if !plausible(&game) { return Err(Deny::BadGame); }
                r.game = game;
                r.seats.resize_with(case.seats(), Place::default);
                r.unready();
                r.arm();
                r.tell_lobby(&code);
                Ok(())
            }
            ToServer::Intent(a) if r.began => match sanitize(a) { Some(a) => r.apply(era, a, Some(slot as u8)), None => Ok(()) },
            ToServer::Resync if r.began => { r.snapshot(slot); Ok(()) }
            ToServer::Again { game, era: want } if r.game.chapter == Chapter::Victory => {
                if game.case != r.game.case || !game.unlocked() || !plausible(&game) || game.chapter == Chapter::Victory { return Err(Deny::BadGame); }
                (r.ms, r.game) = (game.now as f64, *game);
                if want != era { for p in &mut r.seats { p.era = p.era.other(); } }
                r.rebuilt = false;
                r.deal(&code);
                Ok(())
            }
            _ => Ok(()),
        };
        if done.is_err() { self.close(&code); }
        done
    }
    fn close(&mut self, code: &str) {
        let Some(mut r) = self.map.remove(code) else { return };
        r.tell(&ToPlayer::Denied(Deny::BadGame));
        for p in r.seats.into_iter().filter_map(|p| p.player) { self.seated.remove(&p.conn); }
    }
    pub fn leave(&mut self, conn: Conn) {
        let Some(code) = self.seated.remove(&conn) else { return };
        let Some(r) = self.map.get_mut(&code) else { return };
        r.stamp();
        if let Some(slot) = r.slot_of(conn) {
            r.seats[slot].player = None;
            r.empty = Instant::now();
            if !r.began { r.seats[slot] = Place::default(); r.arm(); r.tell_lobby(&code); }
            r.partners();
        }
    }
    /// About five times a second: run the clocks, compare notes, forget abandoned rooms.
    pub fn tick(&mut self) {
        let mut broken = vec![];
        let mut starting = vec![];
        for (code, r) in &mut self.map {
            if !r.began {
                if r.countdown.is_some_and(|at| Instant::now() >= at) { starting.push(code.clone()); }
                else if r.left() != r.shown { r.tell_lobby(code); }
                continue;
            }
            if !r.occupied() { continue; }
            let before = r.present();
            if r.apply(Era::Curator, Action::Tick, None).is_err() { broken.push(code.clone()); continue; }
            if r.check.elapsed() > CHECK { r.check = Instant::now(); let h = fingerprint(&r.game); r.tell(&ToPlayer::Check(h)); }
            if before != r.present() { r.empty = Instant::now(); r.partners(); }
        }
        for c in starting { let _ = self.start(&c); }
        for c in broken { self.close(&c); }
        let keep = self.keep_empty;
        self.map.retain(|_, r| r.occupied() || r.empty.elapsed() < keep);
    }

    /// Public picture of the server. Join codes and room keys stay out: they would let a stranger sit down.
    pub fn live(&self, online: usize, uptime: Duration, max_rooms: usize, max_players: usize) -> Live {
        let mut rooms: Vec<LiveRoom> = self.map.values().map(Room::live).collect();
        rooms.sort_by(|a, b| status_rank(a.status).cmp(&status_rank(b.status)).then(b.clock_ms.cmp(&a.clock_ms)).then(a.id.cmp(&b.id)));
        let mut players = Vec::new();
        for room in &rooms {
            for seat in &room.seats {
                if seat.present { players.push(LivePlayer { room: room.id.clone(), era: seat.era, year: seat.year, role: seat.role, owner: seat.owner, status: room.status }); }
            }
        }
        let seated = players.len();
        let mut chapters = [0; 4];
        let (mut playing, mut lobby, mut waiting, mut finished, mut honks, mut longest) = (0, 0, 0, 0, 0u32, 0u64);
        for r in &rooms {
            match r.status {
                "playing" => playing += 1,
                "lobby" => lobby += 1,
                "finished" => finished += 1,
                _ => waiting += 1,
            }
            chapters[r.progress.min(3)] += 1;
            honks = honks.saturating_add(r.honks);
            longest = longest.max(r.clock_ms);
        }
        Live {
            uptime_secs: uptime.as_secs(),
            online,
            seated,
            connecting: online.saturating_sub(seated),
            rooms_open: rooms.len(),
            playing, lobby, waiting, finished,
            max_rooms, max_players,
            chapters: LiveChapters { study: chapters[0], clocktower: chapters[1], observatory: chapters[2], victory: chapters[3] },
            honks, longest_ms: longest,
            rooms, players,
        }
    }
}

fn status_rank(s: &str) -> u8 { match s { "playing" => 0, "lobby" => 1, "finished" => 2, _ => 3 } }
fn chapter_name(c: Chapter) -> &'static str { match c { Chapter::Study => "The Study", Chapter::Clocktower => "The Clocktower", Chapter::Observatory => "The Observatory", Chapter::Victory => "Finished" } }

impl Room {
    fn clock_ms(&self) -> u64 {
        let mut ms = self.ms;
        if self.began && self.occupied() { ms += self.seen.elapsed().as_secs_f64() * 1000.0; }
        ms as u64
    }
    fn status(&self) -> &'static str {
        if !self.occupied() { "waiting" }
        else if !self.began { "lobby" }
        else if self.game.chapter == Chapter::Victory { "finished" }
        else { "playing" }
    }
    fn live(&self) -> LiveRoom {
        let g = &self.game;
        let seats = self.seats.iter().enumerate().map(|(i, p)| {
            let (owner, present) = (i == 0, p.player.is_some());
            if self.began { LiveSeat { era: era_name(p.era), year: p.era.year(), role: p.era.title(), owner, present } }
            else { LiveSeat { era: if owner { "Host" } else { "Guest" }, year: "", role: if present { "Waiting" } else { "Empty" }, owner, present } }
        }).collect();
        LiveRoom {
            id: self.key.chars().take(4).collect::<String>().to_uppercase(),
            case: g.case.case().name,
            status: self.status(),
            chapter: chapter_name(g.chapter),
            progress: g.progress(),
            clock_ms: self.clock_ms(),
            began: self.began,
            relaxed: g.relaxed,
            honks: g.goose_honks,
            notes: g.journal[0].len() + g.journal[1].len(),
            items: g.inv[0].len() + g.inv[1].len(),
            owner: if self.began { era_name(self.seats[0].era) } else { "Host" },
            seats,
        }
    }
}
fn era_name(era: Era) -> &'static str { match era { Era::Curator => "Curator", Era::Archivist => "Archivist" } }

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub uptime_secs: u64,
    pub online: usize,
    pub seated: usize,
    pub connecting: usize,
    pub rooms_open: usize,
    pub playing: usize,
    pub lobby: usize,
    pub waiting: usize,
    pub finished: usize,
    pub max_rooms: usize,
    pub max_players: usize,
    pub chapters: LiveChapters,
    pub honks: u32,
    pub longest_ms: u64,
    pub rooms: Vec<LiveRoom>,
    pub players: Vec<LivePlayer>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveChapters { pub study: usize, pub clocktower: usize, pub observatory: usize, pub victory: usize }
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRoom {
    pub id: String,
    pub case: &'static str,
    pub status: &'static str,
    pub chapter: &'static str,
    pub progress: usize,
    pub clock_ms: u64,
    pub began: bool,
    pub relaxed: bool,
    pub honks: u32,
    pub notes: usize,
    pub items: usize,
    pub owner: &'static str,
    pub seats: Vec<LiveSeat>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSeat { pub era: &'static str, pub year: &'static str, pub role: &'static str, pub owner: bool, pub present: bool }
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayer { pub room: String, pub era: &'static str, pub year: &'static str, pub role: &'static str, pub owner: bool, pub status: &'static str }
