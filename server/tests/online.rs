//! Real sockets on localhost: bots that know the puzzles play through the server.
use cutaway_server::{Config, serve};
use cutaway_sim::{Action, CaseId, Chapter, Era, Game, PlayMode, PropId, wire::*};
use std::{io::{Read, Write}, net::TcpStream, time::{Duration, Instant}};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

/// "Port" of the server in CUTAWAY_SERVER.
const PUBLIC: u16 = 1;
struct Srv { rt: Option<tokio::runtime::Runtime>, port: u16 }
fn start(port: u16, config: Config) -> Srv {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let l = rt.block_on(async { for _ in 0..50 { if let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await { return l; } tokio::time::sleep(Duration::from_millis(50)).await; } panic!("port {port} stays busy") });
    let port = l.local_addr().unwrap().port();
    rt.spawn(serve(l, config));
    Srv { rt: Some(rt), port }
}
impl Drop for Srv { fn drop(&mut self) { if let Some(rt) = self.rt.take() { rt.shutdown_background(); } } }

struct Bot { ws: WebSocket<MaybeTlsStream<TcpStream>>, game: Option<Game>, seat: Option<Seat>, lobby: Option<Lobby>, partner: bool, denied: Option<Deny>, refused: bool, gone: bool, checks: usize, applied: usize, crew: Vec<Mate>, last_by: Option<u8> }
impl Bot {
    fn raw(port: u16) -> Self {
        let (mut ws, _) = tungstenite::connect(if port == PUBLIC { std::env::var("CUTAWAY_SERVER").expect("set CUTAWAY_SERVER") + PATH } else { format!("ws://127.0.0.1:{port}{PATH}") }).unwrap();
        if let Some(s) = match ws.get_mut() { MaybeTlsStream::Plain(s) => Some(s), MaybeTlsStream::Rustls(s) => Some(&mut s.sock), _ => None } { s.set_read_timeout(Some(Duration::from_millis(3))).unwrap(); s.set_nodelay(true).unwrap(); }
        Self { ws, game: None, seat: None, lobby: None, partner: false, denied: None, refused: false, gone: false, checks: 0, applied: 0, crew: vec![], last_by: None }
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
                    ToPlayer::Lobby(l) => self.lobby = Some(l),
                    ToPlayer::Snapshot { game, your_era } => { assert_eq!(self.seat.as_ref().unwrap().era, your_era); self.game = Some(*game); }
                    ToPlayer::Applied(s, by) => { self.applied += 1; if by.is_some() { self.last_by = by; } self.game.as_mut().unwrap().apply(&s); }
                    ToPlayer::Check(h) => { assert_eq!(h, fingerprint(self.game.as_ref().unwrap()), "diverged"); self.checks += 1; }
                    ToPlayer::Partner(p) => self.partner = p,
                    ToPlayer::Crew(c) => self.crew = c,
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
fn open(port: u16, seed: u64, era: Era) -> Bot { let mut b = Bot::new(port); b.send(&ToServer::Create { game: Box::new(Game::new(seed)), name: "Host".into(), era: Some(era) }); until("room", &mut [&mut b], |b| b[0].seat.is_some()); b }
fn enter(port: u16, code: &str) -> Bot { let mut b = Bot::new(port); b.send(&ToServer::Join { code: code.into(), name: "Guest".into() }); until("seat", &mut [&mut b], |b| b[0].seat.is_some()); b }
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
fn play(a: &mut Bot, b: &mut Bot, stop: impl Fn(&Game) -> bool) { play_at(a, b, Duration::from_millis(120), stop) }
fn play_at(a: &mut Bot, b: &mut Bot, patience: Duration, stop: impl Fn(&Game) -> bool) {
    let start = Instant::now();
    let mut acted: [Option<(Era, Action)>; 2] = [None, None];
    let mut at = [Instant::now(); 2];
    while !(stop(a.game.as_ref().unwrap()) && stop(b.game.as_ref().unwrap())) {
        assert!(start.elapsed() < Duration::from_secs(60), "stuck at {:?}", a.game.as_ref().unwrap().solve());
        for (n, x) in [&mut *a, &mut *b].into_iter().enumerate() {
            x.poll();
            let next = x.game.as_ref().unwrap().solve();
            // Repeat an unanswered action after a moment; the same action may also be needed twice in a row.
            if let Some((e, act)) = next.clone() && e == x.era() && (acted[n] != next || at[n].elapsed() > patience) { acted[n] = next; at[n] = Instant::now(); x.send(&ToServer::Intent(act)); }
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
/// `CUTAWAY_SERVER=wss://... cargo test -p cutaway-server -- --ignored --nocapture`: a deployed server, from here.
#[test] #[ignore = "needs a deployed server"] fn deployed_server() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let (mut a, mut b) = pair(PUBLIC, 77, Era::Curator);
    let mut delays: Vec<f32> = (0..15).map(|_| { let n = b.game.as_ref().unwrap().goose_honks; let t = Instant::now(); a.send(&ToServer::Intent(Action::Click(PropId::Goose))); until("honk", &mut [&mut a, &mut b], |x| x[1].game.as_ref().unwrap().goose_honks > n); t.elapsed().as_secs_f32() * 1000.0 }).collect();
    delays.sort_by(f32::total_cmp);
    println!("player to player: median {:.0} ms, worst {:.0} ms", delays[7], delays[14]);
    let t = Instant::now();
    play_at(&mut a, &mut b, Duration::from_millis(700), |g| g.chapter == Chapter::Victory);
    println!("campaign finished in {:.0} s", t.elapsed().as_secs_f32());
    let seat = b.seat.clone().unwrap();
    drop(b);
    until("gone", &mut [&mut a], |x| !x[0].partner);
    let mut b = Bot::new(PUBLIC);
    b.send(&ToServer::Rejoin { seat, game: None, name: "Guest".into() });
    until("back", &mut [&mut a, &mut b], |x| x[0].partner && x[1].game.is_some());
    let mut c = Bot::new(PUBLIC);
    c.send(&ToServer::Join { code: "GOOSE-GOOSE-000".into(), name: "Guest".into() });
    until("denied", &mut [&mut c], |x| x[0].denied == Some(Deny::NoSuchRoom));
    println!("reconnect and wrong code: fine");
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
    assert_ne!(b.seat.as_ref().unwrap().slot, seat.slot, "a dropped player's own seat is the last to be given away");
    let back = |seat: &Seat| { let mut c = Bot::new(s.port); c.send(&ToServer::Rejoin { seat: seat.clone(), game: None, name: "Guest".into() }); c };
    let mut old = back(&seat);
    until("own seat", &mut [&mut a, &mut b, &mut old], |b| b[2].game.is_some() && b[0].partner && !b[1].gone);
    // With the key the seat is theirs again even though the old connection still looks alive.
    let mut c = back(&seat);
    until("takeover", &mut [&mut a, &mut old, &mut c], |b| b[1].gone && b[2].game.is_some() && b[0].partner);
    drop(b);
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
    let back = |x: Bot| { let mut n = Bot::new(port); n.send(&ToServer::Rejoin { seat: x.seat.unwrap(), game: x.game.map(Box::new), name: "Player".into() }); n };
    let (code, mut a, mut b) = (a.code(), back(a), back(b));
    until("restored", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.game.is_some() && b.partner));
    assert_eq!((a.code(), a.chapter(), a.era(), b.era()), (code, Some(Chapter::Clocktower), Era::Curator, Era::Archivist));
    play(&mut a, &mut b, |g| g.chapter == Chapter::Observatory);
}
#[test] fn crew_of_four() {
    let s = start(0, Config::default());
    let port = s.port;
    let mut a = Bot::new(port);
    a.send(&ToServer::Create { game: Box::new(Game::new(31)), name: "Ada".into(), era: None });
    until("room", &mut [&mut a], |b| b[0].lobby.is_some());
    assert_eq!(a.lobby.as_ref().unwrap().names.len(), 4);
    let code = a.code();
    let (mut b, mut c) = (enter(port, &code), enter(port, &code));
    for x in [&mut a, &mut b] { x.send(&ToServer::Ready(true)); }
    until("two of three", &mut [&mut a, &mut b, &mut c], |b| b.iter().all(|b| b.lobby.as_ref().is_some_and(|l| l.ready == [true, true, false, false])));
    assert!(c.lobby.as_ref().unwrap().countdown.is_none(), "everybody present has to be ready");
    c.send(&ToServer::Ready(true));
    until("start", &mut [&mut a, &mut b, &mut c], |b| b.iter().all(|b| b.game.is_some() && b.partner && b.crew.len() == 3));
    assert_eq!((b.era(), c.era()), (a.era().other(), a.era()));
    // The fourth arrives late, where there are fewer people.
    let mut d = enter(port, &code);
    until("fourth", &mut [&mut a, &mut b, &mut c, &mut d], |b| b.iter().all(|b| b.crew.len() == 4) && b[3].game.is_some());
    assert_eq!(d.era(), b.era());
    c.send(&ToServer::Intent(Action::Chat("hello".into())));
    until("who said it", &mut [&mut a, &mut b, &mut c, &mut d], |b| b.iter().all(|b| b.last_by == Some(2)));
    // One of two colleagues in the other era leaves: still a partner there. Both: nobody.
    drop(d);
    until("one left", &mut [&mut a, &mut b, &mut c], |x| x[0].crew.iter().any(|m| m.slot == 3 && !m.here));
    assert!(a.partner);
    let gone = b.seat.clone().unwrap();
    drop(b);
    until("alone in time", &mut [&mut a, &mut c], |x| !x[0].partner && !x[1].partner);
    // After a restart everybody finds their own era again, whoever comes first.
    drop(s);
    until("cut off", &mut [&mut a, &mut c], |b| b.iter().all(|b| b.gone));
    let _s = start(port, Config::default());
    let eras = [a.era(), gone.era, c.era()];
    let back = |seat: Seat, game: &Option<Game>| { let mut n = Bot::new(port); n.send(&ToServer::Rejoin { seat, game: game.clone().map(Box::new), name: "Back".into() }); until("back", &mut [&mut n], |b| b[0].game.is_some()); n };
    let mut c = back(c.seat.clone().unwrap(), &c.game);
    let mut b = back(gone, &c.game);
    let mut a = back(a.seat.clone().unwrap(), &a.game);
    until("all back", &mut [&mut a, &mut b, &mut c], |b| b.iter().all(|b| b.partner));
    assert_eq!([a.era(), b.era(), c.era()], eras);
}
#[test] fn slow_hello() {
    let s = start(0, Config::default());
    let mut b = Bot::raw(s.port);
    // Answers the server's first ping before saying anything, as a game busy loading does.
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(700) { b.poll(); let _ = b.ws.flush(); }
    b.send(&ToServer::Hello { version: version() });
    b.send(&ToServer::Create { game: Box::new(Game::new(1)), name: "Host".into(), era: Some(Era::Curator) });
    until("room", &mut [&mut b], |b| b[0].seat.is_some());
}
#[test] fn turned_away() {
    let s = start(0, Config { max_rooms: 1, ..Config::default() });
    let mut old = Bot::raw(s.port);
    old.send(&ToServer::Hello { version: version() ^ 1 });
    until("refused", &mut [&mut old], |b| b[0].refused && b[0].gone);
    let (mut a, _b) = pair(s.port, 1, Era::Curator);
    let _more = [enter(s.port, &a.code()), enter(s.port, &a.code())];
    let ask = |m: ToServer, want: Deny| { let mut c = Bot::new(s.port); c.send(&m); until("denied", &mut [&mut c], |b| b[0].denied.is_some()); assert_eq!(c.denied, Some(want)); };
    ask(ToServer::Join { code: a.code(), name: "Guest".into() }, Deny::Full);
    ask(ToServer::Join { code: "GOOSE-GOOSE-000".into(), name: "Guest".into() }, Deny::NoSuchRoom);
    ask(ToServer::Create { game: Box::new(Game::new(2)), name: "Host".into(), era: Some(Era::Curator) }, Deny::ServerFull);
    let s2 = start(0, Config::default());
    for g in [Game { case: CaseId::Sleeper, ..Game::new(2) }, Game { mode: PlayMode::Hush, ..Game::new(2) }] {
        let mut c = Bot::new(s2.port);
        c.send(&ToServer::Create { game: Box::new(g), name: "Host".into(), era: None });
        until("locked", &mut [&mut c], |b| b[0].denied == Some(Deny::Locked));
    }
    ask(ToServer::Rejoin { seat: Seat { key: "0".repeat(32), ..a.seat.clone().unwrap() }, game: None, name: "Host".into() }, Deny::NoSuchRoom);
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
        c.send(&ToServer::Create { game: Box::new(game), name: "Host".into(), era: Some(Era::Archivist) });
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
    a.send(&ToServer::Rejoin { seat, game: None, name: "Host".into() });
    until("back", &mut [&mut a], |b| b[0].game.is_some());
    assert!(a.game.as_ref().unwrap().now < now + 900, "time passed while nobody was there");
    drop(a);
    std::thread::sleep(Duration::from_millis(2200));
    let mut c = Bot::new(s.port);
    c.send(&ToServer::Join { code, name: "Guest".into() });
    until("forgotten", &mut [&mut c], |b| b[0].denied == Some(Deny::NoSuchRoom));
}
#[test] fn ready_countdown_starts_and_can_stop() {
    let s = start(0, Config::default());
    let mut a = Bot::new(s.port);
    a.send(&ToServer::Create { game: Box::new(Game::new(4)), name: "Ada".into(), era: None });
    until("room", &mut [&mut a], |b| b[0].lobby.is_some());
    assert_eq!(a.lobby.as_ref().unwrap().names[0].as_deref(), Some("Ada"));
    a.send(&ToServer::Setup { seed: 18, relaxed: true, case: CaseId::GullRock, mode: PlayMode::Story });
    a.send(&ToServer::Setup { seed: 19, relaxed: true, case: CaseId::Tuesday, mode: PlayMode::Story });
    until("setup", &mut [&mut a], |b| b[0].lobby.as_ref().is_some_and(|l| l.seed == 19 && l.relaxed));
    let mut b = enter(s.port, &a.code());
    until("guest named", &mut [&mut a, &mut b], |b| b[0].lobby.as_ref().is_some_and(|l| l.names[1].as_deref() == Some("Guest")));
    a.send(&ToServer::Ready(true));
    b.send(&ToServer::Ready(true));
    until("countdown", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.lobby.as_ref().is_some_and(|l| l.countdown.is_some())));
    a.send(&ToServer::Ready(false));
    until("stopped", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.game.is_none() && b.lobby.as_ref().is_some_and(|l| l.countdown.is_none())));
    a.send(&ToServer::Ready(true));
    until("start", &mut [&mut a, &mut b], |b| b.iter().all(|b| b.game.is_some()));
    assert_ne!(a.era(), b.era());
    assert_eq!((a.game.as_ref().unwrap().seed, a.game.as_ref().unwrap().case), (19, CaseId::Tuesday));
    assert!(a.game.as_ref().unwrap().relaxed);
}

fn http_get(port: u16, path: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(s, "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n").unwrap();
    let mut buf = Vec::new();
    let mut tmp = [0; 1024];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => { buf.extend_from_slice(&tmp[..n]); if path == "/live/events" && buf.windows(5).any(|w| w == b"data:") { break; } }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}
#[test] fn live_page_shows_rooms_without_codes() {
    let s = start(0, Config::default());
    let empty = http_get(s.port, "/live.json");
    assert!(empty.contains("200"), "{empty}");
    assert!(empty.contains("\"roomsOpen\":0"), "{empty}");
    let page = http_get(s.port, "/live");
    assert!(page.contains("text/html"), "{page}");
    assert!(page.contains("Cutaway Live"), "{page}");
    let (a, b) = pair(s.port, 9, Era::Curator);
    let (code, key) = (a.code(), a.seat.as_ref().unwrap().key.clone());
    let live = http_get(s.port, "/live.json");
    assert!(live.contains("\"playing\":1"), "{live}");
    assert!(live.contains("\"seated\":2"), "{live}");
    assert!(live.contains("The Study"), "{live}");
    assert!(!live.contains(&code), "join code leaked: {live}");
    assert!(!live.contains(&key), "room key leaked: {live}");
    let events = http_get(s.port, "/live/events");
    assert!(events.contains("text/event-stream"), "{events}");
    drop((a, b));
}
#[test] fn web_path_serves_the_browser_build() {
    let dir = std::env::temp_dir().join(format!("cutaway-web-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("index.html"), "<!DOCTYPE html><title>Cutaway</title>").unwrap();
    std::fs::write(dir.join("cutaway_bg.wasm"), b"\0asm").unwrap();
    // The server reads CUTAWAY_WEB on each request.
    unsafe { std::env::set_var("CUTAWAY_WEB", &dir); }
    let s = start(0, Config::default());
    let redirect = http_get(s.port, "/web");
    assert!(redirect.contains("308") || redirect.contains("301") || redirect.to_ascii_lowercase().contains("location: /web/"), "{redirect}");
    let page = http_get(s.port, "/web/");
    assert!(page.contains("200"), "{page}");
    assert!(page.contains("text/html"), "{page}");
    assert!(page.contains("Cutaway"), "{page}");
    let wasm = http_get(s.port, "/web/cutaway_bg.wasm");
    assert!(wasm.contains("200"), "{wasm}");
    assert!(wasm.contains("application/wasm"), "{wasm}");
    let sneak = http_get(s.port, "/web/../Cargo.toml");
    assert!(sneak.contains("404") || sneak.contains("400"), "{sneak}");
    unsafe { std::env::remove_var("CUTAWAY_WEB"); }
    let _ = std::fs::remove_dir_all(&dir);
}
