//! Chapter 3, 1924: the Curator's rooftop observatory at sunset.
use crate::{face::{Cell, Face}, kit::*, palette::palette, sim::*};
use bevy::{light::NotShadowCaster, prelude::*};
use std::{f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU}, sync::Mutex};

const PLUM: Mat = Mat::new(0x6B3F5C);
const PLUM_DARK: Mat = Mat::new(0x4A2A44);
const MAUVE: Mat = Mat::new(0xA46C88);
const NIGHT: Mat = Mat::new(0x3A2440);
const PARCH: Mat = Mat::new(0xF3E6C8);
const OCHRE: Mat = Mat::new(0xC98B3A);
const APRICOT: u32 = 0xF89C5A;
const AMBER: u32 = 0xFFB43C;
/// Lamp colour: deep enough to stay orange after tone mapping.
const LAMP: u32 = 0xFF7A12;
const INK: u32 = 0x3A2033;

/// Disc or drum whose axis points along `n`.
fn disc(k: &mut Kit, r: f32, h: f32, pos: Vec3, n: Vec3, m: Mat) -> Entity { let e = k.cyl(r, h, pos, m); k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_arc(Vec3::Y, n))) }
/// Ring whose hole points along `n`.
fn hoop(k: &mut Kit, r: f32, tube: f32, pos: Vec3, n: Vec3, m: Mat) -> Entity { let e = k.ring(r, tube, pos, m); k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_arc(Vec3::Y, n))) }
/// Straight rod without end caps.
fn rod(k: &mut Kit, r: f32, a: Vec3, b: Vec3, m: Mat) -> Entity { let d = b - a; let e = k.cyl(r, d.length(), Vec3::ZERO, m); k.pose(e, Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)))) }
/// Turns a 0..8 dial position into a continuous step count, so 7 -> 0 is one step onward instead of seven back.
fn unwrap8(f: impl Fn(&Game) -> u8 + Send + Sync + 'static) -> impl Fn(&Game) -> f32 + Send + Sync + 'static {
    let state: Mutex<Option<i32>> = Mutex::new(None);
    move |g| { let v = f(g) as i32; let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
        let n = match *s { None => v, Some(old) => old + (v - old + 4).rem_euclid(8) - 4 }; *s = Some(n); n as f32 }
}
fn lerp_hex(stops: &[u32], t: f32) -> u32 {
    let x = t.clamp(0.0, 0.999) * (stops.len() - 1) as f32; let (i, f) = (x as usize, x.fract());
    let c = |s: u32| { let (a, b) = ((stops[i] >> s & 255) as f32, (stops[i + 1] >> s & 255) as f32); ((a + (b - a) * f) as u32) << s };
    c(16) | c(8) | c(0)
}
fn key_live(g: &Game) -> bool { g.obs.fuse_on && !g.obs.done }

pub fn build(k: &mut Kit) {
    let p = palette(Chapter::Observatory, Era::Curator);
    k.shell(Mat::new(p.floor), Mat::new(p.wall), Mat::new(p.second));
    floor(k);
    walls(k);
    slit(k);
    vault(k);
    vault_dial(k);
    orrery(k);
    dome_floor(k);
    telescope(k);
    phone(k);
    small_props(k);
    furniture(k);
    k.light(vec3(-3.2, 3.2, -1.5), 0xFF9A55, 260_000.0, 9.0);
    k.light(vec3(1.5, 3.4, -2.6), 0xFFC98A, 160_000.0, 7.0);
    k.light(vec3(-2.6, 2.6, 3.6), 0xFFB870, 90_000.0, 6.0);
}

fn floor(k: &mut Kit) {
    for i in 0..6 { for j in 0..6 {
        let c = [0xB8986E, 0xAC8A62, 0xC2A47A][(i * 2 + j * 5 + i * j) % 3];
        k.cube_b(vec3(1.68, 0.05, 1.68), 0.02, vec3(-4.25 + i as f32 * 1.7, 0.01, -4.25 + j as f32 * 1.7), Mat::new(c));
    } }
}

fn walls(k: &mut Kit) {
    k.on_wall(WallSide::BackZ, |k| {
        k.cube_b(vec3(9.9, 1.0, 0.1), 0.03, vec3(0.05, 0.55, -4.96), PLUM);
        k.cube_b(vec3(9.9, 0.1, 0.2), 0.03, vec3(0.05, 1.08, -4.92), BRASS);
        k.cube_b(vec3(10.0, 0.2, 0.3), 0.05, vec3(0.05, 4.88, -4.87), PLUM_DARK);
        k.cube_b(vec3(10.0, 0.07, 0.36), 0.02, vec3(0.05, 4.74, -4.86), BRASS);
        // Dome ribs: a sunburst of plaster ribs behind the vault.
        let c = vec3(1.5, 2.35, -4.98);
        for i in 0..14 {
            let a = TAU * (i as f32 + 0.5) / 14.0; let d = vec3(a.cos(), a.sin(), 0.0);
            let tx = if d.x > 0.0 { 3.45 / d.x } else { -6.4 / d.x }; let ty = if d.y > 0.0 { 2.3 / d.y } else { -1.2 / d.y };
            let far = tx.min(ty); if far > 2.4 { rod(k, 0.085, c + d * 2.2, c + d * far, MAUVE); for r in [2.95f32, 4.6] { if r < far { k.ball(0.11, c + d * r, BRASS); } } }
        }
        for r in [2.95f32, 4.6] { arc(k, c, r, |v| v.y < 4.7 && v.y > 1.15 && v.x > -4.9 && v.x < 4.9); }
    });
    k.on_wall(WallSide::BackX, |k| {
        k.cube_b(vec3(0.1, 1.0, 9.9), 0.03, vec3(-4.96, 0.55, 0.05), PLUM);
        k.cube_b(vec3(0.2, 0.1, 9.9), 0.03, vec3(-4.92, 1.08, 0.05), BRASS);
        k.cube_b(vec3(0.3, 0.2, 10.0), 0.05, vec3(-4.87, 4.88, 0.05), PLUM_DARK);
        k.cube_b(vec3(0.36, 0.07, 10.0), 0.02, vec3(-4.86, 4.74, 0.05), BRASS);
        // Meridian ribs bowing away from the slit.
        for (i, s) in [1.0f32, 2.3, 3.9, 5.6].into_iter().enumerate() { for side in [-1.0f32, 1.0] {
            let pts: Vec<Vec3> = (0..=8).map(|j| { let t = j as f32 / 8.0; vec3(-4.98, 1.12 + 3.6 * t, -1.5 + side * (1.35 + s * (t * FRAC_PI_2 * 0.72).cos() * 0.95)) }).filter(|v| v.z.abs() < 4.95).collect();
            if i > 0 { for w in pts.windows(2) { rod(k, 0.085, w[0], w[1], MAUVE); k.ball(0.085, w[1], MAUVE); } if let Some(q) = pts.get(4) { k.ball(0.11, *q, BRASS); } }
        } }
    });
}
fn arc(k: &mut Kit, c: Vec3, r: f32, keep: impl Fn(Vec3) -> bool) {
    let n = 48;
    let at = |i: i32| { let a = TAU * i as f32 / n as f32; c + vec3(a.cos(), a.sin(), 0.0) * r };
    for i in 0..n { if keep(at(i)) && keep(at(i + 1)) { rod(k, 0.05, at(i), at(i + 1), MAUVE); } }
}

/// The dome slit on BackX: arched sunset behind two louvred brass shutters that slide apart with the aperture.
fn slit(k: &mut Kit) {
    const CZ: f32 = -1.5; const R: f32 = 1.3; const BASE: f32 = 1.3; const SPRING: f32 = 3.25;
    let half = |y: f32| if y > SPRING { (R * R - (y - SPRING).powi(2)).max(0.0).sqrt() } else { R };
    let sky = [0xFFE08A, 0xFFB956, 0xF98B4A, 0xE8636A, 0xB24E86, 0x6E3E86, 0x3E2C68];
    k.on_wall(WallSide::BackX, |k| {
        let n = 26; let h = (SPRING + R - BASE) / n as f32;
        for i in 0..n { let y = BASE + h * (i as f32 + 0.5); k.cube_b(vec3(0.04, h * 1.02, half(y) * 2.0), 0.0, vec3(-4.96, y, CZ), Mat::new(lerp_hex(&sky, i as f32 / n as f32)).glow(0.85)); }
        // sun, its reflection-striped halo, clouds, first stars
        disc(k, 0.62, 0.02, vec3(-4.93, 1.95, CZ), Vec3::X, Mat::new(0xFFC868).glow(1.4));
        disc(k, 0.46, 0.02, vec3(-4.915, 1.95, CZ), Vec3::X, Mat::new(0xFFF0B8).glow(2.6));
        for (y, z, w) in [(2.55, 0.35, 0.9), (2.75, -0.5, 1.1), (3.2, 0.5, 0.8), (1.98, 0.75, 0.7), (3.05, -0.7, 0.5)] { k.cube_b(vec3(0.03, 0.07, w), 0.012, vec3(-4.9, y, CZ + z), Mat::new(0xFFD0A0).glow(0.7)); }
        for (y, z) in [(4.1, 0.2), (3.9, -0.55), (4.3, -0.2), (3.75, 0.75), (3.55, 0.1)] { k.ball(0.03, vec3(-4.92, y, CZ + z), Mat::new(0xFFF4D8).glow(4.0)); }
        // rooftops of the town
        for (z, w, h) in [(-1.05, 0.42, 0.45), (-0.65, 0.36, 0.28), (-0.25, 0.42, 0.38), (0.2, 0.46, 0.22), (0.6, 0.34, 0.5), (1.02, 0.46, 0.32)] {
            k.cube_b(vec3(0.05, h, w), 0.0, vec3(-4.88, BASE + h / 2.0, CZ + z), PLUM_DARK);
            let roof = k.cube_b(vec3(0.05, w * 0.7, w * 0.7), 0.0, Vec3::ZERO, PLUM_DARK); k.pose(roof, Transform::from_xyz(-4.88, BASE + h, CZ + z).with_rotation(Quat::from_rotation_x(FRAC_PI_4)));
            k.cube_b(vec3(0.02, 0.07, 0.06), 0.0, vec3(-4.85, BASE + h * 0.6, CZ + z), Mat::new(AMBER).glow(3.0));
        }
        // shutters: closed they leave a sliver of evening, open they stack to either side
        for side in [-1.0f32, 1.0] {
            let g = k.group(Vec3::ZERO);
            k.anim(g, Anim::Move(Vec3::Z * side * 0.9), |g| g.obs.aperture_open as u8 as f32);
            k.on(g, |k| {
                let m = 13; let h = (SPRING + R - BASE) / m as f32;
                for i in 0..m { let y = BASE + h * (i as f32 + 0.5); let w = half(y + h * 0.3) - 0.42; if w < 0.1 { continue; }
                    let s = k.cube_b(vec3(0.07, h * 0.94, w), 0.02, Vec3::ZERO, if i % 2 == 0 { PLUM.satin() } else { MAUVE.satin() });
                    k.pose(s, Transform::from_xyz(-4.76, y, CZ + side * (0.42 + w / 2.0)).with_rotation(Quat::from_rotation_z(-0.18))); }
                k.cube_b(vec3(0.12, SPRING + R - BASE - 0.12, 0.1), 0.03, vec3(-4.72, (BASE + SPRING + R) / 2.0 - 0.05, CZ + side * 0.43), BRASS);
                k.ball(0.09, vec3(-4.62, 2.6, CZ + side * 0.43), BRASS);
            });
        }
        // frame
        let (a, b) = (R + 0.09, -4.8);
        for side in [-1.0, 1.0] { k.cube_b(vec3(0.4, SPRING - BASE, 0.18), 0.04, vec3(b, (SPRING + BASE) / 2.0, CZ + side * a), BRASS); }
        for i in 0..14 { let (t0, t1) = (PI * i as f32 / 14.0, PI * (i + 1) as f32 / 14.0); let q = |t: f32| vec3(b + 0.06, SPRING + t.sin() * a, CZ + t.cos() * a); k.pipe(0.1, &[q(t0), q(t1)], BRASS); }
        k.cube_b(vec3(0.6, 0.16, 5.0), 0.04, vec3(-4.72, BASE - 0.08, CZ), PLUM_DARK);
        k.cube_b(vec3(0.64, 0.06, 5.06), 0.02, vec3(-4.7, BASE + 0.02, CZ), BRASS);
    });
    // light the open slit throws across the room
    let glow = k.light(vec3(-3.6, 3.0, CZ), 0xFF8A3C, 700_000.0, 12.0); k.show(glow, |g| g.obs.aperture_open);
}

fn vault(k: &mut Kit) {
    let c = vec3(1.5, 2.35, -5.0);
    let z = |d: f32| c + Vec3::Z * d;
    k.on_wall(WallSide::BackZ, |k| {
        disc(k, 2.12, 0.3, z(0.12), Vec3::Z, PLUM_DARK.satin());
        hoop(k, 2.05, 0.17, z(0.28), Vec3::Z, BRASS);
        // treasure behind the door
        disc(k, 1.72, 0.06, z(0.27), Vec3::Z, Mat::new(0xD98A2A).glow(0.7));
        for (i, r) in [1.45f32, 1.1, 0.75].into_iter().enumerate() { hoop(k, r, 0.07, z(0.31), Vec3::Z, Mat::new(0xFFC24A).glow(0.8 + i as f32 * 0.6)); }
        disc(k, 0.6, 0.04, z(0.32), Vec3::Z, Mat::new(0xFFF0B8).glow(4.0));
        let l = k.light(z(1.3), 0xFFC040, 900_000.0, 9.0); k.show(l, |g| g.obs.done);
        // progress lamps along the crown of the frame
        for i in 0..observatory::VAULT_HITS {
            let a = (158.0 - i as f32 * 136.0 / 7.0).to_radians(); let q = z(0.42) + vec3(a.cos(), a.sin(), 0.0) * 2.05;
            disc(k, 0.17, 0.12, q, Vec3::Z, PLUM_DARK);
            let b = k.ball(0.125, q + Vec3::Z * 0.06, Mat::new(0x7A5A48).satin()); k.glow(b, LAMP, move |g| if g.obs.done || g.obs.hits > i { 2.2 } else { 0.0 });
        }
        // hinges
        for y in [-0.75f32, 0.75] { k.cube_b(vec3(0.55, 0.34, 0.3), 0.06, z(0.42) + vec3(-1.92, y, 0.0), COPPER); k.cyl(0.12, 0.5, z(0.55) + vec3(-1.85, y, 0.0), BRASS); }
        let door = k.group(z(0.42) + Vec3::X * -1.78);
        k.anim(door, Anim::RotY(-1.85), |g| g.obs.done as u8 as f32);
        k.on(door, |k| {
            let m = Vec3::X * 1.78;
            disc(k, 1.75, 0.26, m, Vec3::Z, PLUM.satin());
            hoop(k, 1.66, 0.12, m + Vec3::Z * 0.13, Vec3::Z, BRASS);
            disc(k, 1.5, 0.05, m + Vec3::Z * 0.14, Vec3::Z, NIGHT.satin());
            hoop(k, 1.5, 0.12, m - Vec3::Z * 0.15, Vec3::Z, COPPER); disc(k, 0.7, 0.12, m - Vec3::Z * 0.18, Vec3::Z, BRASS);
            for i in 0..16 { let a = TAU * (i as f32 + 0.5) / 16.0; k.ball(0.055, m + vec3(a.cos() * 1.66, a.sin() * 1.66, 0.24), COPPER); }
            for i in 0..8 { let a = TAU * i as f32 / 8.0; rod(k, 0.06, m + vec3(a.cos() * 0.7, a.sin() * 0.7, -0.18), m + vec3(a.cos() * 1.5, a.sin() * 1.5, -0.18), STEEL); }
            for i in 0..6u8 {
                let g = k.group(m + vec3((i % 3) as f32 * 0.86 - 0.86, 0.45 - (i / 3) as f32 * 0.9, 0.17));
                k.prop(g, PropId::VaultKey(i));
                k.on(g, |k| {
                    let rim = k.cube_b(vec3(0.83, 0.83, 0.1), 0.04, Vec3::ZERO, BRASS);
                    k.glow(rim, LAMP, |g| if key_live(g) && g.obs.presser() == Era::Curator { 1.8 } else { 0.0 });
                    k.cube_b(vec3(0.7, 0.7, 0.24), 0.05, vec3(0.0, 0.0, 0.08), PARCH.satin());
                    k.live_face(vec2(0.6, 0.6), vec3(0.0, 0.0, 0.2), Vec3::Z, 0.0, move |g| Face::glyph(g.obs.grid[i as usize], if g.obs.fuse_on { INK } else { 0x7D6572 }, Some(if g.obs.fuse_on { 0xFFF1CF } else { 0xCDB99A })));
                });
            }
        });
    });
}

fn vault_dial(k: &mut Kit) {
    let c = vec3(-2.35, 3.15, -4.98);
    k.on_wall(WallSide::BackZ, |k| {
        k.pipe(0.07, &[c + vec3(0.8, 0.0, 0.12), c + vec3(1.5, 0.0, 0.12), c + vec3(1.5, -0.5, 0.12), c + vec3(1.95, -0.5, 0.12)], COPPER);
        let g = k.group(c); k.prop(g, PropId::VaultDial);
        k.on(g, |k| {
            disc(k, 0.95, 0.2, Vec3::Z * 0.1, Vec3::Z, PLUM_DARK.satin());
            hoop(k, 0.9, 0.1, Vec3::Z * 0.2, Vec3::Z, BRASS);
            let lamp = hoop(k, 0.74, 0.05, Vec3::Z * 0.22, Vec3::Z, BRASS); k.glow(lamp, LAMP, |g| if g.obs.target_for(Era::Curator).is_some() { 2.2 } else { 0.0 });
            let d = disc(k, 0.72, 0.06, Vec3::Z * 0.2, Vec3::Z, PARCH.satin()); k.glow(d, LAMP, |g| if g.obs.target_for(Era::Curator).is_some() { 0.35 } else { 0.0 });
            for i in 0..12 { let a = TAU * i as f32 / 12.0; let d = vec3(a.sin(), a.cos(), 0.0); rod(k, 0.018, d * 0.58 + Vec3::Z * 0.235, d * 0.67 + Vec3::Z * 0.235, Mat::new(INK)); }
            k.live_face(vec2(0.98, 0.98), Vec3::Z * 0.24, Vec3::Z, 0.0, |g| match g.obs.target_for(Era::Curator) { Some(x) => Face::glyph(x, INK, None), None => Face::blank(None) });
            // small crown and two bells
            for x in [-0.32f32, 0.32] { let b = k.ball(0.17, vec3(x, 1.02, 0.12), BRASS); k.glow(b, LAMP, |g| if g.obs.target_for(Era::Curator).is_some() { 1.6 } else { 0.0 }); }
            k.cube_b(vec3(0.16, 0.24, 0.16), 0.04, vec3(0.0, 1.04, 0.12), COPPER);
        });
    });
}

/// Centre of the orrery table.
const ORRERY: Vec3 = vec3(-1.15, 0.0, 1.0);
fn orrery(k: &mut Kit) {
    let g = k.group(ORRERY);
    k.on(g, |k| {
        for (r, h, y, m) in [(1.5, 0.16, 0.08, PLUM_DARK), (1.25, 0.14, 0.22, OCHRE)] { k.cyl(r, h, vec3(0.0, y, 0.0), m); }
        k.taper(0.6, 0.95, 0.5, vec3(0.0, 0.52, 0.0), PLUM); k.ring(0.75, 0.07, vec3(0.0, 0.5, 0.0), BRASS);
        k.cyl(2.2, 0.2, vec3(0.0, 0.85, 0.0), PLUM.satin()); k.ring(2.2, 0.1, vec3(0.0, 0.88, 0.0), BRASS);
        k.cyl(1.55, 0.03, vec3(0.0, 0.96, 0.0), NIGHT.satin()); k.ring(1.55, 0.03, vec3(0.0, 0.97, 0.0), BRASS);
        for i in 0..30 { let (a, r) = (i as f32 * 2.4, 0.35 + (i as f32 * 0.618).fract() * 1.1); k.ball(0.018, vec3(a.cos() * r, 0.98, a.sin() * r), Mat::new(0xFFE3A8).glow(2.0)); }
    });
    // Everything that reads "up" is turned to the default camera; step 0 points away from it.
    let g = k.group_t(Transform::from_translation(ORRERY).with_rotation(Quat::from_rotation_y(FRAC_PI_4)));
    k.on(g, |k| {
        for i in 0..8u8 {
            let a = i as f32 * FRAC_PI_4;
            let s = k.group_t(Transform::from_xyz(a.sin() * 1.88, 1.03, -a.cos() * 1.88).with_rotation(Quat::from_rotation_x(0.25)));
            k.on(s, |k| {
                k.cyl(0.37, 0.12, Vec3::ZERO, BRASS);
                k.cyl(0.33, 0.04, Vec3::Y * 0.06, PARCH.satin());
                let lit = k.cyl(0.33, 0.046, Vec3::Y * 0.06, Mat::new(0xFFA437).glow(0.35)); k.show(lit, move |g| g.obs.inner == i || g.obs.outer == i);
                k.live_face(vec2(0.46, 0.46), Vec3::Y * 0.085, Vec3::Y, 0.0, move |g| Face::glyph(g.obs.sky[i as usize], INK, None));
            });
        }
        k.cyl(0.11, 0.6, vec3(0.0, 1.25, 0.0), BRASS);
        // Outer ring: wide and brass, spanning the inner one; its arm carries a big round eyepiece that frames a plate.
        let o = k.group(Vec3::Y * 1.27); k.prop(o, PropId::OrreryOuter);
        k.anim(o, Anim::RotY(-FRAC_PI_4), unwrap8(|g| g.obs.outer));
        k.on(o, |k| {
            k.ring(1.28, 0.1, Vec3::ZERO, BRASS); k.cyl(0.24, 0.14, Vec3::ZERO, BRASS);
            for i in 0..4 { let a = i as f32 * FRAC_PI_2; rod(k, 0.045, Vec3::ZERO, vec3(a.sin(), 0.0, a.cos()) * 1.28, BRASS); }
            for i in 1..8 { let a = i as f32 * FRAC_PI_4; k.ball(0.13, vec3(a.sin(), 0.0, -a.cos()) * 1.28, COPPER); }
            k.ball(0.17, vec3(0.0, 0.0, -1.28), BRASS);
            rod(k, 0.075, vec3(0.0, 0.0, -1.28), vec3(0.0, -0.13, -1.45), BRASS);
            k.ring(0.47, 0.075, vec3(0.0, -0.13, -1.88), BRASS); k.ball(0.11, vec3(0.0, -0.13, -2.36), COPPER);
        });
        // Inner ring: a small copper gear low on the table; its arm is a needle with a square violet lens and an arrowhead.
        let n = k.group(Vec3::Y * 1.11); k.prop(n, PropId::OrreryInner);
        k.anim(n, Anim::RotY(-FRAC_PI_4), unwrap8(|g| g.obs.inner));
        k.on(n, |k| {
            k.gear(0.74, 0.14, 24, Vec3::ZERO, COPPER); k.ring(0.52, 0.045, Vec3::Y * 0.06, BRASS);
            rod(k, 0.06, vec3(0.0, 0.0, -0.6), vec3(0.0, 0.0, -0.8), COPPER);
            let l = k.group_t(Transform::from_xyz(0.0, 0.0, -1.0).with_rotation(Quat::from_rotation_y(FRAC_PI_4)));
            k.on(l, |k| { for (s, p) in [(vec3(0.4, 0.1, 0.08), vec3(0.0, 0.0, 0.16)), (vec3(0.4, 0.1, 0.08), vec3(0.0, 0.0, -0.16)), (vec3(0.08, 0.1, 0.4), vec3(0.16, 0.0, 0.0)), (vec3(0.08, 0.1, 0.4), vec3(-0.16, 0.0, 0.0))] { k.cube_b(s, 0.02, p, COPPER); }
                k.cube_b(vec3(0.28, 0.04, 0.28), 0.0, Vec3::ZERO, Mat::new(0xB57BF0).glow(0.6)); });
            let t = k.taper(0.0, 0.17, 0.28, Vec3::ZERO, COPPER); k.pose(t, Transform::from_xyz(0.0, 0.02, -1.39).with_rotation(Quat::from_rotation_x(-FRAC_PI_2)));
        });
        // sun and its planets
        k.ball(0.26, vec3(0.0, 1.62, 0.0), Mat::new(0xFFB040).glow(2.2));
        let h = k.group(vec3(0.0, 1.5, 0.0)); k.idle(h, Idle::Spin(Vec3::Y * 0.35));
        k.on(h, |k| { for (a, r, s, m) in [(0.0f32, 0.45, 0.07, COPPER), (2.2, 0.62, 0.1, Mat::new(0x7AA59A).satin()), (4.1, 0.8, 0.085, Mat::new(0xE8636A).satin())] {
            let q = vec3(a.sin() * r, 0.1, a.cos() * r); rod(k, 0.018, Vec3::Y * 0.02, q, BRASS); k.ball(s, q, m); } });
    });
}

fn dome_floor(k: &mut Kit) {
    let g = k.group_t(Transform::from_xyz(2.75, 0.03, 2.85).with_rotation(Quat::from_rotation_y(FRAC_PI_4)));
    k.prop(g, PropId::DomeFloor);
    k.on(g, |k| {
        k.cyl(1.8, 0.1, Vec3::Y * 0.02, PLUM.satin()); k.ring(1.78, 0.07, Vec3::Y * 0.06, BRASS);
        let d = k.cyl(1.5, 0.1, Vec3::Y * 0.04, PARCH); k.glow(d, APRICOT, |g| if g.obs.aperture_open { 0.45 } else { 0.0 });
        k.ring(1.5, 0.035, Vec3::Y * 0.09, OCHRE.metal());
        for i in 0..16 { let a = TAU * i as f32 / 16.0; let d = vec3(a.sin(), 0.0, a.cos()); rod(k, if i % 4 == 0 { 0.045 } else { 0.025 }, d * 1.56 + Vec3::Y * 0.08, d * 1.7 + Vec3::Y * 0.08, BRASS); }
        for (inner, x, s, c, y) in [(false, 0.62f32, 1.3f32, 0x6B3F5C, 0.095f32), (true, -0.62, 0.95, INK, 0.105)] {
            // stretched away from the viewer so the shadows look round from the raised camera
            let f = k.group_t(Transform::from_xyz(x, y, 0.0).with_scale(vec3(1.0, 1.0, 1.45)));
            k.on(f, |k| k.live_face(Vec2::splat(s), Vec3::ZERO, Vec3::Y, 0.0, move |g| Face { rows: vec![vec![Cell::Glyph(g.obs.sky[if inner { g.obs.inner } else { g.obs.outer } as usize], 0)]], fg: c, bg: None }));
            k.anim(f, Anim::Move(vec3(-x, 0.0, 0.0)), |g| g.obs.aperture_open as u8 as f32);
        }
    });
    // Shaft of evening from the slit to the inlay.
    let (a, b) = (vec3(-4.6, 3.6, -1.5), vec3(2.75, 0.1, 2.85));
    let s = k.group(Vec3::ZERO); k.show(s, |g| g.obs.aperture_open);
    k.on(s, |k| { let e = k.taper(1.15, 0.7, (a - b).length(), Vec3::ZERO, PARCH);
        let m = k.mats.add(StandardMaterial { base_color: Color::srgba(1.0, 0.62, 0.28, 0.09), unlit: true, alpha_mode: AlphaMode::Add, ..default() });
        k.commands.entity(e).insert((MeshMaterial3d(m), NotShadowCaster)); k.pose(e, Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))); });
}

fn telescope(k: &mut Kit) {
    let at = vec3(-3.0, 0.0, -2.05);
    k.cyl(1.15, 0.3, at + Vec3::Y * 0.15, PLUM_DARK); k.cyl(1.0, 0.3, at + Vec3::Y * 0.42, OCHRE); k.ring(1.0, 0.05, at + Vec3::Y * 0.55, BRASS);
    let yaw = -52f32; let s = 1.45; let dir = Quat::from_rotation_y(yaw.to_radians()) * Vec3::Z;
    let base = at + Vec3::Y * 0.57;
    k.model("telescope", base, yaw, s);
    // Pigeon on a brass perch in front of the lens.
    let perch = base + dir * 1.72 + Vec3::Y * 2.35;
    let foot = base + dir * 1.72; k.cyl(0.22, 0.08, vec3(foot.x, 0.06, foot.z), BRASS);
    rod(k, 0.04, vec3(foot.x, 0.05, foot.z), perch, BRASS); disc(k, 0.05, 0.55, perch, dir, BRASS); k.cyl(0.3, 0.05, perch - Vec3::Y * 0.02, OCHRE);
    let g = k.group_t(Transform::from_translation(perch).with_rotation(Quat::from_rotation_y((yaw + 180.0).to_radians()))); k.prop(g, PropId::Pigeon);
    k.on(g, |k| {
        let busy = k.group(Vec3::ZERO); k.show(busy, |g| !g.obs.aperture_open);
        k.on(busy, |k| { let b = k.group_t(Transform::from_rotation(Quat::from_rotation_x(0.22))); k.idle(b, Idle::Swing(Vec3::X * 0.3, 0.75)); k.on(b, |k| k.model("pigeon", Vec3::ZERO, 0.0, 1.75)); });
        let calm = k.group(Vec3::ZERO); k.show(calm, |g| g.obs.aperture_open);
        k.on(calm, |k| { let b = k.group(Vec3::ZERO); k.idle(b, Idle::Bob(0.025, 3.0)); k.on(b, |k| k.model("pigeon", Vec3::ZERO, -75.0, 1.75)); });
    });
}

fn phone(k: &mut Kit) {
    let at = vec3(-3.95, 0.0, 2.85);
    k.taper(0.12, 0.5, 0.16, at + Vec3::Y * 0.1, DARK_OAK); k.cyl(0.11, 0.9, at + Vec3::Y * 0.6, DARK_OAK); k.ring(0.13, 0.05, at + Vec3::Y * 0.6, BRASS);
    k.cyl(0.78, 0.1, at + Vec3::Y * 1.08, OAK.satin()); k.cyl(0.62, 0.02, at + Vec3::Y * 1.14, PARCH);
    let g = k.group_t(Transform::from_translation(at + Vec3::Y * 1.15).with_rotation(Quat::from_rotation_y(0.95)).with_scale(Vec3::splat(1.2))); k.prop(g, PropId::Phone);
    k.on(g, |k| {
        let body = Mat::new(0x7A2E3E).satin();
        let halo = k.ring(0.65, 0.05, Vec3::Y * -0.05, BRASS);
        k.glow(halo, LAMP, |g| if g.obs.phone_done { 0.0 } else if g.obs.on_phone[1] && !g.obs.on_phone[0] { 3.0 } else { 1.3 });
        k.cube_b(vec3(0.86, 0.14, 0.72), 0.05, vec3(0.0, 0.1, 0.0), body);
        k.taper(0.24, 0.42, 0.44, vec3(0.0, 0.38, -0.04), body);
        let n = vec3(0.0, 0.45, 0.9).normalize();
        disc(k, 0.28, 0.08, vec3(0.0, 0.36, 0.3), n, BRASS); disc(k, 0.24, 0.1, vec3(0.0, 0.365, 0.31), n, PARCH);
        let q = Quat::from_rotation_arc(Vec3::Y, n);
        for i in 0..10 { let a = 0.5 + i as f32 * 0.52; disc(k, 0.036, 0.02, vec3(0.0, 0.39, 0.36) + q * vec3(a.cos() * 0.175, 0.0, a.sin() * 0.175), n, Mat::new(INK)); }
        disc(k, 0.08, 0.04, vec3(0.0, 0.39, 0.36), n, BRASS);
        for x in [-0.24f32, 0.24] { rod(k, 0.035, vec3(x * 0.5, 0.56, -0.04), vec3(x, 0.72, -0.04), BRASS); k.ball(0.055, vec3(x, 0.74, 0.08), BRASS); k.ball(0.055, vec3(x, 0.74, -0.16), BRASS); }
        let r = k.group(vec3(0.0, 0.8, -0.04));
        let up = |g: &Game| (g.obs.on_phone[0] && !g.obs.phone_done) as u8 as f32;
        k.anim(r, Anim::Move(vec3(0.12, 0.42, 0.1)), up); k.anim(r, Anim::RotZ(0.55), up);
        k.on(r, |k| {
            rod(k, 0.065, vec3(-0.36, 0.0, 0.0), vec3(0.36, 0.0, 0.0), body);
            for x in [-0.42f32, 0.42] { k.taper(0.09, 0.16, 0.18, vec3(x, -0.06, 0.0), body); k.cyl(0.165, 0.05, vec3(x, -0.16, 0.0), BRASS); }
        });
        k.pipe(0.025, &[vec3(-0.4, 0.1, -0.2), vec3(-0.62, 0.02, -0.1), vec3(-0.62, 0.02, 0.2)], Mat::new(INK));
    });
}

fn small_props(k: &mut Kit) {
    // Pneumatic tube, back corner.
    let t = vec3(-4.35, 0.0, -4.35);
    let g = k.group(t); k.prop(g, PropId::Tube);
    k.on(g, |k| {
        k.cyl(0.52, 0.3, Vec3::Y * 0.18, PLUM_DARK); k.cyl(0.42, 0.7, Vec3::Y * 0.65, BRASS); k.ring(0.43, 0.06, Vec3::Y * 1.0, COPPER);
        let n = vec3(1.0, 0.0, 1.0).normalize();
        disc(k, 0.27, 0.14, n * 0.38 + Vec3::Y * 0.65, n, COPPER); disc(k, 0.19, 0.16, n * 0.4 + Vec3::Y * 0.65, n, PLUM_DARK); k.ball(0.06, n * 0.5 + Vec3::Y * 0.65, BRASS);
        let c = k.group(Vec3::Y * 2.1); k.idle(c, Idle::Bob(0.45, 5.0));
        k.on(c, |k| { k.cyl(0.2, 0.42, Vec3::ZERO, Mat::new(0xE8636A).satin()); for y in [-0.23f32, 0.23] { k.cyl(0.23, 0.08, Vec3::Y * y, BRASS); } });
        let g = k.cyl(0.33, 3.9, Vec3::Y * 2.95, Mat::new(0xFFE2C0).satin().alpha(0.25)); k.commands.entity(g).insert(NotShadowCaster);
        for y in [2.95f32, 4.8] { k.ring(0.35, 0.06, Vec3::Y * y, BRASS); }
    });
    // Blueprint, live chalk stamps.
    k.on_wall(WallSide::BackX, |k| {
        let g = k.group(vec3(-4.94, 3.05, 1.95)); k.prop(g, PropId::Blueprint);
        k.on(g, |k| {
            k.cube_b(vec3(0.1, 1.5, 1.62), 0.03, Vec3::ZERO, OAK); k.cube_b(vec3(0.06, 1.34, 1.46), 0.01, Vec3::X * 0.04, Mat::new(0x2F5A8C));
            for i in 0..8usize { let q = vec3(0.075, if i < 4 { 0.34 } else { -0.34 }, 0.525 - (i % 4) as f32 * 0.35);
                k.cube_b(vec3(0.02, 0.6, 0.31), 0.005, q, Mat::new(0x3F6FA6));
                k.live_face(vec2(0.28, 0.28), q + Vec3::X * 0.012, Vec3::X, 0.25, move |g| match STAMPS.get(g.stamps[i] as usize).copied().flatten() { Some(s) => Face::glyph(s, 0xF4F8FF, None), None => Face::blank(None) }); }
            for z in [-0.72f32, 0.72] { k.ball(0.06, vec3(0.08, 0.66, z), BRASS); }
        });
    });
    // Goose: a full pirouette per honk.
    let g = k.group_t(Transform::from_xyz(-1.9, 0.04, 4.15).with_rotation(Quat::from_rotation_y(0.95))); k.prop(g, PropId::Goose);
    k.anim(g, Anim::RotY(TAU), |g| g.goose_honks as f32);
    k.on(g, |k| { let w = k.group(Vec3::ZERO); k.idle(w, Idle::Swing(Vec3::Z * 0.05, 1.6)); k.on(w, |k| k.model("goose", Vec3::ZERO, 0.0, 1.15)); });
}

/// Framed constellation: brass star studs joined by wires. `at` maps chart space (x right, y up, depth) to the room.
fn star_chart(k: &mut Kit, w: f32, h: f32, at: Transform, stars: &[(f32, f32)], links: &[(usize, usize)]) {
    let g = k.group_t(at);
    k.on(g, |k| {
        k.cube_b(vec3(w, h, 0.06), 0.02, Vec3::Z * 0.03, NIGHT); k.cube_b(vec3(w + 0.1, h + 0.1, 0.03), 0.01, Vec3::Z * 0.01, PARCH);
        for y in [h / 2.0 + 0.04, -h / 2.0 - 0.04] { rod(k, 0.06, vec3(-w / 2.0 - 0.1, y, 0.06), vec3(w / 2.0 + 0.1, y, 0.06), BRASS); }
        hoop(k, w * 0.4, 0.012, Vec3::Z * 0.065, Vec3::Z, OCHRE);
        let q = |i: usize| vec3(stars[i].0 * w * 0.42, stars[i].1 * h * 0.42, 0.075);
        for &(a, b) in links { rod(k, 0.012, q(a), q(b), PARCH); }
        for i in 0..stars.len() { k.ball(if i % 3 == 0 { 0.06 } else { 0.04 }, q(i), Mat::new(0xFFE3A8).glow(1.6)); }
    });
}

fn furniture(k: &mut Kit) {
    // Desk under the vault dial.
    k.model("desk_victorian", vec3(-2.45, 0.0, -4.25), 0.0, 0.95);
    k.model("globe", vec3(-3.1, 0.95, -4.3), 20.0, 0.75);
    k.model("candelabra", vec3(-1.65, 0.95, -4.35), 0.0, 0.8);
    k.model("rug_round", vec3(3.0, 0.03, -2.3), 0.0, 0.9);
    k.model("stool", vec3(-1.0, 0.03, -3.1), 0.0, 1.0);
    k.model("armchair", vec3(4.05, 0.0, -2.9), -62.0, 0.95);
    k.model("potted_fern", vec3(4.35, 0.0, -4.4), 0.0, 1.0);
    k.model("bookcase", vec3(-4.6, 0.0, 4.2), 90.0, 0.85);
    k.model("globe", vec3(-4.55, 2.9, 4.2), 60.0, 0.6);
    k.model("crate", vec3(4.4, 0.03, -0.9), 12.0, 0.75);
    for (i, c) in [0xE8636A, 0x7AA59A, 0xC98B3A].into_iter().enumerate() { let b = k.cube_b(vec3(0.5, 0.12, 0.36), 0.02, Vec3::ZERO, Mat::new(c)); k.pose(b, Transform::from_xyz(4.4, 0.77 + i as f32 * 0.12, -0.9).with_rotation(Quat::from_rotation_y(i as f32 * 0.35))); }
    k.on_wall(WallSide::BackZ, |k| star_chart(k, 0.95, 1.7, Transform::from_xyz(4.35, 3.1, -4.89), &[(-0.6, 0.8), (-0.2, 0.55), (0.3, 0.6), (0.7, 0.25), (0.1, 0.0), (-0.4, -0.35), (0.2, -0.7), (0.75, -0.55)], &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7)]));
    // Rolled charts leaning by the desk.
    for (i, x) in [-1.05f32, -0.9, -0.78].into_iter().enumerate() { let b = vec3(x, 0.02, -4.45 + i as f32 * 0.09); rod(k, 0.055, b, b + vec3(0.12 - i as f32 * 0.1, 1.05 - i as f32 * 0.12, -0.25), Mat::new(0xDDBB85)); }
}
