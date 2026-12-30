//! All games in memory. No sockets here: players are connection ids with a queue of outgoing messages.
//! The server is authoritative: it stamps every action with the room's clock, applies it, and tells both players.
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
    ms: f64, seen: Instant, began: bool, owner: Era, seats: [Option<Player>; 2], empty: Instant, check: Instant,
    names: [Option<String>; 2], ready: [bool; 2], keep_era: Option<Era>, countdown: Option<Instant>, shown: Option<u8> }
struct Player { conn: Conn, out: Out }

/// A player whose queue is full is not reading any more: closing the queue ends their connection.
fn send(p: &mut Option<Player>, m: Utf8Bytes) { if p.as_ref().is_some_and(|x| x.out.try_send(m).is_err()) { *p = None; } }
pub fn json(m: &ToPlayer) -> Utf8Bytes { serde_json::to_string(m).unwrap_or_default().into() }
fn random() -> u64 { getrandom::u64().expect("the system has random numbers") }

impl Room {
    fn new(key: String, game: Game, began: bool, owner: Era, keep_era: Option<Era>) -> Self {
        let now = Instant::now();
        Self { key, ms: game.now as f64, game, seen: now, began, owner, seats: [None, None], empty: now, check: now, names: [None, None], ready: [false, false], keep_era, countdown: None, shown: None }
    }
    fn occupied(&self) -> bool { self.seats.iter().any(Option::is_some) }
    fn stamp(&mut self) -> u64 {
        let now = Instant::now();
        if self.began && self.occupied() { self.ms += (now - self.seen).as_secs_f64() * 1000.0; }
        self.seen = now;
        self.ms as u64 + 1
    }
    /// Err: the rules choked on this game, which only a tampered one can do.
    fn apply(&mut self, era: Era, action: Action) -> Result<(), Deny> {
        let s = Stamped { t: self.stamp(), era, action };
        let game = &mut self.game;
        catch_unwind(AssertUnwindSafe(|| { game.apply(&s); })).map_err(|_| Deny::BadGame)?;
        self.tell(&ToPlayer::Applied(s));
        Ok(())
    }
    fn tell(&mut self, m: &ToPlayer) { let m = json(m); for p in &mut self.seats { send(p, m.clone()); } }
    fn snapshot(&mut self, era: Era) { let m = json(&ToPlayer::Snapshot { game: Box::new(self.game.clone()), your_era: era }); send(&mut self.seats[era.idx()], m); }
    fn partners(&mut self) { for e in [Era::Curator, Era::Archivist] { let there = self.seats[e.other().idx()].is_some(); send(&mut self.seats[e.idx()], json(&ToPlayer::Partner(there))); } }
    fn lobby_partners(&mut self) { for i in 0..2 { let there = self.seats[1 - i].is_some(); send(&mut self.seats[i], json(&ToPlayer::Partner(there))); } }
    fn left(&self) -> Option<u8> {
        self.countdown.map(|at| at.saturating_duration_since(Instant::now()).as_secs_f32().ceil().clamp(1.0, READY_SECS as f32) as u8)
    }
    fn lobby(&self, code: &str, slot: usize) -> Lobby {
        Lobby { code: code.into(), you: slot as u8, host: slot == 0, names: self.names.clone(), ready: self.ready, seed: self.game.seed, relaxed: self.game.relaxed, countdown: self.left(), continued: self.keep_era.is_some() }
    }
    fn tell_lobby(&mut self, code: &str) {
        if self.began { return; }
        for i in 0..2 { let m = json(&ToPlayer::Lobby(self.lobby(code, i))); send(&mut self.seats[i], m); }
        self.shown = self.left();
    }
    fn arm(&mut self) {
        let both = self.seats.iter().all(Option::is_some) && self.ready == [true, true];
        if both { if self.countdown.is_none() { self.countdown = Some(Instant::now() + Duration::from_secs(READY_SECS as u64)); } }
        else { self.countdown = None; self.shown = None; }
    }
    fn seat(&self, code: &str, slot: usize) -> Seat {
        let era = if self.began { if slot == Era::Curator.idx() { Era::Curator } else { Era::Archivist } } else { Era::Curator };
        Seat { code: code.into(), key: self.key.clone(), era: if self.began { era } else { self.keep_era.unwrap_or(Era::Curator) }, owner: if self.began { self.owner == era } else { slot == 0 }, began: self.began, slot: slot as u8 }
    }
    fn slot_of(&self, conn: Conn) -> Option<usize> { self.seats.iter().position(|p| p.as_ref().is_some_and(|p| p.conn == conn)) }
    fn era_of(&self, conn: Conn) -> Option<Era> { self.began.then(|| [Era::Curator, Era::Archivist].into_iter().find(|e| self.seats[e.idx()].as_ref().is_some_and(|p| p.conn == conn))).flatten() }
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
        if let Some(old) = r.seats[slot].replace(Player { conn, out }) { self.seated.remove(&old.conn); }
        self.seated.insert(conn, code.into());
        r.names[slot] = Some(clean_name(&name));
        r.ready[slot] = false;
        r.arm();
        let seat = json(&ToPlayer::Seat(r.seat(code, slot)));
        send(&mut r.seats[slot], seat);
        if r.began { r.snapshot(if slot == 0 { Era::Curator } else { Era::Archivist }); r.partners(); }
        else { r.tell_lobby(code); r.lobby_partners(); }
    }
    pub fn create(&mut self, game: Game, name: String, era: Option<Era>, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        if self.map.len() >= self.max { return Err(Deny::ServerFull); }
        if !plausible(&game) { return Err(Deny::BadGame); }
        let code = loop { let c = code_from(random()); if !self.map.contains_key(&c) { break c; } };
        self.map.insert(code.clone(), Room::new(format!("{:016x}{:016x}", random(), random()), game, false, era.unwrap_or(Era::Curator), era));
        self.sit(&code, 0, name, conn, out);
        Ok(())
    }
    pub fn join(&mut self, code: &str, name: String, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        let r = self.map.get(code).ok_or(Deny::NoSuchRoom)?;
        let slot = if !r.began {
            if r.seats[1].is_none() { 1 } else { return Err(Deny::Full) }
        } else {
            // The owner's seat is kept for them while they are in the lobby.
            let free = |e: Era| r.seats[e.idx()].is_none();
            if free(r.owner.other()) { r.owner.other().idx() } else if free(r.owner) { r.owner.idx() } else { return Err(Deny::Full) }
        };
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
                if parse_code(&s.code).as_ref() != Some(&s.code) || s.key.len() != 32 || !plausible(&game) { return Err(Deny::BadGame); }
                self.map.insert(s.code.clone(), Room::new(s.key, game, s.began, if s.owner { s.era } else { s.era.other() }, s.began.then_some(if s.owner { s.era } else { s.era.other() })));
            }
        }
        let slot = if s.began { s.era.idx() } else { s.slot.min(1) as usize };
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
        let guest = host.other();
        let host_p = r.seats[0].take();
        let guest_p = r.seats[1].take();
        r.seats[host.idx()] = host_p;
        r.seats[guest.idx()] = guest_p;
        r.owner = host;
        r.names = [None, None];
        r.ready = [false, false];
        for e in [Era::Curator, Era::Archivist] {
            let seat = json(&ToPlayer::Seat(r.seat(code, e.idx())));
            send(&mut r.seats[e.idx()], seat);
            r.snapshot(e);
        }
        r.partners();
        Ok(())
    }
    /// Everything a seated player can do.
    pub fn act(&mut self, conn: Conn, m: ToServer) -> Result<(), Deny> {
        let Some(code) = self.seated.get(&conn).cloned() else { return Ok(()) };
        let Some(r) = self.map.get_mut(&code) else { return Ok(()) };
        let Some(slot) = r.slot_of(conn) else { return Ok(()) };
        let era = r.era_of(conn);
        let done = match m {
            ToServer::Begin if !r.began && slot == 0 => { let _ = r; return self.start(&code); }
            ToServer::Ready(v) if !r.began => { r.ready[slot] = v; r.arm(); r.tell_lobby(&code); Ok(()) }
            ToServer::Setup { seed, relaxed } if !r.began && slot == 0 && r.keep_era.is_none() => {
                let sync = r.game.sync_secs;
                let mut game = Game::new(seed);
                game.relaxed = relaxed;
                game.sync_secs = sync;
                if !plausible(&game) { return Err(Deny::BadGame); }
                r.game = game;
                r.ready = [false, false];
                r.arm();
                r.tell_lobby(&code);
                Ok(())
            }
            ToServer::Intent(a) if r.began => match (era, sanitize(a)) { (Some(era), Some(a)) => r.apply(era, a), _ => Ok(()) },
            ToServer::Resync if r.began => { if let Some(era) = era { r.snapshot(era); } Ok(()) }
            ToServer::Again { game, era: want } if r.game.chapter == Chapter::Victory => {
                let Some(era) = era else { return Ok(()) };
                if !plausible(&game) || game.chapter == Chapter::Victory { return Err(Deny::BadGame); }
                (r.ms, r.game) = (game.now as f64, *game);
                if want != era { r.seats.swap(0, 1); r.owner = r.owner.other(); }
                for e in [Era::Curator, Era::Archivist] { let seat = json(&ToPlayer::Seat(r.seat(&code, e.idx()))); send(&mut r.seats[e.idx()], seat); r.snapshot(e); }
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
        for p in r.seats.into_iter().flatten() { self.seated.remove(&p.conn); }
    }
    pub fn leave(&mut self, conn: Conn) {
        let Some(code) = self.seated.remove(&conn) else { return };
        let Some(r) = self.map.get_mut(&code) else { return };
        r.stamp();
        if let Some(slot) = r.slot_of(conn) {
            r.seats[slot] = None;
            r.empty = Instant::now();
            if r.began { r.partners(); }
            else { r.names[slot] = None; r.ready[slot] = false; r.arm(); r.tell_lobby(&code); r.lobby_partners(); }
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
            let before = [r.seats[0].is_some(), r.seats[1].is_some()];
            if r.apply(Era::Curator, Action::Tick).is_err() { broken.push(code.clone()); continue; }
            if r.check.elapsed() > CHECK { r.check = Instant::now(); let h = fingerprint(&r.game); r.tell(&ToPlayer::Check(h)); }
            if before != [r.seats[0].is_some(), r.seats[1].is_some()] { r.empty = Instant::now(); r.partners(); }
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
        let seat = |i: usize, era: Era| {
            if self.began { LiveSeat::of(era, self.owner, self.seats[i].is_some()) }
            else { LiveSeat { era: if i == 0 { "Host" } else { "Guest" }, year: "", role: if self.seats[i].is_some() { "Waiting" } else { "Empty" }, owner: i == 0, present: self.seats[i].is_some() } }
        };
        LiveRoom {
            id: self.key.chars().take(4).collect::<String>().to_uppercase(),
            status: self.status(),
            chapter: chapter_name(g.chapter),
            progress: g.progress(),
            clock_ms: self.clock_ms(),
            began: self.began,
            relaxed: g.relaxed,
            honks: g.goose_honks,
            notes: g.journal[0].len() + g.journal[1].len(),
            items: g.inv[0].len() + g.inv[1].len(),
            owner: if self.began { g_owner(self.owner) } else { "Host" },
            seats: [seat(0, Era::Curator), seat(1, Era::Archivist)],
        }
    }
}
fn g_owner(era: Era) -> &'static str { match era { Era::Curator => "Curator", Era::Archivist => "Archivist" } }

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
    pub seats: [LiveSeat; 2],
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSeat { pub era: &'static str, pub year: &'static str, pub role: &'static str, pub owner: bool, pub present: bool }
impl LiveSeat {
    fn of(era: Era, owner: Era, present: bool) -> Self {
        Self { era: g_owner(era), year: era.year(), role: era.title(), owner: owner == era, present }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayer { pub room: String, pub era: &'static str, pub year: &'static str, pub role: &'static str, pub owner: bool, pub status: &'static str }
