//! Rebindable input map plus the shared pointer state. (Owner: bridge agent; `Act` and `Controls` are stable.)
use crate::core::*;
use bevy::{input_focus::InputFocus, prelude::*, text::EditableText};
#[cfg(not(any(target_os = "ios", target_os = "android")))]
use bevy::{input::mouse::AccumulatedMouseMotion, picking::{hover::HoverMap, pointer::PointerId}, window::PrimaryWindow};
#[cfg(any(target_os = "ios", target_os = "android"))]
pub use super::ios::pointer;
use std::collections::HashSet;
/// Abstract actions, produced from keyboard and gamepad through the player's bindings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act { Up, Down, Left, Right, Confirm, /// reverse-turn a prop
    AltConfirm, Back, Ping, Journal, Chat, Pause, SwapEra, Reveal, OrbitLeft, OrbitRight, ZoomIn, ZoomOut, ResetView, SkipCutscene }
impl Act { pub const ALL: [Act; 19] = { use Act::*; [Up, Down, Left, Right, Confirm, AltConfirm, Back, Ping, Journal, Chat, Pause, SwapEra, Reveal, OrbitLeft, OrbitRight, ZoomIn, ZoomOut, ResetView, SkipCutscene] }; }
#[derive(Resource, Default)] pub struct Controls { pub just: HashSet<Act>, pub held: HashSet<Act> }
impl Controls {
    pub fn just(&self, a: Act) -> bool { self.just.contains(&a) }
    pub fn held(&self, a: Act) -> bool { self.held.contains(&a) }
    /// Was `a` pressed this frame? Also swallows it so that no later system reacts to the same press.
    pub fn take(&mut self, a: Act) -> bool { self.just.remove(&a) }
}
/// Default key. Settings::bindings overrides entries as "Act=KeyCode".
pub fn default_key(a: Act) -> KeyCode { use Act::*; match a { Up => KeyCode::ArrowUp, Down => KeyCode::ArrowDown, Left => KeyCode::ArrowLeft, Right => KeyCode::ArrowRight, Confirm => KeyCode::Enter, AltConfirm => KeyCode::KeyR, Back => KeyCode::Escape, Ping => KeyCode::KeyQ, Journal => KeyCode::KeyJ, Chat => KeyCode::KeyT, Pause => KeyCode::KeyP, SwapEra => KeyCode::Tab, Reveal => KeyCode::KeyH, OrbitLeft => KeyCode::KeyA, OrbitRight => KeyCode::KeyD, ZoomIn => KeyCode::KeyW, ZoomOut => KeyCode::KeyS, ResetView => KeyCode::KeyC, SkipCutscene => KeyCode::Space } }
/// Key currently bound to `a`, honouring the player's settings.
pub fn key_for(a: Act, bindings: &[String]) -> KeyCode { bindings.iter().find_map(|b| b.strip_prefix(&format!("{a:?}="))).and_then(parse_key).unwrap_or(default_key(a)) }
/// "KeyQ", "Space", "ArrowUp"... (Debug names of KeyCode).
pub fn parse_key(s: &str) -> Option<KeyCode> { let mut k = KeyCode::Space; k.try_apply(&bevy::reflect::enums::DynamicEnum::new(s, ())).ok().map(|_| k) }

/// Gamepad buttons bound to an action (fixed layout).
fn pad_buttons(a: Act) -> &'static [GamepadButton] {
    use GamepadButton as B;
    match a {
        Act::Up => &[B::DPadUp], Act::Down => &[B::DPadDown], Act::Left => &[B::DPadLeft], Act::Right => &[B::DPadRight],
        Act::Confirm | Act::SkipCutscene => &[B::South], Act::AltConfirm => &[B::West], Act::Back => &[B::East], Act::Journal => &[B::North], Act::Pause => &[B::Start], Act::Ping => &[B::Select],
        Act::SwapEra => &[B::LeftTrigger, B::RightTrigger], Act::ZoomOut => &[B::LeftTrigger2], Act::ZoomIn => &[B::RightTrigger2], Act::ResetView => &[B::RightThumb], Act::Reveal => &[B::LeftThumb],
        _ => &[],
    }
}
/// Analog camera input from gamepads: orbit (x = yaw, y = pitch) and zoom, each -1..=1.
#[derive(Resource, Default)] pub struct Analog { pub orbit: Vec2, pub zoom: f32 }

/// The mouse as the 3D world sees it: positions, clean clicks and drags that did not start on UI.
#[derive(Resource, Default)]
pub struct Mouse { /// logical pixels, None outside the window
    pub pos: Option<Vec2>, /// over the diorama: no UI underneath, no overlay, game running
    pub world: bool, pub delta: Vec2, /// left, right, middle: pressed and released on the spot this frame
    pub click: [bool; 3], /// moved more than a few pixels since the press
    pub drag: [bool; 3], #[cfg(not(any(target_os = "ios", target_os = "android")))] start: [Option<Vec2>; 3] }
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const BUTTONS: [MouseButton; 3] = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
/// Pixels the pointer may travel before a press becomes a drag.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
const SLOP: f32 = 6.0;

pub fn plugin(app: &mut App) {
    app.init_resource::<Controls>().init_resource::<Analog>().init_resource::<Mouse>()
        .add_systems(PreUpdate, read.after(bevy::input::InputSystems))
        .add_systems(Update, pointer.in_set(Flow::Input));
    #[cfg(target_arch = "wasm32")]
    app.add_systems(Update, super::ios::pointer.after(pointer).in_set(Flow::Input));
}
fn read(time: Res<Time<Real>>, keys: Res<ButtonInput<KeyCode>>, s: Res<crate::settings::Settings>, focus: Option<Res<InputFocus>>, editing: Query<(), With<EditableText>>, pads: Query<&Gamepad>, mut c: ResMut<Controls>, mut analog: ResMut<Analog>, mut repeat: Local<[f32; 4]>) {
    c.just.clear(); c.held.clear();
    let typing = focus.is_some_and(|f| f.get().is_some_and(|e| editing.contains(e)));
    // Cmd+Q and friends belong to the system.
    let chord = keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight, KeyCode::ControlLeft, KeyCode::ControlRight]);
    for a in Act::ALL {
        let k = key_for(a, &s.bindings);
        if chord || typing && !(a == Act::Back && k == KeyCode::Escape) { continue; }
        if keys.just_pressed(k) { c.just.insert(a); }
        if keys.pressed(k) { c.held.insert(a); }
    }
    *analog = Analog::default();
    let mut dir = [false; 4];
    const DIRS: [Act; 4] = [Act::Up, Act::Down, Act::Left, Act::Right];
    for p in &pads {
        for a in Act::ALL {
            let b = pad_buttons(a);
            if let Some(i) = DIRS.iter().position(|d| *d == a) { dir[i] |= p.any_pressed(b.iter().copied()); continue; }
            if p.any_just_pressed(b.iter().copied()) { c.just.insert(a); }
            if p.any_pressed(b.iter().copied()) { c.held.insert(a); }
        }
        let l = p.left_stick();
        for (i, v) in [l.y, -l.y, -l.x, l.x].into_iter().enumerate() { dir[i] |= v > 0.5; }
        let dead = |v: f32| if v.abs() < 0.15 { 0.0 } else { (v - 0.15 * v.signum()) / 0.85 };
        let r = p.right_stick();
        analog.orbit += vec2(dead(r.x), dead(r.y));
        analog.zoom += p.get(GamepadButton::RightTrigger2).unwrap_or(0.0) - p.get(GamepadButton::LeftTrigger2).unwrap_or(0.0);
    }
    for i in 0..4 {
        if repeat_edge(&mut repeat[i], dir[i], time.delta_secs()) { c.just.insert(DIRS[i]); }
        if dir[i] { c.held.insert(DIRS[i]); }
    }
}
/// Fires on the rising edge, then after 0.4 s, then every 0.13 s. `timer` is 0 while released.
fn repeat_edge(timer: &mut f32, down: bool, dt: f32) -> bool {
    if !down { *timer = 0.0; return false; }
    if *timer == 0.0 { *timer = 0.4; return true; }
    *timer -= dt;
    if *timer <= 0.0 { *timer = 0.13; return true; }
    false
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn pointer(window: Query<&Window, With<PrimaryWindow>>, buttons: Res<ButtonInput<MouseButton>>, motion: Res<AccumulatedMouseMotion>, hover: Option<Res<HoverMap>>, nodes: Query<(), With<Node>>, ov: Res<Overlay>, state: Res<State<AppState>>, mut m: ResMut<Mouse>) {
    if let Ok(w) = window.single() { m.pos = w.cursor_position(); }
    let over_ui = hover.is_some_and(|h| h.get(&PointerId::Mouse).is_some_and(|hits| hits.keys().any(|e| nodes.contains(*e))));
    let live = *state.get() == AppState::Playing && !ov.open();
    m.world = live && m.pos.is_some() && !over_ui;
    m.delta = motion.delta;
    for i in 0..3 {
        m.click[i] = false;
        let b = BUTTONS[i];
        if buttons.just_pressed(b) { m.start[i] = if m.world { m.pos } else { None }; m.drag[i] = false; }
        if !live { m.start[i] = None; }
        if let (Some(s), Some(p)) = (m.start[i], m.pos) { if s.distance(p) > SLOP { m.drag[i] = true; } }
        if buttons.just_released(b) { m.click[i] = m.start[i].is_some() && !m.drag[i] && m.world; }
        if m.start[i].is_none() || !buttons.pressed(b) { m.start[i] = None; m.drag[i] = false; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bindings() {
        for a in Act::ALL { let k = default_key(a); assert_eq!(parse_key(&format!("{k:?}")), Some(k)); }
        let b = vec!["Ping=KeyZ".to_string(), "Journal=Nonsense".into()];
        assert_eq!(key_for(Act::Ping, &b), KeyCode::KeyZ);
        assert_eq!(key_for(Act::Journal, &b), KeyCode::KeyJ);
    }
    #[test] fn repeat() {
        let mut t = 0.0;
        let hits: Vec<bool> = (0..12).map(|_| repeat_edge(&mut t, true, 0.1)).collect();
        assert!(hits[0] && !hits[1] && !hits[2] && hits.iter().filter(|h| **h).count() >= 4);
        assert!(!repeat_edge(&mut t, false, 0.1) && repeat_edge(&mut t, true, 0.1));
    }
}
