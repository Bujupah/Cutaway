//! Chapter 2, 1994: the clocktower seventy years on, an underfunded lab squatting in a dead clock.
use crate::{face::{Cell, Face}, kit::*, palette::palette, sim::{clocktower::square_name, *}};
use bevy::{asset::RenderAssetUsages, light::NotShadowCaster, mesh::PrimitiveTopology, prelude::*};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const NAVY: u32 = 0x272652;
const FROST: u32 = 0xC7CBD6;
const CYAN: u32 = 0x32CFC0;
const INK: u32 = 0x12142C;
const OXIDE: Mat = Mat::new(0x75B8A9).satin();
const OXIDE_DK: Mat = Mat::new(0x4C8679).satin();
const RUST: Mat = Mat::new(0x9A5B3C);
const PANEL: Mat = Mat::new(0x8E979D).satin();
const DARK: Mat = Mat::new(0x2A2E38).satin();
const CABLE: Mat = Mat::new(0x191B26).satin();
/// The four reagents: magenta, amber, green, blue (each also has its own glyph).
const REAGENT: [u32; 4] = [0xE2508F, 0xF4B52E, 0x63C75A, 0x3F80E8];
const GREEN: u32 = 0x6CFF9A;
const SQ: f32 = 0.58;
/// Horizontal direction from the back corner to the default camera.
const CORNER: Vec3 = Vec3::new(0.70710677, 0.0, 0.70710677);

/// Y axis -> +X / +Z: turns kit cylinders, rings and gears to face out of a back wall.
fn to_x() -> Quat { Quat::from_rotation_z(-FRAC_PI_2) }
fn to_z() -> Quat { Quat::from_rotation_x(FRAC_PI_2) }
fn at(p: Vec3, r: Quat) -> Transform { Transform::from_translation(p).with_rotation(r) }
fn b2f(b: bool) -> f32 { if b { 1.0 } else { 0.0 } }

pub fn build(k: &mut Kit) {
    let p = palette(Chapter::Clocktower, Era::Archivist);
    k.shell(Mat::new(p.floor), Mat::new(p.wall), Mat::new(p.second).satin());
    floor(k);
    walls(k);
    clock(k);
    chalkboard(k);
    boiler_wall(k);
    cog_dish(k);
    elevator(k);
    tube(k);
    scope(k);
    chess(k);
    seismograph(k);
    telegraph(k);
    blueprint(k);
    clutter(k);
}

/// Flat polygon (convex fan) in the plane x = const, facing +x. Points are (z, y).
fn pane(k: &mut Kit, x: f32, pts: &[Vec2], m: Mat) -> Entity {
    let mut pos = vec![];
    for i in 1..pts.len() - 1 {
        let (a, b, c) = (pts[0], pts[i], pts[i + 1]);
        // counter-clockwise seen from +x (where z runs right to left)
        let ccw = (b - a).perp_dot(c - a) < 0.0;
        for q in if ccw { [a, b, c] } else { [a, c, b] } { pos.push([x, q.y, q.x]); }
    }
    let n = pos.len();
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[1.0, 0.0, 0.0]; n]);
    let (h, mat, parent) = (k.meshes.add(mesh), k.material(m), k.parent);
    k.commands.spawn((Mesh3d(h), MeshMaterial3d(mat), Transform::default(), ChildOf(parent))).id()
}

fn floor(k: &mut Kit) {
    // vinyl tiles over the old boards; a few have given up
    for i in 0..6 { for j in 0..6 {
        let (x, z) = (-4.25 + i as f32 * 1.7, -4.25 + j as f32 * 1.7);
        if matches!((i, j), (5, 4) | (3, 2)) { for s in 0..3 { k.cube(vec3(1.6, 0.03, 0.48), vec3(x, 0.0, z - 0.54 + s as f32 * 0.54), DARK_OAK); } continue; }
        let c = [0x7C837F, 0x727975, 0x868D8A][(i * 5 + j * 3) % 3];
        k.cube_b(vec3(1.66, 0.05, 1.66), 0.015, vec3(x, 0.0, z), Mat::new(c));
    } }
    // cable runs
    let y = 0.07;
    k.pipe(0.045, &[vec3(-2.3, y, -3.8), vec3(-2.3, y, -2.7), vec3(1.7, y, -2.7), vec3(1.7, y, -0.4), vec3(2.3, y, -0.4)], CABLE);
    k.pipe(0.04, &[vec3(-2.5, y, -3.8), vec3(-2.5, y, -2.5), vec3(1.5, y, -2.5), vec3(1.5, y, 2.6), vec3(2.0, y, 2.6)], Mat::new(CYAN).satin());
    k.pipe(0.04, &[vec3(-2.7, y, -3.8), vec3(-2.7, y, 0.6), vec3(-3.2, y, 0.6)], Mat::new(0xD9643A).satin());
}

fn walls(k: &mut Kit) {
    // copper ribs, a string course, and a repair or two
    k.on_wall(WallSide::BackX, |k| {
        for z in [-4.75, 0.08, 4.75] { k.cube(vec3(0.22, 4.9, 0.3), vec3(-4.92, 2.45, z), OXIDE_DK); for y in [0.6, 1.8, 3.0, 4.2] { k.ball(0.06, vec3(-4.8, y, z), OXIDE); } }
        k.cube(vec3(0.16, 0.7, 9.8), vec3(-4.94, 0.35, 0.0), Mat::new(0x3A3A6E));
        k.cube(vec3(0.24, 0.14, 9.8), vec3(-4.9, 0.74, 0.0), OXIDE);
        k.cube(vec3(0.28, 0.18, 10.0), vec3(-4.88, 4.93, 0.0), OXIDE);
    });
    k.on_wall(WallSide::BackZ, |k| {
        for x in [-3.55, 1.45, 4.85] { k.cube(vec3(0.3, 4.9, 0.22), vec3(x, 2.45, -4.92), OXIDE_DK); for y in [0.6, 1.8, 3.0, 4.2] { k.ball(0.06, vec3(x, y, -4.8), OXIDE); } }
        k.cube(vec3(9.8, 0.7, 0.16), vec3(0.0, 0.35, -4.94), Mat::new(0x3A3A6E));
        k.cube(vec3(9.8, 0.14, 0.24), vec3(0.0, 0.74, -4.9), OXIDE);
        k.cube(vec3(10.0, 0.18, 0.28), vec3(0.0, 4.93, -4.88), OXIDE);
        // the seized going-train, above the lift
        for (r, t, x, y, d, m, spokes) in [(0.62, 16, 2.3, 4.2, 0.0, OXIDE, 5), (0.44, 12, 3.24, 4.36, 0.03, RUST, 4), (0.55, 14, 4.12, 4.28, 0.0, OXIDE_DK, 5)] {
            let g = k.group_t(at(vec3(x, y, -4.72 + d), to_z() * Quat::from_rotation_y(x * 1.7)));
            k.on(g, |k| {
                k.gear(r, 0.16, t, Vec3::ZERO, m);
                k.cyl(r * 0.6, 0.18, Vec3::ZERO, Mat::new(NAVY));
                for i in 0..spokes { let s = k.cube(vec3(r * 1.3, 0.2, 0.09), Vec3::ZERO, m); k.pose(s, at(Vec3::ZERO, Quat::from_rotation_y(i as f32 * PI / spokes as f32))); }
                k.cyl(0.13, 0.3, Vec3::ZERO, RUST);
            });
        }
        // stalactites of verdigris
        for (x, h) in [(2.05, 0.3), (2.45, 0.45), (3.95, 0.35)] { k.taper(0.05, 0.012, h, vec3(x, 3.62 - h * 0.3, -4.66), OXIDE); }
    });
}

/// The great dial, cracked and backlit by dusk. It brightens as 1924 wipes the soot off.
fn clock(k: &mut Kit) {
    k.on_wall(WallSide::BackX, |k| {
        let (cy, cz, r) = (3.05, -2.3, 1.62);
        let disc = |k: &mut Kit, r: f32, h: f32, x: f32, m: Mat| { let e = k.cyl(r, h, Vec3::ZERO, m); k.pose(e, at(vec3(x, cy, cz), to_x())) };
        disc(k, r + 0.12, 0.2, -4.92, OXIDE_DK);
        let glass = disc(k, r, 0.06, -4.8, Mat::new(0xA9A6D8));
        k.glow(glass, 0x9C8FE0, |g| 0.35 + 0.2 * g.tower.wipes as f32);
        let inner = disc(k, r * 0.62, 0.02, -4.765, Mat::new(0xD9C9E4));
        k.glow(inner, 0xF2A98C, |g| 0.3 + 0.2 * g.tower.wipes as f32);
        for (rr, t, m) in [(r + 0.08, 0.12, OXIDE), (r * 0.98, 0.045, RUST), (r * 0.62, 0.025, OXIDE_DK)] { let e = k.ring(rr, t, Vec3::ZERO, m); k.pose(e, at(vec3(-4.75, cy, cz), to_x())); }
        // hour marks; IIII o'clock has been lost
        for i in 0..12 {
            if i == 4 { continue; }
            let a = i as f32 * TAU / 12.0;
            let big = i % 3 == 0;
            let e = k.cube(vec3(0.05, if big { 0.36 } else { 0.24 }, if big { 0.13 } else { 0.08 }), Vec3::ZERO, Mat::new(INK));
            k.pose(e, at(vec3(-4.74, cy + a.cos() * r * 0.8, cz - a.sin() * r * 0.8), Quat::from_rotation_x(-a)));
        }
        // hands, stopped at eight minutes to four
        for (len, w, a, x) in [(0.78f32, 0.15f32, 116.0f32, -4.68), (1.22, 0.1, 312.0, -4.64)] {
            let g = k.group_t(at(vec3(x, cy, cz), Quat::from_rotation_x(-a.to_radians())));
            k.on(g, |k| { k.cube(vec3(0.05, len, w), vec3(0.0, len * 0.42, 0.0), OXIDE_DK); let t = k.cube(vec3(0.05, w * 1.5, w * 1.5), vec3(0.0, len * 0.92, 0.0), OXIDE_DK); k.pose(t, at(vec3(0.0, len * 0.9, 0.0), Quat::from_rotation_x(PI / 4.0))); });
        }
        let hub = k.cyl(0.15, 0.2, Vec3::ZERO, RUST); k.pose(hub, at(vec3(-4.66, cy, cz), to_x()));
        // a pane has gone: raw sunset, two stars
        let v = |z: f32, y: f32| vec2(cz + z, cy + y);
        pane(k, -4.752, &[v(-0.28, 0.42), v(-0.62, 1.2), v(-1.02, 1.0), v(-1.28, 0.62), v(-0.86, 0.3)], Mat::new(0xF58A5C).glow(1.4));
        pane(k, -4.75, &[v(-0.28, 0.42), v(-0.86, 0.3), v(-1.28, 0.62), v(-0.9, 0.55)], Mat::new(0xFFCF7A).glow(1.6));
        // cracks run out from the hole
        let crack = |k: &mut Kit, pts: &[(f32, f32)]| { let v: Vec<Vec3> = pts.iter().map(|(z, y)| vec3(-4.745, cy + y, cz + z)).collect(); k.pipe(0.014, &v, Mat::new(INK)); };
        crack(k, &[(-0.28, 0.42), (0.1, 0.3), (0.36, 0.52), (0.8, 0.46), (1.25, 0.85)]);
        crack(k, &[(0.36, 0.52), (0.5, 0.95), (0.42, 1.45)]);
        crack(k, &[(-0.28, 0.42), (-0.3, -0.1), (-0.62, -0.5), (-0.55, -0.95), (-0.86, -1.3)]);
        crack(k, &[(-0.62, -0.5), (-1.1, -0.62), (-1.5, -0.45)]);
        crack(k, &[(-0.3, -0.1), (0.2, -0.45), (0.3, -0.9), (0.72, -1.35)]);
        // scaffolding and somebody's long tea break
        for z in [-4.35, -0.25] { k.cyl(0.05, 4.7, vec3(-4.35, 2.4, z), STEEL); for y in [1.0, 2.6] { k.cyl(0.085, 0.14, vec3(-4.35, y, z), Mat::new(0xD9643A).satin()); } }
        let e = k.cyl(0.045, 4.4, Vec3::ZERO, STEEL); k.pose(e, at(vec3(-4.35, 1.0, -2.3), to_z()));
        k.cube(vec3(0.62, 0.08, 4.5), vec3(-4.55, 1.09, -2.3), Mat::new(0xB08A5A));
        k.model("coffee_mug", vec3(-4.42, 1.13, -0.75), 60.0, 0.9);
        k.taper(0.17, 0.15, 0.3, vec3(-4.45, 1.28, -3.9), STEEL); k.cyl(0.15, 0.02, vec3(-4.45, 1.44, -3.9), OXIDE);
        k.light(vec3(-3.7, 3.2, -2.3), 0xF0A890, 260_000.0, 7.0);
    });
}

fn chalkboard(k: &mut Kit) {
    k.on_wall(WallSide::BackZ, |k| {
        let c = vec3(-1.05, 4.08, -4.86);
        let g = k.group(c);
        k.prop(g, PropId::Chalkboard);
        k.on(g, |k| {
            k.cube(vec3(4.3, 1.72, 0.12), Vec3::ZERO, Mat::new(0xA9713F));
            k.cube_b(vec3(4.08, 1.5, 0.08), 0.01, vec3(0.0, 0.0, 0.04), Mat::new(0x1E3A38));
            let rows = |g: &Game| {
                let t = &g.tower;
                if t.wipes < 3 { return Face::blank(Some(0x1E3A38)); }
                Face { rows: t.chess_moves.iter().enumerate().map(|(i, m)| vec![Cell::Text(format!("{}.", i + 1)), Cell::Glyph(m.0, 0), Cell::Text(square_name(m.1)), Cell::Glyph(Glyph::Arrow, 90), Cell::Text(square_name(m.2))]).collect(), fg: 0xF4F6EE, bg: Some(0x1E3A38) }
            };
            k.live_face(vec2(4.06, 1.48), vec3(0.0, 0.0, 0.082), Vec3::Z, 0.35, rows);
            // progress: a chalk tick block beside each move White has made
            for i in 0..3u8 { let e = k.cube(vec3(0.24, 0.24, 0.05), vec3(1.78, 0.45 - i as f32 * 0.45, 0.1), Mat::new(CYAN)); k.glow(e, CYAN, move |g| if g.tower.chess_step > i * 2 { 1.6 } else { 0.0 }); k.show(e, |g| g.tower.wipes >= 3); }
            // gloom and chalk dust, one layer per wipe still owed
            for (n, list) in [(1u8, [(-1.2, 0.2, 1.5, 0.5, 0.1), (0.9, -0.3, 1.9, 0.42, -0.12), (0.2, 0.4, 1.3, 0.3, 0.05)]), (2, [(-0.7, -0.35, 1.9, 0.36, 0.14), (1.2, 0.3, 1.2, 0.5, 0.2), (-1.5, 0.45, 0.8, 0.3, -0.2)]), (3, [(0.1, 0.05, 2.6, 0.42, -0.06), (-1.4, -0.4, 0.9, 0.3, 0.3), (1.5, -0.1, 0.7, 0.4, -0.3)])] {
                let s = k.group(Vec3::ZERO);
                k.show(s, move |g| g.tower.wipes < n);
                k.on(s, |k| for (j, (x, y, w, h, a)) in list.into_iter().enumerate() { let e = k.cube_b(vec3(w, h, 0.01), 0.004, Vec3::ZERO, Mat::new(0x9DB0AC).alpha(0.3)); k.pose(e, at(vec3(x, y, 0.092 + 0.006 * n as f32 + 0.002 * j as f32), Quat::from_rotation_z(a))); k.commands.entity(e).insert(NotShadowCaster); });
            }
            k.cube(vec3(4.3, 0.08, 0.3), vec3(0.0, -0.86, 0.12), Mat::new(0xA9713F));
            for (x, c) in [(-1.4, 0xF4F6EE), (-1.1, CYAN), (-0.8, 0xF4B52E)] { let e = k.cyl(0.03, 0.22, Vec3::ZERO, Mat::new(c)); k.pose(e, at(vec3(x, -0.79, 0.16), to_x())); }
            k.cube(vec3(0.36, 0.13, 0.16), vec3(0.9, -0.76, 0.16), Mat::new(0x5A5F78));
        });
        // picture lamp: comes on when the light finally reaches it
        let l = k.cube(vec3(1.7, 0.09, 0.2), vec3(-1.05, 5.05, -4.78), Mat::new(FROST)); k.glow(l, 0xFFE9C4, |g| g.tower.wipes as f32 * 0.9);
        let l = k.light(vec3(-1.05, 4.3, -3.8), 0xFFE9C4, 90_000.0, 3.5); k.show(l, |g| g.tower.wipes >= 3);
    });
}

fn boiler_wall(k: &mut Kit) {
    let z_of = |i: usize| 3.72 - i as f32 * 0.94;
    k.on_wall(WallSide::BackX, |k| {
        // back plate and manifold
        k.cube(vec3(0.14, 3.95, 3.95), vec3(-4.9, 2.85, 2.31), Mat::new(0x4A5876).satin());
        k.pipe(0.11, &[vec3(-4.55, 4.72, 4.3), vec3(-4.55, 4.72, 0.4), vec3(-4.55, 0.9, 0.4)], OXIDE);
        for z in [0.4, 4.3] { for y in [1.1, 4.7] { k.ball(0.09, vec3(-4.8, y, z), RUST); } }
        k.cube(vec3(0.78, 0.12, 3.85), vec3(-4.52, 2.1, 2.31), STEEL);
        for i in 0..4usize {
            let z = z_of(i);
            let lit = move |g: &Game| b2f(g.tower.lit() as usize == i);
            // ---- cylinder ----
            let c = k.group(vec3(-4.5, 2.16, z));
            k.prop(c, PropId::Cylinder(i as u8));
            k.on(c, |k| {
                k.cyl(0.41, 0.16, vec3(0.0, 0.08, 0.0), OXIDE_DK);
                k.cyl(0.41, 0.14, vec3(0.0, 2.2, 0.0), OXIDE_DK);
                k.taper(0.12, 0.3, 0.2, vec3(0.0, 2.36, 0.0), OXIDE);
                let liq = k.cyl(0.33, 1.94, vec3(0.0, 1.14, 0.0), Mat::new(0x35506B).satin());
                k.glow(liq, CYAN, move |g| lit(g) * 0.95);
                let glass = k.cyl(0.38, 1.98, vec3(0.0, 1.14, 0.0), Mat::new(0xCFE6F2).satin().alpha(0.16)); k.commands.entity(glass).insert(NotShadowCaster);
                for y in [0.55, 1.75] { k.ring(0.385, 0.022, vec3(0.0, y, 0.0), OXIDE); }
                // bubbles only bother while it is warm
                let b = k.group(Vec3::ZERO); k.show(b, move |g| lit(g) > 0.5);
                k.on(b, |k| {
                    for (j, (y, zz)) in [(0.45, 0.24), (1.0, -0.25), (1.6, 0.22), (1.95, -0.16)].into_iter().enumerate() { let e = k.ball(0.045, vec3(0.3, y, zz), Mat::new(0xEFFFFC).glow(1.0)); k.idle(e, Idle::Bob(0.08, 1.3 + j as f32 * 0.4)); }
                    k.live_face(vec2(0.58, 1.26), CORNER * 0.4 + Vec3::Y * 1.36, CORNER, 0.0, move |g| { let t = &g.tower; Face { rows: t.recipes[i].iter().enumerate().map(|(n, r)| vec![Cell::Text((n + 1).to_string()), Cell::Glyph(t.reagent_glyph[*r as usize], 0)]).collect(), fg: INK, bg: Some(0xA6FFF2) } });
                    k.light(vec3(0.9, 1.2, 0.0), CYAN, 120_000.0, 3.0);
                });
                // name plate at the foot, turned to the room's open corner
                let plate = k.cube(vec3(0.6, 0.56, 0.08), Vec3::ZERO, OXIDE); k.pose(plate, at(CORNER * 0.42 + Vec3::Y * 0.36, Quat::from_rotation_y(PI / 4.0)));
                k.glow(plate, CYAN, move |g| lit(g) * 0.6);
                k.live_face(vec2(0.5, 0.46), CORNER * 0.462 + Vec3::Y * 0.36, CORNER, 0.7, move |g| Face::glyph(g.tower.cylinder_glyph[i], if g.tower.lit() as usize == i { 0xA6FFF2 } else { FROST }, Some(0x1B1E3C)));
            });
            // ---- dispenser ----
            let d = k.group(vec3(-4.4, 0.85, z));
            k.prop(d, PropId::Dispenser(i as u8));
            k.on(d, |k| {
                let col = REAGENT[i];
                k.cube(vec3(0.2, 1.0, 0.24), vec3(-0.34, 0.5, 0.0), STEEL);
                k.cyl(0.32, 0.1, vec3(0.0, 0.93, 0.0), STEEL);
                k.cyl(0.29, 0.5, vec3(0.0, 0.64, 0.0), Mat::new(col).satin().glow(0.35));
                k.taper(0.29, 0.1, 0.16, vec3(0.0, 0.32, 0.0), Mat::new(col).satin().glow(0.35));
                k.cyl(0.075, 0.12, vec3(0.0, 0.2, 0.0), STEEL);
                let h = k.cyl(0.045, 0.34, Vec3::ZERO, Mat::new(0xD9643A).satin()); k.pose(h, at(vec3(0.12, 0.21, 0.0), to_z()));
                let e = k.cube(vec3(0.46, 0.46, 0.05), Vec3::ZERO, Mat::new(0xEDEFF4)); k.pose(e, at(CORNER * 0.29 + Vec3::Y * 0.64, Quat::from_rotation_y(PI / 4.0)));
                k.live_face(vec2(0.4, 0.4), CORNER * 0.317 + Vec3::Y * 0.64, CORNER, 0.25, move |g| Face::glyph(g.tower.reagent_glyph[i], INK, Some(0xEDEFF4)));
            });
        }
    });
    // steel lab bench, drip gutter, drawers
    k.cube(vec3(1.95, 0.12, 4.0), vec3(-3.95, 0.8, 2.31), STEEL);
    k.cube(vec3(1.7, 0.74, 3.8), vec3(-4.0, 0.37, 2.31), Mat::new(0x4C5570).satin());
    for i in 0..4 { let z = z_of(i); k.cube(vec3(0.06, 0.54, 0.82), vec3(-3.14, 0.4, z), Mat::new(0x5E6886).satin()); k.cube(vec3(0.07, 0.06, 0.32), vec3(-3.09, 0.55, z), OXIDE); }
}

fn cog_dish(k: &mut Kit) {
    let g = k.group(vec3(-3.52, 0.86, 1.95));
    k.prop(g, PropId::CalcifiedCog);
    k.on(g, |k| {
        k.taper(0.56, 0.46, 0.16, vec3(0.0, 0.08, 0.0), Mat::new(0xDDE6EE).satin());
        k.ring(0.55, 0.045, vec3(0.0, 0.17, 0.0), Mat::new(0xEDF3F8).satin());
        // bath, tinted by the last pour
        for c in 0..4u8 { let e = k.cyl(0.5, 0.02, vec3(0.0, 0.17, 0.0), Mat::new(REAGENT[c as usize]).satin().glow(0.35)); k.show(e, move |g| !g.tower.cog_free && g.tower.poured.last() == Some(&c)); }
        let crust = k.group(vec3(0.0, 0.28, 0.0)); k.show(crust, |g| !g.tower.cog_free);
        k.on(crust, |k| {
            k.gear(0.42, 0.2, 10, Vec3::ZERO, Mat::new(0x9FA79B));
            for i in 0..9 { let (a, r) = (i as f32 * 2.4, 0.1 + 0.032 * i as f32); k.ball(0.09 + 0.02 * (i % 3) as f32, vec3(a.cos() * r, 0.07, a.sin() * r), Mat::new([0xD8D6C4, 0xBFC9B8, 0xE8E4D2][i % 3])); }
        });
        let clean = k.group_t(at(vec3(0.0, 0.62, 0.0), Quat::from_rotation_z(-0.7))); k.show(clean, |g| g.tower.cog_free);
        k.on(clean, |k| {
            let s = k.group(Vec3::ZERO); k.idle(s, Idle::Spin(Vec3::Y * 1.2));
            k.on(s, |k| { k.gear(0.46, 0.16, 12, Vec3::ZERO, BRASS.glow(0.25)); k.cyl(0.24, 0.18, Vec3::ZERO, Mat::new(0x8A5A1E).metal()); for i in 0..3 { let e = k.cube(vec3(0.6, 0.2, 0.08), Vec3::ZERO, BRASS); k.pose(e, at(Vec3::ZERO, Quat::from_rotation_y(i as f32 * PI / 3.0))); } k.cyl(0.09, 0.26, Vec3::ZERO, STEEL); });
        });
        // three test tubes record what has gone in, in order
        k.cube(vec3(0.2, 0.12, 1.0), vec3(0.42, 0.06, 1.12), DARK);
        for n in 0..3usize {
            let z = 1.42 - n as f32 * 0.3;
            let t = k.cyl(0.095, 0.44, vec3(0.42, 0.32, z), Mat::new(0xCFE6F2).satin().alpha(0.25)); k.commands.entity(t).insert(NotShadowCaster);
            for c in 0..4u8 { let e = k.cyl(0.08, 0.34, vec3(0.42, 0.28, z), Mat::new(REAGENT[c as usize]).glow(0.6)); k.show(e, move |g| g.tower.poured.get(n) == Some(&c)); }
            k.live_face(vec2(0.24, 0.24), vec3(0.55, 0.16, z), Vec3::X, 0.5, move |g| match g.tower.poured.get(n) { Some(r) => Face::glyph(g.tower.reagent_glyph[*r as usize], 0xFFFFFF, Some(0x2A2E38)), None => Face::text((n + 1).to_string(), 0x8890A4, Some(0x2A2E38)) });
        }
    });
}

fn elevator(k: &mut Kit) {
    k.on_wall(WallSide::BackZ, |k| {
        let x = 3.72;
        // car interior
        k.cube(vec3(1.7, 2.95, 0.1), vec3(x, 1.5, -4.93), Mat::new(0x3B4060));
        let glow = k.cube(vec3(1.5, 0.08, 0.5), vec3(x, 2.88, -4.65), Mat::new(FROST)); k.glow(glow, 0xE8FFFB, |g| 0.1 + 3.0 * b2f(g.tower.elevator_open));
        k.cube(vec3(1.6, 0.08, 0.7), vec3(x, 0.1, -4.6), DARK);
        k.cube(vec3(1.5, 0.07, 0.07), vec3(x, 1.1, -4.8), OXIDE);
        let l = k.light(vec3(x, 1.9, -3.7), 0xBDF5EC, 220_000.0, 4.5); k.show(l, |g| g.tower.elevator_open);
        // sliding doors, telescoping into the frame
        for s in [-1.0f32, 1.0] {
            let d = k.group(vec3(x + s * 0.4, 1.5, -4.32));
            k.anim(d, Anim::Move(vec3(s * 0.35, 0.0, 0.0)), |g| b2f(g.tower.elevator_open));
            k.anim(d, Anim::Scale(vec3(0.16, 1.0, 1.0)), |g| b2f(g.tower.elevator_open));
            k.on(d, |k| {
                k.cube(vec3(0.79, 2.8, 0.09), Vec3::ZERO, Mat::new(0xB2BCC4).metal());
                for y in [-0.78, 0.55] { k.cube(vec3(0.56, 1.1, 0.05), vec3(0.0, y, 0.04), PANEL); }
                k.cube(vec3(0.05, 0.6, 0.08), vec3(-s * 0.32, -0.1, 0.07), OXIDE);
            });
        }
        for s in [-1.0, 1.0] { k.cube(vec3(0.3, 3.25, 0.82), vec3(x + s * 0.95, 1.62, -4.56), OXIDE_DK); k.cube(vec3(0.12, 2.9, 0.06), vec3(x + s * 0.95, 1.5, -4.13), OXIDE); }
        k.cube(vec3(2.3, 0.62, 0.9), vec3(x, 3.24, -4.52), OXIDE_DK);
        k.face(vec2(0.86, 0.36), vec3(x - 0.55, 3.24, -4.06), Vec3::Z, Face::text("LIFT", 0xF4F6EE, Some(INK)), 0.5);
        k.live_face(vec2(0.86, 0.36), vec3(x + 0.55, 3.24, -4.06), Vec3::Z, 0.9, |g| if g.tower.elevator_open { Face::text("READY", 0xA6FFF2, Some(0x0C3B38)) } else { Face::text("WAIT", 0xE07A54, Some(INK)) });
        // floor beyond the doors
        for i in 0..6 { k.cube_b(vec3(0.3, 0.02, 0.3), 0.004, vec3(x - 0.85 + i as f32 * 0.34, 0.04, -3.78), Mat::new(if i % 2 == 0 { 0xE9B23C } else { 0x23263A })); }
        // the lever
        let g = k.group(vec3(2.1, 0.0, -4.45));
        k.prop(g, PropId::ExitLever);
        k.on(g, |k| {
            k.cube(vec3(0.34, 1.0, 0.34), vec3(0.0, 0.5, -0.05), OXIDE_DK);
            k.cube(vec3(0.62, 1.25, 0.46), vec3(0.0, 1.5, 0.0), PANEL);
            k.cube(vec3(0.16, 0.95, 0.06), vec3(-0.12, 1.42, 0.23), DARK);
            let lamp = k.ball(0.17, vec3(0.0, 2.24, 0.0), Mat::new(0x3C5A5A).satin()); k.glow(lamp, CYAN, |g| if g.tower.elevator_open { 3.0 } else { 0.0 });
            k.cyl(0.2, 0.08, vec3(0.0, 2.13, 0.0), STEEL);
            for (y, down) in [(1.92, false), (1.02, true)] { let e = k.cube(vec3(0.13, 0.13, 0.05), vec3(0.17, y, 0.23), Mat::new(0x4A5060)); k.glow(e, CYAN, move |g| if g.tower.elevator_open && g.tower.levers[1].is_some() == down { 2.5 } else { 0.0 }); }
            let arm = k.group_t(at(vec3(-0.12, 1.42, 0.2), Quat::from_rotation_x(0.55)));
            k.anim(arm, Anim::RotX(1.75), |g| b2f(g.tower.levers[1].is_some()));
            k.on(arm, |k| { k.cyl(0.055, 0.74, vec3(0.0, 0.37, 0.0), STEEL); k.ball(0.17, vec3(0.0, 0.78, 0.0), Mat::new(0xE8503A).satin()); });
        });
    });
}

fn tube(k: &mut Kit) {
    let g = k.group(vec3(-4.3, 0.0, -4.3));
    k.prop(g, PropId::Tube);
    k.on(g, |k| {
        k.cyl(0.36, 0.5, vec3(0.0, 0.25, 0.0), OXIDE_DK);
        k.cyl(0.28, 3.4, vec3(0.0, 3.2, 0.0), OXIDE);
        for y in [1.55, 2.7, 3.9] { k.cyl(0.35, 0.14, vec3(0.0, y, 0.0), RUST); }
        // glass delivery hatch, where the capsule lands
        k.cube(vec3(0.62, 0.95, 0.1), vec3(-0.18, 1.0, -0.26), DARK);
        let gl = k.cyl(0.33, 0.95, vec3(0.0, 1.0, 0.0), Mat::new(0xCFE6F2).satin().alpha(0.22)); k.commands.entity(gl).insert(NotShadowCaster);
        k.cyl(0.4, 0.1, vec3(0.0, 0.52, 0.0), RUST);
        let cap = k.group(vec3(0.0, 0.95, 0.0));
        k.anim(cap, Anim::Move(vec3(0.0, 2.6, 0.0)), |g| b2f(!g.tower.fork_sent)); k.show(cap, |g| g.tower.fork_sent);
        k.on(cap, |k| { k.cyl(0.2, 0.52, Vec3::ZERO, COPPER.glow(0.15)); for y in [-0.28, 0.28] { k.cyl(0.24, 0.1, vec3(0.0, y, 0.0), RUBBER); } });
        let l = k.ball(0.1, vec3(0.3, 1.72, 0.3), Mat::new(0x3C5A5A)); k.glow(l, CYAN, |g| if g.tower.fork_sent && !g.tower.fork_fitted { 3.0 } else { 0.0 });
    });
}

fn scope(k: &mut Kit) {
    let cx = -0.2;
    k.cube(vec3(2.5, 0.95, 1.5), vec3(cx, 0.475, -4.12), Mat::new(0x4C5570).satin());
    k.cube(vec3(2.6, 0.1, 1.6), vec3(cx, 0.98, -4.1), STEEL);
    for x in [-0.6, 0.6] { k.cube(vec3(1.08, 0.66, 0.05), vec3(cx + x, 0.46, -3.35), Mat::new(0x5E6886).satin()); k.cube(vec3(0.4, 0.06, 0.07), vec3(cx + x, 0.64, -3.31), OXIDE); }
    let g = k.group(vec3(cx, 1.16, -4.38));
    k.prop(g, PropId::Oscilloscope);
    k.on(g, |k| {
        let f = 0.5; // front plane
        k.cube_b(vec3(2.3, 1.78, 1.0), 0.09, vec3(0.0, 0.89, 0.0), Mat::new(0xA9B4BC).satin());
        k.cube_b(vec3(2.1, 1.6, 0.08), 0.03, vec3(0.0, 0.9, f), Mat::new(0x343A56).satin());
        for x in [-0.85, 0.85] { k.cube(vec3(0.2, 0.2, 0.7), vec3(x, -0.06, 0.0), DARK); }
        // tube
        let (sx, sy) = (-0.36, 0.92);
        k.cube_b(vec3(1.36, 1.18, 0.14), 0.05, vec3(sx, sy, f + 0.04), Mat::new(0xDDE3E8).satin());
        let scr = k.cube_b(vec3(1.18, 1.02, 0.1), 0.04, vec3(sx, sy, f + 0.09), Mat::new(0x0A1F17).satin()); k.glow(scr, 0x1E9A55, |g| if g.tower.scope_on { 0.35 } else { 0.0 });
        let on = k.group(vec3(sx, sy, f + 0.145)); k.show(on, |g| g.tower.scope_on);
        k.on(on, |k| {
            for i in -2..=2 { k.cube_b(vec3(1.1, 0.008, 0.006), 0.001, vec3(0.0, i as f32 * 0.2, 0.0), Mat::new(0x2C7A4F).glow(0.4)); k.cube_b(vec3(0.008, 0.94, 0.006), 0.001, vec3(i as f32 * 0.22, 0.0, 0.0), Mat::new(0x2C7A4F).glow(0.4)); }
            let wave = |k: &mut Kit, y: f32, amp: f32, freq: f32| { let v: Vec<Vec3> = (0..=24).map(|i| { let x = i as f32 / 24.0; vec3(-0.52 + x * 1.04, y + (x * TAU * freq).sin() * amp * (0.55 + 0.45 * (x * 9.0).cos()), 0.012) }).collect(); k.pipe(0.018, &v, Mat::new(GREEN).glow(2.2)) };
            let idle = wave(k, 0.0, 0.3, 2.5); k.show(idle, |g| g.tower.scope_tooth().is_none() && !g.tower.automaton_done);
            let done = wave(k, 0.0, 0.12, 1.0); k.show(done, |g| g.tower.automaton_done);
            let busy = wave(k, -0.36, 0.09, 4.0); k.show(busy, |g| g.tower.scope_tooth().is_some());
        });
        let n = k.live_face(vec2(0.72, 0.68), vec3(sx, sy + 0.12, f + 0.165), Vec3::Z, 1.6, |g| Face::text(g.tower.scope_tooth().map(|t| (t + 1).to_string()).unwrap_or_default(), GREEN, Some(0x06281A)));
        k.show(n, |g| g.tower.scope_tooth().is_some());
        // six tooth lamps over the tube repeat the number without words
        for i in 0..6u8 { let e = k.cube(vec3(0.15, 0.2, 0.1), vec3(sx - 0.5 + i as f32 * 0.2, 1.62, f + 0.06), Mat::new(0x8A948F).satin()); k.glow(e, GREEN, move |g| if g.tower.scope_tooth() == Some(i) { 2.6 } else { 0.0 }); }
        // cartridge slot, knobs, beat counter
        k.cube(vec3(0.6, 0.3, 0.12), vec3(0.68, 1.42, f + 0.05), Mat::new(0x14172A));
        let cart = k.cube(vec3(0.5, 0.2, 0.3), vec3(0.68, 1.42, f + 0.1), Mat::new(0xE9B23C).satin()); k.show(cart, |g| g.tower.scope_on);
        let need = k.ball(0.05, vec3(0.68, 1.65, f + 0.06), Mat::new(0x5A3030)); k.glow(need, 0xFF6A4A, |g| if !g.tower.scope_on && g.tower.chess_done { 3.0 } else { 0.0 });
        for (x, y) in [(0.52, 1.02), (0.86, 1.02)] { let e = k.cyl(0.13, 0.14, Vec3::ZERO, STEEL); k.pose(e, at(vec3(x, y, f + 0.08), to_z())); let e = k.cube(vec3(0.03, 0.2, 0.03), Vec3::ZERO, DARK); k.pose(e, at(vec3(x, y, f + 0.16), Quat::from_rotation_z(x))); }
        for i in 0..5u8 { let e = k.cube(vec3(0.1, 0.24, 0.07), vec3(0.44 + i as f32 * 0.13, 0.66, f + 0.05), Mat::new(0x3C5A5A)); k.glow(e, CYAN, move |g| if g.tower.beat > i { 2.0 } else { 0.0 }); }
        k.cube(vec3(1.3, 0.09, 0.12), vec3(0.0, 1.9, 0.0), DARK); for x in [-0.6, 0.6] { k.cube(vec3(0.1, 0.2, 0.12), vec3(x, 1.84, 0.0), DARK); }
    });
    let l = k.light(vec3(-0.5, 2.3, -3.0), GREEN, 70_000.0, 3.0); k.show(l, |g| g.tower.scope_on);
    // schematic buttons on a sloped deck
    k.cube(vec3(2.3, 0.3, 0.7), vec3(cx, 0.98, -3.45), Mat::new(0x343A56).satin());
    let d = k.group_t(at(vec3(cx, 1.12, -3.28), Quat::from_rotation_x(0.62)));
    k.on(d, |k| {
        k.cube(vec3(2.4, 0.14, 1.32), Vec3::ZERO, Mat::new(0x343A56).satin());
        k.cube(vec3(2.24, 0.02, 1.16), vec3(0.0, 0.075, 0.0), Mat::new(0x2B4A8C));
        for i in 0..6u8 {
            let b = k.group(vec3(-0.72 + (i % 3) as f32 * 0.72, 0.09, -0.29 + (i / 3) as f32 * 0.58));
            k.prop(b, PropId::SchemBtn(i));
            k.on(b, |k| {
                k.cube(vec3(0.62, 0.06, 0.52), Vec3::ZERO, STEEL);
                let ready = |g: &Game| b2f(g.tower.scope_on && g.tower.jaw_open && g.tower.beat_b && !g.tower.automaton_done);
                let c = k.cube(vec3(0.52, 0.16, 0.42), vec3(0.0, 0.08, 0.0), Mat::new(0x5C6A86).satin()); k.glow(c, CYAN, move |g| ready(g) * 0.55);
                k.live_face(vec2(0.36, 0.34), vec3(0.0, 0.162, 0.0), Vec3::Y, 0.6, move |g| Face::text((i + 1).to_string(), 0xF4F6EE, Some(if ready(g) > 0.5 { 0x168A80 } else { 0x3C4766 })));
            });
        }
    });
}

fn chess(k: &mut Kit) {
    let t = k.group(vec3(-0.8, 0.0, 2.4));
    let half = SQ * 2.5;
    k.on(t, |k| {
        // the old workbench, now on filing-crate legs
        for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] { k.cube(vec3(0.5, 0.6, 0.5), vec3(x, 0.3, z), Mat::new(0x4C5570).satin()); }
        k.cube(vec3(half * 2.0 + 0.72, 0.18, half * 2.0 + 0.72), vec3(0.0, 0.66, 0.0), OXIDE_DK);
        k.cube(vec3(half * 2.0 + 0.62, 0.06, half * 2.0 + 0.62), vec3(0.0, 0.76, 0.0), Mat::new(0x1B1E3C).satin());
        for i in 0..5 {
            let o = (i as f32 - 2.0) * SQ;
            let (col, row) = (((b'a' + i as u8) as char).to_string(), (5 - i).to_string());
            for s in [-1.0, 1.0] {
                k.face(vec2(0.25, 0.25), vec3(o, 0.79, s * (half + 0.16)), Vec3::Y, Face::text(col.clone(), 0xA6FFF2, Some(0x1B1E3C)), 0.6);
                k.face(vec2(0.25, 0.25), vec3(s * (half + 0.16), 0.79, o), Vec3::Y, Face::text(row.clone(), 0xA6FFF2, Some(0x1B1E3C)), 0.6);
            }
        }
        for sq in 0..25u8 {
            let (r, c) = (sq / 5, sq % 5);
            let g = k.group(vec3((c as f32 - 2.0) * SQ, 0.8, (r as f32 - 2.0) * SQ));
            k.prop(g, PropId::Board(sq));
            k.on(g, |k| {
                let e = k.cube(vec3(SQ - 0.03, 0.1, SQ - 0.03), Vec3::ZERO, Mat::new(if (r + c) % 2 == 0 { 0xAEB9C6 } else { 0x41569A }).satin());
                k.glow(e, CYAN, move |g| if g.tower.selected[1] == Some(sq) { 1.5 } else { 0.0 });
                // invisible body so that clicking a tall piece means its own square, not the one behind
                let hit = k.cube_b(vec3(0.42, 0.8, 0.42), 0.02, vec3(0.0, 0.45, 0.0), Mat::new(0).alpha(0.0));
                k.commands.entity(hit).insert(NotShadowCaster);
                k.show(hit, move |g| g.tower.selected[1].is_none() && g.tower.white.iter().any(|p| p.1 == sq));
                // With a piece in hand the tall handles would hide the squares behind them; own pieces keep a low one.
                let low = k.cube_b(vec3(0.42, 0.24, 0.42), 0.02, vec3(0.0, 0.17, 0.0), Mat::new(0).alpha(0.0));
                k.commands.entity(low).insert(NotShadowCaster);
                k.show(low, move |g| g.tower.selected[1].is_some() && g.tower.white.iter().any(|p| p.1 == sq));
            });
        }
        for kind in [Glyph::Rook, Glyph::Bishop, Glyph::Knight] { for white in [true, false] {
            let pos = move |g: &Game| if white { &g.tower.white } else { &g.tower.black }.iter().find(|p| p.0 == kind).map_or(12, |p| p.1);
            let e = k.group(vec3(-2.0 * SQ, 0.85, -2.0 * SQ));
            k.commands.entity(e).insert(BoardPiece);
            k.anim(e, Anim::Move(Vec3::X * SQ), move |g| (pos(g) % 5) as f32);
            k.anim(e, Anim::Move(Vec3::Z * SQ), move |g| (pos(g) / 5) as f32);
            k.anim(e, Anim::Move(Vec3::Y * 0.22), move |g| b2f(white && g.tower.selected[1] == Some(pos(g))));
            k.on(e, |k| { let p = k.group_t(Transform::from_scale(Vec3::splat(1.22))); k.on(p, |k| piece(k, kind, white)) });
        } }
        // reset plunger on its own bracket
        let b = k.group(vec3(half + 0.72, 0.0, 0.95));
        k.prop(b, PropId::ChessReset);
        k.on(b, |k| {
            k.cube(vec3(0.62, 0.74, 0.8), vec3(0.0, 0.37, 0.0), PANEL);
            k.cyl(0.24, 0.1, vec3(0.0, 0.78, -0.12), DARK);
            k.cyl(0.19, 0.2, vec3(0.0, 0.88, -0.12), Mat::new(0xE8503A).satin());
            k.face(vec2(0.54, 0.19), vec3(0.0, 0.745, 0.27), Vec3::Y, Face::text("RESET", 0xF4F6EE, Some(INK)), 0.4);
            let turn = k.ball(0.07, vec3(0.32, 0.5, 0.0), Mat::new(0x3C5A5A)); k.glow(turn, CYAN, |g| if !g.tower.chess_done && g.tower.to_move() == Era::Archivist && g.tower.wipes >= 3 { 2.5 } else { 0.0 });
        });
    });
}

fn piece(k: &mut Kit, kind: Glyph, white: bool) {
    let m = if white { Mat::new(0xF7F4EA).satin() } else { Mat::new(0x7B5BD0).glow(0.25).alpha(0.42) };
    let mut v = vec![k.cyl(0.21, 0.09, vec3(0.0, 0.045, 0.0), m)];
    match kind {
        Glyph::Rook => {
            v.push(k.taper(0.13, 0.17, 0.38, vec3(0.0, 0.28, 0.0), m));
            v.push(k.cyl(0.2, 0.12, vec3(0.0, 0.53, 0.0), m));
            for i in 0..4 { let a = i as f32 * FRAC_PI_2 + PI / 4.0; v.push(k.cube(vec3(0.12, 0.12, 0.12), vec3(a.cos() * 0.14, 0.64, a.sin() * 0.14), m)); }
        }
        Glyph::Bishop => {
            v.push(k.taper(0.07, 0.17, 0.4, vec3(0.0, 0.29, 0.0), m));
            v.push(k.cyl(0.15, 0.05, vec3(0.0, 0.5, 0.0), m));
            let h = k.ball(0.15, Vec3::ZERO, m); k.pose(h, Transform::from_xyz(0.0, 0.65, 0.0).with_scale(vec3(1.0, 1.3, 1.0))); v.push(h);
            v.push(k.ball(0.05, vec3(0.0, 0.87, 0.0), m));
        }
        _ => {
            v.push(k.taper(0.13, 0.18, 0.16, vec3(0.0, 0.17, 0.0), m));
            let yaw = Quat::from_rotation_y(PI / 4.0); // profile to the default camera
            for (s, p, a) in [(vec3(0.22, 0.42, 0.17), vec3(-0.03, 0.42, 0.0), 0.18f32), (vec3(0.36, 0.19, 0.19), vec3(0.09, 0.62, 0.0), -0.35), (vec3(0.07, 0.13, 0.15), vec3(-0.07, 0.77, 0.0), 0.1)] { let e = k.cube(s, Vec3::ZERO, m); k.pose(e, at(yaw * p, yaw * Quat::from_rotation_z(a))); v.push(e); }
        }
    }
    if !white { for e in v { k.commands.entity(e).insert(NotShadowCaster); } }
}

fn seismograph(k: &mut Kit) {
    let t = k.group(vec3(3.35, 0.0, -0.75));
    k.on(t, |k| {
        k.cube(vec3(2.75, 0.1, 1.5), vec3(0.0, 0.75, 0.0), STEEL);
        for (x, z) in [(-1.2, -0.6), (1.2, -0.6), (-1.2, 0.6), (1.2, 0.6)] { k.cube(vec3(0.14, 0.72, 0.14), vec3(x, 0.36, z), DARK); }
        k.cube(vec3(2.4, 0.08, 1.2), vec3(0.0, 0.2, 0.0), DARK);
        let g = k.group(vec3(0.0, 0.8, 0.0));
        k.prop(g, PropId::Seismograph);
        k.on(g, |k| {
            k.cube(vec3(2.6, 0.22, 1.3), vec3(0.0, 0.11, 0.0), Mat::new(0x343A56).satin());
            let d = k.group_t(at(vec3(-0.22, 0.52, 0.05), Quat::from_rotation_x(0.75)));
            k.on(d, |k| {
                k.cube(vec3(2.0, 0.1, 1.02), vec3(0.0, -0.08, 0.0), OXIDE_DK);
                k.cube_b(vec3(1.84, 0.02, 0.92), 0.004, Vec3::ZERO, PAPER);
                for s in [-1.0, 1.0] { let e = k.cyl(0.15, 1.02, Vec3::ZERO, Mat::new(0xE4DBC4)); k.pose(e, at(vec3(s * 0.97, -0.04, 0.0), to_z())); for z in [-0.54, 0.54] { let e = k.cyl(0.19, 0.07, Vec3::ZERO, OXIDE); k.pose(e, at(vec3(s * 0.97, -0.04, z), to_z())); } }
                for i in 1..5 { k.cube_b(vec3(0.012, 0.01, 0.86), 0.002, vec3(-0.9 + i as f32 * 0.36, 0.012, 0.0), Mat::new(0x9FC4C0)); }
                for z in [-0.4, -0.12, 0.16] { k.cube_b(vec3(1.8, 0.01, 0.01), 0.002, vec3(0.0, 0.012, z), Mat::new(0xBFD4CE)); }
                for i in 0..45usize {
                    let e = k.cube_b(vec3(0.034, 0.03, 0.56), 0.004, vec3(-0.88 + i as f32 * 0.04, 0.022, -0.12), Mat::new(0xC2352B));
                    k.anim(e, Anim::Scale(vec3(1.0, 1.0, 0.0)), move |g| 1.0 - g.tower.trace()[i] as f32 / 100.0);
                }
                // the pen's own shorthand under each pulse: a dot or a dash
                for i in 0..5usize { let x = -0.72 + i as f32 * 0.36;
                    let e = k.cyl(0.06, 0.03, vec3(x, 0.02, 0.32), Mat::new(INK)); k.show(e, move |g| g.tower.rung.get(i) == Some(&false));
                    let e = k.cube_b(vec3(0.26, 0.03, 0.1), 0.01, vec3(x, 0.02, 0.32), Mat::new(INK)); k.show(e, move |g| g.tower.rung.get(i) == Some(&true)); }
                let n = k.group(vec3(-0.9, 0.0, 0.0)); k.anim(n, Anim::Move(Vec3::X * 0.36), |g| g.tower.rung.len() as f32);
                k.on(n, |k| { k.pipe(0.028, &[vec3(0.0, 0.05, -0.12), vec3(0.0, 0.2, -0.3), vec3(0.0, 0.16, -0.62)], BRASS); k.ball(0.055, vec3(0.0, 0.06, -0.12), Mat::new(0xE8503A)); });
                let r = k.cyl(0.03, 2.1, Vec3::ZERO, STEEL); k.pose(r, at(vec3(0.0, 0.16, -0.62), to_x()));
            });
            // resonance box: empty clamp, then the fork
            k.cube(vec3(0.44, 0.36, 0.7), vec3(1.05, 0.38, 0.1), OAK);
            k.cyl(0.1, 0.12, vec3(1.05, 0.6, 0.1), STEEL);
            let ring = k.ring(0.17, 0.03, vec3(1.05, 0.58, 0.1), Mat::new(0x5A3030)); k.glow(ring, 0xFF9A4A, |g| if g.tower.fork_sent && !g.tower.fork_fitted { 2.5 } else { 0.0 });
            let f = k.group(vec3(1.05, 0.62, 0.1)); k.show(f, |g| g.tower.fork_fitted);
            k.on(f, |k| { let c = COPPER.glow(0.2); k.cyl(0.045, 0.34, vec3(0.0, 0.17, 0.0), c); k.cube(vec3(0.36, 0.1, 0.1), vec3(0.0, 0.36, 0.0), c); for x in [-0.14, 0.14] { k.cube(vec3(0.09, 0.66, 0.1), vec3(x, 0.7, 0.0), c); } });
            let ok = k.ball(0.09, vec3(1.05, 0.3, 0.52), Mat::new(0x3C5A5A)); k.glow(ok, CYAN, |g| if g.tower.hymn_ok() { 3.0 } else { 0.0 });
        });
    });
}

fn telegraph(k: &mut Kit) {
    let t = k.group(vec3(3.35, 0.0, 2.35));
    k.on(t, |k| {
        k.cube(vec3(2.85, 0.12, 1.75), vec3(0.0, 0.74, 0.0), Mat::new(0x8A5A34).satin());
        for x in [-1.15, 1.15] { k.cube(vec3(0.42, 0.7, 1.5), vec3(x, 0.35, 0.0), Mat::new(0x4C5570).satin()); }
        let live = |g: &Game| g.active(Era::Archivist, PropId::TelegraphDot);
        for (i, id) in [PropId::TelegraphDot, PropId::TelegraphDash, PropId::TelegraphClear].into_iter().enumerate() {
            let g = k.group(vec3(-0.92 + i as f32 * 0.92, 0.8, 0.3));
            k.prop(g, id);
            k.on(g, |k| {
                let col = [CYAN, CYAN, 0xE8503A][i];
                k.cube(vec3(0.76, 0.12, 0.98), vec3(0.0, 0.06, 0.0), Mat::new(0x23263A).satin());
                for x in [-0.14, 0.14] { k.cube(vec3(0.07, 0.3, 0.14), vec3(x, 0.24, -0.16), BRASS); }
                let a = k.cube(vec3(0.13, 0.09, 0.8), Vec3::ZERO, BRASS); k.pose(a, at(vec3(0.0, 0.32, -0.02), Quat::from_rotation_x(-0.1)));
                k.cyl(0.05, 0.2, vec3(0.0, 0.2, -0.36), COPPER);
                k.cyl(0.07, 0.14, vec3(0.0, 0.42, 0.2), STEEL);
                let cap = k.cyl(0.28, 0.12, vec3(0.0, 0.52, 0.2), Mat::new(0x3A4160).satin()); k.glow(cap, col, move |g| if live(g) { 0.45 } else { 0.0 });
                let m = Mat::new(0xF7F4EA).satin().glow(0.2);
                match i { 0 => { k.cyl(0.1, 0.08, vec3(0.0, 0.59, 0.2), m); } 1 => { k.cube(vec3(0.4, 0.08, 0.14), vec3(0.0, 0.59, 0.2), m); }
                    _ => for s in [-1.0, 1.0] { let e = k.cube(vec3(0.36, 0.08, 0.1), Vec3::ZERO, m); k.pose(e, at(vec3(0.0, 0.59, 0.2), Quat::from_rotation_y(s * PI / 4.0))); } }
            });
        }
        // paper tape: what has been keyed so far
        let tape = k.group_t(at(vec3(0.0, 1.0, -0.62), Quat::from_rotation_x(0.6)));
        k.on(tape, |k| {
            k.cube(vec3(2.6, 0.12, 0.5), vec3(0.0, -0.06, 0.0), Mat::new(0x343A56).satin());
            k.cube_b(vec3(2.2, 0.02, 0.36), 0.004, vec3(-0.12, 0.012, 0.0), PAPER);
            for i in 0..5usize { let x = -0.98 + i as f32 * 0.38;
                k.cube_b(vec3(0.34, 0.01, 0.02), 0.002, vec3(x, 0.024, 0.13), Mat::new(0x9FC4C0));
                let e = k.cyl(0.08, 0.04, vec3(x, 0.035, -0.02), Mat::new(INK)); k.show(e, move |g| g.tower.keyed.get(i) == Some(&false));
                let e = k.cube_b(vec3(0.3, 0.04, 0.11), 0.01, vec3(x, 0.035, -0.02), Mat::new(INK)); k.show(e, move |g| g.tower.keyed.get(i) == Some(&true)); }
            let e = k.cyl(0.24, 0.3, Vec3::ZERO, Mat::new(0xE4DBC4)); k.pose(e, at(vec3(1.14, 0.12, 0.0), to_x()));
            let e = k.cyl(0.08, 0.4, Vec3::ZERO, OXIDE); k.pose(e, at(vec3(1.14, 0.12, 0.0), to_x()));
        });
        k.cube(vec3(2.4, 0.2, 0.4), vec3(0.0, 0.88, -0.64), Mat::new(0x343A56).satin());
    });
}

fn blueprint(k: &mut Kit) {
    let t = k.group(vec3(-3.35, 0.0, -2.2));
    k.prop(t, PropId::Blueprint);
    k.on(t, |k| {
        k.cube(vec3(0.7, 0.1, 1.3), vec3(0.0, 0.1, 0.0), DARK);
        for z in [-0.5, 0.5] { k.cube(vec3(0.12, 0.85, 0.12), vec3(0.0, 0.5, z), STEEL); }
        let d = k.group_t(at(vec3(0.0, 1.0, 0.0), Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.6)));
        k.on(d, |k| {
            k.cube(vec3(2.1, 0.1, 1.25), Vec3::ZERO, OAK);
            k.cube_b(vec3(1.96, 0.02, 1.1), 0.004, vec3(0.0, 0.055, 0.0), Mat::new(0x23499A));
            for i in 0..8usize {
                let (x, z) = (-0.69 + (i % 4) as f32 * 0.46, -0.24 + (i / 4) as f32 * 0.48);
                k.cube_b(vec3(0.43, 0.02, 0.43), 0.003, vec3(x, 0.06, z), Mat::new(0x9DB7E6));
                k.live_face(vec2(0.39, 0.39), vec3(x, 0.07, z), Vec3::Y, 0.3, move |g| match STAMPS[g.stamps[i] as usize % STAMPS.len()] { Some(s) => Face::glyph(s, 0xF4F8FF, Some(0x23499A)), None => Face::blank(Some(0x23499A)) });
            }
            k.cube(vec3(2.1, 0.12, 0.08), vec3(0.0, 0.06, 0.66), OXIDE);
        });
    });
}

fn clutter(k: &mut Kit) {
    k.model("server_rack", vec3(-2.45, 0.02, -4.4), 0.0, 0.84);
    for (y, c) in [(0.8, CYAN), (1.4, 0xF4B52E), (1.95, CYAN)] { let e = k.cube(vec3(0.07, 0.05, 0.03), vec3(-2.1, y, -3.9), Mat::new(c).glow(2.5)); k.idle(e, Idle::Bob(0.05, 1.1 + y)); }
    k.pipe(0.05, &[vec3(-2.2, 2.9, -4.5), vec3(-1.7, 3.05, -4.6), vec3(-1.35, 2.6, -4.6)], CABLE);
    k.pipe(0.04, &[vec3(-2.6, 2.9, -4.5), vec3(-1.6, 2.95, -4.45), vec3(-1.3, 2.2, -4.5)], Mat::new(CYAN).satin());
    // the grant-funded corner: one desk, one computer, one chair
    k.model("office_desk", vec3(0.2, 0.02, -0.85), 0.0, 0.85);
    k.model("office_chair", vec3(0.45, 0.02, -1.75), 200.0, 0.85);
    k.model("crt_monitor", vec3(-0.15, 0.7, -0.95), 25.0, 0.72);
    k.model("dead_plant", vec3(0.95, 0.7, -0.85), 0.0, 0.5);
    k.model("trash_can", vec3(1.45, 0.02, -1.5), 20.0, 0.8);
    // a wheel that fell off the movement in 1961 and was never collected
    let g = k.group_t(at(vec3(4.35, 0.08, 4.35), Quat::from_rotation_y(0.4)));
    k.on(g, |k| { k.gear(0.62, 0.16, 14, Vec3::ZERO, OXIDE_DK); k.cyl(0.34, 0.18, Vec3::ZERO, RUST); k.cyl(0.1, 0.26, Vec3::ZERO, OXIDE); });
    let goose = k.model("goose", vec3(2.35, 0.02, 4.2), 40.0, 1.0); k.prop(goose, PropId::Goose);
}
