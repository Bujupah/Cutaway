//! Glue between the pure simulation and Bevy: session, app states, and the intent -> stamped -> effects pipeline.
use crate::sim::{Action, Chapter, Effect, Era, Game, PropId, Stamped, wire::Mate};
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
    /// Online: is anybody at work in the other era?
    pub partner: bool,
    /// Skip the intro (continue / join in progress).
    pub live: bool,
    /// Online with a join code: this player opened the room, so the game is saved here.
    pub owner: bool,
    /// Online with a join code: everyone with a seat, and which of them is this player.
    pub crew: Vec<Mate>,
    pub slot: Option<u8>,
}
impl Default for Session { fn default() -> Self { Self { game: Game::new(1), mode: Mode::Solo, era: Era::Curator, partner: false, live: false, owner: false, crew: vec![], slot: None } } }
impl Session {
    /// Did this player do that? Two colleagues can share an era, so the seat decides where there is one.
    pub fn mine(&self, era: Era, by: Option<u8>) -> bool { if by.is_some() && self.slot.is_some() { by == self.slot } else { era == self.era } }
    pub fn name(&self, by: Option<u8>) -> Option<&str> { self.crew.iter().find(|m| Some(m.slot) == by).map(|m| m.name.as_str()) }
    /// Everybody in the room but this player.
    pub fn others(&self) -> impl Iterator<Item = &Mate> { self.crew.iter().filter(|m| Some(m.slot) != self.slot) }
}

/// What covers the diorama. The resource is the top of [`OverlayStack`]. While not `None`, world clicks and camera keys are ignored.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub enum Overlay { #[default] None, Panel(PropId), Journal, Settings, Pause, Chat, PingWheel { pos: Vec3, prop: Option<PropId>, screen: Vec2 }, Credits }
impl Overlay { pub fn open(&self) -> bool { *self != Overlay::None } }

/// Screens covering the diorama. Push for an overlay, pop for Back. Only the top takes input.
#[derive(Resource, Default, Clone, Debug)]
pub struct OverlayStack {
    layers: Vec<Overlay>,
    /// Focused button index in the screen that was covered, restored on pop.
    focus: Vec<Option<usize>>,
    /// Set when a pop should restore the covered screen's focus on the next layout.
    pub restore: Option<usize>,
}
impl OverlayStack {
    pub fn top(&self) -> Overlay { self.layers.last().cloned().unwrap_or(Overlay::None) }
    fn sync(&self, top: &mut Overlay) { *top = self.top(); }
    /// Open `layer` above the current screen.
    pub fn push(&mut self, top: &mut Overlay, layer: Overlay) {
        if layer == Overlay::None { self.clear(top); return; }
        if self.layers.last() == Some(&layer) { self.sync(top); return; }
        self.layers.push(layer);
        self.focus.push(None);
        self.restore = None;
        self.sync(top);
    }
    /// Close the top screen and return to the one below.
    pub fn pop(&mut self, top: &mut Overlay) {
        self.layers.pop();
        self.focus.pop();
        self.restore = self.focus.last().copied().flatten();
        self.sync(top);
    }
    /// Drop every overlay, for a new game, the menu, or a disconnect.
    pub fn clear(&mut self, top: &mut Overlay) {
        self.layers.clear();
        self.focus.clear();
        self.restore = None;
        self.sync(top);
    }
    /// Open `layer` if it is closed; close it if it is already on top.
    pub fn toggle(&mut self, top: &mut Overlay, layer: Overlay) {
        if *top == layer { self.pop(top); } else { self.push(top, layer); }
    }
    /// Replace the whole stack with one screen, for screenshots.
    pub fn show(&mut self, top: &mut Overlay, layer: Overlay) {
        self.clear(top);
        if layer != Overlay::None { self.push(top, layer); }
    }
    pub fn remember_focus(&mut self, index: Option<usize>) {
        if let Some(slot) = self.focus.last_mut() { *slot = index; }
    }
}

/// The local player (or in Solo, either era) wants to do something. The only way UI/world code changes the game.
#[derive(Message, Clone, Debug)] pub struct Intent { pub era: Era, pub action: Action }
/// An authoritative action to apply, and the seat of whoever did it if the server said so. Produced by core (Solo/Host) or by net (Join).
#[derive(Message, Clone, Debug)] pub struct Authoritative(pub Stamped, pub Option<u8>);
/// One effect of an applied action and the seat behind it. Consumed by audio, HUD, pings...
#[derive(Message, Clone, Debug)] pub struct Fx(pub Effect, pub Option<u8>);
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
    app.init_state::<AppState>().init_resource::<Session>().init_resource::<Overlay>().init_resource::<OverlayStack>().init_resource::<HostClock>()
        .add_message::<Intent>().add_message::<Authoritative>().add_message::<Fx>().add_message::<SwapEra>().add_message::<StartGame>().add_message::<GameReset>()
        .configure_sets(Update, (Flow::Input, Flow::Net, Flow::Apply, Flow::React).chain())
        .add_systems(Update, (start_game, host_stamp, apply).chain().in_set(Flow::Apply));
}

fn start_game(mut ev: MessageReader<StartGame>, mut s: ResMut<Session>, mut clock: ResMut<HostClock>, mut next: ResMut<NextState<AppState>>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut reset: MessageWriter<GameReset>) {
    for e in ev.read() {
        *s = Session { game: e.game.clone(), mode: e.mode, era: e.era, partner: s.partner, live: e.skip_intro, owner: s.owner && e.mode == Mode::Join,
            crew: if e.mode == Mode::Join { std::mem::take(&mut s.crew) } else { vec![] }, slot: s.slot.filter(|_| e.mode == Mode::Join) };
        clock.ms = e.game.now as f64;
        stack.clear(&mut ov);
        next.set(if e.game.chapter == Chapter::Victory { AppState::Victory } else if e.skip_intro { AppState::Playing } else { AppState::Intro });
        reset.write(GameReset);
    }
}

/// Solo/Host: intents become authoritative actions. (Join: net forwards intents to the host instead.)
fn host_stamp(time: Res<Time>, s: Res<Session>, state: Res<State<AppState>>, mut clock: ResMut<HostClock>, mut intents: MessageReader<Intent>, mut out: MessageWriter<Authoritative>) {
    if s.mode == Mode::Join || *state.get() == AppState::Menu { intents.clear(); return; }
    clock.ms += time.delta_secs_f64() * 1000.0;
    let t = clock.ms as u64 + 1;
    for i in intents.read() { out.write(Authoritative(Stamped { t, era: i.era, action: i.action.clone() }, None)); }
    clock.tick += time.delta_secs();
    if clock.tick > 0.2 { clock.tick = 0.0; out.write(Authoritative(Stamped { t, era: Era::Curator, action: Action::Tick }, None)); }
}

fn apply(mut s: ResMut<Session>, mut ev: MessageReader<Authoritative>, mut fx: MessageWriter<Fx>) {
    for a in ev.read() { for e in s.game.apply(&a.0) { fx.write(Fx(e, a.1)); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stack_push_pop_restores_the_screen_below() {
        let mut stack = OverlayStack::default();
        let mut top = Overlay::None;
        stack.push(&mut top, Overlay::Pause);
        stack.push(&mut top, Overlay::Journal);
        assert_eq!(top, Overlay::Journal);
        stack.pop(&mut top);
        assert_eq!(top, Overlay::Pause);
        stack.pop(&mut top);
        assert_eq!(top, Overlay::None);
    }
    #[test]
    fn stack_toggle_and_clear() {
        let mut stack = OverlayStack::default();
        let mut top = Overlay::None;
        stack.toggle(&mut top, Overlay::Chat);
        assert_eq!(top, Overlay::Chat);
        stack.toggle(&mut top, Overlay::Chat);
        assert_eq!(top, Overlay::None);
        stack.push(&mut top, Overlay::Pause);
        stack.push(&mut top, Overlay::Settings);
        stack.clear(&mut top);
        assert_eq!(top, Overlay::None);
    }
}
