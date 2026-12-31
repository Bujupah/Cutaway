//! The one 3D camera, sun and backdrop. (Owner: bridge agent.)
use super::input::*;
use crate::{core::*, kit::{WallMount, WallSlab}, palette::{hex, palette}, rooms::room_origin, settings::Settings, ui::theme};
use bevy::{camera::ScalingMode, input::{gestures::PinchGesture, mouse::{MouseScrollUnit, MouseWheel}}, prelude::*, ui::IsDefaultUiCamera};
use std::f32::consts::{FRAC_PI_4, PI, TAU};

#[derive(Component)] pub struct MainCam;
/// Camera rig: orthographic orbit around `target`. Cinematics set `cinematic = true` and write the fields directly.
#[derive(Resource, Clone, Debug)] pub struct CamRig { pub target: Vec3, /// radians; PI/4 = default corner view
    pub yaw: f32, pub pitch: f32, /// visible world height
    pub height: f32, pub cinematic: bool }
impl Default for CamRig { fn default() -> Self { Self { target: vec3(0.0, 1.2, 0.0), yaw: FRAC_PI_4, pitch: 0.58, height: 15.5, cinematic: false } } }

/// Where player input wants the rig to be; the rig eases towards it. `seen` detects writes from outside, which win.
#[derive(Resource)] pub struct Goal { yaw: f32, pitch: f32, height: f32, pan: Vec3, cur_pan: Vec3, seen: (f32, f32, f32), orbiting: bool }
impl Default for Goal { fn default() -> Self { let r = CamRig::default(); Self { yaw: r.yaw, pitch: r.pitch, height: r.height, pan: Vec3::ZERO, cur_pan: Vec3::ZERO, seen: (r.yaw, r.pitch, r.height), orbiting: false } } }
/// HUD zoom is centred, in reversible 10% steps. Wheel and pinch still follow the pointer.
#[derive(Message, Clone, Copy)]
pub enum View { In, Out, Reset }
const STEP: f32 = 1.1;
impl Goal {
    fn zoom(&mut self, factor: f32) {
        self.height = (self.height * factor).clamp(ZOOM.0.min(self.height), ZOOM.1.max(self.height));
    }

    fn view(&mut self, action: View) {
        match action {
            View::In => self.zoom(1.0 / STEP),
            View::Out => self.zoom(STEP),
            View::Reset => {
                let d = CamRig::default();
                self.yaw += wrap(d.yaw - self.yaw);
                self.pitch = d.pitch;
                self.height = d.height;
                self.pan = Vec3::ZERO;
                self.orbiting = false;
            }
        }
    }
}
const ZOOM: (f32, f32) = (5.0, 20.0);
const PITCH: (f32, f32) = (0.2, 1.3);

/// Seconds into the era swap, when one is running.
#[derive(Resource, Default)] struct Wipe { t: Option<f32>, flipped: bool }
#[derive(Component)] struct Curtain;
#[derive(Component)] struct CurtainYear;
const WIPE: f32 = 0.5;
/// After the camera exists.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)] pub struct Ready;

pub fn plugin(app: &mut App) {
    app.add_message::<View>().init_resource::<CamRig>().init_resource::<Goal>().init_resource::<Wipe>().add_systems(Startup, setup)
        .add_systems(Update, (swap, control).chain().after(pointer).in_set(Flow::Input))
        .add_systems(Update, (drive, cutaway).chain().in_set(Flow::React));
}
fn setup(mut commands: Commands) {
    commands.spawn((MainCam, IsDefaultUiCamera, Camera3d::default(), Projection::from(OrthographicProjection { scaling_mode: ScalingMode::FixedVertical { viewport_height: 13.0 }, near: 15.0, far: 110.0, ..OrthographicProjection::default_3d() }), Transform::default()));
    commands.spawn((Curtain, Node { position_type: PositionType::Absolute, width: percent(104), height: percent(100), left: percent(-120), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::horizontal(Val::Rem(0.8)), display: Display::None, ..default() }, BackgroundColor(theme::INK), BorderColor::all(theme::BRASS), GlobalZIndex(40), Pickable::IGNORE,
        children![(CurtainYear, theme::heading("", 6.0, theme::PAPER), Pickable::IGNORE)]));
}

/// Solo: Tab / bumpers / HUD flip the era behind a quick curtain.
fn swap(time: Res<Time>, settings: Res<Settings>, state: Res<State<AppState>>, mut c: ResMut<Controls>, mut s: ResMut<Session>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut ev: ParamSet<(MessageReader<SwapEra>, MessageWriter<SwapEra>)>, mut w: ResMut<Wipe>, mut cur: Query<(&mut Node, &mut BackgroundColor, &mut BorderColor), With<Curtain>>, mut year: Query<&mut Text, With<CurtainYear>>) {
    let can = *state.get() == AppState::Playing && s.mode == Mode::Solo;
    let asked = ev.p0().read().count() > 0;
    if !can { w.t = None; }
    if can && !ov.open() && c.take(Act::SwapEra) && !asked { ev.p1().write(SwapEra); }
    if can && asked && w.t.is_none() {
        if matches!(*ov, Overlay::Panel(_) | Overlay::PingWheel { .. }) { stack.pop(&mut ov); }
        if settings.reduce_motion { s.era = s.era.other(); return; }
        *w = Wipe { t: Some(0.0), flipped: false };
        let (pal, next) = (palette(s.game.chapter, s.era.other()), s.era.other());
        if let Ok((_, mut bg, mut b)) = cur.single_mut() { bg.0 = super::look::curtain(s.game.chapter, next); *b = BorderColor::all(hex(pal.accent)); }
        if let Ok(mut t) = year.single_mut() { t.0 = next.year().into(); }
    }
    let Ok((mut n, ..)) = cur.single_mut() else { return };
    let Some(t) = w.t else { if n.display != Display::None { n.display = Display::None; } return };
    let k = (t / WIPE).min(1.0);
    let ease = |x: f32| x * x * (3.0 - 2.0 * x);
    n.display = Display::Flex;
    n.left = percent(if k < 0.42 { -110.0 + 108.0 * ease(k / 0.42) } else if k < 0.58 { -2.0 } else { -2.0 + 112.0 * ease((k - 0.58) / 0.42) });
    if k >= 0.42 && !w.flipped { w.flipped = true; s.era = s.era.other(); }
    w.t = if k >= 1.0 { None } else { Some(t + time.delta_secs().min(0.05)) };
}

/// Player camera input -> `Goal`.
fn control(time: Res<Time>, settings: Res<Settings>, state: Res<State<AppState>>, ov: Res<Overlay>, rig: Res<CamRig>, keys: Res<ButtonInput<KeyCode>>, mut c: ResMut<Controls>, analog: Res<Analog>, mouse: Res<Mouse>, hover: Res<super::interact::Hover>, mut wheel: MessageReader<MouseWheel>, mut pinch: MessageReader<PinchGesture>, cam: Query<&Camera, With<MainCam>>, mut g: ResMut<Goal>, mut actions: MessageReader<View>) {
    if *state.get() != AppState::Playing || ov.open() || rig.cinematic { wheel.clear(); pinch.clear(); actions.clear(); g.orbiting = false; return; }
    let dt = time.delta_secs();
    let view = cam.single().ok().and_then(|c| c.logical_viewport_size()).unwrap_or(vec2(1280.0, 800.0));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let zoom_key = keys.any_pressed([KeyCode::SuperLeft, KeyCode::SuperRight, KeyCode::ControlLeft, KeyCode::ControlRight]);
    let (mut orbit, mut pan, mut zoom) = (Vec2::ZERO, Vec2::ZERO, 0.0f32);
    // Drags. Clicking empty space latches orbiting when "toggle drag" is on.
    if settings.toggle_drag { if g.orbiting && mouse.click.iter().any(|b| *b) || c.just(Act::Back) && g.orbiting { g.orbiting = false; c.take(Act::Back); } else if (mouse.click[0] || mouse.click[1]) && hover.prop.is_none() { g.orbiting = true; } } else { g.orbiting = false; }
    if mouse.drag[2] || shift && (mouse.drag[0] || mouse.drag[1]) { pan += mouse.delta; }
    else if mouse.drag[0] || mouse.drag[1] || g.orbiting { orbit += mouse.delta; }
    for e in wheel.read().filter(|_| mouse.world) {
        match e.unit {
            MouseScrollUnit::Line => zoom -= e.y * 0.12,
            // Trackpads and Magic Mouse: two fingers orbit, with shift pan, with cmd/ctrl zoom.
            MouseScrollUnit::Pixel => if zoom_key { zoom -= e.y * 0.006 } else if shift { pan += vec2(e.x, e.y) } else { orbit += vec2(e.x, e.y) * 0.8 },
        }
    }
    for p in pinch.read() { zoom -= p.0 * 1.6; }
    let axis = |a, b| c.held(b) as i32 as f32 - c.held(a) as i32 as f32;
    // Analog triggers also register as held zoom buttons: prefer the finer value.
    zoom -= dt * 1.4 * if analog.zoom != 0.0 { analog.zoom } else { axis(Act::ZoomOut, Act::ZoomIn) };
    let turn = analog.orbit.x + axis(Act::OrbitLeft, Act::OrbitRight);
    g.yaw += -orbit.x * 0.0075 + turn * dt * 2.0;
    g.pitch = (g.pitch + orbit.y * 0.006 + analog.orbit.y * dt * 1.4).clamp(PITCH.0, PITCH.1);
    let right = vec3(g.yaw.cos(), 0.0, -g.yaw.sin());
    let rise = 1.0 / g.pitch.cos().max(0.35);
    if pan != Vec2::ZERO { let k = g.height / view.y; g.pan += right * -pan.x * k + Vec3::Y * pan.y * k * rise; }
    if zoom != 0.0 {
        let old = g.height;
        g.zoom(zoom.clamp(-0.6, 0.6).exp());
        // Keep the point under the cursor where it is. Pan and height ease with the same factor, so it holds throughout.
        if let Some(p) = mouse.pos.filter(|_| mouse.world) { let o = (p - view / 2.0) * (old - g.height) / view.y; g.pan += right * o.x - Vec3::Y * o.y * rise; }
    }
    g.pan = clamp_pan(g.pan);
    for &action in actions.read() { g.view(action); }
    if c.just(Act::ResetView) { g.view(View::Reset); }
}
fn clamp_pan(p: Vec3) -> Vec3 { let h = vec2(p.x, p.z).clamp_length_max(6.0); vec3(h.x, p.y.clamp(-3.5, 4.5), h.y) }
/// Shortest signed angle.
fn wrap(a: f32) -> f32 { (a + PI).rem_euclid(TAU) - PI }

pub fn drive(time: Res<Time>, s: Res<Session>, mut g: ResMut<Goal>, mut rig: ResMut<CamRig>, mut q: Query<(&mut Transform, &mut Projection), With<MainCam>>) {
    // Somebody else (cinematic, screenshot) moved the rig: adopt it.
    if rig.yaw != g.seen.0 { g.yaw = rig.yaw; } if rig.pitch != g.seen.1 { g.pitch = rig.pitch; } if rig.height != g.seen.2 { g.height = rig.height; }
    if !rig.cinematic {
        let k = 1.0 - (-14.0 * time.delta_secs()).exp();
        rig.yaw += (g.yaw - rig.yaw) * k; rig.pitch += (g.pitch - rig.pitch) * k; rig.height += (g.height - rig.height) * k;
        let d = (g.pan - g.cur_pan) * k; g.cur_pan += d;
        rig.target = room_origin(s.era) + Vec3::Y * 1.2 + g.cur_pan;
    }
    g.seen = (rig.yaw, rig.pitch, rig.height);
    for (mut t, mut p) in &mut q {
        let dir = vec3(rig.yaw.sin() * rig.pitch.cos(), rig.pitch.sin(), rig.yaw.cos() * rig.pitch.cos());
        *t = Transform::from_translation(rig.target + dir * super::look::DIST).looking_at(rig.target, Vec3::Y);
        if let Projection::Orthographic(o) = &mut *p { o.scaling_mode = ScalingMode::FixedVertical { viewport_height: rig.height }; }
    }
}
/// Walls facing the camera sink to the dado rail and fold what hangs on them down with them.
fn cutaway(time: Res<Time>, rig: Res<CamRig>, mut slabs: Query<(&WallSlab, &mut Transform), Without<WallMount>>, mut mounts: Query<(&WallMount, &mut Transform, &mut Visibility)>) {
    let dir = vec3(rig.yaw.sin(), 0.0, rig.yaw.cos());
    let k = 1.0 - (-11.0 * time.delta_secs()).exp();
    let step = |w: crate::kit::WallSide, y: f32| { let edge = if y > 0.5 { -0.08 } else { -0.02 }; let goal = if w.normal().dot(dir) > edge { 1.0 } else { 0.05 }; let n = y + (goal - y) * k; if (n - goal).abs() < 1e-3 { goal } else { n } };
    for (w, mut t) in &mut slabs { let y = step(w.0, t.scale.y); if y != t.scale.y { t.scale.y = y; } }
    for (w, mut t, mut v) in &mut mounts {
        let y = step(w.0, t.scale.y); if y != t.scale.y { t.scale.y = y; }
        v.set_if_neq(if y > 0.1 { Visibility::Inherited } else { Visibility::Hidden });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_steps_and_reset() {
        let mut g = Goal { pan: Vec3::X, yaw: 1.9, ..default() };
        let height = g.height;
        g.view(View::In);
        assert!((height / g.height - 1.1).abs() < 0.001);
        g.view(View::Out);
        assert!((g.height - height).abs() < 0.001);
        assert_eq!(g.pan, Vec3::X);
        for _ in 0..40 { g.view(View::Out); }
        assert_eq!(g.height, ZOOM.1);
        for _ in 0..40 { g.view(View::In); }
        assert_eq!(g.height, ZOOM.0);
        g.view(View::Reset);
        assert_eq!((g.pan, g.height), (Vec3::ZERO, height));
        assert!((g.yaw - FRAC_PI_4).abs() < 0.001);
    }
    #[test] fn wraps_and_clamps() { assert!((wrap(TAU + 0.5) - 0.5).abs() < 1e-5 && (wrap(-PI - 0.5) - (PI - 0.5)).abs() < 1e-5); assert!(clamp_pan(Vec3::splat(99.0)).length() < 8.0); }
}
