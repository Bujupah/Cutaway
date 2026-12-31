//! Online co-op over Lightyear (UDP + netcode). The host is authoritative; only `Action`s cross the wire, plus one snapshot
//! of the whole `Game` on join (and again whenever the host replaces its game). (Owner: net agent.)
//!
//! Wire protocol, one reliable ordered channel:
//!   guest -> host  `Hello{version}`, `Intent(action)`, `Resync`
//!   host -> guest  `Refused{version}` | `Welcome{version}`, `Snapshot`, then `Applied(stamped)` for everything the host
//!                  applies, and now and then `Check(hash)` so that a diverged guest can ask for a fresh snapshot.
//! Snapshots are larger than a packet; Lightyear splits and reassembles them.
//!
//! SECURITY: this is for LAN / port-forwarded play with a friend. The netcode key is a constant compiled into the game, so
//! packets are protected against accidents and strangers' noise, but this is NOT secret-grade authentication or privacy: anybody
//! with the game who can reach the port can take the free seat. Guest input is therefore treated as hostile (see `sanitize`).
use crate::core::{AppState, Authoritative, Flow, GameReset, Intent, Mode, Overlay, OverlayStack, Session, StartGame};
use crate::sim::{Action, Era, Game, Stamped, wire::{fingerprint, sanitize}};
use bevy::prelude::*;
use lightyear::prelude::client::{NetcodeClient, NetcodeClientPlugin, NetcodeConfig as ClientNetcodeConfig};
use lightyear::prelude::server::{ClientOf, NetcodeConfig as ServerNetcodeConfig, NetcodeServer, ServerPlugins, ServerUdpIo, Start, Stop};
use lightyear::prelude::{
    AppChannelExt, AppMessageExt, Authentication, ChannelMode, ChannelSettings, Client, Connect, Connected, ConnectionSystems, Disconnect, Disconnected,
    DisconnectedReason, Link, LinkOf, LocalAddr, MessageReceiver, MessageSender, NetworkDirection, PeerAddr, ReliableSettings, UdpIo,
};
use lightyear::transport::plugin::TransportSystems;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hasher};
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::sync::{Mutex, mpsc};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 5924;
/// Bump whenever `Action`, `Game` or the messages below change shape.
const VERSION: u32 = 3;
const PROTOCOL_ID: u64 = 0x4355_5441_5741_5931; // "CUTAWAY1". Constant on purpose: version mismatches get a polite answer instead of silence.
const KEY: [u8; 32] = *b"Cutaway: two eras one brain cell";
/// A silent peer is dropped after this long. Also covers slow loading frames.
const TIMEOUT_SECS: i32 = 8;
/// How long a guest waits for the host to answer at all.
const CONNECT_SECS: f32 = 8.0;
const HELLO_SECS: f32 = 5.0;
const CHECK_SECS: f32 = 5.0;
/// Guest actions per second (sustained) and burst size.
const RATE: f32 = 20.0;
const BURST: f32 = 40.0;
/// A game younger than this still shows the guest the intro.
const INTRO_MS: u64 = 5000;
/// Frames a closing connection lives on so that its goodbye packets get out.
const CLOSING_FRAMES: u8 = 4;

#[derive(Message, Clone, Debug)]
pub enum NetCmd {
    /// Listen; the current Session/StartGame game is what guests receive. Port 0 picks a free one (see `NetStatus::Hosting`).
    Host { port: u16, host_era: Era },
    /// "ip", "ip:port" or "hostname[:port]".
    Join { address: String },
    Disconnect,
}
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum NetStatus { #[default] Offline, Hosting { port: u16, lan_ip: String }, /// our seat in a room on the server; the other one is free (see online.rs)
    Room { code: String }, Connecting, Connected, Failed(String) }

/// The direct (UDP) connection's systems. online.rs runs after them.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)] pub struct NetSet;
struct Wire;
#[derive(Serialize, Deserialize, Clone, Debug)]
enum ToHost { /// Keep first and unchanged: every version must be able to read it.
    Hello { version: u32 }, Intent(Action), Resync }
#[derive(Serialize, Deserialize, Clone, Debug)]
enum ToGuest { /// Keep first and unchanged: every version must be able to read it.
    Refused { version: u32 }, Welcome { version: u32 }, Snapshot { game: Box<Game>, your_era: Era }, Applied(Stamped), Check(u64) }

#[derive(Resource, Default)]
struct Net { role: Role, /// connections saying goodbye, with frames left
    closing: Vec<(Entity, u8)>, /// next Host/Join, started once `closing` is empty (it may want the same port)
    pending: Option<NetCmd> }
#[derive(Default)]
enum Role { #[default] Offline, Host(Host), Join(Join) }
struct Host { server: Entity, era: Era, guest: Option<Guest>, entered: bool }
struct Guest { link: Entity, hello: bool, refused: bool, synced: bool, age: f32, tokens: f32, check: f32, resync_wait: f32 }
#[derive(Default)]
struct Join { client: Option<Entity>, lookup: Option<Mutex<mpsc::Receiver<Result<SocketAddr, String>>>>, age: f32, linked: bool, welcomed: bool, synced: bool, entered: bool, resyncing: bool, inbox: VecDeque<ToGuest> }

impl Net {
    /// Say goodbye and forget the current connection.
    fn leave(&mut self, commands: &mut Commands) {
        match std::mem::take(&mut self.role) {
            Role::Offline => {}
            Role::Host(h) => { commands.trigger(Stop { entity: h.server }); self.closing.push((h.server, CLOSING_FRAMES)); }
            Role::Join(j) => if let Some(e) = j.client { commands.trigger(Disconnect { entity: e }); self.closing.push((e, CLOSING_FRAMES)); }
        }
    }
}

pub fn plugin(app: &mut App) {
    // Only what a message-only game needs. `ClientPlugins` is left out deliberately: it would steer `Time<Virtual>` to follow the server.
    // The tick is Bevy's own default fixed timestep, so nobody else notices it.
    app.add_plugins((ServerPlugins { tick_duration: Duration::from_micros(15_625) }, NetcodeClientPlugin));
    app.add_channel::<Wire>(ChannelSettings {
        mode: ChannelMode::OrderedReliable(ReliableSettings { rtt_resend_factor: 1.5, rtt_resend_min_delay: Duration::from_millis(100) }),
        ..default()
    }).add_direction(NetworkDirection::Bidirectional);
    app.register_message::<ToHost>().add_direction(NetworkDirection::ClientToServer);
    app.register_message::<ToGuest>().add_direction(NetworkDirection::ServerToClient);
    app.add_message::<NetCmd>().init_resource::<NetStatus>().init_resource::<Net>()
        .add_systems(PreUpdate, drop_guest_fragments.after(ConnectionSystems::Receive).before(TransportSystems::Receive))
        .add_systems(Update, (run_commands, host_receive, join_receive).chain().in_set(Flow::Net).in_set(NetSet))
        .add_systems(Update, host_send.after(Flow::Apply).before(Flow::React));
}

// ---- Commands ----

fn run_commands(mut cmds: MessageReader<NetCmd>, mut net: ResMut<Net>, mut status: ResMut<NetStatus>, mut s: ResMut<Session>, state: Res<State<AppState>>, mut commands: Commands) {
    for c in cmds.read() {
        net.leave(&mut commands);
        if s.partner { s.partner = false; }
        *status = match c { NetCmd::Join { .. } => NetStatus::Connecting, _ => NetStatus::Offline };
        net.pending = (!matches!(c, NetCmd::Disconnect)).then(|| c.clone());
    }
    // Leaving to the menu, or starting another kind of game, without a `Disconnect` still ends the connection.
    let in_menu = *state.get() == AppState::Menu;
    let gone = match &mut net.role {
        Role::Offline => false,
        Role::Host(h) => { h.entered |= !in_menu && s.mode == Mode::Host; h.entered && (in_menu || s.mode != Mode::Host) }
        Role::Join(j) => { j.entered |= !in_menu && s.mode == Mode::Join; j.entered && (in_menu || s.mode != Mode::Join) }
    };
    if gone { net.leave(&mut commands); s.partner = false; *status = NetStatus::Offline; }

    net.closing.retain_mut(|(e, frames)| {
        *frames -= 1;
        if *frames == 0 { commands.entity(*e).try_despawn(); }
        *frames > 0
    });
    if !net.closing.is_empty() { return; }
    match net.pending.take() {
        Some(NetCmd::Host { port, host_era }) => match free_port(port) {
            Ok(port) => {
                let config = ServerNetcodeConfig { max_clients: 1, client_timeout_secs: TIMEOUT_SECS, protocol_id: PROTOCOL_ID, private_key: KEY,
                    server_addr_check: false, // we listen on 0.0.0.0, guests dial our real address
                    ..default() };
                let server = commands.spawn((Name::new("Net host"), NetcodeServer::new(config), LocalAddr((Ipv4Addr::UNSPECIFIED, port).into()), ServerUdpIo)).id();
                commands.trigger(Start { entity: server });
                net.role = Role::Host(Host { server, era: host_era, guest: None, entered: false });
                *status = NetStatus::Hosting { port, lan_ip: lan_ip() };
            }
            Err(e) => *status = NetStatus::Failed(if e.kind() == std::io::ErrorKind::AddrInUse { format!("Port {port} is already in use. Is another Cutaway hosting on this machine?") } else { format!("Could not open port {port}: {e}.") }),
        },
        Some(NetCmd::Join { address }) => match parse_address(&address) {
            Ok(target) => {
                // Name lookups can block for seconds, so they get their own thread.
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let found = target.to_socket_addrs().ok().and_then(|mut a| a.find(SocketAddr::is_ipv4));
                    let _ = tx.send(found.ok_or_else(|| format!("No machine called \"{}\" was found. Check the address.", target.0)));
                });
                net.role = Role::Join(Join { lookup: Some(Mutex::new(rx)), ..default() });
            }
            Err(e) => *status = NetStatus::Failed(e),
        },
        _ => {}
    }
}

/// Lightyear only logs bind errors, so try first to give the player a proper message.
fn free_port(port: u16) -> std::io::Result<u16> { Ok(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?.local_addr()?.port()) }

/// The address other machines on the network reach us at. "Connecting" UDP sends nothing, it only picks a route.
fn lan_ip() -> String {
    let via = |target: &str| {
        let s = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        s.connect((target, 9)).ok()?;
        s.local_addr().ok().map(|a| a.ip()).filter(|ip| !ip.is_unspecified() && !ip.is_loopback())
    };
    ["8.8.8.8", "192.168.255.254", "10.255.255.254"].into_iter().find_map(via).map_or_else(|| "127.0.0.1".into(), |ip| ip.to_string())
}

fn parse_address(text: &str) -> Result<(String, u16), String> {
    let t = text.trim();
    if t.is_empty() { return Err("Type the host's address first, for example 192.168.1.20.".into()); }
    if t.matches(':').count() > 1 { return Err("IPv6 addresses are not supported. Ask the host for the IPv4 address.".into()); }
    let (name, port) = match t.split_once(':') { Some((n, p)) => (n, p.parse().ok().filter(|p| *p != 0)), None => (t, Some(DEFAULT_PORT)) };
    let Some(port) = port else { return Err("The part after \":\" must be a port number from 1 to 65535.".into()) };
    if name.is_empty() || name.len() > 253 || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) { return Err("That does not look like an address. Try something like 192.168.1.20.".into()); }
    Ok((name.into(), port))
}

// ---- Host ----

/// Everything a guest legitimately sends fits in one packet. Fragments would let it make us reserve any amount of memory, so
/// they are dropped before Lightyear reassembles them. The first byte of a decrypted packet is Lightyear's `PacketType`.
fn drop_guest_fragments(mut links: Query<&mut Link, With<LinkOf>>) {
    let fragment = |p: &[u8]| matches!(p.first(), Some(1 | 3));
    for mut link in &mut links {
        if link.recv.len() == 0 { continue; }
        let keep: Vec<_> = link.recv.drain().filter(|p| !fragment(p)).collect();
        for p in keep { link.recv.push_raw(p); }
    }
}

type GuestLinks<'w, 's> = Query<'w, 's, (Entity, &'static mut MessageSender<ToGuest>, Option<&'static mut MessageReceiver<ToHost>>), (With<ClientOf>, With<Connected>)>;

fn host_receive(time: Res<Time<Real>>, mut net: ResMut<Net>, mut s: ResMut<Session>, mut links: GuestLinks, mut intents: MessageWriter<Intent>, mut commands: Commands) {
    let Role::Host(h) = &mut net.role else { return };
    if h.guest.as_ref().is_some_and(|g| !links.contains(g.link)) { h.guest = None; s.partner = false; }
    if h.guest.is_none() {
        h.guest = links.iter().next().map(|(link, ..)| Guest { link, hello: false, refused: false, synced: false, age: 0.0, tokens: BURST, check: 0.0, resync_wait: 0.0 });
    }
    let Some(g) = &mut h.guest else { return };
    let Ok((_, mut tx, rx)) = links.get_mut(g.link) else { return };
    let dt = time.delta_secs();
    g.age += dt;
    g.resync_wait -= dt;
    g.tokens = (g.tokens + dt * RATE).min(BURST);
    for m in rx.into_iter().flat_map(|r| r.into_inner().receive()) {
        match m {
            ToHost::Hello { version } if !g.hello && !g.refused => {
                g.age = 0.0;
                if version == VERSION { g.hello = true; tx.send::<Wire>(ToGuest::Welcome { version: VERSION }); }
                else { g.refused = true; tx.send::<Wire>(ToGuest::Refused { version: VERSION }); }
            }
            ToHost::Intent(a) if g.synced && g.tokens >= 1.0 => {
                g.tokens -= 1.0;
                if let Some(action) = sanitize(a) { intents.write(Intent { era: h.era.other(), action }); }
            }
            ToHost::Resync if g.synced && g.resync_wait <= 0.0 => { warn!("The guest's game diverged; sending it again."); g.resync_wait = CHECK_SECS; g.synced = false; }
            _ => {}
        }
    }
    // Refused guests leave by themselves, silent ones do not. Either way the seat must not stay blocked.
    if !g.hello && g.age > HELLO_SECS {
        commands.entity(g.link).insert(Disconnected { reason: DisconnectedReason::UserRequested(None) }).try_despawn();
        h.guest = None;
    }
}

/// Runs right after the simulation, so `Session.game` includes exactly the `Authoritative`s read here.
fn host_send(time: Res<Time<Real>>, mut net: ResMut<Net>, mut s: ResMut<Session>, state: Res<State<AppState>>, mut links: GuestLinks, mut applied: MessageReader<Authoritative>, mut resets: MessageReader<GameReset>) {
    let reset = resets.read().count() > 0;
    let guest = match &mut net.role { Role::Host(h) if s.mode == Mode::Host && *state.get() != AppState::Menu => { h.era = s.era; h.guest.as_mut().filter(|g| g.hello) } _ => None };
    let Some((g, (_, mut tx, _))) = guest.and_then(|g| { let l = links.get_mut(g.link).ok()?; Some((g, l)) }) else { applied.clear(); return };
    if reset || !g.synced {
        applied.clear();
        g.synced = true;
        g.check = 0.0;
        tx.send::<Wire>(ToGuest::Snapshot { game: Box::new(s.game.clone()), your_era: s.era.other() });
        if !s.partner { s.partner = true; }
        return;
    }
    for a in applied.read() { tx.send::<Wire>(ToGuest::Applied(a.0.clone())); }
    g.check += time.delta_secs();
    if g.check > CHECK_SECS { g.check = 0.0; tx.send::<Wire>(ToGuest::Check(fingerprint(&s.game))); }
}

// ---- Guest ----

fn new_client(addr: SocketAddr, commands: &mut Commands) -> Result<Entity, String> {
    let auth = Authentication::Manual { server_addr: addr, client_id: std::hash::RandomState::new().build_hasher().finish(), private_key: KEY, protocol_id: PROTOCOL_ID };
    // Tokens never expire: the two machines' clocks may disagree by any amount.
    let config = ClientNetcodeConfig { client_timeout_secs: TIMEOUT_SECS, token_expire_secs: -1, ..default() };
    let client = NetcodeClient::new(auth, config).map_err(|e| format!("Could not start the connection: {e}."))?;
    let e = commands.spawn((Name::new("Net guest"), client, LocalAddr((Ipv4Addr::UNSPECIFIED, 0).into()), PeerAddr(addr), UdpIo::default())).id();
    commands.trigger(Connect { entity: e });
    Ok(e)
}

type HostLinks<'w, 's> = Query<'w, 's, (&'static mut MessageSender<ToHost>, Option<&'static mut MessageReceiver<ToGuest>>, Has<Connected>, Option<&'static Disconnected>), With<Client>>;

fn join_receive(time: Res<Time<Real>>, mut net: ResMut<Net>, mut status: ResMut<NetStatus>, mut s: ResMut<Session>, state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>, mut overlay: ResMut<Overlay>, mut stack: ResMut<OverlayStack>,
    mut links: HostLinks, mut local: MessageReader<Intent>, mut start: MessageWriter<StartGame>, mut out: MessageWriter<Authoritative>, mut commands: Commands) {
    let Role::Join(j) = &mut net.role else { local.clear(); return };
    let Err(why) = join_step(j, time.delta_secs(), &mut status, &mut s, &mut links, &mut local, &mut start, &mut out, &mut commands) else { return };
    net.leave(&mut commands);
    s.partner = false;
    if *state.get() == AppState::Victory { *status = NetStatus::Offline; return; } // the host closing the game must not cut the finale short
    *status = NetStatus::Failed(why);
    if *state.get() != AppState::Menu { next.set(AppState::Menu); stack.clear(&mut overlay); }
}

/// One frame as a guest. `Err` = the connection is over, with the text for the player.
fn join_step(j: &mut Join, dt: f32, status: &mut NetStatus, s: &mut Session, links: &mut HostLinks, local: &mut MessageReader<Intent>, start: &mut MessageWriter<StartGame>, out: &mut MessageWriter<Authoritative>, commands: &mut Commands) -> Result<(), String> {
    const NO_ANSWER: &str = "No answer from the host. Check the address, that they are hosting, and that their firewall lets Cutaway through.";
    j.age += dt;
    if let Some(rx) = &j.lookup {
        let found = rx.lock().unwrap().try_recv();
        match found {
            Ok(addr) => { j.client = Some(new_client(addr?, commands)?); j.lookup = None; j.age = 0.0; }
            Err(_) if j.age > CONNECT_SECS => return Err("Looking up that name took too long. Try the host's IP address instead.".into()),
            Err(_) => {}
        }
        local.clear();
        return Ok(());
    }
    let Some((mut tx, rx, connected, gone)) = j.client.and_then(|e| links.get_mut(e).ok()) else { return Err("The connection was lost.".into()) };
    for m in rx.into_iter().flat_map(|r| r.into_inner().receive()) { j.inbox.push_back(m); }
    if connected && !j.linked { j.linked = true; j.age = 0.0; tx.send::<Wire>(ToHost::Hello { version: VERSION }); }

    let mut wrote = false; // the simulation has not caught up with what we handed it this frame
    while let Some(m) = j.inbox.pop_front() {
        match m {
            ToGuest::Refused { version } => return Err(format!("The host runs a different version of Cutaway (theirs {version}, yours {VERSION}). Update both and try again.")),
            ToGuest::Welcome { version } if version != VERSION => return Err("The host runs a different version of Cutaway. Update both and try again.".into()),
            ToGuest::Welcome { .. } => j.welcomed = true,
            // Both of these need the earlier actions applied first, so they wait for the next frame.
            m @ (ToGuest::Snapshot { .. } | ToGuest::Check(_)) if wrote => { j.inbox.push_front(m); break; }
            ToGuest::Snapshot { game, your_era } => {
                start.write(StartGame { skip_intro: game.now >= INTRO_MS, game: *game, mode: Mode::Join, era: your_era });
                (j.synced, j.resyncing, wrote) = (true, false, true);
                s.partner = true;
                *status = NetStatus::Connected;
            }
            ToGuest::Applied(a) => if j.synced { out.write(Authoritative(a, None)); wrote = true; },
            ToGuest::Check(hash) => if j.synced && !j.resyncing && hash != fingerprint(&s.game) { warn!("Our game diverged from the host's; asking for a fresh copy."); j.resyncing = true; tx.send::<Wire>(ToHost::Resync); },
        }
    }
    for i in local.read() { if j.synced && let Some(a) = sanitize(i.action.clone()) { tx.send::<Wire>(ToHost::Intent(a)); } }

    if let Some(Disconnected { reason }) = gone {
        let detail = match reason { DisconnectedReason::TransportError(t) => t.as_str(), _ => "" };
        return Err(match detail {
            "ConnectionDenied" => "That game already has two players. If you just dropped out, wait a few seconds and try again.",
            _ if !j.linked => NO_ANSWER,
            "ConnectionTimedOut" => "Lost contact with the host.",
            _ => "The host closed the game.",
        }.into());
    }
    // After the welcome we may wait as long as the host likes: they could still be in the menu.
    if !j.welcomed && j.age > CONNECT_SECS { return Err(NO_ANSWER.into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    //! Real sockets on localhost, two or three whole headless apps in one process. Time is stepped by hand (16 ms a frame) so that
    //! minutes of play take seconds, except in `real_clock_join`.
    use super::*;
    use crate::sim::{Chapter, PingIcon, PropId};
    use bevy::state::app::StatesPlugin;
    use bevy::time::TimeUpdateStrategy;

    const FRAME: Duration = Duration::from_millis(16);
    /// Actions of each era that this peer has applied (host clock ticks not counted).
    #[derive(Resource, Default)] struct Seen([usize; 2], /// times the game was replaced
        usize);
    fn see(mut r: MessageReader<Authoritative>, mut resets: MessageReader<GameReset>, mut seen: ResMut<Seen>) { seen.1 += resets.read().count(); for a in r.read() { if a.0.action != Action::Tick { seen.0[a.0.era.idx()] += 1; } } }

    fn app(manual: bool) -> App {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, StatesPlugin, crate::core::plugin, plugin)).init_resource::<Seen>().add_systems(Update, see.in_set(Flow::React));
        if manual { a.insert_resource(TimeUpdateStrategy::ManualDuration(FRAME)); }
        a.finish();
        a.cleanup();
        a
    }
    fn game(a: &App) -> &Game { &a.world().resource::<Session>().game }
    fn session(a: &App) -> &Session { a.world().resource() }
    fn status(a: &App) -> NetStatus { a.world().resource::<NetStatus>().clone() }
    fn state(a: &App) -> AppState { *a.world().resource::<State<AppState>>().get() }
    fn cmd(a: &mut App, c: NetCmd) { a.world_mut().write_message(c); }
    fn act(a: &mut App, action: Action) { let era = session(a).era; a.world_mut().write_message(Intent { era, action }); }
    fn step(apps: &mut [&mut App]) { for a in apps.iter_mut() { a.update(); } std::thread::sleep(Duration::from_micros(300)); }
    /// Step until `done`, or fail after `secs` of game time.
    fn until(what: &str, secs: f32, apps: &mut [&mut App], done: impl Fn(&[&mut App]) -> bool) {
        for _ in 0..(secs / FRAME.as_secs_f32()) as usize { if done(apps) { return; } step(apps); }
        panic!("timed out: {what}; statuses {:?}", apps.iter().map(|a| status(a)).collect::<Vec<_>>());
    }
    fn failed(a: &App, with: &str) -> bool { matches!(status(a), NetStatus::Failed(t) if t.contains(with)) }
    /// Start hosting and return the port.
    fn host(a: &mut App, seed: u64, era: Era) -> u16 {
        cmd(a, NetCmd::Host { port: 0, host_era: era });
        a.world_mut().write_message(StartGame { game: Game::new(seed), mode: Mode::Host, era, skip_intro: true });
        for _ in 0..10 { a.update(); }
        match status(a) { NetStatus::Hosting { port, lan_ip } => { assert!(lan_ip.parse::<Ipv4Addr>().is_ok()); port } s => panic!("{s:?}") }
    }
    fn join(a: &mut App, port: u16) { cmd(a, NetCmd::Join { address: format!("127.0.0.1:{port}") }); }
    fn joined(a: &App) -> bool { status(a) == NetStatus::Connected && state(a) != AppState::Menu && session(a).mode == Mode::Join }

    /// Each side solves its own half from its own copy of the game.
    fn play(h: &mut App, g: &mut App, stop: impl Fn(&Game) -> bool) {
        let mut waiting = [None::<usize>; 2];
        for _ in 0..200_000 {
            if stop(game(h)) && stop(game(g)) { return; }
            for (n, a) in [&mut *h, &mut *g].into_iter().enumerate() {
                let era = session(a).era;
                let seen = a.world().resource::<Seen>().0[era.idx()];
                if waiting[n].is_some_and(|w| seen <= w) { continue; }
                if let Some((e, action)) = game(a).solve() && e == era && !stop(game(a)) { waiting[n] = Some(seen); act(a, action); }
            }
            step(&mut [&mut *h, &mut *g]);
        }
        panic!("stuck in {:?}: {:?}", game(h).chapter, game(h).solve());
    }
    /// The host's clock never stops, so freeze it and let the last messages arrive before comparing.
    fn assert_equal(h: &mut App, g: &mut App) {
        for _ in 0..400 { if game(h) == game(g) { return; } g.update(); step(&mut [&mut *g]); if game(h) == game(g) { return; } h.update(); }
        assert_eq!(game(h), game(g));
    }

    #[test]
    fn whole_campaign_both_ways_round() {
        for (seed, era) in [(7, Era::Curator), (8, Era::Archivist)] {
            let (mut h, mut g) = (app(true), app(true));
            let port = host(&mut h, seed, era);
            join(&mut g, port);
            until("join", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]) && session(a[0]).partner);
            assert_eq!(session(&g).era, era.other());
            assert!(session(&g).partner);
            play(&mut h, &mut g, |g| g.chapter == Chapter::Victory);
            assert_equal(&mut h, &mut g);
            assert_eq!(game(&g).chapter, Chapter::Victory);
            assert!(game(&g).finished.is_some());
            assert_eq!(g.world().resource::<Seen>().1, 1, "one snapshot must be enough: any more means the games diverged and were repaired");
        }
    }

    #[test]
    fn drop_reconnect_reset_and_rehost() {
        let (mut h, mut g) = (app(true), app(true));
        let port = host(&mut h, 3, Era::Curator);
        join(&mut g, port);
        until("join", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        play(&mut h, &mut g, |g| g.chapter == Chapter::Clocktower);
        // Polite goodbye.
        cmd(&mut g, NetCmd::Disconnect);
        until("host notices", 2.0, &mut [&mut h, &mut g], |a| !session(a[0]).partner);
        assert_eq!(status(&g), NetStatus::Offline);
        assert_eq!(state(&h), AppState::Playing);
        act(&mut h, Action::Chat("still here".into()));
        step(&mut [&mut h]);
        join(&mut g, port);
        until("rejoin", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]) && session(a[0]).partner);
        assert_eq!(game(&g).chapter, Chapter::Clocktower);
        assert_equal(&mut h, &mut g);
        // Crash: the app just vanishes, a fresh one takes the seat after the timeout.
        drop(g);
        until("host times the guest out", 12.0, &mut [&mut h], |a| !session(a[0]).partner);
        let mut g = app(true);
        join(&mut g, port);
        until("join after crash", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        play(&mut h, &mut g, |g| g.chapter == Chapter::Observatory);
        assert_equal(&mut h, &mut g);
        // The host starts over: the guest follows.
        h.world_mut().write_message(StartGame { game: Game::new(99), mode: Mode::Host, era: Era::Archivist, skip_intro: true });
        until("reset", 2.0, &mut [&mut h, &mut g], |a| game(a[1]).seed == 99);
        assert_eq!(session(&g).era, Era::Curator);
        assert_equal(&mut h, &mut g);
        // The host leaves: friendly text and back to the menu. Then both swap roles on the same port.
        cmd(&mut h, NetCmd::Disconnect);
        until("guest thrown out", 2.0, &mut [&mut h, &mut g], |a| failed(a[1], "closed the game") && state(a[1]) == AppState::Menu);
        assert!(!session(&g).partner);
        cmd(&mut g, NetCmd::Host { port, host_era: Era::Curator });
        g.world_mut().write_message(StartGame { game: Game::new(5), mode: Mode::Host, era: Era::Curator, skip_intro: true });
        for _ in 0..10 { step(&mut [&mut h, &mut g]); }
        join(&mut h, port);
        until("roles swapped", 5.0, &mut [&mut h, &mut g], |a| joined(a[0]) && session(a[1]).partner);
        assert_eq!(game(&h).seed, 5);
        // And re-hosting on the very port that is still open.
        cmd(&mut g, NetCmd::Host { port, host_era: Era::Curator });
        for _ in 0..10 { step(&mut [&mut h, &mut g]); }
        assert!(matches!(status(&g), NetStatus::Hosting { port: p, .. } if p == port), "{:?}", status(&g));
    }

    /// A fifth of all packets vanish in each direction, and the snapshot spans dozens of them.
    #[test]
    fn big_snapshot_over_a_lossy_link() {
        use lightyear::prelude::{Endpoint, LinkConditionerConfig, RecvLinkConditioner};
        let lossy = || Some(RecvLinkConditioner::new(LinkConditionerConfig::default().with_fixed_loss(0.2)));
        let (mut h, mut g) = (app(true), app(true));
        let port = host(&mut h, 11, Era::Curator);
        let entry = |i: usize| crate::sim::JournalEntry { chapter: Chapter::Study, title: format!("Page {i}"), text: "The goose did it. ".repeat(30), glyphs: vec![] };
        h.world_mut().resource_mut::<Session>().game.journal[0].extend((0..80).map(entry));
        let text: usize = game(&h).journal[0].iter().map(|e| e.text.len()).sum();
        assert!(text > 40_000);
        let w = h.world_mut();
        w.query::<&mut Endpoint>().single_mut(w).unwrap().conditioner = lossy();
        join(&mut g, port);
        for _ in 0..200 { // wait for the lookup thread
            step(&mut [&mut g]);
            let w = g.world_mut();
            if let Ok(mut l) = w.query_filtered::<&mut Link, With<Client>>().single_mut(w) { l.recv.conditioner = lossy(); break; }
        }
        until("lossy join", 8.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        assert_eq!(game(&g).journal[0].len(), 80);
        play(&mut h, &mut g, |g| g.chapter == Chapter::Victory);
        for _ in 0..200 { step(&mut [&mut h, &mut g]); }
        // The last few ticks may still be in flight, so compare everything but the clock.
        let still = |g: &Game| { let mut g = g.clone(); g.now = 0; g };
        assert_eq!(still(game(&h)), still(game(&g)));
        assert_eq!(g.world().resource::<Seen>().1, 1);
    }

    #[test]
    fn third_player_refused() {
        let (mut h, mut g, mut x) = (app(true), app(true), app(true));
        let port = host(&mut h, 1, Era::Curator);
        join(&mut g, port);
        until("join", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        join(&mut x, port);
        until("refusal", 5.0, &mut [&mut h, &mut g, &mut x], |a| failed(a[2], "already has two players"));
        assert_eq!(state(&x), AppState::Menu);
        for _ in 0..100 { step(&mut [&mut h, &mut g, &mut x]); }
        assert!(joined(&g) && session(&h).partner);
        assert_equal(&mut h, &mut g);
        // Once the seat is free the third player may take it.
        cmd(&mut g, NetCmd::Disconnect);
        until("seat free", 2.0, &mut [&mut h, &mut g], |a| !session(a[0]).partner);
        join(&mut x, port);
        until("third joins", 5.0, &mut [&mut h, &mut g, &mut x], |a| joined(a[2]));
    }

    #[test]
    fn unreachable_and_bad_addresses() {
        let mut g = app(true);
        // Bound but silent, so nothing else on this machine can answer.
        let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
        join(&mut g, silent.local_addr().unwrap().port());
        step(&mut [&mut g]);
        assert_eq!(status(&g), NetStatus::Connecting);
        let mut frames = 0;
        while status(&g) == NetStatus::Connecting && frames < 1000 { step(&mut [&mut g]); frames += 1; }
        assert!(failed(&g, "No answer"), "{:?}", status(&g));
        let secs = frames as f32 * FRAME.as_secs_f32();
        assert!((7.0..10.0).contains(&secs), "gave up after {secs} s");
        for (bad, why) in [("", "Type"), ("::1", "IPv6"), ("1.2.3.4:goose", "port"), ("a b", "look like"), ("no-such-host.invalid", "No machine")] {
            cmd(&mut g, NetCmd::Join { address: bad.into() });
            // The lookup is a real thread on a real clock.
            for _ in 0..200 { step(&mut [&mut g]); if matches!(status(&g), NetStatus::Failed(_)) && !failed(&g, "No answer") { break; } std::thread::sleep(Duration::from_millis(20)); }
            assert!(failed(&g, why) || (bad.ends_with(".invalid") && failed(&g, "too long")), "{bad:?}: {:?}", status(&g));
        }
        assert_eq!(parse_address(" example.org "), Ok(("example.org".into(), DEFAULT_PORT)));
        assert_eq!(parse_address("10.0.0.2:99"), Ok(("10.0.0.2".into(), 99)));
        // A taken port is reported, not fatal.
        let taken = UdpSocket::bind("0.0.0.0:0").unwrap();
        cmd(&mut g, NetCmd::Host { port: taken.local_addr().unwrap().port(), host_era: Era::Curator });
        step(&mut [&mut g]);
        assert!(failed(&g, "in use"), "{:?}", status(&g));
    }

    #[test]
    fn hostile_guest() {
        let (mut h, mut g) = (app(true), app(true));
        let port = host(&mut h, 1, Era::Curator);
        join(&mut g, port);
        until("join", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        let raw = |g: &mut App, m: ToHost| { let w = g.world_mut(); w.query::<&mut MessageSender<ToHost>>().single_mut(w).unwrap().send::<Wire>(m); };
        let count = |h: &App| h.world().resource::<Seen>().0;
        let before = count(&h);
        // Straight onto the wire, past the guest's own checks.
        for a in [Action::Tick, Action::SetRelaxed(true), Action::SetSyncWindow(12), Action::Ping { icon: PingIcon::Look, pos: [f32::NAN; 3], prop: None }] { raw(&mut g, ToHost::Intent(a)); }
        raw(&mut g, ToHost::Intent(Action::Text(PropId::Terminal, "x".repeat(100_000)))); // fragmented: dropped before reassembly
        for _ in 0..60 { step(&mut [&mut h, &mut g]); }
        assert_eq!(count(&h), before);
        assert!(!game(&h).relaxed && game(&h).sync_secs == 6);
        // That message never arrives, so the ordered channel stalls: only the cheater is stuck. A new connection is clean.
        cmd(&mut g, NetCmd::Disconnect);
        until("left", 2.0, &mut [&mut h, &mut g], |a| !session(a[0]).partner);
        join(&mut g, port);
        until("rejoin", 5.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        let before = count(&h);
        for _ in 0..500 { raw(&mut g, ToHost::Intent(Action::Click(PropId::Goose))); }
        for _ in 0..30 { step(&mut [&mut h, &mut g]); }
        let honks = count(&h)[1] - before[1];
        assert!((1..=60).contains(&honks), "{honks} honks got through");
        assert_eq!(count(&h)[0], before[0], "a guest may only act in its own era");
        // Damage the guest's copy: the periodic check repairs it.
        g.world_mut().resource_mut::<Session>().game.goose_honks = 12345;
        until("repair", 15.0, &mut [&mut h, &mut g], |a| game(a[1]).goose_honks == game(a[0]).goose_honks);
        assert_equal(&mut h, &mut g);
        // Another version of the game.
        cmd(&mut g, NetCmd::Disconnect);
        until("left again", 2.0, &mut [&mut h, &mut g], |a| !session(a[0]).partner);
        assert!(matches!(sanitize(Action::Chat("é".repeat(999))), Some(Action::Chat(t)) if t.chars().count() == 120));
        assert!(matches!(sanitize(Action::Text(PropId::Terminal, "a\n".repeat(999))), Some(Action::Text(_, t)) if t == "a".repeat(64)));
    }

    #[test]
    fn other_version_refused_and_waiting_in_the_menu() {
        let (mut h, mut g) = (app(true), app(true));
        // The host has not picked a game yet: the guest waits, however long that takes.
        cmd(&mut h, NetCmd::Host { port: 0, host_era: Era::Curator });
        for _ in 0..5 { h.update(); }
        let NetStatus::Hosting { port, .. } = status(&h) else { panic!() };
        join(&mut g, port);
        for _ in 0..1000 { step(&mut [&mut h, &mut g]); }
        assert_eq!(status(&g), NetStatus::Connecting);
        h.world_mut().write_message(StartGame { game: Game::new(4), mode: Mode::Host, era: Era::Curator, skip_intro: false });
        until("late start", 2.0, &mut [&mut h, &mut g], |a| joined(a[1]));
        assert_eq!((state(&h), state(&g)), (AppState::Intro, AppState::Intro));
        // Back to the menu without a Disconnect: the guest is released.
        h.world_mut().resource_mut::<NextState<AppState>>().set(AppState::Menu);
        until("released", 2.0, &mut [&mut h, &mut g], |a| failed(a[1], "closed the game"));
        assert_eq!(status(&h), NetStatus::Offline);
        // Version check, seen from the host.
        let port = host(&mut h, 4, Era::Curator);
        join(&mut g, port);
        for _ in 0..500 {
            let w = g.world_mut();
            if let Role::Join(j) = &mut w.resource_mut::<Net>().role { j.linked = true; } // suppress the genuine Hello
            let e = w.query_filtered::<Entity, (With<Client>, With<Connected>)>().iter(w).next();
            if let Some(e) = e { w.get_mut::<MessageSender<ToHost>>(e).unwrap().send::<Wire>(ToHost::Hello { version: VERSION + 1 }); }
            step(&mut [&mut h, &mut g]);
            if e.is_some() { break; }
        }
        until("version refusal", 3.0, &mut [&mut h, &mut g], |a| failed(a[1], "different version"));
        assert!(!session(&h).partner);
    }

    #[test]
    fn real_clock_join() {
        let (mut h, mut g) = (app(false), app(false));
        let port = host(&mut h, 2, Era::Archivist);
        cmd(&mut g, NetCmd::Join { address: format!("localhost:{port}") });
        let t = web_time::Instant::now();
        while !joined(&g) { assert!(t.elapsed().as_secs() < 8, "{:?}", status(&g)); h.update(); g.update(); std::thread::sleep(Duration::from_millis(5)); }
        println!("joined in {:?}", t.elapsed());
        act(&mut g, Action::Click(PropId::Goose));
        let t = web_time::Instant::now();
        while game(&g).goose_honks == 0 { assert!(t.elapsed().as_secs() < 3); h.update(); g.update(); std::thread::sleep(Duration::from_millis(5)); }
        println!("round trip in {:?}", t.elapsed());
        assert_eq!(game(&h).goose_honks, 1);
    }
}
