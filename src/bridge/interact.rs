//! Pointer and keyboard interaction with props: picking, highlight, tooltip, clicks.
use super::{camera::MainCam, input::*};
use crate::{core::*, face::GlyphIcons, kit::*, palette::{hex, palette}, settings::Settings, sim::*, ui::theme};
use bevy::{camera::{primitives::Aabb, visibility::NoFrustumCulling}, light::{NotShadowCaster, NotShadowReceiver}, picking::mesh_picking::{MeshPickingSettings, ray_cast::{MeshRayCast, MeshRayCastSettings, RayCastVisibility}}, prelude::*, render::render_resource::Face as Cull, ui::UiTransform, window::{CursorIcon, PrimaryWindow, SystemCursorIcon}};

/// The prop under the pointer or selected with keys/gamepad.
#[derive(Resource, Default)] pub struct Hover { pub prop: Option<(Entity, PropId)>, /// chosen with arrows, not the mouse
    pub keys: bool, /// world point under the cursor
    pub point: Option<Vec3> }
/// Meshes this module adds on top of the scene (never picked, never copied).
#[derive(Component)] pub struct Overlaid;
/// The highlight of the hovered prop.
#[derive(Component)] struct Hull;
#[derive(Component)] struct Tooltip;
#[derive(Component)] struct TipText;
#[derive(Component)] struct TipIcon;
/// Little squash when a prop is clicked, applied around transform propagation so it never disturbs `Bindings`.
#[derive(Component)] struct Bounce { t: f32, saved: Transform }
#[derive(Resource, Clone)] struct Looks { outline: Handle<StandardMaterial>, lift: Handle<StandardMaterial> }

pub fn plugin(app: &mut App) {
    // We cast our own rays: only props matter, and only when the pointer is over the world.
    app.insert_resource(MeshPickingSettings { require_markers: true, ..default() }).init_resource::<Hover>().init_resource::<Nudge>()
        .add_systems(Startup, setup)
        .add_systems(Update, (pick, select, activate).chain().after(pointer).in_set(Flow::Input))
        .add_systems(Update, (highlight, tooltip, (idle, markers).chain()).after(super::camera::drive).in_set(Flow::React))
        .add_systems(PostUpdate, (bounce_apply.before(TransformSystems::Propagate), bounce_restore.after(TransformSystems::Propagate)));
}
fn setup(mut commands: Commands, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(Looks {
        outline: mats.add(StandardMaterial { unlit: true, cull_mode: Some(Cull::Front), ..default() }),
        lift: mats.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, ..default() }),
    });
    commands.spawn((Tooltip, Node { position_type: PositionType::Absolute, display: Display::None, align_items: AlignItems::Center, column_gap: Val::Rem(0.4), padding: UiRect::axes(Val::Rem(0.6), Val::Rem(0.35)), border: UiRect::all(px(2)), border_radius: BorderRadius::all(Val::Rem(0.5)), ..default() }, BorderColor::all(theme::BRASS), BackgroundColor(theme::CARD), GlobalZIndex(20), Pickable::IGNORE,
        children![(TipIcon, theme::icon(default(), 1.1, theme::BRASS), Pickable::IGNORE), (TipText, theme::text("", 0.85, theme::PAPER), Pickable::IGNORE)]));
}

/// First prop along the ray. Decoration only blocks when it stands well in front of the prop.
fn pick(mouse: Res<Mouse>, s: Res<Session>, cam: Query<(&Camera, &GlobalTransform), With<MainCam>>, mut ray: MeshRayCast, pieces: Query<(), With<BoardPiece>>, tags: Query<&PropTag>, parents: Query<&ChildOf>, skip: Query<(), With<Overlaid>>, mut last: Local<Option<Vec2>>, mut h: ResMut<Hover>) {
    if let Some((e, _)) = h.prop { if tags.get(e).is_ok_and(|t| t.era == s.era) == false { *h = Hover::default(); } }
    let moved = mouse.pos != *last; *last = mouse.pos;
    if h.keys && (!moved || !mouse.world) { return; }
    h.keys = false; h.prop = None; h.point = None;
    if !mouse.world || mouse.drag.iter().any(|d| *d) { return; }
    let (Some(pos), Ok((cam, gt))) = (mouse.pos, cam.single()) else { return };
    let Ok(r) = cam.viewport_to_world(gt, pos) else { return };
    let filter = |e: Entity| !skip.contains(e);
    let hits = ray.cast_ray(r, &MeshRayCastSettings { visibility: RayCastVisibility::VisibleInView, filter: &filter, early_exit_test: &|_| false });
    // Board squares own the hit boxes. Decorative pieces, including the
    // transparent pieces from the other era, can rise in front of them.
    let board = s.game.chapter == Chapter::Clocktower;
    let mut front = None;
    h.point = hits.first().map(|x| x.1.point);
    for (e, hit) in hits {
        if board && parents.iter_ancestors(*e).any(|a| pieces.contains(a)) { continue; }
        if hit.distance - *front.get_or_insert(hit.distance) > 1.2 { break; }
        let tag = std::iter::once(*e).chain(parents.iter_ancestors(*e)).find_map(|a| tags.get(a).ok().map(|t| (a, *t)));
        if let Some((a, t)) = tag { if t.era == s.era { h.prop = Some((a, t.id)); h.point = Some(hit.point); } break; }
    }
}

pub fn activate(mouse: Res<Mouse>, mut c: ResMut<Controls>, h: Res<Hover>, s: Res<Session>, state: Res<State<AppState>>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut out: MessageWriter<Intent>, tf: Query<&Transform>, mut commands: Commands) {
    if *state.get() != AppState::Playing || ov.open() { return; }
    let Some((e, id)) = h.prop else { return };
    let (go, alt) = (mouse.click[0] && !h.keys || h.keys && c.take(Act::Confirm), mouse.click[1] && !h.keys || c.take(Act::AltConfirm));
    if !(go || alt) { return; }
    if let Ok(t) = tf.get(e) { commands.entity(e).insert(Bounce { t: 0.0, saved: *t }); }
    if alt { out.write(Intent { era: s.era, action: Action::Alt(id) }); }
    else if s.game.panel(s.era, id).is_some() { stack.push(&mut ov, Overlay::Panel(id)); }
    else { out.write(Intent { era: s.era, action: Action::Click(id) }); }
}

type Parts<'w, 's> = Query<'w, 's, (&'static Aabb, &'static GlobalTransform, &'static InheritedVisibility), Without<Overlaid>>;
/// Best candidate from `from` towards `dir` (any of 8 directions, y down). Falls back to a wider cone.
fn towards(from: Vec2, dir: Vec2, all: &[(usize, Vec2)]) -> Option<usize> {
    let dir = dir.normalize_or_zero();
    let best = |min: f32| all.iter().filter_map(|(i, p)| { let d = *p - from; let cos = d.normalize_or_zero().dot(dir); (d.length() > 4.0 && cos > min).then(|| (*i, d.length() / (cos * cos))) }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|b| b.0);
    best(0.7).or_else(|| best(0.35))
}
/// Arrows, d-pad and left stick walk between props by their place on screen.
fn select(mut c: ResMut<Controls>, s: Res<Session>, state: Res<State<AppState>>, ov: Res<Overlay>, cam: Query<(&Camera, &GlobalTransform), With<MainCam>>, tags: Query<(Entity, &PropTag)>, kids: Query<&Children>, parts: Parts, mut h: ResMut<Hover>) {
    if *state.get() != AppState::Playing || ov.open() { return; }
    const DIRS: [(Act, Vec2); 4] = [(Act::Up, Vec2::NEG_Y), (Act::Down, Vec2::Y), (Act::Left, Vec2::NEG_X), (Act::Right, Vec2::X)];
    let tap = DIRS.iter().filter(|d| c.just(d.0)).count() > 0;
    let Ok((cam, gt)) = cam.single() else { return };
    // A selected prop that folded away with its wall is no longer selected.
    if h.keys && !tap { if h.prop.is_some_and(|p| prop_center(p.0, &kids, &parts).is_none()) { *h = Hover::default(); } return; }
    if !tap { return; }
    let dir: Vec2 = DIRS.iter().filter(|d| c.held(d.0) || c.just(d.0)).map(|d| d.1).sum();
    for d in DIRS { c.take(d.0); }
    let view = cam.logical_viewport_size().unwrap_or(vec2(1280.0, 800.0));
    let props: Vec<(Entity, PropId, Vec3, Vec2)> = tags.iter().filter(|t| t.1.era == s.era).filter_map(|(e, t)| { let w = prop_center(e, &kids, &parts)?; let p = cam.world_to_viewport(gt, w).ok()?; (p.min_element() > 0.0 && p.x < view.x && p.y < view.y).then_some((e, t.id, w, p)) }).collect();
    let all: Vec<(usize, Vec2)> = props.iter().enumerate().map(|(i, p)| (i, p.3)).collect();
    let next = match h.prop.and_then(|(e, _)| props.iter().find(|p| p.0 == e)) {
        Some(p) => towards(p.3, dir, &all),
        None => all.iter().min_by(|a, b| a.1.distance(view / 2.0).total_cmp(&b.1.distance(view / 2.0))).map(|a| a.0),
    };
    if let Some(i) = next { *h = Hover { prop: Some((props[i].0, props[i].1)), keys: true, point: Some(props[i].2) }; } else if h.prop.is_some() { h.keys = true; }
}

/// Gentle pointer to something useful after a long time without progress.
#[derive(Resource, Default)] struct Nudge { idle: f32, prop: Option<PropId>, seen: Vec<PropId> }
const IDLE: f32 = 40.0;
fn idle(time: Res<Time>, s: Res<Session>, state: Res<State<AppState>>, ov: Res<Overlay>, mut fx: MessageReader<Fx>, tags: Query<&PropTag>, mut n: ResMut<Nudge>) {
    let progress = fx.read().any(|f| matches!(f.0, Effect::Solved(_) | Effect::Got { .. } | Effect::Sent { .. } | Effect::ChapterDone(_)));
    if *state.get() != AppState::Playing { *n = Nudge::default(); return; }
    let mut active: Vec<PropId> = tags.iter().filter(|t| t.era == s.era && s.game.active(t.era, t.id)).map(|t| t.id).collect();
    active.sort_by_key(|i| format!("{i:?}")); active.dedup();
    if progress || active != n.seen { *n = Nudge { seen: active, ..default() }; return; }
    if ov.open() { return; }
    n.idle += time.delta_secs();
    if n.idle > IDLE + 9.0 { n.idle = 10.0; n.prop = None; }
    if n.idle > IDLE && n.prop.is_none() {
        let next = s.game.solve().and_then(|(e, a)| match a { Action::Click(i) | Action::Alt(i) | Action::Button(i, _) | Action::Text(i, _) if e == s.era => Some(i), _ => None });
        n.prop = next.filter(|i| n.seen.contains(i)).or(n.seen.first().copied());
    }
}

#[derive(Component)] struct Marker(PropId);
/// Chapter marker over every prop (hold Reveal, or the setting), or over the one being hinted at.
fn markers(scale: Res<UiScale>, time: Res<Time>, s: Res<Session>, set: Res<Settings>, state: Res<State<AppState>>, ov: Res<Overlay>, c: Res<Controls>, n: Res<Nudge>, icons: Res<GlyphIcons>, cam: Query<(&Camera, &Transform), With<MainCam>>, tags: Query<(Entity, &PropTag)>, kids: Query<&Children>, parts: Parts,
    mut q: Query<(Entity, &Marker, &mut Node, &mut UiTransform, &mut BackgroundColor, &mut BorderColor)>, mut img: Query<&mut ImageNode>, mut commands: Commands) {
    let all = c.held(Act::Reveal) || set.always_markers;
    let mut spots: Vec<(PropId, Vec2)> = vec![];
    let blueprint = s.game.active(s.era, PropId::Blueprint);
    if *state.get() == AppState::Playing && !ov.open() && (all || blueprint || n.prop.is_some()) && let Ok((cam, tf)) = cam.single() {
        let gt = GlobalTransform::from(*tf);
        for (e, t) in &tags { if t.era == s.era && (all || n.prop == Some(t.id) || blueprint && t.id == PropId::Blueprint) && !spots.iter().any(|x| x.0 == t.id) && let Some(w) = prop_center(e, &kids, &parts) && let Ok(p) = cam.world_to_viewport(&gt, w) { spots.push((t.id, p / scale.0)); } }
    }
    let pal = palette(s.game.chapter, s.era);
    let (accent, wave) = (hex(pal.accent), if set.reduce_motion { 0.6 } else { 0.5 + 0.5 * (time.elapsed_secs() * 3.6).sin() });
    for (e, m, mut node, mut t, mut bg, mut b) in &mut q {
        let Some(i) = spots.iter().position(|x| x.0 == m.0) else { commands.entity(e).despawn(); continue };
        let (id, p) = spots.swap_remove(i);
        let hot = s.game.active(s.era, id);
        node.left = px(p.x); node.top = px(p.y);
        t.translation = Val2::percent(-50.0, -50.0);
        t.scale = Vec2::splat(if hot { 1.05 + 0.2 * wave } else { 0.8 });
        bg.0 = if hot { accent } else { theme::INK.with_alpha(0.82) };
        *b = BorderColor::all(if hot { theme::PAPER } else { accent.with_alpha(0.8) });
        for k in kids.iter_descendants(e) { if let Ok(mut i) = img.get_mut(k) { i.color = if hot { theme::INK } else { accent }; } }
    }
    for (id, p) in spots {
        commands.spawn((Marker(id), Node { position_type: PositionType::Absolute, left: px(p.x), top: px(p.y), padding: UiRect::all(Val::Rem(0.28)), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() }, UiTransform { translation: Val2::percent(-50.0, -50.0), scale: Vec2::ZERO, ..default() }, BackgroundColor(accent), BorderColor::all(accent), GlobalZIndex(3), Pickable::IGNORE,
            children![(ImageNode { image: icons.get(pal.marker), color: theme::INK, ..default() }, Node { width: Val::Rem(1.0), height: Val::Rem(1.0), ..default() }, Pickable::IGNORE)]));
    }
}

fn bounce_apply(time: Res<Time>, settings: Res<Settings>, mut q: Query<(&mut Transform, &mut Bounce)>) {
    for (mut t, mut b) in &mut q {
        b.saved = *t; b.t += time.delta_secs();
        let k = (b.t / 0.32).min(1.0);
        let amp = if settings.reduce_motion { 0.02 } else { 0.09 };
        t.scale *= 1.0 - amp * (k * std::f32::consts::TAU * 1.25).sin() * (1.0 - k) * 1.6;
    }
}
fn bounce_restore(mut commands: Commands, mut q: Query<(Entity, &mut Transform, &Bounce)>) {
    for (e, mut t, b) in &mut q { *t = b.saved; if b.t > 0.32 { commands.entity(e).remove::<Bounce>(); } }
}

/// Accent outline (inverted hull per piece) and a soft emissive lift over the hovered prop.
fn highlight(time: Res<Time>, s: Res<Session>, rig: Res<super::camera::CamRig>, h: Res<Hover>, looks: Res<Looks>, mut shown: Local<Option<Entity>>, old: Query<Entity, With<Hull>>, kids: Query<&Children>, parts: Query<(&Mesh3d, &Aabb, &GlobalTransform), Without<Overlaid>>, mut mats: ResMut<Assets<StandardMaterial>>, mut commands: Commands) {
    let want = h.prop.map(|p| p.0);
    if want.is_some() {
        let c = hex(palette(s.game.chapter, s.era).accent);
        let pulse = 0.5 + 0.5 * (time.elapsed_secs() * 4.0).sin();
        if let Some(mut m) = mats.get_mut(&looks.outline) { m.base_color = Color::from(c.to_linear() * 1.15); }
        if let Some(mut m) = mats.get_mut(&looks.lift) { m.base_color = Color::from(c.to_linear() * (0.13 + 0.07 * pulse)); }
    }
    if *shown == want { return; }
    *shown = want;
    for e in &old { commands.entity(e).try_despawn(); }
    let Some(root) = want else { return };
    // Same line width on screen at any zoom.
    let line = 0.0042 * rig.height;
    let mut pieces: Vec<(Entity, Vec3, Vec3)> = vec![];
    for e in std::iter::once(root).chain(kids.iter_descendants(root)) {
        let Ok((mesh, bb, gt)) = parts.get(e) else { continue };
        commands.spawn((Hull, Overlaid, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, mesh.clone(), MeshMaterial3d(looks.lift.clone()), Transform::default(), ChildOf(e)));
        let (c, m) = (gt.transform_point(bb.center.into()), gt.affine().matrix3);
        let h = Vec3::from(bb.half_extents);
        let h = Vec3::from(m.x_axis).abs() * h.x + Vec3::from(m.y_axis).abs() * h.y + Vec3::from(m.z_axis).abs() * h.z;
        pieces.push((e, c - h, c + h));
    }
    for (e, lo, hi) in &pieces {
        // Decals and inlays sit within a bigger piece: outlining them would draw lines across the prop.
        if pieces.iter().any(|(o, a, b)| o != e && lo.cmpge(*a - 0.07).all() && hi.cmple(*b + 0.07).all() && (*b - *a).length() > (*hi - *lo).length() * 1.02) { continue; }
        let Ok((mesh, bb, gt)) = parts.get(*e) else { continue };
        let (half, scale) = (Vec3::from(bb.half_extents), gt.scale().abs().max(Vec3::splat(1e-3)));
        if half.min_element() < 1e-3 { continue; }
        let grow = Vec3::ONE + Vec3::splat(line) / scale / half;
        commands.spawn((Hull, Overlaid, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, mesh.clone(), MeshMaterial3d(looks.outline.clone()), Transform::from_translation(Vec3::from(bb.center) * (Vec3::ONE - grow)).with_scale(grow), ChildOf(*e)));
    }
}

/// World-space centre of what is visible of a prop, from the bounds of its meshes.
pub fn prop_center(root: Entity, kids: &Query<&Children>, parts: &Query<(&Aabb, &GlobalTransform, &InheritedVisibility), Without<Overlaid>>) -> Option<Vec3> {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for e in std::iter::once(root).chain(kids.iter_descendants(root)) {
        let Ok((bb, gt, v)) = parts.get(e) else { continue };
        if !v.get() { continue; }
        for i in 0..8 { let c = Vec3::from(bb.center) + Vec3::from(bb.half_extents) * vec3(if i & 1 == 0 { 1.0 } else { -1.0 }, if i & 2 == 0 { 1.0 } else { -1.0 }, if i & 4 == 0 { 1.0 } else { -1.0 }); let w = gt.transform_point(c); lo = lo.min(w); hi = hi.max(w); }
    }
    (lo.x <= hi.x).then(|| (lo + hi) / 2.0)
}

fn tooltip(scale: Res<UiScale>, h: Res<Hover>, mouse: Res<Mouse>, s: Res<Session>, ov: Res<Overlay>, icons: Res<GlyphIcons>, cam: Query<(&Camera, &GlobalTransform), With<MainCam>>, kids: Query<&Children>, parts: Query<(&Aabb, &GlobalTransform, &InheritedVisibility), Without<Overlaid>>,
    mut tip: Query<(&mut Node, &ComputedNode), With<Tooltip>>, mut text: Query<&mut Text, With<TipText>>, mut icon: Query<&mut ImageNode, With<TipIcon>>, window: Query<Entity, With<PrimaryWindow>>, mut icon_was: Local<bool>, mut commands: Commands) {
    let (Ok((mut n, size)), Ok((cam, gt))) = (tip.single_mut(), cam.single()) else { return };
    let hot = h.prop.filter(|_| !ov.open());
    let hand = hot.is_some() && !h.keys;
    if hand != *icon_was { *icon_was = hand; if let Ok(w) = window.single() { commands.entity(w).insert(CursorIcon::from(if hand { SystemCursorIcon::Pointer } else { SystemCursorIcon::Default })); } }
    let label = hot.map(|(_, id)| s.game.label(s.era, id)).unwrap_or_default();
    let at = if h.keys { h.prop.and_then(|(e, _)| prop_center(e, &kids, &parts)).and_then(|p| cam.world_to_viewport(gt, p).ok()) } else { mouse.pos };
    let show = !label.is_empty() && at.is_some();
    let d = if show { Display::Flex } else { Display::None };
    if n.display != d { n.display = d; }
    let (Some(p), true, Some(view)) = (at, show, cam.logical_viewport_size()) else { return };
    if let Ok(mut t) = text.single_mut() { if t.0 != label { t.0 = label; } }
    if let Ok(mut i) = icon.single_mut() { let pal = palette(s.game.chapter, s.era); let g = icons.get(pal.marker); if i.image != g { i.image = g; } i.color = hex(pal.accent); }
    let q = place_tip(p / scale.0, size.size() * size.inverse_scale_factor(), view / scale.0);
    n.left = px(q.x); n.top = px(q.y);
}
/// Below-right of the pointer, flipped and clamped so the tip stays on screen.
fn place_tip(p: Vec2, size: Vec2, view: Vec2) -> Vec2 {
    let mut q = p + vec2(18.0, 20.0);
    if q.x + size.x > view.x - 8.0 { q.x = p.x - size.x - 12.0; }
    if q.y + size.y > view.y - 8.0 { q.y = p.y - size.y - 12.0; }
    q.min(view - size - 8.0).max(Vec2::splat(8.0))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn eight_ways() {
        let all: Vec<(usize, Vec2)> = (0..9).map(|i| (i, vec2((i % 3) as f32, (i / 3) as f32) * 100.0)).collect();
        for (d, want) in [((1, 0), 5), ((-1, 0), 3), ((0, 1), 7), ((0, -1), 1), ((1, 1), 8), ((-1, -1), 0), ((1, -1), 2), ((-1, 1), 6)] { assert_eq!(towards(all[4].1, vec2(d.0 as f32, d.1 as f32), &all), Some(want)); }
        assert_eq!(towards(all[0].1, Vec2::NEG_X, &all), None);
    }
    #[test] fn tip_stays_on_screen() {
        let (v, s) = (vec2(1280.0, 800.0), vec2(200.0, 40.0));
        for p in [vec2(0.0, 0.0), vec2(1279.0, 799.0), vec2(1279.0, 0.0), vec2(640.0, 790.0)] { let q = place_tip(p, s, v); assert!(q.min_element() >= 8.0 && q.x + s.x <= v.x - 8.0 && q.y + s.y <= v.y - 8.0, "{p} -> {q}"); }
    }
}
