//! Opening cinematic "Terms & Chrono-Conditions". (Owner: intro agent.)
//!
//! Everything on screen is a pure function of the timeline position `t` in seconds: `pose_*` write transforms, `KEYS`
//! frames the camera, `CUES` fires sounds. Positions use `fl(right, front)`: floor axes as the camera sees them.
use crate::{bridge::{camera::{CamRig, MainCam}, input::{Act, Controls, key_for}}, audio::PlaySfx, core::*, face::Face, kit::*, palette::{hex, palette}, rooms::{ShowBoth, room_origin}, settings::Settings, sim::{Chapter, Era, Glyph, Sfx}, ui::{subtitles::*, theme}};
use bevy::{light::GlobalAmbientLight, prelude::*};
use std::{collections::HashMap, f32::consts::{FRAC_PI_4, PI, TAU}};

// ---- Script ----
/// (start, line). Each lasts `line_secs`; with `hold_subtitles` the timeline waits at its end.
const LINES: [(f32, &str); 5] = [
    (0.8, "It is a lovely morning in the year nineteen-twenty-four. Welcome, dear Curator, to the Horological Estate—voted Least Likely to Collapse three decades running."),
    (14.0, "And welcome, dear Archivist, to the year nineteen-ninety-four! Your workspace has been thoughtfully upgraded with asbestos-adjacent carpeting and a printer that only works when you apologize to it."),
    (27.6, "For legal reasons, our Estate's Temporal Insurance requires two bonded employees to collaborate across a seventy-year warranty gap. Do not be alarmed if you lose eye contact with your partner, your era, or your security deposit."),
    (49.4, "...Splendid. You have activated Tuesday Protocol. All exits are now sealed until you prove you can communicate like functioning adults."),
    (61.6, "Your shift begins now. The company accepts no liability for paradoxical grudges, lost hats, or waterfowl."),
];
fn line_secs(s: &str) -> f32 { s.chars().count() as f32 / 15.0 }
const GOOSE_IN: f32 = 6.2; const STEAL: f32 = 10.0; const WIPE: f32 = 12.8; const BOW: f32 = 23.4; const PULL_BACK: f32 = 26.8;
const PLAQUE: f32 = 39.6; const STAMP: f32 = 41.4; const LEVER: f32 = 44.0; const YANK: f32 = 46.4; const DROP: f32 = 47.9; const LAND: f32 = 48.45;
const ALARM: f32 = 51.6; const NOTE: f32 = 60.2; const SLAP: f32 = 60.8; const HOME: f32 = 64.6; const TITLE: f32 = 67.2; const END: f32 = 72.0;
const CUES: [(f32, Sfx); 42] = { use Sfx::*; [
    (0.2, Birdsong), (1.0, Tick), (2.0, Tick), (3.0, Tick), (4.0, Tick), (5.0, Tick), (6.0, Tick), (7.0, Tick), (8.0, Tick), (9.0, Honk), (STEAL, Clunk), (10.6, Honk), (11.7, Honk),
    (WIPE, Tube), (14.0, Buzz), (15.0, Floppy), (BOW + 1.0, Printer), (PULL_BACK, PowerUp), (31.0, Tube),
    (STAMP, Thump), (STAMP + 0.5, Boing), (LEVER + 0.2, Clunk), (YANK, Lever), (YANK + 0.7, SlideWhistle), (LAND, Clang), (LAND + 0.45, Honk), (LAND + 0.7, Keys), (LAND + 1.1, Keys), (LAND + 1.5, Keys), (LAND + 1.9, Keys), (LAND + 2.2, ErrorTone),
    (ALARM, Alarm), (ALARM + 1.25, Alarm), (ALARM + 2.5, Alarm), (ALARM + 3.75, Alarm), (ALARM + 5.0, Alarm), (ALARM + 6.25, Alarm), (ALARM + 7.5, Alarm),
    (NOTE - 0.3, PartyHorn), (SLAP, PaperSlap), (TITLE, Clunk), (TITLE + 0.5, ClockChime)] };

#[derive(Clone, Copy)] enum At { /// room, right, front, height
    Room(Era, f32, f32, f32), Both, Plaque, /// the local player's gameplay view
    Home }
/// From `t`, move for `dur` seconds (0 = cut) to a view at least `w` x `h` units large.
struct Key { t: f32, dur: f32, at: At, w: f32, h: f32, pitch: f32 }
const fn key(t: f32, dur: f32, at: At, w: f32, h: f32, pitch: f32) -> Key { Key { t, dur, at, w, h, pitch } }
const KEYS: [Key; 15] = { use At::*; use Era::*; [
    key(0.0, 0.0, Room(Curator, 0.6, 0.0, 1.8), 15.0, 14.0, 0.58),
    key(0.0, 5.4, Room(Curator, 0.6, 0.3, 1.6), 12.0, 11.0, 0.58),
    key(5.4, 1.5, Room(Curator, 0.0, 1.6, 1.0), 8.2, 5.4, 0.5),
    key(WIPE, 1.2, Room(Archivist, 0.0, 0.8, 1.45), 8.2, 5.6, 0.5),
    key(PULL_BACK, 2.4, Both, 44.0, 24.0, 0.58),
    key(PLAQUE, 0.0, Plaque, 6.4, 5.2, 0.12),
    key(LEVER, 0.0, Room(Curator, 1.3, 1.1, 1.65), 7.4, 5.4, 0.5),
    key(YANK + 0.6, 0.8, Room(Archivist, 0.4, 0.6, 2.15), 8.2, 6.4, 0.5),
    key(LAND + 1.0, 0.8, Room(Archivist, 1.0, 0.6, 1.65), 5.2, 3.9, 0.4),
    key(ALARM, 1.5, Both, 44.0, 24.0, 0.58),
    key(54.2, 1.3, Room(Curator, 1.1, 1.2, 1.15), 6.4, 4.4, 0.45),
    key(56.9, 0.9, Room(Archivist, -0.9, 1.0, 1.15), 6.4, 4.4, 0.45),
    key(59.0, 0.9, Room(Curator, 0.7, 1.0, 1.65), 6.4, 4.7, 0.42),
    key(HOME, 2.6, Home, 0.0, 15.5, 0.58),
    key(END, 0.0, Home, 0.0, 15.5, 0.58)] };

// ---- Easing ----
/// 0..1 progress of `t` through [a, b].
fn ramp(t: f32, a: f32, b: f32) -> f32 { ((t - a) / (b - a)).clamp(0.0, 1.0) }
fn smooth(t: f32, a: f32, b: f32) -> f32 { let x = ramp(t, a, b); x * x * (3.0 - 2.0 * x) }
fn in_out(t: f32, a: f32, b: f32) -> f32 { EaseFunction::CubicInOut.sample_clamped(ramp(t, a, b)) }
fn pop(t: f32, a: f32, b: f32) -> f32 { EaseFunction::BackOut.sample_clamped(ramp(t, a, b)) }
/// Rises over `r` after `a`, falls over `r` before `b`.
fn hold(t: f32, a: f32, b: f32, r: f32) -> f32 { smooth(t, a, a + r) * (1.0 - smooth(t, b - r, b)) }
/// Damped wobble starting at `a`.
fn ring_out(t: f32, a: f32) -> f32 { if t < a { 0.0 } else { (-(t - a) * 5.0).exp() * ((t - a) * 26.0).cos() } }
fn lerp(a: f32, b: f32, k: f32) -> f32 { a + (b - a) * k }

/// Floor position from screen axes: `r` to the right, `f` towards the default camera.
fn fl(r: f32, f: f32) -> Vec3 { vec3(r + f, 0.0, f - r) * std::f32::consts::FRAC_1_SQRT_2 }
/// Heading (radians about Y) that faces along those axes. `heading(0, 1)` looks into the lens.
fn heading(r: f32, f: f32) -> f32 { let v = fl(r, f); v.x.atan2(v.z) }

// ---- Set ----
const TABLE: (f32, f32) = (-0.35, 1.45); const TABLE_H: f32 = 0.72;
const CURATOR_AT: (f32, f32) = (-1.2, 1.1); const PULLER_AT: (f32, f32) = (1.15, 1.35); const LEVER_AT: (f32, f32) = (1.92, 1.1);
const ARCHIVIST_AT: (f32, f32) = (-1.15, 1.2); const DESK: (f32, f32) = (1.15, 0.5); const PRINTER: (f32, f32) = (-2.7, 0.9);
/// Goose landing spot and CRT, relative to the desk.
const PERCH: Vec3 = vec3(-0.8, 1.04, 0.1); const CRT: Vec3 = vec3(0.6, 1.01, -0.08);
const PLAQUE_POS: Vec3 = vec3(0.0, 90.0, 0.0); const OFF: Vec3 = vec3(0.0, -500.0, 0.0);
fn mouth(e: Era) -> Vec3 { room_origin(e) + match e { Era::Curator => fl(-0.2, 0.3) + Vec3::Y * 3.3, Era::Archivist => fl(DESK.0 + PERCH.x, DESK.1 + PERCH.z) + Vec3::Y * 3.9 } }
fn desk_point(p: Vec3) -> Vec3 { room_origin(Era::Archivist) + fl(DESK.0 + p.x, DESK.1 + p.z) + Vec3::Y * p.y }

#[derive(Component, Clone, Copy, PartialEq, Eq, Hash, Debug)] enum Actor { Curator, Archivist, Goose, Teapot }
#[derive(Component)] struct IntroRoot;
#[derive(Component, Clone, Copy, PartialEq)] enum Ui { Top, Bottom, Year, Fade, Hint, Title }
/// Stage furniture that is moved or lit by the timeline.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] enum Set { Table, Lever, Arm, Office, Paper, Screen(u8), Stamp, Seal, Note, Tube, Capsule(u8), Plaque, AlarmLight(u8) }
#[derive(Resource)] struct Stage {
    t: f32, cue: usize, line: usize, waited: f32, held: Option<usize>, leaving: Option<f32>,
    sets: HashMap<Set, Entity>, parts: HashMap<(Actor, String), (Entity, Transform)>, actors: HashMap<Actor, Entity>,
    tube: Handle<StandardMaterial>, lamp: Handle<StandardMaterial>, knob: Handle<StandardMaterial>,
    suns: Vec<(Entity, Color, f32)>, ambient: GlobalAmbientLight,
}

pub fn plugin(app: &mut App) {
    app.add_systems(OnEnter(AppState::Intro), enter).add_systems(OnExit(AppState::Intro), leave)
        .add_systems(Update, (rig_up, advance, act, film).chain().after(Flow::Apply).before(Flow::React).run_if(resource_exists::<Stage>))
        .add_systems(Update, grade.after(Flow::React).run_if(resource_exists::<Stage>));
}

fn enter(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, assets: Res<AssetServer>, mut cache: ResMut<KitCache>,
    suns: Query<(Entity, &DirectionalLight)>, ambient: Res<GlobalAmbientLight>, settings: Res<Settings>, mut both: ResMut<ShowBoth>) {
    both.0 = true;
    let lit = |c: u32| StandardMaterial { base_color: hex(c), perceptual_roughness: 0.4, ..default() };
    let tube = mats.add(StandardMaterial { base_color: hex(0x9FF3E4).with_alpha(0.38), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.15, ..default() });
    let (lamp, knob) = (mats.add(lit(0xF2A33A)), mats.add(lit(0xE3A535)));
    let (mut sets, mut actors) = (HashMap::new(), HashMap::new());
    let root = commands.spawn((IntroRoot, Transform::default(), Visibility::default())).id();
    let mut k = Kit { commands: &mut commands, meshes: &mut meshes, mats: &mut mats, images: &mut images, assets: &assets, cache: &mut cache, era: Era::Curator, parent: root };
    let (a, b) = (room_origin(Era::Curator), room_origin(Era::Archivist));
    let lens = Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_4));
    for (who, name) in [(Actor::Curator, "curator"), (Actor::Archivist, "archivist"), (Actor::Goose, "goose"), (Actor::Teapot, "teapot")] {
        let e = k.model(name, OFF, 0.0, 1.0); k.commands.entity(e).insert(who); actors.insert(who, e);
    }

    // 1924: the teapot's side table.
    let g = k.group_t(lens.with_translation(a + fl(TABLE.0, TABLE.1))); sets.insert(Set::Table, g);
    k.on(g, |k| { k.cyl(0.44, 0.07, Vec3::Y * (TABLE_H - 0.035), DARK_OAK); k.ring(0.44, 0.025, Vec3::Y * (TABLE_H - 0.035), BRASS); k.cyl(0.06, TABLE_H - 0.1, Vec3::Y * 0.36, DARK_OAK); k.taper(0.08, 0.28, 0.1, Vec3::Y * 0.05, DARK_OAK); });
    // 1924: the lever nobody should pull.
    let g = k.group_t(lens.with_translation(OFF)); sets.insert(Set::Lever, g);
    let arm = k.on(g, |k| {
        k.cube(vec3(0.6, 0.12, 0.6), Vec3::Y * 0.06, DARK_OAK); k.cube(vec3(0.42, 0.66, 0.42), Vec3::Y * 0.42, BRASS); k.cube(vec3(0.5, 0.08, 0.5), Vec3::Y * 0.78, COPPER);
        for x in [-0.22, 0.42] { k.cyl(0.035, 1.75, vec3(x, 0.88, -0.36), BRASS); }
        k.cube(vec3(2.3, 1.14, 0.1), vec3(0.1, 2.3, -0.36), BRASS); k.cube(vec3(2.16, 1.0, 0.04), vec3(0.1, 2.3, -0.305), PAPER);
        k.face(vec2(2.0, 0.52), vec3(0.1, 2.5, -0.28), Vec3::Z, Face::text("DO NOT PULL", 0xB3282D, Some(0xF3EAD3)), 0.0);
        k.face(vec2(2.0, 0.34), vec3(0.1, 2.03, -0.28), Vec3::Z, Face::text("(ESPECIALLY NOT\nON TUESDAYS)", 0x23282C, Some(0xF3EAD3)), 0.0);
        let arm = k.group(Vec3::Y * 0.8);
        k.on(arm, |k| { k.cyl(0.045, 0.56, Vec3::Y * 0.28, BRASS); let e = k.ball(0.13, Vec3::Y * 0.6, BRASS); k.commands.entity(e).insert(MeshMaterial3d(knob.clone())); });
        arm
    });
    sets.insert(Set::Arm, arm);

    // 1994: beige desk, repentant printer.
    let g = k.group(b); sets.insert(Set::Office, g);
    k.on(g, |k| {
        let d = k.group_t(lens.with_translation(fl(DESK.0, DESK.1)));
        k.on(d, |k| {
            k.model("office_desk", Vec3::ZERO, 0.0, 1.0); k.model("crt_monitor", CRT, 0.0, 1.0); k.model("beige_pc", vec3(1.66, 0.0, 0.05), 0.0, 1.0);
            let kb = k.group_t(Transform::from_xyz(-0.42, 1.06, 0.36));
            k.on(kb, |k| { k.cube(vec3(0.92, 0.07, 0.34), Vec3::ZERO, BEIGE); for r in 0..3 { for c in 0..9 { k.cube(vec3(0.075, 0.05, 0.075), vec3((c as f32 - 4.0) * 0.094, 0.045, (r as f32 - 1.0) * 0.095), if (c + r) % 7 == 3 { Mat::new(0x7C8A8C) } else { Mat::new(0xEFE8D4) }); } } });
            for (i, (s, fg)) in [("C:\\>", 0x6CF2B0), ("C:\\>19", 0x6CF2B0), ("C:\\>1924", 0x6CF2B0), ("1924-\nERROR", 0xFFC15A)].into_iter().enumerate() {
                let e = k.face(vec2(0.95, 0.7), CRT + vec3(0.0, 0.65, 0.53), Vec3::Z, Face::text(s, fg, Some(0x0C2A24)), 1.4); sets.insert(Set::Screen(i as u8), e);
            }
        });
        let p = k.group_t(lens.with_translation(fl(PRINTER.0, PRINTER.1)));
        k.on(p, |k| { k.cube(vec3(1.25, 0.62, 0.95), Vec3::Y * 0.31, STEEL); k.cube(vec3(1.33, 0.06, 1.0), Vec3::Y * 0.65, BEIGE); k.model("dot_matrix_printer", Vec3::Y * 0.68, 0.0, 1.0);
            let e = k.face(vec2(0.62, 0.8), OFF, Vec3::Z, Face::text("APOLOGY\nACCEPTED", 0x23282C, Some(0xF7F3E6)), 0.0); sets.insert(Set::Paper, e); });
    });

    // The pneumatic tube: down into 1924, over the void, down into 1994.
    let g = k.group(Vec3::ZERO); sets.insert(Set::Tube, g);
    k.on(g, |k| {
        let pts = tube_path();
        for w in pts.windows(2) { let d = w[1] - w[0]; let e = k.cyl(0.42, d.length() + 0.03, Vec3::ZERO, STEEL); k.commands.entity(e).insert(MeshMaterial3d(tube.clone())); k.pose(e, Transform::from_translation((w[0] + w[1]) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()))); }
        let n = pts.len();
        for (p, d) in [(pts[0], Vec3::Y), (pts[n - 1], Vec3::Y)] { k.taper(0.44, 0.62, 0.3, p + d * 0.1, BRASS); k.ring(0.6, 0.06, p - d * 0.05, BRASS); }
        let across = (mouth(Era::Archivist) - mouth(Era::Curator)).with_y(0.0).normalize();
        for i in 0..13 { let e = k.ring(0.46, 0.055, Vec3::ZERO, BRASS); k.pose(e, Transform::from_translation(point_on(&pts, 0.1 + 0.8 * i as f32 / 12.0)).with_rotation(Quat::from_rotation_arc(Vec3::Y, if i == 0 || i == 12 { Vec3::Y } else { across }))); }
        for i in 0..5 { let e = k.ball(0.24, OFF, Mat::new(0xFFD98A).glow(4.0)); sets.insert(Set::Capsule(i), e); }
        // Amber beacons in the rear corner of both rooms.
        for (i, o) in [a, b].into_iter().enumerate() {
            let c = o + vec3(-4.9, 5.0, -4.9);
            k.cyl(0.36, 0.16, c + Vec3::Y * 0.08, IRON); for e in [k.cyl(0.27, 0.34, c + Vec3::Y * 0.3, IRON), k.ball(0.27, c + Vec3::Y * 0.47, IRON)] { k.commands.entity(e).insert(MeshMaterial3d(lamp.clone())); }
            let l = k.light(o + vec3(1.0, 4.0, 1.0), 0xFFA02E, 0.0, 16.0); sets.insert(Set::AlarmLight(i as u8), l);
        }
    });

    // The master plaque, on its own bit of panelling far above everything.
    let g = k.group_t(lens.with_translation(PLAQUE_POS)); sets.insert(Set::Plaque, g);
    k.on(g, |k| {
        k.cube_b(vec3(40.0, 14.0, 0.3), 0.02, vec3(0.0, 0.0, -0.3), Mat::new(0x4E6350));
        for i in -7..8 { k.cube_b(vec3(2.1, 12.0, 0.1), 0.04, vec3(i as f32 * 2.4, 0.0, -0.13), Mat::new(0x5E7560)); }
        k.cube_b(vec3(4.7, 2.9, 0.16), 0.07, vec3(0.0, 0.0, 0.0), DARK_OAK); k.cube_b(vec3(4.4, 2.6, 0.16), 0.07, vec3(0.0, 0.0, 0.09), BRASS); k.cube_b(vec3(4.12, 2.32, 0.03), 0.01, vec3(0.0, 0.0, 0.18), Mat::new(0xF0C35C).satin());
        for (x, y) in [(-1.92, 1.02), (1.92, 1.02), (-1.92, -1.02), (1.92, -1.02)] { k.ball(0.075, vec3(x, y, 0.2), COPPER); }
        k.face(vec2(2.9, 0.24), vec3(0.0, 0.92, 0.2), Vec3::Z, Face::text("THE HOROLOGICAL ESTATE", 0x6B4A17, Some(0xF0C35C)), 0.0);
        k.face(vec2(3.3, 0.78), vec3(0.0, 0.32, 0.2), Vec3::Z, Face::text("SAFETY", 0x3A2712, Some(0xF0C35C)), 0.0);
        k.face(vec2(3.3, 0.78), vec3(0.0, -0.56, 0.2), Vec3::Z, Face::text("FIRST", 0x3A2712, Some(0xF0C35C)), 0.0);
        let seal = k.group(OFF); sets.insert(Set::Seal, seal);
        k.on(seal, |k| {
            k.cube_b(vec3(3.7, 0.86, 0.05), 0.02, Vec3::ZERO, Mat::new(0xB3282D)); k.face(vec2(3.4, 0.7), Vec3::Z * 0.03, Vec3::Z, Face::text("EVENTUALLY.", 0xFFF3E0, Some(0xB3282D)), 0.0);
            let w = k.cyl(0.34, 0.08, vec3(1.78, -0.42, 0.05), Mat::new(0x8E1B22).satin()); k.pose(w, Transform::from_xyz(1.78, -0.42, 0.05).with_rotation(Quat::from_rotation_x(PI / 2.0)));
            k.face(vec2(0.4, 0.4), vec3(1.78, -0.42, 0.095), Vec3::Z, Face::glyph(Glyph::Goose, 0xFFD9C9, None), 0.0);
        });
        let st = k.group(OFF); sets.insert(Set::Stamp, st);
        k.on(st, |k| { k.cube(vec3(3.7, 0.9, 0.22), Vec3::Z * 0.11, Mat::new(0x8E1B22)); k.cube(vec3(3.8, 1.0, 0.2), Vec3::Z * 0.32, DARK_OAK);
            for (r, z, h) in [(0.16, 0.8, 0.8), (0.3, 1.25, 0.24)] { let e = k.cyl(r, h, Vec3::ZERO, OAK); k.pose(e, Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_x(PI / 2.0))); } });
    });
    let n = k.group(OFF); sets.insert(Set::Note, n);
    k.on(n, |k| { k.cube_b(vec3(0.86, 0.72, 0.02), 0.004, Vec3::ZERO, Mat::new(0xFFE36B)); k.face(vec2(0.8, 0.64), Vec3::Z * 0.012, Vec3::Z, Face::text("TRY\nTALKING.", 0x23282C, Some(0xFFE36B)), 0.15); });

    // Letterbox, captions, title.
    let bar = |top: bool| (Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: if top { px(0) } else { Val::Auto }, bottom: if top { Val::Auto } else { px(0) }, height: percent(0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::BLACK));
    commands.spawn((IntroRoot, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, GlobalZIndex(20), Pickable::IGNORE)).with_children(|c| {
        c.spawn((Ui::Fade, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }, BackgroundColor(Color::BLACK)));
        c.spawn((Ui::Top, bar(true))).with_children(|c| { c.spawn((Ui::Year, theme::text("1924", 1.4, theme::BRASS))); });
        c.spawn((Ui::Bottom, bar(false)));
        c.spawn((Ui::Title, Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: percent(32), padding: UiRect::vertical(Val::Rem(1.4)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Rem(0.3), border: UiRect::vertical(px(3)), ..default() },
            BorderColor::all(theme::BRASS), BackgroundColor(theme::CARD), Visibility::Hidden)).with_children(|c| {
            c.spawn(Node { column_gap: Val::Rem(0.5), align_items: AlignItems::Center, ..default() }).with_children(|c| {
                c.spawn(theme::text("CUT", 4.6, theme::BRASS)); c.spawn((Node { width: px(5), height: Val::Rem(4.4), ..default() }, BackgroundColor(theme::PAPER))); c.spawn(theme::text("AWAY", 4.6, Color::srgb(0.45, 0.85, 0.82)));
            });
            c.spawn(theme::text("Two Eras. One Brain Cell.", 1.5, theme::PAPER));
        });
        let label = if crate::platform::TOUCH { "Skip".into() } else { format!("Skip  [{}]", key_name(&settings)) };
        c.spawn((crate::ui::safe_area::SafePad { extra: 10. }, Pickable::IGNORE,
            Node { position_type: PositionType::Absolute, width: percent(100), justify_content: JustifyContent::End, ..default() }))
            .with_child((Ui::Hint, theme::button(label), Visibility::Hidden));

    });
    commands.insert_resource(Stage { t: 0.0, cue: 0, line: 0, waited: 0.0, held: None, leaving: None, sets, parts: default(), actors, tube, lamp, knob, suns: suns.iter().map(|(e, l)| (e, l.color, l.illuminance)).collect(), ambient: ambient.clone() });
}
fn key_name(s: &Settings) -> String { format!("{:?}", key_for(Act::SkipCutscene, &s.bindings)).trim_start_matches("Key").to_string() }

fn tube_path() -> Vec<Vec3> {
    let (a, b) = (mouth(Era::Curator), mouth(Era::Archivist));
    let (top, r) = (7.4, 1.4);
    let dir = (b - a).with_y(0.0).normalize();
    let mut v = vec![a];
    for i in 0..=5 { let q = i as f32 / 5.0 * PI / 2.0; v.push(a.with_y(top - r) + dir * (r - r * q.cos()) + Vec3::Y * r * q.sin()); }
    for i in 0..=5 { let q = (1.0 - i as f32 / 5.0) * PI / 2.0; v.push(b.with_y(top - r) - dir * (r - r * q.cos()) + Vec3::Y * r * q.sin()); }
    v.push(b); v
}
/// Point at fraction `k` of the polyline's length.
fn point_on(p: &[Vec3], k: f32) -> Vec3 {
    let mut left = p.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * k;
    for w in p.windows(2) { let d = w[0].distance(w[1]); if left <= d { return w[0].lerp(w[1], left / d); } left -= d; }
    p[p.len() - 1]
}

fn leave(mut commands: Commands, stage: Option<Res<Stage>>, roots: Query<Entity, With<IntroRoot>>, s: Res<Session>, mut both: ResMut<ShowBoth>, mut rig: ResMut<CamRig>, mut ambient: ResMut<GlobalAmbientLight>, mut suns: Query<&mut DirectionalLight>, mut clear: MessageWriter<ClearSpeech>) {
    for e in &roots { commands.entity(e).despawn(); }
    both.0 = false;
    *rig = CamRig { target: room_origin(s.era) + Vec3::Y * 1.2, cinematic: false, ..default() };
    if let Some(st) = stage { *ambient = st.ambient.clone(); for (e, c, l) in &st.suns { if let Ok(mut x) = suns.get_mut(*e) { x.color = *c; x.illuminance = *l; } } }
    clear.write(ClearSpeech);
    commands.remove_resource::<Stage>();
}

/// The GLBs load asynchronously: index their named child nodes as they appear.
fn rig_up(mut st: ResMut<Stage>, names: Query<(Entity, &Name, &Transform), Added<Name>>, parents: Query<&ChildOf>, actors: Query<&Actor>) {
    for (e, n, t) in &names { if let Some(a) = parents.iter_ancestors(e).find_map(|p| actors.get(p).ok()) { st.parts.entry((*a, n.to_string())).or_insert((e, *t)); } }
}

/// Moves the timeline on, fires cues and lines, handles skipping.
fn advance(mut pressed: MessageReader<crate::ui::focus::Pressed>, buttons: Query<&Ui>, time: Res<Time>, mut st: ResMut<Stage>, settings: Res<Settings>, ov: Res<Overlay>, c: Res<Controls>, mouse: Res<ButtonInput<MouseButton>>, pads: Query<&Gamepad>, mut next: ResMut<NextState<AppState>>, mut sfx: MessageWriter<PlaySfx>, mut speak: MessageWriter<Speak>) {
    let dt = time.delta_secs();
    if ov.open() { return; }
    if let Some(l) = &mut st.leaving { *l += dt; if *l > 0.3 { next.set(AppState::Playing); } return; }
    if st.t == 0.0 {
        if let Some(t) = std::env::var("CUTAWAY_INTRO_T").ok().filter(|_| cfg!(debug_assertions)).and_then(|s| s.parse::<f32>().ok()) { st.t = t; st.cue = CUES.iter().filter(|c| c.0 < t).count(); st.line = LINES.iter().filter(|l| l.0 + 1.0 < t).count(); }
        // Curtain stays down until the cast has arrived (or clearly is not coming).
        st.waited += dt;
        if st.actors.keys().any(|a| !st.parts.contains_key(&(*a, "Body".into()))) && st.waited < 6.0 { return; }
    }
    let advance = c.just(Act::Confirm) || mouse.just_pressed(MouseButton::Left) || pads.iter().any(|p| p.just_pressed(GamepadButton::South));
    let skip = pressed.read().any(|p| matches!(buttons.get(p.0), Ok(Ui::Hint))) || c.just(Act::SkipCutscene) || c.just(Act::Back) || pads.iter().any(|p| p.any_just_pressed([GamepadButton::East, GamepadButton::Start]));
    // While subtitles are held, "confirm" means "next line".
    if st.t > 1.0 && (skip || advance && !settings.hold_subtitles) { st.leaving = Some(0.0); return; }
    let old = st.t;
    let mut t = old + dt;
    if settings.hold_subtitles {
        for (i, (at, s)) in LINES.iter().enumerate() {
            let end = at + line_secs(s);
            if old <= end && t > end && st.held != Some(i) { if advance { st.held = Some(i); } else { t = end; } }
        }
    }
    st.t = t;
    while let Some((at, s)) = CUES.get(st.cue) { if *at > t { break; } sfx.write(PlaySfx(*s)); st.cue += 1; }
    while let Some((at, s)) = LINES.get(st.line) { if *at > t { break; } speak.write(Speak { speaker: "Barnaby".into(), text: (*s).into(), secs: line_secs(s) }); st.line += 1; }
    if t >= END { next.set(AppState::Playing); }
}

// ---- Performance ----
struct Puppet<'a, 'w, 's> { st: &'a Stage, q: Query<'w, 's, &'static mut Transform> }
impl Puppet<'_, '_, '_> {
    fn set(&mut self, s: Set, t: Transform) { if let Some(mut x) = self.st.sets.get(&s).and_then(|e| self.q.get_mut(*e).ok()) { x.set_if_neq(t); } }
    fn root(&mut self, a: Actor, pos: Vec3, rot: Quat, scale: Vec3) { if let Some(mut x) = self.st.actors.get(&a).and_then(|e| self.q.get_mut(*e).ok()) { *x = Transform { translation: pos, rotation: rot, scale }; } }
    fn part(&mut self, a: Actor, name: &str, r: Quat) { if let Some((e, rest)) = self.st.parts.get(&(a, name.to_string())) { if let Ok(mut x) = self.q.get_mut(*e) { x.rotation = rest.rotation * r; } } }
}
fn rx(a: f32) -> Quat { Quat::from_rotation_x(a) }
fn ry(a: f32) -> Quat { Quat::from_rotation_y(a) }
fn rz(a: f32) -> Quat { Quat::from_rotation_z(a) }

fn act(st: Res<Stage>, q: Query<&'static mut Transform>, settings: Res<Settings>) {
    let (t, calm) = (st.t, settings.reduce_motion);
    let mut p = Puppet { st: &st, q };
    // Everything the cinematic added folds away behind the title card.
    let fold = 1.0 - EaseFunction::BackIn.sample_clamped(ramp(t, TITLE + 0.1, TITLE + 0.7));
    let fold = if t > TITLE + 0.7 { 0.0 } else { fold.max(0.02) };
    pose_curator(&mut p, t, calm, fold); pose_archivist(&mut p, t, calm, fold); pose_goose(&mut p, t, calm, fold); pose_set(&mut p, t, calm, fold);
}
/// Off stage once folded.
fn placed(pos: Vec3, fold: f32) -> Vec3 { if fold == 0.0 { OFF } else { pos } }

fn pose_curator(p: &mut Puppet, t: f32, calm: bool, fold: f32) {
    let a = Actor::Curator;
    let f = if calm { 0.4 } else { 1.0 };
    let early = t < 20.0;
    let at = if early { CURATOR_AT } else { PULLER_AT };
    let (work, lens) = (heading(1.0, 0.25), heading(0.0, 1.0));
    let flail = smooth(t, STEAL + 0.7, STEAL + 0.95) * if early { 1.0 } else { 0.0 };
    let turn = smooth(t, 55.1, 56.2);
    let yaw = if early { lerp(work, heading(0.55, 1.0), flail) } else { lerp(heading(1.0, 0.1), lens, turn) };
    let slap = ring_out(t, SLAP) * 0.22 + 0.10 * hold(t, SLAP, SLAP + 1.4, 0.2);
    let pull = smooth(t, YANK, YANK + 0.35);
    let brace = hold(t, YANK - 0.5, YANK + 1.6, 0.3) * 0.12;
    let lean = -slap - brace * pull + brace * (1.0 - pull);
    let hop = flail * (t * 11.0 * f).sin().abs() * 0.12 + (t * 2.2).sin() * 0.008 + hold(t, STEAL + 0.6, STEAL + 0.9, 0.12) * 0.15;
    p.root(a, placed(room_origin(Era::Curator) + fl(at.0, at.1) + Vec3::Y * hop, fold), ry(yaw) * rx(lean) * rz(flail * (t * 9.0 * f).sin() * 0.07), Vec3::splat(fold.max(0.02)));
    let dust = if early { 1.0 - flail } else { 0.0 };
    let shrug = smooth(t, 55.9, 56.6) * (1.0 - smooth(t, SLAP + 0.5, SLAP + 1.4));
    let reach = hold(t, YANK - 0.7, YANK + 1.4, 0.3);
    // One arm asks a question, the other holds the duster like evidence.
    p.part(a, "ArmL", rz(flail * (2.1 + 0.55 * (t * 21.0 * f).sin()) + shrug * (1.95 + 0.12 * (t * 5.0).sin())) * rx(-reach * lerp(1.75, 1.15, pull) - dust * 0.15));
    p.part(a, "ArmR", rz(-flail * (1.6 + 0.55 * (t * 23.0 * f + 1.0).sin()) - shrug * 0.12) * rx(dust * (-0.12 + 0.2 * (t * 9.0 * f).sin()) - flail * 0.3) * ry(dust * 0.3 * (t * 6.0 * f).sin()));
    // Reads the sign, looks at us, decides.
    let read = hold(t, LEVER + 0.5, LEVER + 1.5, 0.25); let glance = hold(t, LEVER + 1.5, YANK - 0.3, 0.2);
    p.part(a, "Head", ry(-glance * 1.0 + flail * 0.35 * (t * 8.0 * f).sin() - read * 0.1) * rx(dust * (0.12 + 0.04 * (t * 3.0).sin()) - read * 0.28 - slap * 0.9) * rz(shrug * 0.16));
    for (n, s) in [("LegL", 1.0), ("LegR", -1.0)] { p.part(a, n, rx(flail * s * (t * 14.0 * f).sin() * 0.5)); }
}

fn pose_archivist(p: &mut Puppet, t: f32, calm: bool, fold: f32) {
    let a = Actor::Archivist;
    let sorry = hold(t, BOW - 1.4, BOW + 2.6, 0.5);
    let bow = hold(t, BOW - 0.3, BOW + 0.9, 0.35);
    let fright = hold(t, LAND, LAND + 1.6, 0.12);
    let turn = smooth(t, 57.2, 58.2);
    let watch = smooth(t, LAND, LAND + 0.15) * (1.0 - turn);
    let yaw = heading(0.35, 1.0) + (heading(-1.0, 0.35) - heading(0.35, 1.0)) * sorry + (heading(1.0, 0.45) - heading(0.35, 1.0)) * watch + (heading(0.0, 1.0) - heading(0.35, 1.0)) * turn;
    let hop = hold(t, LAND, LAND + 0.36, 0.14) * 0.32 + (t * 2.0 + 1.0).sin() * 0.008;
    let back = fl(-0.45, 0.1) * smooth(t, LAND, LAND + 0.3) * (1.0 - turn);
    p.root(a, placed(room_origin(Era::Archivist) + fl(ARCHIVIST_AT.0, ARCHIVIST_AT.1) + back + Vec3::Y * hop, fold), ry(yaw) * rx(bow * 0.42 - fright * 0.12), Vec3::splat(fold.max(0.02)));
    let sip = [(14.8, 17.2), (18.6, 21.0), (31.0, 34.0), (52.6, 54.6)].iter().map(|(x, y)| hold(t, *x, *y, 0.5)).fold(0.0, f32::max);
    let shrug = smooth(t, 57.9, 58.6) * (1.0 - smooth(t, 62.0, 63.0));
    let shake = if calm { 0.0 } else { fright * (t * 30.0).sin() * 0.08 };
    p.part(a, "ArmR", ry(sip * 0.6) * rx(-sip * 0.95 - fright * 0.7 + shake));
    p.part(a, "ArmL", rz(shrug * (1.75 + 0.1 * (t * 5.0).sin()) + fright * 0.9) * rx(bow * 0.3));
    p.part(a, "Head", ry(-sip * 0.25 - sorry * 0.1) * rx(-sip * 0.12 + bow * 0.25 - fright * 0.12) * rz(-shrug * 0.16));
}

fn pose_goose(p: &mut Puppet, t: f32, calm: bool, fold: f32) {
    let a = Actor::Goose;
    let o = room_origin(Era::Curator);
    let (door, spot, bite, exit) = (fl(-5.6, 1.3), fl(0.75, 2.55), fl(0.42, 2.0), fl(4.6, 2.3));
    let (pos, yaw, walk, mut squash) = if t < GOOSE_IN || (WIPE + 0.7..DROP).contains(&t) { (OFF, 0.0, 0.0, 1.0) }
    else if t < WIPE + 0.7 {
        let stare = GOOSE_IN + 2.2;
        if t < stare { let k = ramp(t, GOOSE_IN, stare); (o + door.lerp(spot, k), lerp(heading(1.0, 0.2), heading(0.0, 1.0), smooth(t, stare - 0.35, stare)), 1.0 - smooth(t, stare - 0.2, stare), 1.0) }
        else if t < STEAL + 0.25 { let k = in_out(t, STEAL - 0.4, STEAL); (o + spot.lerp(bite, k), lerp(heading(0.0, 1.0), heading(-1.0, -0.35) + TAU, k), hold(t, STEAL - 0.4, STEAL, 0.1), 1.0) }
        else { let k = ramp(t, STEAL + 0.45, WIPE + 0.4); (o + bite.lerp(exit, k * k * 0.4 + k * 0.6), lerp(heading(-1.0, -0.35) + TAU, heading(1.0, 0.15) , smooth(t, STEAL + 0.25, STEAL + 0.6)), 1.0, 1.0) }
    } else {
        let k = ramp(t, DROP, LAND);
        let from = mouth(Era::Archivist) + Vec3::Y * 0.4;
        (from.lerp(desk_point(PERCH), k * k), heading(0.9, 0.75), 0.0, 1.0)
    };
    let fell = t >= DROP;
    if fell { squash = 1.0 - 0.45 * ring_out(t, LAND).max(-0.4); }
    let f = if calm { 0.45 } else { 1.0 };
    let typing = hold(t, LAND + 0.6, LAND + 2.4, 0.15);
    let step = t * 13.0 * f;
    let roll = walk * step.sin() * 0.13 + typing * (t * 17.0 * f).sin() * 0.05;
    p.root(a, placed(pos + Vec3::Y * walk * step.cos().abs() * 0.06, fold), ry(yaw) * rz(roll), vec3(2.0 - squash.max(0.1), squash, 2.0 - squash.max(0.1)).clamp(Vec3::splat(0.4), Vec3::splat(1.5)) * fold.max(0.02));
    for (n, s) in [("LegL", 1.0), ("LegR", -1.0)] { p.part(a, n, rx(s * (walk * step.sin() * 0.6 + typing * (t * 17.0 * f).sin() * 0.5))); }
    let flap = if fell { smooth(t, DROP, DROP + 0.1) * (1.0 - smooth(t, LAND + 0.5, LAND + 0.9)) } else { smooth(t, STEAL + 0.3, STEAL + 0.6) * 0.8 };
    let beat = 0.9 + 0.5 * (t * 24.0 * f).sin();
    p.part(a, "WingL", rz(flap * beat)); p.part(a, "WingR", rz(-flap * beat));
    p.part(a, "WindKey", ry(if (GOOSE_IN + 2.2..STEAL - 0.4).contains(&t) { 0.6 } else { t * 5.0 * f }));
    let honk = [9.0, 10.6, 11.7, LAND + 0.45].iter().map(|h| hold(t, *h, h + 0.45, 0.08)).fold(0.0, f32::max);
    let peck = typing * (0.75 + 0.35 * (t * 17.0 * f).sin());
    let bite = hold(t, STEAL - 0.35, STEAL + 0.3, 0.2);
    // The long stare includes one slow, judgemental tilt.
    let tilt = hold(t, GOOSE_IN + 2.5, STEAL - 0.5, 0.25) * 0.28 + smooth(t, LAND + 2.4, LAND + 2.8) * 0.25 * if fell { 1.0 } else { 0.0 };
    p.part(a, "Neck", ry(-smooth(t, LAND + 2.3, LAND + 2.7) * 0.7) * rx(peck + bite * 0.45 - honk * 0.18) * rz(tilt));
    p.part(a, "Beak", rx(honk * 0.4 + typing * 0.1));

    // The teapot: table -> beak -> tube -> top of the monitor.
    let on_table = o + fl(TABLE.0, TABLE.1) + Vec3::Y * TABLE_H;
    let beak = |pos: Vec3, yaw: f32| pos + ry(yaw) * vec3(0.0, 0.78, 0.92);
    let (tp, tr) = if t < STEAL { (on_table, ry(heading(0.3, 1.0) - PI / 2.0)) }
        else if t < WIPE + 0.7 { let k = smooth(t, STEAL, STEAL + 0.3); (on_table.lerp(beak(pos, yaw), k) + Vec3::Y * walk * step.cos().abs() * 0.06, ry(yaw) * rz(roll * 2.0)) }
        else if t < LAND + 0.35 { (OFF, Quat::IDENTITY) }
        else { let k = ramp(t, LAND + 0.35, LAND + 0.85); let end = desk_point(CRT + vec3(0.0, 1.15, 0.0)); let from = mouth(Era::Archivist);
            (from.lerp(end, k).with_y(lerp(from.y, end.y, k * k)), ry(heading(0.3, 1.0) - PI / 2.0) * rz((1.0 - k) * 5.0 + ring_out(t, LAND + 0.85) * 0.25)) };
    p.root(Actor::Teapot, placed(tp, fold), tr, Vec3::splat(1.15 * fold.max(0.02)));
    p.part(Actor::Teapot, "Lid", rz(if walk > 0.0 { 0.12 * (t * 20.0).sin().abs() } else { 0.0 }));
}

fn pose_set(p: &mut Puppet, t: f32, calm: bool, fold: f32) {
    let lens = ry(FRAC_PI_4);
    let (a, b) = (room_origin(Era::Curator), room_origin(Era::Archivist));
    let f = Vec3::splat(fold.max(0.02));
    let at = |pos: Vec3, rot: Quat, scale: Vec3| Transform { translation: pos, rotation: rot, scale };
    p.set(Set::Table, at(placed(a + fl(TABLE.0, TABLE.1), fold), lens, f));
    p.set(Set::Office, at(placed(b, fold), Quat::IDENTITY, f));
    let up = if calm { 1.0 } else { pop(t, LEVER + 0.15, LEVER + 0.7).max(0.02) };
    p.set(Set::Lever, at(if t < LEVER { OFF } else { placed(a + fl(LEVER_AT.0, LEVER_AT.1), fold) }, lens, f * vec3(1.0, up, 1.0)));
    p.set(Set::Arm, at(Vec3::Y * 0.8, rz(lerp(-0.45, 0.95, pop(t, YANK, YANK + 0.35))), Vec3::ONE));
    let shown = if t < LAND + 0.9 { 0 } else if t < LAND + 1.3 { 1 } else if t < LAND + 2.2 { 2 } else { 3 };
    for i in 0..4 { p.set(Set::Screen(i), Transform::from_translation(if i == shown { CRT + vec3(0.0, 0.65, 0.53) } else { OFF })); }
    let feed = ramp(t, BOW + 1.0, BOW + 2.6);
    let feed = if calm { feed } else { (feed * 8.0).ceil() / 8.0 };
    p.set(Set::Paper, at(if feed == 0.0 { OFF } else { vec3(0.0, 1.05 + feed * 0.42, -0.12) }, rx(-0.18), vec3(1.0, feed.max(0.02), 1.0)));

    // Stamp slams, wobbles, withdraws; the seal it leaves is not straight.
    let near = PLAQUE - 1.0 < t && t < LEVER + 1.0;
    p.set(Set::Plaque, at(if near { PLAQUE_POS } else { OFF }, lens, Vec3::ONE));
    let seat = vec3(0.05, -0.56, 0.24);
    let crook = rz(0.13);
    let away = if calm { 0.0 } else { 1.0 };
    let gap = 1.0 - EaseFunction::CubicIn.sample_clamped(ramp(t, STAMP - 0.4, STAMP)) + smooth(t, STAMP + 0.25, STAMP + 0.8);
    p.set(Set::Stamp, at(if t < STAMP - 0.9 || gap >= 2.0 || (calm && t < STAMP - 0.3) { OFF } else { seat + vec3(1.8 * gap * away, 3.4 * gap, 2.6 * gap) }, crook, Vec3::ONE));
    p.set(Set::Seal, at(if t < STAMP { OFF } else { seat }, crook * rz(ring_out(t, STAMP + 0.5) * 0.05 * away), Vec3::ONE));

    // "TRY TALKING." leaves the tube in 1924 and arrives in a face.
    let face = a + fl(PULLER_AT.0, PULLER_AT.1) + lens * vec3(0.0, 1.42, 0.52);
    let k = ramp(t, NOTE, SLAP);
    let from = mouth(Era::Curator);
    let fly = from.lerp(face, k) + (fl(0.0, 1.0) * 0.9 + Vec3::Y * 0.3) * (k * PI).sin();
    let spin = if calm { 0.0 } else { (1.0 - k) * TAU };
    p.set(Set::Note, at(if t < NOTE { OFF } else { placed(fly, fold) }, lens * rx(-0.1 - ring_out(t, SLAP) * 0.35) * rz(0.09 + spin), f * lerp(0.35, 1.0, k)));

    p.set(Set::Tube, at(placed(Vec3::ZERO, fold), Quat::IDENTITY, Vec3::ONE));
    let path = tube_path();
    for i in 0..5 { let k = (t * if calm { 0.05 } else { 0.16 } + i as f32 / 5.0).fract(); let k = if i % 2 == 0 { k } else { 1.0 - k };
        p.set(Set::Capsule(i), at(if tube_glow(t) > 0.1 { point_on(&path, 0.03 + 0.94 * k) } else { OFF }, Quat::IDENTITY, Vec3::ONE)); }
}
fn tube_glow(t: f32) -> f32 { smooth(t, PULL_BACK + 0.6, PULL_BACK + 2.2) * (1.0 - smooth(t, HOME, TITLE)) }
/// Soft amber pulse, 0.8 per second (0.4 with reduced motion).
fn alarm(t: f32, calm: bool) -> f32 { hold(t, ALARM, HOME + 1.0, 0.8) * (0.5 - 0.5 * ((t - ALARM) * TAU * if calm { 0.4 } else { 0.8 }).cos()) * if calm { 0.6 } else { 1.0 } }

// ---- Camera, light, screen ----
#[derive(Clone, Copy)] struct View { target: Vec3, height: f32, pitch: f32 }
fn view(k: &Key, aspect: f32, era: Era) -> View {
    let target = match k.at { At::Room(e, r, f, y) => room_origin(e) + fl(r, f) + Vec3::Y * y, At::Both => vec3(0.0, 0.9, 0.0), At::Plaque => PLAQUE_POS, At::Home => room_origin(era) + Vec3::Y * 1.2 };
    if let At::Home = k.at { let d = CamRig::default(); return View { target, height: d.height, pitch: d.pitch }; }
    View { target, height: k.h.max(k.w / aspect), pitch: k.pitch }
}
/// Current view and how far the screen is dipped to black around cuts.
fn camera(t: f32, calm: bool, aspect: f32, era: Era) -> (View, f32) {
    let mut cur = view(&KEYS[0], aspect, era);
    let mut dip = 0.0f32;
    for k in &KEYS[1..KEYS.len() - 1] {
        let goal = view(k, aspect, era);
        if calm && k.dur > 4.0 { continue; }
        if calm || k.dur == 0.0 { let mid = k.t + k.dur / 2.0; dip = dip.max(1.0 - (t - mid).abs() / if calm { 0.4 } else { 0.22 }); if t >= mid { cur = goal; } continue; }
        let e = in_out(t, k.t, k.t + k.dur);
        cur = View { target: cur.target.lerp(goal.target, e), height: cur.height * (goal.height / cur.height).powf(e), pitch: lerp(cur.pitch, goal.pitch, e) };
    }
    (cur, dip.clamp(0.0, 1.0))
}

fn film(st: Res<Stage>, s: Res<Session>, settings: Res<Settings>, mut rig: ResMut<CamRig>, cam: Query<&Camera, With<MainCam>>, mut ui: Query<(&Ui, &mut Node, Option<&mut BackgroundColor>, Option<&mut Text>, &mut Visibility)>) {
    let (t, calm) = (st.t, settings.reduce_motion);
    let aspect = cam.iter().next().and_then(|c| c.logical_viewport_size()).map_or(1.6, |v| v.x / v.y.max(1.0));
    let (v, dip) = camera(t, calm, aspect, s.era);
    let jolt = if calm { 0.0 } else { ring_out(t, STAMP) * 0.07 + ring_out(t, LAND) * 0.06 };
    *rig = CamRig { target: v.target + Vec3::Y * jolt, yaw: CamRig::default().yaw, pitch: v.pitch, height: v.height, cinematic: true };
    let black = (1.0 - smooth(t, 0.1, 1.6)).max(dip).max(st.leaving.map_or(0.0, |l| l / 0.3)).clamp(0.0, 1.0);
    let bars = smooth(t, 0.0, 0.8) * (1.0 - in_out(t, END - 1.2, END - 0.2)) * 9.0;
    let year = 1924 + (70.0 * in_out(t, WIPE, WIPE + 1.2)) as i32;
    let year = if (LEVER..YANK + 0.9).contains(&t) || (54.8..57.3).contains(&t) || (59.4..HOME).contains(&t) { "1924".into() } else if (PULL_BACK + 1.2..PLAQUE).contains(&t) || (ALARM + 0.7..54.8).contains(&t) { "1924  |  1994".into() } else if (PLAQUE..LEVER).contains(&t) || t >= HOME { String::new() } else { year.to_string() };
    let title = smooth(t, TITLE - 0.4, TITLE + 0.1) * (1.0 - smooth(t, END - 1.0, END - 0.2));
    for (u, mut n, bg, text, mut vis) in &mut ui {
        match u {
            Ui::Top | Ui::Bottom => { let h = percent(bars); if n.height != h { n.height = h; } }
            Ui::Fade => if let Some(mut b) = bg { b.0 = Color::BLACK.with_alpha(black); },
            Ui::Year => if let Some(mut x) = text { if x.0 != year { x.0 = year.clone(); } },
            Ui::Hint => { vis.set_if_neq(if (1.0..HOME).contains(&t) { Visibility::Inherited } else { Visibility::Hidden }); }
            // Unrolls from its centre line.
            Ui::Title => { vis.set_if_neq(if title > 0.0 { Visibility::Inherited } else { Visibility::Hidden }); if let Some(mut b) = bg { b.0 = theme::CARD.with_alpha(0.94 * title); } }
        }
    }
}

/// Golden 1924, teal 1994, dark in between, amber when Tuesday Protocol is on. Runs after the camera system set its defaults.
fn grade(st: Res<Stage>, s: Res<Session>, settings: Res<Settings>, rig: Res<CamRig>, mut clear: ResMut<ClearColor>, mut ambient: ResMut<GlobalAmbientLight>, mut mats: ResMut<Assets<StandardMaterial>>, mut lights: ParamSet<(Query<&mut DirectionalLight>, Query<&mut PointLight>)>) {
    let t = st.t;
    let home = smooth(t, HOME, TITLE);
    let cool = smooth(rig.target.x, -7.0, 7.0);
    let void = smooth(rig.height, 12.0, 24.0) * smooth(t, WIPE, PULL_BACK) * (1.0 - home);
    let pulse = alarm(t, settings.reduce_motion);
    let mix = |a: Color, b: Color, k: f32| a.mix(&b, k);
    let base = mix(hex(0xF2CF8C), hex(0x8FBDBE), cool);
    clear.0 = mix(mix(mix(base, hex(0x20343C), void), hex(0xC9822E), pulse * 0.25), hex(palette(Chapter::Study, s.era).void), home);
    let tint = mix(mix(hex(0xFFDFA6), hex(0xB4E4EC), cool), hex(0xFFB65C), pulse * 0.5);
    for (e, c, lux) in &st.suns { if let Ok(mut l) = lights.p0().get_mut(*e) { l.color = mix(tint, *c, home); l.illuminance = lux * lerp(1.0 - 0.35 * void - 0.25 * smooth(t, ALARM, ALARM + 1.0), 1.0, home); } }
    ambient.color = mix(tint, st.ambient.color, home);
    ambient.brightness = st.ambient.brightness * lerp(1.0 - 0.3 * void, 1.0, home);
    let mut lamps = lights.p1();
    for i in 0..2 { if let Some(mut l) = st.sets.get(&Set::AlarmLight(i)).and_then(|e| lamps.get_mut(*e).ok()) { l.intensity = 900_000.0 * pulse; } }
    let mut set = |h: &Handle<StandardMaterial>, c: u32, k: f32| if let Some(mut m) = mats.get_mut(h) { m.emissive = hex(c).to_linear() * k; };
    set(&st.tube, 0x3FE0C8, 0.15 + 1.6 * tube_glow(t)); set(&st.lamp, 0xFF9A1F, 0.1 + 5.0 * pulse); set(&st.knob, 0xFFB52E, 1.0 + 1.2 * (0.5 + 0.5 * (t * 4.0).sin()) * hold(t, LEVER, YANK, 0.3));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn script_is_ordered_and_fits() {
        for w in CUES.windows(2) { assert!(w[0].0 <= w[1].0, "cue order at {}", w[1].0); }
        for w in LINES.windows(2) { assert!(w[0].0 + line_secs(w[0].1) <= w[1].0 + 0.05, "line overlap at {}", w[1].0); }
        assert!(LINES[4].0 + line_secs(LINES[4].1) < END && END <= 75.0);
        for w in KEYS.windows(2) { assert!(w[0].t + if w[0].dur > 4.0 { 0.0 } else { w[0].dur } <= w[1].t + 1e-3); }
    }
    #[test] fn camera_ends_on_gameplay_view() {
        for calm in [false, true] { for era in [Era::Curator, Era::Archivist] {
            let (v, dip) = camera(END, calm, 1.6, era); let d = CamRig::default();
            assert!(v.target.distance(room_origin(era) + Vec3::Y * 1.2) < 1e-3 && (v.height - d.height).abs() < 1e-3 && (v.pitch - d.pitch).abs() < 1e-3 && dip == 0.0);
        } }
    }
    #[test] fn alarm_is_slow() { let n = (0..12_000).map(|i| alarm(ALARM + i as f32 * 0.001, false)).collect::<Vec<_>>().windows(3).filter(|w| w[1] > w[0] && w[1] >= w[2]).count(); assert!(n as f32 / 12.0 <= 1.0, "{n} flashes in 12 s"); }
}
