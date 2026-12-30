//! Pings: the radial wheel, and the markers both players see at the same spot of their own room.
use super::{camera::MainCam, input::*, interact::{Hover, Overlaid, prop_center}};
use crate::{core::*, face::GlyphIcons, kit::*, palette::hex, rooms::room_origin, settings::Settings, sim::*, ui::theme};
use bevy::{camera::{primitives::Aabb, visibility::NoFrustumCulling}, light::{NotShadowCaster, NotShadowReceiver}, prelude::*, ui::UiTransform};
use std::f32::consts::{FRAC_PI_2, TAU};

/// How long a marker stays.
const LIFE: f32 = 6.0;
/// Wheel geometry in rem: petal distance, petal size, dead zone, farthest useful pointer distance.
const R: f32 = 5.4; const PETAL: f32 = 4.2; const HUB: f32 = 1.6; const REACH: f32 = 10.5;

#[derive(Component)] struct Wheel { center: Vec2, sel: Option<usize>, age: f32, from: Option<Vec2> }
#[derive(Component)] struct WheelBody;
#[derive(Component)] struct Petal(usize);
#[derive(Component)] struct Ping { local: Vec3, age: f32, from: Era }
#[derive(Component)] struct Pin;
#[derive(Component)] struct Ring(f32);
#[derive(Component)] struct Stem;
#[derive(Component)] struct Edge;
/// Parent of a ghost's pieces, slid towards the viewer: the view is orthographic, so it looks in place but never hides inside furniture.
#[derive(Component)] struct GhostRoot;
#[derive(Component)] struct Ghost { age: f32, mat: Handle<StandardMaterial>, color: Color }

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (open, wheel).chain().after(super::interact::activate).in_set(Flow::Input))
        .add_systems(Update, (arrive, ghosts).chain().in_set(Flow::React))
        .add_systems(Update, follow.after(super::camera::drive).in_set(Flow::React));
}
fn tint(e: Era) -> Color { match e { Era::Curator => theme::BRASS, Era::Archivist => theme::TEAL_TEXT } }
/// Keep a room-local point inside the diorama.
fn in_room(p: Vec3) -> Vec3 { p.clamp(vec3(-5.4, 0.0, -5.4), vec3(5.4, 5.4, 5.4)) }

fn open(mouse: Res<Mouse>, mut c: ResMut<Controls>, h: Res<Hover>, s: Res<Session>, state: Res<State<AppState>>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, cam: Query<(&Camera, &GlobalTransform), With<MainCam>>, kids: Query<&Children>, parts: Query<(&Aabb, &GlobalTransform, &InheritedVisibility), Without<Overlaid>>) {
    if *state.get() != AppState::Playing || ov.open() { return; }
    if !(mouse.click[2] || c.take(Act::Ping)) { return; }
    let Ok((cam, gt)) = cam.single() else { return };
    let o = room_origin(s.era);
    let center = h.prop.and_then(|(e, _)| prop_center(e, &kids, &parts));
    // Under the pointer; else the selected prop; else the floor under the pointer; else the middle of the room.
    let floor = || mouse.pos.filter(|_| mouse.world).and_then(|p| cam.viewport_to_world(gt, p).ok()).map(|r| r.origin + *r.direction * ((o.y - r.origin.y) / r.direction.y.min(-0.05)));
    let p = if h.keys { center } else { h.point }.or(center).or_else(floor).unwrap_or(o + Vec3::Y);
    let pos = o + in_room(p - o);
    let view = cam.logical_viewport_size().unwrap_or(vec2(1280.0, 800.0));
    let screen = mouse.pos.filter(|_| !h.keys && mouse.world).or_else(|| cam.world_to_viewport(gt, pos).ok()).unwrap_or(view / 2.0);
    stack.push(&mut ov, Overlay::PingWheel { pos, prop: h.prop.map(|p| p.1), screen });
}

/// Sector of the wheel for an offset from its centre: 0 up, 1 right, 2 down, 3 left.
fn sector(d: Vec2) -> usize { ((d.x.atan2(-d.y) / FRAC_PI_2).round() as i32).rem_euclid(4) as usize }
fn petal_dir(i: usize) -> Vec2 { [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X][i] }

fn wheel((scale, time): (Res<UiScale>, Res<Time<Real>>), mouse: Res<Mouse>, buttons: Res<ButtonInput<MouseButton>>, keys: Res<ButtonInput<KeyCode>>, set: Res<Settings>, rem: Res<RemSize>, icons: Res<GlyphIcons>, s: Res<Session>, mut c: ResMut<Controls>, (mut ov, mut stack): (ResMut<Overlay>, ResMut<OverlayStack>), cam: Query<&Camera, With<MainCam>>,
    mut q: Query<(Entity, &mut Wheel)>, mut body: Query<&mut UiTransform, (With<WheelBody>, Without<Petal>)>, mut petals: Query<(&Petal, &mut UiTransform, &mut BackgroundColor, &mut BorderColor), Without<WheelBody>>, mut out: MessageWriter<Intent>, mut commands: Commands) {
    let Overlay::PingWheel { pos, prop, screen } = *ov else { for (e, _) in &q { commands.entity(e).despawn(); } return };
    let Ok((_, mut w)) = q.single_mut() else {
        let view = cam.single().ok().and_then(|c| c.logical_viewport_size()).unwrap_or(vec2(1280.0, 800.0));
        let view = view / scale.0;
        let m = Vec2::splat(rem.0 * (R + PETAL / 2.0 + 2.2)).min(view / 2.0);
        spawn_wheel(&mut commands, &icons, (screen / scale.0).clamp(m, view - m), tint(s.era));
        return;
    };
    w.age += time.delta_secs();
    if w.from.is_none() { w.from = mouse.pos; }
    let first = w.age <= time.delta_secs();
    // Pointer (once it has moved), arrows, stick.
    let off = mouse.pos.map(|p| (p / scale.0 - w.center) / rem.0);
    if mouse.pos != w.from && let Some(d) = off { w.from = Some(Vec2::MAX); w.sel = (d.length() > HUB && d.length() < REACH).then(|| sector(d)); if mouse.delta == Vec2::ZERO { w.from = mouse.pos; } }
    for (i, a) in [Act::Up, Act::Right, Act::Down, Act::Left].into_iter().enumerate() { if c.take(a) { w.sel = Some(i); w.from = mouse.pos; } }
    let digit = [(KeyCode::Digit1, KeyCode::Numpad1), (KeyCode::Digit2, KeyCode::Numpad2), (KeyCode::Digit3, KeyCode::Numpad3), (KeyCode::Digit4, KeyCode::Numpad4)].iter().position(|k| keys.any_just_pressed([k.0, k.1]));
    let click = !first && buttons.any_just_pressed([MouseButton::Left, MouseButton::Middle]);
    // Hold, flick, release works too.
    let flick = w.age > 0.22 && (buttons.just_released(MouseButton::Middle) || keys.just_released(key_for(Act::Ping, &set.bindings))) && w.sel.is_some();
    let again = !first && c.take(Act::Ping);
    let yes = c.take(Act::Confirm);
    let pick = digit.or(if click || flick || again || yes { w.sel } else { None });
    let cancel = c.take(Act::Back) || buttons.just_pressed(MouseButton::Right) || (click || again) && w.sel.is_none();
    if let Some(i) = pick { out.write(Intent { era: s.era, action: Action::Ping { icon: PingIcon::ALL[i], pos: (pos - room_origin(s.era)).to_array(), prop } }); }
    if pick.is_some() || cancel { stack.pop(&mut ov); }
    let k = if set.reduce_motion { 1.0 } else { let x = (w.age / 0.16).min(1.0); 1.0 - (1.0 - x).powi(3) };
    for mut t in &mut body { t.scale = Vec2::splat(0.6 + 0.4 * k); }
    for (p, mut t, mut bg, mut b) in &mut petals {
        let on = w.sel == Some(p.0);
        t.scale = Vec2::splat(if on { 1.14 } else { 1.0 });
        bg.0 = if on { tint(s.era).mix(&theme::INK, 0.45) } else { theme::CARD };
        *b = BorderColor::all(if on { theme::PAPER } else { tint(s.era) });
    }
}
fn spawn_wheel(commands: &mut Commands, icons: &GlyphIcons, at: Vec2, color: Color) {
    let disc = |r: f32| Node { position_type: PositionType::Absolute, left: Val::Rem(-r), top: Val::Rem(-r), width: Val::Rem(r * 2.0), height: Val::Rem(r * 2.0), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Wheel { center: at, sel: None, age: 0.0, from: None }, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, BackgroundColor(theme::INK.with_alpha(0.28)), GlobalZIndex(45))).with_children(|r| {
        r.spawn((WheelBody, UiTransform::default(), Node { position_type: PositionType::Absolute, left: px(at.x), top: px(at.y), width: px(0), height: px(0), ..default() })).with_children(|w| {
            w.spawn((disc(R + 0.6), BackgroundColor(theme::INK.with_alpha(0.45)), BorderColor::all(color.with_alpha(0.45))));
            w.spawn((disc(0.5), BackgroundColor(color), BorderColor::all(theme::PAPER)));
            for (i, icon) in PingIcon::ALL.into_iter().enumerate() {
                let d = petal_dir(i) * R;
                w.spawn(Node { position_type: PositionType::Absolute, left: Val::Rem(d.x), top: Val::Rem(d.y), width: px(0), height: px(0), ..default() }).with_children(|p| {
                    p.spawn((Petal(i), UiTransform::default(), disc(PETAL / 2.0), BackgroundColor(theme::CARD), BorderColor::all(color))).with_children(|b| { b.spawn(theme::icon(icons.get(icon.glyph()), 2.1, theme::PAPER)); });
                    p.spawn((Node { position_type: PositionType::Absolute, left: Val::Rem(-5.0), width: Val::Rem(10.0), top: Val::Rem(PETAL / 2.0 - 0.45), justify_content: JustifyContent::Center, ..default() }, GlobalZIndex(46))).with_children(|l| {
                        l.spawn((Node { padding: UiRect::axes(Val::Rem(0.5), Val::Rem(0.12)), column_gap: Val::Rem(0.35), border_radius: BorderRadius::all(Val::Rem(0.6)), ..default() }, BackgroundColor(theme::INK))).with_children(|l| {
                            l.spawn(theme::text(format!("{}", i + 1), 0.75, color)); l.spawn(theme::text(icon.label(), 0.75, theme::PAPER));
                        });
                    });
                });
            }
        });
    });
}

/// A ping came in: marker at the same local spot, plus a ghost where the viewer's era lacks the prop.
fn arrive(mut fx: MessageReader<Fx>, mut reset: MessageReader<GameReset>, s: Res<Session>, icons: Res<GlyphIcons>, old: Query<(Entity, &Ping)>, old_ghosts: Query<Entity, With<Ghost>>, tags: Query<(Entity, &PropTag)>, roots: Query<(Entity, &RoomRoot, &GlobalTransform)>, kids: Query<&Children>, parents: Query<&ChildOf>,
    parts: Query<(&Mesh3d, &GlobalTransform), Without<Overlaid>>, vis: Query<(&Visibility, Has<WallMount>)>, mut mats: ResMut<Assets<StandardMaterial>>, mut commands: Commands) {
    let wipe = reset.read().count() > 0;
    let mut gone = vec![];
    for Fx(e) in fx.read() {
        match e {
            Effect::ChapterDone(_) => gone.extend(old.iter().map(|o| o.0).chain(&old_ghosts)),
            Effect::Ping { from, icon, pos, prop } => {
                gone.extend(old.iter().filter(|o| o.1.from == *from).map(|o| o.0)); gone.extend(&old_ghosts);
                let color = tint(*from);
                spawn_marker(&mut commands, &icons, *from, *icon, in_room(Vec3::from_array(*pos)), color);
                let Some(id) = prop else { continue };
                for (root, room, _) in roots.iter().filter(|r| s.mode == Mode::Solo || r.1.0 == s.era) {
                    if tags.iter().any(|t| t.1.id == *id && t.1.era == room.0) { continue; }
                    let Some((_, _, home)) = roots.iter().find(|r| r.1.0 != room.0) else { continue };
                    let ink = hex(match from { Era::Curator => 0xE08A12, Era::Archivist => 0x14A9A4 });
                    let mat = mats.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Blend, base_color: ink.with_alpha(0.0), ..default() });
                    let holder = commands.spawn((GhostRoot, Ghost { age: 0.0, mat: mat.clone(), color: ink }, Transform::default(), Visibility::default(), ChildOf(root))).id();
                    for (src, _) in tags.iter().filter(|t| t.1.id == *id) {
                        for e in std::iter::once(src).chain(kids.iter_descendants(src)) {
                            let Ok((mesh, gt)) = parts.get(e) else { continue };
                            // Parts switched off by the game stay off; the room itself and folded walls do not count.
                            if std::iter::once(e).chain(parents.iter_ancestors(e)).take_while(|a| !roots.contains(*a)).any(|a| vis.get(a).is_ok_and(|v| *v.0 == Visibility::Hidden && !v.1)) { continue; }
                            commands.spawn((Overlaid, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, mesh.clone(), MeshMaterial3d(mat.clone()), gt.reparented_to(home), ChildOf(holder)));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if wipe { gone.extend(old.iter().map(|o| o.0).chain(&old_ghosts)); }
    for e in gone { commands.entity(e).try_despawn(); }
}
fn spawn_marker(commands: &mut Commands, icons: &GlyphIcons, from: Era, icon: PingIcon, local: Vec3, color: Color) {
    let abs = |x: f32, y: f32, w: f32, h: f32| Node { position_type: PositionType::Absolute, left: Val::Rem(x), top: Val::Rem(y), width: Val::Rem(w), height: Val::Rem(h), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let round = |n: Node, b: f32| Node { border: UiRect::all(px(b)), border_radius: BorderRadius::MAX, ..n };
    commands.spawn((Ping { local, age: 0.0, from }, DespawnOnExit(AppState::Playing), Node { position_type: PositionType::Absolute, width: px(0), height: px(0), ..default() }, GlobalZIndex(8), Visibility::Hidden, Pickable::IGNORE)).with_children(|p| {
        for d in [0.0, 0.5] { p.spawn((Ring(d), UiTransform::default(), round(abs(-2.0, -2.0, 4.0, 4.0), 3.0), BorderColor::all(color), Pickable::IGNORE)); }
        p.spawn((Stem, abs(-0.09, -2.2, 0.18, 2.2), BackgroundColor(color), Pickable::IGNORE));
        p.spawn((Edge, UiTransform::default(), abs(-0.8, -0.8, 1.6, 1.6), Pickable::IGNORE)).with_children(|a| { a.spawn((ImageNode { image: icons.get(Glyph::Arrow), color, ..default() }, Node { width: Val::Rem(1.6), height: Val::Rem(1.6), ..default() }, Pickable::IGNORE)); });
        p.spawn((Pin, UiTransform::default(), abs(0.0, 0.0, 0.0, 0.0), Pickable::IGNORE)).with_children(|p| {
            p.spawn((round(abs(-1.6, -1.6, 3.2, 3.2), 3.0), BackgroundColor(theme::INK), BorderColor::all(color), Pickable::IGNORE)).with_children(|d| { d.spawn((theme::icon(icons.get(icon.glyph()), 1.8, color), Pickable::IGNORE)); });
            p.spawn((abs(-6.0, -3.2, 12.0, 1.4), Pickable::IGNORE)).with_children(|l| {
                l.spawn((Node { padding: UiRect::axes(Val::Rem(0.5), Val::Rem(0.1)), border_radius: BorderRadius::all(Val::Rem(0.6)), ..default() }, BackgroundColor(theme::INK), Pickable::IGNORE)).with_children(|l| { l.spawn((theme::text(format!("{}: {}", from.year(), icon.label()), 0.75, theme::PAPER), Pickable::IGNORE)); });
            });
        });
    });
}

/// Where a marker goes: its own spot, or the nearest point of the screen edge plus the direction to look in.
fn edge(p: Vec2, lo: Vec2, hi: Vec2) -> (Vec2, Option<Vec2>) {
    if p.cmpge(lo).all() && p.cmple(hi).all() { return (p, None); }
    let (c, half) = ((lo + hi) / 2.0, (hi - lo).max(Vec2::ONE) / 2.0);
    let d = p - c;
    (c + d / (d.abs() / half).max_element().max(1e-3), Some(d.normalize_or(Vec2::NEG_Y)))
}
fn follow(scale: Res<UiScale>, time: Res<Time>, s: Res<Session>, set: Res<Settings>, rem: Res<RemSize>, cam: Query<(&Camera, &Transform), With<MainCam>>, mut q: Query<(Entity, &mut Ping, &mut Node, &mut Visibility, &Children), (Without<Pin>, Without<Stem>, Without<Edge>, Without<Ring>)>,
    mut pins: Query<(&mut UiTransform, &mut Node), (With<Pin>, Without<Ring>, Without<Edge>)>, mut rings: Query<(&Ring, &mut UiTransform, &mut BorderColor, &mut Visibility), (Without<Pin>, Without<Edge>)>, mut stems: Query<&mut Visibility, (With<Stem>, Without<Ring>, Without<Edge>)>, mut edges: Query<(&mut UiTransform, &mut Node, &mut Visibility), (With<Edge>, Without<Pin>, Without<Ring>, Without<Stem>)>, mut commands: Commands) {
    let Ok((cam, tf)) = cam.single() else { return };
    let gt = GlobalTransform::from(*tf);
    let view = cam.logical_viewport_size().unwrap_or(vec2(1280.0, 800.0));
    let view = view / scale.0;
    for (e, mut p, mut n, mut v, kids) in &mut q {
        p.age += time.delta_secs();
        if p.age > LIFE { commands.entity(e).despawn(); continue; }
        let Ok(at) = cam.world_to_viewport(&gt, room_origin(s.era) + p.local) else { continue };
        // The pin floats above its point, so the top margin is larger.
        let (q, dir) = edge(at / scale.0, vec2(6.2, 7.0) * rem.0, view - vec2(6.2, 3.0) * rem.0);
        n.left = px(q.x); n.top = px(q.y); v.set_if_neq(Visibility::Inherited);
        let pop = if set.reduce_motion { 1.0 } else { let x = (p.age / 0.28).min(1.0); 1.0 + 2.2 * (x - 1.0).powi(3) + 1.2 * (x - 1.0).powi(2) };
        let out = ((LIFE - p.age) / 0.25).min(1.0);
        let bob = if set.reduce_motion || dir.is_some() { 0.0 } else { 0.18 * (p.age * 4.0).sin() };
        let on = if dir.is_none() { Visibility::Inherited } else { Visibility::Hidden };
        for k in kids.iter() {
            if let Ok((mut t, mut n)) = pins.get_mut(k) { t.scale = Vec2::splat((pop * out).max(0.0)); n.top = Val::Rem(if dir.is_none() { -3.6 + bob } else { 0.0 }); }
            if let Ok((r, mut t, mut c, mut v)) = rings.get_mut(k) {
                v.set_if_neq(on);
                let x = if set.reduce_motion { 0.4 + r.0 } else { (p.age / 1.6 + r.0).fract() };
                t.scale = vec2(1.0, 0.56) * (0.15 + x) * out; *c = BorderColor::all(tint(p.from).with_alpha((1.0 - x) * out));
            }
            if let Ok(mut v) = stems.get_mut(k) { v.set_if_neq(on); }
            if let Ok((mut t, mut n, mut v)) = edges.get_mut(k) {
                v.set_if_neq(if dir.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if let Some(d) = dir { let o = d * 2.5; n.left = Val::Rem(o.x - 0.8); n.top = Val::Rem(o.y - 0.8); t.rotation = Rot2::radians(d.x.atan2(-d.y)); }
            }
        }
    }
}
fn ghosts(time: Res<Time>, set: Res<Settings>, rig: Res<super::camera::CamRig>, mut q: Query<(Entity, &mut Ghost, &mut Transform), With<GhostRoot>>, mut mats: ResMut<Assets<StandardMaterial>>, mut commands: Commands) {
    let dir = vec3(rig.yaw.sin() * rig.pitch.cos(), rig.pitch.sin(), rig.yaw.cos() * rig.pitch.cos());
    for (e, mut g, mut t) in &mut q {
        t.translation = dir * 6.0;
        g.age += time.delta_secs();
        if g.age > LIFE { commands.entity(e).despawn(); continue; }
        let wave = if set.reduce_motion { 0.5 } else { 0.5 + 0.5 * (g.age * TAU / 1.6).sin() };
        let a = (g.age / 0.3).min(1.0) * ((LIFE - g.age) / 0.6).min(1.0) * (0.38 + 0.22 * wave);
        if let Some(mut m) = mats.get_mut(&g.mat) { m.base_color = g.color.with_alpha(a); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sectors_match_petals() { for i in 0..4 { assert_eq!(sector(petal_dir(i) * 50.0), i); assert_eq!(sector(petal_dir(i) * 50.0 + vec2(9.0, -9.0)), i); } }
    #[test] fn edges() {
        let (lo, hi) = (vec2(50.0, 80.0), vec2(1230.0, 750.0));
        assert_eq!(edge(vec2(600.0, 400.0), lo, hi), (vec2(600.0, 400.0), None));
        for p in [vec2(-900.0, 400.0), vec2(5000.0, -3000.0), vec2(640.0, 9000.0)] { let (q, d) = edge(p, lo, hi); assert!(d.is_some() && q.cmpge(lo - 0.01).all() && q.cmple(hi + 0.01).all(), "{p} {q}"); }
    }
    #[test] fn ping_positions_are_local() { let p = in_room(vec3(99.0, -3.0, 1.0)); assert_eq!(p, vec3(5.4, 0.0, 1.0)); }
}
