//! Cutaway's online game server. `rooms.rs` holds the games; this file is the network around them.
pub mod live;
pub mod rooms;
pub mod web;
use axum::{Router, extract::{State, WebSocketUpgrade, ws::{Message, WebSocket}}, response::Response, routing::get};
use cutaway_sim::wire::*;
use futures_util::{SinkExt, StreamExt};
use rooms::{Conn, Live, Rooms, json};
use std::{sync::{Arc, Mutex, MutexGuard, atomic::{AtomicU64, AtomicUsize, Ordering}}, time::{Duration, Instant}};
use tokio::{net::TcpListener, sync::mpsc, time::{interval, sleep, timeout}};

#[derive(Clone, Copy, Debug)]
pub struct Config { pub max_rooms: usize, pub max_players: usize, /// how long a room waits for its players to come back
    pub keep_empty: Duration }
impl Default for Config { fn default() -> Self { Self { max_rooms: 1000, max_players: 3000, keep_empty: Duration::from_secs(30 * 60) } } }

/// Messages waiting for one player. More means they stopped reading.
const QUEUE: usize = 256;
const HELLO: Duration = Duration::from_secs(10);
/// Actions per second (sustained) and burst; the rest is ignored.
const RATE: f32 = 20.0;
const BURST: f32 = 40.0;
const WRONG_CODES: u32 = 8;

pub(crate) struct Server { rooms: Mutex<Rooms>, next: AtomicU64, online: AtomicUsize, config: Config, started: Instant }
impl Server {
    fn rooms(&self) -> MutexGuard<'_, Rooms> { self.rooms.lock().unwrap_or_else(|e| e.into_inner()) }
    pub(crate) fn live(&self) -> Live { self.rooms().live(self.online.load(Ordering::Relaxed), self.started.elapsed(), self.config.max_rooms, self.config.max_players) }
}
/// Leaves the room however the connection ends.
struct Present<'a>(&'a Server, Conn);
impl Drop for Present<'_> { fn drop(&mut self) { self.0.rooms().leave(self.1); self.0.online.fetch_sub(1, Ordering::Relaxed); } }

pub async fn serve(listener: TcpListener, config: Config) -> std::io::Result<()> {
    let s = Arc::new(Server { rooms: Mutex::new(Rooms::new(config.max_rooms, config.keep_empty)), next: AtomicU64::new(1), online: AtomicUsize::new(0), config, started: Instant::now() });
    let clock = s.clone();
    let ticking = tokio::spawn(async move { let mut i = interval(Duration::from_millis(200)); i.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay); loop { i.tick().await; clock.rooms().tick(); } });
    let app = Router::new()
        .route("/", get(|| async { "Cutaway server: running\n" }))
        .route("/health", get(|| async { "ok" }))
        .route("/live", get(live::page))
        .route("/live.json", get(live::snapshot))
        .route("/live/events", get(live::events))
        .route("/web", get(web::redirect))
        .route("/web/", get(web::file))
        .route("/web/{*path}", get(web::file))
        .route(PATH, get(upgrade))
        .with_state(s);
    let r = axum::serve(listener, app).await;
    ticking.abort();
    r
}
async fn upgrade(State(s): State<Arc<Server>>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(MAX_MESSAGE).max_frame_size(MAX_MESSAGE).on_upgrade(move |socket| async move { player(&s, socket).await })
}

async fn player(s: &Server, socket: WebSocket) {
    let conn = s.next.fetch_add(1, Ordering::Relaxed);
    let full = s.online.fetch_add(1, Ordering::Relaxed) >= s.config.max_players;
    let _present = Present(s, conn);
    let (mut tx, mut rx) = socket.split();
    let (out, mut queue) = mpsc::channel(QUEUE);
    // The rooms (once seated) and `out` hold the queue's senders. When both are gone the player was dropped.
    let write = async {
        let mut ping = interval(Duration::from_secs(SILENCE_SECS / 3));
        loop {
            let m = tokio::select! { m = queue.recv() => match m { Some(m) => Message::Text(m), None => break }, _ = ping.tick() => Message::Ping(Default::default()) };
            // A stuck connection must not hold its seat.
            if !matches!(timeout(HELLO, tx.send(m)).await, Ok(Ok(()))) { return; }
        }
        let _ = timeout(HELLO, tx.close()).await;
    };
    let read = async move {
        let mut out = Some(out);
        let say = |out: &Option<rooms::Out>, m: ToPlayer| { if let Some(o) = out { let _ = o.try_send(json(&m)); } };
        if full { say(&out, ToPlayer::Denied(Deny::ServerFull)); return; }
        // The answer to our first ping may overtake the hello.
        let hello = async { loop { match next(&mut rx).await { Some(ToServer::Idle) => {} m => break m } } };
        match timeout(HELLO, hello).await {
            Ok(Some(ToServer::Hello { version: v })) if v == version() => {}
            Ok(Some(ToServer::Hello { .. })) => { say(&out, ToPlayer::Refused { version: version() }); return; }
            _ => return,
        }
        let (mut tokens, mut at, mut wrong) = (BURST, Instant::now(), 0);
        while let Ok(Some(m)) = timeout(Duration::from_secs(SILENCE_SECS), next(&mut rx)).await {
            tokens = (tokens + at.elapsed().as_secs_f32() * RATE).min(BURST);
            at = Instant::now();
            if tokens < 1.0 { sleep(Duration::from_millis(5)).await; continue; }
            tokens -= if matches!(m, ToServer::Intent(_) | ToServer::Idle) { 1.0 } else { 5.0 };
            let done = match m {
                ToServer::Hello { .. } | ToServer::Idle => Ok(()),
                ToServer::Create { game, name, era } => match &out { Some(o) => s.rooms().create(*game, name, era, conn, o.clone()), None => Ok(()) },
                ToServer::Join { code, name } => match &out { Some(o) => s.rooms().join(&code, name, conn, o.clone()), None => Ok(()) },
                ToServer::Rejoin { seat, game, name } => match &out { Some(o) => s.rooms().rejoin(seat, game.map(|g| *g), name, conn, o.clone()), None => Ok(()) },
                m => s.rooms().act(conn, m),
            };
            match done {
                Ok(()) => if s.rooms().is_seated(conn) { out = None; } else if out.is_none() { return; },
                Err(Deny::NoSuchRoom) => {
                    wrong += 1;
                    sleep(Duration::from_millis(400)).await; // guessing codes must be slow
                    if wrong >= WRONG_CODES { say(&out, ToPlayer::Denied(Deny::TooManyTries)); return; }
                    say(&out, ToPlayer::Denied(Deny::NoSuchRoom));
                }
                Err(e) => { say(&out, ToPlayer::Denied(e)); return; }
            }
        }
    };
    // Whoever finishes first ends the connection, but a goodbye already queued still goes out.
    tokio::pin!(write);
    tokio::select! { _ = &mut write => {}, _ = read => { s.rooms().leave(conn); write.await } }
}
/// The next message; None once the connection is over or talks nonsense.
async fn next(rx: &mut futures_util::stream::SplitStream<WebSocket>) -> Option<ToServer> {
    match rx.next().await?.ok()? {
        Message::Text(t) => serde_json::from_str(&t).ok(),
        Message::Pong(_) | Message::Ping(_) => Some(ToServer::Idle),
        _ => None,
    }
}
