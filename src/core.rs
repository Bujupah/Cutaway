//! Glue between the pure simulation and Bevy: session, app states, and the intent -> stamped -> effects pipeline.
use crate::sim::{Action, Chapter, Effect, Era, Game, PropId, Stamped};
use bevy::prelude::*;

#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppState { #[default] Menu, Intro, Playing, Victory }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Mode { /// one machine plays both eras and swaps between them
    #[default] Solo, Host, Join }

/// The running game. `game` is identical on every peer.
#[derive(Resource)]
pub struct Session {
    pub game: Game,
    pub mode: Mode,
    /// Era this player controls and sees. In Solo, Tab flips it (`SwapEra` message).
    pub era: Era,
    /// Online: is the other player connected?
    pub partner: bool,
    /// Skip the intro (continue / join in progress).
    pub live: bool,
    /// Online with a join code: this player opened the room, so the game is saved here.
    pub owner: bool,
}
impl Default for Session { fn default() -> Self { Self { game: Game::new(1), mode: Mode::Solo, era: Era::Curator, partner: false, live: false, owner: false } } }

/// What covers the diorama. Exactly one at a time. While not `None`, world clicks and camera keys are ignored.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub enum Overlay { #[default] None, Panel(PropId), Journal, Settings, Pause, Chat, PingWheel { pos: Vec3, prop: Option<PropId>, screen: Vec2 }, Credits }
impl Overlay { pub fn open(&self) -> bool { *self != Overlay::None } }

/// The local player (or in Solo, either era) wants to do something. The only way UI/world code changes the game.
#[derive(Message, Clone, Debug)] pub struct Intent { pub era: Era, pub action: Action }
/// An authoritative action to apply. Produced by core (Solo/Host) or by net (Join).
#[derive(Message, Clone, Debug)] pub struct Authoritative(pub Stamped);
/// One effect of an applied action. Consumed by audio, HUD, pings...
#[derive(Message, Clone, Debug)] pub struct Fx(pub Effect);
/// Solo only: flip the viewed era.
#[derive(Message, Clone, Copy, Debug)] pub struct SwapEra;
/// Start a game (menu -> intro -> playing). Net sends this on Join once the snapshot arrives.
#[derive(Message, Clone, Debug)] pub struct StartGame { pub game: Game, pub mode: Mode, pub era: Era, pub skip_intro: bool }
/// The simulation was replaced wholesale (new game, snapshot): rebuild rooms etc.
#[derive(Message, Clone, Copy, Debug)] pub struct GameReset;

/// Accumulates wall-clock host time in ms, continuing from the game's `now`.
#[derive(Resource, Default)] pub struct HostClock { pub ms: f64, tick: f32 }

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
/// Update order: Input (write Intent) -> Net (exchange) -> Apply (sim) -> React (read Fx, sync visuals)
pub enum Flow { Input, Net, Apply, React }

pub fn plugin(app: &mut App) {
    app.init_state::<AppState>().init_resource::<Session>().init_resource::<Overlay>().init_resource::<HostClock>()
        .add_message::<Intent>().add_message::<Authoritative>().add_message::<Fx>().add_message::<SwapEra>().add_message::<StartGame>().add_message::<GameReset>()
        .configure_sets(Update, (Flow::Input, Flow::Net, Flow::Apply, Flow::React).chain())
        .add_systems(Update, (start_game, host_stamp, apply).chain().in_set(Flow::Apply));
}

fn start_game(mut ev: MessageReader<StartGame>, mut s: ResMut<Session>, mut clock: ResMut<HostClock>, mut next: ResMut<NextState<AppState>>, mut ov: ResMut<Overlay>, mut reset: MessageWriter<GameReset>) {
    for e in ev.read() {
        *s = Session { game: e.game.clone(), mode: e.mode, era: e.era, partner: s.partner, live: e.skip_intro, owner: s.owner && e.mode == Mode::Join };
        clock.ms = e.game.now as f64;
        *ov = Overlay::None;
        next.set(if e.game.chapter == Chapter::Victory { AppState::Victory } else if e.skip_intro { AppState::Playing } else { AppState::Intro });
        reset.write(GameReset);
    }
}

/// Solo/Host: intents become authoritative actions. (Join: net forwards intents to the host instead.)
fn host_stamp(time: Res<Time>, s: Res<Session>, state: Res<State<AppState>>, mut clock: ResMut<HostClock>, mut intents: MessageReader<Intent>, mut out: MessageWriter<Authoritative>) {
    if s.mode == Mode::Join || *state.get() == AppState::Menu { intents.clear(); return; }
    clock.ms += time.delta_secs_f64() * 1000.0;
    let t = clock.ms as u64 + 1;
    for i in intents.read() { out.write(Authoritative(Stamped { t, era: i.era, action: i.action.clone() })); }
    clock.tick += time.delta_secs();
    if clock.tick > 0.2 { clock.tick = 0.0; out.write(Authoritative(Stamped { t, era: Era::Curator, action: Action::Tick })); }
}

fn apply(mut s: ResMut<Session>, mut ev: MessageReader<Authoritative>, mut fx: MessageWriter<Fx>) {
    for a in ev.read() { for e in s.game.apply(&a.0) { fx.write(Fx(e)); } }
}
