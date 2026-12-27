//! Chapter 1, 1994: the study seventy years on. A chilly heritage archive with fluorescent tubes, tired plaster and one goose.
use crate::{face::{Cell, Face}, kit::*, palette::palette, sim::*};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI};

const TEAL: Mat = Mat::new(0x2C5C60);
const MINT: Mat = Mat::new(0xA9CBBB).satin();
const SLATE: Mat = Mat::new(0x5B6A72).satin();
const DARK: Mat = Mat::new(0x1B2A30);
const VOID: Mat = Mat::new(0x0B1214);
const CARD: Mat = Mat::new(0xB98A55);
const CARD_DARK: Mat = Mat::new(0x94683B);
const TAPE: Mat = Mat::new(0xE3C78C).satin();
const RED: Mat = Mat::new(0xC4452F).satin();
const AMBER: u32 = 0xFFB23E;
const GREEN: u32 = 0x6FF2B0;
const TUBE_WHITE: u32 = 0xDDF8F0;
const BRICKS: [Mat; 4] = [Mat::new(0x8A5546), Mat::new(0x9A6552), Mat::new(0x744A40), Mat::new(0x86685C)];

/// Cheap repeatable noise, 0..1.
fn rnd(i: u32) -> f32 { let x = i.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995; let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B); ((x ^ (x >> 13)) & 0xFFFF) as f32 / 65535.0 }
fn on(b: bool) -> f32 { b as u8 as f32 }
fn power(g: &Game) -> bool { g.study.power }
/// Pivot on the BackX wall at room z: local +x runs right along the wall (towards the corner), local +z points into the room.
fn back_x(k: &mut Kit, z: f32) -> Entity { k.group_t(Transform::from_xyz(-5.0, 0.0, z).with_rotation(Quat::from_rotation_y(FRAC_PI_2))) }
fn rot(k: &mut Kit, e: Entity, pos: Vec3, q: Quat) -> Entity { k.pose(e, Transform::from_translation(pos).with_rotation(q)) }

pub fn build(k: &mut Kit) {
    let p = palette(Chapter::Study, Era::Archivist);
    k.shell(Mat::new(p.floor), Mat::new(0x73848A), Mat::new(p.second));
    floor(k);
    walls(k);
    lights(k);
    k.on_wall(WallSide::BackX, |k| { let g = back_x(k, 2.2); k.on(g, flue); k.prop(g, PropId::SootFlue); let g = back_x(k, -0.6); k.on(g, dumbwaiter); let g = back_x(k, -2.75); k.on(g, switchboard); });
    k.on_wall(WallSide::BackZ, |k| { let g = k.group(vec3(-2.35, 3.6, -5.0)); k.on(g, wall_display); k.prop(g, PropId::WallDisplay);
        let g = k.group(vec3(4.0, 0.0, -5.0)); k.on(g, exit_lever); k.prop(g, PropId::ExitLever);
        let g = k.group(vec3(2.6, 4.72, -5.0)); k.on(g, hatch); });
    let g = k.group(vec3(-2.5, 0.0, -4.25)); k.on(g, terminal_desk);
    let g = k.group(vec3(0.15, 0.0, -4.4)); k.on(g, printer); k.prop(g, PropId::Printer);
    let g = k.group(vec3(2.1, 0.0, -4.6)); k.on(g, card_reader); k.prop(g, PropId::CardReader);
    let g = k.group_t(Transform::from_xyz(-4.4, 0.0, -4.4).with_rotation(Quat::from_rotation_y(PI / 4.0))); k.on(g, tube); k.prop(g, PropId::Tube);
    let g = k.group_t(Transform::from_xyz(3.2, 0.0, 3.2).with_rotation(Quat::from_rotation_y(PI / 4.0))); k.on(g, blueprint); k.prop(g, PropId::Blueprint);
    let g = k.group(vec3(-0.1, 0.05, 1.1)); k.on(g, goose_party);
    clutter(k);
}

fn floor(k: &mut Kit) {
    let tones = [Mat::new(0x274C52), Mat::new(0x2F585C), Mat::new(0x22424A), Mat::new(0x386364)];
    for i in 0..9u32 { for j in 0..9u32 {
        let n = i * 9 + j; let (x, z) = (i as f32 - 4.0, j as f32 - 4.0);
        // missing tiles: glue ghosts on the concrete
        if matches!(n, 7 | 15 | 16 | 47 | 63 | 71 | 72 | 80) || rnd(n + 400) < 0.05 {
            k.cube_b(vec3(0.86, 0.012, 0.86), 0.004, vec3(x * 1.08, 0.006, z * 1.08), Mat::new(0x65726F));
            for d in 0..3 { let r = rnd(n * 7 + d); k.cube_b(vec3(0.7, 0.01, 0.05), 0.003, vec3(x * 1.08, 0.014, z * 1.08 - 0.25 + d as f32 * 0.24 + r * 0.05), Mat::new(0x7A8078)); }
            continue;
        }
        let m = if matches!(n, 21 | 57) { Mat::new(0xA87B4E) } else { tones[((rnd(n) * 1.6) as usize) + ((i + j) % 2) as usize * 2] };
        let e = k.cube_b(vec3(1.05, 0.045, 1.05), 0.02, Vec3::ZERO, m);
        let lift = if matches!(n, 62 | 17 | 25) { 0.12 } else { 0.0 };
        rot(k, e, vec3(x * 1.08, 0.022 + lift * 0.45, z * 1.08), Quat::from_rotation_y((rnd(n + 9) - 0.5) * 0.02 + lift) * Quat::from_rotation_z(lift));
    } }
    // hazard tape in front of the exit
    for i in 0..5 { k.cube_b(vec3(0.2, 0.012, 0.3), 0.004, vec3(3.6 + i as f32 * 0.2, 0.055, -3.7), if i % 2 == 0 { Mat::new(0xE3A535) } else { DARK }); }
}

/// A hole in the plaster with old brick behind it. Local frame: wall plane at z = 0, centre at `c`.
fn brick_patch(k: &mut Kit, c: Vec3, rows: i32, half: f32, seed: u32) {
    for r in 0..rows {
        let y = (r as f32 - (rows - 1) as f32 / 2.0) * 0.21;
        let t = (y / (rows as f32 * 0.105)).abs().min(1.0);
        let w = half * (1.0 - t * t).sqrt().max(0.3) * (0.85 + 0.3 * rnd(seed + r as u32));
        let shift = (rnd(seed + 50 + r as u32) - 0.5) * 0.25;
        k.cube_b(vec3(w * 2.0 + 0.16, 0.24, 0.02), 0.008, c + vec3(shift, y, 0.012), Mat::new(0xB9C2BD));
        k.cube_b(vec3(w * 2.0 + 0.05, 0.215, 0.02), 0.005, c + vec3(shift, y, 0.022), Mat::new(0x4E4A48));
        let mut x = -w; let mut i = 0;
        let first: f32 = if r % 2 == 0 { 0.4 } else { 0.2 };
        while x < w - 0.06 { let l = if i == 0 { first } else { 0.4f32 }.min(w - x); let n = seed + r as u32 * 17 + i;
            k.cube_b(vec3((((l - 0.03) * 50.0).round() / 50.0).max(0.04), 0.18, 0.06), 0.015, c + vec3(shift + x + l / 2.0, y, 0.035 + rnd(n) * 0.02), BRICKS[(rnd(n + 3) * 3.99) as usize]); x += l; i += 1; }
    }
}
fn crack(k: &mut Kit, pts: &[Vec2]) {
    for (i, w) in pts.windows(2).enumerate() { let d = w[1] - w[0]; let t = 0.05 - 0.035 * i as f32 / pts.len() as f32;
        let e = k.cube_b(vec3(d.length() + 0.03, t, 0.012), 0.003, Vec3::ZERO, Mat::new(0x3D484B));
        rot(k, e, ((w[0] + w[1]) / 2.0).extend(0.004), Quat::from_rotation_z(d.y.atan2(d.x))); }
}
/// Institutional teal dado and mint rail, shared by both walls. Local frame, x from -5 to 5.
fn dado(k: &mut Kit) {
    k.cube_b(vec3(10.0, 1.15, 0.05), 0.01, vec3(0.0, 0.62, 0.01), TEAL);
    k.cube_b(vec3(10.0, 0.09, 0.1), 0.02, vec3(0.0, 1.22, 0.03), MINT);
    k.cube_b(vec3(10.0, 0.16, 0.09), 0.02, vec3(0.0, 0.1, 0.03), DARK);
    for i in 0..14 { let x = -4.8 + rnd(i + 900) * 9.6; let h = 0.1 + rnd(i + 950) * 0.25; k.cube_b(vec3(0.12 + rnd(i) * 0.3, h, 0.02), 0.005, vec3(x, 0.45 + rnd(i + 970) * 0.5, 0.03), if i % 3 == 0 { Mat::new(0x7D8C8B) } else { Mat::new(0x376C6E) }); }
}
fn walls(k: &mut Kit) {
    k.on_wall(WallSide::BackX, |k| { let g = back_x(k, 0.0); k.on(g, |k| {
        dado(k);
        brick_patch(k, vec3(0.75, 4.1, 0.0), 6, 0.62, 40);
        brick_patch(k, vec3(-4.35, 4.05, 0.0), 7, 0.6, 90);
        crack(k, &[vec2(1.4, 3.75), vec2(1.55, 3.4), vec2(1.35, 3.1)]);
        crack(k, &[vec2(-3.9, 3.5), vec2(-3.6, 3.2), vec2(-3.7, 2.7), vec2(-3.45, 2.4)]);
        k.cube_b(vec3(3.9, 0.06, 0.24), 0.015, vec3(3.0, 4.78, 0.13), SLATE);
        for (i, c) in [0x2A3A40u32, 0xC8703F, 0x7FB5A6].into_iter().enumerate() { let z = 0.06 + i as f32 * 0.07; k.pipe(0.032, &[vec3(1.1, 4.85, z), vec3(4.95, 4.85, z)], Mat::new(c)); }
    }); });
    k.on_wall(WallSide::BackZ, |k| { let g = k.group(vec3(0.0, 0.0, -5.0)); k.on(g, |k| {
        dado(k);
        // where the wall clock hung in 1924
        let flat = Quat::from_rotation_x(FRAC_PI_2);
        let e = k.cyl(0.74, 0.012, Vec3::ZERO, Mat::new(0x76817F)); rot(k, e, vec3(0.2, 3.6, 0.004), flat);
        let e = k.cyl(0.66, 0.016, Vec3::ZERO, Mat::new(0xA9B3AE)); rot(k, e, vec3(0.2, 3.6, 0.006), flat);
        for i in 0..12 { let a = i as f32 * PI / 6.0; let e = k.cube_b(vec3(0.03, 0.1, 0.01), 0.003, Vec3::ZERO, Mat::new(0x939E9A)); rot(k, e, vec3(0.2 + a.sin() * 0.54, 3.6 + a.cos() * 0.54, 0.018), Quat::from_rotation_z(-a)); }
        let e = k.cyl(0.03, 0.14, Vec3::ZERO, IRON); rot(k, e, vec3(0.2, 3.85, 0.07), flat);
        crack(k, &[vec2(0.55, 3.0), vec2(0.8, 2.75), vec2(0.7, 2.45), vec2(1.0, 2.2)]);
        // a rectangle where a portrait was
        k.cube_b(vec3(0.62, 0.84, 0.012), 0.004, vec3(-0.35, 2.45, 0.004), Mat::new(0x9FAAA6));
        brick_patch(k, vec3(4.35, 4.25, 0.0), 6, 0.62, 160);
        brick_patch(k, vec3(3.0, 2.35, 0.0), 4, 0.3, 210);
        k.cube_b(vec3(6.3, 0.06, 0.24), 0.015, vec3(-1.8, 4.88, 0.13), SLATE);
        for (i, c) in [0x2A3A40u32, 0xC8703F, 0x7FB5A6].into_iter().enumerate() { let z = 0.06 + i as f32 * 0.07; k.pipe(0.032, &[vec3(-4.95, 4.95, z), vec3(1.3, 4.95, z)], Mat::new(c)); }
        // drops to the terminal, printer and card reader
        k.pipe(0.03, &[vec3(-3.95, 4.88, 0.1), vec3(-3.95, 1.1, 0.1)], Mat::new(0xC8703F));
        k.pipe(0.03, &[vec3(-0.85, 4.88, 0.1), vec3(-0.85, 1.2, 0.1), vec3(-0.5, 0.9, 0.1)], Mat::new(0x2A3A40));
        k.pipe(0.03, &[vec3(1.2, 4.88, 0.1), vec3(1.2, 2.2, 0.1), vec3(1.6, 1.9, 0.12)], Mat::new(0x7FB5A6));
    }); });
}

/// Fluorescent batten: dark without power, steady (no flicker) with.
fn batten(k: &mut Kit, len: f32, pos: Vec3) {
    k.cube_b(vec3(len + 0.2, 0.16, 0.3), 0.03, pos + vec3(0.0, 0.1, 0.15), MINT);
    for z in [0.1, 0.24] { let e = k.cyl(0.05, len, Vec3::ZERO, Mat::new(0xCBD8D4)); rot(k, e, pos + vec3(0.0, -0.02, z), Quat::from_rotation_z(FRAC_PI_2)); k.glow(e, TUBE_WHITE, |g| on(power(g)) * 3.0); }
    for s in [-1.0, 1.0] { k.cube(vec3(0.08, 0.22, 0.3), pos + vec3(s * (len / 2.0 + 0.04), 0.04, 0.17), SLATE); }
}
fn lights(k: &mut Kit) {
    k.on_wall(WallSide::BackX, |k| { let g = back_x(k, -2.75); k.on(g, |k| batten(k, 2.2, vec3(0.0, 4.42, 0.0))); });
    k.on_wall(WallSide::BackZ, |k| { let g = k.group(vec3(-2.35, 0.0, -5.0)); k.on(g, |k| batten(k, 2.2, vec3(0.0, 4.5, 0.0))); });
    // cool wash once the power is back
    for (p, l) in [(vec3(-3.6, 4.2, -2.7), 420_000.0), (vec3(-2.2, 4.2, -3.6), 420_000.0), (vec3(1.5, 4.6, 1.0), 700_000.0)] { let e = k.light(p, TUBE_WHITE, l, 11.0); k.show(e, power); }
    let e = k.light(vec3(-2.6, 1.9, -3.2), GREEN, 60_000.0, 3.5); k.show(e, power);
    let e = k.light(vec3(-2.3, 3.5, -4.0), AMBER, 40_000.0, 3.0); k.show(e, power);
    // battery lamps: the only warmth before that
    k.light(vec3(4.0, 3.1, -4.0), 0xFF9A3C, 90_000.0, 4.5);
    k.light(vec3(0.3, 1.6, 2.0), 0xFFB765, 50_000.0, 3.5);
}

/// The 1924 chimney breast with a metal access plate where the soot settles.
fn flue(k: &mut Kit) {
    k.cube_b(vec3(1.9, 5.0, 0.5), 0.02, vec3(0.0, 2.5, 0.25), Mat::new(0x514B49));
    for r in 0..20u32 { let y = 0.125 + r as f32 * 0.25;
        let xs: &[(f32, f32)] = if r % 2 == 0 { &[(-0.73, 0.5), (-0.245, 0.45), (0.245, 0.45), (0.73, 0.5)] } else { &[(-0.86, 0.25), (-0.49, 0.45), (0.0, 0.5), (0.49, 0.45), (0.86, 0.25)] };
        for (i, (x, w)) in xs.iter().enumerate() {
            if (6..=14).contains(&r) && x.abs() < 0.5 { continue; }
            k.cube_b(vec3(*w - 0.03, 0.215, 0.12), 0.02, vec3(*x, y, 0.5 + rnd(r * 9 + i as u32) * 0.03), BRICKS[(rnd(r * 9 + i as u32 + 500) * 3.99) as usize]); }
        for z in if r % 2 == 0 { [0.1f32, 0.34] } else { [0.2, 0.44] } { for s in [-1.0, 1.0] { k.cube_b(vec3(0.1, 0.215, 0.215), 0.02, vec3(s * 0.95, y, z), BRICKS[(rnd(r * 5 + (z * 100.0) as u32) * 3.99) as usize]); } }
    }
    k.cube_b(vec3(1.62, 2.72, 0.12), 0.03, vec3(0.0, 2.62, 0.55), SLATE);
    k.cube_b(vec3(1.44, 2.54, 0.06), 0.02, vec3(0.0, 2.62, 0.62), Mat::new(0xC3D0C8));
    for x in [-0.75, 0.75] { for y in [1.36, 2.2, 3.05, 3.88] { let e = k.cyl(0.045, 0.05, Vec3::ZERO, BRASS); rot(k, e, vec3(x, y, 0.62), Quat::from_rotation_x(FRAC_PI_2)); } }
    for i in 0..3usize {
        let y = 3.45 - i as f32 * 0.83;
        k.live_face(vec2(1.38, 0.76), vec3(0.0, y, 0.652), Vec3::Z, 0.0, move |g| match g.study.soot_marks().get(i) {
            Some((s, d)) => Face { rows: vec![vec![Cell::Glyph(*s, 0), Cell::Glyph(Glyph::Arrow, *d as i32 * 90 - 90)]], fg: 0x14181A, bg: Some(0xD3DDD5) },
            None => Face::blank(Some(0xC3D0C8)) });
        if i > 0 { k.cube_b(vec3(1.4, 0.03, 0.03), 0.005, vec3(0.0, y + 0.415, 0.655), SLATE); }
        // crumbs of soot that arrive with each mark
        let g = k.group(Vec3::ZERO);
        k.on(g, |k| for j in 0..7u32 { let n = i as u32 * 31 + j; let e = k.ball(0.05, Vec3::ZERO, Mat::new(0x1C1E20)); k.pose(e, Transform::from_xyz((rnd(n) - 0.5) * 1.5, y - 0.36 + (rnd(n + 7) - 0.5) * 0.08, 0.66).with_scale(vec3(0.6 + rnd(n + 3), 0.5 + rnd(n + 4) * 0.6, 0.35))); });
        k.show(g, move |g| g.study.bellows as usize > i);
    }
    // cold grate with a growing heap
    k.cube_b(vec3(1.2, 0.85, 0.1), 0.03, vec3(0.0, 0.55, 0.58), IRON);
    k.cube_b(vec3(0.98, 0.62, 0.06), 0.02, vec3(0.0, 0.52, 0.62), VOID);
    for i in 0..5 { k.cube_b(vec3(0.05, 0.62, 0.06), 0.012, vec3(-0.4 + i as f32 * 0.2, 0.52, 0.66), STEEL); }
    let h = k.group(vec3(0.0, 0.05, 0.85));
    k.on(h, |k| { let e = k.ball(0.5, Vec3::ZERO, Mat::new(0x191B1D)); k.pose(e, Transform::from_scale(vec3(1.0, 0.45, 0.42))); for (x, s) in [(-0.42, 0.5), (0.4, 0.42), (0.1, 0.35)] { let e = k.ball(0.5, Vec3::ZERO, Mat::new(0x23262A)); k.pose(e, Transform::from_xyz(x, 0.0, 0.16).with_scale(vec3(s, s * 0.7, s))); } });
    k.anim(h, Anim::Scale(Vec3::splat(0.02)), |g| 1.0 - g.study.bellows as f32 / 3.0);
}

/// Bricked up since the thirties.
fn dumbwaiter(k: &mut Kit) {
    k.cube_b(vec3(1.3, 1.9, 0.12), 0.03, vec3(0.0, 2.2, 0.03), Mat::new(0x57453A));
    k.cube_b(vec3(1.06, 1.62, 0.1), 0.02, vec3(0.0, 2.2, 0.06), Mat::new(0x4E4A48));
    for r in 0..8u32 { let y = 1.5 + r as f32 * 0.2;
        let xs: &[(f32, f32)] = if r % 2 == 0 { &[(-0.35, 0.33), (0.0, 0.33), (0.35, 0.33)] } else { &[(-0.435, 0.16), (-0.175, 0.33), (0.175, 0.33), (0.435, 0.16)] };
        for (i, (x, w)) in xs.iter().enumerate() { let n = r * 4 + i as u32; k.cube_b(vec3(*w, 0.17, 0.1), 0.018, vec3(*x, y, 0.09 + rnd(n + 60) * 0.03), BRICKS[(rnd(n + 30) * 3.99) as usize]); } }
    k.face(vec2(0.72, 0.4), vec3(0.0, 2.35, 0.17), Vec3::Z, Face::text("OUT OF\nORDER 1931", 0x3A2A20, Some(0xF0DFA8)), 0.0);
    let e = k.cube_b(vec3(0.2, 0.09, 0.02), 0.004, Vec3::ZERO, TAPE); rot(k, e, vec3(0.0, 2.57, 0.175), Quat::from_rotation_z(0.12));
}

/// Breakers, soot-coded, and the main knife switch below them.
fn switchboard(k: &mut Kit) {
    k.cube_b(vec3(2.7, 3.6, 0.3), 0.05, vec3(0.0, 2.2, 0.12), TEAL);
    k.cube_b(vec3(2.54, 3.44, 0.06), 0.02, vec3(0.0, 2.2, 0.27), Mat::new(0x3E7476));
    for x in [-0.6, 0.7] { k.pipe(0.07, &[vec3(x, 4.0, 0.14), vec3(x, 4.75, 0.14)], STEEL); }
    let face_z = Quat::from_rotation_x(FRAC_PI_2);
    let step = 78f32.to_radians();
    for i in 0..3usize {
        let g = k.group(vec3(-0.84 + i as f32 * 0.84, 2.98, 0.3));
        k.on(g, |k| {
            k.cube_b(vec3(0.76, 1.6, 0.1), 0.03, vec3(0.0, 0.0, 0.04), BEIGE);
            k.cube_b(vec3(0.62, 0.6, 0.06), 0.02, vec3(0.0, 0.44, 0.1), BRASS);
            k.live_face(vec2(0.52, 0.52), vec3(0.0, 0.44, 0.132), Vec3::Z, 0.0, move |g| Face::glyph(g.study.breaker_glyph[i], 0x1A2226, Some(0xF1EBDA)));
            // three detents: left, up, right
            let c = vec3(0.0, -0.46, 0.1);
            let e = k.cyl(0.35, 0.05, Vec3::ZERO, DARK); rot(k, e, c, face_z);
            for d in 0..3u8 { let a = (d as f32 - 1.0) * step; let e = k.cyl(0.05, 0.05, Vec3::ZERO, Mat::new(0x4A3A22)); rot(k, e, c + vec3(a.sin() * 0.285, a.cos() * 0.285, 0.02), face_z);
                k.glow(e, AMBER, move |g| on(g.study.breakers[i] == d) * 1.6); }
            let l = k.group(c);
            k.on(l, |k| { k.ball(0.11, vec3(0.0, 0.0, 0.05), IRON); k.cube_b(vec3(0.08, 0.2, 0.09), 0.02, vec3(0.0, 0.09, 0.1), STEEL); k.cube_b(vec3(0.15, 0.13, 0.2), 0.04, vec3(0.0, 0.155, 0.15), RED); });
            k.anim(l, Anim::RotZ(step), move |g| 1.0 - g.study.breakers[i] as f32);
        });
        k.prop(g, PropId::Breaker(i as u8));
    }
    let g = k.group(vec3(0.0, 1.27, 0.3));
    k.on(g, |k| {
        k.cube_b(vec3(2.36, 1.42, 0.1), 0.03, vec3(0.0, 0.0, 0.04), DARK);
        k.cube_b(vec3(1.0, 1.26, 0.08), 0.03, vec3(0.0, 0.0, 0.1), Mat::new(0xE9E4D6).satin());
        for x in [-0.27, 0.27] { for y in [-0.45, 0.45] { k.cube_b(vec3(0.17, 0.16, 0.16), 0.03, vec3(x, y, 0.2), COPPER); } let e = k.cyl(0.09, 0.2, Vec3::ZERO, COPPER); rot(k, e, vec3(x, 0.0, 0.2), Quat::from_rotation_z(FRAC_PI_2)); }
        let b = k.group_t(Transform::from_xyz(0.0, 0.0, 0.2).with_rotation(Quat::from_rotation_x(0.28)));
        k.on(b, |k| { for x in [-0.27, 0.27] { k.cube_b(vec3(0.08, 0.56, 0.05), 0.012, vec3(x, 0.28, 0.0), COPPER); } k.cube_b(vec3(0.72, 0.12, 0.12), 0.03, vec3(0.0, 0.54, 0.0), BRASS); k.cube_b(vec3(0.17, 0.17, 0.34), 0.04, vec3(0.0, 0.56, 0.1), RED); });
        k.anim(b, Anim::RotX(PI - 0.56), |g| on(power(g)));
        for (y, t, live) in [(0.36, "OFF", false), (-0.36, "ON", true)] { k.live_face(vec2(0.5, 0.34), vec3(-0.84, y, 0.1), Vec3::Z, 0.6, move |g| if power(g) == live { Face::text(t, 0x14181A, Some(if live { GREEN } else { AMBER })) } else { Face::text(t, 0x5B6A72, Some(0x1B2A30)) }); }
        k.face(vec2(0.56, 0.4), vec3(0.84, 0.36, 0.1), Vec3::Z, Face::text("MAIN", 0xF1EBDA, Some(0x9C3324)), 0.0);
        let e = k.cyl(0.17, 0.08, Vec3::ZERO, STEEL); rot(k, e, vec3(0.84, -0.3, 0.12), face_z);
        let e = k.ball(0.13, vec3(0.84, -0.3, 0.16), Mat::new(0x1E3A30)); k.glow(e, GREEN, |g| on(power(g)) * 0.9);
    });
    k.prop(g, PropId::MainSwitch);
}

fn wall_display(k: &mut Kit) {
    k.cube_b(vec3(2.6, 1.12, 0.3), 0.06, vec3(0.0, 0.0, 0.16), DARK);
    k.cube_b(vec3(2.4, 0.92, 0.04), 0.012, vec3(0.0, 0.0, 0.31), BRASS);
    k.cube_b(vec3(2.32, 0.84, 0.04), 0.012, vec3(0.0, 0.0, 0.32), VOID);
    k.live_face(vec2(2.26, 0.78), vec3(0.0, 0.0, 0.342), Vec3::Z, 1.6, |g| if power(g) { Face::text(format!("{:02}:{:02}", g.study.target.0, g.study.target.1), AMBER, Some(0x120B04)) } else { Face::text("88:88", 0x11191B, Some(0x0B1214)) });
    for x in [-1.0, 1.0] { k.cube(vec3(0.12, 0.3, 0.1), vec3(x, 0.66, 0.08), STEEL); }
}

fn terminal_desk(k: &mut Kit) {
    k.model("office_desk", Vec3::ZERO, 0.0, 1.0);
    let t = k.group(Vec3::ZERO);
    k.on(t, |k| {
        let c = k.group_t(Transform::from_xyz(-0.2, 1.01, -0.05).with_rotation(Quat::from_rotation_y(0.3)).with_scale(Vec3::splat(1.18)));
        k.on(c, |k| {
            k.model("crt_monitor", Vec3::ZERO, 0.0, 1.0);
            k.live_face(vec2(0.95, 0.7), vec3(0.0, 0.65, 0.52), Vec3::Z, 0.7, |g| if !power(g) { Face::blank(Some(0x0C1517)) } else if g.study.terminal_ok { Face { rows: vec![vec![Cell::Glyph(Glyph::Check, 0)], vec![Cell::Text("ACCESS".into())]], fg: 0x06140E, bg: Some(0x3FD594) } } else { Face::text("ARCHIVE\nCODE?\n> ______", GREEN, Some(0x06201A)) });
        });
        k.cube_b(vec3(0.95, 0.07, 0.34), 0.02, vec3(0.05, 1.05, 0.6), BEIGE);
        for r in 0..3 { for i in 0..9 { k.cube_b(vec3(0.08, 0.04, 0.075), 0.012, vec3(-0.33 + i as f32 * 0.095, 1.1, 0.51 + r as f32 * 0.09), if (i + r * 2) % 7 == 0 { Mat::new(0x4E8A86) } else { PAPER }); } }
    });
    k.prop(t, PropId::Terminal);
    k.model("beige_pc", vec3(0.92, 1.01, -0.05), 12.0, 0.72);
    k.model("coffee_mug", vec3(-1.1, 1.01, 0.3), 30.0, 1.0);
    k.model("office_chair", vec3(0.7, 0.05, 1.75), 205.0, 0.95);
}

fn printer(k: &mut Kit) {
    k.cube_b(vec3(1.56, 0.9, 0.95), 0.05, vec3(0.0, 0.5, 0.0), SLATE);
    k.cube_b(vec3(1.66, 0.09, 1.05), 0.03, vec3(0.0, 0.98, 0.0), MINT);
    for y in [0.28, 0.68] { k.cube_b(vec3(1.36, 0.34, 0.04), 0.012, vec3(0.0, y, 0.48), Mat::new(0x6E7E85)); k.cube_b(vec3(0.3, 0.06, 0.06), 0.02, vec3(0.45, y, 0.52), BRASS); }
    k.model("dot_matrix_printer", vec3(0.0, 1.02, 0.0), 0.0, 1.25);
    let e = k.ball(0.05, vec3(0.6, 1.42, 0.5), Mat::new(0x1E3A30)); k.glow(e, GREEN, |g| on(power(g)) * 1.2);
    // fanfold memo, unrolls when the power returns
    let s = k.group(vec3(-0.17, 1.12, 0.56));
    k.on(s, |k| {
        k.cube_b(vec3(0.84, 0.96, 0.015), 0.004, vec3(0.0, -0.48, 0.0), PAPER);
        k.live_face(vec2(0.78, 0.86), vec3(0.0, -0.5, 0.01), Vec3::Z, 0.15, |g| Face::text(if g.study.printer_read { "MEMO\nCODE:\n3 + 3" } else { "MEMO\n..." }, 0x23484A, Some(0xE6F2E8)));
    });
    k.anim(s, Anim::Scale(vec3(1.0, 0.03, 1.0)), |g| 1.0 - on(power(g)));
    k.show(s, power);
    let h = k.group(vec3(-0.17, 0.05, 0.72));
    k.on(h, |k| for i in 0..4 { let e = k.cube_b(vec3(0.84, 0.025, 0.34), 0.006, Vec3::ZERO, if i % 2 == 0 { PAPER } else { Mat::new(0xBFDCCB) }); rot(k, e, vec3(0.02 * i as f32, 0.02 + i as f32 * 0.035, 0.0), Quat::from_rotation_x(if i % 2 == 0 { 0.06 } else { -0.06 })); });
    k.show(h, |g| g.study.printer_read);
}

/// Museum ticket validator, jammed since opening day.
fn card_reader(k: &mut Kit) {
    k.cube_b(vec3(1.2, 2.45, 0.66), 0.07, vec3(0.0, 1.24, 0.0), BEIGE);
    k.cube_b(vec3(1.26, 0.2, 0.72), 0.04, vec3(0.0, 0.12, 0.0), DARK);
    k.cube_b(vec3(1.0, 0.5, 0.05), 0.02, vec3(0.0, 2.1, 0.33), TEAL);
    k.face(vec2(0.92, 0.42), vec3(0.0, 2.1, 0.357), Vec3::Z, Face::text("TICKETS", 0xF3EAD3, Some(0x2C5C60)), 0.1);
    k.cube_b(vec3(0.96, 0.44, 0.14), 0.04, vec3(0.0, 1.5, 0.36), BRASS);
    k.cube_b(vec3(0.76, 0.16, 0.06), 0.02, vec3(0.0, 1.5, 0.42), VOID);
    // the ticket, further out with every tug
    let t = k.group_t(Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_x(0.16)));
    k.on(t, |k| { let s = k.group(vec3(0.0, 0.0, 0.17)); k.on(s, |k| {
        k.cube_b(vec3(0.6, 0.03, 0.8), 0.008, vec3(0.0, 0.0, 0.05), Mat::new(0xF0B9A0));
        for i in 0..5 { k.cube_b(vec3(0.07, 0.034, 0.06), 0.005, vec3(-0.24 + i as f32 * 0.12, 0.0, 0.47), Mat::new(0xF0B9A0)); }
        k.live_face(vec2(0.54, 0.5), vec3(0.0, 0.016, 0.17), Vec3::Y, 0.0, |g| if g.study.reader_tugs >= 3 { let p = g.study.punch_order; Face::text(format!("{} {} {} {}", p[0], p[1], p[2], p[3]), 0x4A2A22, Some(0xF7D2BF)) } else { Face::glyph(Glyph::Ticket, 0x4A2A22, Some(0xF7D2BF)) });
    }); k.anim(s, Anim::Move(vec3(0.0, 0.0, 0.19)), |g| g.study.reader_tugs as f32); });
    // one lamp per tug
    for i in 0..3u8 { let e = k.cyl(0.055, 0.06, Vec3::ZERO, Mat::new(0x5A5040)); rot(k, e, vec3(-0.2 + i as f32 * 0.2, 1.13, 0.35), Quat::from_rotation_x(FRAC_PI_2)); k.glow(e, AMBER, move |g| on(g.study.reader_tugs > i) * 1.4); }
    // floppy slots
    for y in [0.86, 0.62] { k.cube_b(vec3(0.8, 0.19, 0.05), 0.02, vec3(0.0, y, 0.33), SLATE); k.cube_b(vec3(0.62, 0.045, 0.04), 0.01, vec3(0.0, y + 0.02, 0.35), VOID); }
    k.cube_b(vec3(0.44, 0.05, 0.3), 0.012, vec3(0.0, 0.88, 0.42), Mat::new(0x2F6E9A).satin());
}

fn exit_lever(k: &mut Kit) {
    let face_z = Quat::from_rotation_x(FRAC_PI_2);
    k.cube_b(vec3(1.2, 1.9, 0.14), 0.05, vec3(0.0, 1.75, 0.06), Mat::new(0xD9982F).satin());
    k.cube_b(vec3(1.0, 1.7, 0.08), 0.03, vec3(0.0, 1.75, 0.13), SLATE);
    for i in [0, 2, 4, 6] { for x in [-0.54, 0.54] { k.cube_b(vec3(0.11, 0.2, 0.03), 0.006, vec3(x, 0.98 + i as f32 * 0.255, 0.135), DARK); } }
    k.cube_b(vec3(0.24, 1.3, 0.06), 0.02, vec3(0.0, 1.7, 0.17), VOID);
    // hub with the empty square socket
    let e = k.cyl(0.3, 0.2, Vec3::ZERO, BRASS); rot(k, e, vec3(0.0, 1.7, 0.26), face_z);
    let s = k.group(vec3(0.0, 1.7, 0.36));
    k.on(s, |k| { k.cube_b(vec3(0.27, 0.27, 0.03), 0.008, Vec3::ZERO, COPPER); k.cube_b(vec3(0.19, 0.19, 0.04), 0.006, vec3(0.0, 0.0, 0.005), VOID); });
    k.show(s, |g| !g.study.handle_fitted);
    let l = k.group_t(Transform::from_xyz(0.0, 1.7, 0.36).with_rotation(Quat::from_rotation_x(0.45)));
    k.on(l, |k| { k.cube_b(vec3(0.24, 0.24, 0.24), 0.04, Vec3::ZERO, STEEL); k.cyl(0.07, 0.75, vec3(0.0, 0.4, 0.0), STEEL);
        let w = k.ring(0.25, 0.065, Vec3::ZERO, RED); rot(k, w, vec3(0.0, 0.88, 0.0), face_z); k.cube_b(vec3(0.46, 0.07, 0.07), 0.02, vec3(0.0, 0.88, 0.0), RED); k.cube_b(vec3(0.07, 0.46, 0.07), 0.02, vec3(0.0, 0.88, 0.0), RED); });
    k.anim(l, Anim::RotX(1.75), |g| on(g.study.levers[Era::Archivist.idx()].is_some()));
    k.show(l, |g| g.study.handle_fitted);
    // status lamp: colour, and a tick or an hourglass
    k.cube_b(vec3(0.62, 0.56, 0.2), 0.05, vec3(0.0, 3.02, 0.1), DARK);
    k.live_face(vec2(0.46, 0.4), vec3(0.0, 3.02, 0.205), Vec3::Z, 0.6, |g| if g.study.levers_live() || g.study.done { Face::glyph(Glyph::Check, 0x06140E, Some(GREEN)) } else if g.study.handle_fitted { Face::glyph(Glyph::Hourglass, AMBER, Some(0x1C140A)) } else { Face::glyph(Glyph::Lever, 0x6A5530, Some(0x14100A)) });
    let e = k.cyl(0.12, 0.14, vec3(0.0, 3.36, 0.12), Mat::new(0x8A5A2A)); k.glow(e, AMBER, |g| 0.35 + on(g.study.levers_live()) * 1.6);
}

/// Loft hatch in a surviving scrap of ceiling. Ajar when both levers are live, open with its ladder when done.
fn hatch(k: &mut Kit) {
    let joist = Mat::new(0x6B5138);
    for x in [-0.72, 0.72] { k.cube_b(vec3(0.2, 0.2, 1.15), 0.03, vec3(x, 0.05, 0.57), joist); }
    for z in [0.09, 1.08] { k.cube_b(vec3(1.6, 0.18, 0.16), 0.03, vec3(0.0, 0.05, z), joist); }
    for (x, z) in [(-0.9, 0.35), (0.93, 0.6), (-0.88, 0.8)] { k.cube_b(vec3(0.3, 0.09, 0.4), 0.03, vec3(x, 0.02, z), Mat::new(0xA3ADA8)); }
    let l = k.group(vec3(0.0, 0.05, 0.18));
    k.on(l, |k| { k.cube_b(vec3(1.2, 0.08, 0.8), 0.02, vec3(0.0, 0.0, 0.41), Mat::new(0x8C6B49)); for z in [0.18, 0.62] { k.cube_b(vec3(1.0, 0.05, 0.09), 0.015, vec3(0.0, 0.05, z), joist); } k.ring(0.1, 0.025, vec3(0.0, 0.08, 0.41), BRASS); });
    k.anim(l, Anim::RotX(1.6), |g| if g.study.done { 1.0 } else { on(g.study.levers_live()) * 0.16 });
    let d = k.group(vec3(0.0, 1.0, 0.5));
    k.on(d, |k| { for x in [-0.32, 0.32] { k.cube_b(vec3(0.09, 2.6, 0.09), 0.02, vec3(x, -1.2, 0.0), OAK); } for i in 0..7 { k.cube_b(vec3(0.62, 0.07, 0.07), 0.015, vec3(0.0, -2.3 + i as f32 * 0.36, 0.0), OAK); } });
    k.anim(d, Anim::Move(vec3(0.0, -1.1, 0.0)), |g| on(g.study.done)); k.show(d, |g| g.study.done);
    let e = k.light(vec3(0.0, 0.5, 0.6), 0xFFD28A, 120_000.0, 4.0); k.show(e, |g| g.study.levers_live() || g.study.done);
}

/// Pneumatic outlet, unchanged since 1924 apart from the verdigris.
fn tube(k: &mut Kit) {
    let f = Quat::from_rotation_x(FRAC_PI_2);
    let old = Mat::new(0x5F9184).metal();
    k.cyl(0.27, 1.1, vec3(0.0, 4.45, 0.0), old); k.cyl(0.24, 1.0, vec3(0.0, 3.4, 0.0), Mat::new(0xBFE3DC).satin().alpha(0.35)); k.cyl(0.27, 0.8, vec3(0.0, 2.55, 0.0), old);
    for y in [4.95, 3.92, 2.9, 2.3] { k.cyl(0.35, 0.13, vec3(0.0, y, 0.0), BRASS); }
    k.ball(0.37, vec3(0.0, 1.95, 0.0), old);
    let e = k.cyl(0.33, 0.5, Vec3::ZERO, old); rot(k, e, vec3(0.0, 1.88, 0.25), f);
    let e = k.ring(0.35, 0.085, Vec3::ZERO, BRASS); rot(k, e, vec3(0.0, 1.88, 0.5), f);
    let e = k.cyl(0.29, 0.02, Vec3::ZERO, VOID); rot(k, e, vec3(0.0, 1.88, 0.505), f);
    let e = k.cyl(0.19, 0.3, Vec3::ZERO, COPPER); rot(k, e, vec3(0.0, 1.85, 0.45), f);
    k.cyl(0.2, 1.6, vec3(0.0, 0.8, 0.0), DARK); k.cyl(0.34, 0.12, vec3(0.0, 0.08, 0.0), IRON);
}

fn blueprint(k: &mut Kit) {
    for x in [-0.72, 0.72] { let e = k.cube_b(vec3(0.09, 1.25, 0.09), 0.02, Vec3::ZERO, STEEL); rot(k, e, vec3(x, 0.6, -0.1), Quat::from_rotation_x(-0.3)); let e = k.cube_b(vec3(0.08, 1.05, 0.08), 0.02, Vec3::ZERO, STEEL); rot(k, e, vec3(x, 0.5, -0.5), Quat::from_rotation_x(0.35)); }
    let b = k.group_t(Transform::from_xyz(0.0, 0.88, 0.0).with_rotation(Quat::from_rotation_x(-0.5)));
    k.on(b, |k| {
        k.cube_b(vec3(2.12, 1.36, 0.09), 0.03, Vec3::ZERO, MINT);
        k.cube_b(vec3(1.98, 1.22, 0.03), 0.01, vec3(0.0, 0.0, 0.045), Mat::new(0x2A5C88));
        k.face(vec2(1.7, 0.2), vec3(0.0, 0.48, 0.062), Vec3::Z, Face::text("SHARED BLUEPRINT", 0xCFE6F2, Some(0x2A5C88)), 0.0);
        for i in 0..8usize { let c = vec3(-0.69 + (i % 4) as f32 * 0.46, 0.13 - (i / 4) as f32 * 0.46, 0.062);
            k.cube_b(vec3(0.43, 0.43, 0.012), 0.003, c, Mat::new(0xA9CDE0));
            k.live_face(vec2(0.4, 0.4), c + Vec3::Z * 0.006, Vec3::Z, 0.0, move |g| match STAMPS[g.stamps[i] as usize % STAMPS.len()] { Some(s) => Face::glyph(s, 0xF4F1E4, Some(0x22507A)), None => Face::blank(Some(0x2F6595)) }); }
        k.cube_b(vec3(2.0, 0.07, 0.16), 0.02, vec3(0.0, -0.72, 0.08), STEEL);
        for (x, m) in [(-0.6, RED), (-0.3, Mat::new(0x2F6E9A)), (0.5, PAPER)] { k.cube_b(vec3(0.24, 0.055, 0.06), 0.02, vec3(x, -0.66, 0.1), m); }
    });
}

/// A flat goose cut from a box, facing +x.
fn cardboard_goose(k: &mut Kit, pos: Vec3, yaw: f32, scale: f32) {
    let g = k.group_t(Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(scale)));
    k.on(g, |k| {
        k.cube_b(vec3(0.62, 0.34, 0.05), 0.015, vec3(0.0, 0.42, 0.0), CARD);
        let e = k.cube_b(vec3(0.26, 0.2, 0.05), 0.015, Vec3::ZERO, CARD); rot(k, e, vec3(-0.36, 0.54, 0.0), Quat::from_rotation_z(-0.6));
        k.cube_b(vec3(0.13, 0.5, 0.05), 0.015, vec3(0.25, 0.7, 0.0), CARD); k.cube_b(vec3(0.27, 0.2, 0.05), 0.015, vec3(0.3, 0.98, 0.0), CARD);
        k.cube_b(vec3(0.2, 0.08, 0.055), 0.012, vec3(0.5, 0.95, 0.0), Mat::new(0xE07A30));
        k.ball(0.035, vec3(0.34, 1.01, 0.03), DARK);
        for x in [-0.1, 0.12] { k.cube_b(vec3(0.05, 0.28, 0.05), 0.01, vec3(x, 0.14, 0.0), CARD_DARK); }
        k.cube_b(vec3(0.55, 0.03, 0.3), 0.008, vec3(0.0, 0.02, 0.0), CARD_DARK);
        k.taper(0.0, 0.11, 0.24, vec3(0.28, 1.19, 0.0), Mat::new(0x4E8A86));
    });
}
fn goose_party(k: &mut Kit) {
    // the clean circle of a goose that has not moved in seventy years
    k.cyl(0.95, 0.012, Vec3::ZERO, Mat::new(0x7C8C88)); k.cyl(0.74, 0.016, Vec3::ZERO, Mat::new(0x2F5559));
    let g = k.group(Vec3::ZERO);
    k.on(g, |k| {
        k.model("goose", Vec3::ZERO, 40.0, 1.15);
        let q = k.group_t(Transform::from_rotation(Quat::from_rotation_y(40f32.to_radians())).with_scale(Vec3::splat(1.15)));
        k.on(q, |k| {
            let h = k.taper(0.0, 0.16, 0.38, Vec3::ZERO, CARD); rot(k, h, vec3(0.03, 1.36, 0.36), Quat::from_rotation_z(-0.18)); k.ball(0.055, vec3(0.07, 1.56, 0.36), RED);
            for i in 0..12u32 { let e = k.ball(0.06, Vec3::ZERO, Mat::new(0x9AA5A2)); k.pose(e, Transform::from_xyz((rnd(i + 300) - 0.5) * 0.36, 0.855 - 0.12 * (rnd(i + 300) - 0.5).abs(), -0.35 + rnd(i + 320) * 0.4).with_scale(vec3(1.2, 0.3, 1.0))); }
        });
    });
    k.anim(g, Anim::RotY(0.35), |g| on(g.goose_honks % 2 == 1)); k.anim(g, Anim::RotZ(0.1), |g| on(g.goose_honks % 2 == 1));
    k.prop(g, PropId::Goose);
    // guests, cake and banner, all corrugated
    cardboard_goose(k, vec3(-1.25, 0.0, 0.55), -0.35, 1.0); cardboard_goose(k, vec3(0.6, 0.0, -1.25), PI + 0.5, 0.92);
    k.cube_b(vec3(0.62, 0.42, 0.62), 0.02, vec3(0.95, 0.21, 0.5), CARD); k.cube_b(vec3(0.64, 0.02, 0.14), 0.005, vec3(0.95, 0.425, 0.5), TAPE);
    k.cyl(0.24, 0.16, vec3(0.95, 0.51, 0.5), CARD_DARK); k.cyl(0.25, 0.04, vec3(0.95, 0.61, 0.5), Mat::new(0xF0DCC0)); k.cyl(0.15, 0.13, vec3(0.95, 0.69, 0.5), CARD_DARK); k.cyl(0.16, 0.035, vec3(0.95, 0.77, 0.5), Mat::new(0xF0DCC0));
    for a in 0..3 { let t = a as f32 * 2.1; let (x, z) = (0.95 + t.sin() * 0.08, 0.5 + t.cos() * 0.08); k.cyl(0.018, 0.13, vec3(x, 0.85, z), MINT); k.ball(0.03, vec3(x, 0.94, z), Mat::new(0xFFB23E).glow(3.0)); }
    let s = k.group_t(Transform::from_xyz(-0.35, 0.0, 1.35).with_rotation(Quat::from_rotation_y(PI / 4.0)));
    k.on(s, |k| { for x in [-0.4, 0.4] { k.cube_b(vec3(0.06, 0.55, 0.05), 0.01, vec3(x, 0.27, -0.03), CARD_DARK); }
        let p = k.group_t(Transform::from_xyz(0.0, 0.52, 0.0).with_rotation(Quat::from_rotation_x(-0.25) * Quat::from_rotation_z(0.05)));
        k.on(p, |k| { k.cube_b(vec3(1.16, 0.46, 0.04), 0.012, Vec3::ZERO, CARD); k.face(vec2(1.06, 0.38), vec3(0.0, 0.0, 0.022), Vec3::Z, Face::text("HAPPY 70TH\nGOOSE", 0x3A2A20, Some(0xD6A46A)), 0.0); }); });
    for i in 0..22u32 { let a = rnd(i + 700) * 6.3; let r = 0.8 + rnd(i + 720); let e = k.cube_b(vec3(0.09, 0.012, 0.06), 0.003, Vec3::ZERO, [CARD, Mat::new(0xE3A535), MINT, RED][(i % 4) as usize]); rot(k, e, vec3(a.cos() * r, 0.012, a.sin() * r), Quat::from_rotation_y(a * 3.0)); }
}

fn clutter(k: &mut Kit) {
    k.model("server_rack", vec3(-4.45, 0.0, 4.2), 90.0, 1.0);
    for i in 0..8u32 { let e = k.cube_b(vec3(0.03, 0.05, 0.09), 0.008, vec3(-3.9, 0.9 + (i / 2) as f32 * 0.5, 3.86 + (i % 2) as f32 * 0.14), Mat::new(0x274038)); k.glow(e, if i % 3 == 0 { AMBER } else { GREEN }, |g| on(power(g)) * 4.0); }
    k.model("filing_cabinet", vec3(-4.55, 0.05, 0.6), 90.0, 0.88);
    k.model("floppy_box", vec3(-4.5, 1.72, 0.6), 100.0, 0.8);
    k.model("water_cooler", vec3(-2.9, 0.05, 4.45), 45.0, 0.85);
    k.model("cardboard_box", vec3(-3.95, 0.05, -0.75), 75.0, 0.95);
    k.model("cardboard_box", vec3(-3.0, 0.05, -1.35), 20.0, 0.75);
    k.model("overhead_projector", vec3(3.5, 0.05, -1.4), 60.0, 0.95);
    k.model("dead_plant", vec3(4.5, 0.05, -2.7), 0.0, 1.0);
    k.model("trash_can", vec3(-0.75, 0.05, -2.7), 0.0, 0.9);
    k.model("cardboard_box", vec3(4.3, 0.05, 0.6), 100.0, 1.0);
    k.model("cardboard_box", vec3(-0.6, 0.05, 4.4), 8.0, 0.95);
    k.model("fan", vec3(0.95, 0.05, 4.4), 30.0, 0.85);
    // cables that nobody has labelled
    k.pipe(0.03, &[vec3(-3.9, 0.08, 3.9), vec3(-3.0, 0.08, 3.2), vec3(-3.2, 0.08, 1.8), vec3(-2.6, 0.08, 0.4), vec3(-2.3, 0.08, -1.2), vec3(-3.1, 0.08, -3.4)], Mat::new(0x20343A));
    k.pipe(0.025, &[vec3(3.3, 0.08, -1.6), vec3(2.4, 0.08, -2.2), vec3(2.6, 0.08, -3.2), vec3(1.3, 0.08, -4.7)], Mat::new(0xC8703F));
    for (i, (x, z)) in [(-2.1, 2.9), (1.8, -2.4), (2.3, 0.4), (-1.6, -1.7)].into_iter().enumerate() { let e = k.cube_b(vec3(0.32, 0.012, 0.42), 0.003, Vec3::ZERO, PAPER); rot(k, e, vec3(x, 0.055, z), Quat::from_rotation_y(i as f32 * 1.3 + 0.4)); }
}
