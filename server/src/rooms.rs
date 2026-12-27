//! All games in memory. No sockets here: players are connection ids with a queue of outgoing messages.
//! The server is authoritative: it stamps every action with the room's clock, applies it, and tells both players.
use axum::extract::ws::Utf8Bytes;
use cutaway_sim::{Action, Chapter, Era, Game, Stamped, wire::*};
use std::{collections::HashMap, panic::{AssertUnwindSafe, catch_unwind}, time::{Duration, Instant}};
use tokio::sync::mpsc;

pub type Conn = u64;
pub type Out = mpsc::Sender<Utf8Bytes>;
const CHECK: Duration = Duration::from_secs(5);

pub struct Rooms { map: HashMap<String, Room>, /// where each seated connection plays
    seated: HashMap<Conn, String>, max: usize, keep_empty: Duration }
struct Room { key: String, game: Game, /// game clock in ms; stands still while nobody is connected
    ms: f64, seen: Instant, began: bool, owner: Era, seats: [Option<Player>; 2], empty: Instant, check: Instant }
struct Player { conn: Conn, out: Out }

/// A player whose queue is full is not reading any more: closing the queue ends their connection.
fn send(p: &mut Option<Player>, m: Utf8Bytes) { if p.as_ref().is_some_and(|x| x.out.try_send(m).is_err()) { *p = None; } }
pub fn json(m: &ToPlayer) -> Utf8Bytes { serde_json::to_string(m).unwrap_or_default().into() }
fn random() -> u64 { getrandom::u64().expect("the system has random numbers") }

impl Room {
    fn new(key: String, game: Game, began: bool, owner: Era) -> Self {
        let now = Instant::now();
        Self { key, ms: game.now as f64, game, seen: now, began, owner, seats: [None, None], empty: now, check: now }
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
    fn seat(&self, code: &str, era: Era) -> Seat { Seat { code: code.into(), key: self.key.clone(), era, owner: self.owner == era, began: self.began } }
    fn era_of(&self, conn: Conn) -> Option<Era> { [Era::Curator, Era::Archivist].into_iter().find(|e| self.seats[e.idx()].as_ref().is_some_and(|p| p.conn == conn)) }
}

/// Games come from players' machines, so they may be nonsense: make sure one survives the basics.
fn plausible(g: &Game) -> bool {
    g.now < 1 << 50 && catch_unwind(AssertUnwindSafe(|| { let mut g = g.clone(); g.apply(&Stamped { t: g.now + 1, era: Era::Curator, action: Action::Tick }); serde_json::to_vec(&g).map_or(usize::MAX, |v| v.len()) })).is_ok_and(|n| n < MAX_MESSAGE / 2)
}

impl Rooms {
    pub fn new(max: usize, keep_empty: Duration) -> Self { Self { map: HashMap::new(), seated: HashMap::new(), max, keep_empty } }
    pub fn is_seated(&self, conn: Conn) -> bool { self.seated.contains_key(&conn) }

    fn sit(&mut self, code: &str, era: Era, conn: Conn, out: Out) {
        let Some(r) = self.map.get_mut(code) else { return };
        r.stamp(); // while still empty, so that the time nobody was there does not count
        if let Some(old) = r.seats[era.idx()].replace(Player { conn, out }) { self.seated.remove(&old.conn); }
        self.seated.insert(conn, code.into());
        let seat = json(&ToPlayer::Seat(r.seat(code, era)));
        send(&mut r.seats[era.idx()], seat);
        if r.began { r.snapshot(era); }
        r.partners();
    }
    pub fn create(&mut self, game: Game, era: Era, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        if self.map.len() >= self.max { return Err(Deny::ServerFull); }
        if !plausible(&game) { return Err(Deny::BadGame); }
        let code = loop { let c = code_from(random()); if !self.map.contains_key(&c) { break c; } };
        self.map.insert(code.clone(), Room::new(format!("{:016x}{:016x}", random(), random()), game, false, era));
        self.sit(&code, era, conn, out);
        Ok(())
    }
    pub fn join(&mut self, code: &str, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        let r = self.map.get(code).ok_or(Deny::NoSuchRoom)?;
        // The owner's seat is kept for them while they are in the lobby.
        let free = |e: Era| r.seats[e.idx()].is_none();
        let era = if free(r.owner.other()) { r.owner.other() } else if r.began && free(r.owner) { r.owner } else { return Err(Deny::Full) };
        self.sit(code, era, conn, out);
        Ok(())
    }
    pub fn rejoin(&mut self, s: Seat, game: Option<Game>, conn: Conn, out: Out) -> Result<(), Deny> {
        if self.seated.contains_key(&conn) { return Ok(()); }
        match self.map.get(&s.code) {
            Some(r) if r.key != s.key => return Err(Deny::NoSuchRoom),
            // With the room's key you get your own seat back even if the old connection still looks alive.
            Some(_) => {}
            None => {
                let game = game.ok_or(Deny::NoSuchRoom)?;
                if self.map.len() >= self.max { return Err(Deny::ServerFull); }
                if parse_code(&s.code).as_ref() != Some(&s.code) || s.key.len() != 32 || !plausible(&game) { return Err(Deny::BadGame); }
                self.map.insert(s.code.clone(), Room::new(s.key, game, s.began, if s.owner { s.era } else { s.era.other() }));
            }
        }
        self.sit(&s.code, s.era, conn, out);
        Ok(())
    }
    /// Everything a seated player can do.
    pub fn act(&mut self, conn: Conn, m: ToServer) -> Result<(), Deny> {
        let Some(code) = self.seated.get(&conn).cloned() else { return Ok(()) };
        let Some(r) = self.map.get_mut(&code) else { return Ok(()) };
        let Some(era) = r.era_of(conn) else { return Ok(()) };
        let done = match m {
            ToServer::Begin if !r.began && era == r.owner => {
                r.stamp();
                r.began = true;
                for e in [Era::Curator, Era::Archivist] { let seat = json(&ToPlayer::Seat(r.seat(&code, e))); send(&mut r.seats[e.idx()], seat); r.snapshot(e); }
                r.partners();
                Ok(())
            }
            ToServer::Intent(a) if r.began => match sanitize(a) { Some(a) => r.apply(era, a), None => Ok(()) },
            ToServer::Resync if r.began => { r.snapshot(era); Ok(()) }
            ToServer::Again { game, era: want } if r.game.chapter == Chapter::Victory => {
                if !plausible(&game) || game.chapter == Chapter::Victory { return Err(Deny::BadGame); }
                (r.ms, r.game) = (game.now as f64, *game);
                if want != era { r.seats.swap(0, 1); r.owner = r.owner.other(); }
                for e in [Era::Curator, Era::Archivist] { let seat = json(&ToPlayer::Seat(r.seat(&code, e))); send(&mut r.seats[e.idx()], seat); r.snapshot(e); }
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
        if let Some(e) = r.era_of(conn) { r.seats[e.idx()] = None; r.empty = Instant::now(); r.partners(); }
    }
    /// About five times a second: run the clocks, compare notes, forget abandoned rooms.
    pub fn tick(&mut self) {
        let mut broken = vec![];
        for (code, r) in &mut self.map {
            if !r.began || !r.occupied() { continue; }
            let before = [r.seats[0].is_some(), r.seats[1].is_some()];
            if r.apply(Era::Curator, Action::Tick).is_err() { broken.push(code.clone()); continue; }
            if r.check.elapsed() > CHECK { r.check = Instant::now(); let h = fingerprint(&r.game); r.tell(&ToPlayer::Check(h)); }
            if before != [r.seats[0].is_some(), r.seats[1].is_some()] { r.empty = Instant::now(); r.partners(); }
        }
        for c in broken { self.close(&c); }
        let keep = self.keep_empty;
        self.map.retain(|_, r| r.occupied() || r.empty.elapsed() < keep);
    }
}
