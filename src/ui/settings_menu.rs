//! Settings overlay: audio, accessibility, gameplay and key bindings. (Owner: menu agent.)
//! `toggle` and `slider` are also used by the main menu. All edits go straight to `Settings` and are saved a second later.
use super::{focus::{Btn, Focus, Pressed}, theme::{self, text, BRASS, PAPER}};
use crate::{bridge::input::{Act, Controls, default_key, key_for, parse_key}, core::*, settings::Settings, sim::Action};
use bevy::{input::InputSystems, picking::events::{PointerDrag, PointerDragEnd, PointerPress, PointerRelease}, prelude::*, settings::{SaveSettingsDeferred, SaveSettingsSync}, ui_widgets::{ScrollArea, ScrollIntoView}};

pub const MUTED: Color = Color::srgb(0.72, 0.70, 0.64);

/// A yes/no setting.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Flag { Muted, Subtitles, Captions, HoldSubtitles, HighContrast, ReduceMotion, Markers, ToggleDrag, Relaxed }
impl Flag {
    pub fn get(self, s: &Settings) -> bool { use Flag::*; match self { Muted => s.muted, Subtitles => s.subtitles, Captions => s.captions, HoldSubtitles => s.hold_subtitles, HighContrast => s.high_contrast, ReduceMotion => s.reduce_motion, Markers => s.always_markers, ToggleDrag => s.toggle_drag, Relaxed => s.relaxed } }
    fn flip(self, s: &mut Settings) { use Flag::*; let b = match self { Muted => &mut s.muted, Subtitles => &mut s.subtitles, Captions => &mut s.captions, HoldSubtitles => &mut s.hold_subtitles, HighContrast => &mut s.high_contrast, ReduceMotion => &mut s.reduce_motion, Markers => &mut s.always_markers, ToggleDrag => &mut s.toggle_drag, Relaxed => &mut s.relaxed }; *b = !*b; }
}
/// A setting on a scale.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Slide { Master, Music, Sfx, Voice, TextSize, SyncWindow }
impl Slide {
    /// (min, max, step)
    fn range(self) -> (f32, f32, f32) { match self { Slide::TextSize => (0.8, 2.0, 0.1), Slide::SyncWindow => (6.0, 12.0, 1.0), _ => (0.0, 1.0, 0.05) } }
    fn get(self, s: &Settings) -> f32 { match self { Slide::Master => s.master, Slide::Music => s.music, Slide::Sfx => s.sfx, Slide::Voice => s.voice, Slide::TextSize => s.text_scale, Slide::SyncWindow => s.sync_secs as f32 } }
    fn set(self, s: &mut Settings, v: f32) {
        let v = self.snap(v);
        match self { Slide::Master => s.master = v, Slide::Music => s.music = v, Slide::Sfx => s.sfx = v, Slide::Voice => s.voice = v, Slide::TextSize => s.text_scale = v, Slide::SyncWindow => s.sync_secs = v as u8 }
    }
    fn snap(self, v: f32) -> f32 { let (lo, hi, step) = self.range(); let n = (v.clamp(lo, hi) / step).round(); (n / (1.0 / step).round().max(1.0)).clamp(lo, hi) }
    fn show(self, v: f32) -> String { if self == Slide::SyncWindow { format!("{v:.0} s") } else { format!("{:.0}%", v * 100.0) } }
    fn fraction(self, v: f32) -> f32 { let (lo, hi, _) = self.range(); ((v - lo) / (hi - lo)).clamp(0.0, 1.0) }
}
/// Track inside a slider: its rectangle maps the pointer to a value.
#[derive(Component)] struct Track;
#[derive(Component)] struct Fill(Slide);
#[derive(Component)] struct Knob(Slide);
#[derive(Component)] struct SlideText(Slide);
#[derive(Component)] struct FlagText(Flag);
#[derive(Component)] struct FlagKnob(Flag);
/// Slider being dragged and the value under the pointer. Text size only commits on release, or the slider would run away.
#[derive(Resource, Default)] struct Dragging(Option<(Entity, Slide, f32)>);

#[derive(Clone, Copy, Debug, PartialEq, Default)] enum Tab { #[default] Audio, Access, Play, Keys }
const TABS: [(Tab, &str); 4] = [(Tab::Audio, "Audio"), (Tab::Access, "Accessibility"), (Tab::Play, "Gameplay"), (Tab::Keys, "Controls")];
#[derive(Component, Clone, Copy, PartialEq)] enum Do { Tab(Tab), Rebind(Act), ResetKeys, Close }
#[derive(Component)] struct Root(Tab);
/// The scrolling middle part; keyboard focus scrolls itself into view.
#[derive(Component)] struct Body;
#[derive(Component)] struct KeyLabel(Act);
#[derive(Component)] struct Notice;
#[derive(Resource, Default)] struct Menu { tab: Tab, back_to: Option<Overlay>, listening: Option<Act>, notice: String, swallow: bool }

pub fn plugin(app: &mut App) {
    let tab = if cfg!(debug_assertions) { match std::env::var("CUTAWAY_TAB").as_deref() { Ok("access") => Tab::Access, Ok("play") => Tab::Play, Ok("keys") => Tab::Keys, _ => Tab::Audio } } else { Tab::Audio }; // for screenshots
    app.insert_resource(Menu { tab, ..default() }).init_resource::<Dragging>()
        .add_observer(slide_press).add_observer(slide_drag).add_observer(slide_release).add_observer(slide_drop)
        .add_systems(PreUpdate, capture_key.after(InputSystems))
        .add_systems(Update, swallow_keys.before(Flow::Input))
        .add_systems(Update, (remember_origin, press, close_key, switch_tab, open, slide_keys, reconcile).chain().in_set(Flow::Net))
        .add_systems(Update, (draw_flags, draw_slides, draw_keys, follow_focus).in_set(Flow::React))
        .add_systems(Last, save_on_exit);
}

// ---------------------------------------------------------------- widgets

/// Row with a label (and small hint) on the left; `control` fills the right side. Wraps when text is large.
fn row(p: &mut ChildSpawnerCommands, label: &str, hint: &str, control: impl FnOnce(&mut ChildSpawnerCommands)) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: rem(1), row_gap: rem(0.2), flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_shrink: 1.0, flex_basis: rem(15), ..default() }).with_children(|p| {
            p.spawn(text(label, 0.95, PAPER));
            if !hint.is_empty() { p.spawn(text(hint, 0.7, MUTED)); }
        });
        control(p);
    });
}
/// On/off switch: position, word and colour all say the same thing.
pub fn toggle(p: &mut ChildSpawnerCommands, flag: Flag, s: &Settings, disabled: bool) -> Entity {
    let on = flag.get(s);
    p.spawn((flag, Btn { disabled, on }, Node { width: rem(5), height: rem(1.9), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, flex_direction: switch_dir(on), padding: UiRect::axes(rem(0.35), rem(0.2)), border: px(2).all(), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(BRASS), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|p| {
        p.spawn((FlagKnob(flag), Node { width: rem(1.1), height: rem(1.1), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(if on { BRASS } else { MUTED })));
        p.spawn(Node { flex_grow: 1.0, justify_content: JustifyContent::Center, ..default() }).with_children(|p| { p.spawn((FlagText(flag), text(if on { "On" } else { "Off" }, 0.85, PAPER))); });
    }).id()
}
fn switch_dir(on: bool) -> FlexDirection { if on { FlexDirection::RowReverse } else { FlexDirection::Row } }
fn slider(p: &mut ChildSpawnerCommands, sl: Slide, s: &Settings, disabled: bool) {
    let v = sl.get(s);
    p.spawn(Node { flex_grow: 1.0, flex_basis: rem(15), align_items: AlignItems::Center, column_gap: rem(0.6), ..default() }).with_children(|p| {
        p.spawn((sl, Btn { disabled, on: false }, Node { flex_grow: 1.0, min_width: rem(7), height: rem(1.9), align_items: AlignItems::Center, padding: UiRect::horizontal(rem(0.9)), border: px(2).all(), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(BRASS), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.08)))).with_children(|p| {
            p.spawn((Track, Node { width: percent(100), height: rem(0.4), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.22)))).with_children(|p| {
                p.spawn((Fill(sl), Node { width: percent(sl.fraction(v) * 100.0), height: percent(100), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(if disabled { MUTED } else { BRASS })));
                p.spawn((Knob(sl), Node { position_type: PositionType::Absolute, left: percent(sl.fraction(v) * 100.0), top: rem(-0.4), width: rem(1.2), height: rem(1.2), margin: UiRect::left(rem(-0.6)), border: px(3).all(), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(theme::INK), BackgroundColor(PAPER)));
            });
        });
        p.spawn(Node { width: rem(3.2), flex_shrink: 0.0, justify_content: JustifyContent::End, ..default() }).with_children(|p| { p.spawn((SlideText(sl), text(sl.show(v), 0.9, PAPER))); });
    });
}

// ---------------------------------------------------------------- opening and closing

/// Settings return to whatever opened them: the pause menu, the game, or the main menu.
fn remember_origin(ov: Res<Overlay>, mut menu: ResMut<Menu>, mut last: Local<Overlay>) {
    if *ov == Overlay::Settings { if *last != Overlay::Settings { menu.back_to = (*last == Overlay::Pause).then_some(Overlay::Pause); menu.notice.clear(); } }
    else if menu.listening.is_some() { menu.listening = None; }
    if *last != *ov { *last = ov.clone(); }
}
fn close_key(c: Res<Controls>, mut ov: ResMut<Overlay>, mut menu: ResMut<Menu>, mut prev: Local<bool>) {
    let open = *ov == Overlay::Settings;
    if open && *prev && menu.listening.is_none() && !menu.swallow && c.just(Act::Back) { *ov = menu.back_to.take().unwrap_or_default(); }
    *prev = *ov == Overlay::Settings;
}
/// Shoulder buttons and Page Up / Down flip through the tabs.
fn switch_tab(ov: Res<Overlay>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, mut menu: ResMut<Menu>) {
    if *ov != Overlay::Settings || menu.listening.is_some() { return; }
    let pad = |b| pads.iter().any(|p| p.just_pressed(b));
    let step = (pad(GamepadButton::RightTrigger) || keys.just_pressed(KeyCode::PageDown)) as i32 - (pad(GamepadButton::LeftTrigger) || keys.just_pressed(KeyCode::PageUp)) as i32;
    if step != 0 { let i = TABS.iter().position(|t| t.0 == menu.tab).unwrap_or(0) as i32; menu.tab = TABS[(i + step).rem_euclid(TABS.len() as i32) as usize].0; }
}
fn open(mut commands: Commands, ov: Res<Overlay>, q: Query<(Entity, &Root)>, menu: Res<Menu>, s: Res<Settings>, session: Res<Session>, state: Res<State<AppState>>, mut focus: ResMut<Focus>) {
    let want = *ov == Overlay::Settings;
    let mut present = false;
    for (e, r) in &q { if want && r.0 == menu.tab { present = true; } else { commands.entity(e).despawn(); } }
    if !want || present { return; }
    let joined = session.mode == Mode::Join && *state.get() != AppState::Menu;
    // A guest sees the host's rules, not their own preferences.
    let mut s = s.clone();
    if joined { s.relaxed = session.game.relaxed; s.sync_secs = session.game.sync_secs; }
    let mut current = None;
    commands.spawn((theme::overlay_root(), Root(menu.tab))).with_children(|p| {
        let mut card = p.spawn(theme::card(46.0));
        card.entry::<Node>().and_modify(|mut n| { n.height = rem(31); n.overflow = Overflow::visible(); });
        card.with_children(|p| {
            p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: rem(0.5), row_gap: rem(0.4), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
                for (t, name) in TABS {
                    let mut b = p.spawn((theme::button(name), Do::Tab(t)));
                    if t == menu.tab { b.entry::<Btn>().and_modify(|mut b| b.on = true); current = Some(b.id()); }
                }
                p.spawn(Node { flex_grow: 1.0, ..default() });
                p.spawn((theme::button("Done"), Do::Close));
            });
            p.spawn(Node { width: percent(100), height: px(2), flex_shrink: 0.0, ..default() }).insert(BackgroundColor(BRASS.with_alpha(0.5)));
            p.spawn((Body, ScrollArea, Node { flex_direction: FlexDirection::Column, row_gap: rem(0.7), flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), padding: UiRect::axes(rem(0.3), rem(0.3)), ..default() })).with_children(|p| match menu.tab {
                Tab::Audio => audio(p, &s), Tab::Access => access(p, &s), Tab::Play => play(p, &s, joined, session.owner, session.mode == Mode::Host), Tab::Keys => keys(p, &s),
            });
        });
    });
    focus.0 = current;
}
fn audio(p: &mut ChildSpawnerCommands, s: &Settings) {
    row(p, "Master volume", "Everything at once.", |p| slider(p, Slide::Master, s, false));
    row(p, "Music", "Two bands, seventy years apart.", |p| slider(p, Slide::Music, s, false));
    row(p, "Sound effects", "Clunks, steam, and the goose.", |p| slider(p, Slide::Sfx, s, false));
    row(p, "Voice", "Barnaby, who has opinions.", |p| slider(p, Slide::Voice, s, false));
    row(p, "Mute all", "Every puzzle can be solved in silence.", |p| { toggle(p, Flag::Muted, s, false); });
}
fn access(p: &mut ChildSpawnerCommands, s: &Settings) {
    row(p, "Text size", "Applies when you let go of the slider.", |p| slider(p, Slide::TextSize, s, false));
    for (f, label, hint) in [
        (Flag::Subtitles, "Subtitles", "Show what Barnaby says."),
        (Flag::Captions, "Sound captions", "Describe important sounds in words."),
        (Flag::HoldSubtitles, "Hold subtitles", "Each line waits until you dismiss it."),
        (Flag::HighContrast, "High contrast", "Solid panels and stronger outlines."),
        (Flag::ReduceMotion, "Reduce motion", "Calms the camera, shakes and flashes."),
        (Flag::Markers, "Always show markers", "Mark every object you can use."),
        (Flag::ToggleDrag, "Click to orbit", "Click to start turning the view, click again to stop. No holding."),
    ] { row(p, label, hint, |p| { toggle(p, f, s, false); }); }
}
fn play(p: &mut ChildSpawnerCommands, s: &Settings, joined: bool, owner: bool, host: bool) {
    if owner { p.spawn(text("These rules were settled when you opened the room. Your next game follows your changes.", 0.85, BRASS)); }
    else if joined { p.spawn(text("Your host sets these rules, so they can only be changed on the host's machine.", 0.85, BRASS)); }
    else if host { p.spawn(text("You are hosting: changes apply to both players.", 0.85, BRASS)); }
    row(p, "Relaxed mode", "Removes time pressure from the puzzles.", |p| { toggle(p, Flag::Relaxed, s, joined); });
    row(p, "Exit lever window", "How far apart the two exit levers may be pulled.", |p| slider(p, Slide::SyncWindow, s, joined));
}
fn keys(p: &mut ChildSpawnerCommands, s: &Settings) {
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: rem(1), row_gap: rem(0.4), flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn((Notice, text(KEYS_HINT, 0.8, BRASS), Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: rem(18), min_height: rem(1), ..default() }));
        p.spawn((theme::button("Reset to defaults"), Do::ResetKeys));
    });
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: rem(1.6), row_gap: rem(0.4), flex_shrink: 0.0, ..default() }).with_children(|p| {
        for a in Act::ALL {
            p.spawn(Node { flex_grow: 1.0, flex_shrink: 1.0, flex_basis: rem(18), align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: rem(0.6), ..default() }).with_children(|p| {
                p.spawn((text(act_name(a), 0.9, PAPER), Node { flex_shrink: 1.0, ..default() }));
                let mut b = p.spawn((Do::Rebind(a), theme::button("")));
                b.entry::<Node>().and_modify(|mut n| { n.width = rem(8.5); n.flex_shrink = 0.0; n.padding = UiRect::axes(rem(0.4), rem(0.25)); });
                b.despawn_children().with_children(|p| { p.spawn((KeyLabel(a), text(key_name(key_for(a, &s.bindings)), 0.85, PAPER))); });
            });
        }
        // An odd number of actions: keep the last one in its column.
        p.spawn(Node { flex_grow: 1.0, flex_basis: rem(18), ..default() });
    });
}
const KEYS_HINT: &str = "Pick an action, then press its new key.";
pub fn act_name(a: Act) -> &'static str {
    match a { Act::Up => "Up", Act::Down => "Down", Act::Left => "Left", Act::Right => "Right", Act::Confirm => "Use / confirm", Act::AltConfirm => "Turn backwards", Act::Back => "Back", Act::Ping => "Ping", Act::Journal => "Clue journal", Act::Chat => "Chat", Act::Pause => "Pause", Act::SwapEra => "Swap era (solo)", Act::Reveal => "Show markers",
        Act::OrbitLeft => "Turn view left", Act::OrbitRight => "Turn view right", Act::ZoomIn => "Zoom in", Act::ZoomOut => "Zoom out", Act::ResetView => "Reset view", Act::SkipCutscene => "Skip cutscene" }
}
/// Friendly key name: `KeyQ` -> "Q", `ArrowUp` -> "Up arrow", `ShiftLeft` -> "Left Shift".
pub fn key_name(k: KeyCode) -> String {
    let s = format!("{k:?}");
    if let Some(x) = s.strip_prefix("Key").or(s.strip_prefix("Digit")) { return x.into(); }
    if let Some(x) = s.strip_prefix("Arrow") { return format!("{x} arrow"); }
    if let Some(x) = s.strip_prefix("Numpad") { return format!("Numpad {x}"); }
    for (side, word) in [("Left", "Left"), ("Right", "Right")] {
        if let Some(x) = s.strip_suffix(side) { let x = match x { "Super" if cfg!(target_os = "macos") => "Cmd", "Alt" if cfg!(target_os = "macos") => "Option", "Control" => "Ctrl", "Bracket" => return format!("{word} bracket"), x => x }; return format!("{word} {x}"); }
    }
    // Split CamelCase: "PageUp" -> "Page Up".
    let mut out = String::new();
    for c in s.chars() { if c.is_uppercase() && !out.is_empty() { out.push(' '); } out.push(c); }
    out
}

// ---------------------------------------------------------------- input

fn press(mut ev: MessageReader<Pressed>, dos: Query<&Do>, flags: Query<&Flag>, mut s: ResMut<Settings>, mut menu: ResMut<Menu>, mut ov: ResMut<Overlay>, mut commands: Commands) {
    // Clicking anything while waiting for a key cancels the wait.
    if menu.listening.is_some() || menu.swallow { if ev.read().count() > 0 { menu.listening = None; } return; }
    for e in ev.read() {
        if let Ok(f) = flags.get(e.0) { f.flip(&mut s); commands.queue(SaveSettingsDeferred::default()); }
        match dos.get(e.0) {
            Ok(Do::Tab(t)) => menu.tab = *t,
            Ok(Do::Close) => *ov = menu.back_to.take().unwrap_or_default(),
            Ok(Do::ResetKeys) => { s.bindings.clear(); menu.notice = "All keys are back to their defaults.".into(); commands.queue(SaveSettingsDeferred::default()); }
            Ok(Do::Rebind(a)) => menu.listening = Some(*a),
            Err(_) => {}
        }
    }
}
/// While waiting for a new key, take the key press before anything else can react to it.
fn capture_key(mut keys: ResMut<ButtonInput<KeyCode>>, mut menu: ResMut<Menu>, mut s: ResMut<Settings>, mut commands: Commands) {
    if menu.swallow { menu.swallow = false; }
    let Some(act) = menu.listening else { return };
    let Some(k) = keys.get_just_pressed().copied().find(|k| parse_key(&format!("{k:?}")) == Some(*k)) else { return };
    // Escape cancels, unless it is being given back to the Back action.
    if k == KeyCode::Escape && act != Act::Back { menu.notice = "Nothing changed.".into(); }
    else { menu.notice = rebind(&mut s.bindings, act, k); commands.queue(SaveSettingsDeferred::default()); }
    menu.listening = None; menu.swallow = true;
    keys.clear_just_pressed(k);
}
/// Input systems may have seen the captured key already: make sure no action comes out of it.
fn swallow_keys(menu: Res<Menu>, mut c: ResMut<Controls>) { if menu.swallow || menu.listening.is_some() { c.just.clear(); } }

/// Bind `act` to `key`; whoever had that key gets the old one. Returns a message for the player.
fn rebind(bindings: &mut Vec<String>, act: Act, key: KeyCode) -> String {
    let old = key_for(act, bindings);
    if old == key { return format!("{} stays on {}.", act_name(act), key_name(key)); }
    let other = Act::ALL.into_iter().find(|a| *a != act && key_for(*a, bindings) == key);
    let mut set = |a: Act, k: KeyCode| { let p = format!("{a:?}="); bindings.retain(|b| !b.starts_with(&p)); if k != default_key(a) { bindings.push(format!("{p}{k:?}")); } };
    set(act, key);
    match other {
        Some(o) => { set(o, old); format!("Swapped: {} is now {}, {} is now {}.", act_name(act), key_name(key), act_name(o), key_name(old)) }
        None => format!("{} is now {}.", act_name(act), key_name(key)),
    }
}

fn value_at(sl: Slide, x: f32, children: &Children, tracks: &Query<(&ComputedNode, &UiGlobalTransform), With<Track>>) -> Option<f32> {
    let (n, t) = children.iter().find_map(|c| tracks.get(c).ok())?;
    let w = n.size().x; if w <= 0.0 { return None; }
    let left = t.transform_point2(Vec2::ZERO).x - w / 2.0;
    let (lo, hi, _) = sl.range();
    Some(sl.snap(lo + ((x - left) / w).clamp(0.0, 1.0) * (hi - lo)))
}
/// Pointer positions are logical pixels, nodes are physical.
fn physical(x: f32, n: &ComputedNode) -> f32 { x / n.inverse_scale_factor }
fn grab(e: Entity, x: f32, drag: &mut Dragging, s: &mut ResMut<Settings>, q: &Query<(&Slide, &Btn, &Children, &ComputedNode)>, tracks: &Query<(&ComputedNode, &UiGlobalTransform), With<Track>>) -> bool {
    let Ok((sl, b, ch, n)) = q.get(e) else { return false };
    if b.disabled { return false; }
    let Some(v) = value_at(*sl, physical(x, n), ch, tracks) else { return false };
    drag.0 = Some((e, *sl, v));
    if *sl != Slide::TextSize && sl.get(s) != v { sl.set(s, v); }
    true
}
fn slide_press(ev: On<PointerPress>, scale: Res<UiScale>, mut drag: ResMut<Dragging>, mut s: ResMut<Settings>, mut focus: ResMut<Focus>, q: Query<(&Slide, &Btn, &Children, &ComputedNode)>, tracks: Query<(&ComputedNode, &UiGlobalTransform), With<Track>>) {
    if ev.button == PointerButton::Primary && grab(ev.entity, ev.pointer.position.x / scale.0, &mut drag, &mut s, &q, &tracks) { focus.0 = Some(ev.entity); }
}
fn slide_drag(mut ev: On<PointerDrag>, scale: Res<UiScale>, mut drag: ResMut<Dragging>, mut s: ResMut<Settings>, q: Query<(&Slide, &Btn, &Children, &ComputedNode)>, tracks: Query<(&ComputedNode, &UiGlobalTransform), With<Track>>) {
    if ev.button == PointerButton::Primary && grab(ev.entity, ev.pointer.position.x / scale.0, &mut drag, &mut s, &q, &tracks) { ev.propagate(false); }
}
fn commit(e: Entity, drag: &mut Dragging, s: &mut ResMut<Settings>, commands: &mut Commands) {
    if let Some((d, sl, v)) = drag.0 && d == e { drag.0 = None; if sl.get(s) != v { sl.set(s, v); } commands.queue(SaveSettingsDeferred::default()); }
}
fn slide_release(ev: On<PointerRelease>, mut drag: ResMut<Dragging>, mut s: ResMut<Settings>, mut commands: Commands) { commit(ev.entity, &mut drag, &mut s, &mut commands); }
fn slide_drop(ev: On<PointerDragEnd>, mut drag: ResMut<Dragging>, mut s: ResMut<Settings>, mut commands: Commands) { commit(ev.entity, &mut drag, &mut s, &mut commands); }

/// Left / right change the focused slider. Runs after focus navigation and puts the focus back if it moved away.
fn slide_keys(time: Res<Time<Real>>, c: Res<Controls>, mut focus: ResMut<Focus>, q: Query<(&Slide, &Btn)>, mut s: ResMut<Settings>, mut commands: Commands, mut last: Local<Option<Entity>>, mut hold: Local<f32>) {
    let dir = |f: fn(&Controls, Act) -> bool| f(&c, Act::Right) as i32 - f(&c, Act::Left) as i32;
    let (just, held) = (dir(Controls::just), dir(Controls::held));
    let vertical = c.just(Act::Up) || c.just(Act::Down);
    if let Some(e) = last.filter(|_| (just != 0 || held != 0) && !vertical) && let Ok((sl, b)) = q.get(e) {
        *hold = if held != 0 { *hold + time.delta_secs() } else { 0.0 };
        let mut step = just;
        if just == 0 && *hold > 0.4 { step = held; *hold -= 0.07; }
        if focus.0 != Some(e) { focus.0 = Some(e); }
        if step != 0 && !b.disabled { let v = sl.snap(sl.get(&s) + step as f32 * sl.range().2); if v != sl.get(&s) { sl.set(&mut s, v); commands.queue(SaveSettingsDeferred::default()); } }
    } else { *hold = 0.0; }
    *last = focus.0.filter(|e| q.contains(*e));
}
/// Whoever runs the simulation keeps it in step with their gameplay settings.
fn reconcile(s: Res<Settings>, session: Res<Session>, state: Res<State<AppState>>, drag: Res<Dragging>, mut out: MessageWriter<Intent>) {
    if session.mode == Mode::Join || *state.get() != AppState::Playing || drag.0.is_some() { return; }
    if s.relaxed != session.game.relaxed { out.write(Intent { era: session.era, action: Action::SetRelaxed(s.relaxed) }); }
    let n = s.sync_secs.clamp(6, 12);
    if n != session.game.sync_secs { out.write(Intent { era: session.era, action: Action::SetSyncWindow(n) }); }
}
fn save_on_exit(mut exit: MessageReader<AppExit>, mut commands: Commands) { if exit.read().next().is_some() { commands.queue(SaveSettingsSync::IfChanged); } }

// ---------------------------------------------------------------- drawing

fn draw_flags(s: Res<Settings>, mut q: Query<(&Flag, &mut Btn, &mut Node)>, mut texts: Query<(&FlagText, &mut Text)>, mut knobs: Query<(&FlagKnob, &mut BackgroundColor)>) {
    if !s.is_changed() { return; }
    for (f, mut b, mut n) in &mut q { if b.disabled { continue; } let on = f.get(&s); if b.on != on { b.on = on; n.flex_direction = switch_dir(on); } }
    for (f, mut t) in &mut texts { t.set_if_neq(Text::new(if f.0.get(&s) { "On" } else { "Off" })); }
    for (f, mut c) in &mut knobs { c.0 = if f.0.get(&s) { BRASS } else { MUTED }; }
}
fn draw_slides(s: Res<Settings>, drag: Res<Dragging>, sliders: Query<(&Slide, &Btn)>, mut parts: ParamSet<(Query<(&Fill, &mut Node)>, Query<(&Knob, &mut Node)>)>, mut texts: Query<(&SlideText, &mut Text)>) {
    if !s.is_changed() && !drag.is_changed() { return; }
    // Disabled sliders show the host's value, not ours.
    let live = |sl: Slide| sliders.iter().any(|(x, b)| *x == sl && !b.disabled);
    let val = |sl: Slide| match drag.0 { Some((_, d, v)) if d == sl => v, _ => sl.get(&s) };
    for (f, mut n) in &mut parts.p0() { if live(f.0) { n.width = percent(f.0.fraction(val(f.0)) * 100.0); } }
    for (k, mut n) in &mut parts.p1() { if live(k.0) { n.left = percent(k.0.fraction(val(k.0)) * 100.0); } }
    for (t, mut x) in &mut texts { if live(t.0) { x.set_if_neq(Text::new(t.0.show(val(t.0)))); } }
}
fn draw_keys(s: Res<Settings>, menu: Res<Menu>, mut q: Query<(&KeyLabel, &mut Text), Without<Notice>>, mut notice: Query<&mut Text, With<Notice>>) {
    for (k, mut t) in &mut q { t.set_if_neq(Text::new(if menu.listening == Some(k.0) { "Press a key".into() } else { key_name(key_for(k.0, &s.bindings)) })); }
    for mut t in &mut notice { t.set_if_neq(Text::new(match menu.listening { Some(a) => format!("Press the new key for \"{}\". Escape cancels.", act_name(a)), None if menu.notice.is_empty() => KEYS_HINT.into(), None => menu.notice.clone() })); }
}
fn follow_focus(focus: Res<Focus>, parents: Query<&ChildOf>, bodies: Query<(), With<Body>>, mut last: Local<Option<Entity>>, mut commands: Commands) {
    if *last == focus.0 { return; }
    *last = focus.0;
    if let Some(e) = focus.0 && parents.iter_ancestors(e).any(|a| bodies.contains(a)) { commands.trigger(ScrollIntoView { entity: e }); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rebinding_swaps_and_stays_unique() {
        let mut b = vec![];
        rebind(&mut b, Act::Ping, KeyCode::KeyJ);
        assert_eq!((key_for(Act::Ping, &b), key_for(Act::Journal, &b)), (KeyCode::KeyJ, KeyCode::KeyQ));
        rebind(&mut b, Act::Ping, KeyCode::KeyQ);
        assert!(b.is_empty(), "defaults are not stored: {b:?}");
        for (i, a) in Act::ALL.into_iter().enumerate() { rebind(&mut b, a, default_key(Act::ALL[(i * 7 + 3) % 19])); }
        let mut keys: Vec<_> = Act::ALL.iter().map(|a| format!("{:?}", key_for(*a, &b))).collect();
        keys.sort(); keys.dedup();
        assert_eq!(keys.len(), 19);
    }
    #[test]
    fn slider_steps_are_clean() {
        for sl in [Slide::Master, Slide::TextSize, Slide::SyncWindow] {
            let (lo, hi, step) = sl.range();
            let mut v = lo;
            for _ in 0..100 { v = sl.snap(v + step); }
            assert_eq!(v, hi);
        }
        assert_eq!(Slide::TextSize.show(Slide::TextSize.snap(1.3000001)), "130%");
    }
    #[test]
    fn key_names() { assert_eq!(key_name(KeyCode::KeyQ), "Q"); assert_eq!(key_name(KeyCode::ShiftLeft), "Left Shift"); assert_eq!(key_name(KeyCode::ArrowUp), "Up arrow"); assert_eq!(key_name(KeyCode::PageUp), "Page Up"); }
}
