//! Chapter 1, 1924: the Curator's study. A sunlit watchmaker's room. (Owner: study_a agent.)
use crate::{face::{Cell, Face}, kit::*, palette::palette, sim::*};
use bevy::{light::NotShadowCaster, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const HONEY: Mat = Mat::new(0xB9824A);
const HONEY_LT: Mat = Mat::new(0xCF9C5E);
const MOSS: Mat = Mat::new(0x627962);
const MOSS_DK: Mat = Mat::new(0x465A48);
const MOSS_LT: Mat = Mat::new(0x7F9676);
const CREAM: Mat = Mat::new(0xF6EBC6);
const OXBLOOD: Mat = Mat::new(0x8A3B32);
const BRICK: [Mat; 3] = [Mat::new(0xA9573F), Mat::new(0xB9674A), Mat::new(0x97493A)];
const MORTAR: Mat = Mat::new(0x6E4336);
const STONE: Mat = Mat::new(0x8F8878);
const SOOT: Mat = Mat::new(0x2A211C);
const GOLD: Mat = Mat::new(0xF0B23C).metal();
const INK: u32 = 0x3A2A1C;
const FIRE: u32 = 0xFF7A1E;
const LAMP: u32 = 0xFFC65A;

/// Frame of a wall: x = right, y = up, z = out into the room. `along` is room z on BackX and room x on BackZ.
fn wall<R>(k: &mut Kit, side: WallSide, along: f32, f: impl FnOnce(&mut Kit) -> R) -> R {
    let t = if side == WallSide::BackX { Transform::from_xyz(-5.0, 0.0, along).with_rotation(Quat::from_rotation_y(FRAC_PI_2)) } else { Transform::from_xyz(along, 0.0, -5.0) };
    k.on_wall(side, |k| { let g = k.group_t(t); k.on(g, f) })
}
/// Lay a Y-axis primitive so its axis points along +z.
fn out(k: &mut Kit, e: Entity, pos: Vec3) -> Entity { k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(FRAC_PI_2))) }
fn disc(k: &mut Kit, r: f32, h: f32, pos: Vec3, m: Mat) -> Entity { let e = k.cyl(r, h, pos, m); out(k, e, pos) }
fn hoop(k: &mut Kit, r: f32, t: f32, pos: Vec3, m: Mat) -> Entity { let e = k.ring(r, t, pos, m); out(k, e, pos) }
fn cog(k: &mut Kit, r: f32, thick: f32, teeth: u32, pos: Vec3, m: Mat) -> Entity { let e = k.gear(r, thick, teeth, pos, m); out(k, e, pos) }
/// Decorative gear with a hub and spokes that turns about +z.
fn turning(k: &mut Kit, r: f32, teeth: u32, pos: Vec3, m: Mat, speed: f32) {
    let g = k.group_t(Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
    k.idle(g, Idle::Spin(Vec3::Y * speed));
    k.on(g, |k| {
        k.gear(r, 0.07, teeth, Vec3::ZERO, m); k.ring(r * 0.62, 0.022, vec3(0.0, 0.04, 0.0), DARK_OAK); k.cyl(r * 0.2, 0.14, Vec3::ZERO, IRON);
        for i in 0..4 { let a = i as f32 * TAU / 4.0 + 0.4; k.cyl(r * 0.13, 0.085, vec3(a.cos(), 0.0, a.sin()) * r * 0.4, DARK_OAK); }
    });
}
/// Little clock with moving hands, facing +z, standing on `pos`.
fn mini_clock(k: &mut Kit, pos: Vec3, r: f32, body: Mat, arched: bool, speed: f32) {
    let g = k.group(pos);
    k.on(g, |k| {
        let c = vec3(0.0, r * 1.15, 0.0);
        if arched { k.cube(vec3(r * 2.3, r * 1.25, r * 1.1), vec3(0.0, r * 0.62, 0.0), body); disc(k, r * 1.15, r * 1.1, c, body); k.cube(vec3(r * 2.7, r * 0.22, r * 1.4), vec3(0.0, r * 0.1, 0.0), DARK_OAK); }
        else { disc(k, r * 1.05, r * 0.9, c, body); for s in [-1.0, 1.0] { k.ball(r * 0.17, vec3(s * r * 0.6, r * 0.17, 0.1 * r), BRASS); k.ball(r * 0.3, vec3(s * r * 0.55, r * 2.15, 0.0), BRASS); } }
        let z = r * if arched { 0.56 } else { 0.46 };
        disc(k, r * 0.85, 0.02, c + Vec3::Z * z, CREAM);
        hoop(k, r * 0.88, r * 0.09, c + Vec3::Z * z, BRASS);
        for (l, w, sp, o) in [(0.7, 0.1, speed, 0.5), (0.45, 0.14, speed / 12.0, 2.1)] {
            let h = k.group_t(Transform::from_translation(c + Vec3::Z * (z + 0.02)).with_rotation(Quat::from_rotation_z(-o)));
            k.idle(h, Idle::Spin(Vec3::Z * -sp));
            k.on(h, |k| k.cube(vec3(r * w, r * l, 0.012), vec3(0.0, r * l * 0.5, 0.0), SOOT));
        }
    });
}
/// Picture frame of outer size (w, h), centred at `c`, open in the middle.
fn frame(k: &mut Kit, w: f32, h: f32, t: f32, d: f32, c: Vec3, m: Mat) {
    for s in [-1.0, 1.0] {
        k.cube(vec3(t, h, d), c + vec3(s * (w - t) / 2.0, 0.0, 0.0), m);
        k.cube(vec3(w - t * 2.0 + 0.02, t, d), c + vec3(0.0, s * (h - t) / 2.0, 0.0), m);
    }
}
fn books(k: &mut Kit, pos: Vec3, yaw: f32, n: usize) {
    let c = [OXBLOOD, MOSS, HONEY_LT, Mat::new(0x4E6570), CREAM];
    let g = k.group_t(Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)));
    k.on(g, |k| for i in 0..n {
        let b = k.group_t(Transform::from_xyz(0.0, 0.05 + i as f32 * 0.1, 0.0).with_rotation(Quat::from_rotation_y((i as f32 * 2.4).sin() * 0.35)));
        let s = 1.0 - i as f32 * 0.06;
        k.on(b, |k| { k.cube(vec3(0.5 * s, 0.095, 0.36 * s), Vec3::ZERO, c[(i + n) % 5]); k.cube(vec3(0.46 * s, 0.065, 0.33 * s), vec3(0.03, 0.0, 0.03), PAPER); });
    });
}
/// Bulb in a brass collar that lights up with the state. Faces +z.
fn lamp(k: &mut Kit, r: f32, pos: Vec3, f: impl Fn(&Game) -> bool + Send + Sync + 'static) {
    disc(k, r * 1.4, 0.08, pos, BRASS);
    let b = k.ball(r, pos + Vec3::Z * 0.06, Mat::new(0x7C6440).satin());
    k.glow(b, LAMP, move |g| if f(g) { 3.0 } else { 0.0 });
}
fn no_shadow(k: &mut Kit, e: Entity) { k.commands.entity(e).insert((NotShadowCaster, Pickable::IGNORE)); }

pub fn build(k: &mut Kit) {
    let p = palette(Chapter::Study, Era::Curator);
    k.shell(Mat::new(p.floor), Mat::new(p.wall), Mat::new(p.second));
    floor(k);
    for side in [WallSide::BackX, WallSide::BackZ] { wall(k, side, 0.0, panelling); }
    // left wall, front to back
    wall(k, WallSide::BackX, 4.1, |k| { k.model("bookcase", vec3(0.0, 0.0, 0.34), 0.0, 1.0); mini_clock(k, vec3(-0.45, 3.2, 0.42), 0.2, OXBLOOD, false, 0.5); });
    wall(k, WallSide::BackX, 2.2, furnace);
    wall(k, WallSide::BackX, -0.6, dumbwaiter);
    wall(k, WallSide::BackX, -2.6, portrait);
    tube(k);
    // right wall, back to front
    wall(k, WallSide::BackZ, -2.95, grandfather);
    wall(k, WallSide::BackZ, 0.1, window_and_bench);
    wall(k, WallSide::BackZ, 0.1, wall_clock);
    wall(k, WallSide::BackZ, 2.4, mirror);
    wall(k, WallSide::BackZ, 2.4, hatch);
    wall(k, WallSide::BackZ, 4.05, exit_lever);
    furniture(k);
    crow(k);
    blueprint(k);
    let g = k.model("goose", vec3(-0.9, 0.02, 3.95), 62.0, 0.95);
    k.prop(g, PropId::Goose);
}

fn floor(k: &mut Kit) {
    let tones = [Mat::new(0x966A3E), Mat::new(0xA17447), Mat::new(0x8B6038), Mat::new(0x9C7042)];
    for i in 0..18 {
        let x = -4.72 + i as f32 * 0.5553;
        let cut = [-1.6, 1.9, 0.2, -2.7, 2.9][i % 5];
        for (a, b, t) in [(-5.0, cut, i * 3), (cut, 5.0, i * 5 + 1)] { k.cube_b(vec3(0.54, 0.05, b - a - 0.015), 0.012, vec3(x, -0.003, (a + b) / 2.0), tones[t % 4]); }
    }
}
fn panelling(k: &mut Kit) {
    // striped paper, oak wainscot, rails and cornice
    for i in 0..19 { k.cube_b(vec3(0.16, 3.55, 0.012), 0.002, vec3(-4.77 + i as f32 * 0.53, 3.0, 0.004), Mat::new(0xE3D79C)); }
    k.cube_b(vec3(10.0, 1.2, 0.05), 0.01, vec3(0.0, 0.6, 0.02), HONEY);
    for i in 0..12 { let x = -4.58 + i as f32 * 0.833; k.cube(vec3(0.62, 0.74, 0.06), vec3(x, 0.68, 0.05), HONEY_LT); k.cube(vec3(0.46, 0.56, 0.05), vec3(x, 0.68, 0.08), HONEY); }
    k.cube(vec3(10.0, 0.26, 0.12), vec3(0.0, 0.13, 0.06), DARK_OAK);
    k.cube(vec3(10.0, 0.12, 0.16), vec3(0.0, 1.22, 0.08), DARK_OAK);
    k.cube(vec3(10.0, 0.05, 0.1), vec3(0.0, 1.31, 0.05), BRASS);
    k.cube(vec3(10.0, 0.16, 0.2), vec3(0.0, 4.92, 0.1), DARK_OAK);
    k.cube(vec3(10.0, 0.1, 0.12), vec3(0.0, 4.79, 0.06), HONEY);
}

fn furnace(k: &mut Kit) {
    let g = k.group(Vec3::ZERO);
    k.prop(g, PropId::Furnace);
    k.on(g, |k| {
        k.cube(vec3(2.05, 0.2, 1.5), vec3(0.0, 0.1, 0.75), STONE);
        // brick body around a firebox
        for s in [-1.0, 1.0] { k.cube(vec3(0.42, 1.8, 0.84), vec3(s * 0.67, 1.1, 0.44), MORTAR); }
        k.cube(vec3(1.72, 0.74, 0.84), vec3(0.0, 1.63, 0.44), MORTAR);
        k.cube(vec3(0.94, 1.1, 0.06), vec3(0.0, 0.75, 0.12), SOOT);
        for c in 0..9 {
            let y = 0.3 + c as f32 * 0.2;
            let odd = c % 2 == 1;
            let j = if odd { 0.62 } else { 0.72 };
            let edges: Vec<(f32, f32)> = if c < 5 { vec![(-0.9, -j), (-j, -0.46), (0.46, j), (j, 0.9)] }
                else if odd { vec![(-0.9, -0.67), (-0.67, -0.22), (-0.22, 0.22), (0.22, 0.67), (0.67, 0.9)] } else { vec![(-0.9, -0.45), (-0.45, 0.0), (0.0, 0.45), (0.45, 0.9)] };
            for (i, (a, b)) in edges.into_iter().enumerate() { k.cube_b(vec3(b - a - 0.02, 0.18, 0.9), 0.025, vec3((a + b) / 2.0, y, 0.45), BRICK[(c * 2 + i * 5) % 3]); }
        }
        k.cube(vec3(1.12, 0.14, 0.08), vec3(0.0, 1.24, 0.92), BRASS);
        k.cube(vec3(2.1, 0.16, 1.1), vec3(0.0, 2.08, 0.55), DARK_OAK);
        k.cube(vec3(1.95, 0.08, 1.0), vec3(0.0, 1.98, 0.52), HONEY);
        // flue
        k.cube(vec3(0.94, 2.8, 0.5), vec3(0.0, 3.56, 0.27), MORTAR);
        for c in 0..14 {
            let y = 2.27 + c as f32 * 0.2;
            let e: &[(f32, f32)] = if c % 2 == 0 { &[(-0.5, 0.0), (0.0, 0.5)] } else { &[(-0.5, -0.24), (-0.24, 0.24), (0.24, 0.5)] };
            for (i, (a, b)) in e.iter().enumerate() { k.cube_b(vec3(b - a - 0.02, 0.18, 0.56), 0.025, vec3((a + b) / 2.0, y, 0.28), BRICK[(c * 2 + i) % 3]); }
        }
        k.cube(vec3(1.2, 0.14, 0.7), vec3(0.0, 5.02, 0.35), STONE);
        // three ember vents, one per pump
        for i in 0..3u8 {
            let c = vec3(0.0, 2.85 + i as f32 * 0.68, 0.57);
            disc(k, 0.23, 0.05, c, IRON); hoop(k, 0.23, 0.04, c + Vec3::Z * 0.03, BRASS);
            let e = disc(k, 0.17, 0.04, c + Vec3::Z * 0.03, SOOT);
            k.glow(e, FIRE, move |g| if g.study.bellows > i { 3.0 } else { 0.0 });
            for x in [-0.08, 0.0, 0.08] { k.cube(vec3(0.03, 0.34, 0.03), c + vec3(x, 0.0, 0.06), IRON); }
        }
        // logs, coals and fire
        for (x, r) in [(-0.16f32, 0.25f32), (0.14, -0.3), (0.0, 0.05)] { let l = k.cyl(0.075, 0.68, Vec3::ZERO, DARK_OAK); k.pose(l, Transform::from_xyz(x * 0.4, 0.32 + r.abs() * 0.3, 0.5 + x).with_rotation(Quat::from_rotation_z(FRAC_PI_2 + r))); }
        let bed = k.cube(vec3(0.8, 0.08, 0.6), vec3(0.0, 0.25, 0.5), SOOT);
        k.glow(bed, FIRE, |g| if g.study.furnace_lit { 1.0 + g.study.bellows as f32 * 0.6 } else { 0.0 });
        let fire = k.group(vec3(0.0, 0.3, 0.55));
        k.show(fire, |g| g.study.furnace_lit);
        k.anim(fire, Anim::Scale(vec3(1.15, 1.45, 1.1)), |g| g.study.bellows as f32 / 3.0);
        k.on(fire, |k| {
            for (i, (x, h, r, c)) in [(-0.22, 0.38, 0.11, 0xFF6A1A), (0.0, 0.58, 0.16, 0xFF8A24), (0.23, 0.42, 0.12, 0xFF6A1A), (-0.09, 0.3, 0.09, 0xFFD35C), (0.1, 0.34, 0.09, 0xFFD35C)].into_iter().enumerate() {
                let f = k.taper(0.012, r, h, vec3(x, h / 2.0, if i > 2 { 0.12 } else { 0.0 }), Mat::new(c).glow(2.6));
                no_shadow(k, f); k.idle(f, Idle::Bob(0.04, 0.7 + i as f32 * 0.17));
            }
            k.light(vec3(0.0, 0.5, 0.9), 0xFF9A45, 90_000.0, 6.0);
        });
        for i in 0..5 { k.cube(vec3(0.035, 0.34, 0.035), vec3(-0.36 + i as f32 * 0.18, 0.4, 0.94), IRON); }
        k.cube(vec3(0.94, 0.05, 0.05), vec3(0.0, 0.56, 0.94), IRON);
        // bellows on the hearth: the top board squeezes with each pump
        let b = k.group_t(Transform::from_xyz(-0.66, 0.26, 1.2).with_rotation(Quat::from_rotation_y(0.35)).with_scale(Vec3::splat(1.15)));
        k.on(b, |k| {
            k.cube(vec3(0.46, 0.06, 0.5), Vec3::ZERO, HONEY_LT);
            let top = k.group_t(Transform::from_xyz(0.24, 0.05, 0.0).with_rotation(Quat::from_rotation_z(-0.62)));
            k.anim(top, Anim::RotZ(0.45), |g| (g.study.bellows % 2) as f32);
            k.on(top, |k| {
                k.cube(vec3(0.5, 0.06, 0.5), vec3(-0.25, 0.0, 0.0), HONEY_LT); k.cube(vec3(0.24, 0.06, 0.09), vec3(-0.58, 0.0, 0.0), DARK_OAK); k.ring(0.08, 0.02, vec3(-0.25, 0.04, 0.0), BRASS);
                for i in 1..4 { k.cube(vec3(0.46 - i as f32 * 0.05, 0.05, 0.42), vec3(-0.25 + i as f32 * 0.012, -0.06 * i as f32, 0.0), OXBLOOD); }
            });
            let n = k.taper(0.03, 0.07, 0.3, Vec3::ZERO, BRASS); k.pose(n, Transform::from_xyz(0.38, 0.02, 0.0).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)));
        });
    });
    // mantel ornaments, coal scuttle
    mini_clock(k, vec3(-0.72, 2.16, 0.72), 0.24, HONEY, true, 0.35);
    k.model("candelabra", vec3(0.74, 2.16, 0.7), 20.0, 0.72);
    k.taper(0.24, 0.17, 0.36, vec3(0.72, 0.38, 1.18), IRON); k.ring(0.24, 0.025, vec3(0.72, 0.56, 1.18), BRASS);
    for (x, z) in [(-0.07, 0.03), (0.08, -0.05), (0.02, 0.1)] { k.ball(0.1, vec3(0.72 + x, 0.55, 1.18 + z), SOOT); }
}

fn dumbwaiter(k: &mut Kit) {
    let ready = |g: &Game| g.study.power && !g.study.cog_taken;
    let g = k.group(Vec3::ZERO);
    k.prop(g, PropId::Dumbwaiter);
    k.on(g, |k| {
        k.cube(vec3(1.2, 1.2, 0.05), vec3(0.0, 1.75, 0.05), SOOT);
        for s in [-1.0, 1.0] { k.cube(vec3(0.16, 2.6, 0.42), vec3(s * 0.62, 2.12, 0.21), DARK_OAK); k.cube(vec3(0.05, 2.3, 0.05), vec3(s * 0.53, 2.1, 0.44), BRASS); k.cube(vec3(0.12, 0.3, 0.4), vec3(s * 0.55, 0.76, 0.2), HONEY); }
        k.cube(vec3(1.55, 0.18, 0.56), vec3(0.0, 0.98, 0.28), DARK_OAK);
        k.cube(vec3(1.6, 0.2, 0.52), vec3(0.0, 3.45, 0.26), DARK_OAK);
        k.cube(vec3(1.1, 1.05, 0.32), vec3(0.0, 2.85, 0.16), HONEY);
        k.cube(vec3(1.0, 0.07, 0.3), vec3(0.0, 1.2, 0.2), HONEY_LT);
        // the cog on its velvet cushion
        let tray = k.group(vec3(0.0, 1.24, 0.24));
        k.show(tray, ready);
        k.on(tray, |k| { k.cube(vec3(0.7, 0.1, 0.24), vec3(0.0, 0.05, 0.0), OXBLOOD); cog(k, 0.36, 0.1, 12, vec3(0.0, 0.46, 0.0), GOLD.glow(0.35)); disc(k, 0.12, 0.14, vec3(0.0, 0.46, 0.0), DARK_OAK); k.light(vec3(0.0, 0.7, 0.5), LAMP, 25_000.0, 2.5); });
        // sliding door
        let door = k.group(vec3(0.0, 1.74, 0.37));
        k.anim(door, Anim::Move(vec3(0.0, 1.06, 0.0)), move |g| ready(g) as u8 as f32);
        k.on(door, |k| { k.cube(vec3(1.02, 1.08, 0.07), Vec3::ZERO, HONEY_LT); for y in [-0.25, 0.25] { k.cube(vec3(0.8, 0.38, 0.05), vec3(0.0, y, 0.04), HONEY); } k.cube(vec3(0.36, 0.08, 0.1), vec3(0.0, -0.45, 0.07), BRASS); });
        // pulley, ropes and the electric lamp that waits for 1994
        turning(k, 0.26, 14, vec3(0.0, 3.86, 0.3), BRASS, 0.25);
        for s in [-1.0, 1.0] { k.cyl(0.025, 0.5, vec3(s * 0.27, 3.68, 0.3), PAPER); }
        k.cube(vec3(0.3, 0.2, 0.3), vec3(0.56, 3.6, 0.16), IRON);
        lamp(k, 0.11, vec3(0.56, 3.72, 0.3), |g| g.study.power);
    });
}

fn portrait(k: &mut Kit) {
    let y = 2.98;
    // the niche and the ticket behind the picture
    let g = k.group(Vec3::ZERO);
    k.prop(g, PropId::Portrait);
    k.on(g, |k| {
        k.cube(vec3(1.0, 1.0, 0.04), vec3(0.0, y, 0.02), Mat::new(0x4A3524)); frame(k, 1.12, 1.12, 0.08, 0.06, vec3(0.0, y, 0.04), DARK_OAK);
        let t = k.group_t(Transform::from_xyz(0.0, y, 0.07).with_rotation(Quat::from_rotation_z(0.04)));
        k.show(t, |g| g.study.portrait_open);
        k.on(t, |k| {
            k.cube_b(vec3(0.94, 0.62, 0.03), 0.01, Vec3::ZERO, Mat::new(0xF0D9A0));
            for i in 0..4 {
                let x = -0.33 + i as f32 * 0.22;
                k.live_face(vec2(0.2, 0.26), vec3(x, 0.12, 0.016), Vec3::Z, 0.0, move |g| Face::glyph(g.study.ticket[i].0, INK, Some(0xF0D9A0)));
                k.live_face(vec2(0.2, 0.18), vec3(x, -0.1, 0.016), Vec3::Z, 0.0, move |g| Face::text(g.study.ticket[i].1.to_string(), 0x8A3B32, Some(0xF0D9A0)));
                // real punched notches along the lower edge
                for n in 0..4u8 { let e = k.cube(vec3(0.026, 0.09, 0.04), vec3(x - 0.066 + n as f32 * 0.044, -0.28, 0.0), Mat::new(0x4A3524)); k.show(e, move |g| g.study.ticket[i].1 > n); }
                if i > 0 { k.cube(vec3(0.008, 0.46, 0.034), vec3(x - 0.11, 0.04, 0.0), HONEY); }
            }
        });
        // Great-Uncle Mortimer
        let p = k.group(vec3(0.0, y, 0.12));
        k.anim(p, Anim::Move(vec3(1.12, 0.0, 0.02)), |g| g.study.portrait_open as u8 as f32);
        k.on(p, |k| {
            let beard = Mat::new(0xEDE6D8);
            let put = |k: &mut Kit, e: Entity, p: Vec3, rz: f32, s: Vec3| { k.pose(e, Transform::from_translation(p).with_rotation(Quat::from_rotation_z(rz)).with_scale(s)); };
            frame(k, 1.34, 1.72, 0.15, 0.14, Vec3::ZERO, BRASS); frame(k, 1.08, 1.46, 0.05, 0.17, Vec3::ZERO, DARK_OAK);
            k.cube_b(vec3(1.08, 1.46, 0.04), 0.01, vec3(0.0, 0.0, -0.02), MOSS_DK);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] { k.ball(0.1, vec3(x * 0.6, y * 0.79, 0.05), BRASS); }
            let coat = k.taper(0.2, 0.44, 0.55, Vec3::ZERO, OXBLOOD); put(k, coat, vec3(0.0, -0.42, 0.0), 0.0, vec3(1.0, 1.0, 0.2));
            k.cube(vec3(0.16, 0.34, 0.05), vec3(0.0, -0.36, 0.08), CREAM);
            let h = k.ball(0.25, Vec3::ZERO, Mat::new(0xE7B48A)); put(k, h, vec3(0.0, 0.08, 0.02), 0.0, vec3(0.92, 1.12, 0.35));
            for s in [-1.0, 1.0] {
                let w = k.cube(vec3(0.14, 0.09, 0.05), Vec3::ZERO, SOOT); put(k, w, vec3(s * 0.07, -0.2, 0.1), s * 0.35, Vec3::ONE);
                let m = k.ball(0.13, Vec3::ZERO, beard); put(k, m, vec3(s * 0.12, -0.03, 0.1), s * 0.35, vec3(1.2, 0.42, 0.3));
                k.ball(0.028, vec3(s * 0.085, 0.13, 0.11), SOOT);
                let b = k.cube(vec3(0.12, 0.03, 0.03), Vec3::ZERO, beard); put(k, b, vec3(s * 0.09, 0.2, 0.11), s * 0.3, Vec3::ONE);
            }
            hoop(k, 0.065, 0.013, vec3(0.085, 0.13, 0.12), BRASS);
            k.ball(0.045, vec3(0.0, 0.05, 0.12), Mat::new(0xD99A74));
            k.cube(vec3(0.62, 0.06, 0.06), vec3(0.0, 0.31, 0.06), SOOT); k.cube(vec3(0.42, 0.28, 0.05), vec3(0.0, 0.46, 0.04), SOOT); k.cube(vec3(0.43, 0.06, 0.06), vec3(0.0, 0.37, 0.05), MOSS_LT);
            k.cube(vec3(0.46, 0.13, 0.04), vec3(0.0, -0.785, 0.09), BRASS);
        });
        // picture rail it slides on
        k.cube(vec3(2.4, 0.05, 0.05), vec3(0.5, y + 0.9, 0.1), BRASS);
        for x in [-0.7, 1.7] { k.ball(0.06, vec3(x, y + 0.9, 0.1), BRASS); }
    });
    // cabinet with the gramophone
    k.cube(vec3(1.45, 0.75, 0.62), vec3(0.0, 0.5, 0.33), HONEY); k.cube(vec3(1.6, 0.1, 0.74), vec3(0.0, 0.92, 0.37), DARK_OAK); k.cube(vec3(1.5, 0.14, 0.66), vec3(0.0, 0.1, 0.33), DARK_OAK);
    for s in [-1.0, 1.0] { k.cube(vec3(0.6, 0.54, 0.05), vec3(s * 0.34, 0.5, 0.65), HONEY_LT); k.ball(0.045, vec3(s * 0.1, 0.52, 0.7), BRASS); }
    k.model("gramophone", vec3(-0.25, 0.97, 0.38), -25.0, 0.95);
    books(k, vec3(0.5, 0.97, 0.38), 0.2, 3);
}

fn tube(k: &mut Kit) {
    let g = k.group(vec3(-4.42, 0.0, -4.42));
    k.prop(g, PropId::Tube);
    k.on(g, |k| {
        k.cyl(0.42, 0.16, vec3(0.0, 0.08, 0.0), DARK_OAK);
        k.cyl(0.3, 1.35, vec3(0.0, 0.8, 0.0), BRASS); k.ring(0.31, 0.05, vec3(0.0, 0.22, 0.0), COPPER); k.ring(0.31, 0.06, vec3(0.0, 1.46, 0.0), COPPER);
        let glass = k.cyl(0.23, 3.1, vec3(0.0, 3.0, 0.0), Mat::new(0xBFE0D6).satin().alpha(0.3));
        k.commands.entity(glass).insert(NotShadowCaster);
        for y in [2.25, 3.1, 3.95] { k.ring(0.245, 0.045, vec3(0.0, y, 0.0), BRASS); }
        k.cyl(0.32, 0.3, vec3(0.0, 4.72, 0.0), BRASS); k.ring(0.32, 0.05, vec3(0.0, 4.56, 0.0), COPPER);
        let c = k.group(vec3(0.0, 2.68, 0.0));
        k.idle(c, Idle::Bob(0.16, 3.2));
        k.on(c, |k| { k.cyl(0.15, 0.4, Vec3::ZERO, OXBLOOD); k.cyl(0.17, 0.07, vec3(0.0, 0.2, 0.0), BRASS); k.cyl(0.17, 0.07, vec3(0.0, -0.2, 0.0), BRASS); });
        // hatch and gauge face the room corner to corner
        let f = k.group_t(Transform::from_rotation(Quat::from_rotation_y(PI / 4.0)));
        k.on(f, |k| {
            k.cube(vec3(0.36, 0.5, 0.1), vec3(0.0, 0.72, 0.29), COPPER); k.cube(vec3(0.24, 0.36, 0.06), vec3(0.0, 0.72, 0.34), SOOT); k.cube(vec3(0.3, 0.07, 0.1), vec3(0.0, 0.94, 0.38), BRASS);
            disc(k, 0.16, 0.08, vec3(0.0, 1.22, 0.32), BRASS); disc(k, 0.125, 0.03, vec3(0.0, 1.22, 0.365), CREAM);
            let n = k.group(vec3(0.0, 1.19, 0.39)); k.idle(n, Idle::Swing(Vec3::Z * 0.7, 2.3)); k.on(n, |k| k.cube(vec3(0.018, 0.12, 0.012), vec3(0.0, 0.05, 0.0), OXBLOOD));
        });
    });
}

fn grandfather(k: &mut Kit) {
    let g = k.group(vec3(0.0, 0.0, 0.42));
    k.prop(g, PropId::GrandfatherClock);
    k.on(g, |k| {
        k.model("grandfather_body", Vec3::ZERO, 0.0, 1.0);
        let c = vec3(0.0, 2.9, 0.25);
        disc(k, 0.405, 0.03, c, CREAM); hoop(k, 0.27, 0.008, c + Vec3::Z * 0.016, BRASS);
        for i in 0..12 {
            let a = i as f32 * TAU / 12.0;
            let t = k.cube(if i % 3 == 0 { vec3(0.045, 0.1, 0.014) } else { vec3(0.022, 0.065, 0.014) }, Vec3::ZERO, SOOT);
            k.pose(t, Transform::from_translation(c + vec3(a.sin() * 0.345, a.cos() * 0.345, 0.018)).with_rotation(Quat::from_rotation_z(-a)));
        }
        let hour = k.group(c + Vec3::Z * 0.035);
        k.anim(hour, Anim::RotZ(-TAU), |g| ((g.study.hands.0 % 12) as f32 + g.study.hands.1 as f32 / 60.0) / 12.0);
        k.on(hour, |k| { k.cube(vec3(0.045, 0.2, 0.014), vec3(0.0, 0.08, 0.0), SOOT); disc(k, 0.045, 0.014, vec3(0.0, 0.18, 0.0), SOOT); });
        let min = k.group(c + Vec3::Z * 0.055);
        k.anim(min, Anim::RotZ(-TAU), |g| g.study.hands.1 as f32 / 60.0);
        k.on(min, |k| k.cube(vec3(0.028, 0.33, 0.012), vec3(0.0, 0.14, 0.0), OXBLOOD));
        disc(k, 0.04, 0.05, c + Vec3::Z * 0.06, BRASS);
        // pendulum: hangs still until the cog is in
        for running in [false, true] {
            let p = k.group(vec3(0.0, 2.12, -0.02));
            k.show(p, move |g| g.study.cog_fitted == running);
            if running { k.idle(p, Idle::Swing(Vec3::Z * 0.17, 2.0)); }
            k.on(p, |k| { k.cube(vec3(0.03, 0.85, 0.02), vec3(0.0, -0.42, 0.0), BRASS); disc(k, 0.155, 0.05, vec3(0.0, -0.92, 0.0), GOLD.glow(0.15)); hoop(k, 0.12, 0.012, vec3(0.0, -0.92, 0.03), COPPER); });
        }
        // the movement: one cog conspicuously absent
        let m = vec3(0.0, 1.86, 0.17);
        for x in [-0.17, 0.17] {
            let at = m + vec3(x, 0.2, 0.0);
            let still = cog(k, 0.1, 0.05, 9, at, COPPER); k.show(still, |g| !g.study.cog_fitted);
            let moving = k.group(at); k.show(moving, |g| g.study.cog_fitted); k.on(moving, |k| turning(k, 0.1, 9, Vec3::ZERO, COPPER, -1.4));
        }
        let gap = k.group(m);
        k.show(gap, |g| !g.study.cog_fitted);
        k.on(gap, |k| { disc(k, 0.2, 0.03, Vec3::ZERO, SOOT); for i in 0..10 { let a = i as f32 * TAU / 10.0; k.ball(0.022, vec3(a.cos() * 0.2, a.sin() * 0.2, 0.03), Mat::new(LAMP).glow(1.6)); } disc(k, 0.035, 0.1, vec3(0.0, 0.0, 0.03), IRON); });
        let fitted = k.group(m);
        k.show(fitted, |g| g.study.cog_fitted);
        k.on(fitted, |k| turning(k, 0.23, 12, Vec3::Z * 0.04, GOLD.glow(0.25), 0.6));
        lamp(k, 0.06, vec3(0.0, 3.36, 0.34), |g| g.study.clock_ok);
    });
}

fn window_and_bench(k: &mut Kit) {
    let c = vec3(0.0, 2.2, 0.0);
    let sky = k.cube_b(vec3(1.6, 1.6, 0.02), 0.002, c + Vec3::Z * 0.02, Mat::new(0xFFEFC2).glow(0.9)); no_shadow(k, sky);
    for (x, r, m) in [(-0.45, 0.42, Mat::new(0xA9BE8C).glow(0.35)), (0.4, 0.55, Mat::new(0x93AD7E).glow(0.3))] { let h = k.ball(r, Vec3::ZERO, m); k.pose(h, Transform::from_translation(c + vec3(x, -0.78, 0.03)).with_scale(vec3(1.0, 0.8, 0.04))); }
    frame(k, 1.8, 1.8, 0.12, 0.16, c + Vec3::Z * 0.08, DARK_OAK);
    k.cube(vec3(0.07, 1.6, 0.08), c + Vec3::Z * 0.07, HONEY); for y in [-0.27, 0.27] { k.cube(vec3(1.6, 0.06, 0.08), c + vec3(0.0, y, 0.07), HONEY); }
    k.cube(vec3(2.1, 0.1, 0.34), vec3(0.0, 1.32, 0.17), HONEY_LT);
    // curtains
    let rod = k.cyl(0.035, 2.7, Vec3::ZERO, BRASS); k.pose(rod, Transform::from_xyz(0.0, 3.2, 0.2).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    for s in [-1.0, 1.0] {
        k.ball(0.07, vec3(s * 1.35, 3.2, 0.2), BRASS);
        for i in 0..4 { k.taper(0.075, 0.085, 1.78 - i as f32 * 0.03, vec3(s * (0.86 + i as f32 * 0.12), 2.3, 0.2), if i % 2 == 0 { MOSS } else { MOSS_LT }); }
        k.cube(vec3(0.5, 0.07, 0.24), vec3(s * 1.04, 1.95, 0.2), BRASS);
    }
    // sunbeams
    for x in [-0.4f32, 0.4] { for y in [-0.42f32, 0.42] {
        let b = k.cube_b(vec3(0.66, 0.5, 5.4), 0.01, Vec3::ZERO, Mat::new(0xFFE9A8).alpha(0.06).glow(0.25)); no_shadow(k, b);
        k.pose(b, Transform::from_xyz(x, 0.85 + y, 2.35).with_rotation(Quat::from_rotation_x(0.52)));
    } }
    k.light(vec3(0.0, 2.3, 0.9), 0xFFE2A0, 60_000.0, 5.0);
    // bench under the window
    k.model("workbench", vec3(0.0, 0.0, 0.62), 0.0, 1.0);
    for (x, z, r, t, m) in [(0.15, 0.72, 0.16, 10, BRASS), (0.42, 0.85, 0.1, 8, COPPER), (0.38, 0.55, 0.12, 9, STEEL)] { k.gear(r, 0.05, t, vec3(x, 1.09, z), m); }
    k.cyl(0.14, 0.05, vec3(0.92, 1.08, 0.55), BRASS); k.cyl(0.025, 0.4, vec3(0.92, 1.28, 0.55), BRASS); k.taper(0.1, 0.24, 0.18, vec3(0.92, 1.52, 0.55), Mat::new(0x4F8A62).satin().glow(0.35)); k.ball(0.08, vec3(0.92, 1.43, 0.55), Mat::new(LAMP).glow(2.0));
    // clock under repair beneath a bell jar
    k.cyl(0.25, 0.06, vec3(-0.35, 1.09, 0.6), DARK_OAK); mini_clock(k, vec3(-0.35, 1.12, 0.6), 0.14, BRASS, false, 0.8);
    let jar = k.cyl(0.22, 0.42, vec3(-0.35, 1.33, 0.6), Mat::new(0xDDF0E8).satin().alpha(0.2)); no_shadow(k, jar); k.ball(0.04, vec3(-0.35, 1.57, 0.6), BRASS);
    // shelves of small clocks between the window and the tall clock
    for y in [1.65, 2.35] { k.cube(vec3(0.72, 0.07, 0.34), vec3(-1.95, y, 0.17), DARK_OAK); }
    mini_clock(k, vec3(-2.08, 2.385, 0.18), 0.15, OXBLOOD, true, 0.6); mini_clock(k, vec3(-1.74, 2.385, 0.18), 0.12, MOSS, false, 0.9); mini_clock(k, vec3(-1.76, 1.685, 0.18), 0.15, HONEY_LT, false, 0.45);
    k.taper(0.09, 0.06, 0.18, vec3(-2.12, 1.77, 0.18), COPPER); k.ball(0.13, vec3(-2.12, 1.93, 0.18), MOSS);
    // a train of gears running to the wall clock
    for (x, y, r, t, m, s) in [(-1.12, 3.98, 0.42, 18, BRASS, 0.3), (-1.68, 3.62, 0.27, 12, COPPER, -0.45), (-1.7, 4.26, 0.3, 13, Mat::new(0xC99A4A).metal(), -0.42)] { disc(k, 0.05, 0.12, vec3(x, y, 0.06), IRON); turning(k, r, t, vec3(x, y, 0.14), m, s); }
}

fn wall_clock(k: &mut Kit) {
    let g = k.group(vec3(0.0, 4.0, 0.0));
    k.prop(g, PropId::WallClock);
    k.on(g, |k| {
        disc(k, 0.68, 0.26, vec3(0.0, 0.0, 0.13), DARK_OAK); hoop(k, 0.64, 0.05, vec3(0.0, 0.0, 0.26), HONEY); disc(k, 0.56, 0.02, vec3(0.0, 0.0, 0.26), SOOT);
        k.cube(vec3(0.5, 0.12, 0.26), vec3(0.0, 0.72, 0.14), DARK_OAK); k.ball(0.09, vec3(0.0, 0.84, 0.14), BRASS);
        // what the door hides: a little lit movement and an empty crank hook
        let i = k.group(vec3(0.0, 0.0, 0.28));
        k.show(i, |g| g.study.wall_clock_open);
        k.on(i, |k| { turning(k, 0.26, 12, vec3(-0.18, 0.12, 0.02), BRASS, 0.8); turning(k, 0.18, 9, vec3(0.2, -0.08, 0.02), COPPER, -1.1); disc(k, 0.05, 0.12, vec3(-0.05, -0.32, 0.05), BRASS); k.light(vec3(0.0, 0.0, 0.4), LAMP, 12_000.0, 2.0); });
        let d = k.group(vec3(-0.6, 0.0, 0.29));
        k.anim(d, Anim::RotY(-1.95), |g| g.study.wall_clock_open as u8 as f32);
        k.on(d, |k| {
            let c = Vec3::X * 0.6;
            disc(k, 0.57, 0.05, c, CREAM); hoop(k, 0.58, 0.055, c + Vec3::Z * 0.03, BRASS);
            for i in 0..6 {
                let a = i as f32 * TAU / 6.0 + PI / 6.0;
                let p = c + vec3(a.sin() * 0.37, a.cos() * 0.37, 0.0);
                disc(k, 0.145, 0.05, p + Vec3::Z * 0.03, BRASS);
                k.live_face(Vec2::splat(0.19), p + Vec3::Z * 0.056, Vec3::Z, 0.0, move |g| Face::glyph(g.study.dial[i], 0xFFF6DC, Some(0x5A3A20)));
            }
            // one lamp per symbol entered so far
            for i in 0..4usize { let a = i as f32 * TAU / 4.0 + PI / 4.0; let b = k.ball(0.036, c + vec3(a.sin() * 0.14, a.cos() * 0.14, 0.04), Mat::new(0x8A7448)); k.glow(b, LAMP, move |g| if g.study.clock_entry.len() > i { 3.0 } else { 0.0 }); }
            let h = k.group(c + Vec3::Z * 0.07); k.idle(h, Idle::Spin(Vec3::Z * -0.25)); k.on(h, |k| k.cube(vec3(0.03, 0.2, 0.015), vec3(0.0, 0.08, 0.0), SOOT));
            disc(k, 0.04, 0.05, c + Vec3::Z * 0.07, BRASS);
        });
    });
}

fn mirror(k: &mut Kit) {
    let g = k.group(Vec3::ZERO);
    k.prop(g, PropId::Mirror);
    k.on(g, |k| {
        k.model("vanity", vec3(0.0, 0.0, 0.42), 0.0, 1.0);
        for s in [-1.0, 1.0] { k.cyl(0.045, 1.0, vec3(s * 0.62, 1.5, 0.42), BRASS); k.ball(0.075, vec3(s * 0.62, 2.03, 0.42), BRASS); }
        k.cube(vec3(1.3, 0.07, 0.12), vec3(0.0, 1.07, 0.42), DARK_OAK); k.cyl(0.05, 0.24, vec3(0.0, 1.14, 0.42), BRASS);
        let m = k.group_t(Transform::from_xyz(0.0, 1.98, 0.42).with_rotation(Quat::from_rotation_y(-0.6)));
        k.anim(m, Anim::RotY(1.1), |g| g.study.mirror_turned as u8 as f32);
        k.on(m, |k| {
            let oval = |z: f32| Transform::from_xyz(0.0, 0.0, z).with_rotation(Quat::from_rotation_x(FRAC_PI_2)).with_scale(vec3(0.68, 1.0, 0.98));
            let b = k.cyl(0.8, 0.07, Vec3::ZERO, DARK_OAK); k.pose(b, oval(0.0));
            let r = k.ring(0.78, 0.06, Vec3::ZERO, BRASS); k.pose(r, oval(0.03));
            let gl = k.cyl(0.74, 0.02, Vec3::ZERO, Mat::new(0xC4DAD2).satin().glow(0.12)); k.pose(gl, oval(0.045));
            for (x, l) in [(-0.2, 0.7), (-0.06, 0.95)] { let s = k.cube_b(vec3(0.06, l, 0.004), 0.001, Vec3::ZERO, Mat::new(0xEEF7F0).glow(0.25)); k.pose(s, Transform::from_xyz(x, 0.12, 0.057).with_rotation(Quat::from_rotation_z(-0.45))); k.show(s, |g| !g.study.mirror_turned); }
            k.ball(0.09, vec3(0.0, 0.8, 0.03), BRASS); for s in [-1.0, 1.0] { k.ball(0.055, vec3(s * 0.12, 0.79, 0.03), COPPER); }
            let f = k.live_face(vec2(0.82, 0.42), vec3(0.0, 0.0, 0.062), Vec3::Z, 0.25, |g| Face::text(g.study.mirror_half_reflected(), 0x7A2E28, Some(0xC4DAD2))); k.show(f, |g| g.study.mirror_turned);
        });
        // crank socket on the post; the crank appears once fitted
        k.cube(vec3(0.16, 0.16, 0.16), vec3(0.62, 1.3, 0.5), IRON); k.cube(vec3(0.07, 0.07, 0.02), vec3(0.62, 1.3, 0.59), SOOT);
        let c = k.group(vec3(0.62, 1.3, 0.6));
        k.show(c, |g| g.study.mirror_turned); k.anim(c, Anim::RotZ(-TAU), |g| g.study.mirror_turned as u8 as f32);
        k.on(c, |k| { disc(k, 0.05, 0.12, Vec3::Z * 0.03, BRASS); k.cube(vec3(0.05, 0.26, 0.04), vec3(0.0, 0.1, 0.08), BRASS); disc(k, 0.04, 0.16, vec3(0.0, 0.21, 0.16), OXBLOOD); });
        k.taper(0.04, 0.09, 0.18, vec3(-0.5, 1.1, 0.62), Mat::new(0x9FC2B0).satin()); k.ball(0.045, vec3(-0.5, 1.22, 0.62), BRASS); k.cyl(0.08, 0.08, vec3(-0.3, 1.05, 0.68), OXBLOOD);
    });
}

fn hatch(k: &mut Kit) {
    let c = vec3(0.0, 3.95, 0.0);
    frame(k, 1.46, 1.16, 0.14, 0.18, c + Vec3::Z * 0.09, DARK_OAK);
    let sky = k.cube(vec3(1.2, 0.94, 0.03), c + Vec3::Z * 0.03, SOOT); k.glow(sky, 0xFFD98A, |g| if g.study.done { 1.6 } else { 0.0 });
    let d = k.group(c + vec3(0.0, 0.44, 0.13)); // top hinge
    k.anim(d, Anim::RotX(-1.75), |g| g.study.done as u8 as f32);
    k.on(d, |k| {
        for i in 0..4 { k.cube(vec3(0.285, 0.88, 0.07), vec3(-0.435 + i as f32 * 0.29, -0.44, 0.0), if i % 2 == 0 { HONEY } else { HONEY_LT }); }
        for y in [-0.16, -0.72] { k.cube(vec3(1.1, 0.07, 0.04), vec3(0.0, y, 0.05), IRON); }
        hoop(k, 0.07, 0.02, vec3(0.0, -0.8, 0.09), BRASS);
        k.face(vec2(0.7, 0.24), vec3(0.0, -0.44, 0.045), Vec3::Z, Face { rows: vec![vec![Cell::Glyph(Glyph::Arrow, 0), Cell::Text("ATTIC".into())]], fg: INK, bg: Some(0xCF9C5E) }, 0.0);
    });
    // folding ladder: hangs down once the way is open
    let l = k.group(c + vec3(0.0, -0.4, 0.3));
    k.show(l, |g| g.study.done);
    k.on(l, |k| { for s in [-1.0, 1.0] { k.cube(vec3(0.07, 2.9, 0.07), vec3(s * 0.3, -1.3, 0.35), HONEY_LT); } for i in 0..7 { k.cube(vec3(0.6, 0.06, 0.08), vec3(0.0, -0.1 - i as f32 * 0.4, 0.35), HONEY); } });
}

fn exit_lever(k: &mut Kit) {
    let g = k.group(vec3(0.0, 1.9, 0.0));
    k.prop(g, PropId::ExitLever);
    k.on(g, |k| {
        k.cube(vec3(1.2, 1.9, 0.14), vec3(0.0, 0.0, 0.07), DARK_OAK); k.cube(vec3(0.98, 1.66, 0.1), vec3(0.0, 0.0, 0.14), BRASS); k.cube(vec3(0.26, 1.3, 0.06), vec3(0.0, 0.02, 0.18), SOOT);
        for (x, y) in [(-0.38, -0.6), (0.38, -0.6), (-0.38, 0.7), (0.38, 0.7)] { disc(k, 0.05, 0.05, vec3(x, y, 0.2), COPPER); }
        for s in [-1.0, 1.0] { disc(k, 0.2, 0.1, vec3(s * 0.2, -0.28, 0.25), COPPER); }
        let axle = k.cyl(0.09, 0.66, Vec3::ZERO, IRON); k.pose(axle, Transform::from_xyz(0.0, -0.28, 0.32).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        let arm = k.group_t(Transform::from_xyz(0.0, -0.28, 0.32).with_rotation(Quat::from_rotation_x(0.25)));
        k.anim(arm, Anim::RotX(1.85), |g| g.study.levers[0].is_some() as u8 as f32);
        k.on(arm, |k| {
            k.cube(vec3(0.15, 1.05, 0.13), vec3(0.0, 0.5, 0.0), GOLD);
            let h = k.cyl(0.1, 0.62, Vec3::ZERO, OXBLOOD); k.pose(h, Transform::from_xyz(0.0, 1.08, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            for s in [-1.0, 1.0] { k.ball(0.12, vec3(s * 0.33, 1.08, 0.0), BRASS); }
        });
        // lock bar until the tall clock agrees
        let lock = k.group(vec3(0.0, 0.16, 0.56));
        k.show(lock, |g| !g.study.clock_ok);
        k.on(lock, |k| { k.cube(vec3(0.94, 0.12, 0.08), Vec3::ZERO, IRON); k.cube(vec3(0.26, 0.24, 0.12), vec3(0.0, -0.1, 0.05), STEEL); disc(k, 0.035, 0.03, vec3(0.0, -0.09, 0.115), SOOT); for s in [-1.0, 1.0] { k.cube(vec3(0.08, 0.12, 0.4), vec3(s * 0.44, 0.0, -0.2), IRON); } });
        k.cube(vec3(0.7, 0.34, 0.2), vec3(0.0, 1.16, 0.1), DARK_OAK); lamp(k, 0.15, vec3(0.0, 1.18, 0.22), |g| g.study.levers_live());
        k.face(vec2(0.62, 0.2), vec3(0.0, -0.72, 0.195), Vec3::Z, Face::text("EXIT", INK, Some(0xE3A535)), 0.0);
    });
    k.pipe(0.05, &[vec3(0.0, 3.2, 0.1), vec3(0.0, 4.4, 0.1), vec3(-0.9, 4.4, 0.1)], COPPER);
}

fn furniture(k: &mut Kit) {
    k.model("rug_round", vec3(-0.1, 0.02, 0.2), 0.0, 1.45);
    let d = k.group_t(Transform::from_xyz(0.35, 0.05, 0.0).with_rotation(Quat::from_rotation_y(0.62)));
    k.on(d, |k| {
        k.model("desk_victorian", Vec3::ZERO, 0.0, 1.0);
        // a carriage movement mid-surgery
        k.cube(vec3(0.7, 0.06, 0.4), vec3(-0.1, 1.04, 0.0), DARK_OAK);
        for s in [-1.0, 1.0] { k.cube(vec3(0.05, 0.5, 0.26), vec3(-0.1 + s * 0.3, 1.31, 0.0), BRASS); }
        turning(k, 0.21, 14, vec3(-0.2, 1.32, 0.0), BRASS, 0.7); turning(k, 0.13, 9, vec3(0.08, 1.42, 0.02), COPPER, -1.1); k.cube(vec3(0.66, 0.05, 0.26), vec3(-0.1, 1.57, 0.0), BRASS);
        // papers, ink, lamp, books
        for (x, z, r) in [(0.45, 0.22, 0.3f32), (0.55, 0.14, -0.2), (-0.65, 0.25, 0.15)] { let p = k.cube_b(vec3(0.3, 0.012, 0.4), 0.002, Vec3::ZERO, PAPER); k.pose(p, Transform::from_xyz(x, 1.012 + r.abs() * 0.02, z).with_rotation(Quat::from_rotation_y(r))); }
        k.cyl(0.07, 0.1, vec3(0.75, 1.05, -0.05), SOOT); let q = k.cube(vec3(0.02, 0.36, 0.05), Vec3::ZERO, CREAM); k.pose(q, Transform::from_xyz(0.79, 1.24, -0.05).with_rotation(Quat::from_rotation_z(-0.35)));
        books(k, vec3(-0.85, 1.0, -0.22), 0.3, 4);
        k.cyl(0.13, 0.05, vec3(0.8, 1.02, -0.32), BRASS); k.cyl(0.025, 0.5, vec3(0.8, 1.25, -0.32), BRASS); k.taper(0.11, 0.25, 0.22, vec3(0.8, 1.53, -0.32), Mat::new(0xF4D58A).glow(0.7)); k.light(vec3(0.6, 1.5, 0.1), LAMP, 20_000.0, 3.5);
        k.model("stool", vec3(0.1, 0.0, 0.95), 0.0, 0.85);
    });
    // reading corner
    k.model("armchair", vec3(-2.3, 0.05, 1.7), 78.0, 0.95);
    k.cyl(0.33, 0.05, vec3(-1.9, 0.62, 3.0), DARK_OAK); k.cyl(0.05, 0.58, vec3(-1.9, 0.32, 3.0), DARK_OAK); k.taper(0.08, 0.24, 0.08, vec3(-1.9, 0.07, 3.0), DARK_OAK);
    k.cyl(0.1, 0.02, vec3(-1.98, 0.66, 3.06), CREAM); k.taper(0.075, 0.05, 0.11, vec3(-1.98, 0.72, 3.06), CREAM); books(k, vec3(-1.8, 0.645, 2.88), 0.9, 1);
    k.model("globe", vec3(1.75, 0.02, -2.5), 30.0, 1.05);
    k.model("potted_fern", vec3(4.4, 0.02, 1.0), 20.0, 0.95);
    k.model("crate", vec3(-3.9, 0.02, 4.3), 18.0, 0.75);
    for (x, z, r, a, m) in [(-0.1, 0.0, 0.24, 0.9, BRASS), (0.12, 0.08, 0.18, -0.7, COPPER), (0.05, -0.12, 0.2, 0.3, STEEL)] { let g = k.gear(r, 0.06, 11, Vec3::ZERO, m); k.pose(g, Transform::from_xyz(-3.9 + x, 0.74, 4.3 + z).with_rotation(Quat::from_rotation_z(a))); }
    books(k, vec3(-2.7, 0.02, 4.35), 0.5, 5);
    k.gear(0.42, 0.09, 16, vec3(1.2, 0.07, 4.2), BRASS); k.gear(0.24, 0.08, 10, vec3(1.45, 0.15, 4.05), COPPER);
    k.model("barrel", vec3(4.45, 0.02, 4.4), 200.0, 0.7);
}

fn crow(k: &mut Kit) {
    let g = k.group(vec3(3.7, 0.02, -1.0));
    k.prop(g, PropId::Crow);
    k.on(g, |k| {
        k.taper(0.12, 0.36, 0.12, vec3(0.0, 0.06, 0.0), DARK_OAK); k.cyl(0.075, 0.85, vec3(0.0, 0.5, 0.0), HONEY); k.ball(0.12, vec3(0.0, 0.5, 0.0), BRASS); k.cyl(0.46, 0.08, vec3(0.0, 0.93, 0.0), DARK_OAK); k.ring(0.45, 0.025, vec3(0.0, 0.93, 0.0), BRASS);
        let b = k.group_t(Transform::from_xyz(0.0, 0.97, 0.0).with_scale(Vec3::splat(1.35)));
        k.on(b, |k| {
            k.model("crow", Vec3::ZERO, 0.0, 1.0);
            // the glass eye: a feathered lid folds up when it opens
            let n = vec3(0.74, 0.0, 0.67);
            let e = vec3(0.088, 0.685, 0.137) + n * 0.02;
            let open = |g: &Game| g.study.crow_open as u8 as f32;
            let lid = k.ball(0.082, e, Mat::new(0x39404A));
            k.anim(lid, Anim::Move(vec3(-0.03, 0.075, -0.03)), open); k.anim(lid, Anim::Scale(vec3(0.9, 0.25, 0.9)), open);
            let h = k.ring(0.078, 0.014, Vec3::ZERO, BRASS); k.pose(h, Transform::from_translation(e).with_rotation(Quat::from_rotation_arc(Vec3::Y, n.normalize())));
            k.glow(h, LAMP, |g| if g.study.crow_open { 2.5 } else { 0.0 });
        });
        // reading glass that appears beside the open eye
        let l = k.group_t(Transform::from_xyz(0.36, 0.97, -0.24).with_rotation(Quat::from_rotation_y(PI / 4.0)));
        k.on(l, |k| {
            k.cyl(0.025, 1.25, vec3(0.0, 0.62, 0.0), BRASS); k.ball(0.045, vec3(0.0, 1.25, 0.0), BRASS);
            let o = k.group(vec3(0.0, 0.92, 0.04));
            k.show(o, |g| g.study.crow_open);
            k.on(o, |k| { let c = vec3(0.4, 0.0, 0.0); disc(k, 0.33, 0.03, c, CREAM); hoop(k, 0.33, 0.04, c, BRASS); k.live_face(vec2(0.5, 0.26), c + Vec3::Z * 0.018, Vec3::Z, 0.2, |g| Face::text(g.study.crow_half(), INK, Some(0xF6EBC6))); });
        });
    });
}

fn blueprint(k: &mut Kit) {
    const BLUE: u32 = 0x2F5F86;
    let g = k.group_t(Transform::from_xyz(3.2, 0.02, 3.2).with_rotation(Quat::from_rotation_y(PI / 4.0)));
    k.prop(g, PropId::Blueprint);
    k.on(g, |k| {
        for s in [-1.0, 1.0] { k.cube(vec3(0.1, 0.72, 0.1), vec3(s * 0.7, 0.36, -0.2), DARK_OAK); k.cube(vec3(0.12, 0.1, 0.9), vec3(s * 0.7, 0.05, 0.0), DARK_OAK); k.ball(0.07, vec3(s * 0.8, 0.66, -0.12), BRASS); }
        k.cube(vec3(1.4, 0.08, 0.08), vec3(0.0, 0.3, -0.2), HONEY);
        let b = k.group_t(Transform::from_xyz(0.0, 0.76, 0.0).with_rotation(Quat::from_rotation_x(-0.85)));
        k.on(b, |k| {
            let line = Mat::new(0xCFE3EC);
            k.cube(vec3(1.95, 1.25, 0.09), Vec3::ZERO, HONEY_LT); k.cube(vec3(1.95, 0.08, 0.16), vec3(0.0, -0.6, 0.06), DARK_OAK);
            k.cube_b(vec3(1.72, 1.02, 0.02), 0.004, vec3(0.0, 0.03, 0.055), Mat::new(BLUE));
            frame(k, 1.64, 0.94, 0.015, 0.006, vec3(0.0, 0.03, 0.067), line);
            for i in 0..8usize {
                let c = vec3(-0.585 + (i % 4) as f32 * 0.39, 0.24 - (i / 4) as f32 * 0.42, 0.068);
                frame(k, 0.36, 0.36, 0.014, 0.008, c, line);
                k.live_face(Vec2::splat(0.31), c, Vec3::Z, 0.0, move |g| STAMPS[g.stamps[i] as usize].map_or(Face::blank(Some(BLUE)), |s| Face::glyph(s, 0xF4FAFC, Some(BLUE))));
            }
            for x in [-0.86, 0.86] { disc(k, 0.045, 0.04, vec3(x, 0.54, 0.08), BRASS); }
        });
        let r = k.cyl(0.07, 1.0, Vec3::ZERO, PAPER); k.pose(r, Transform::from_xyz(0.0, 0.4, -0.1).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
    });
}
