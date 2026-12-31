//! Online co-op through `cutaway-server`: join codes, no router setup. The server is authoritative, so to the rest of the game
//! all players are guests (`Mode::Join`): intents go out, stamped actions come back. net.rs is the direct alternative.
//!
//! The socket lives on its own thread. Lost connections are retried with our copy of the game, from which the server can
//! rebuild the room if it was restarted meanwhile.
use crate::core::{AppState, Authoritative, Flow, Intent, Mode, Overlay, OverlayStack, Session, StartGame};
use crate::net::{NetCmd, NetSet, NetStatus};
use crate::settings::Settings;
use crate::sim::{CaseId, Chapter, Era, Game, PlayMode, wire::{Lobby, PATH, Seat, ToPlayer, ToServer, clean_name, fingerprint, sanitize, version}};
use bevy::prelude::*;
use std::{collections::VecDeque, sync::{Mutex, mpsc}};
#[cfg(not(target_arch = "wasm32"))]
use web_time::Instant;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use crate::sim::wire::{MAX_MESSAGE, SILENCE_SECS};
#[cfg(not(target_arch = "wasm32"))]
use std::{io::ErrorKind, net::{TcpStream, ToSocketAddrs}};
#[cfg(not(target_arch = "wasm32"))]
use tungstenite::{Message as Frame, WebSocket, protocol::WebSocketConfig, stream::MaybeTlsStream};

/// How long to keep trying after losing a running game.
const GIVE_UP_SECS: f32 = 90.0;
#[cfg(not(target_arch = "wasm32"))]
const CONNECT: Duration = Duration::from_secs(8);
/// Free hosting puts idle servers to sleep; the first visitor waits while one wakes up.
#[cfg(not(target_arch = "wasm32"))]
const WAKE: Duration = Duration::from_secs(75);
/// An awake server answers well before this; longer means it is asleep or unreachable.
const WAKE_HINT: f32 = 4.0;
/// A game younger than this still shows the intro.
const INTRO_MS: u64 = 5000;

#[derive(Message, Clone, Debug)]
pub enum RoomCmd { /// open a room on the server
    Create { game: Box<Game>, era: Option<Era> }, Join { code: String }, /// owner: leave the lobby
    Begin, Ready(bool), Setup { seed: u64, relaxed: bool, case: CaseId, mode: PlayMode }, /// after the finale
    Again { game: Box<Game>, era: Era } }

enum Event { Open, Got(Box<ToPlayer>), Lost(&'static str) }
/// Dropping `out` closes the connection.
struct Link { out: mpsc::Sender<ToServer>, events: Mutex<mpsc::Receiver<Event>> }
/// Address of the game server.
#[derive(Resource)] pub struct Server(pub String);
#[derive(Resource, Default)]
pub struct Online { link: Option<Link>, /// what to say after connecting for the first time
    first: Option<ToServer>, seat: Option<Seat>, /// waiting room, until the game starts
    pub lobby: Option<Lobby>, inbox: VecDeque<Event>, open: bool, linked: bool, synced: bool, resyncing: bool, entered: bool, lost: f32, retry: f32, waited: f32 }
impl Online {
    pub fn in_room(&self) -> bool { self.seat.is_some() }
    fn busy(&self) -> bool { self.link.is_some() || self.seat.is_some() || self.first.is_some() }
    /// Socket is up and the guest is only waiting for the host to start.
    pub fn waiting_for_host(&self) -> bool { self.open && self.seat.as_ref().is_some_and(|s| !s.owner && !s.began) }
    /// Handshake is taking long enough that the server is probably asleep or down.
    pub fn waking(&self) -> bool { self.busy() && !self.linked && self.waited >= WAKE_HINT }
}

pub fn plugin(app: &mut App) {
    app.add_message::<RoomCmd>().init_resource::<Online>().insert_resource(Server(server_url())).add_systems(Startup, demo_lobby).add_systems(Update, (commands, run).chain().in_set(Flow::Net).after(NetSet));
}
/// Screenshot fixture for the waiting room. Never used by a real player.
fn demo_lobby(mut o: ResMut<Online>) {
    if std::env::var_os("CUTAWAY_LOBBY").is_none() { return; }
    o.lobby = Some(Lobby { code: "GOOSE-VALVE-427".into(), case: CaseId::Tuesday, mode: PlayMode::Story, you: 0, host: true, names: vec![Some("Ada".into()), Some("Ben".into()), Some("Cleo".into()), None], ready: vec![true, true, false, false], seed: 12, relaxed: false, countdown: None, continued: false });
}

/// The public server (server/README.md).
const PUBLIC: &str = "wss://cutaway-server.onrender.com";
/// Where the server is: CUTAWAY_SERVER when starting the game, else CUTAWAY_SERVER when it was built, else the public one.
/// The browser build talks to the same host that served `/web`.
pub fn server_url() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        if let Some(url) = page_server() { return url; }
    }
    let u = std::env::var("CUTAWAY_SERVER").ok().filter(|u| !u.trim().is_empty()).or_else(|| option_env!("CUTAWAY_SERVER").map(Into::into)).unwrap_or_else(|| PUBLIC.into());
    let u = u.trim().trim_end_matches('/').replacen("https://", "wss://", 1).replacen("http://", "ws://", 1);
    let u = if u.contains("://") { u } else { format!("wss://{u}") };
    if u.ends_with(PATH) { u } else { u + PATH }
}
#[cfg(target_arch = "wasm32")]
fn page_server() -> Option<String> {
    let loc = web_sys::window()?.location();
    let host = loc.host().ok().filter(|h| !h.is_empty())?;
    let proto = if loc.protocol().ok().as_deref() == Some("https:") { "wss" } else { "ws" };
    Some(format!("{proto}://{host}{PATH}"))
}

fn commands(mut net: MessageReader<NetCmd>, mut cmds: MessageReader<RoomCmd>, mut o: ResMut<Online>, mut s: ResMut<Session>, mut status: ResMut<NetStatus>, state: Res<State<AppState>>, set: Res<Settings>) {
    // Any other use of the network, and leaving the game, ends ours. net.rs has already set the status in the first case.
    let other = net.read().count() > 0;
    let here = *state.get() != AppState::Menu && s.mode == Mode::Join;
    if o.synced && here { o.entered = true; }
    let left = o.entered && !here;
    if (other || left) && o.busy() { *o = default(); s.owner = false; s.partner = false; s.slot = None; s.crew.clear(); if left { *status = NetStatus::Offline; } }
    let name = clean_name(&set.username);
    for c in cmds.read() {
        match c.clone() {
            RoomCmd::Create { game, era } => { *o = Online { first: Some(ToServer::Create { game, name: name.clone(), era }), ..default() }; *status = NetStatus::Connecting; }
            RoomCmd::Join { code } => { *o = Online { first: Some(ToServer::Join { code, name: name.clone() }), ..default() }; *status = NetStatus::Connecting; }
            RoomCmd::Begin => if let Some(l) = &o.link { let _ = l.out.send(ToServer::Begin); },
            RoomCmd::Ready(v) => if let Some(l) = &o.link { let _ = l.out.send(ToServer::Ready(v)); },
            RoomCmd::Setup { seed, relaxed, case, mode } => if let Some(l) = &o.link { let _ = l.out.send(ToServer::Setup { seed, relaxed, case, mode }); },
            RoomCmd::Again { game, era } => if let Some(l) = &o.link { let _ = l.out.send(ToServer::Again { game, era }); },
        }
    }
}

fn run(time: Res<Time<Real>>, server: Res<Server>, mut o: ResMut<Online>, mut s: ResMut<Session>, mut status: ResMut<NetStatus>, state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>, mut overlay: ResMut<Overlay>, mut stack: ResMut<OverlayStack>,
    mut local: MessageReader<Intent>, mut start: MessageWriter<StartGame>, mut out: MessageWriter<Authoritative>, set: Res<Settings>) {
    if !o.busy() { local.clear(); return; }
    #[cfg(target_arch = "wasm32")]
    pump();
    let o = &mut *o;
    let Err(why) = step(o, &server.0, time.delta_secs(), &mut s, &state, &mut local, &mut start, &mut out, &clean_name(&set.username)) else {
        let now = match o.seat.as_ref().filter(|_| o.open) {
            // Only the guest waits for Begin. The host needs the start button
            // both before and after the guest joins the lobby.
            Some(seat) if !seat.owner && !seat.began => NetStatus::Connecting,
            Some(_) if s.partner => NetStatus::Connected,
            Some(seat) => NetStatus::Room { code: seat.code.clone() },
            None => NetStatus::Connecting,
        };
        status.set_if_neq(now);
        return;
    };
    *o = default();
    (s.owner, s.partner, s.slot) = (false, false, None);
    s.crew.clear();
    if *state.get() == AppState::Victory { *status = NetStatus::Offline; return; } // never cut the finale short
    *status = NetStatus::Failed(why);
    if *state.get() != AppState::Menu { next.set(AppState::Menu); stack.clear(&mut overlay); }
}

/// One frame. `Err` = it is over, with the text for the player.
fn step(o: &mut Online, url: &str, dt: f32, s: &mut Session, state: &State<AppState>, local: &mut MessageReader<Intent>, start: &mut MessageWriter<StartGame>, out: &mut MessageWriter<Authoritative>, name: &str) -> Result<(), String> {
    if o.link.is_none() {
        o.retry -= dt;
        if o.retry <= 0.0 { o.link = Some(connect(url.into())); o.retry = 2.0; }
    }
    if o.linked { o.waited = 0.0; } else { o.waited += dt; }
    if o.seat.is_some() && !o.open { o.lost += dt; }
    if o.lost > GIVE_UP_SECS { return Err("The game server cannot be reached any more.".into()); }
    if let Some(l) = &o.link { while let Ok(e) = l.events.lock().unwrap().try_recv() { o.inbox.push_back(e); } }
    let say = |o: &Online, m: ToServer| if let Some(l) = &o.link { let _ = l.out.send(m); };
    let mut wrote = false; // the simulation has not caught up with what we handed it this frame
    while let Some(e) = o.inbox.pop_front() {
        match e {
            Event::Open => {
                o.linked = true;
                say(o, ToServer::Hello { version: version() });
                match &o.seat {
                    Some(seat) => { let game = (o.synced || seat.owner).then(|| match &o.first { Some(ToServer::Create { game, .. }) if !o.synced => game.clone(), _ => Box::new(s.game.clone()) }); say(o, ToServer::Rejoin { seat: seat.clone(), game, name: name.into() }); }
                    None => if let Some(m) = o.first.clone() { say(o, m); },
                }
            }
            Event::Lost(why) => {
                if o.seat.is_none() { return Err(why.into()); }
                (o.link, o.open, o.linked, s.partner) = (None, false, false, false);
                o.inbox.clear();
            }
            Event::Got(m) => match *m {
                ToPlayer::Refused { .. } => return Err("This copy of Cutaway and the game server do not match. Update the game and try again.".into()),
                ToPlayer::Denied(d) => return Err(d.text().into()),
                ToPlayer::Seat(seat) => { (s.owner, s.slot) = (seat.owner, Some(seat.slot)); if seat.began { o.lobby = None; } o.seat = Some(seat); (o.open, o.lost) = (true, 0.0); }
                ToPlayer::Lobby(lobby) => o.lobby = Some(lobby),
                ToPlayer::Partner(p) => if s.partner != p { s.partner = p; },
                ToPlayer::Crew(c) => if s.crew != c { s.crew = c; },
                // These need the earlier actions applied first, so they wait for the next frame.
                m @ (ToPlayer::Snapshot { .. } | ToPlayer::Check(_)) if wrote => { o.inbox.push_front(Event::Got(Box::new(m))); break; }
                ToPlayer::Snapshot { game, your_era } => {
                    // Coming back during the finale must not start it again.
                    if !(o.synced && *state.get() == AppState::Victory && game.chapter == Chapter::Victory) { start.write(StartGame { skip_intro: game.now >= INTRO_MS, game: *game, mode: Mode::Join, era: your_era }); }
                    (o.synced, o.resyncing, wrote) = (true, false, true);
                }
                ToPlayer::Applied(a, by) => if o.synced { out.write(Authoritative(a, by)); wrote = true; },
                ToPlayer::Check(h) => if o.synced && !o.resyncing && h != fingerprint(&s.game) { warn!("Our game diverged from the server's; asking for a fresh copy."); o.resyncing = true; say(o, ToServer::Resync); },
            },
        }
    }
    for i in local.read() { if o.synced && o.open && let Some(a) = sanitize(i.action.clone()) { say(o, ToServer::Intent(a)); } }
    Ok(())
}

// ---- the socket ----

const NO_SERVER: &str = "The game server does not answer. Check your internet connection, or try again in a minute.";
#[cfg(not(target_arch = "wasm32"))]
type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
#[cfg(target_arch = "wasm32")]
fn connect(url: String) -> Link { web::connect(url) }
#[cfg(target_arch = "wasm32")]
fn pump() { web::pump(); }
#[cfg(not(target_arch = "wasm32"))]
fn connect(url: String) -> Link {
    let (out, orders) = mpsc::channel();
    let (tell, events) = mpsc::channel();
    std::thread::spawn(move || {
        let why = match dial(&url) {
            Ok(ws) => { let _ = tell.send(Event::Open); talk(ws, &orders, &tell) }
            Err(e) => { warn!("Game server {url}: {e}"); NO_SERVER }
        };
        let _ = tell.send(Event::Lost(why));
    });
    Link { out, events: Mutex::new(events) }
}
#[cfg(not(target_arch = "wasm32"))]
fn tcp(ws: &Socket) -> Option<&TcpStream> { match ws.get_ref() { MaybeTlsStream::Plain(s) => Some(s), MaybeTlsStream::Rustls(s) => Some(&s.sock), _ => None } }
#[cfg(not(target_arch = "wasm32"))]
fn dial(url: &str) -> Result<Socket, String> {
    // rustls refuses to guess when a dependency brings in a second crypto backend, so name one.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    #[cfg(any(target_os = "ios", target_os = "android"))]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let uri: tungstenite::http::Uri = url.parse().map_err(|e| format!("bad address: {e}"))?;
    let host = uri.host().ok_or("bad address")?;
    let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("wss") { 443 } else { 80 });
    let mut last = "name not found".to_string();
    for a in (host.trim_matches(['[', ']']), port).to_socket_addrs().map_err(|e| e.to_string())? {
        match TcpStream::connect_timeout(&a, CONNECT) {
            Ok(tcp_stream) => {
                let ready = tcp_stream.set_nodelay(true).and_then(|_| tcp_stream.set_read_timeout(Some(WAKE))).and_then(|_| tcp_stream.set_write_timeout(Some(CONNECT)));
                ready.map_err(|e| e.to_string())?;
                let config = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE * 2)).max_frame_size(Some(MAX_MESSAGE * 2));
                let (ws, _) = tungstenite::client_tls_with_config(url, tcp_stream, Some(config), None).map_err(|e| e.to_string())?;
                // From here on reading gives up quickly, so that one thread can both listen and talk.
                tcp(&ws).ok_or("unknown stream")?.set_read_timeout(Some(Duration::from_millis(10))).map_err(|e| e.to_string())?;
                return Ok(ws);
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}
#[cfg(not(target_arch = "wasm32"))]
fn talk(mut ws: Socket, orders: &mpsc::Receiver<ToServer>, tell: &mpsc::Sender<Event>) -> &'static str {
    const LOST: &str = "The connection to the game server was lost.";
    let mut heard = Instant::now();
    loop {
        loop {
            match orders.try_recv() {
                Ok(m) => if serde_json::to_string(&m).map(|t| ws.send(Frame::text(t))).is_ok_and(|r| r.is_err()) { return LOST; },
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => { let _ = ws.close(None); let _ = ws.flush(); return LOST; }
            }
        }
        match ws.read() {
            Ok(f) => {
                heard = Instant::now();
                if let Frame::Text(t) = f { match serde_json::from_str(&t) { Ok(m) => if tell.send(Event::Got(Box::new(m))).is_err() { return LOST; }, Err(e) => { warn!("Unreadable message from the game server: {e}"); return LOST; } } }
            }
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
                let _ = ws.flush(); // answers to pings
                if heard.elapsed().as_secs() > SILENCE_SECS { return LOST; }
            }
            Err(_) => return LOST,
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use std::cell::RefCell;
    use wasm_bindgen::{JsCast, closure::Closure};
    use web_sys::{BinaryType, MessageEvent, WebSocket};

    thread_local! {
        static SOCK: RefCell<Option<WebSocket>> = const { RefCell::new(None) };
        static ORDERS: RefCell<Option<mpsc::Receiver<ToServer>>> = const { RefCell::new(None) };
        static TELL: RefCell<Option<mpsc::Sender<Event>>> = const { RefCell::new(None) };
    }

    pub fn connect(url: String) -> Link {
        close();
        let (out, orders) = mpsc::channel();
        let (tell, events) = mpsc::channel();
        ORDERS.with(|o| *o.borrow_mut() = Some(orders));
        TELL.with(|t| *t.borrow_mut() = Some(tell.clone()));
        match WebSocket::new(&url) {
            Ok(ws) => {
                ws.set_binary_type(BinaryType::Arraybuffer);
                let open = tell.clone();
                let onopen = Closure::<dyn FnMut()>::new(move || { let _ = open.send(Event::Open); });
                ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
                onopen.forget();
                let heard = tell.clone();
                let onmessage = Closure::<dyn FnMut(MessageEvent)>::new(move |ev: MessageEvent| {
                    if let Some(text) = ev.data().as_string() {
                        match serde_json::from_str(&text) {
                            Ok(m) => { let _ = heard.send(Event::Got(Box::new(m))); }
                            Err(e) => { warn!("Unreadable message from the game server: {e}"); let _ = heard.send(Event::Lost("The connection to the game server was lost.")); }
                        }
                    }
                });
                ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
                onmessage.forget();
                let lost = tell.clone();
                let onclose = Closure::<dyn FnMut()>::new(move || {
                    let _ = lost.send(Event::Lost("The connection to the game server was lost."));
                });
                ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
                onclose.forget();
                let fail = tell;
                let onerror = Closure::<dyn FnMut()>::new(move || {
                    let _ = fail.send(Event::Lost(NO_SERVER));
                });
                ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
                onerror.forget();
                SOCK.with(|s| *s.borrow_mut() = Some(ws));
            }
            Err(e) => {
                warn!("Game server {url}: {e:?}");
                let _ = tell.send(Event::Lost(NO_SERVER));
            }
        }
        Link { out, events: Mutex::new(events) }
    }

    pub fn pump() {
        SOCK.with(|s| {
            let sock = s.borrow();
            let Some(ws) = sock.as_ref() else { return };
            if ws.ready_state() != WebSocket::OPEN { return; }
            ORDERS.with(|o| {
                let orders = o.borrow();
                let Some(orders) = orders.as_ref() else { return };
                loop {
                    match orders.try_recv() {
                        Ok(m) => if let Ok(t) = serde_json::to_string(&m) { let _ = ws.send_with_str(&t); },
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => { let _ = ws.close(); break; }
                    }
                }
            });
        });
    }

    fn close() {
        SOCK.with(|s| { if let Some(ws) = s.borrow_mut().take() { let _ = ws.close(); } });
        ORDERS.with(|o| *o.borrow_mut() = None);
        TELL.with(|t| *t.borrow_mut() = None);
    }
}

#[cfg(test)]
mod tests {
    //! Whole headless games talking to the real server on localhost.
    use super::*;
    use crate::sim::Action;
    use bevy::state::app::StatesPlugin;
    use std::io::ErrorKind;

    struct Srv(Option<tokio::runtime::Runtime>, u16);
    fn serve(port: u16) -> Srv {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let l = rt.block_on(async { for _ in 0..60 { if let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", port)).await { return l; } tokio::time::sleep(Duration::from_millis(50)).await; } panic!("port stays busy") });
        let port = l.local_addr().unwrap().port();
        rt.spawn(cutaway_server::serve(l, cutaway_server::Config::default()));
        Srv(Some(rt), port)
    }
    impl Drop for Srv { fn drop(&mut self) { if let Some(rt) = self.0.take() { rt.shutdown_background(); } } }

    fn app(url: String) -> App {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, StatesPlugin, crate::core::plugin, crate::net::plugin, plugin)).insert_resource(Server(url)).insert_resource(crate::settings::Settings::default());
        a.finish();
        a.cleanup();
        a
    }
    fn local(port: u16) -> App { app(format!("ws://127.0.0.1:{port}{PATH}")) }
    fn s(a: &App) -> &Session { a.world().resource() }
    fn status(a: &App) -> NetStatus { a.world().resource::<NetStatus>().clone() }
    fn state(a: &App) -> AppState { *a.world().resource::<State<AppState>>().get() }
    fn until(what: &str, apps: &mut [&mut App], done: impl Fn(&[&mut App]) -> bool) {
        let t = Instant::now();
        while !done(apps) { assert!(t.elapsed() < Duration::from_secs(25), "timed out: {what}; {:?}", apps.iter().map(|a| (status(a), state(a))).collect::<Vec<_>>()); for a in apps.iter_mut() { a.update(); } std::thread::sleep(Duration::from_millis(1)); }
    }
    fn play(a: &mut App, b: &mut App, stop: impl Fn(&Game) -> bool) {
        let t = Instant::now();
        let mut last: [Option<((Era, Action), Instant)>; 2] = [None, None];
        while !(stop(&s(a).game) && stop(&s(b).game)) {
            assert!(t.elapsed() < Duration::from_secs(50), "stuck at {:?}", s(a).game.solve());
            for (n, x) in [&mut *a, &mut *b].into_iter().enumerate() {
                if let Some(act) = s(x).game.solve() && act.0 == s(x).era && last[n].as_ref().is_none_or(|l| l.0 != act || l.1.elapsed() > Duration::from_millis(150)) {
                    last[n] = Some((act.clone(), Instant::now()));
                    x.world_mut().write_message(Intent { era: act.0, action: act.1 });
                }
                x.update();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn failed(a: &App, with: &str) -> bool { matches!(status(a), NetStatus::Failed(t) if t.contains(with)) }

    #[test] fn code_restart_finale_and_another_shift() {
        let server = serve(0);
        let port = server.1;
        let (mut a, mut b) = (local(port), local(port));
        a.world_mut().write_message(RoomCmd::Create { game: Box::new(Game::new(31)), era: Some(Era::Archivist) });
        until("a code", &mut [&mut a], |x| matches!(status(x[0]), NetStatus::Room { .. }));
        let NetStatus::Room { code } = status(&a) else { unreachable!() };
        b.world_mut().write_message(RoomCmd::Join { code: code.clone() });
        until("colleague in the lobby", &mut [&mut a, &mut b], |x| s(x[0]).partner);
        assert_eq!(status(&a), NetStatus::Connected, "host must still see Enter the manor");
        assert_eq!((state(&a), state(&b), status(&b)), (AppState::Menu, AppState::Menu, NetStatus::Connecting));
        a.world_mut().write_message(RoomCmd::Begin);
        until("the game", &mut [&mut a, &mut b], |x| x.iter().all(|x| state(x) == AppState::Intro && status(x) == NetStatus::Connected));
        assert!(s(&a).owner && !s(&b).owner && s(&a).era == Era::Archivist && s(&b).era == Era::Curator);
        play(&mut a, &mut b, |g| g.chapter != Chapter::Study);
        // The server restarts and has forgotten everything.
        drop(server);
        until("cut off", &mut [&mut a, &mut b], |x| x.iter().all(|x| status(x) == NetStatus::Connecting));
        assert!(state(&a) != AppState::Menu && !s(&a).partner);
        let _server = serve(port);
        until("back", &mut [&mut a, &mut b], |x| x.iter().all(|x| status(x) == NetStatus::Connected));
        assert_eq!(s(&a).game.chapter, Chapter::Clocktower);
        assert_eq!(a.world().resource::<Online>().seat.as_ref().unwrap().code, code);
        play(&mut a, &mut b, |g| g.chapter == Chapter::Victory);
        // Either player opens the next shift, roles swapped.
        b.world_mut().write_message(RoomCmd::Again { game: Box::new(Game::new(32)), era: Era::Archivist });
        until("another shift", &mut [&mut a, &mut b], |x| x.iter().all(|x| s(x).game.seed == 32 && s(x).game.chapter == Chapter::Study));
        assert!(s(&a).era == Era::Curator && s(&b).era == Era::Archivist);
        // Leaving for the menu frees the seat and leaves no error behind.
        b.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Menu);
        until("alone", &mut [&mut a, &mut b], |x| matches!(status(x[0]), NetStatus::Room { .. }) && status(x[1]) == NetStatus::Offline);
    }
    #[test] fn explains_what_went_wrong() {
        let server = serve(0);
        let mut a = local(server.1);
        a.world_mut().write_message(RoomCmd::Join { code: "GOOSE-MOTH-100".into() });
        until("wrong code", &mut [&mut a], |x| failed(x[0], "no game with that code"));
        // TLS against something that does not speak it, and nobody listening: errors, never a crash.
        for url in [format!("wss://127.0.0.1:{}{PATH}", server.1), "ws://127.0.0.1:9/play".into(), "nonsense".into()] {
            let mut b = app(url);
            b.world_mut().write_message(RoomCmd::Create { game: Box::new(Game::new(1)), era: Some(Era::Curator) });
            until("no server", &mut [&mut b], |x| failed(x[0], "does not answer"));
        }
    }
    #[test] fn waking_hint_stays_off_until_the_handshake_is_slow() {
        let hang = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = hang.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held = Vec::new();
            hang.set_nonblocking(true).ok();
            loop {
                match hang.accept() {
                    Ok((s, _)) => held.push(s),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(20)),
                    Err(_) => break,
                }
            }
        });
        let mut a = app(format!("ws://127.0.0.1:{port}{PATH}"));
        a.world_mut().write_message(RoomCmd::Create { game: Box::new(Game::new(1)), era: Some(Era::Curator) });
        a.update();
        assert!(!a.world().resource::<Online>().waking(), "a short wait still looks like loading");
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs_f32(WAKE_HINT + 0.3) {
            a.update();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(a.world().resource::<Online>().waking(), "a silent server should look asleep");
        assert_eq!(status(&a), NetStatus::Connecting);
    }
}
