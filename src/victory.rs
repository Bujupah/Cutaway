//! Victory cinematic, end card and credits. (Owner: victory agent.)
//!
//! The show is a pure function of its clock: every pose is computed from `Show::t`, so it can be skipped or
//! resumed anywhere. Only sounds and speech are events, fired when the clock passes their cue.
use crate::{audio::PlaySfx, bridge::{camera::{CamRig, MainCam}, input::{Act, Controls}}, core::*, face::{Face, GlyphIcons}, kit::*, net::*, palette::hex, rooms::ShowBoth,
    settings::Settings, sim::{Chapter, Effect, Era, Game, Glyph, PropId, Sfx}, ui::{focus::{Btn, Focus, FocusScope, Pressed}, subtitles::{Caption, ClearSpeech, Speak}, theme}};
use bevy::{asset::RenderAssetUsages, input::mouse::{MouseScrollUnit, MouseWheel}, light::NotShadowCaster, mesh::{Indices, PrimitiveTopology}, prelude::*};
use std::{collections::HashMap, f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU}};

// ---- the cue sheet, in seconds ----
const SLIDE: f32 = 2.2;
const MERGE: f32 = 5.0;
const DOME: f32 = 6.6;
const WOBBLE: f32 = 7.6;
const EJECT: f32 = 10.4;
const LAND: f32 = 13.6;
const TEAPOT: f32 = 15.9;
const WADDLE: f32 = 16.6;
const HOP: f32 = 19.9;
const HONK: f32 = 21.2;
const LOOK: f32 = 22.4;
const NOD: f32 = 23.4;
const CARD: f32 = 26.6;

const LINES: [(f32, f32, &str); 6] = [
    (0.5, 4.6, "Congratulations. You have communicated like functioning adults. It has been noted."),
    (5.9, 4.0, "1924 and 1994 are now one room. Please do not touch the wobbling."),
    (10.9, 2.6, "Staff may exit through the roof. Staff are exiting through the roof."),
    (14.1, 3.6, "Your security deposit has, regrettably, always been in 1959."),
    (18.0, 3.0, "The tea is seventy years old. It is also, somehow, still hot."),
    (23.9, 3.0, "Eye contact. During working hours. I shall look away."),
];
const CUES: [(f32, Sfx); 15] = [
    (SLIDE, Sfx::WoodSlide), (MERGE, Sfx::Clang), (MERGE + 0.15, Sfx::Fanfare), (DOME, Sfx::Thump), (WOBBLE, Sfx::GearTurn), (WOBBLE + 1.4, Sfx::GearTurn),
    (EJECT, Sfx::Boing), (EJECT + 0.1, Sfx::SlideWhistle), (LAND, Sfx::Boing), (LAND + 0.35, Sfx::Boing), (LAND + 0.9, Sfx::Birdsong), (TEAPOT, Sfx::Clang),
    (HOP, Sfx::Boing), (HONK, Sfx::Honk), (CARD, Sfx::PartyHorn),
];

// ---- places ----
const ISLAND: Vec3 = vec3(0.0, 30.0, 0.0);
/// Chair scale: widened so that a goose fits between two colleagues.
const CHAIR: Vec3 = vec3(1.72, 1.15, 1.15);
const SEAT_X: f32 = 0.7;
const SEAT_Y: f32 = 0.1;
const GOOSE_SEAT: Vec3 = vec3(0.0, 0.3, 0.12);
/// Rotation that turns +z towards the camera and +x to screen right.
fn facing() -> Quat { Quat::from_rotation_y(FRAC_PI_4) }
fn stage() -> Transform { Transform::from_translation(ISLAND).with_rotation(facing()) }

// ---- easing ----
fn seg(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
fn smooth(x: f32) -> f32 { x * x * (3.0 - 2.0 * x) }
fn ss(t: f32, a: f32, b: f32) -> f32 { smooth(seg(t, a, b)) }
/// Damped spring kick starting at 0: 1 at `t = 0`, ringing out within a second.
fn ring(t: f32) -> f32 { if t < 0.0 { 0.0 } else { (-4.5 * t).exp() * (13.0 * t).cos() } }
fn bump(t: f32, a: f32, b: f32) -> f32 { (seg(t, a, b) * PI).sin().max(0.0) }
fn rnd(i: u32, salt: u32) -> f32 { let x = (i.wrapping_mul(2654435761) ^ salt.wrapping_mul(0x9E37_79B9)).wrapping_mul(0x85EB_CA6B); ((x ^ (x >> 15)) & 0xFFFF) as f32 / 65535.0 }

#[derive(Resource, Default)]
struct Show { t: f32, merged: bool, lights: Option<(Color, f32, Transform, f32)> }
/// Everything the cinematic spawned.
#[derive(Component)] struct Prop3d;
/// This room was half dismantled and gilded: it must be rebuilt before anyone plays in it again.
#[derive(Component)] struct Ruined;
#[derive(Component)] struct Gilded;
#[derive(Component)] struct Sky;
#[derive(Component)] struct Star(f32);
#[derive(Component)] struct Cloud(f32, Vec3);
#[derive(Component)] struct Dome;
#[derive(Component)] struct DomeCap;
#[derive(Component)] struct GoldLight;
#[derive(Component)] struct Chair;
#[derive(Component)] struct Drift(Vec3);
#[derive(Component)] struct Spark(u32, bool);
#[derive(Component)] struct Firefly(u32);
#[derive(Component)] struct Veil;
#[derive(Component)] struct Hint;
#[derive(Component)] struct SkipBtn;
#[derive(Component)] struct EndCard;
#[derive(Component, Clone, Copy, PartialEq)] enum EndBtn { Again, Credits, Menu }
#[derive(Component)] struct JoinNote;
#[derive(Component)] struct CreditsRoot;
#[derive(Component)] struct CreditsClose;
#[derive(Component, Default)] struct Scroller { hands_on: bool, wait: f32 }

#[derive(Component, Clone, Copy, PartialEq, Debug)] enum Who { Person(Era), Goose, Teapot }
/// Named child nodes of the model with their rest transforms, filled in once the scene has loaded.
#[derive(Component, Default)] struct Parts(HashMap<String, (Entity, Transform)>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Show>()
        .add_systems(OnEnter(AppState::Victory), enter)
        .add_systems(OnExit(AppState::Victory), exit)
        .add_systems(Update, (advance, merge_rooms, find_parts, act, scenery, end_buttons).chain().in_set(Flow::Input).run_if(in_state(AppState::Victory)))
        .add_systems(Update, gild.after(Flow::React).run_if(in_state(AppState::Victory)))
        .add_systems(Update, to_victory.in_set(Flow::React).run_if(in_state(AppState::Playing)))
        .add_systems(Update, credits.in_set(Flow::Input))
        .add_systems(PostUpdate, sky.before(TransformSystems::Propagate).run_if(in_state(AppState::Victory)));
}

/// Let the last lever pull sink in, then roll the finale.
fn to_victory(time: Res<Time>, s: Res<Session>, mut fx: MessageReader<Fx>, mut left: Local<Option<f32>>, mut next: ResMut<NextState<AppState>>) {
    let won = fx.read().any(|f| matches!(f.0, Effect::Victory));
    if s.game.chapter != Chapter::Victory { *left = None; return; }
    if won || left.is_none() { left.get_or_insert(2.5); }
    if let Some(x) = left.as_mut() { *x -= time.delta_secs(); if *x <= 0.0 { *left = None; next.set(AppState::Victory); } }
}

// ---- set building ----
fn enter(mut commands: Commands, mut show: ResMut<Show>, mut both: ResMut<ShowBoth>, mut ov: ResMut<Overlay>, mut clear: MessageWriter<ClearSpeech>, set: Res<Settings>,
    mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, assets: Res<AssetServer>, mut cache: ResMut<KitCache>) {
    *show = Show::default();
    both.0 = true;
    *ov = Overlay::None;
    clear.write(ClearSpeech);
    let sky_mesh = meshes.add(sky_mesh());
    let dome_mesh = meshes.add(dome_mesh(4.9, 0.3));
    let unlit = mats.add(StandardMaterial { unlit: true, fog_enabled: false, cull_mode: None, ..default() });
    let glass = mats.add(StandardMaterial { base_color: hex(0xFFDF8A).with_alpha(0.2), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.2, cull_mode: None, emissive: hex(0xE3A535).to_linear() * 0.15, ..default() });

    let world = commands.spawn((Prop3d, Transform::default(), Visibility::default())).id();
    let mut k = Kit { commands: &mut commands, meshes: &mut meshes, mats: &mut mats, images: &mut images, assets: &assets, cache: &mut cache, era: Era::Curator, parent: world };

    // Backdrop: dusk with stars, sized in "screen tenths" and glued to the camera by `sky`.
    let backdrop = k.group(Vec3::ZERO);
    k.commands.entity(backdrop).insert((Sky, Visibility::Hidden));
    k.on(backdrop, |k| {
        let p = k.parent;
        k.commands.spawn((Mesh3d(sky_mesh), MeshMaterial3d(unlit), NotShadowCaster, Transform::default(), ChildOf(p)));
        for i in 0..70 {
            let s = k.ball(0.022 + 0.03 * rnd(i, 3), vec3(rnd(i, 1) * 26.0 - 13.0, 0.4 + 9.0 * rnd(i, 2).sqrt(), 0.5), Mat::new(0xFFF6D8).glow(3.0));
            k.commands.entity(s).insert((Star(i as f32), NotShadowCaster));
        }
        // A large, unhurried sun.
        let sun = k.cyl(1.5, 0.02, vec3(-3.4, -2.2, 0.4), Mat::new(0xFFD36B).glow(1.6));
        k.pose(sun, Transform::from_xyz(-3.4, -2.2, 0.4).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
        k.commands.entity(sun).insert(NotShadowCaster);
        for (i, (x, y, s)) in [(-5.2, -2.6, 1.0f32), (-1.4, -3.3, 1.25), (3.4, -1.3, 0.8), (6.4, -2.9, 1.3), (-7.6, 0.9, 0.7), (1.2, 2.6, 0.5)].into_iter().enumerate() {
            let c = k.group_t(Transform::from_xyz(x, y, 1.2).with_scale(Vec3::splat(s)));
            k.commands.entity(c).insert(Cloud(0.03 + 0.02 * i as f32, vec3(x, y, 1.2)));
            k.on(c, |k| for (dx, dy, r) in [(-0.75, 0.0, 0.34f32), (-0.3, 0.14, 0.48), (0.3, 0.08, 0.42), (0.8, -0.03, 0.28)] {
                let b = k.ball(r, vec3(dx, dy, 0.0), Mat::new(0xF7B9A0).glow(0.35));
                k.pose(b, Transform::from_xyz(dx, dy, 0.0).with_scale(vec3(1.35, 0.62, 0.3)));
                k.commands.entity(b).insert(NotShadowCaster);
            });
        }
    });

    // The golden dome that completes the merged observatory, and the cap that will not survive it.
    let gold = Mat::new(0xF0B63C).metal().glow(0.12);
    let dome = k.group(Vec3::ZERO);
    k.commands.entity(dome).insert((Dome, Visibility::Hidden));
    k.on(dome, |k| {
        let p = k.parent;
        k.commands.spawn((Mesh3d(dome_mesh), MeshMaterial3d(glass), NotShadowCaster, Transform::from_xyz(0.0, 5.25, 0.0), ChildOf(p)));
        k.cube(vec3(0.3, 5.2, 0.3), vec3(5.15, 2.6, 5.15), gold);
        for s in [-1.0, 1.0] { k.cube(vec3(10.6, 0.3, 0.36), vec3(0.0, 5.12, 5.15 * s), gold); k.cube(vec3(0.36, 0.3, 10.6), vec3(5.15 * s, 5.12, 0.0), gold); }
        k.ring(4.9, 0.14, vec3(0.0, 5.3, 0.0), gold);
        k.ring(1.45, 0.12, vec3(0.0, 5.25 + 4.68, 0.0), gold);
        for i in 0..8 {
            let a = TAU * (i as f32 + 0.5) / 8.0;
            let pts: Vec<Vec3> = (0..=7).map(|j| { let e = j as f32 / 7.0 * (FRAC_PI_2 - 0.3); vec3(a.cos() * e.cos() * 4.9, 5.25 + e.sin() * 4.9, a.sin() * e.cos() * 4.9) }).collect();
            k.pipe(0.07, &pts, gold);
        }
    });
    let cap = k.group(Vec3::ZERO);
    k.commands.entity(cap).insert((DomeCap, Visibility::Hidden));
    k.on(cap, |k| { k.taper(0.35, 1.5, 0.5, vec3(0.0, 0.2, 0.0), gold); k.cyl(0.12, 0.5, vec3(0.0, 0.6, 0.0), gold); k.ball(0.28, vec3(0.0, 1.0, 0.0), gold); });
    let l = k.light(vec3(1.0, 7.0, 1.0), 0xFFC24A, 0.0, 30.0);
    k.commands.entity(l).insert(GoldLight);

    // The island.
    let isle = k.group_t(stage());
    k.on(isle, island);

    // Cast.
    for (name, who, scale) in [("curator", Who::Person(Era::Curator), 1.0), ("archivist", Who::Person(Era::Archivist), 1.0), ("goose", Who::Goose, 1.0), ("teapot", Who::Teapot, 1.0)] {
        let e = k.model(name, ISLAND, 0.0, scale);
        k.commands.entity(e).insert((who, Parts::default()));
    }
    for i in 0..if set.reduce_motion { 24 } else { 90 } {
        let m = [Mat::new(0xFFD25E).glow(1.6), Mat::new(0xF0B63C).metal(), Mat::new(0xFFF0B8).glow(1.0)][i as usize % 3];
        let e = k.cube_b(vec3(0.17, 0.17, 0.05), 0.012, Vec3::ZERO, m);
        k.commands.entity(e).insert((Spark(i, false), Visibility::Hidden, NotShadowCaster));
    }
    for i in 0..22 { let m = [Mat::new(0x7FB04A), Mat::new(0xF3E6C8), Mat::new(0xF0654A)][i as usize % 3]; let e = k.cube_b(vec3(0.05, 0.14, 0.03), 0.008, Vec3::ZERO, m); k.commands.entity(e).insert((Spark(i, true), Visibility::Hidden)); }
    for i in 0..16 { let e = k.ball(0.028, Vec3::ZERO, Mat::new(0xFFE27A).glow(5.0)); k.commands.entity(e).insert((Firefly(i), NotShadowCaster)); }

    commands.spawn((Prop3d, Veil, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::NONE), GlobalZIndex(5), Pickable::IGNORE));
    commands.spawn((Prop3d, Hint, Node { position_type: PositionType::Absolute, right: Val::Rem(1.0), top: Val::Rem(1.0), ..default() }, GlobalZIndex(20), children![(SkipBtn, theme::button("Skip"))]));
}

/// Built in stage space: +z faces the camera, +x is screen right, y = 0 is the lawn.
fn island(k: &mut Kit) {
    let (grass, dark, dirt, rock) = (Mat::new(0x7FB04A), Mat::new(0x5F9440), Mat::new(0x8A5B3A), Mat::new(0x6E5A57));
    let c = k.cyl(3.1, 0.3, vec3(0.0, -0.15, 0.0), grass);
    k.pose(c, Transform::from_xyz(0.0, -0.15, 0.0).with_scale(vec3(1.0, 1.0, 0.86)));
    for (r0, r1, h, y, m) in [(3.0, 2.5, 0.5, -0.5, dirt), (2.4, 1.6, 0.7, -1.05, dirt), (1.5, 0.7, 0.8, -1.75, rock), (0.65, 0.12, 0.7, -2.45, rock)] {
        let c = k.taper(r0, r1, h, Vec3::ZERO, m);
        k.pose(c, Transform::from_xyz(0.0, y, 0.0).with_scale(vec3(1.0, 1.0, 0.86)));
    }
    for i in 0..16 {
        // Grass lip hanging over the edge.
        let a = TAU * i as f32 / 16.0;
        let b = k.ball(0.42 + 0.14 * rnd(i, 7), Vec3::ZERO, if i % 3 == 0 { dark } else { grass });
        k.pose(b, Transform::from_xyz(a.cos() * 2.85, -0.2, a.sin() * 2.45).with_scale(vec3(1.2, 0.5, 1.2)));
    }
    for i in 0..34 {
        let (a, r) = (TAU * rnd(i, 11), 1.35 + 1.5 * rnd(i, 12));
        let p = vec3(a.cos() * r, 0.0, a.sin() * r * 0.86);
        if p.z > 0.3 && p.x.abs() < 0.8 || p.x > 1.2 && p.z > -0.2 { continue; }
        let g = k.group_t(Transform::from_translation(p).with_rotation(Quat::from_rotation_y(a * 3.0)));
        k.on(g, |k| {
            for d in [-1.0f32, 0.0, 1.0] { let t = k.taper(0.004, 0.03, 0.24, Vec3::ZERO, dark); k.pose(t, Transform::from_xyz(d * 0.05, 0.1, 0.0).with_rotation(Quat::from_rotation_z(-d * 0.35))); }
            if i % 3 == 0 { let c = [0xF3E6C8, 0xF0654A, 0xF6C84C][i as usize / 3 % 3]; k.cyl(0.012, 0.3, vec3(0.0, 0.15, 0.05), dark); k.ball(0.055, vec3(0.0, 0.31, 0.05), Mat::new(c).glow(0.2)); }
        });
    }
    let c = k.model("lawn_chair", Vec3::ZERO, 0.0, 1.0);
    k.pose(c, Transform::from_scale(CHAIR));
    k.commands.entity(c).insert(Chair);
    // Croquet was attempted.
    for (x, z) in [(-2.05, 0.75), (-1.55, 1.35)] { let r = k.ring(0.16, 0.018, Vec3::ZERO, STEEL); k.pose(r, Transform::from_xyz(x, 0.06, z).with_rotation(Quat::from_rotation_y(0.7) * Quat::from_rotation_x(FRAC_PI_2))); }
    k.ball(0.09, vec3(-1.95, 0.09, 1.35), Mat::new(0xF0654A).satin());
    k.light(vec3(-2.4, 2.6, 2.6), 0xFFB45E, 260_000.0, 12.0);

    // The security deposit, on its own island, in its own year. Out of reach, as ever.
    let far = k.group(Vec3::ZERO);
    let at = vec3(4.3, 1.45, -3.2);
    k.commands.entity(far).insert(Drift(at));
    k.on(far, |k| {
        k.cyl(0.62, 0.14, vec3(0.0, -0.07, 0.0), grass);
        k.taper(0.58, 0.3, 0.32, vec3(0.0, -0.3, 0.0), dirt);
        k.taper(0.28, 0.04, 0.32, vec3(0.0, -0.6, 0.0), rock);
        let sack = k.ball(0.23, Vec3::ZERO, Mat::new(0xC9A66B));
        k.pose(sack, Transform::from_xyz(-0.24, 0.2, 0.05).with_scale(vec3(1.0, 0.95, 0.9)));
        k.taper(0.13, 0.05, 0.13, vec3(-0.24, 0.45, 0.05), Mat::new(0xC9A66B));
        k.cyl(0.07, 0.03, vec3(-0.24, 0.395, 0.05), Mat::new(0x9C2F3A));
        k.face(Vec2::splat(0.2), vec3(-0.24, 0.2, 0.27), Vec3::Z, Face::text("$", 0x5E3E24, None), 0.0);
        k.cyl(0.03, 0.6, vec3(0.24, 0.3, 0.0), DARK_OAK);
        k.cube(vec3(0.6, 0.3, 0.05), vec3(0.24, 0.66, 0.02), OAK);
        k.face(vec2(0.54, 0.25), vec3(0.24, 0.66, 0.05), Vec3::Z, Face::text("1959", 0xFFF3D0, Some(0x5E3E24)), 0.25);
    });
}

/// Backdrop gradient, 10 units = the height of the view.
fn sky_mesh() -> Mesh {
    let stops = [(-30.0, 0xF4BB54u32), (-9.0, 0xF4BB54), (-5.0, 0xF7B267), (-2.6, 0xF08A6B), (0.2, 0xB45C86), (3.0, 0x5E4488), (6.0, 0x2C2A63), (30.0, 0x17173F)];
    let (mut pos, mut nor, mut col, mut idx) = (vec![], vec![], vec![], vec![]);
    for (i, (y, c)) in stops.into_iter().enumerate() {
        for x in [-40.0f32, 40.0] { pos.push([x, y, 0.0]); nor.push([0.0, 0.0, 1.0]); col.push(hex(c).to_linear().to_f32_array()); }
        if i > 0 { let b = i as u32 * 2; idx.extend([b - 2, b - 1, b + 1, b - 2, b + 1, b]); }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col).with_inserted_indices(Indices::U32(idx))
}
/// Hemisphere with a hole of `hole` radians at the top.
fn dome_mesh(r: f32, hole: f32) -> Mesh {
    let (cols, rows) = (40u32, 10u32);
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    for j in 0..=rows { let e = j as f32 / rows as f32 * (FRAC_PI_2 - hole); for i in 0..=cols { let a = TAU * i as f32 / cols as f32; let n = vec3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()); pos.push((n * r).to_array()); nor.push(n.to_array()); } }
    for j in 0..rows { for i in 0..cols { let a = j * (cols + 1) + i; let b = a + cols + 1; idx.extend([a, b, a + 1, a + 1, b, b + 1]); } }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor).with_inserted_indices(Indices::U32(idx))
}

fn exit(mut commands: Commands, q: Query<Entity, With<Prop3d>>, ruined: Query<(), With<Ruined>>, mut show: ResMut<Show>, mut both: ResMut<ShowBoth>, mut rig: ResMut<CamRig>, mut ov: ResMut<Overlay>,
    mut clear: MessageWriter<ClearSpeech>, mut reset: MessageWriter<GameReset>, mut sun: Query<(&mut DirectionalLight, &mut Transform)>, mut amb: ResMut<GlobalAmbientLight>) {
    for e in &q { commands.entity(e).despawn(); }
    if !ruined.is_empty() { reset.write(GameReset); }
    if let Some((c, lux, t, a)) = show.lights.take() { for (mut l, mut tr) in &mut sun { l.color = c; l.illuminance = lux; *tr = t; } amb.brightness = a; }
    both.0 = false;
    *rig = CamRig::default();
    if *ov == Overlay::Credits { *ov = Overlay::None; }
    clear.write(ClearSpeech);
}

// ---- the show ----
fn advance(time: Res<Time>, controls: Res<Controls>, mut pressed: MessageReader<Pressed>, skip: Query<(), With<SkipBtn>>, hint: Query<Entity, With<Hint>>, card: Query<(), With<EndCard>>, mut show: ResMut<Show>, s: Res<Session>, icons: Res<GlyphIcons>,
    mut focus: ResMut<Focus>, mut commands: Commands, mut sfx: MessageWriter<PlaySfx>, mut speak: MessageWriter<Speak>, mut hush: MessageWriter<ClearSpeech>, mut caption: MessageWriter<Caption>) {
    let wants_out = pressed.read().any(|p| skip.contains(p.0)) || controls.just(Act::SkipCutscene) || controls.just(Act::Back);
    let was = show.t;
    // A hitch while models load must not swallow half the show.
    show.t += time.delta_secs().min(0.1);
    // Development: VICTORY_AT=12.5 freezes the show at that second (for `--shot`).
    #[cfg(debug_assertions)]
    if let Some(at) = std::env::var("VICTORY_AT").ok().filter(|_| cfg!(debug_assertions)).and_then(|x| x.parse().ok()) { show.t = at; }
    if wants_out && was > 0.0 && was < CARD {
        show.t = CARD;
        hush.write(ClearSpeech);
        sfx.write(PlaySfx(Sfx::Honk));
        caption.write(Caption(Sfx::Honk.caption().into()));
    } else {
        let hit = |at: f32| was < at && show.t >= at;
        for (at, x) in CUES { if hit(at) { sfx.write(PlaySfx(x)); if !x.caption().is_empty() { caption.write(Caption(x.caption().into())); } } }
        for (at, secs, text) in LINES { if hit(at) { speak.write(Speak { speaker: "Barnaby".into(), text: text.into(), secs }); } }
    }
    if show.t >= CARD && card.is_empty() {
        for e in &hint { commands.entity(e).despawn(); }
        focus.0 = Some(spawn_card(&mut commands, &s, &icons));
    }
}

/// Where a whole diorama is at time `t`.
fn room_xf(era: Era, t: f32, calm: bool) -> Transform {
    let home = crate::rooms::room_origin(era);
    if t < MERGE {
        // A little run-up, then they go for it.
        let x = seg(t, SLIDE, MERGE);
        let away = if calm { 0.0 } else { 0.07 * bump(t, SLIDE, SLIDE + 1.1) };
        let p = if calm { smooth(x) } else { x * x * x };
        return Transform::from_translation(home * (1.0 + away - p));
    }
    let amp = if calm { 0.12 } else { 1.0 };
    let w = seg(t, WOBBLE, EJECT).powf(1.6) * (1.0 - ss(t, EJECT, EJECT + 1.2));
    let hit = ring(t - MERGE) * 0.6 + ring(t - DOME) * 0.5 - ring(t - EJECT) * 1.4;
    let squat = smooth(seg(t, EJECT - 0.35, EJECT)) * (1.0 - seg(t, EJECT, EJECT + 0.05));
    let sy = 1.0 - amp * (0.05 * hit + 0.1 * squat);
    let tilt = Quat::from_rotation_z(0.085 * amp * w * (t * 9.0).sin()) * Quat::from_rotation_x(0.07 * amp * w * (t * 11.3).cos());
    let foot = vec3(0.0, -3.2, 0.0);
    Transform { translation: foot + tilt * (-foot * sy), rotation: tilt, scale: vec3(2.0 - sy, sy, 2.0 - sy) }
}
/// 0 at the diorama, 1 on the island; shared by camera, sky and figurines.
fn ascent(t: f32) -> f32 { let x = seg(t, EJECT + 0.12, EJECT + 2.5); 1.0 - (1.0 - x).powi(2) }

/// Everyone's gaze is somewhere: the camera direction for the given moment.
fn view(t: f32, calm: bool, aspect: f32) -> (Vec3, f32, f32) {
    let wide = |w: f32, h: f32| h.max(w / aspect);
    let a = if calm { if t > EJECT + 0.7 { 1.0 } else { 0.0 } } else { ascent(t - 0.12) };
    let near = if calm { a } else { ss(t, LAND - 1.0, LAND + 1.6) };
    let close = ss(t, SLIDE + 0.8, MERGE + 0.4);
    let start = (Vec3::Y * 0.6, wide(43.0, 25.0));
    let room = (Vec3::Y * 3.0, wide(19.0, 20.5) - 0.8 * ss(t, WOBBLE, EJECT));
    let isle = (ISLAND + Vec3::Y * (0.75 + 0.9 * (1.0 - near)), 13.0 + (wide(9.6, 6.6) - 13.0) * near);
    let (p, h) = (start.0.lerp(room.0, close), start.1 + (room.1 - start.1) * close);
    let card = ss(t, CARD - 0.2, CARD + 1.4);
    let nod = ss(t, HONK + 0.3, NOD) * (1.0 - card);
    let right = facing() * Vec3::X;
    let target = p.lerp(isle.0, a) + right * (1.95 * card) + Vec3::Y * (0.12 * nod - 0.05 * card);
    (target, h + (isle.1 - h) * a - 1.5 * nod + 0.5 * card, 0.58 + (0.27 - 0.58) * a)
}

fn act(show: Res<Show>, set: Res<Settings>, mut rig: ResMut<CamRig>, cam: Query<&Camera, With<MainCam>>, mut roots: Query<(&RoomRoot, &mut Transform), Without<Who>>, mut cast: Query<(&Who, &Parts, &mut Transform)>, mut limbs: Query<&mut Transform, (Without<Who>, Without<RoomRoot>)>) {
    let (t, calm) = (show.t, set.reduce_motion);
    let aspect = cam.iter().find_map(|c| c.logical_viewport_size()).map_or(1.6, |s| s.x / s.y.max(1.0));
    let (target, height, pitch) = view(t, calm, aspect);
    rig.cinematic = true;
    rig.yaw = FRAC_PI_4;
    rig.target = target; rig.height = height; rig.pitch = pitch;
    for (r, mut tr) in &mut roots { *tr = room_xf(r.0, t, calm); }
    for (who, parts, mut tr) in &mut cast {
        let mut pose: Vec<(&str, Quat, Vec3)> = vec![];
        *tr = match who { Who::Person(e) => person(*e, t, calm, pitch, &mut pose), Who::Goose => goose(t, calm, &mut pose), Who::Teapot => teapot(t, calm, &mut pose) };
        for (name, rot, off) in pose { if let Some((e, rest)) = parts.0.get(name) { if let Ok(mut l) = limbs.get_mut(*e) { *l = Transform { translation: rest.translation + off, rotation: rest.rotation * rot, scale: rest.scale }; } } }
    }
}

type Pose = Vec<(&'static str, Quat, Vec3)>;
fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }
/// Extra honks once the card is up. The goose is not on a schedule; it only looks that way.
fn honk(t: f32) -> f32 { bump(t, HONK, HONK + 0.75).max(if t > CARD + 8.0 { bump((t - CARD - 8.0) % 17.0, 0.0, 0.7) } else { 0.0 }) }

fn person(era: Era, t: f32, calm: bool, pitch: f32, pose: &mut Pose) -> Transform {
    let side = if era == Era::Curator { -1.0 } else { 1.0 };
    let land = if era == Era::Curator { LAND } else { LAND + 0.35 };
    let seat = stage() * Transform::from_xyz(side * SEAT_X, SEAT_Y, 0.02).with_rotation(rx(-0.1));
    let amp = if calm { 0.3 } else { 1.0 };
    let breathe = (t * 2.1 + side).sin() * 0.012;
    if t < EJECT {
        let hop = 0.45 * amp * (bump(t, MERGE, MERGE + 0.4) + 0.5 * bump(t, DOME, DOME + 0.35));
        let w = seg(t, WOBBLE, EJECT);
        let local = Transform::from_translation(facing() * vec3(side * 0.85, hop, 3.0)).with_rotation(facing() * rz(side * -0.16 * amp * bump(t, SLIDE + 1.4, MERGE)));
        // Each waves at nobody in particular, then holds on.
        let wave = bump(t, 0.4, SLIDE);
        let up = if w > 0.0 { 1.0 * smooth((w * 3.0).min(1.0)) } else { 0.0 };
        let flail = (t * 15.0).sin() * 0.3 * w * amp;
        pose.push(("Head", ry(0.25 * (t * 1.3 + side).sin() * (1.0 - w)) * rx(breathe + 0.1 * w), Vec3::ZERO));
        pose.push(("ArmL", rz(1.1 * up + flail) * rx(-2.5 * wave * f32::from(side > 0.0)) * rz(0.3 * wave * (t * 9.0).sin()), Vec3::ZERO));
        pose.push(("ArmR", rz(-1.1 * up + flail) * rx(-1.2 * wave * f32::from(side < 0.0)), Vec3::ZERO));
        pose.push(("LegL", rx(flail * 0.5), Vec3::ZERO)); pose.push(("LegR", rx(-flail * 0.5), Vec3::ZERO));
        return room_xf(era, t, calm) * local;
    }
    if t < land {
        let from = room_xf(era, EJECT, calm) * Transform::from_translation(facing() * vec3(side * 0.85, 0.0, 3.0));
        let rise = EJECT + 2.5;
        let apex = seat.translation.y + 3.0;
        let v = seg(t, rise, land);
        let y = if t < rise { let x = seg(t, EJECT, rise); from.translation.y + (apex - from.translation.y) * (1.0 - (1.0 - x).powi(2)) } else { apex + (seat.translation.y - apex) * v * v };
        // Funnel through the hatch, pass in front of the island (invisible in an orthographic view), then drop onto the chair.
        let q = smooth(((y - from.translation.y) / 8.0).clamp(0.0, 1.0));
        let toward = vec3(FRAC_PI_4.sin() * pitch.cos(), pitch.sin(), FRAC_PI_4.cos() * pitch.cos());
        let mut p = from.translation.lerp(seat.translation, q);
        p.y = y;
        p += toward * 9.0 * smooth(((y - 12.0) / 6.0).clamp(0.0, 1.0)) * (1.0 - smooth(v));
        let turn = if calm { 0.0 } else { TAU * 2.0 * side * ss(t, EJECT + 0.25, land - 0.15) };
        let flap = (t * 17.0 + side).sin() * 0.45 * amp;
        let sit = ss(t, land - 0.5, land);
        pose.push(("Head", rx(-0.25 * (1.0 - sit)), Vec3::ZERO));
        pose.push(("ArmL", rz((2.2 + flap) * (1.0 - 0.6 * sit)), Vec3::ZERO)); pose.push(("ArmR", rz((-2.2 + flap) * (1.0 - 0.6 * sit)), Vec3::ZERO));
        pose.push(("LegL", rx(flap * (1.0 - sit) - 1.42 * sit), Vec3::ZERO)); pose.push(("LegR", rx(-flap * (1.0 - sit) - 1.42 * sit), Vec3::ZERO));
        let mid = Vec3::Y * 0.85;
        let rot = facing() * rz(turn);
        return Transform::from_translation(p + facing() * mid - rot * mid).with_rotation(rot);
    }
    // Seated, with dignity gradually returning.
    let b = ring(t - land) * amp;
    let mate = if era == Era::Curator { ring(t - land - 0.35) * 0.4 * amp } else { 0.0 };
    let start = bump(t, HONK, HONK + 0.4) * amp;
    let tea = if era == Era::Archivist { ss(t, TEAPOT - 0.5, TEAPOT) } else { 0.0 };
    let goose_watch = ss(t, WADDLE, WADDLE + 0.8) * (1.0 - ss(t, HONK + 0.5, LOOK));
    let look = ss(t, LOOK, NOD);
    // One slow nod each, not quite in unison: that would be coordination.
    let n = NOD + 0.25 + if side > 0.0 { 0.35 } else { 0.0 };
    let nod = 0.34 * bump(t, n, n + 1.3);
    let goose_x = goose_path(t).0.x;
    let watch = ((goose_x - side * SEAT_X) / 1.6).atan();
    let up_look = -0.45 * tea * (1.0 - ss(t, TEAPOT, TEAPOT + 0.4)) + if side > 0.0 { 0.4 * bump(t, TEAPOT + 0.1, TEAPOT + 0.9) } else { 0.0 };
    let yaw = watch * goose_watch - side * 1.05 * look;
    pose.push(("Head", ry(yaw) * rx(up_look + 0.3 * goose_watch + nod + breathe), Vec3::ZERO));
    let hold = -0.95 * tea;
    let fling = 1.4 * start + 0.5 * b.max(0.0);
    pose.push(("ArmL", rz(0.12 + fling) * rx(-0.35 * (1.0 - tea) + hold) * ry(-0.35 * tea), Vec3::ZERO));
    pose.push(("ArmR", rz(-0.12 - fling) * rx(-0.35 * (1.0 - tea) + hold) * ry(0.35 * tea), Vec3::ZERO));
    // Heels tap when content.
    let kick = 0.1 * (t * 2.6 + side).sin() * ss(t, NOD + 1.6, NOD + 2.4) * amp;
    pose.push(("LegL", rx(-1.42 + 0.3 * b + kick), Vec3::ZERO)); pose.push(("LegR", rx(-1.42 + 0.3 * b - kick), Vec3::ZERO));
    let mut s = seat;
    s.translation.y += 0.18 * (1.0 - (t - land).min(1.0)) * b.abs() + 0.08 * mate.abs() + 0.16 * start;
    s.scale = vec3(1.0 + 0.1 * b, 1.0 - 0.14 * b + breathe * 0.5, 1.0 + 0.1 * b);
    s
}

/// Goose position on the lawn (stage space), its heading, and how hard it is walking.
fn goose_path(t: f32) -> (Vec3, f32, f32) {
    let pts = [vec3(2.25, 0.0, 0.35), vec3(1.9, 0.0, 1.45), vec3(0.9, 0.0, 1.95), vec3(0.0, 0.0, 1.55)];
    let end = HOP - 0.7;
    if t < WADDLE { return (pts[0], 0.9, 0.0); }
    if t < end {
        // Quadratic-ish blend through the points; heading follows the tangent.
        let at = |x: f32| { let f = x.clamp(0.0, 1.0) * 3.0; let i = (f as usize).min(2); let u = f - i as f32; let g = |j: i32| pts[j.clamp(0, 3) as usize]; let (a, b, c, d) = (g(i as i32 - 1), g(i as i32), g(i as i32 + 1), g(i as i32 + 2)); 0.5 * (2.0 * b + (c - a) * u + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u + (3.0 * b - a - 3.0 * c + d) * u * u * u) };
        let x = seg(t, WADDLE, end);
        let d = at(x + 0.02) - at(x - 0.02);
        return (at(x), d.x.atan2(d.z), 1.0);
    }
    let last = pts[3];
    // Turns its back on the furniture, then reverses into it.
    let turn = 1.0 - ss(t, end, HOP - 0.2);
    let j = seg(t, HOP, HOP + 0.55);
    (last.lerp(GOOSE_SEAT, smooth(j)) + Vec3::Y * 0.9 * (j * PI).sin(), -2.2 * turn, 0.0)
}
fn goose(t: f32, calm: bool, pose: &mut Pose) -> Transform {
    let amp = if calm { 0.35 } else { 1.0 };
    let (p, yaw, walk) = goose_path(t);
    let step = t * 11.0;
    let sat = seg(t, HOP + 0.2, HOP + 0.55);
    let h = honk(t);
    let settle = ring(t - HOP - 0.55) * amp;
    let shuffle = bump(t, HOP + 0.7, HOP + 1.15) * (t * 30.0).sin() * 0.09 * amp;
    pose.push(("LegL", rx(0.6 * walk * step.sin() - 1.35 * sat), Vec3::ZERO)); pose.push(("LegR", rx(-0.6 * walk * step.sin() - 1.35 * sat), Vec3::ZERO));
    let flap = bump(t, HOP, HOP + 0.6) * (0.9 + 0.5 * (t * 34.0).sin()) + h * (0.8 + 0.3 * (t * 26.0).sin() * amp);
    pose.push(("WingL", rz(1.1 * flap), Vec3::ZERO)); pose.push(("WingR", rz(-1.1 * flap), Vec3::ZERO));
    let glance = 0.7 * (bump(t, NOD + 1.9, NOD + 2.7) - bump(t, NOD + 2.7, NOD + 3.5));
    let idle = if t < WADDLE || t > CARD { 0.35 * (t * 0.9).sin() } else { 0.0 };
    pose.push(("Neck", ry(glance + idle) * rx(0.12 * walk * (step * 2.0).sin() - 0.3 * h + 0.05 * (t * 1.7).sin()), Vec3::Y * 0.05 * h));
    pose.push(("Beak", rx(0.4 * (h * 3.0).min(1.0)), Vec3::ZERO));
    pose.push(("WindKey", ry(t * if walk > 0.0 { 6.0 } else { 1.2 }), Vec3::ZERO));
    let sy = 1.0 - 0.12 * settle + 0.08 * h;
    stage() * Transform { translation: p + Vec3::Y * walk * 0.045 * (step.sin().abs()), rotation: ry(yaw + shuffle) * rz(0.13 * walk * amp * step.sin()), scale: vec3(2.0 - sy, sy, 2.0 - sy) }
}
fn teapot(t: f32, calm: bool, pose: &mut Pose) -> Transform {
    let amp = if calm { 0.3 } else { 1.0 };
    let lap = vec3(SEAT_X, 0.72, 0.42);
    let x = seg(t, TEAPOT - 1.1, TEAPOT);
    let y = if x < 1.0 { lap.y + 7.0 * (1.0 - x * x) } else { lap.y + 0.14 * bump(t, TEAPOT, TEAPOT + 0.35) * amp + 0.16 * bump(t, HONK, HONK + 0.4) * amp };
    let b = ring(t - TEAPOT) * amp;
    let lid = 0.35 * bump(t, TEAPOT, TEAPOT + 0.5) + 0.25 * bump(t, HONK + 0.03, HONK + 0.45);
    pose.push(("Lid", rz(lid * 0.8), Vec3::Y * lid * amp));
    if x <= 0.0 { return Transform::from_translation(ISLAND + Vec3::Y * 40.0).with_scale(Vec3::splat(0.001)); }
    stage() * Transform { translation: vec3(lap.x, y, lap.z), rotation: ry(-0.35) * rz(if calm { 0.0 } else { (1.0 - x) * 7.0 } + 0.2 * b), scale: vec3(1.0 + 0.15 * b, 1.0 - 0.2 * b, 1.0 + 0.15 * b) }
}

fn find_parts(mut q: Query<(Entity, &mut Parts)>, kids: Query<&Children>, names: Query<(&Name, &Transform)>) {
    for (root, mut p) in &mut q {
        if !p.0.is_empty() { continue; }
        // Breadth first, so a node wins over a mesh of the same name below it.
        let mut found = HashMap::new();
        for e in kids.iter_descendants(root) { if let Ok((n, t)) = names.get(e) { found.entry(n.as_str().to_string()).or_insert((e, *t)); } }
        if found.contains_key("Body") { p.0 = found; }
    }
}

/// At the moment of impact each room keeps the half on its own side of the screen; together they make one.
fn merge_rooms(mut commands: Commands, mut show: ResMut<Show>, roots: Query<(Entity, &RoomRoot)>, kids: Query<&Children>, q: Query<(&Transform, Has<Mesh3d>, Option<&PropTag>)>) {
    if show.t < MERGE || show.merged { return; }
    show.merged = true;
    for (root, r) in &roots {
        commands.entity(root).insert(Ruined);
        let mut todo: Vec<Entity> = kids.get(root).map(|c| c.iter().collect()).unwrap_or_default();
        while let Some(e) = todo.pop() {
            let Ok((t, mesh, tag)) = q.get(e) else { continue };
            // Groups at the origin (wall mounts, pipes) only collect things: look inside.
            if !mesh && t.translation.xz().length() < 0.05 { if let Ok(c) = kids.get(e) { todo.extend(c.iter()); continue; } }
            let d = t.translation.x - t.translation.z;
            let keep = match r.0 { Era::Curator => d <= 0.01, Era::Archivist => d > 0.01 };
            // One goose per reality.
            if !keep || tag.is_some_and(|p| p.id == PropId::Goose) { commands.entity(e).try_despawn(); }
        }
    }
}
/// Repaint whatever is left in gold, including models that finish loading late.
fn gild(mut commands: Commands, show: Res<Show>, roots: Query<Entity, With<Ruined>>, kids: Query<&Children>, mut q: Query<&mut MeshMaterial3d<StandardMaterial>, Without<Gilded>>, mut mats: ResMut<Assets<StandardMaterial>>, mut cache: Local<HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>>) {
    if !show.merged { cache.clear(); return; }
    for root in &roots { for e in kids.iter_descendants(root) {
        let Ok(mut m) = q.get_mut(e) else { continue };
        let h = match cache.get(&m.0.id()) { Some(h) => h.clone(), None => {
            let Some(mut x) = mats.get(&m.0).cloned() else { continue };
            x.base_color = golden(x.base_color, 0.8);
            x.metallic = x.metallic.max(0.3); x.perceptual_roughness = x.perceptual_roughness.clamp(0.35, 0.6);
            let e = x.emissive; let l = e.red.max(e.green).max(e.blue);
            x.emissive = hex(0xFFC24A).to_linear() * l + hex(0xC07818).to_linear() * 0.08;
            let h = mats.add(x); cache.insert(m.0.id(), h.clone()); h } };
        m.0 = h;
        commands.entity(e).try_insert(Gilded);
    } }
}
fn golden(c: Color, k: f32) -> Color {
    let s = c.to_srgba();
    let l = 0.3 * s.red + 0.59 * s.green + 0.11 * s.blue;
    let (lo, mid, hi) = (hex(0x5A3410), hex(0xDD9A2C), hex(0xFFEBB0));
    let g = if l < 0.5 { lo.mix(&mid, l * 2.0) } else { mid.mix(&hi, l * 2.0 - 1.0) };
    Color::from(s.with_alpha(1.0)).mix(&g, k).with_alpha(s.alpha)
}

/// Dome, light, confetti, clouds, veil: everything that is not alive.
fn scenery(show: Res<Show>, set: Res<Settings>, mut veil: Query<&mut BackgroundColor, With<Veil>>,
    mut q: Query<(&mut Transform, &mut Visibility, AnyOf<(&Dome, &DomeCap, &Chair, &Drift, &Spark, &Firefly, &Cloud, &Star)>)>, mut light: Query<&mut PointLight, With<GoldLight>>) {
    let (t, calm) = (show.t, set.reduce_motion);
    let xf = room_xf(Era::Curator, t.max(MERGE), calm);
    let drop = 12.0 * (1.0 - seg(t, DOME - 0.8, DOME).powi(2));
    for (mut tr, mut vis, (dome, cap, chair, drift, spark, fly, cloud, star)) in &mut q {
        let mut on = true;
        if dome.is_some() { *tr = xf * Transform::from_xyz(0.0, drop, 0.0); on = t > DOME - 0.8 && t < LAND + 1.0; }
        if cap.is_some() {
            let f = (t - EJECT - 0.28).max(0.0);
            let lid = Transform::from_xyz(0.0, 10.0 + drop, 0.0);
            *tr = if f == 0.0 { xf * lid } else { Transform::from_translation(facing() * vec3(4.5 * f, 10.0 + 15.0 * f - 11.0 * f * f, 2.0 * f)).with_rotation(if calm { Quat::IDENTITY } else { facing() * rz(-6.0 * f) * rx(2.0 * f) }) };
            on = t > DOME - 0.8 && t < LAND;
        }
        if chair.is_some() { let b = (ring(t - LAND) + ring(t - LAND - 0.35) * 0.7 + ring(t - HOP - 0.55) * 0.4) * if calm { 0.3 } else { 1.0 }; tr.scale = CHAIR * vec3(1.0 + 0.03 * b, 1.0 - 0.1 * b, 1.0); }
        if let Some(d) = drift { tr.translation = d.0 + vec3(0.1 * (t * 0.31).sin(), 0.12 * (t * 0.7).sin(), 0.0); tr.rotation = rz(0.04 * (t * 0.5).sin()); }
        if let Some(Spark(i, lawn)) = spark {
            let (start, life) = if *lawn { (LAND, 1.3) } else { (MERGE + 0.25 * rnd(*i, 4), 4.6 + rnd(*i, 9)) };
            let f = t - start;
            on = f > 0.0 && f < life && !(*lawn && calm);
            if on {
                let a = TAU * rnd(*i, 5);
                let out = if *lawn { 0.5 + 1.8 * rnd(*i, 6) } else { 2.0 + 7.0 * rnd(*i, 6) };
                // Drag: shoots out, then drifts down.
                let go = 1.0 - (-f * if *lawn { 2.5 } else { 1.8 }).exp();
                let base = if *lawn { stage() * vec3(0.0, 0.1, 0.4) } else { Vec3::Y * 2.0 };
                let y = if *lawn { 2.6 * f - 3.2 * f * f } else { (5.0 + 7.0 * rnd(*i, 7)) * go - 1.3 * f - 0.25 * f * f };
                tr.translation = base + vec3(a.cos() * out * go, y, a.sin() * out * go);
                tr.rotation = if calm { ry(a) } else { ry(a + f * 3.0) * rx(f * (2.0 + 5.0 * rnd(*i, 8))) };
                tr.scale = Vec3::splat(1.0 - seg(f, life - 0.8, life));
            }
        }
        if let Some(Firefly(i)) = fly {
            let (a, s) = (TAU * rnd(*i, 21) + t * (0.08 + 0.1 * rnd(*i, 22)), if calm { 0.3 } else { 1.0 });
            let r = 1.6 + 1.7 * rnd(*i, 23);
            tr.translation = stage() * vec3(a.cos() * r, 0.5 + 1.7 * rnd(*i, 24) + 0.2 * s * (t * 0.9 + *i as f32).sin(), a.sin() * r);
            tr.scale = Vec3::splat(ss(t, WADDLE, HONK) * (0.65 + 0.35 * (t * 1.3 + *i as f32 * 1.7).sin()));
        }
        if let Some(Cloud(v, home)) = cloud { tr.translation = *home + Vec3::X * v * t * if calm { 0.4 } else { 1.0 }; }
        if let Some(Star(i)) = star { if !calm { tr.scale = Vec3::splat(0.8 + 0.2 * (t * 1.1 + i * 2.3).sin()); } }
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut l in &mut light { l.intensity = 2_600_000.0 * ss(t, MERGE - 0.1, MERGE + 0.6) * (1.0 + 0.8 * bump(t, EJECT, EJECT + 0.9)); }
    // One flash in the whole show (a slow glow with reduced motion).
    let (gold, dusk) = if calm { ((ss(t, MERGE - 1.0, MERGE) * (1.0 - ss(t, MERGE + 0.2, MERGE + 1.6))), ss(t, EJECT + 0.1, EJECT + 0.6) * (1.0 - ss(t, EJECT + 0.8, EJECT + 1.5))) } else { (0.92 * seg(t, MERGE - 0.16, MERGE) * (1.0 - ss(t, MERGE + 0.04, MERGE + 0.95)), 0.0) };
    for mut b in &mut veil { b.0 = if dusk > 0.0 { hex(0xF4BB54).with_alpha(dusk) } else { hex(0xFFE3A0).with_alpha(gold) }; }
}

/// Runs after the camera has moved: glues the backdrop to it and turns the lights to evening.
fn sky(mut show: ResMut<Show>, set: Res<Settings>, rig: Res<CamRig>, mut clear: ResMut<ClearColor>, mut q: Query<(&mut Transform, &mut Visibility), With<Sky>>, mut sun: Query<(&mut DirectionalLight, &mut Transform), Without<Sky>>, mut amb: ResMut<GlobalAmbientLight>) {
    let t = show.t;
    let a = if set.reduce_motion { if t > EJECT + 0.7 { 1.0 } else { 0.0 } } else { ascent(t) };
    let warm = ss(t, SLIDE, MERGE);
    clear.0 = hex(0xDFCBB4).mix(&hex(0xF4BB54), warm);
    let dir = vec3(rig.yaw.sin() * rig.pitch.cos(), rig.pitch.sin(), rig.yaw.cos() * rig.pitch.cos());
    for (mut tr, mut v) in &mut q {
        let s = rig.height / 10.0;
        let mut x = Transform::from_translation(rig.target).looking_to(-dir, Vec3::Y);
        let up = x.up() * (1.0 - a) * 24.0 * s;
        x.translation += up - dir * 90.0;
        x.scale = Vec3::splat(s);
        *tr = x;
        v.set_if_neq(if a > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    let Some((c, lux, home, dim)) = show.lights else {
        if let Some((l, tr)) = sun.iter().next() { show.lights = Some((l.color, l.illuminance, *tr, amb.brightness)); }
        return;
    };
    // Low sun from the front left.
    let low = Transform::from_translation(facing() * vec3(-6.0, 5.0, 7.0)).looking_at(Vec3::ZERO, Vec3::Y);
    for (mut l, mut tr) in &mut sun {
        l.color = c.mix(&hex(0xFFC77A), 0.7 * warm.max(a));
        l.illuminance = lux * (1.0 - 0.1 * a);
        *tr = Transform { rotation: home.rotation.slerp(low.rotation, a), ..home };
    }
    amb.brightness = dim * (1.0 - 0.15 * a);
}

// ---- end card ----
fn clock(ms: u64) -> String { let s = ms / 1000; if s >= 3600 { format!("{} h {:02} min", s / 3600, s / 60 % 60) } else { format!("{} min {:02} s", s / 60, s % 60) } }

/// Returns the button to focus.
fn spawn_card(commands: &mut Commands, s: &Session, icons: &GlyphIcons) -> Entity {
    let g = &s.game;
    let time = clock(g.finished.unwrap_or(g.now).saturating_sub(g.started));
    let honks = match g.goose_honks { 0 => "1, unprovoked".to_string(), n => format!("{n}, plus 1 unprovoked") };
    let root = commands.spawn((Prop3d, EndCard, FocusScope, GlobalZIndex(30), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::FlexEnd, padding: UiRect::axes(percent(4), px(12)), ..default() }, Pickable::IGNORE)).id();
    let card = commands.spawn((theme::card(21.0), ChildOf(root))).id();
    let line = |c: &mut Commands, t: String, size: f32, col: Color| { c.spawn((theme::text(t, size, col), TextLayout::justify(Justify::Center), Node { align_self: AlignSelf::Center, ..default() }, ChildOf(card))); };
    line(commands, "SHIFT COMPLETE".into(), 1.9, theme::BRASS);
    line(commands, "Both eras. One brain cell. No refunds.".into(), 0.85, theme::PAPER);
    for (icon, label, value) in [(Glyph::Clock, "Time taken", time), (Glyph::Goose, "Goose honks", honks), (Glyph::Key, "Seed", g.seed.to_string()), (Glyph::Star, "Rating", "Adequate (the maximum)".into())] {
        let row = commands.spawn((Node { width: percent(100), column_gap: Val::Rem(0.6), align_items: AlignItems::Center, ..default() }, ChildOf(card))).id();
        commands.spawn((theme::icon(icons.get(icon), 1.4, theme::BRASS), ChildOf(row)));
        commands.spawn((theme::text(label, 0.9, theme::PAPER), Node { flex_grow: 1.0, ..default() }, ChildOf(row)));
        commands.spawn((theme::text(value, 0.9, Color::WHITE), TextLayout::justify(Justify::Right), Node { flex_shrink: 1.0, ..default() }, ChildOf(row)));
    }
    let you = s.era.other();
    let again = commands.spawn((EndBtn::Again, theme::button(format!("Play again as {}", you.title())), ChildOf(card))).id();
    let row = commands.spawn((Node { width: percent(100), column_gap: Val::Rem(0.6), ..default() }, ChildOf(card))).id();
    for (b, label) in [(EndBtn::Credits, "Credits"), (EndBtn::Menu, "Main menu")] { let w = commands.spawn((Node { flex_grow: 1.0, flex_basis: px(0), flex_direction: FlexDirection::Column, ..default() }, ChildOf(row))).id(); commands.spawn((b, theme::button(label), ChildOf(w))); }
    again
}

fn end_buttons(mut commands: Commands, mut pressed: MessageReader<Pressed>, q: Query<&EndBtn>, card: Query<&Children, With<EndCard>>, note: Query<(), With<JoinNote>>, s: Res<Session>, status: Res<NetStatus>, mut ov: ResMut<Overlay>, mut next: ResMut<NextState<AppState>>, mut start: MessageWriter<StartGame>, mut net: MessageWriter<NetCmd>, online: Res<crate::online::Online>, mut room: MessageWriter<crate::online::RoomCmd>) {
    for p in pressed.read() {
        let Ok(b) = q.get(p.0) else { continue };
        if ov.open() { continue; }
        match b {
            EndBtn::Credits => *ov = Overlay::Credits,
            EndBtn::Menu => { if s.mode != Mode::Solo { net.write(NetCmd::Disconnect); } next.set(AppState::Menu); }
            EndBtn::Again => {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64 % 1_000_000);
                let mut game = Game::new(seed);
                (game.relaxed, game.sync_secs) = (s.game.relaxed, s.game.sync_secs);
                let era = s.era.other();
                match s.mode {
                    // On the server either player may open the next shift, in the same room.
                    Mode::Join if online.in_room() => { room.write(crate::online::RoomCmd::Again { game: Box::new(game), era }); }
                    // Only the host can start a shift. The first press explains, "Main menu" does the rest.
                    Mode::Join => if note.is_empty() { for c in &card { for e in c.iter() {
                        commands.spawn((JoinNote, theme::text(format!("Only your host can open a new shift. When they press Play again you will be {}. Go to the main menu and join them there.", era.title()), 0.8, theme::BRASS), ChildOf(e)));
                    } } },
                    Mode::Host => {
                        let port = if let NetStatus::Hosting { port, .. } = &*status { *port } else { DEFAULT_PORT };
                        net.write(NetCmd::Disconnect);
                        start.write(StartGame { game, mode: Mode::Host, era, skip_intro: false });
                        net.write(NetCmd::Host { port, host_era: era });
                    }
                    Mode::Solo => { start.write(StartGame { game, mode: Mode::Solo, era, skip_intro: false }); }
                }
            }
        }
    }
}

// ---- credits ----
enum Line { Head(&'static str), Body(String), Gap }
fn credit_lines() -> Vec<Line> {
    use Line::*;
    let b = |s: &str| Body(s.into());
    let mut v = vec![b("A co-operative misunderstanding in two eras"), Gap,
        Head("Design"), b("The Cutaway project"), Gap,
        Head("Engine"), b("Bevy, by the Bevy contributors"), b("MIT or Apache-2.0"), Gap,
        Head("Telephone exchange"), b("Lightyear, networking for Bevy"), b("MIT or Apache-2.0"), Gap,
        Head("Props, noises and stationery")];
    // One row per line of credits.txt: file | author | source | licence | date
    for l in include_str!("../credits.txt").lines().filter(|l| l.contains('|') && !l.starts_with("Format")) {
        let c: Vec<&str> = l.split('|').map(str::trim).collect();
        if let [what, who, how, licence, ..] = c[..] { v.push(Body(format!("{what}\n{how}\nby {who}, licence: {licence}"))); v.push(Gap); }
    }
    v.extend([Head("Cast"), b("The Curator, as themself"), b("The Archivist, as themself"), b("Barnaby, under protest"), Gap,
        Head("Goose"), b("The goose performed its own stunts, wrote its own contract, and is owed eleven biscuits."), Gap,
        Head("Thank you for playing"), b("Please return your partner to the correct decade."), Gap]);
    v
}
fn credits(mut commands: Commands, time: Res<Time>, set: Res<Settings>, controls: Res<Controls>, icons: Res<GlyphIcons>, mut ov: ResMut<Overlay>, mut focus: ResMut<Focus>, mut before: Local<Option<Entity>>, root: Query<Entity, With<CreditsRoot>>, close: Query<(), With<CreditsClose>>,
    mut pressed: MessageReader<Pressed>, mut wheel: MessageReader<MouseWheel>, mut scroll: Query<(&mut ScrollPosition, &ComputedNode, &mut Scroller)>, alive: Query<(), With<Btn>>) {
    let shut = pressed.read().any(|p| close.contains(p.0)) || controls.just(Act::Back);
    if *ov != Overlay::Credits {
        wheel.clear();
        if !root.is_empty() { for e in &root { commands.entity(e).despawn(); } focus.0 = before.take().filter(|e| alive.contains(*e)); }
        return;
    }
    if root.is_empty() {
        *before = focus.0;
        focus.0 = Some(spawn_credits(&mut commands, &icons));
        wheel.clear();
        return;
    }
    if shut { *ov = Overlay::None; return; }
    let dt = time.delta_secs();
    let turned: f32 = wheel.read().map(|w| w.y * if w.unit == MouseScrollUnit::Line { 40.0 } else { 1.0 }).sum();
    let held = f32::from(controls.held(Act::Down)) - f32::from(controls.held(Act::Up));
    for (mut pos, node, mut s) in &mut scroll {
        let max = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0);
        s.hands_on |= turned != 0.0 || held != 0.0;
        s.wait += dt;
        // Rolls by itself until touched; stays put with reduced motion.
        let roll = if !s.hands_on && !set.reduce_motion && s.wait > 2.0 { 26.0 * set.text_scale } else { 0.0 };
        let y = (pos.0.y - turned + (held * 420.0 + roll) * dt).clamp(0.0, max);
        if y != pos.0.y { pos.0.y = y; }
    }
}
fn spawn_credits(commands: &mut Commands, icons: &GlyphIcons) -> Entity {
    let root = commands.spawn((theme::overlay_root(), CreditsRoot)).id();
    let card = commands.spawn((theme::card(27.0), ChildOf(root))).id();
    let mid = || (TextLayout::justify(Justify::Center), Node { align_self: AlignSelf::Center, max_width: percent(100), flex_shrink: 0.0, ..default() });
    commands.spawn((theme::text("CUTAWAY", 2.4, theme::BRASS), mid(), ChildOf(card)));
    let list = commands.spawn((Scroller::default(), ScrollPosition::default(), Node { width: percent(100), height: Val::Rem(19.0), flex_shrink: 1.0, min_height: px(0), flex_direction: FlexDirection::Column, row_gap: Val::Rem(0.15), overflow: Overflow::scroll_y(), ..default() }, ChildOf(card))).id();
    for l in credit_lines() {
        match l {
            Line::Head(t) => {
                if t == "Goose" { commands.spawn((theme::icon(icons.get(Glyph::Goose), 3.0, theme::PAPER), ChildOf(list))).entry::<Node>().and_modify(|mut n| { n.align_self = AlignSelf::Center; n.flex_shrink = 0.0; }); }
                commands.spawn((theme::text(t, 1.15, theme::BRASS), mid(), ChildOf(list)));
            }
            Line::Body(t) => { commands.spawn((theme::text(t, 0.85, theme::PAPER), mid(), ChildOf(list))); }
            Line::Gap => { commands.spawn((Node { height: Val::Rem(0.8), flex_shrink: 0.0, ..default() }, ChildOf(list))); }
        }
    }
    commands.spawn((CreditsClose, theme::button("Back"), ChildOf(card))).id()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn poses_are_continuous_and_finite() {
        for calm in [false, true] { for who in 0..4 {
            let at = |t: f32| { let mut p = vec![]; match who { 0 => person(Era::Curator, t, calm, 0.4, &mut p), 1 => person(Era::Archivist, t, calm, 0.4, &mut p), 2 => goose(t, calm, &mut p), _ => teapot(t, calm, &mut p) } };
            let mut last = at(if who == 3 { TEAPOT - 1.09 } else { 0.0 }).translation;
            for i in 0..4000 {
                let t = i as f32 * 0.01;
                if who == 3 && t < TEAPOT - 1.08 { continue; }
                let p = at(t);
                assert!(p.is_finite(), "{who} at {t}");
                assert!(p.translation.distance(last) < 0.9, "{who} jumps by {} at {t}", p.translation.distance(last));
                last = p.translation;
            }
        } }
    }
    #[test]
    fn lines_do_not_overlap() { for w in LINES.windows(2) { assert!(w[0].0 + w[0].1 <= w[1].0 + 0.05, "{}", w[1].2); } }
}
