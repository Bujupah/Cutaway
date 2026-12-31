//! How the picture looks: sun, ambient mood per era, post-processing and the painted backdrop behind the diorama.
use super::{camera::{CamRig, MainCam, drive}, input::Mouse, interact::Overlaid};
use crate::{core::*, face::GlyphIcons, palette::{hex, palette}, rooms::ShowBoth, settings::Settings, sim::{Chapter, Era}, ui::theme};
use bevy::{asset::RenderAssetUsages, camera::{Exposure, Hdr, visibility::NoFrustumCulling}, core_pipeline::tonemapping::{DebandDither, Tonemapping}, light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster, NotShadowReceiver}, mesh::{Indices, PrimitiveTopology},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};

/// Distance from the camera to `CamRig::target`.
pub const DIST: f32 = 60.0;
/// The scene fits between these view depths; tight planes keep depth precise. MSAA without SSAO: Bevy's SSAO assumes a perspective view and only greys out flat floors here.
const NEAR: f32 = 15.0; const FAR: f32 = 110.0;
/// The current light and sky, easing towards the viewed era.
#[derive(Resource, Clone, Copy)] struct Mood { center: Oklcha, edge: Oklcha, sun: LinearRgba, lux: f32, ambient: LinearRgba, amb: f32 }
#[derive(Component)] struct Sky;
#[derive(Component)] struct Motif;
/// x, y in view heights from the centre, view depth, size in view heights, phase.
#[derive(Component)] struct Mote { at: Vec2, z: f32, size: f32, phase: f32 }
/// Drifts sideways and comes round again. x in half view widths, y and size in view heights.
#[derive(Component)] struct Cloud { at: Vec2, size: f32 }
#[derive(Resource)] struct Paint { sky: Handle<Mesh>, cloud: Handle<StandardMaterial>, mote: Handle<StandardMaterial>, near: Handle<StandardMaterial>, motif: Handle<StandardMaterial>, drawn: Option<(Oklcha, Oklcha)> }
const GRID: (u32, u32) = (32, 20);

pub fn plugin(app: &mut App) {
    app.insert_resource(DirectionalLightShadowMap { size: 4096 }).insert_resource(target(Chapter::Study, Era::Curator))
        .add_systems(PostStartup, setup.in_set(super::camera::Ready))
        .add_systems(Update, mood.after(drive).in_set(Flow::React))
        .add_systems(PostUpdate, backdrop.before(TransformSystems::Propagate));
}
/// Tame a palette colour for a full-screen fill.
fn soft(c: Oklcha) -> Oklcha { Oklcha { chroma: c.chroma.min(0.062), ..c } }
fn target(ch: Chapter, era: Era) -> Mood {
    let p = palette(ch, era);
    let (void, second) = (Oklcha::from(hex(p.void)), Oklcha::from(hex(p.second)));
    let night = void.lightness < 0.6;
    // Day outside, as on the front page: a warm noon in 1924, a cooler evening in 1994. The rooms keep a hint of their own colour.
    // Pale voids lean towards the secondary colour at the rim; dark ones sink into the night.
    let tint = |k: f32| soft(Oklcha::from(hex(p.void).mix(&hex(p.second), k)));
    let dim = if era == Era::Curator { 1.0 } else { 0.93 };
    let (center, edge) = if night { (Oklcha { lightness: 0.45, chroma: 0.08, ..void }, Oklcha { lightness: 0.22, chroma: 0.05, hue: void.hue - 28.0, alpha: 1.0 }) }
        else {
            let (sky, low) = match era { Era::Curator => (Oklcha::new(0.92, 0.055, 225.0, 1.0), Oklcha::new(0.78, 0.095, 236.0, 1.0)), Era::Archivist => (Oklcha::new(0.85, 0.05, 262.0, 1.0), Oklcha::new(0.66, 0.085, 272.0, 1.0)) };
            let (c, e) = (tint(0.06), tint(0.42));
            let own = |day: Oklcha, room: Oklcha| Oklcha::from(Oklaba::from(day).mix(&Oklaba::from(room), 0.18));
            (own(sky, Oklcha { lightness: (c.lightness * dim).min(0.93), ..c }), own(low, Oklcha { lightness: (second.lightness * 0.35 + void.lightness * 0.65) * 0.86 * dim, ..e }))
        };
    let (sun, lux, ambient, amb) = match era { Era::Curator => (0xFFEBCB, 8800.0, 0xFFF0E0, 2100.0), Era::Archivist => (0xE8F2FF, 7300.0, 0xD0E0F0, 1850.0) };
    Mood { center, edge, sun: hex(sun).to_linear(), lux, ambient: hex(ambient).to_linear(), amb }
}

fn setup(cam: Query<Entity, With<MainCam>>, icons: Res<GlyphIcons>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut commands: Commands) {
    let Ok(cam) = cam.single() else { return };
    commands.entity(cam).insert((Hdr, Msaa::Sample4, Tonemapping::KhronosPbrNeutral, DebandDither::Enabled, Exposure { ev100: 10.75 },
        Bloom { intensity: 0.22, prefilter: BloomPrefilter { threshold: 1.1, threshold_softness: 0.4 }, composite_mode: BloomCompositeMode::Additive, ..Bloom::NATURAL }));
    let look = Transform::from_xyz(3.2, 8.2, 7.2).looking_at(Vec3::ZERO, Vec3::Y);
    commands.spawn((DirectionalLight { illuminance: 9000.0, shadow_maps_enabled: true, shadow_depth_bias: 0.03, shadow_normal_bias: 1.4, ..default() }, cascade(false), look));

    // Painted sky: a coarse grid of vertex colours, so it interpolates in linear HDR without banding.
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    for y in 0..=GRID.1 { for x in 0..=GRID.0 { let (u, v) = (x as f32 / GRID.0 as f32, y as f32 / GRID.1 as f32); pos.push([u - 0.5, v - 0.5, 0.0]); uv.push([u, v]); } }
    for y in 0..GRID.1 { for x in 0..GRID.0 { let a = y * (GRID.0 + 1) + x; let b = a + GRID.0 + 1; idx.extend([a, a + 1, b + 1, a, b + 1, b]); } }
    let n = pos.len();
    let sky = meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; n]).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; n]).with_inserted_indices(Indices::U32(idx)));
    let dot = images.add(soft_dot(64));
    let flat = |tex: Option<Handle<Image>>| StandardMaterial { unlit: true, base_color_texture: tex, alpha_mode: AlphaMode::Blend, ..default() };
    let paint = Paint { sky: sky.clone(), cloud: mats.add(flat(Some(images.add(cloud())))), mote: mats.add(flat(Some(dot.clone()))), near: mats.add(flat(Some(dot))), motif: mats.add(flat(Some(icons.get(palette(Chapter::Study, Era::Curator).marker)))), drawn: None };
    let quad = meshes.add(Rectangle::new(1.0, 1.0));
    let extra = || (Overlaid, NotShadowCaster, NotShadowReceiver, NoFrustumCulling, ChildOf(cam));
    commands.spawn((Sky, extra(), Mesh3d(sky), MeshMaterial3d(mats.add(StandardMaterial { unlit: true, ..default() })), Transform::default()));
    commands.spawn((Motif, extra(), Mesh3d(quad.clone()), MeshMaterial3d(paint.motif.clone()), Transform::default()));
    let mut seed = 7u32;
    let mut rnd = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / (1u32 << 24) as f32 };
    for i in 0..46 {
        // Big soft blobs far away, small dust in the middle, a few motes drifting in front.
        let (z, size, m) = match i { 0..6 => (FAR - 3.0, 0.45 + 0.5 * rnd(), &paint.mote), 6..36 => (FAR - 5.0, 0.006 + 0.012 * rnd(), &paint.near), _ => (NEAR + 3.0, 0.005 + 0.007 * rnd(), &paint.near) };
        commands.spawn((Mote { at: vec2(rnd() * 2.0 - 1.0, rnd() - 0.5), z, size, phase: rnd() * 60.0 }, extra(), Mesh3d(quad.clone()), MeshMaterial3d(m.clone()), Transform::default()));
    }
    for (x, y, size) in [(-0.62, 0.3, 0.34), (0.7, 0.36, 0.28), (0.2, 0.43, 0.2), (-0.85, -0.12, 0.24), (0.9, -0.05, 0.36), (-0.2, 0.4, 0.26)] {
        commands.spawn((Cloud { at: vec2(x, y), size }, extra(), Mesh3d(quad.clone()), MeshMaterial3d(paint.cloud.clone()), Transform::default()));
    }
    commands.insert_resource(paint);
}
fn cascade(wide: bool) -> CascadeShadowConfig { CascadeShadowConfigBuilder { num_cascades: 1, minimum_distance: if wide { 25.0 } else { DIST - 17.0 }, maximum_distance: if wide { 100.0 } else { DIST + 17.0 }, ..default() }.build() }
/// A storybook cloud: a flat-bottomed heap of discs, white with a faint blue belly.
pub fn cloud() -> Image {
    const N: (u32, u32) = (256, 128);
    const PUFFS: [(f32, f32, f32); 6] = [(0.36, 0.7, 0.24), (0.68, 0.62, 0.3), (1.02, 0.5, 0.4), (1.38, 0.62, 0.28), (1.66, 0.72, 0.2), (1.0, 0.76, 0.22)];
    let mut d = Vec::with_capacity((N.0 * N.1 * 4) as usize);
    for y in 0..N.1 { for x in 0..N.0 {
        let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / N.1 as f32;
        let inside = PUFFS.iter().map(|c| c.2 - p.distance(vec2(c.0, c.1))).fold(f32::MIN, f32::max).min(0.9 - p.y);
        let a = (inside / 0.035).clamp(0.0, 1.0);
        let belly = ((p.y - 0.45) / 0.45).clamp(0.0, 1.0);
        d.extend([255 - (34.0 * belly) as u8, 255 - (16.0 * belly) as u8, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]);
    } }
    Image::new(Extent3d { width: N.0, height: N.1, depth_or_array_layers: 1 }, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}
fn soft_dot(n: u32) -> Image {
    let mut d = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n { for x in 0..n { let p = (vec2(x as f32, y as f32) + 0.5) / n as f32 * 2.0 - 1.0; let a = (1.0 - p.length()).clamp(0.0, 1.0); d.extend([255, 255, 255, (a * a * (3.0 - 2.0 * a) * 255.0) as u8]); } }
    Image::new(Extent3d { width: n, height: n, depth_or_array_layers: 1 }, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// Ease light and sky towards the viewed era. Cinematics grade the light themselves; only the sky follows their clear colour.
fn mood(time: Res<Time>, s: Res<Session>, state: Res<State<AppState>>, both: Res<ShowBoth>, rig: Res<CamRig>, mut m: ResMut<Mood>, mut clear: ResMut<ClearColor>, mut sun: Query<(&mut DirectionalLight, &mut CascadeShadowConfig)>, mut ambient: ResMut<GlobalAmbientLight>, mut cam: Query<&mut Projection, With<MainCam>>, mut was: Local<(Option<AppState>, Option<bool>)>) {
    let st = *state.get();
    let wide = both.0 || rig.cinematic;
    if was.1 != Some(wide) { was.1 = Some(wide); for (_, mut c) in &mut sun { *c = cascade(wide); } }
    // The victory show hangs its own scenery far behind the rooms.
    let planes = if st == AppState::Victory { (-60.0, 260.0) } else { (NEAR, FAR) };
    for mut p in &mut cam { if let Projection::Orthographic(o) = &*p && (o.near, o.far) != planes && let Projection::Orthographic(o) = &mut *p { (o.near, o.far) = planes; } }
    let film = matches!(st, AppState::Intro | AppState::Victory);
    if film { was.0 = Some(st); return; }
    let mut t = target(s.game.chapter, s.era);
    if st == AppState::Menu { let o = target(s.game.chapter, s.era.other()); t.sun = t.sun.mix(&o.sun, 0.5); t.lux = (t.lux + o.lux) / 2.0; t.ambient = t.ambient.mix(&o.ambient, 0.5); t.amb = (t.amb + o.amb) / 2.0; }
    let k = if was.0.is_none() { 1.0 } else { 1.0 - (-7.0 * time.delta_secs()).exp() };
    was.0 = Some(st);
    let mix = |a: Oklcha, b: Oklcha| Oklcha::from(Oklaba::from(a).mix(&Oklaba::from(b), k));
    *m = Mood { center: mix(m.center, t.center), edge: mix(m.edge, t.edge), sun: m.sun.mix(&t.sun, k), lux: m.lux.lerp(t.lux, k), ambient: m.ambient.mix(&t.ambient, k), amb: m.amb.lerp(t.amb, k) };
    for (mut l, _) in &mut sun { l.color = m.sun.into(); l.illuminance = m.lux; }
    ambient.color = m.ambient.into(); ambient.brightness = m.amb;
    clear.0 = m.center.into();
}

/// Glue sky, motif and dust to the camera and repaint them when the colours move.
fn backdrop(time: Res<Time>, s: Res<Session>, state: Res<State<AppState>>, set: Res<Settings>, clear: Res<ClearColor>, mouse: Res<Mouse>, icons: Res<GlyphIcons>, paint: Option<ResMut<Paint>>, mut mo: ResMut<Mood>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, cam: Query<(&Camera, &Projection), With<MainCam>>,
    mut q: Query<(&mut Transform, Option<&Mote>, Option<&Cloud>, Has<Motif>), Or<(With<Sky>, With<Motif>, With<Mote>, With<Cloud>)>>, mut lean: Local<Vec2>) {
    let (Some(mut paint), Ok((cam, Projection::Orthographic(o)))) = (paint, cam.single()) else { return };
    let view = cam.logical_viewport_size().unwrap_or(vec2(1280.0, 800.0));
    let aspect = view.x / view.y.max(1.0);
    let h = match o.scaling_mode { bevy::camera::ScalingMode::FixedVertical { viewport_height } => viewport_height, _ => 15.0 };
    if matches!(*state.get(), AppState::Intro | AppState::Victory) { let c = Oklcha::from(clear.0); mo.center = Oklcha { chroma: c.chroma.min(0.09), ..c }; mo.edge = Oklcha { lightness: c.lightness * 0.78, ..mo.center }; }
    if paint.drawn.is_none_or(|d| d != (mo.center, mo.edge)) {
        paint.drawn = Some((mo.center, mo.edge));
        let (a, b) = (Oklaba::from(mo.center), Oklaba::from(mo.edge));
        let mut col = Vec::with_capacity(((GRID.0 + 1) * (GRID.1 + 1)) as usize);
        for y in 0..=GRID.1 { for x in 0..=GRID.0 {
            // Glow a little above the middle, falling off to the corners and a touch darker at the bottom.
            let p = vec2((x as f32 / GRID.0 as f32 - 0.5) * 1.75, y as f32 / GRID.1 as f32 - 0.56);
            let r = (p.length() / 1.02).min(1.0);
            let mut c = a.mix(&b, r * r * (3.0 - 2.0 * r));
            c.lightness *= 1.0 - 0.09 * (0.5 - y as f32 / GRID.1 as f32).max(0.0) * 2.0;
            col.push(LinearRgba::from(c).to_f32_array());
        } }
        if let Some(mut m) = meshes.get_mut(&paint.sky) { m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col); }
        let night = mo.center.lightness < 0.6;
        let light = Color::from(Oklcha { lightness: (mo.center.lightness + if night { 0.3 } else { 0.12 }).min(0.985), ..mo.center });
        let calm = if set.high_contrast { 0.0 } else { 1.0 };
        for (h, a) in [(&paint.mote, if night { 0.10 } else { 0.22 }), (&paint.near, 0.75)] { if let Some(mut m) = mats.get_mut(h) { m.base_color = light.with_alpha(a * calm); } }
        if let Some(mut m) = mats.get_mut(&paint.cloud) { m.base_color = if night { light.with_alpha(0.12 * calm) } else { Color::WHITE.with_alpha(0.8 * calm) }; }
        if let Some(mut m) = mats.get_mut(&paint.motif) { m.base_color = light.with_alpha(if night { 0.055 } else { 0.13 } * calm); }
    }
    let g = icons.get(palette(s.game.chapter, s.era).marker);
    if mats.get(&paint.motif).is_some_and(|m| m.base_color_texture.as_ref() != Some(&g)) && let Some(mut m) = mats.get_mut(&paint.motif) { m.base_color_texture = Some(g); }
    let t = if set.reduce_motion { 0.0 } else { time.elapsed_secs_wrapped() };
    // Layers slide a little against the pointer.
    let want = if set.reduce_motion || *state.get() != AppState::Playing { Vec2::ZERO } else { mouse.pos.map_or(Vec2::ZERO, |p| (p / view - 0.5).clamp(Vec2::splat(-0.5), Vec2::splat(0.5)) * vec2(-1.0, 1.0)) };
    *lean = lean.lerp(want, 1.0 - (-3.0 * time.delta_secs()).exp());
    let film = matches!(*state.get(), AppState::Intro | AppState::Victory);
    for (mut tr, mote, cloud, motif) in &mut q {
        // Cinematics bring their own scenery: only the fine dust stays.
        if film && (motif || cloud.is_some() || mote.is_some_and(|m| m.size > 0.1)) { tr.scale = Vec3::ZERO; continue; }
        *tr = if let Some(m) = mote {
            let a = t * 0.11 + m.phase;
            let mut p = m.at * vec2(aspect * 0.5, 1.0) + vec2((a * 1.3).sin(), a.cos()) * 0.03;
            // Dust rises slowly and wraps.
            if m.size < 0.1 { p.y = (p.y + 0.6 + t * (0.004 + m.size * 0.5)).rem_euclid(1.2) - 0.6; }
            p += *lean * if m.z < DIST { 0.05 } else { 0.02 };
            Transform::from_translation((p * h).extend(-m.z)).with_scale(Vec3::splat(m.size * h))
        } else if let Some(c) = cloud {
            let edge = aspect * 0.5 + c.size;
            let x = (c.at.x * aspect * 0.5 + t * 0.006 * (1.4 - c.size) + edge).rem_euclid(2.0 * edge) - edge;
            Transform::from_translation(((vec2(x, c.at.y) + *lean * 0.03) * h).extend(-(FAR - 3.5))).with_scale(vec3(c.size, c.size * 0.5, 1.0) * h)
        } else if motif { Transform::from_translation(((vec2(0.0, 0.03) + *lean * 0.012) * h).extend(-(FAR - 4.0))).with_rotation(Quat::from_rotation_z(t * 0.012)).with_scale(Vec3::splat(1.55 * h)) }
        else { Transform::from_xyz(0.0, 0.0, -(o.far - 1.0)).with_scale(vec3(h * aspect * 1.01, h * 1.01, 1.0)) };
    }
}
/// Curtain colour for the era swap.
pub fn curtain(ch: Chapter, era: Era) -> Color { Color::from(target(ch, era).edge).mix(&theme::INK, 0.6) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn skies_are_calm() { for c in [Chapter::Study, Chapter::Clocktower, Chapter::Observatory] { for e in [Era::Curator, Era::Archivist] { let m = target(c, e); assert!(m.center.chroma < 0.09 && m.center.lightness > m.edge.lightness, "{c:?} {e:?}"); } } }
}
