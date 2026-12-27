//! Chapter 3, 1994: the same rooftop observatory, seventy years on. Racks, tarps, an overhead projector and one vault.
use crate::{face::*, kit::*, palette::hex, sim::*};
use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}, picking::Pickable, prelude::*};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

const MIDNIGHT: u32 = 0x1C2740;
const INDIGO: u32 = 0x2C3A66;
const SEA: u32 = 0x8FD8C4;
const VIOLET: u32 = 0x7A5BA6;
const AMBER: u32 = 0xF89318;
const GOLD: u32 = 0xFFC24A;
const INK: u32 = 0x141B38;
const FILM: u32 = 0xBFE9DA;
const SLATE: Mat = Mat::new(0x4E6266);
const DARK: Mat = Mat::new(0x2B343C).satin();
const GUN: Mat = Mat::new(0x5B6B78).metal();

/// Base centre of the projector's bed when slides lie on it.
const BED: Vec3 = vec3(-0.95, 1.62, 1.0);

pub fn build(k: &mut Kit) {
    k.shell(SLATE, Mat::new(MIDNIGHT), Mat::new(0x7AA59A));
    floor(k);
    dome(k);
    sky_slit(k);
    murals(k);
    vault(k);
    vault_monitor(k);
    fusebox(k);
    projector(k);
    slides(k);
    dish(k);
    phone_corner(k);
    blueprint(k);
    tube(k);
    clutter(k);
    let g = k.model("goose", vec3(4.15, 0.0, 3.75), 40.0, 1.0);
    k.prop(g, PropId::Goose);
}

// ---- small helpers ----

/// Frame whose +z looks out of the BackX wall and whose +x runs towards the back corner (local x = -world z).
fn back_x(k: &mut Kit, f: impl FnOnce(&mut Kit)) {
    k.on_wall(WallSide::BackX, |k| { let g = k.group_t(Transform::from_xyz(-5.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(FRAC_PI_2))); k.on(g, f) });
}
/// Frame with z = 0 on the BackZ wall surface.
fn back_z(k: &mut Kit, f: impl FnOnce(&mut Kit)) { k.on_wall(WallSide::BackZ, |k| { let g = k.group(vec3(0.0, 0.0, -5.0)); k.on(g, f) }); }

/// Polygon (star-shaped about its centroid, counter-clockwise) extruded towards +z.
fn prism(k: &mut Kit, pts: &[Vec2], depth: f32, pos: Vec3, m: Mat) -> Entity {
    let c = pts.iter().sum::<Vec2>() / pts.len() as f32;
    let (mut p, mut n, mut idx) = (vec![], vec![], vec![]);
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let s = p.len() as u32;
        let d = (b - a).normalize_or(Vec2::X);
        for v in [c, a, b] { p.push([v.x, v.y, depth]); n.push([0.0, 0.0, 1.0]); }
        for (v, z) in [(a, 0.0), (b, 0.0), (b, depth), (a, depth)] { p.push([v.x, v.y, z]); n.push([d.y, -d.x, 0.0]); }
        idx.extend([s, s + 1, s + 2, s + 3, s + 4, s + 5, s + 3, s + 5, s + 6]);
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_indices(Indices::U32(idx));
    let (mesh, mat, parent) = (k.meshes.add(mesh), k.material(m), k.parent);
    k.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(pos), ChildOf(parent))).id()
}
fn star(k: &mut Kit, r: f32, points: usize, pos: Vec3, m: Mat) -> Entity {
    let inner = if points == 4 { 0.32 } else { 0.45 };
    let pts: Vec<Vec2> = (0..points * 2).map(|i| Vec2::from_angle(FRAC_PI_2 + TAU * i as f32 / (points * 2) as f32) * if i % 2 == 0 { r } else { r * inner }).collect();
    prism(k, &pts, 0.02, pos, m)
}
/// Disc facing +z.
fn disc(k: &mut Kit, r: f32, h: f32, pos: Vec3, m: Mat) -> Entity { let e = k.cyl(r, h, Vec3::ZERO, m); k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(FRAC_PI_2))) }
/// Torus facing +z.
fn hoop(k: &mut Kit, r: f32, tube: f32, pos: Vec3, m: Mat) -> Entity { let e = k.ring(r, tube, Vec3::ZERO, m); k.pose(e, Transform::from_translation(pos).with_rotation(Quat::from_rotation_x(FRAC_PI_2))) }

/// Additive light shaft between two quads, bright at `a`, fading towards `b`. Never catches the pointer.
fn shaft(k: &mut Kit, a: [Vec3; 4], b: [Vec3; 4], color: u32, near: f32, far: f32) -> Entity {
    let (mut p, mut c, mut idx) = (vec![], vec![], vec![]);
    for i in 0..4 { let j = (i + 1) % 4; let s = p.len() as u32;
        for (v, s) in [(a[i], near), (a[j], near), (b[j], far), (b[i], far)] { p.push(v.to_array()); c.push([s, s, s, 1.0]); }
        idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]); }
    let n = vec![[0.0, 1.0, 0.0]; p.len()];
    let mesh = k.meshes.add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, n).with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, c).with_inserted_indices(Indices::U32(idx)));
    let mat = k.mats.add(StandardMaterial { base_color: hex(color), unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
    let parent = k.parent;
    k.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), Pickable::IGNORE, bevy::light::NotShadowCaster, ChildOf(parent))).id()
}
fn pips(k: &mut Kit, n: usize, r: f32, gap: f32, pos: Vec3, m: Mat) { for i in 0..n { disc(k, r, 0.03, pos + Vec3::X * (i as f32 - (n as f32 - 1.0) / 2.0) * gap, m); } }

/// The eight sky icons sit clockwise round a 3 x 3 grid with an empty middle: same order as the orrery, same on slides and screen.
fn cell(j: usize) -> Vec2 { [vec2(-1.0, 1.0), vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(1.0, -1.0), vec2(0.0, -1.0), vec2(-1.0, -1.0), vec2(-1.0, 0.0)][j] }
fn loaded(g: &Game) -> usize { g.obs.slide_on.iter().filter(|x| **x).count() }
fn count(g: &Game, j: usize) -> usize { (0..3).filter(|&i| g.obs.slide_on[i] && g.obs.slides[i][j]).count() }
fn on(b: bool) -> f32 { if b { 1.0 } else { 0.0 } }
fn my_turn(g: &Game) -> bool { g.obs.fuse_on && !g.obs.done && g.obs.presser() == Era::Archivist }

// ---- the room ----

fn floor(k: &mut Kit) {
    // What is left of 1924's dome floor: a scuffed celestial inlay under the projector cart.
    let c = vec3(-0.95, 0.0, 1.0);
    k.cyl(2.55, 0.03, c, Mat::new(0x3A4560));
    k.cyl(1.95, 0.034, c, Mat::new(0x46527A));
    for r in [2.55, 1.95] { k.ring(r, 0.035, c + Vec3::Y * 0.01, Mat::new(0x9C8658).metal()); }
    for i in 0..8 { if i == 5 { continue; } let a = TAU * i as f32 / 8.0; let s = star(k, 0.2, 4, Vec3::ZERO, Mat::new(0xA8935F));
        k.pose(s, Transform::from_translation(c + vec3(a.cos() * 2.25, 0.012, a.sin() * 2.25)).with_rotation(Quat::from_rotation_x(-FRAC_PI_2))); }
    // Mismatched replacement tiles.
    for (x, z, c) in [(-3.9, 4.6, 0x5A7074), (0.9, -2.9, 0x5A7074), (2.1, -2.9, 0x465A60), (2.1, -1.7, 0x5E5878), (4.6, 1.6, 0x465A60), (0.5, 4.6, 0x465A60), (-3.0, -1.9, 0x5E5878), (0.9, -0.5, 0x465A60), (4.6, 4.7, 0x5E5878)] { k.cube_b(vec3(1.1, 0.03, 1.1), 0.01, vec3(x, 0.0, z), Mat::new(c)); }
    // Cables: racks to projector, vault to monitor, console to dish.
    let cable = RUBBER;
    k.pipe(0.04, &[vec3(-4.0, 0.05, -1.7), vec3(-2.9, 0.05, -1.3), vec3(-2.3, 0.05, 0.2), vec3(-1.4, 0.05, 0.7)], cable);
    k.pipe(0.04, &[vec3(-0.9, 0.05, -4.1), vec3(-0.55, 0.05, -3.85), vec3(0.3, 0.05, -4.0), vec3(0.6, 0.05, -4.7)], cable);
    k.pipe(0.05, &[vec3(3.75, 0.05, 0.6), vec3(3.2, 0.05, 0.0), vec3(3.4, 0.05, -1.0), vec3(3.8, 0.05, -1.5)], cable);
}

/// Ribs and patina panels of the dome, cut away just above the walls.
fn dome(k: &mut Kit) {
    let arc = |a: f32| vec2(1.0 - a.cos(), a.sin()) * 1.05;
    let rib = |k: &mut Kit, x: f32| { let p: Vec<Vec3> = (0..5).map(|i| { let q = arc(i as f32 * 0.24); vec3(x, 5.0 + q.y, q.x - 0.1) }).collect(); k.pipe(0.075, &p, GUN); };
    let half = |k: &mut Kit, skip: &[usize]| {
        for i in 0..8 { rib(k, -4.9 + i as f32 * 1.4); }
        for i in 0..7 { if skip.contains(&i) { continue; }
            for s in 0..3 { if skip.contains(&(i + 10 * (s + 1))) { continue; }
                let (a, b) = (arc(s as f32 * 0.32), arc((s + 1) as f32 * 0.32));
                let m = (a + b) / 2.0;
                let c = [0x3F6C6A, 0x4B7C76, 0x35565E][(i + s * 2) % 3];
                let e = k.cube_b(vec3(1.32, (b - a).length() + 0.02, 0.06), 0.015, Vec3::ZERO, Mat::new(c).satin());
                k.pose(e, Transform::from_xyz(-4.2 + i as f32 * 1.4, 5.0 + m.y, m.x - 0.13).with_rotation(Quat::from_rotation_x((b.x - a.x).atan2(b.y - a.y)))); }
        }
        let q = arc(0.96);
        k.pipe(0.06, &[vec3(-5.0, 5.0 + q.y, q.x - 0.1), vec3(4.95, 5.0 + q.y, q.x - 0.1)], GUN);
        k.cube_b(vec3(10.3, 0.2, 0.16), 0.04, vec3(0.0, 4.93, 0.03), Mat::new(0x7AA59A));
    };
    back_z(k, |k| half(k, &[1, 25, 36]));
    back_x(k, |k| half(k, &[3, 31, 35, 26]));
}

/// The arched dome slit: stars behind accordion shutters that fold away when the aperture opens.
fn sky_slit(k: &mut Kit) {
    back_z(k, |k| {
        let g = k.group(vec3(-3.1, 1.0, 0.0));
        k.on(g, |k| {
            let (w, h) = (1.15, 2.55);
            let arch = |w: f32, from: usize, to: usize| -> Vec<Vec2> { (from..=to).map(|i| { let a = TAU / 2.0 * i as f32 / 12.0; vec2(a.cos() * w, h + a.sin() * w) }).collect() };
            let mut sky = vec![vec2(-w, 0.0), vec2(w, 0.0)]; sky.extend(arch(w, 0, 12));
            prism(k, &sky, 0.015, Vec3::ZERO, Mat::new(0x2B2A6B).glow(0.55));
            // Milky haze.
            for (x, y, r, c) in [(-0.35, 0.8, 0.7, 0x4A3A8C), (0.2, 1.7, 0.8, 0x4A3A8C), (0.35, 2.5, 0.6, 0x5B4A9E)] { disc(k, r, 0.006, vec3(x, y, 0.02), Mat::new(c).glow(0.5).alpha(0.45)); }
            for (i, (x, y, r)) in [(0.0, 3.35, 0.13), (-0.1, 2.75, 0.07), (0.08, 2.3, 0.12), (-0.04, 1.75, 0.08), (0.05, 1.2, 0.12), (-0.08, 0.7, 0.07), (0.1, 0.35, 0.09), (-0.6, 3.1, 0.09), (-0.8, 2.2, 0.12), (-0.5, 1.5, 0.07), (-0.85, 1.0, 0.1), (-0.45, 0.5, 0.09), (0.9, 1.9, 0.07), (0.6, 1.4, 0.1), (0.85, 0.8, 0.08), (0.5, 0.2, 0.07)].into_iter().enumerate() {
                let s = star(k, r, 4, vec3(x, y, 0.03), Mat::new(if i % 3 == 0 { 0xFFE2A8 } else { 0xE8F4FF }).glow(4.0));
                k.idle(s, Idle::Swing(Vec3::Z * 0.5, 3.0 + i as f32 * 0.37));
            }
            disc(k, 0.4, 0.03, vec3(0.5, 2.75, 0.03), Mat::new(0xFFF0CC).glow(1.6));
            for (x, y, r) in [(0.4, 2.85, 0.09), (0.62, 2.68, 0.06), (0.5, 2.55, 0.05)] { disc(k, r, 0.04, vec3(x, y, 0.03), Mat::new(0xE2C48C).glow(0.9)); }
            // Shutters fold towards their outer edges.
            for side in [-1.0f32, 1.0] {
                let hinge = k.group(vec3(side * w, 0.0, 0.06));
                k.on(hinge, |k| {
                    let gap = 0.24;
                    let inside = |v: Vec2| vec2(v.x - side * w, v.y);
                    let mut p: Vec<Vec2> = if side > 0.0 { let mut p = vec![vec2(gap, 0.0), vec2(w, 0.0)]; p.extend(arch(w, 0, 5)); p.push(vec2(gap, h + (w * w - gap * gap).sqrt())); p } else { let mut p = vec![vec2(-gap, h + (w * w - gap * gap).sqrt())]; p.extend(arch(w, 7, 12)); p.extend([vec2(-w, 0.0), vec2(-gap, 0.0)]); p };
                    for v in &mut p { *v = inside(*v); }
                    prism(k, &p, 0.07, Vec3::ZERO, Mat::new(0x4B7C76).satin());
                    for (i, x) in [0.24f32, 0.47, 0.7, 0.93].into_iter().enumerate() { let top = h + (w * w - (w - x).powi(2)).max(0.0).sqrt() - 0.12; let _ = i; k.cube(vec3(0.07, top, 0.08), vec3(-side * x * 0.93, top / 2.0 + 0.03, 0.09), Mat::new(0x7AA59A).satin()); }
                });
                k.anim(hinge, Anim::Scale(vec3(0.2, 1.0, 1.0)), |g| on(g.obs.aperture_open));
            }
            let mut rim: Vec<Vec3> = vec![vec3(w + 0.06, 0.0, 0.1)]; rim.extend(arch(w + 0.06, 0, 12).into_iter().map(|v| v.extend(0.1))); rim.push(vec3(-w - 0.06, 0.0, 0.1));
            k.pipe(0.09, &rim, Mat::new(0xB08B4A).metal());
            k.cube(vec3(2.7, 0.18, 0.4), vec3(0.0, -0.05, 0.16), GUN);
        });
    });
    // Moonlight.
    let m = k.group(Vec3::ZERO);
    k.show(m, |g| g.obs.aperture_open);
    k.on(m, |k| {
        k.light(vec3(-2.9, 3.2, -3.4), 0xBFD0FF, 260_000.0, 9.0);
        shaft(k, [vec3(-4.0, 4.4, -4.85), vec3(-2.2, 4.4, -4.85), vec3(-2.2, 1.6, -4.85), vec3(-4.0, 1.6, -4.85)], [vec3(-2.6, 0.03, -0.9), vec3(-0.4, 0.03, -1.3), vec3(-1.0, 0.03, -2.9), vec3(-2.9, 0.03, -2.6)], 0x9FB4FF, 0.17, 0.05);
    });
}

/// Constellation murals from 1924, mostly still attached.
fn murals(k: &mut Kit) {
    let faded = Mat::new(0x8C7A55);
    let line = Mat::new(0x4F5A80);
    let chain = |k: &mut Kit, pts: &[(f32, f32, f32)], broken: usize| {
        for (i, w) in pts.windows(2).enumerate() { if i != broken { k.pipe(0.014, &[vec3(w[0].0, w[0].1, 0.01), vec3(w[1].0, w[1].1, 0.01)], line); } }
        for (i, p) in pts.iter().enumerate() { star(k, p.2, if i % 2 == 0 { 5 } else { 4 }, vec3(p.0, p.1, 0.005), faded); }
    };
    let patch = |k: &mut Kit, x: f32, y: f32, r: f32, c: u32| { let p: Vec<Vec2> = (0..9).map(|i| Vec2::from_angle(TAU * i as f32 / 9.0) * r * [1.0, 0.7, 1.15, 0.8, 1.05, 0.65, 1.2, 0.85, 0.75][i]).collect(); prism(k, &p, 0.012, vec3(x, y, 0.0), Mat::new(c)); };
    back_z(k, |k| {
        patch(k, 4.35, 4.0, 0.5, 0x33406A); patch(k, 4.2, 0.6, 0.45, 0x3F4A62); patch(k, -0.9, 4.1, 0.55, 0x33406A);
        chain(k, &[(-1.5, 3.6, 0.13), (-1.2, 4.4, 0.17), (-0.7, 3.9, 0.12), (-0.8, 3.3, 0.1)], 1);
        chain(k, &[(3.9, 4.45, 0.13), (4.5, 4.2, 0.17), (4.3, 3.6, 0.12)], 9);
    });
    back_x(k, |k| {
        patch(k, -1.9, 2.0, 0.4, 0x33406A); patch(k, 3.9, 2.6, 0.5, 0x3F4A62); patch(k, -4.5, 2.3, 0.4, 0x33406A);
        chain(k, &[(-2.05, 4.55, 0.13), (-1.75, 3.7, 0.16), (-2.05, 2.9, 0.12), (-1.8, 2.2, 0.14)], 2);
        chain(k, &[(3.6, 4.4, 0.13), (4.3, 4.0, 0.17), (3.75, 3.3, 0.12)], 0);
        chain(k, &[(-4.75, 4.6, 0.1), (-4.65, 3.6, 0.13)], 0);
    });
}

fn vault(k: &mut Kit) {
    back_z(k, |k| {
        let c = vec3(1.5, 2.1, 0.0);
        let r = 1.78;
        k.cube_b(vec3(4.15, 4.2, 0.24), 0.08, c + Vec3::Z * 0.1, Mat::new(0x3C4A5E).metal());
        for (x, y) in [(-1.85, -1.85), (1.85, -1.85), (-1.85, 1.85), (1.85, 1.85)] { disc(k, 0.12, 0.12, c + vec3(x, y, 0.25), BRASS); }
        // Behind the door: gold, in steps.
        disc(k, r, 0.05, c + Vec3::Z * 0.23, Mat::new(0x5A3A10));
        for (i, (rr, g)) in [(1.6, 0.5), (1.2, 1.1), (0.8, 2.2)].into_iter().enumerate() { let e = disc(k, rr, 0.03, c + Vec3::Z * (0.26 + i as f32 * 0.02), Mat::new(GOLD)); k.glow(e, GOLD, move |s| on(s.obs.done) * g); }
        let l = k.light(c + vec3(0.0, 0.2, 1.4), GOLD, 900_000.0, 12.0);
        k.show(l, |g| g.obs.done);
        let ray = k.group(Vec3::ZERO);
        k.show(ray, |g| g.obs.done);
        k.on(ray, |k| shaft(k, [c + vec3(-1.2, 1.2, 0.3), c + vec3(1.2, 1.2, 0.3), c + vec3(1.2, -1.2, 0.3), c + vec3(-1.2, -1.2, 0.3)], [vec3(-0.4, 3.0, 4.5), vec3(3.6, 3.0, 4.5), vec3(3.9, 0.03, 4.0), vec3(-0.6, 0.03, 4.0)], GOLD, 0.4, 0.0));

        // Rim: amber while it is this era's turn.
        hoop(k, r + 0.1, 0.13, c + Vec3::Z * 0.28, GUN);
        let rim = hoop(k, r + 0.1, 0.075, c + Vec3::Z * 0.39, Mat::new(0x7A5A2C).satin());
        k.glow(rim, AMBER, |g| if my_turn(g) { 3.5 } else if g.obs.done { 1.5 } else { 0.0 });
        // Eight progress lamps over the top.
        for i in 0..VAULT_LAMPS { let a = FRAC_PI_2 + (3.5 - i as f32) * 0.2; let p = c + vec3(a.cos() * 2.12, a.sin() * 2.12 - 0.02, 0.27);
            disc(k, 0.125, 0.1, p, DARK);
            let e = k.ball(0.095, p + Vec3::Z * 0.05, Mat::new(0x5D7A78).satin());
            k.glow(e, SEA, move |g| if g.obs.hits > i || g.obs.done { 3.0 } else { 0.0 }); }

        // Door, hinged on the left.
        let door = k.group(c + vec3(-r, 0.0, 0.3));
        k.anim(door, Anim::RotY(-1.95), |g| on(g.obs.done));
        k.on(door, |k| {
            let o = vec3(r, 0.0, 0.0);
            disc(k, r - 0.02, 0.24, o + Vec3::Z * 0.12, Mat::new(0x66788A).metal());
            hoop(k, r - 0.14, 0.05, o + Vec3::Z * 0.25, Mat::new(0x8797A6).metal());
            for y in [-0.8, 0.8] { k.cyl(0.13, 0.6, vec3(-0.02, y, 0.14), BRASS); }
            for i in 0..12 { let a = TAU * (i as f32 + 0.5) / 12.0; disc(k, 0.055, 0.06, o + vec3(a.cos() * 1.52, a.sin() * 1.52, 0.27), BRASS); }
            // Bolts on the inside, seen once it swings open.
            for i in 0..6 { let a = TAU * i as f32 / 6.0; k.cube(vec3(0.3, 0.16, 0.1), o + vec3(a.cos() * 1.1, a.sin() * 1.1, -0.03), BRASS); }
            k.cube_b(vec3(2.72, 1.86, 0.1), 0.04, o + Vec3::Z * 0.27, DARK);
            for i in 0..6u8 {
                let p = o + vec3((i % 3) as f32 * 0.87 - 0.87, 0.435 - (i / 3) as f32 * 0.87, 0.32);
                let key = k.group(p);
                k.prop(key, PropId::VaultKey(i));
                k.on(key, |k| {
                    let plate = k.cube_b(vec3(0.84, 0.84, 0.05), 0.02, Vec3::ZERO, Mat::new(0x39434D).satin());
                    k.glow(plate, AMBER, |g| if my_turn(g) { 1.8 } else { 0.0 });
                    let cap = k.group(Vec3::ZERO);
                    k.anim(cap, Anim::Move(vec3(0.0, 0.0, 0.09)), |g| on(my_turn(g)));
                    k.on(cap, |k| {
                        k.cube_b(vec3(0.74, 0.74, 0.18), 0.06, Vec3::Z * 0.1, Mat::new(INK).satin());
                        k.live_face(vec2(0.6, 0.6), Vec3::Z * 0.193, Vec3::Z, 0.9, move |g| Face::glyph(g.obs.grid[i as usize], if my_turn(g) { 0xFFF3D6 } else if g.obs.fuse_on { 0xA9C9C4 } else { 0x6F8593 }, Some(INK)));
                    });
                });
            }
        });
        // Conduit from the fusebox.
        k.pipe(0.07, &[vec3(4.3, 1.4, 0.12), vec3(4.3, 0.35, 0.12), vec3(3.5, 0.35, 0.12)], COPPER);
    });
    k.light(vec3(1.6, 4.3, -2.6), 0xFFD9A0, 170_000.0, 7.0);
}
const VAULT_LAMPS: u8 = observatory::VAULT_HITS;

fn vault_monitor(k: &mut Kit) {
    let base = k.group(vec3(-1.62, 0.0, -4.25));
    k.on(base, |k| {
        for x in [-0.4, 0.4] { k.model("filing_cabinet", vec3(x, 0.0, -0.05), 0.0, 0.8); }
        k.cube(vec3(1.8, 0.1, 1.0), vec3(0.0, 1.57, 0.0), Mat::new(0x7AA59A).satin());
    });
    let g = k.group_t(Transform::from_xyz(-1.62, 1.62, -4.2).with_rotation(Quat::from_rotation_y(0.3)).with_scale(Vec3::splat(1.35)));
    k.prop(g, PropId::VaultMonitor);
    k.on(g, |k| {
        k.model("crt_monitor", Vec3::ZERO, 0.0, 1.0);
        k.live_face(vec2(0.94, 0.7), vec3(0.0, 0.65, 0.515), Vec3::Z, 0.5, |g| Face::blank(Some(if g.obs.target_for(Era::Archivist).is_some() { 0x3A2208 } else if g.obs.fuse_on { 0x0F3A3C } else { 0x14262E })));
        // The symbol gets the whole screen; words only fill it when there is no symbol.
        k.live_face(vec2(0.52, 0.52), vec3(0.0, 0.715, 0.525), Vec3::Z, 1.6, |g| match g.obs.target_for(Era::Archivist) {
            Some(t) => Face::glyph(t, 0xFFC868, None),
            None if g.obs.done => Face::glyph(Glyph::Check, SEA, None),
            None if g.obs.fuse_on => Face::glyph(Glyph::Hand, SEA, None),
            None => Face::glyph(Glyph::Moon, 0x3F7076, None),
        });
        k.live_face(vec2(0.86, 0.14), vec3(0.0, 0.385, 0.525), Vec3::Z, 1.2, |g| {
            let o = &g.obs;
            let (s, c) = if o.done { ("OPEN".to_string(), SEA) } else if o.target_for(Era::Archivist).is_some() { (format!("1924 PRESS  {}/8", o.hits), 0xFFC868) } else if o.fuse_on { (format!("YOU PRESS  {}/8", o.hits), SEA) } else { ("NO SIGNAL".into(), 0x5F9A9A) };
            Face::text(s, c, None)
        });
        let led = k.cube(vec3(0.09, 0.05, 0.03), vec3(0.45, 0.2, 0.56), Mat::new(0x59706C));
        k.glow(led, SEA, |g| if g.obs.fuse_on { 4.0 } else { 0.3 });
    });
    let l = k.light(vec3(-1.2, 2.4, -2.9), SEA, 90_000.0, 4.5);
    k.show(l, |g| g.obs.fuse_on);
}

fn fusebox(k: &mut Kit) {
    back_z(k, |k| {
        let g = k.group(vec3(4.3, 2.2, 0.0));
        k.prop(g, PropId::Fusebox);
        k.on(g, |k| {
            k.cube_b(vec3(1.15, 1.75, 0.3), 0.05, vec3(0.0, 0.0, 0.15), Mat::new(0x7AA59A).satin());
            k.cube_b(vec3(0.95, 1.55, 0.06), 0.02, vec3(0.0, 0.0, 0.3), DARK);
            // Its little door hangs open.
            let d = k.cube_b(vec3(0.06, 1.7, 0.75), 0.02, Vec3::ZERO, Mat::new(0x7AA59A).satin());
            k.pose(d, Transform::from_xyz(-0.62, 0.0, 0.62).with_rotation(Quat::from_rotation_y(-0.25)));
            // Socket, and the fuse once fitted.
            for y in [0.02, 0.6] { k.cube(vec3(0.34, 0.12, 0.18), vec3(-0.24, y, 0.4), COPPER); }
            let gap = k.cube(vec3(0.24, 0.44, 0.04), vec3(-0.24, 0.31, 0.33), Mat::new(0x10161C));
            k.glow(gap, AMBER, |g| if g.obs.aperture_open && g.obs.phone_done && !g.obs.fuse_on { 1.6 } else { 0.0 });
            let fuse = k.group(vec3(-0.24, 0.31, 0.46));
            k.show(fuse, |g| g.obs.fuse_on);
            k.on(fuse, |k| { k.cyl(0.12, 0.44, Vec3::ZERO, Mat::new(0xFFD98A).glow(2.5)); for y in [-0.24, 0.24] { k.cyl(0.14, 0.12, Vec3::Y * y, BRASS); } });
            // Knife switch: down = off, up = on.
            k.cube(vec3(0.26, 0.5, 0.08), vec3(0.27, 0.31, 0.34), GUN);
            let lever = k.group_t(Transform::from_xyz(0.27, 0.28, 0.4).with_rotation(Quat::from_rotation_x(2.6)));
            k.on(lever, |k| { k.cube(vec3(0.1, 0.5, 0.08), Vec3::Y * 0.22, STEEL); k.ball(0.13, Vec3::Y * 0.48, Mat::new(0xD8543C).satin()); });
            k.anim(lever, Anim::RotX(-2.4), |g| on(g.obs.fuse_on));
            for (i, x) in [-0.27f32, 0.0, 0.27].into_iter().enumerate() { let e = k.ball(0.09, vec3(x, -0.3, 0.35), Mat::new(0x50605E).satin());
                k.glow(e, [SEA, SEA, GOLD][i], move |g| 3.5 * on([g.obs.aperture_open, g.obs.phone_done, g.obs.fuse_on][i])); }
            // The three things the lamps wait for.
            for (x, gl) in [(-0.27, Glyph::Moon), (0.0, Glyph::Phone), (0.27, Glyph::Key)] { k.face(vec2(0.2, 0.2), vec3(x, -0.54, 0.335), Vec3::Z, Face::glyph(gl, 0xCFE9DF, None), 0.5); }
        });
        let l = k.light(vec3(4.2, 2.4, 1.2), GOLD, 90_000.0, 4.0);
        k.show(l, |g| g.obs.fuse_on);
    });
}

fn projector(k: &mut Kit) {
    let floor = vec3(BED.x, 0.0, BED.z);
    let g = k.group(floor);
    k.prop(g, PropId::Projector);
    k.on(g, |k| {
        // AV cart.
        for y in [0.16, 0.42] { k.cube(vec3(1.5, 0.08, 1.3), vec3(0.0, y, 0.0), GUN); }
        for (x, z) in [(-0.66, -0.56), (0.66, -0.56), (-0.66, 0.56), (0.66, 0.56)] { k.cyl(0.05, 0.45, vec3(x, 0.24, z), STEEL); k.ball(0.09, vec3(x, 0.09, z), RUBBER); }
        k.model("overhead_projector", vec3(0.0, 0.46, 0.0), -90.0, 1.25);
        let bed = k.cube_b(vec3(1.0, 0.03, 1.0), 0.01, vec3(0.0, BED.y - 0.03, 0.0), Mat::new(FILM));
        k.glow(bed, FILM, |g| if loaded(g) > 0 { 2.5 } else { 0.15 });
        let l = k.light(vec3(0.0, 2.1, 0.0), 0xD6FFF0, 90_000.0, 4.0);
        k.show(l, |g| loaded(g) > 0);
    });
    let beam = k.group(Vec3::ZERO);
    k.show(beam, |g| loaded(g) > 0);
    let (z0, z1) = (-3.15, 1.35);
    k.on(beam, |k| {
        let (x, y, z) = (BED.x - 0.35, 2.45, BED.z);
        shaft(k, [vec3(x, y + 0.1, z + 0.14), vec3(x, y + 0.1, z - 0.14), vec3(x, y - 0.1, z - 0.14), vec3(x, y - 0.1, z + 0.14)], [vec3(-4.85, 4.5, z1), vec3(-4.85, 4.5, z0), vec3(-4.85, 1.8, z0), vec3(-4.85, 1.8, z1)], 0xBFEFE0, 0.3, 0.02);
        k.light(vec3(-3.0, 3.1, -0.9), 0xC8FFEC, 260_000.0, 8.0);
    });
    // The screen on the wall: an overlay of every loaded slide.
    back_x(k, |k| {
        let s = k.group(vec3(0.9, 3.15, 0.0));
        k.prop(s, PropId::Projector);
        k.on(s, |k| {
            k.cube_b(vec3(4.75, 2.95, 0.1), 0.03, Vec3::Z * 0.1, DARK);
            let sheet = k.cube_b(vec3(4.5, 2.7, 0.04), 0.01, Vec3::Z * 0.16, Mat::new(0x93ADB0));
            k.glow(sheet, FILM, |g| if loaded(g) > 0 { 0.55 } else { 0.0 });
            let tube = k.cyl(0.13, 4.9, Vec3::ZERO, GUN);
            k.pose(tube, Transform::from_xyz(0.0, 1.5, 0.16).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            k.cube(vec3(4.6, 0.1, 0.12), vec3(0.0, -1.42, 0.16), GUN);
            let z = 0.19;
            // Orbit lines, so it reads as a chart.
            let chart = Mat::new(0x5E8F96);
            for (a, b) in [(1.55, 0.88), (0.72, 0.36)] { let p: Vec<Vec3> = (0..=40).map(|i| { let t = TAU * i as f32 / 40.0; vec3(t.cos() * a, t.sin() * b, z) }).collect(); k.pipe(0.012, &p, chart); }
            for j in 0..8 {
                let c = cell(j);
                let at = vec3(c.x * 1.5, c.y * 0.87, z);
                let cellg = k.group(at);
                k.show(cellg, move |g| count(g, j) > 0);
                k.on(cellg, |k| {
                    // A solid halo marks icons shared by every loaded slide.
                    let halo = k.cube_b(vec3(0.98, 0.84, 0.02), 0.009, Vec3::ZERO, Mat::new(0xF0982A).glow(0.5));
                    k.show(halo, move |g| loaded(g) > 1 && count(g, j) == loaded(g));
                    let back = k.cube_b(vec3(0.9, 0.76, 0.02), 0.009, Vec3::Z * 0.008, Mat::new(0xD3F3E8).glow(0.4));
                    let _ = back;
                    k.live_face(vec2(0.54, 0.54), vec3(0.0, 0.08, 0.024), Vec3::Z, 0.0, move |g| Face::glyph(g.obs.sky[j], INK, None));
                    for n in 1..=3 { let p = k.group(Vec3::ZERO); k.show(p, move |g| count(g, j) == n); k.on(p, |k| pips(k, n, 0.055, 0.17, vec3(0.0, -0.28, 0.02), Mat::new(INK))); }
                });
            }
            // Middle: which slides are loaded, by their dots.
            for i in 0..3 {
                let t = k.group(vec3((i as f32 - 1.0) * 0.46, 0.0, z));
                k.on(t, |k| {
                    let e = k.cube_b(vec3(0.4, 0.3, 0.03), 0.012, Vec3::ZERO, Mat::new(0x64808A));
                    k.glow(e, AMBER, move |g| 0.9 * on(g.obs.slide_on[i]));
                    pips(k, i + 1, 0.045, 0.115, vec3(0.0, 0.0, 0.01), Mat::new(INK));
                });
            }
        });
    });
}

fn slides(k: &mut Kit) {
    // A light table angled at the viewer, with a slot for each transparency.
    let yaw = Quat::from_rotation_y(FRAC_PI_4);
    let origin = vec3(1.35, 0.0, 3.45);
    let tilt = 0.24f32;
    let t = k.group_t(Transform::from_translation(origin).with_rotation(yaw));
    k.on(t, |k| {
        k.cube_b(vec3(4.5, 0.42, 0.85), 0.06, vec3(0.0, 0.21, -0.05), Mat::new(0x5E5878));
        k.cube_b(vec3(4.6, 0.1, 0.95), 0.03, vec3(0.0, 0.46, -0.05), Mat::new(0x7AA59A).satin());
        k.cube(vec3(4.4, 0.1, 0.1), vec3(0.0, 0.55, 0.3), BRASS);
        let b = k.group_t(Transform::from_xyz(0.0, 0.5, -0.02).with_rotation(Quat::from_rotation_x(-tilt)));
        k.on(b, |k| {
            k.cube_b(vec3(4.4, 1.3, 0.1), 0.03, vec3(0.0, 0.62, -0.1), DARK);
            for i in 0..3 {
                k.cube_b(vec3(1.2, 1.08, 0.03), 0.01, vec3((i as f32 - 1.0) * 1.45, 0.62, -0.04), Mat::new(0x9CC9C4).glow(0.5));
                pips(k, i + 1, 0.11, 0.32, vec3((i as f32 - 1.0) * 1.45, 0.62, -0.02), Mat::new(0x4E7F86));
            }
        });
    });
    k.light(origin + vec3(0.9, 1.6, 0.9), 0xCFFFF0, 60_000.0, 4.0);
    let (w, h) = (1.32, 1.2);
    for i in 0..3usize {
        let rot = yaw * Quat::from_rotation_x(-tilt);
        let local = vec3((i as f32 - 1.0) * 1.45, 0.52, 0.03);
        let home = origin + yaw * local + rot * vec3(0.0, h / 2.0 + 0.03, 0.0);
        let s = k.group_t(Transform::from_translation(home).with_rotation(rot));
        k.prop(s, PropId::Slide(i as u8));
        let bed = BED + vec3(0.0, 0.02 + i as f32 * 0.09, 0.0);
        k.anim(s, Anim::Move(bed - home), move |g| on(g.obs.slide_on[i]));
        k.anim(s, Anim::RotX(tilt - FRAC_PI_2), move |g| on(g.obs.slide_on[i]));
        k.anim(s, Anim::RotZ(-3.0 * FRAC_PI_4), move |g| on(g.obs.slide_on[i]));
        k.on(s, |k| {
            let card = Mat::new(0xF1E6CF);
            for y in [-1.0, 1.0] { k.cube_b(vec3(w, 0.1, 0.06), 0.015, vec3(0.0, y * (h / 2.0 - 0.05), 0.0), card); }
            for x in [-1.0, 1.0] { k.cube_b(vec3(0.1, h, 0.06), 0.015, vec3(x * (w / 2.0 - 0.05), 0.0, 0.0), card); }
            k.cube_b(vec3(w - 0.16, h - 0.16, 0.02), 0.005, Vec3::ZERO, Mat::new(0xD9F5EA).glow(0.35));
            for j in 0..8 { let c = cell(j) * vec2(0.37, 0.335);
                k.live_face(vec2(0.31, 0.31), vec3(c.x, c.y, 0.014), Vec3::Z, 0.0, move |g| if g.obs.slides[i][j] { Face::glyph(g.obs.sky[j], INK, None) } else { Face::blank(None) }); }
            // Tab: its own place along the edge, and 1, 2 or 3 dots.
            let x = (i as f32 - 1.0) * 0.4;
            k.cube_b(vec3(0.5, 0.24, 0.06), 0.02, vec3(x, h / 2.0 + 0.1, 0.0), Mat::new([0xF0A63C, 0x9C7FD0, 0x6CC7B4][i]).satin());
            pips(k, i + 1, 0.05, 0.135, vec3(x, h / 2.0 + 0.11, 0.025), Mat::new(INK));
        });
    }
}

fn dish(k: &mut Kit) {
    // The dish itself swings round to the slit.
    let g = k.group(vec3(3.85, 0.0, -1.75));
    k.prop(g, PropId::DishControl);
    k.on(g, |k| {
        k.cyl(0.8, 0.16, Vec3::Y * 0.08, GUN);
        let r = k.ring(0.8, 0.05, Vec3::Y * 0.16, Mat::new(0x5C6E70));
        k.glow(r, SEA, |g| 3.0 * on(g.obs.aperture_open));
        let d = k.group_t(Transform::from_xyz(0.0, 0.16, 0.0).with_rotation(Quat::from_rotation_y(1.25)));
        k.anim(d, Anim::RotY(-2.2), |g| on(g.obs.aperture_open));
        k.on(d, |k| k.model("satellite_dish", Vec3::ZERO, 0.0, 1.1));
    });
    // Console with an oversized joystick.
    let c = k.group_t(Transform::from_xyz(3.95, 0.0, 0.85).with_rotation(Quat::from_rotation_y(FRAC_PI_4)));
    k.prop(c, PropId::DishControl);
    k.on(c, |k| {
        k.cube_b(vec3(1.25, 0.75, 0.8), 0.08, vec3(0.0, 0.38, 0.0), Mat::new(0x5E5878).satin());
        let top = k.group_t(Transform::from_xyz(0.0, 0.8, 0.0).with_rotation(Quat::from_rotation_x(0.3)));
        k.on(top, |k| {
            k.cube_b(vec3(1.4, 0.16, 1.0), 0.05, Vec3::ZERO, Mat::new(0x7AA59A).satin());
            k.cyl(0.27, 0.08, vec3(-0.3, 0.1, 0.08), RUBBER);
            let j = k.group_t(Transform::from_xyz(-0.3, 0.1, 0.08).with_rotation(Quat::from_rotation_z(0.45)));
            k.anim(j, Anim::RotZ(-0.45), |g| on(g.obs.aperture_open));
            k.on(j, |k| { k.cyl(0.07, 0.5, Vec3::Y * 0.25, STEEL); k.ball(0.2, Vec3::Y * 0.56, Mat::new(0xE2603F).satin()); });
            // Ready lamp: amber once three slides are in, sea glass when open.
            k.cyl(0.18, 0.06, vec3(0.36, 0.1, 0.22), DARK);
            let a = k.ball(0.14, vec3(0.36, 0.13, 0.22), Mat::new(0x6B5A3C).satin());
            k.glow(a, AMBER, |g| if g.obs.aperture_open { 0.0 } else if loaded(g) == 3 { 3.0 } else { 0.1 });
            k.live_face(vec2(0.46, 0.34), vec3(0.36, 0.085, -0.2), Vec3::Y, 1.0, |g| if g.obs.aperture_open { Face::glyph(Glyph::Check, SEA, Some(0x0F3A3C)) } else { Face::glyph(Glyph::Moon, if loaded(g) == 3 { 0xFFC868 } else { 0x7FA8A8 }, Some(0x14262E)) });
        });
    });
}

fn phone_corner(k: &mut Kit) {
    let d = k.group_t(Transform::from_xyz(-4.25, 0.0, 3.05).with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    k.on(d, |k| {
        // Local +x runs to the back corner.
        k.model("office_desk", Vec3::ZERO, 0.0, 1.0);
        let top = 1.01;
        k.model("beige_pc", vec3(-1.02, top, -0.1), 0.0, 0.62);
        k.model("coffee_mug", vec3(-0.5, top, 0.3), -40.0, 0.9);
        k.model("floppy_box", vec3(-0.55, top, -0.25), 15.0, 0.7);
        // Lamp.
        k.cyl(0.2, 0.05, vec3(1.0, top + 0.02, -0.25), BRASS);
        k.pipe(0.03, &[vec3(1.0, top, -0.25), vec3(1.08, top + 0.55, -0.35), vec3(0.88, top + 0.85, -0.1)], BRASS);
        let shade = k.taper(0.09, 0.24, 0.24, Vec3::ZERO, Mat::new(0x3F7F78).satin());
        k.pose(shade, Transform::from_xyz(0.85, top + 0.82, -0.05).with_rotation(Quat::from_rotation_z(-0.25)));
        k.ball(0.12, vec3(0.82, top + 0.72, -0.04), Mat::new(0xFFE0A0).glow(5.0));
        k.light(vec3(0.6, top + 0.9, 0.35), 0xFFBE6A, 150_000.0, 5.5);

        let p = k.group(vec3(0.3, top, 0.08));
        k.prop(p, PropId::Phone);
        k.on(p, |k| {
            k.cube_b(vec3(0.95, 0.16, 0.75), 0.05, vec3(0.0, 0.08, 0.0), DARK);
            let ring = k.cube_b(vec3(1.02, 0.05, 0.82), 0.02, vec3(0.0, 0.035, 0.0), Mat::new(0x7A5A2C));
            // Amber when it wants answering, sea glass while connected.
            k.glow(ring, AMBER, |g| if g.obs.phone_done { 0.0 } else if g.obs.on_phone[Era::Curator.idx()] && !g.obs.on_phone[Era::Archivist.idx()] { 4.0 } else { 0.6 });
            for i in 0..3u8 { let e = k.ball(0.055, vec3((i as f32 - 1.0) * 0.24, 0.13, 0.37), Mat::new(0x5D7A78).satin()); k.glow(e, SEA, move |g| if g.obs.round > i { 4.0 } else { 0.0 }); }
            let h = k.group(vec3(0.05, 0.16, -0.02));
            k.anim(h, Anim::Move(vec3(0.0, 0.42, 0.12)), |g| on(g.obs.on_phone[Era::Archivist.idx()]));
            k.anim(h, Anim::RotZ(0.38), |g| on(g.obs.on_phone[Era::Archivist.idx()]));
            k.on(h, |k| { k.model("brick_phone", Vec3::ZERO, 0.0, 1.75); });
            // Radio arcs while both receivers are up.
            let arcs = k.group(vec3(0.0, 1.8, 0.0));
            k.show(arcs, |g| g.obs.on_phone == [true; 2] && !g.obs.phone_done);
            k.on(arcs, |k| for (i, r) in [0.2f32, 0.36].into_iter().enumerate() { let pts: Vec<Vec3> = (0..=8).map(|n| { let a = 0.5 + n as f32 * 0.27; vec3(a.cos() * r - 0.3, a.sin() * r - 0.2, 0.0) }).collect(); let e = k.pipe(0.03, &pts, Mat::new(SEA).glow(3.0)); k.idle(e, Idle::Bob(0.03, 1.4 + i as f32 * 0.2)); });
            // The fuse that dropped out of it.
            let f = k.group_t(Transform::from_xyz(-0.62, 0.1, 0.3).with_rotation(Quat::from_rotation_z(FRAC_PI_2)));
            k.show(f, |g| g.obs.phone_done && !g.obs.fuse_on);
            k.on(f, |k| { k.cyl(0.09, 0.3, Vec3::ZERO, Mat::new(0xFFD98A).glow(2.0)); for y in [-0.17, 0.17] { k.cyl(0.11, 0.08, Vec3::Y * y, BRASS); } });
        });
    });
    k.model("office_chair", vec3(-2.75, 0.0, 3.5), -70.0, 0.9);
}

fn blueprint(k: &mut Kit) {
    back_x(k, |k| {
        let b = k.group(vec3(-3.35, 3.5, 0.0));
        k.prop(b, PropId::Blueprint);
        k.on(b, |k| {
            k.cube_b(vec3(2.15, 1.35, 0.08), 0.02, Vec3::Z * 0.04, Mat::new(0x6E5A48));
            k.cube_b(vec3(2.0, 1.2, 0.03), 0.008, Vec3::Z * 0.09, Mat::new(0x2F62A8).glow(0.25));
            for i in 1..4 { k.cube_b(vec3(0.015, 1.1, 0.01), 0.002, vec3(i as f32 * 0.48 - 0.96, 0.0, 0.107), Mat::new(0x9FC4F0)); }
            k.cube_b(vec3(1.9, 0.015, 0.01), 0.002, vec3(0.0, 0.0, 0.107), Mat::new(0x9FC4F0));
            for i in 0..8usize { k.live_face(vec2(0.42, 0.42), vec3((i % 4) as f32 * 0.48 - 0.72, 0.28 - (i / 4) as f32 * 0.56, 0.11), Vec3::Z, 0.6, move |g| match STAMPS[g.stamps[i] as usize % STAMPS.len()] { Some(s) => Face::glyph(s, 0xF4F9FF, None), None => Face::blank(None) }); }
            for (x, y) in [(-0.95, 0.55), (0.95, 0.55), (-0.95, -0.55), (0.95, -0.55)] { k.ball(0.05, vec3(x, y, 0.12), BRASS); }
        });
    });
}

fn tube(k: &mut Kit) {
    let g = k.group(vec3(-4.45, 0.0, -4.45));
    k.prop(g, PropId::Tube);
    k.on(g, |k| {
        k.cyl(0.27, 4.4, Vec3::Y * 3.1, Mat::new(0x9FD8D0).satin().glow(0.12).alpha(0.38));
        for y in [1.05, 2.4, 3.8, 5.0] { k.cyl(0.33, 0.14, Vec3::Y * y, BRASS); }
        // Outlet: angled at the viewer.
        let o = k.group_t(Transform::from_rotation(Quat::from_rotation_y(FRAC_PI_4)));
        k.on(o, |k| {
            k.cube_b(vec3(0.95, 1.0, 0.8), 0.08, vec3(0.0, 0.5, 0.05), Mat::new(0x5E5878).satin());
            disc(k, 0.33, 0.12, vec3(0.0, 0.58, 0.48), BRASS);
            disc(k, 0.25, 0.13, vec3(0.0, 0.58, 0.485), Mat::new(0x0F151B));
            k.cube(vec3(0.7, 0.08, 0.35), vec3(0.0, 0.18, 0.58), BRASS);
            k.ball(0.07, vec3(0.34, 0.88, 0.47), Mat::new(AMBER).glow(2.5));
        });
    });
}

fn clutter(k: &mut Kit) {
    // Racks humming under the screen.
    for (i, z) in [-3.35f32, -2.58, -1.81].into_iter().enumerate() {
        k.model("server_rack", vec3(-4.55, 0.0, z), 90.0, 0.54);
        for n in 0..5 { let on = (n * 7 + i * 3) % 4; k.cube_b(vec3(0.02, 0.035, 0.09), 0.005, vec3(-4.24, 0.35 + n as f32 * 0.26, z + 0.16 - (on as f32) * 0.07), Mat::new(if on == 0 { AMBER } else { SEA }).glow(4.0)); }
    }
    k.light(vec3(-3.7, 0.9, -2.5), SEA, 60_000.0, 3.0);
    // Something large and undisturbed, under a tarp.
    let t = k.group(vec3(-4.2, 0.0, 0.6));
    k.on(t, |k| {
        let cloth = Mat::new(VIOLET);
        k.taper(0.3, 0.72, 1.15, Vec3::Y * 0.58, cloth); k.ball(0.3, Vec3::Y * 1.15, cloth);
        for i in 0..9 { let a = TAU * i as f32 / 9.0; let e = k.taper(0.05, 0.17, 1.1, Vec3::ZERO, Mat::new(if i % 2 == 0 { 0x6B4F95 } else { 0x8767B4 })); k.pose(e, Transform::from_xyz(a.cos() * 0.47, 0.54, a.sin() * 0.47).with_rotation(Quat::from_rotation_arc(Vec3::Y, vec3(-a.cos() * 0.4, 1.0, -a.sin() * 0.4).normalize()))); }
        k.ring(0.52, 0.035, Vec3::Y * 0.62, Mat::new(0xD9C08A));
    });
    k.model("cardboard_box", vec3(-4.3, 0.0, -0.75), 80.0, 0.85);
    k.model("cardboard_box", vec3(-4.35, 0.78, -0.72), 100.0, 0.55);
    k.model("cardboard_box", vec3(-3.35, 0.0, -0.45), 55.0, 0.6);
    k.model("dead_plant", vec3(-1.95, 0.0, 4.5), 10.0, 0.85);
    k.model("fan", vec3(-3.0, 0.0, -2.6), 60.0, 0.9);
}
