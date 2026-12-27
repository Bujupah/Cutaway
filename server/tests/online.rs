//! Real sockets on localhost: bots that know the puzzles play through the server.
use cutaway_server::{Config, serve};
use cutaway_sim::{Action, Chapter, Era, Game, PropId, wire::*};
use std::{net::TcpStream, time::{Duration, Instant}};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

struct Srv { rt: Option<tokio::runtime::Runtime>, port: u16 }
fn start(port: u16, config: Config) -> Srv {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let l = rt.block_on(async { for _ in 0..50 { if let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await { return l; } tokio::time::sleep(Duration::from_millis(50)).await; } panic!("port {port} stays busy") });
    let port = l.local_addr().unwrap().port();
    rt.spawn(serve(l, config));
    Srv { rt: Some(rt), port }
}
impl Drop for Srv { fn drop(&mut self) { if let Some(rt) = self.rt.take() { rt.shutdown_background(); } } }

struct Bot { ws: WebSocket<MaybeTlsStream<TcpStream>>, game: Option<Game>, seat: Option<Seat>, partner: bool, denied: Option<Deny>, refused: bool, gone: bool, checks: usize, applied: usize }
impl Bot {
    fn raw(port: u16) -> Self {
        let (mut ws, _) = tungstenite::connect(format!("ws://127.0.0.1:{port}{PATH}")).unwrap();
        if let MaybeTlsStream::Plain(s) = ws.get_mut() { s.set_read_timeout(Some(Duration::from_millis(3))).unwrap(); s.set_nodelay(true).unwrap(); }
        Self { ws, game: None, seat: None, partner: false, denied: None, refused: false, gone: false, checks: 0, applied: 0 }
    }
    fn new(port: u16) -> Self { let mut b = Self::raw(port); b.send(&ToServer::Hello { version: version() }); b }
    fn send(&mut self, m: &ToServer) { let _ = self.ws.send(Message::text(serde_json::to_string(m).unwrap())); }
    fn poll(&mut self) {
        loop {
            match self.ws.read() {
                Ok(Message::Text(t)) => match serde_json::from_str(&t).unwrap() {
                    ToPlayer::Refused { version: v } => { assert_eq!(v, version()); self.refused = true; }
                    ToPlayer::Denied(d) => self.denied = Some(d),
                    ToPlayer::Seat(s) => self.seat = Some(s),
                    ToPlayer::Snapshot { game, your_era } => { assert_eq!(self.seat.as_ref().unwrap().era, your_era); self.game = Some(*game); }
                    ToPlayer::Applied(s) => { self.applied += 1; self.game.as_mut().unwrap().apply(&s); }
                    ToPlayer::Check(h) => { assert_eq!(h, fingerprint(self.game.as_ref().unwrap()), "diverged"); self.checks += 1; }
                    ToPlayer::Partner(p) => self.partner = p,
                },
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return,
                Err(_) => { self.gone = true; return; }
            }
        }
    }
    fn era(&self) -> Era { self.seat.as_ref().unwrap().era }
    fn code(&self) -> String { self.seat.as_ref().unwrap().code.clone() }
    fn chapter(&self) -> Option<Chapter> { self.game.as_ref().map(|g| g.chapter) }
}
fn until(what: &str, bots: &mut [&mut Bot], done: impl Fn(&[&mut Bot]) -> bool) {
    let t = Instant::now();
    while !done(bots) { assert!(t.elapsed() < Duration::from_secs(20), "timed out: {what}"); for b in bots.iter_mut() { b.poll(); } }
}
fn open(port: u16, seed: u64, era: Era) -> Bot { let mut b = Bot::new(port); b.send(&ToServer::Create { game: Box::new(Game::new(seed)), era }); until("room", &mut [&mut b], |b| b[0].seat.is_some()); b }
fn enter(port: u16, code: &str) -> Bot { let mut b = Bot::new(port); b.send(&ToServer::Join { code: code.into() }); until("seat", &mut [&mut b], |b| b[0].seat.is_some()); b }
/// Two seated players in a running game.
fn pair(port: u16, seed: u64, era: Era) -> (Bot, Bot) {
    let mut a = open(port, seed, era);
    let mut b = enter(port, &a.code());
    assert!(b.game.is_none(), "the lobby is still open");
    a.send(&ToServer::Begin);
    until("start", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.game.is_some() && b.partner));
    (a, b)
}
/// Each side acts only for its own era and from its own copy of the game.
fn play(a: &mut Bot, b: &mut Bot, stop: impl Fn(&Game) -> bool) {
    let start = Instant::now();
    let mut acted: [Option<(Era, Action)>; 2] = [None, None];
    let mut at = [Instant::now(); 2];
    while !(stop(a.game.as_ref().unwrap()) && stop(b.game.as_ref().unwrap())) {
        assert!(start.elapsed() < Duration::from_secs(60), "stuck at {:?}", a.game.as_ref().unwrap().solve());
        for (n, x) in [&mut *a, &mut *b].into_iter().enumerate() {
            x.poll();
            let next = x.game.as_ref().unwrap().solve();
            // Repeat an unanswered action after a moment; the same action may also be needed twice in a row.
            if let Some((e, act)) = next.clone() && e == x.era() && (acted[n] != next || at[n].elapsed() > Duration::from_millis(120)) { acted[n] = next; at[n] = Instant::now(); x.send(&ToServer::Intent(act)); }
        }
    }
}

#[test] fn whole_campaign_then_again_swapped() {
    let s = start(0, Config::default());
    let (mut a, mut b) = pair(s.port, 11, Era::Archivist);
    play(&mut a, &mut b, |g| g.chapter == Chapter::Victory);
    until("copies compared", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.checks > 0));
    b.send(&ToServer::Again { game: Box::new(Game::new(12)), era: b.era().other() });
    until("new shift", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.chapter() == Some(Chapter::Study) && b.game.as_ref().unwrap().seed == 12));
    assert_eq!((a.era(), b.era()), (Era::Curator, Era::Archivist));
    play(&mut a, &mut b, |g| g.chapter != Chapter::Study);
}
#[test] fn drop_and_come_back() {
    let s = start(0, Config::default());
    let (mut a, b) = pair(s.port, 5, Era::Curator);
    let (code, seat) = (b.code(), b.seat.clone().unwrap());
    drop(b);
    until("partner gone", &mut [&mut a], |b| !b[0].partner);
    // A friend whose game crashed only has the code, and gets the free seat.
    let mut b = enter(s.port, &code);
    assert_eq!(b.era(), Era::Archivist);
    // With the key the seat is theirs again even though somebody sits there.
    let mut c = Bot::new(s.port);
    c.send(&ToServer::Rejoin { seat, game: None });
    until("takeover", &mut [&mut a, &mut b, &mut c], |b| b[1].gone && b[2].game.is_some() && b[0].partner);
    play(&mut a, &mut c, |g| g.chapter != Chapter::Study);
}
#[test] fn server_restart_keeps_the_game() {
    let s = start(0, Config::default());
    let port = s.port;
    let (mut a, mut b) = pair(port, 8, Era::Curator);
    play(&mut a, &mut b, |g| g.chapter == Chapter::Clocktower);
    drop(s);
    until("cut off", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.gone));
    let _s = start(port, Config::default());
    let back = |x: Bot| { let mut n = Bot::new(port); n.send(&ToServer::Rejoin { seat: x.seat.unwrap(), game: x.game.map(Box::new) }); n };
    let (code, mut a, mut b) = (a.code(), back(a), back(b));
    until("restored", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.game.is_some() && b.partner));
    assert_eq!((a.code(), a.chapter(), a.era(), b.era()), (code, Some(Chapter::Clocktower), Era::Curator, Era::Archivist));
    play(&mut a, &mut b, |g| g.chapter == Chapter::Observatory);
}
#[test] fn slow_hello() {
    let s = start(0, Config::default());
    let mut b = Bot::raw(s.port);
    // Answers the server's first ping before saying anything, as a game busy loading does.
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(700) { b.poll(); let _ = b.ws.flush(); }
    b.send(&ToServer::Hello { version: version() });
    b.send(&ToServer::Create { game: Box::new(Game::new(1)), era: Era::Curator });
    until("room", &mut [&mut b], |b| b[0].seat.is_some());
}
#[test] fn turned_away() {
    let s = start(0, Config { max_rooms: 1, ..Config::default() });
    let mut old = Bot::raw(s.port);
    old.send(&ToServer::Hello { version: version() ^ 1 });
    until("refused", &mut [&mut old], |b| b[0].refused && b[0].gone);
    let (mut a, _b) = pair(s.port, 1, Era::Curator);
    let ask = |m: ToServer, want: Deny| { let mut c = Bot::new(s.port); c.send(&m); until("denied", &mut [&mut c], |b| b[0].denied.is_some()); assert_eq!(c.denied, Some(want)); };
    ask(ToServer::Join { code: a.code() }, Deny::Full);
    ask(ToServer::Join { code: "GOOSE-GOOSE-000".into() }, Deny::NoSuchRoom);
    ask(ToServer::Create { game: Box::new(Game::new(2)), era: Era::Curator }, Deny::ServerFull);
    ask(ToServer::Rejoin { seat: Seat { key: "0".repeat(32), ..a.seat.clone().unwrap() }, game: None }, Deny::NoSuchRoom);
    a.poll();
    assert!(a.partner && !a.gone);
}
#[test] fn hostile_players() {
    let s = start(0, Config::default());
    let (mut a, mut b) = pair(s.port, 21, Era::Curator);
    // Cheating at the rules, forging the clock, and nonsense numbers change nothing.
    for x in [Action::SetRelaxed(true), Action::SetSyncWindow(12), Action::Tick, Action::Button(PropId::Terminal, 255), Action::Click(PropId::Board(250))] { b.send(&ToServer::Intent(x)); }
    b.send(&ToServer::Begin); b.send(&ToServer::Again { game: Box::new(Game::new(1)), era: Era::Curator });
    b.send(&ToServer::Intent(Action::Chat("x".repeat(5000))));
    std::thread::sleep(Duration::from_millis(400));
    a.poll();
    let g = a.game.as_ref().unwrap();
    assert!(!g.relaxed && g.sync_secs == 6 && g.seed == 21 && g.chapter == Chapter::Study);
    // A flood is mostly ignored. The victim keeps playing.
    let before = a.applied;
    for _ in 0..1500 { b.send(&ToServer::Intent(Action::Click(PropId::Goose))); }
    std::thread::sleep(Duration::from_millis(500));
    a.poll();
    assert!(a.applied - before < 150, "{}", a.applied - before);
    // Garbage and oversized messages end the sender's connection only.
    for m in ["{", "[]", "\"Nope\"", &"y".repeat(MAX_MESSAGE + 10)] { let mut c = Bot::new(s.port); let _ = c.ws.send(Message::text(m)); until("thrown out", &mut [&mut c], |b| b[0].gone); }
    // Tampered games: random edits must never take the server down.
    let clean = serde_json::to_string(&{ let mut g = Game::new(4); g.chapter = Chapter::Observatory; g }).unwrap();
    let mut r = cutaway_sim::rng::Rng::new(99);
    for _ in 0..60 {
        let mut t: Vec<u8> = clean.clone().into_bytes();
        let digits: Vec<usize> = (0..t.len()).filter(|i| t[*i].is_ascii_digit()).collect();
        for _ in 0..12 { let i = digits[r.below(digits.len())]; t[i] = b'0' + r.below(10) as u8; }
        let Ok(game) = serde_json::from_slice::<Game>(&t) else { continue };
        let mut c = Bot::new(s.port);
        c.send(&ToServer::Create { game: Box::new(game), era: Era::Archivist });
        c.send(&ToServer::Begin);
        for i in 0..12u8 { c.send(&ToServer::Intent(Action::Click(PropId::VaultKey(i)))); c.send(&ToServer::Intent(Action::Click(PropId::Board(i)))); }
    }
    let n = a.applied;
    until("still alive", &mut [&mut a], |b| b[0].applied > n + 3);
}
#[test] fn abandoned_rooms_go_and_clocks_wait() {
    let s = start(0, Config { keep_empty: Duration::from_millis(1500), ..Config::default() });
    let (a, b) = pair(s.port, 3, Era::Curator);
    let (code, seat, now) = (a.code(), a.seat.clone().unwrap(), a.game.as_ref().unwrap().now);
    drop((a, b));
    std::thread::sleep(Duration::from_millis(1000));
    let mut a = Bot::new(s.port);
    a.send(&ToServer::Rejoin { seat, game: None });
    until("back", &mut [&mut a], |b| b[0].game.is_some());
    assert!(a.game.as_ref().unwrap().now < now + 900, "time passed while nobody was there");
    drop(a);
    std::thread::sleep(Duration::from_millis(2200));
    let mut c = Bot::new(s.port);
    c.send(&ToServer::Join { code });
    until("forgotten", &mut [&mut c], |b| b[0].denied == Some(Deny::NoSuchRoom));
}
