//! Chapter 2, 1924: the Curator's clocktower workshop at dusk. Everything visible is bound to `g.tower`.
use crate::{face::{Cell, Face}, kit::*, palette::palette, sim::*};
use bevy::{picking::Pickable, prelude::*};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

const TERRA: Mat = Mat::new(0xBD5943);
const TERRA_DARK: Mat = Mat::new(0x8E3F30);
const SAND: Mat = Mat::new(0xD9CCB5);
const SAND_DARK: Mat = Mat::new(0xB9A585);
const BRONZE: Mat = Mat::new(0xA9793C).metal();
const BRONZE_DARK: Mat = Mat::new(0x6B4B2A).metal();
const INK: Mat = Mat::new(0x2E2320);
const ROPE: Mat = Mat::new(0xC9A66B);
const GLASS: Mat = Mat::new(0xBFEDE6).satin().alpha(0.28);
const CYAN: u32 = 0x32CFC0;
const AMBER: u32 = 0xFFB347;
const CREAM: u32 = 0xF7E9C8;
const DARK: u32 = 0x3A231A;

/// Decoration that must not catch the pointer.
fn ghost(k: &mut Kit, e: Entity) -> Entity { k.commands.entity(e).insert(Pickable::IGNORE); e }
/// Turn a flat (axis Y) part so that its axis points along local +Z.
fn upright(k: &mut Kit, e: Entity, pos: Vec3) -> Entity { k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(FRAC_PI_2))) }
fn disc(k: &mut Kit, r: f32, h: f32, pos: Vec3, m: Mat) -> Entity { let e = k.cyl(r, h, pos, m); upright(k, e, pos) }
fn hoop(k: &mut Kit, r: f32, tube: f32, pos: Vec3, m: Mat) -> Entity { let e = k.ring(r, tube, pos, m); upright(k, e, pos) }
/// Gear facing local +Z, turning slowly; hub and lightening bolts turn with it.
fn wheel(k: &mut Kit, r: f32, teeth: u32, pos: Vec3, m: Mat, speed: f32) {
    let g = k.gear(r, 0.12, teeth, pos, m);
    upright(k, g, pos);
    k.idle(g, Idle::Spin(Vec3::Y * speed));
    k.on(g, |k| {
        k.cyl(r * 0.22, 0.2, Vec3::ZERO, BRASS);
        for i in 0..5 { let a = TAU * i as f32 / 5.0; k.cyl(r * 0.13, 0.14, vec3(a.cos(), 0.0, a.sin()) * r * 0.52, INK); }
    });
}
/// Pivot on the BackX wall: local +Z looks into the room, local +X runs towards the corner.
fn wall_x(k: &mut Kit, pos: Vec3) -> Entity { k.group_t(Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(FRAC_PI_2))) }
fn turned(k: &mut Kit, pos: Vec3, yaw: f32) -> Entity { k.group_t(Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw))) }
/// Milliseconds since the last pull of this rope (None = never).
fn since(g: &Game, long: Option<bool>) -> Option<u64> { g.tower.last_ring.filter(|r| long.is_none_or(|l| l == r.1)).map(|r| g.now.saturating_sub(r.0)) }

pub fn build(k: &mut Kit) {
    let p = palette(Chapter::Clocktower, Era::Curator);
    k.shell(Mat::new(p.floor), Mat::new(p.wall), Mat::new(p.second));
    architecture(k);
    k.on_wall(WallSide::BackX, |k| { clock(k); window(k); valves(k); });
    boiler(k);
    chess(k);
    automaton(k);
    bell(k);
    elevator(k);
    tube(k);
    drafting_table(k);
    clutter(k);
    k.light(vec3(-3.2, 4.6, 1.2), 0xFFB870, 260_000.0, 9.0);
    k.light(vec3(0.4, 4.2, -1.6), 0xFFC890, 160_000.0, 8.0);
    k.light(vec3(3.2, 3.2, 1.8), 0xFF9A5A, 90_000.0, 7.0);
}

fn architecture(k: &mut Kit) {
    // Terracotta tiles in three tones.
    for i in 0..8 { for j in 0..8 {
        let m = match (i * 7 + j * 5 + i * j) % 5 { 0 => Mat::new(0xA94C38), 1 | 2 => Mat::new(0xC66650), _ => TERRA };
        k.cube_b(vec3(1.21, 0.05, 1.21), 0.02, vec3(-4.375 + i as f32 * 1.25, 0.012, -4.375 + j as f32 * 1.25), m);
    } }
    for side in [WallSide::BackX, WallSide::BackZ] {
        k.on_wall(side, |k| {
            let x = side == WallSide::BackX;
            let at = |along: f32, y: f32, out: f32| if x { vec3(-5.0 + out, y, along) } else { vec3(along, y, -5.0 + out) };
            let size = |along: f32, h: f32, deep: f32| if x { vec3(deep, h, along) } else { vec3(along, h, deep) };
            // Wainscot, exposed stones, timber frame.
            k.cube(size(10.0, 0.75, 0.08), at(0.0, 0.62, 0.02), TERRA_DARK);
            k.cube(size(10.0, 0.1, 0.18), at(0.0, 1.03, 0.05), OAK);
            for i in 0..34u32 {
                let (a, b) = ((i * 37 % 97) as f32 / 97.0, (i * 53 % 14) as f32);
                k.cube(size(0.5 + 0.12 * (i % 3) as f32, 0.22, 0.06), at(-4.4 + a * 8.8, 1.3 + b * 0.26, 0.01), if i % 3 == 0 { SAND_DARK } else { Mat::new(0xE4D8C0) });
            }
            for a in [-4.75, 4.85] { k.cube(size(0.32, 5.0, 0.32), at(a, 2.5, 0.12), DARK_OAK); }
            k.cube(size(10.4, 0.34, 0.36), at(0.0, 4.92, 0.05), DARK_OAK);
            for a in [-4.0f32, 4.15] {
                let e = k.cube(size(1.5, 0.2, 0.2), at(a, 4.35, 0.12), DARK_OAK);
                let s = a.signum() * if x { -1.0 } else { 1.0 };
                let r = if x { Quat::from_rotation_x(-FRAC_PI_4 * s * -1.0) } else { Quat::from_rotation_z(FRAC_PI_4 * s) };
                k.pose(e, Transform::from_translation(at(a, 4.35, 0.12)).with_rotation(r));
            }
        });
    }
}

/// The tower's own clock, seen from behind: lit by the sunset, so the hands run backwards.
fn clock(k: &mut Kit) {
    let g = wall_x(k, vec3(-5.0, 4.6, 1.2));
    k.on(g, |k| {
        disc(k, 2.55, 0.34, vec3(0.0, 0.0, -0.13), SAND_DARK);
        for i in 0..24 { let a = TAU * i as f32 / 24.0; let e = k.cube(vec3(0.58, 0.36, 0.42), Vec3::ZERO, if i % 2 == 0 { TERRA } else { SAND });
            k.pose(e, Transform::from_xyz(a.sin() * 2.42, a.cos() * 2.42, 0.02).with_rotation(Quat::from_rotation_z(-a))); }
        // Glass: warm at the rim, hotter in the middle, where the sun is.
        disc(k, 2.24, 0.06, vec3(0.0, 0.0, 0.08), Mat::new(0xF2A765).glow(0.75));
        disc(k, 1.62, 0.06, vec3(0.0, 0.0, 0.1), Mat::new(0xFFCB8A).glow(0.85));
        disc(k, 0.75, 0.06, vec3(0.35, -0.55, 0.11), Mat::new(0xFFE7B5).glow(1.1));
        hoop(k, 2.22, 0.08, vec3(0.0, 0.0, 0.14), BRONZE);
        hoop(k, 1.62, 0.035, vec3(0.0, 0.0, 0.14), INK);
        for i in 0..60 { let a = TAU * i as f32 / 60.0; let e = k.cube(vec3(0.03, 0.12, 0.04), Vec3::ZERO, INK); k.pose(e, Transform::from_xyz(a.sin() * 2.08, a.cos() * 2.08, 0.15).with_rotation(Quat::from_rotation_z(-a))); }
        // Roman numerals, mirrored because we are inside. Characters: I = 1 bar, V and X as crossed bars.
        for (h, num) in ["XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI"].iter().enumerate() {
            let a = -TAU * h as f32 / 12.0;
            let n = k.group_t(Transform::from_xyz(a.sin() * 1.82, a.cos() * 1.82, 0.16).with_rotation(Quat::from_rotation_z(-a)));
            k.on(n, |k| {
                let w = |c: char| if c == 'I' { 0.09 } else { 0.18 };
                let mut x = num.chars().map(w).sum::<f32>() / 2.0;
                for c in num.chars() {
                    x -= w(c) / 2.0;
                    let mut bar = |dx: f32, tilt: f32| { let e = k.cube_b(vec3(0.045, 0.3, 0.05), 0.008, Vec3::ZERO, INK); k.pose(e, Transform::from_xyz(x + dx, 0.0, 0.0).with_rotation(Quat::from_rotation_z(tilt))); };
                    match c { 'I' => bar(0.0, 0.0), 'V' => { bar(-0.04, 0.27); bar(0.04, -0.27); } _ => { bar(0.0, 0.42); bar(0.0, -0.42); } }
                    x -= w(c) / 2.0;
                }
            });
        }
        // The movement, in silhouette against the light.
        wheel(k, 0.92, 22, vec3(-0.62, -0.72, 0.26), BRONZE, 0.12);
        wheel(k, 0.6, 14, vec3(0.62, -1.42, 0.3), COPPER, -0.19);
        wheel(k, 0.5, 12, vec3(0.62, 0.42, 0.24), BRONZE_DARK, -0.22);
        wheel(k, 0.36, 9, vec3(1.34, -0.02, 0.28), BRASS, 0.3);
        for (len, w, speed) in [(1.15f32, 0.15f32, TAU / 720.0), (1.7, 0.1, TAU / 60.0)] {
            let base = k.group_t(Transform::from_xyz(0.0, 0.0, 0.42 + len * 0.03).with_rotation(Quat::from_rotation_z(if len < 1.5 { 1.0 } else { -0.7 })));
            let hand = k.on(base, |k| k.group(Vec3::ZERO));
            k.idle(hand, Idle::Spin(Vec3::Z * speed));
            k.on(hand, |k| {
                k.cube(vec3(w, len, 0.05), vec3(0.0, len / 2.0 - 0.2, 0.0), INK);
                let tip = k.cube(vec3(w * 1.9, w * 1.9, 0.05), Vec3::ZERO, INK);
                k.pose(tip, Transform::from_xyz(0.0, len * 0.72, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_4)));
            });
        }
        disc(k, 0.17, 0.24, vec3(0.0, 0.0, 0.46), BRASS);
    });
    // The rest of the train climbs over the wall top.
    let g = wall_x(k, vec3(-4.68, 0.0, 0.0));
    k.on(g, |k| { wheel(k, 0.72, 16, vec3(2.05, 4.75, 0.0), BRONZE, 0.15); wheel(k, 0.5, 11, vec3(3.18, 5.02, 0.03), COPPER, -0.218); });
}

/// Tall arched window. Three layers of soot, one per wipe.
fn window(k: &mut Kit) {
    let g = wall_x(k, vec3(-5.0, 1.35, -2.75));
    k.prop(g, PropId::Window);
    k.on(g, |k| {
        let w = 1.8;
        // Sky, banded from peach up to violet, continued into the arch.
        for (i, c) in [0xFFD08A, 0xFFB872, 0xF79A62, 0xE27B5C, 0xBE6464].into_iter().enumerate() { k.cube_b(vec3(w, 0.4, 0.05), 0.004, vec3(0.0, 0.2 + i as f32 * 0.39, 0.04), Mat::new(c).glow(0.7)); }
        disc(k, w / 2.0, 0.05, vec3(0.0, 1.95, 0.03), Mat::new(0x9A5A74).glow(0.55));
        disc(k, 0.34, 0.03, vec3(-0.3, 0.72, 0.07), Mat::new(0xFFF0C0).glow(2.0));
        for (x, h, s) in [(-0.72, 0.42, 0.34), (-0.36, 0.28, 0.4), (0.05, 0.5, 0.3), (0.42, 0.34, 0.42), (0.76, 0.6, 0.26)] {
            k.cube_b(vec3(s, h, 0.04), 0.004, vec3(x, h / 2.0, 0.09), Mat::new(0x6B3440));
            let r = k.cube_b(vec3(s * 0.72, s * 0.72, 0.035), 0.004, Vec3::ZERO, Mat::new(0x6B3440));
            k.pose(r, Transform::from_xyz(x, h, 0.09).with_rotation(Quat::from_rotation_z(FRAC_PI_4)));
        }
        // The etched rule.
        let etched = k.face(vec2(1.5, 0.72), vec3(0.0, 1.62, 0.1), Vec3::Z, Face::text("BLACK\nMIRRORS\nWHITE", 0xFFF6DC, None), 0.9);
        k.show(etched, |g| g.tower.wipes >= 3);
        // Soot: each wipe drags one layer aside into the frame.
        for i in 0..3u8 {
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            let m = Mat::new([0x5A4030, 0x4A3528, 0x3E2C24][i as usize]).alpha([0.62, 0.66, 0.72][i as usize]);
            let z = 0.115 + i as f32 * 0.012;
            let l = k.group(vec3(0.0, 0.0, z));
            k.on(l, |k| {
                k.cube_b(vec3(w - 0.02, 1.95, 0.008), 0.001, vec3(0.0, 0.98, 0.0), m);
                let top = disc(k, w / 2.0 - 0.01, 0.008, Vec3::ZERO, m);
                k.pose(top, Transform::from_xyz(0.0, 1.95, -0.004).with_rotation(Quat::from_rotation_x(FRAC_PI_2)));
            });
            k.anim(l, Anim::Move(vec3(s * w * 0.49, 0.0, 0.0)), move |g| (g.tower.wipes > 2 - i) as u8 as f32);
            k.anim(l, Anim::Scale(vec3(0.02, 1.0, 1.0)), move |g| (g.tower.wipes > 2 - i) as u8 as f32);
        }
        // Frame, mullions, sill.
        for x in [-0.98, 0.98] { k.cube(vec3(0.2, 2.1, 0.3), vec3(x, 1.0, 0.1), TERRA); }
        for i in 0..9 { let a = PI * i as f32 / 8.0; let e = k.cube(vec3(0.24, 0.37, 0.3), Vec3::ZERO, if i % 2 == 0 { TERRA } else { SAND }); k.pose(e, Transform::from_xyz(a.cos() * 0.99, 1.98 + a.sin() * 0.99, 0.1).with_rotation(Quat::from_rotation_z(a))); }
        k.cube(vec3(0.06, 2.8, 0.07), vec3(0.0, 1.42, 0.17), BRONZE_DARK);
        for y in [0.98, 1.95] { k.cube(vec3(w, 0.06, 0.07), vec3(0.0, y, 0.17), BRONZE_DARK); }
        k.cube(vec3(2.4, 0.16, 0.5), vec3(0.0, -0.08, 0.2), OAK);
        // Bucket and rag, for the hint.
        k.taper(0.17, 0.13, 0.26, vec3(0.85, 0.13, 0.28), COPPER);
        k.cube(vec3(0.3, 0.05, 0.24), vec3(0.42, 0.03, 0.3), Mat::new(CYAN));
    });
    // Once clean, evening comes in.
    let sun = k.light(vec3(-3.6, 2.4, -2.7), 0xFFC070, 220_000.0, 6.0);
    k.show(sun, |g| g.tower.wipes >= 3);
    let patch = k.group(vec3(-3.4, 0.045, -1.7));
    k.show(patch, |g| g.tower.wipes >= 3);
    k.on(patch, |k| for (x, z) in [(-0.33, -0.33), (0.33, -0.33), (-0.33, 0.33), (0.33, 0.33)] { let e = k.cube_b(vec3(0.58, 0.012, 0.58), 0.002, vec3(x + z * 0.3, 0.0, z), Mat::new(0xFFD28A).glow(0.7).alpha(0.55)); ghost(k, e); });
}

/// Glass steam pipes with three quarter-turn valves. Steam enters from the boiler, open valves let it up, one outlet glows.
fn valves(k: &mut Kit) {
    let g = wall_x(k, vec3(-4.62, 0.0, 0.0));
    k.on(g, |k| {
        // Local x = -room z. Feed main along the bottom from the boiler, outlets gathered on the right.
        let main = |k: &mut Kit, a: Vec3, b: Vec3, r: f32, f: fn(&Game) -> f32| {
            let d = b - a;
            let t = Transform::from_translation((a + b) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize()));
            let steam = k.cyl(r * 0.55, d.length(), Vec3::ZERO, Mat::new(0x9DB8B0)); k.pose(steam, t); k.glow(steam, CYAN, f);
            let glass = k.cyl(r, d.length(), Vec3::ZERO, GLASS); k.pose(glass, t); ghost(k, glass);
            for q in [a, b] { let c = k.cyl(r * 1.3, 0.13, Vec3::ZERO, BRASS); k.pose(c, Transform::from_translation(q).with_rotation(t.rotation)); }
        };
        main(k, vec3(-2.7, 0.62, 0.0), vec3(1.55, 0.62, 0.0), 0.15, |g| if g.tower.cog_free { 0.3 } else { 1.1 });
        for i in 0..3usize {
            let x = -1.55 + i as f32 * 1.18;
            let open: fn(&Game) -> f32 = [|g: &Game| g.tower.valves[0] as u8 as f32 * 1.6, |g: &Game| g.tower.valves[1] as u8 as f32 * 1.6, |g: &Game| g.tower.valves[2] as u8 as f32 * 1.6][i];
            main(k, vec3(x, 0.72, 0.0), vec3(x, 1.2, 0.0), 0.12, |g| if g.tower.cog_free { 0.3 } else { 1.1 });
            main(k, vec3(x, 1.2, 0.0), vec3(x, 2.12, 0.0), 0.12, open);
            let m = [BRASS, COPPER, IRON][i];
            let v = k.group(vec3(x, 1.2, 0.3));
            k.prop(v, PropId::Valve(i as u8));
            k.on(v, |k| {
                disc(k, 0.12, 0.6, vec3(0.0, 0.0, -0.1), BRONZE_DARK);
                let turn = k.group(vec3(0.0, 0.0, 0.16));
                k.anim(turn, Anim::RotZ(-FRAC_PI_2), move |g| g.tower.valves[i] as u8 as f32);
                k.on(turn, |k| {
                    hoop(k, 0.44, 0.075, Vec3::ZERO, m);
                    k.cube(vec3(0.86, 0.1, 0.09), Vec3::ZERO, m);
                    k.cube(vec3(0.1, 0.86, 0.09), Vec3::ZERO, m);
                    // Handle: up = shut, sideways = open.
                    let h = k.ball(0.12, vec3(0.0, 0.46, 0.08), Mat::new(CYAN).satin());
                    k.glow(h, CYAN, move |g| 0.25 + 1.6 * g.tower.valves[i] as u8 as f32);
                });
                disc(k, 0.27, 0.1, vec3(0.0, 0.0, 0.25), m);
                let bg = [0xE3A535, 0xC8703F, 0x4A4E54][i];
                k.face(vec2(0.36, 0.36), vec3(0.0, 0.0, 0.305), Vec3::Z, Face::glyph([Glyph::Triangle, Glyph::Wave, Glyph::Spiral][i], if i == 2 { CREAM } else { DARK }, Some(bg)), 0.25);
            });
            // Steam wisps from an open valve.
            for j in 0..2 { let s = k.ball(0.13 - 0.03 * j as f32, vec3(x + 0.2, 1.95 + 0.22 * j as f32, 0.2), Mat::new(0xEFFFFB).glow(0.4).alpha(0.4)); ghost(k, s); k.idle(s, Idle::Bob(0.09, 2.1 + j as f32)); let s = k.show(s, move |g| g.tower.valves[i]); let _ = s; }
        }
        // Collector and the four pipes that leave for 1994. One is always hot.
        main(k, vec3(-1.55, 2.12, 0.0), vec3(1.55, 2.12, 0.0), 0.1, |g| if g.tower.valves.iter().any(|v| *v) { 1.2 } else { 0.0 });
        for (i, f) in [(|g: &Game| lit(g, 0)) as fn(&Game) -> f32, |g: &Game| lit(g, 1), |g: &Game| lit(g, 2), |g: &Game| lit(g, 3)].into_iter().enumerate() { let x = 1.5 + i as f32 * 0.22; main(k, vec3(x, 0.62, -0.02), vec3(x, 0.12, -0.02), 0.07, f); }
    });
}
fn lit(g: &Game, i: u8) -> f32 { (g.tower.lit() == i && !g.tower.cog_free) as u8 as f32 * 2.2 }

fn boiler(k: &mut Kit) {
    let g = k.group(vec3(-4.05, 0.0, 3.75));
    k.on(g, |k| {
        k.cyl(0.98, 0.24, vec3(0.0, 0.12, 0.0), IRON);
        k.cyl(0.86, 2.1, vec3(0.0, 1.25, 0.0), COPPER);
        let dome = k.ball(0.86, vec3(0.0, 2.3, 0.0), COPPER); k.pose(dome, Transform::from_xyz(0.0, 2.3, 0.0).with_scale(vec3(1.0, 0.5, 1.0)));
        for y in [0.35, 1.15, 2.25] { k.ring(0.87, 0.055, vec3(0.0, y, 0.0), BRASS); }
        for i in 0..14 { let a = TAU * i as f32 / 14.0; k.ball(0.045, vec3(a.cos() * 0.88, 2.12, a.sin() * 0.88), BRASS); }
        // Chimney up past the clock.
        k.pipe(0.17, &[vec3(-0.45, 2.5, 0.55), vec3(-0.45, 3.9, 0.55), vec3(-0.45, 5.6, 0.55)], BRONZE_DARK);
        k.taper(0.3, 0.2, 0.25, vec3(-0.45, 5.7, 0.55), BRONZE);
        for (i, r) in [0.2, 0.28, 0.22].into_iter().enumerate() { let s = k.ball(r, vec3(-0.45 + 0.13 * i as f32, 6.05 + 0.33 * i as f32, 0.55), Mat::new(0xFFF3E2).glow(0.3).alpha(0.5)); ghost(k, s); k.idle(s, Idle::Bob(0.08, 2.4 + 0.7 * i as f32)); }
        // Safety valve and gauge.
        k.cyl(0.07, 0.4, vec3(0.1, 2.85, 0.0), BRASS); k.ball(0.13, vec3(0.1, 3.08, 0.0), BRASS);
        let q = turned(k, vec3(0.0, 0.0, 0.0), FRAC_PI_4 * 1.0);
        k.on(q, |k| {
            // Crest plate faces the player.
            let plate = k.group(vec3(0.0, 1.68, 0.88));
            k.prop(plate, PropId::BoilerPlate);
            k.on(plate, |k| {
                k.cube(vec3(1.06, 1.06, 0.14), Vec3::ZERO, BRASS);
                k.cube(vec3(0.9, 0.9, 0.06), vec3(0.0, 0.0, 0.07), BRONZE_DARK);
                for (x, y) in [(-0.46, -0.46), (0.46, -0.46), (-0.46, 0.46), (0.46, 0.46)] { k.ball(0.05, vec3(x, y, 0.08), STEEL); }
                k.live_face(vec2(0.8, 0.8), vec3(0.0, 0.0, 0.105), Vec3::Z, 0.35, |g| Face::glyph(g.tower.cylinder_glyph[g.tower.crest as usize], CREAM, Some(0x6B3A22)));
            });
            k.cube(vec3(0.8, 0.5, 0.16), vec3(0.0, 0.72, 0.86), IRON);
            for i in 0..4 { let e = k.cube(vec3(0.11, 0.34, 0.05), vec3(-0.25 + i as f32 * 0.166, 0.72, 0.94), Mat::new(0xFF7A2A)); k.glow(e, 0xFF6A1E, |_| 2.4); }
        });
        k.light(vec3(1.3, 0.9, 1.0), 0xFF7A2A, 50_000.0, 3.0);
    });
}

const SQ: f32 = 0.6;
fn kind(ps: &[(Glyph, u8); 3], k: Glyph) -> u8 { ps.iter().find(|p| p.0 == k).map_or(0, |p| p.1) }
/// One chunky chess piece, `m` body and `t` trim. Origin at the base.
fn piece(k: &mut Kit, g: Glyph, m: Mat, t: Mat) {
    let mut e = vec![k.cyl(0.23, 0.09, vec3(0.0, 0.045, 0.0), m), k.ring(0.2, 0.03, vec3(0.0, 0.1, 0.0), t)];
    match g {
        Glyph::Rook => {
            e.push(k.taper(0.14, 0.19, 0.36, vec3(0.0, 0.27, 0.0), m)); e.push(k.cyl(0.21, 0.12, vec3(0.0, 0.5, 0.0), t));
            for i in 0..4 { let a = FRAC_PI_4 + i as f32 * FRAC_PI_2; e.push(k.cube(vec3(0.13, 0.14, 0.13), vec3(a.cos() * 0.15, 0.61, a.sin() * 0.15), m)); }
        }
        Glyph::Bishop => {
            e.push(k.taper(0.08, 0.18, 0.4, vec3(0.0, 0.29, 0.0), m)); e.push(k.ring(0.11, 0.035, vec3(0.0, 0.48, 0.0), t));
            let b = k.ball(0.15, Vec3::ZERO, m); e.push(k.pose(b, Transform::from_xyz(0.0, 0.63, 0.0).with_scale(vec3(1.0, 1.35, 1.0)))); e.push(k.ball(0.055, vec3(0.0, 0.87, 0.0), t));
            let n = k.cube(vec3(0.05, 0.24, 0.2), Vec3::ZERO, t); e.push(k.pose(n, Transform::from_xyz(0.1, 0.7, 0.08).with_rotation(Quat::from_rotation_z(-0.6))));
        }
        _ => {
            e.push(k.taper(0.13, 0.19, 0.16, vec3(0.0, 0.18, 0.0), m));
            let n = k.cube(vec3(0.2, 0.46, 0.22), Vec3::ZERO, m); e.push(k.pose(n, Transform::from_xyz(-0.03, 0.42, 0.0).with_rotation(Quat::from_rotation_z(-0.22))));
            let h = k.cube(vec3(0.4, 0.2, 0.2), Vec3::ZERO, m); e.push(k.pose(h, Transform::from_xyz(0.13, 0.6, 0.0).with_rotation(Quat::from_rotation_z(-0.3))));
            let r = k.cube(vec3(0.07, 0.46, 0.1), Vec3::ZERO, t); e.push(k.pose(r, Transform::from_xyz(-0.14, 0.5, 0.0).with_rotation(Quat::from_rotation_z(-0.22))));
            for z in [-0.06, 0.06] { e.push(k.cube(vec3(0.06, 0.14, 0.06), vec3(0.02, 0.75, z), t)); }
        }
    }
    for x in e { ghost(k, x); }
}

fn chess(k: &mut Kit) {
    let g = k.group(vec3(-1.15, 0.0, 2.35));
    k.on(g, |k| {
        // Table.
        for (x, z) in [(-1.45, -1.45), (1.45, -1.45), (-1.45, 1.45), (1.45, 1.45)] { k.taper(0.17, 0.11, 0.5, vec3(x, 0.27, z), DARK_OAK); }
        k.cube(vec3(3.72, 0.2, 3.72), vec3(0.0, 0.58, 0.0), DARK_OAK);
        k.cube(vec3(3.76, 0.05, 3.76), vec3(0.0, 0.62, 0.0), BRASS);
        k.cube(vec3(3.62, 0.1, 3.62), vec3(0.0, 0.7, 0.0), OAK);
        for i in 0..5u8 {
            let o = (i as f32 - 2.0) * SQ;
            // Column letters front and back, row numbers left and right; row 5 is nearest the Curator.
            for z in [1.65, -1.65] { let f = k.face(vec2(0.3, 0.24), vec3(o, 0.752, z), Vec3::Y, Face::text(((b'a' + i) as char).to_string(), CREAM, None), 0.5); ghost(k, f); }
            for x in [1.65, -1.65] { let f = k.face(vec2(0.3, 0.24), vec3(x, 0.752, -o), Vec3::Y, Face::text((5 - i).to_string(), CREAM, None), 0.5); ghost(k, f); }
        }
        let at = |sq: u8| vec3(((sq % 5) as f32 - 2.0) * SQ, 0.8, (2.0 - (sq / 5) as f32) * SQ);
        for sq in 0..25u8 {
            let dark = (sq / 5 + sq % 5) % 2 == 0;
            let s = k.group(at(sq));
            k.prop(s, PropId::Board(sq));
            k.on(s, |k| {
                let e = k.cube_b(vec3(SQ - 0.025, 0.12, SQ - 0.025), 0.025, vec3(0.0, -0.06, 0.0), if dark { Mat::new(0x9C4634).satin() } else { Mat::new(0xEBDDC0).satin() });
                k.glow(e, CYAN, move |g| if g.tower.selected[0] == Some(sq) { 1.6 } else if g.tower.chess_done { 0.05 } else { 0.0 });
                // Invisible handle around whichever piece stands here, so clicking the piece clicks its square.
                let h = k.cube(vec3(0.44, 0.78, 0.44), vec3(0.0, 0.4, 0.0), Mat::new(0xFFFFFF).alpha(0.0));
                k.show(h, move |g| g.tower.selected[0].is_none() && g.tower.black.iter().any(|p| p.1 == sq));
                // With a piece in hand the tall handles would hide the squares behind them; own pieces keep a low one.
                let low = k.cube(vec3(0.44, 0.24, 0.44), vec3(0.0, 0.12, 0.0), Mat::new(0xFFFFFF).alpha(0.0));
                k.show(low, move |g| g.tower.selected[0].is_some() && g.tower.black.iter().any(|p| p.1 == sq));
                // Frame on the selected square: brightness is not the only cue.
                let r = k.group(vec3(0.0, 0.02, 0.0));
                k.show(r, move |g| g.tower.selected[0] == Some(sq));
                k.on(r, |k| for (x, z, w, d) in [(0.0, 0.27, 0.6, 0.06), (0.0, -0.27, 0.6, 0.06), (0.27, 0.0, 0.06, 0.6), (-0.27, 0.0, 0.06, 0.6)] { k.cube(vec3(w, 0.05, d), vec3(x, 0.0, z), Mat::new(AMBER).glow(1.2)); });
            });
        }
        for kd in [Glyph::Rook, Glyph::Bishop, Glyph::Knight] { for black in [true, false] {
            let set = move |g: &Game| if black { kind(&g.tower.black, kd) } else { kind(&g.tower.white, kd) };
            let e = k.group(at(0));
            k.commands.entity(e).insert(BoardPiece);
            k.anim(e, Anim::Move(vec3(SQ, 0.0, 0.0)), move |g| (set(g) % 5) as f32);
            k.anim(e, Anim::Move(vec3(0.0, 0.0, -SQ)), move |g| (set(g) / 5) as f32);
            if black { k.anim(e, Anim::Move(vec3(0.0, 0.16, 0.0)), move |g| (g.tower.selected[0] == Some(set(g))) as u8 as f32); }
            // Knights look across the board.
            let f = k.on(e, |k| turned(k, Vec3::ZERO, if kd == Glyph::Knight { if black { FRAC_PI_4 } else { -2.4 } } else { 0.0 }));
            k.on(f, |k| if black { piece(k, kd, Mat::new(0x2B2A30).satin(), BRASS) } else { let m = Mat::new(0xDFFCF7).glow(0.35).alpha(0.42); piece(k, kd, m, Mat::new(CYAN).glow(0.6).alpha(0.5)) });
        } }
    });
    // Reset bell on its own little pedestal.
    let b = k.group(vec3(1.25, 0.0, 3.85));
    k.prop(b, PropId::ChessReset);
    k.on(b, |k| {
        k.cyl(0.3, 0.08, vec3(0.0, 0.05, 0.0), DARK_OAK); k.cyl(0.09, 0.5, vec3(0.0, 0.32, 0.0), DARK_OAK); k.cyl(0.42, 0.1, vec3(0.0, 0.6, 0.0), OAK);
        let d = k.ball(0.3, Vec3::ZERO, BRASS); k.pose(d, Transform::from_xyz(0.0, 0.68, 0.0).with_scale(vec3(1.0, 0.85, 1.0)));
        k.ring(0.31, 0.04, vec3(0.0, 0.68, 0.0), BRONZE_DARK); k.cyl(0.05, 0.1, vec3(0.0, 0.96, 0.0), BRONZE_DARK);
        k.ball(0.075, vec3(0.0, 1.02, 0.0), Mat::new(CYAN).satin());
        let t = turned(k, vec3(0.0, 0.56, 0.0), FRAC_PI_4);
        k.on(t, |k| { k.cube(vec3(0.66, 0.26, 0.06), vec3(0.0, -0.1, 0.42), BRASS); k.face(vec2(0.6, 0.2), vec3(0.0, -0.1, 0.455), Vec3::Z, Face::text("RESET", DARK, Some(0xE3A535)), 0.2); });
    });
}

/// Nutcracker-jawed brass gentleman with six numbered teeth.
fn automaton(k: &mut Kit) {
    // Halo gear on the wall.
    k.on_wall(WallSide::BackZ, |k| { wheel(k, 1.5, 30, vec3(0.0, 3.05, -4.8), BRONZE_DARK, 0.08); wheel(k, 0.62, 13, vec3(1.42, 4.55, -4.72), COPPER, -0.19); });
    let root = k.group(vec3(0.0, 0.0, -3.95));
    k.prop(root, PropId::Automaton);
    k.on(root, |k| {
        k.cube(vec3(2.5, 0.22, 1.5), vec3(0.0, 0.11, 0.0), DARK_OAK);
        k.cube(vec3(2.3, 0.14, 1.36), vec3(0.0, 0.28, 0.0), BRASS);
        let body = k.group(vec3(0.0, 0.35, 0.0));
        k.anim(body, Anim::RotX(0.24), |g| g.tower.automaton_done as u8 as f32);
        k.on(body, |k| {
            // Chest, waistcoat buttons, arms.
            k.cube_b(vec3(1.72, 1.65, 0.95), 0.16, vec3(0.0, 0.84, -0.12), BRONZE);
            for x in [-1.02, 1.02f32] {
                k.ball(0.3, vec3(x, 1.38, -0.1), BRASS);
                let s = x.signum();
                k.pipe(0.13, &[vec3(x, 1.38, -0.1), vec3(x + s * 0.2, 0.8, 0.05), vec3(x, 0.32, 0.42)], BRONZE_DARK);
                k.cube(vec3(0.3, 0.2, 0.34), vec3(x, 0.24, 0.48), BRASS);
            }
            // Beat counter: five lamps on the belt.
            for i in 0..5u8 { let l = k.ball(0.085, vec3(-0.52 + i as f32 * 0.26, 0.2, 0.36), Mat::new(0x3B4A46).satin()); k.glow(l, CYAN, move |g| if g.tower.automaton_done || g.tower.beat > i { 2.4 } else { 0.0 }); }
            // Mouth cavity, only there when the jaw has dropped.
            let throat = k.cube_b(vec3(1.72, 1.12, 0.1), 0.03, vec3(0.0, 1.35, 0.4), Mat::new(0x4A1712)); k.show(throat, |g| g.tower.jaw_open); k.glow(throat, 0xD0401C, |g| g.tower.jaw_open as u8 as f32 * 0.35);
            let tooth = |k: &mut Kit, n: u8, pos: Vec3| {
                let t = k.group(pos);
                k.prop(t, PropId::Tooth(n));
                k.show(t, |g| g.tower.jaw_open);
                k.on(t, |k| {
                    let c = k.cube_b(vec3(0.55, 0.46, 0.26), 0.06, Vec3::ZERO, Mat::new(0xFBF3DC).satin());
                    k.glow(c, CYAN, move |g| if g.tower.automaton_done { 0.22 } else if g.tower.beat_b && g.tower.beats[(g.tower.beat as usize).min(4)].0 == n { 0.9 } else { 0.0 });
                    k.face(vec2(0.42, 0.36), vec3(0.0, 0.0, 0.13), Vec3::Z, Face::text((n + 1).to_string(), DARK, None), 0.0);
                });
            };
            // Jaw.
            let jaw = k.group(vec3(0.0, 1.62, 0.14));
            k.anim(jaw, Anim::Move(vec3(0.0, -0.86, 0.12)), |g| g.tower.jaw_open as u8 as f32);
            k.on(jaw, |k| {
                k.cube_b(vec3(1.98, 0.36, 1.1), 0.1, vec3(0.0, 0.0, 0.0), BRASS);
                let beard = k.cube_b(vec3(0.5, 0.5, 0.3), 0.06, Vec3::ZERO, BRONZE_DARK); k.pose(beard, Transform::from_xyz(0.0, -0.16, 0.42).with_rotation(Quat::from_rotation_z(FRAC_PI_4)).with_scale(vec3(0.75, 0.75, 1.0)));
                for x in [-0.82, 0.82] { k.ball(0.07, vec3(x, 0.02, 0.55), STEEL); }
                for i in 0..3 { tooth(k, 3 + i, vec3(-0.59 + i as f32 * 0.59, 0.4, 0.36)); }
            });
            for i in 0..3 { tooth(k, i, vec3(-0.59 + i as f32 * 0.59, 1.68, 0.5)); }
            // Skull.
            let head = k.group(vec3(0.0, 1.88, 0.0));
            k.on(head, |k| {
                k.cube_b(vec3(2.1, 1.3, 1.36), 0.2, vec3(0.0, 0.65, 0.0), BRASS);
                k.cube(vec3(2.16, 0.1, 1.42), vec3(0.0, 0.06, 0.0), BRONZE_DARK);
                for x in [-1.1, 1.1f32] { let e = k.gear(0.32, 0.16, 10, Vec3::ZERO, COPPER); k.pose(e, Transform::from_xyz(x, 0.6, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2))); k.idle(e, Idle::Spin(Vec3::Y * 0.4 * x.signum())); }
                for x in [-0.55, 0.55] {
                    hoop(k, 0.27, 0.06, vec3(x, 0.45, 0.7), BRONZE_DARK);
                    let e = k.ball(0.23, Vec3::ZERO, Mat::new(0x31463F).satin()); k.pose(e, Transform::from_xyz(x, 0.45, 0.66).with_scale(vec3(1.0, 1.0, 0.6)));
                    k.glow(e, CYAN, |g| if g.tower.automaton_done { 1.6 } else if g.tower.jaw_open { 2.6 } else { 0.0 });
                    // Eyelids: sleepy until opened, contented when done.
                    let lid = k.cube(vec3(0.56, 0.3, 0.14), vec3(x, 0.6, 0.76), BRONZE); k.anim(lid, Anim::Move(vec3(0.0, 0.18, 0.0)), |g| if g.tower.automaton_done { 0.3 } else { g.tower.jaw_open as u8 as f32 }); k.anim(lid, Anim::Scale(vec3(1.0, 0.45, 1.0)), |g| if g.tower.automaton_done { 0.3 } else { g.tower.jaw_open as u8 as f32 });
                }
                // Nose and moustache.
                k.ball(0.14, vec3(0.0, 0.32, 0.74), COPPER);
                for s in [-1.0, 1.0f32] { for (i, (x, y, w)) in [(0.2, 0.14, 0.34), (0.47, 0.15, 0.3), (0.7, 0.24, 0.2)].into_iter().enumerate() { let e = k.cube_b(vec3(w, 0.17 - 0.03 * i as f32, 0.15), 0.05, Vec3::ZERO, INK); k.pose(e, Transform::from_xyz(s * x, y, 0.76).with_rotation(Quat::from_rotation_z(s * [-0.2, 0.15, 0.6][i]))); } }
                // Forehead plate.
                k.cube(vec3(1.3, 0.52, 0.14), vec3(0.0, 1.0, 0.68), BRONZE_DARK);
                let screen = k.live_face(vec2(1.18, 0.42), vec3(0.0, 1.0, 0.755), Vec3::Z, 1.0, |g| {
                    let t = &g.tower;
                    if t.automaton_done { Face::text("THANK YOU", 0x7CF5E6, Some(0x12302C)) }
                    else if let Some(n) = t.forehead_button() { Face::text(format!("{}", n + 1), 0x7CF5E6, Some(0x12302C)) }
                    else if t.jaw_open { Face::text("- - -", 0x3E9088, Some(0x12302C)) } else { Face::blank(Some(0x1D2A27)) }
                });
                let _ = screen;
                // Domed crown with a winding key.
                let d = k.ball(0.8, Vec3::ZERO, COPPER); k.pose(d, Transform::from_xyz(0.0, 1.27, -0.05).with_scale(vec3(1.0, 0.42, 0.75)));
                let key = k.group(vec3(0.0, 1.62, -0.05)); k.idle(key, Idle::Spin(Vec3::Y * 0.5));
                k.on(key, |k| { k.cyl(0.05, 0.3, vec3(0.0, 0.05, 0.0), BRONZE_DARK); for x in [-0.13, 0.13] { hoop(k, 0.11, 0.035, vec3(x, 0.28, 0.0), BRASS); } });
            });
        });
    });
}

fn bell(k: &mut Kit) {
    // Gallows beam out of the corner, bell, two ropes.
    let g = k.group(vec3(-3.05, 0.0, -4.1));
    k.on(g, |k| {
        k.cube(vec3(2.1, 0.26, 0.3), vec3(0.0, 4.78, 0.0), DARK_OAK);
        for x in [-0.95, 0.95] { k.cube(vec3(0.24, 0.24, 1.0), vec3(x, 4.72, -0.4), DARK_OAK); }
        let b = k.group(vec3(0.0, 4.62, 0.05));
        // Swings for a moment after a pull, once wound.
        k.anim(b, Anim::RotZ(0.38), |g| match since(g, None) { Some(d) if d < 2000 && g.tower.bell_wound => (if d / 400 % 2 == 0 { 1.0 } else { -1.0 }) * (1.0 - d as f32 / 2000.0), _ => 0.0 });
        k.on(b, |k| {
            k.cube(vec3(0.5, 0.16, 0.2), vec3(0.0, -0.06, 0.0), IRON);
            k.taper(0.26, 0.4, 0.52, vec3(0.0, -0.42, 0.0), BRASS);
            let cap = k.ball(0.26, Vec3::ZERO, BRASS); k.pose(cap, Transform::from_xyz(0.0, -0.17, 0.0).with_scale(vec3(1.0, 0.5, 1.0)));
            k.taper(0.4, 0.62, 0.3, vec3(0.0, -0.82, 0.0), BRASS);
            k.ring(0.6, 0.06, vec3(0.0, -0.96, 0.0), BRONZE);
            k.ring(0.37, 0.03, vec3(0.0, -0.6, 0.0), BRONZE_DARK);
            k.ball(0.15, vec3(0.0, -1.04, 0.0), IRON);
        });
        for long in [false, true] {
            let x = if long { 0.72 } else { -0.62 };
            let r = k.group(vec3(x, 0.0, 0.2));
            k.prop(r, if long { PropId::RopeLong } else { PropId::RopeShort });
            k.anim(r, Anim::Move(vec3(0.0, if long { -0.42 } else { -0.24 }, 0.0)), move |g| match since(g, Some(long)) { Some(d) if d < if long { 900 } else { 350 } => 1.0, _ => 0.0 });
            k.on(r, |k| {
                let (thick, end, knob) = if long { (0.085, 1.25, 0.32) } else { (0.045, 1.95, 0.2) };
                k.cyl(thick, 4.75 - end, vec3(0.0, (4.75 + end) / 2.0, 0.0), ROPE);
                let c = if long { TERRA } else { Mat::new(CYAN) }.satin();
                k.ball(knob, vec3(0.0, end, 0.0), c);
                k.cyl(knob * 0.6, 0.12, vec3(0.0, end + knob, 0.0), BRASS);
                k.taper(knob * 0.15, knob * 0.7, 0.22, vec3(0.0, end - knob - 0.06, 0.0), ROPE);
                for i in 0..3 { k.ring(thick * 1.1, 0.03, vec3(0.0, end + knob + 0.3 + 0.14 * i as f32, 0.0), if long { TERRA_DARK } else { Mat::new(0x1E8C82) }); }
                // Sign: dot or dash.
                let s = turned(k, vec3(0.0, end + knob + 0.95, 0.05), FRAC_PI_4 * 0.5);
                k.on(s, |k| { k.cube(vec3(0.5, 0.4, 0.07), vec3(0.0, 0.0, 0.08), BRASS); k.face(vec2(0.42, 0.32), vec3(0.0, 0.0, 0.12), Vec3::Z, Face::glyph(if long { Glyph::Dash } else { Glyph::Dot }, DARK, Some(CREAM)), 0.3); });
            });
        }
        // Winding key slot on the wall: the key stays in once wound.
        let w = k.group(vec3(0.05, 2.75, -0.72));
        k.on(w, |k| { disc(k, 0.3, 0.12, Vec3::ZERO, BRONZE); disc(k, 0.12, 0.14, vec3(0.0, 0.0, 0.01), INK);
            let key = k.group(vec3(0.0, 0.0, 0.2)); k.show(key, |g| g.tower.bell_wound); k.anim(key, Anim::RotZ(TAU), |g| g.tower.bell_wound as u8 as f32);
            k.on(key, |k| { disc(k, 0.06, 0.3, Vec3::ZERO, BRASS); for x in [-0.16, 0.16] { hoop(k, 0.14, 0.045, vec3(x, 0.0, 0.16), BRASS); } }); });
    });
    // Hymn card on a music stand.
    let c = turned(k, vec3(-1.75, 0.0, -2.35), FRAC_PI_4);
    k.prop(c, PropId::BellCard);
    k.on(c, |k| {
        k.cyl(0.32, 0.07, vec3(0.0, 0.05, 0.0), BRONZE_DARK); k.cyl(0.05, 0.9, vec3(0.0, 0.5, -0.05), BRONZE);
        let t = k.group_t(Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(Quat::from_rotation_x(-0.4)));
        k.on(t, |k| {
            k.cube(vec3(1.36, 0.86, 0.07), vec3(0.0, 0.1, 0.0), DARK_OAK); k.cube(vec3(1.4, 0.08, 0.2), vec3(0.0, -0.34, 0.08), BRASS);
            k.live_face(vec2(1.24, 0.72), vec3(0.0, 0.11, 0.045), Vec3::Z, 0.25, |g| Face { rows: vec![vec![Cell::Text("HYMN".into())], g.tower.pattern.iter().map(|l| Cell::Glyph(if *l { Glyph::Dash } else { Glyph::Dot }, 0)).collect()], fg: 0x5A2A1C, bg: Some(CREAM) });
            // Pulls recorded so far.
            for i in 0..5usize { let l = k.ball(0.055, vec3(-0.44 + i as f32 * 0.22, -0.34, 0.2), Mat::new(0x3B4A46).satin()); k.glow(l, CYAN, move |g| if g.tower.rung.len() > i { 2.4 } else { 0.0 }); }
        });
    });
}

fn elevator(k: &mut Kit) {
    let g = k.group(vec3(3.72, 0.0, -4.55));
    k.on(g, |k| {
        k.cube(vec3(2.1, 3.2, 0.1), vec3(0.0, 1.65, -0.35), Mat::new(0x4A2A22));
        let glow = k.cube(vec3(1.7, 2.7, 0.06), vec3(0.0, 1.5, -0.28), Mat::new(0x7A4630)); k.glow(glow, 0xFFB060, |g| g.tower.elevator_open as u8 as f32 * 0.9);
        k.cube(vec3(2.1, 0.12, 0.9), vec3(0.0, 0.06, 0.1), BRONZE_DARK);
        for x in [-1.08, 1.08] { k.cube(vec3(0.28, 3.4, 0.9), vec3(x, 1.7, 0.05), TERRA); k.cube(vec3(0.32, 0.14, 0.96), vec3(x, 2.9, 0.05), BRASS); k.cube(vec3(0.34, 0.22, 0.98), vec3(x, 0.14, 0.05), BRONZE_DARK); }
        k.cube(vec3(2.56, 0.62, 1.0), vec3(0.0, 3.42, 0.05), TERRA);
        k.cube(vec3(2.7, 0.12, 1.1), vec3(0.0, 3.76, 0.05), BRASS);
        // Half-round floor dial, its needle leaving 1924 when the lift opens.
        disc(k, 0.52, 0.1, vec3(0.0, 3.86, 0.42), BRASS); disc(k, 0.44, 0.06, vec3(0.0, 3.86, 0.47), Mat::new(CREAM).glow(0.25));
        k.cube(vec3(1.2, 0.55, 0.12), vec3(0.0, 3.5, 0.52), TERRA_DARK);
        k.face(vec2(1.05, 0.34), vec3(0.0, 3.46, 0.585), Vec3::Z, Face::text("LIFT", CREAM, None), 0.5);
        for i in 0..5 { let a = -1.2 + 0.6 * i as f32; let e = k.cube(vec3(0.03, 0.1, 0.03), Vec3::ZERO, INK); k.pose(e, Transform::from_xyz(a.sin() * 0.36, 3.86 + a.cos() * 0.36, 0.51).with_rotation(Quat::from_rotation_z(-a))); }
        let n = k.group_t(Transform::from_xyz(0.0, 3.86, 0.53).with_rotation(Quat::from_rotation_z(1.1))); k.anim(n, Anim::RotZ(-2.2), |g| g.tower.elevator_open as u8 as f32);
        k.on(n, |k| k.cube(vec3(0.05, 0.36, 0.03), vec3(0.0, 0.17, 0.0), TERRA));
        // Folding cage doors.
        for s in [-1.0, 1.0f32] {
            let d = k.group(vec3(s * 0.47, 0.12, 0.38));
            k.anim(d, Anim::Move(vec3(s * 0.38, 0.0, 0.0)), |g| g.tower.elevator_open as u8 as f32);
            k.anim(d, Anim::Scale(vec3(0.18, 1.0, 1.0)), |g| g.tower.elevator_open as u8 as f32);
            k.on(d, |k| {
                for i in 0..5 { k.cube(vec3(0.055, 2.9, 0.07), vec3(-0.42 + i as f32 * 0.21, 1.48, 0.0), BRASS); }
                for y in [0.1, 1.48, 2.88] { k.cube(vec3(0.92, 0.08, 0.09), vec3(0.0, y, 0.0), BRONZE); }
                for y in [0.45, 1.15, 1.8, 2.5] { for t in [-1.0, 1.0] { let e = k.cube(vec3(1.05, 0.04, 0.04), Vec3::ZERO, BRONZE); k.pose(e, Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_z(t * 0.62))); } }
            });
        }
        let l = k.light(vec3(0.0, 2.2, 0.9), 0xFFB060, 120_000.0, 4.0); k.show(l, |g| g.tower.elevator_open);
    });
    // Floor lever with a lamp.
    let l = turned(k, vec3(2.2, 0.0, -2.6), FRAC_PI_4 * 0.6);
    k.prop(l, PropId::ExitLever);
    k.on(l, |k| {
        k.cube(vec3(0.8, 0.16, 0.8), vec3(0.0, 0.1, 0.0), DARK_OAK);
        k.cube_b(vec3(0.62, 0.62, 0.62), 0.08, vec3(0.0, 0.46, 0.0), IRON);
        let q = disc(k, 0.34, 0.5, Vec3::ZERO, BRASS); k.pose(q, Transform::from_xyz(0.0, 0.76, 0.0).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
        k.cube(vec3(0.12, 0.06, 0.74), vec3(0.0, 1.09, 0.0), INK);
        let arm = k.group_t(Transform::from_xyz(0.0, 0.76, 0.0).with_rotation(Quat::from_rotation_x(-0.55)));
        k.anim(arm, Anim::RotX(1.55), |g| g.tower.levers[0].is_some() as u8 as f32);
        k.on(arm, |k| { k.cube(vec3(0.12, 1.05, 0.12), vec3(0.0, 0.55, 0.0), STEEL); let h = k.cube_b(vec3(0.5, 0.2, 0.2), 0.06, vec3(0.0, 1.12, 0.0), TERRA.satin()); k.glow(h, CYAN, |g| if g.tower.elevator_open && g.tower.levers[0].is_none() { 0.8 } else { 0.0 }); });
        k.cyl(0.13, 0.08, vec3(0.0, 0.5, 0.33), BRASS);
        let lamp = k.ball(0.15, vec3(0.0, 0.48, 0.34), Mat::new(0x3B4A46).satin()); k.glow(lamp, CYAN, |g| if g.tower.elevator_open { 3.0 } else { 0.0 });
    });
}

fn tube(k: &mut Kit) {
    let g = turned(k, vec3(-4.4, 0.0, -4.4), FRAC_PI_4);
    k.prop(g, PropId::Tube);
    k.on(g, |k| {
        let gl = k.cyl(0.27, 3.3, vec3(0.0, 3.3, 0.0), GLASS); ghost(k, gl);
        for y in [1.65, 2.8, 3.95, 4.95] { k.cyl(0.33, 0.16, vec3(0.0, y, 0.0), BRASS); }
        k.cube_b(vec3(0.86, 1.6, 0.6), 0.08, vec3(0.0, 0.8, 0.05), BRONZE);
        k.cube(vec3(0.66, 0.7, 0.08), vec3(0.0, 1.1, 0.36), INK);
        // The capsule waits in the hatch, then goes up and stays there.
        let c = k.group(vec3(0.0, 1.08, 0.0));
        k.anim(c, Anim::Move(vec3(0.0, 3.0, 0.0)), |g| g.tower.fork_sent as u8 as f32);
        k.on(c, |k| { k.cyl(0.2, 0.5, Vec3::ZERO, COPPER); for y in [-0.25, 0.25] { k.cyl(0.24, 0.1, vec3(0.0, y, 0.0), Mat::new(CYAN).glow(0.5)); } });
        let a = k.live_face(vec2(0.56, 0.56), vec3(0.0, 1.1, 0.402), Vec3::Z, 0.8, |g| if g.tower.fork_sent { Face::glyph(Glyph::Check, 0x7CF5E6, Some(0x12302C)) } else if g.inv[0].contains(&Item::TuningFork) { Face { rows: vec![vec![Cell::Glyph(Glyph::Fork, 0), Cell::Glyph(Glyph::Arrow, 0)]], fg: 0xFFC860, bg: Some(0x12302C) } } else { Face::glyph(Glyph::Arrow, 0x3E9088, Some(0x12302C)) });
        let _ = a;
        k.cube(vec3(0.86, 0.1, 0.3), vec3(0.0, 0.62, 0.42), BRASS);
    });
}

/// Shared blueprint on a tilted board, front right.
fn drafting_table(k: &mut Kit) {
    let g = turned(k, vec3(3.35, 0.0, 2.2), FRAC_PI_4);
    k.prop(g, PropId::Blueprint);
    k.on(g, |k| {
        for x in [-0.85, 0.85] { for z in [-0.4, 0.4f32] { let e = k.cube(vec3(0.12, 0.85, 0.12), Vec3::ZERO, DARK_OAK); k.pose(e, Transform::from_xyz(x, 0.4, z * 0.6).with_rotation(Quat::from_rotation_x(-z * 0.8))); } }
        k.cube(vec3(1.8, 0.1, 0.1), vec3(0.0, 0.3, 0.0), OAK);
        let t = k.group_t(Transform::from_xyz(0.0, 0.88, 0.0).with_rotation(Quat::from_rotation_x(0.42)));
        k.on(t, |k| {
            k.cube(vec3(2.3, 0.1, 1.4), Vec3::ZERO, OAK);
            k.cube(vec3(2.12, 0.02, 1.2), vec3(0.0, 0.055, -0.03), Mat::new(0x2F5D86));
            k.cube(vec3(2.3, 0.1, 0.08), vec3(0.0, 0.07, 0.68), BRASS);
            for i in 0..8usize {
                let (x, z) = (-0.75 + (i % 4) as f32 * 0.5, -0.29 + (i / 4) as f32 * 0.52);
                k.cube_b(vec3(0.46, 0.012, 0.46), 0.003, vec3(x, 0.066, z), Mat::new(0xBFD9EA));
                k.live_face(vec2(0.42, 0.42), vec3(x, 0.073, z), Vec3::Y, 0.35, move |g| match STAMPS[g.stamps[i] as usize] { Some(s) => Face::glyph(s, 0xF4FAFF, Some(0x3A6E9C)), None => Face::blank(Some(0x3A6E9C)) });
            }
        });
    });
}

fn clutter(k: &mut Kit) {
    k.model("rug_round", vec3(0.7, 0.04, -0.6), 0.0, 1.0);
    let goose = k.model("goose", vec3(1.15, 0.04, -0.15), 40.0, 1.0);
    k.prop(goose, PropId::Goose);
    k.model("barrel", vec3(4.35, 0.03, -2.6), 0.0, 0.9);
    k.model("crate", vec3(4.4, 0.03, -1.5), 12.0, 0.9);
    k.model("anvil", vec3(4.35, 0.84, -1.5), 30.0, 0.7);
    k.model("stool", vec3(1.75, 0.03, 1.95), 20.0, 0.95);
    // Spare gears leaning about, a coil of rope, candle.
    let g = k.gear(0.42, 0.12, 12, Vec3::ZERO, COPPER); k.pose(g, Transform::from_xyz(4.4, 0.44, 0.0).with_rotation(Quat::from_rotation_z(1.25)));
    k.gear(0.34, 0.12, 10, vec3(4.2, 0.1, 0.7), BRONZE);
    for i in 0..3 { k.ring(0.3 - 0.02 * i as f32, 0.055, vec3(-3.9, 0.09 + 0.1 * i as f32, -3.0), ROPE); }
}
