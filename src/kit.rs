//! The diorama construction kit: chunky bevelled primitives, faces, lights and state bindings.
//! Room space: floor is 10 x 10 centred on the origin with its top at y = 0. +Y up, metres-ish.
//! The default camera looks from (+x, +y, +z). Walls: `BackX` at x = -5 (faces +x) and `BackZ` at z = -5 (faces +z), height 5.
use crate::{core::Session, face::{self, Face}, palette::hex, sim::{Era, Game, PropId}};
use bevy::{asset::RenderAssetUsages, mesh::{Indices, PrimitiveTopology}, prelude::*};
use std::{collections::HashMap, f32::consts::{PI, TAU}};

/// Surface look. `Mat::new(0x966A3E)` is matte; chain `.metal()`, `.satin()`, `.glow(x)`, `.alpha(x)`.
#[derive(Clone, Copy, Debug)]
pub struct Mat { pub color: u32, pub rough: f32, pub metallic: f32, pub glow: f32, pub alpha: f32 }
impl Mat {
    pub const fn new(color: u32) -> Self { Self { color, rough: 0.85, metallic: 0.0, glow: 0.0, alpha: 1.0 } }
    pub const fn satin(self) -> Self { Self { rough: 0.45, ..self } }
    pub const fn metal(self) -> Self { Self { rough: 0.35, metallic: 0.75, ..self } }
    /// Emissive strength; 1 = visibly lit, 4 = blooms.
    pub const fn glow(self, g: f32) -> Self { Self { glow: g, ..self } }
    pub const fn alpha(self, a: f32) -> Self { Self { alpha: a, ..self } }
    fn key(&self) -> [u32; 5] { [self.color, self.rough.to_bits(), self.metallic.to_bits(), self.glow.to_bits(), self.alpha.to_bits()] }
    pub fn standard(&self) -> StandardMaterial {
        StandardMaterial { base_color: hex(self.color).with_alpha(self.alpha), perceptual_roughness: self.rough, metallic: self.metallic, reflectance: 0.35, emissive: hex(self.color).to_linear() * self.glow,
            alpha_mode: if self.alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque }, ..default() }
    }
}
pub const BRASS: Mat = Mat::new(0xE3A535).metal();
pub const COPPER: Mat = Mat::new(0xC8703F).metal();
pub const IRON: Mat = Mat::new(0x4A4E54).metal();
pub const STEEL: Mat = Mat::new(0x9AA3A8).metal();
pub const OAK: Mat = Mat::new(0x966A3E);
pub const DARK_OAK: Mat = Mat::new(0x5E3E24);
pub const PLASTER: Mat = Mat::new(0xEEE093);
pub const BEIGE: Mat = Mat::new(0xCFC6AE).satin();
pub const RUBBER: Mat = Mat::new(0x23282C);
pub const PAPER: Mat = Mat::new(0xF3EAD3);

#[derive(Clone, Copy, PartialEq, Eq, Debug)] pub enum WallSide { BackX, BackZ, FrontX, FrontZ }
impl WallSide { /// Inward-facing normal.
    pub fn normal(self) -> Vec3 { match self { WallSide::BackX => Vec3::X, WallSide::BackZ => Vec3::Z, WallSide::FrontX => Vec3::NEG_X, WallSide::FrontZ => Vec3::NEG_Z } } }

#[derive(Component)] pub struct RoomRoot(pub Era);
/// Clicking this entity or any descendant interacts with `id`.
#[derive(Component, Clone, Copy, Debug)] pub struct PropTag { pub era: Era, pub id: PropId }
/// Visual mesh group. The board supplies separate square and piece hit targets.
#[derive(Component)] pub struct BoardPiece;
/// Wall slab that sinks to a dado rail while it faces the camera.
#[derive(Component)] pub struct WallSlab(pub WallSide);
/// Everything mounted on a wall; hidden while that wall is sunk.
#[derive(Component)] pub struct WallMount(pub WallSide);
/// Decoration: never catches the pointer.
type F<T> = Box<dyn Fn(&Game) -> T + Send + Sync>;
/// What a 0..1 (or any) value from the game does to a transform.
#[derive(Clone, Copy, Debug)] pub enum Anim { /// offset * value
    Move(Vec3), /// radians * value about the axis
    RotX(f32), RotY(f32), RotZ(f32), /// scale = lerp(1, given, value)
    Scale(Vec3) }
struct Binding { anim: Anim, f: F<f32>, cur: f32, speed: f32, fresh: bool }
#[derive(Component, Default)] pub struct Bindings { base: Option<Transform>, list: Vec<Binding> }
#[derive(Component)] pub struct ShowIf(F<bool>);
#[derive(Component)] pub struct Glow { color: u32, f: F<f32>, cur: f32, ready: bool }
#[derive(Component)] pub struct LiveFace { f: F<Face>, last: Option<Face>, px: (u32, u32), glow: f32 }
/// Continuous decorative motion (pendulums, gears, steam), independent of game state.
#[derive(Component)] pub enum Idle { /// radians/second about the local axis
    Spin(Vec3), /// amplitude radians, period seconds
    Swing(Vec3, f32), /// amplitude, period
    Bob(f32, f32) }
#[derive(Component)] struct IdleBase(Transform);

#[derive(Resource, Default)] pub struct KitCache { mats: HashMap<[u32; 5], Handle<StandardMaterial>>, meshes: HashMap<String, Handle<Mesh>> }

pub struct Kit<'a, 'w, 's> {
    pub commands: &'a mut Commands<'w, 's>, pub meshes: &'a mut Assets<Mesh>, pub mats: &'a mut Assets<StandardMaterial>, pub images: &'a mut Assets<Image>,
    pub assets: &'a AssetServer, pub cache: &'a mut KitCache, pub era: Era, /// new entities become children of this
    pub parent: Entity,
}
impl Kit<'_, '_, '_> {
    pub fn material(&mut self, m: Mat) -> Handle<StandardMaterial> { let mats = &mut self.mats; self.cache.mats.entry(m.key()).or_insert_with(|| mats.add(m.standard())).clone() }
    fn mesh(&mut self, key: String, make: impl FnOnce() -> Mesh) -> Handle<Mesh> { let meshes = &mut self.meshes; self.cache.meshes.entry(key).or_insert_with(|| meshes.add(make())).clone() }
    fn put(&mut self, mesh: Handle<Mesh>, m: Mat, t: Transform) -> Entity { let mat = self.material(m); let p = self.parent; self.commands.spawn((Mesh3d(mesh), MeshMaterial3d(mat), t, ChildOf(p))).id() }

    /// Empty pivot at `pos`; use with `on()` to build a compound prop.
    pub fn group(&mut self, pos: Vec3) -> Entity { let p = self.parent; self.commands.spawn((Transform::from_translation(pos), Visibility::default(), ChildOf(p))).id() }
    /// Pivot with rotation.
    pub fn group_t(&mut self, t: Transform) -> Entity { let p = self.parent; self.commands.spawn((t, Visibility::default(), ChildOf(p))).id() }
    /// Run `f` with `parent` as the parent: positions become local to it.
    pub fn on<R>(&mut self, parent: Entity, f: impl FnOnce(&mut Self) -> R) -> R { let old = std::mem::replace(&mut self.parent, parent); let r = f(self); self.parent = old; r }
    /// Things hung on a wall (still in ROOM coordinates). Hidden when that wall is cut away.
    pub fn on_wall<R>(&mut self, w: WallSide, f: impl FnOnce(&mut Self) -> R) -> R { let g = self.group(Vec3::ZERO); self.commands.entity(g).insert(WallMount(w)); self.on(g, f) }

    /// Bevelled box, `pos` = CENTRE.
    pub fn cube(&mut self, size: Vec3, pos: Vec3, m: Mat) -> Entity { let b = (size.min_element() * 0.18).min(0.06); self.cube_b(size, b, pos, m) }
    pub fn cube_b(&mut self, size: Vec3, bevel: f32, pos: Vec3, m: Mat) -> Entity { let h = self.mesh(format!("b{size:?}{bevel}"), || chamfer_box(size, bevel)); self.put(h, m, Transform::from_translation(pos)) }
    /// Vertical cylinder, centred.
    pub fn cyl(&mut self, r: f32, h: f32, pos: Vec3, m: Mat) -> Entity { let k = self.mesh(format!("c{r},{h}"), || Cylinder::new(r, h).mesh().resolution(24).build()); self.put(k, m, Transform::from_translation(pos)) }
    /// Tapered cylinder (lampshades, pots).
    pub fn taper(&mut self, r_top: f32, r_bottom: f32, h: f32, pos: Vec3, m: Mat) -> Entity { let k = self.mesh(format!("t{r_top},{r_bottom},{h}"), || ConicalFrustum { radius_top: r_top, radius_bottom: r_bottom, height: h }.mesh().resolution(24).build()); self.put(k, m, Transform::from_translation(pos)) }
    pub fn ball(&mut self, r: f32, pos: Vec3, m: Mat) -> Entity { let k = self.mesh(format!("s{r}"), || Sphere::new(r).mesh().uv(24, 16)); self.put(k, m, Transform::from_translation(pos)) }
    /// Ring lying flat (hole along Y).
    pub fn ring(&mut self, radius: f32, tube: f32, pos: Vec3, m: Mat) -> Entity { let k = self.mesh(format!("r{radius},{tube}"), || Torus { minor_radius: tube, major_radius: radius }.mesh().build()); self.put(k, m, Transform::from_translation(pos)) }
    /// Gear lying flat (axis along Y).
    pub fn gear(&mut self, r: f32, thick: f32, teeth: u32, pos: Vec3, m: Mat) -> Entity { let k = self.mesh(format!("g{r},{thick},{teeth}"), || gear_mesh(r, thick, teeth)); self.put(k, m, Transform::from_translation(pos)) }
    /// A tube through the points (pipes, cables).
    pub fn pipe(&mut self, r: f32, pts: &[Vec3], m: Mat) -> Entity {
        let g = self.group(Vec3::ZERO);
        self.on(g, |k| { for w in pts.windows(2) { let d = w[1] - w[0]; let c = k.cyl(r, d.length(), Vec3::ZERO, m); k.pose(c, Transform::from_translation((w[0] + w[1]) / 2.0).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)))); }
            for p in pts { k.ball(r * 1.25, *p, m); } });
        g
    }
    /// GLB from assets/models/<name>.glb (see docs/ARCHITECTURE.md for the list). `pos` = base centre, yaw in degrees (0 = front faces +z).
    pub fn model(&mut self, name: &str, pos: Vec3, yaw_deg: f32, scale: f32) -> Entity {
        let p = self.parent;
        let h = self.assets.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{name}.glb")));
        self.commands.spawn((WorldAssetRoot(h), Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw_deg.to_radians())).with_scale(Vec3::splat(scale)), Visibility::default(), ChildOf(p))).id()
    }
    /// Flat textured panel of `size` (w, h) centred at pos, facing `normal`. Fixed content.
    pub fn face(&mut self, size: Vec2, pos: Vec3, normal: Vec3, face: Face, glow: f32) -> Entity { self.live_face(size, pos, normal, glow, move |_| face.clone()) }
    /// Panel whose content follows the game. Re-rendered only when the returned Face changes.
    pub fn live_face(&mut self, size: Vec2, pos: Vec3, normal: Vec3, glow: f32, f: impl Fn(&Game) -> Face + Send + Sync + 'static) -> Entity {
        let k = self.mesh(format!("q{size:?}"), || Rectangle::from_size(size).mesh().build());
        let mat = self.mats.add(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.1, ..default() });
        let p = self.parent;
        let up = if normal.y.abs() > 0.9 { Vec3::NEG_Z } else { Vec3::Y };
        let s = 256.0 / size.min_element();
        let px = ((size.x * s).min(1024.0) as u32, (size.y * s).min(1024.0) as u32);
        // Rectangle faces +z, `looking_to` points -z along the direction, so look away from the normal.
        self.commands.spawn((Mesh3d(k), MeshMaterial3d(mat), Transform::from_translation(pos + normal * 0.004).looking_to(-normal, up), LiveFace { f: Box::new(f), last: None, px, glow }, ChildOf(p))).id()
    }
    pub fn light(&mut self, pos: Vec3, color: u32, lumens: f32, range: f32) -> Entity { let p = self.parent; self.commands.spawn((PointLight { color: hex(color), intensity: lumens, range, shadow_maps_enabled: false, ..default() }, Transform::from_translation(pos), ChildOf(p))).id() }

    /// Replace an entity's transform (rotation/scale tweaks after spawning).
    pub fn pose(&mut self, e: Entity, t: Transform) -> Entity { self.commands.entity(e).insert(t); e }
    /// Make an entity and its descendants the clickable prop `id`.
    pub fn prop(&mut self, e: Entity, id: PropId) -> Entity { let era = self.era; self.commands.entity(e).insert(PropTag { era, id }); e }
    /// Visible only while `f` is true.
    pub fn show(&mut self, e: Entity, f: impl Fn(&Game) -> bool + Send + Sync + 'static) -> Entity { self.commands.entity(e).insert(ShowIf(Box::new(f))); e }
    /// Smoothly drive the transform from a state value. Call repeatedly to stack several.
    pub fn anim(&mut self, e: Entity, anim: Anim, f: impl Fn(&Game) -> f32 + Send + Sync + 'static) -> Entity { let b = Binding { anim, f: Box::new(f), cur: 0.0, speed: 8.0, fresh: true }; self.commands.entity(e).entry::<Bindings>().or_default().and_modify(move |mut x| x.list.push(b)); e }
    /// Emissive colour scaled by a state value (0 = off, 1..5 = lit). Must be a mesh entity, not a group.
    pub fn glow(&mut self, e: Entity, color: u32, f: impl Fn(&Game) -> f32 + Send + Sync + 'static) -> Entity { self.commands.entity(e).insert(Glow { color, f: Box::new(f), cur: 0.0, ready: false }); e }
    pub fn idle(&mut self, e: Entity, i: Idle) -> Entity { self.commands.entity(e).insert(i); e }

    /// Floor slab, chunky plinth, two tall back walls and two low front rails.
    pub fn shell(&mut self, floor: Mat, wall: Mat, trim: Mat) {
        self.cube_b(vec3(10.6, 0.3, 10.6), 0.06, vec3(0.0, -0.15, 0.0), floor);
        self.cube_b(vec3(11.0, 0.5, 11.0), 0.12, vec3(0.0, -0.55, 0.0), trim);
        for (i, s) in [9.6f32, 7.4, 4.6, 2.0].into_iter().enumerate() { self.cube_b(vec3(s, 0.7, s), 0.15, vec3(0.0, -1.1 - i as f32 * 0.6, 0.0), trim); }
        for w in [WallSide::BackX, WallSide::BackZ, WallSide::FrontX, WallSide::FrontZ] {
            let n = w.normal();
            let long = if n.x != 0.0 { vec3(0.3, 5.0, 10.6) } else { vec3(10.6, 5.0, 0.3) };
            let g = self.group(-n * 5.15);
            self.commands.entity(g).insert(WallSlab(w));
            self.on(g, |k| k.cube_b(long, 0.05, vec3(0.0, 2.5, 0.0), wall));
            let rail = if n.x != 0.0 { vec3(0.42, 0.35, 10.72) } else { vec3(10.72, 0.35, 0.42) };
            self.cube_b(rail, 0.05, -n * 5.15 + Vec3::Y * 0.17, trim);
        }
    }
}

/// Box with chamfered edges (flat shaded): 6 faces, 12 edge strips, 8 corners.
pub fn chamfer_box(size: Vec3, bevel: f32) -> Mesh {
    let h = size / 2.0;
    let b = bevel.min(h.min_element() * 0.95);
    let (mut pos, mut nor, mut idx) = (vec![], vec![], vec![]);
    let mut poly = |pts: &[Vec3], out: Vec3| {
        let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize_or(out);
        let flip = n.dot(out) < 0.0;
        let n = if flip { -n } else { n };
        let s = pos.len() as u32;
        for p in pts { pos.push(p.to_array()); nor.push(n.to_array()); }
        for i in 1..pts.len() as u32 - 1 { if flip { idx.extend([s, s + i + 1, s + i]) } else { idx.extend([s, s + i, s + i + 1]) } }
    };
    let ax = [Vec3::X, Vec3::Y, Vec3::Z];
    // vertex on face `f` (sign sf) at corner signs
    let v = |f: usize, s: [f32; 3]| { let mut p = Vec3::ZERO; for a in 0..3 { p[a] = s[a] * if a == f { h[a] } else { h[a] - b }; } p };
    for f in 0..3 { let (u, w) = ((f + 1) % 3, (f + 2) % 3);
        for sf in [-1.0, 1.0] {
            let c = |a: f32, d: f32| { let mut s = [0.0; 3]; s[f] = sf; s[u] = a; s[w] = d; v(f, s) };
            poly(&[c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)], ax[f] * sf);
        }
        // edges parallel to axis f, between faces u and w
        for su in [-1.0, 1.0] { for sw in [-1.0, 1.0] {
            let c = |face: usize, d: f32| { let mut s = [0.0; 3]; s[f] = d; s[u] = su; s[w] = sw; v(face, s) };
            poly(&[c(u, -1.0), c(u, 1.0), c(w, 1.0), c(w, -1.0)], ax[u] * su + ax[w] * sw);
        } }
    }
    for sx in [-1.0, 1.0] { for sy in [-1.0, 1.0] { for sz in [-1.0, 1.0] { let s = [sx, sy, sz]; poly(&[v(0, s), v(1, s), v(2, s)], Vec3::from_array(s)); } } }
    let uv: Vec<[f32; 2]> = pos.iter().map(|p: &[f32; 3]| [p[0] + p[2], p[1] + p[2]]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(idx))
}
/// Flat-shaded spur gear, axis Y.
pub fn gear_mesh(r: f32, thick: f32, teeth: u32) -> Mesh {
    let inner = r * 0.82;
    let mut rim = vec![];
    for i in 0..teeth { for (f, rad) in [(0.0, inner), (0.22, inner), (0.32, r), (0.68, r), (0.78, inner)] { let a = TAU * (i as f32 + f) / teeth as f32; rim.push(vec2(a.cos() * rad, a.sin() * rad)); } }
    let (mut pos, mut nor, mut idx): (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) = (vec![], vec![], vec![]);
    let y = thick / 2.0;
    for (sy, n) in [(y, 1.0), (-y, -1.0)] {
        let c = pos.len() as u32; pos.push([0.0, sy, 0.0]); nor.push([0.0, n, 0.0]);
        for p in &rim { pos.push([p.x, sy, p.y]); nor.push([0.0, n, 0.0]); }
        for i in 0..rim.len() as u32 { let (a, b) = (c + 1 + i, c + 1 + (i + 1) % rim.len() as u32); if n > 0.0 { idx.extend([c, b, a]) } else { idx.extend([c, a, b]) } }
    }
    for i in 0..rim.len() { let (a, b) = (rim[i], rim[(i + 1) % rim.len()]); let d = b - a; let n = vec2(d.y, -d.x).normalize_or(Vec2::X); let s = pos.len() as u32;
        for (p, sy) in [(a, y), (b, y), (b, -y), (a, -y)] { pos.push([p.x, sy, p.y]); nor.push([n.x, 0.0, n.y]); }
        idx.extend([s, s + 1, s + 2, s, s + 2, s + 3]); }
    let uv: Vec<[f32; 2]> = pos.iter().map(|p| [p[0], p[2]]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos).with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv).with_inserted_indices(Indices::U32(idx))
}

pub fn plugin(app: &mut App) { app.init_resource::<KitCache>().add_systems(Update, (bind_transforms, bind_show, bind_glow, bind_faces, idle).in_set(crate::core::Flow::React)); }
fn bind_transforms(time: Res<Time>, s: Res<Session>, mut q: Query<(&mut Transform, &mut Bindings)>) {
    for (mut t, mut b) in &mut q {
        let base = *b.base.get_or_insert(*t);
        let mut out = base; let mut moved = false;
        for x in &mut b.list {
            let goal = (x.f)(&s.game);
            let prev = x.cur;
            if x.fresh { x.cur = goal; x.fresh = false; moved = true; } else { x.cur += (goal - x.cur) * (1.0 - (-x.speed * time.delta_secs()).exp()); if (x.cur - goal).abs() < 1e-4 { x.cur = goal; } }
            moved |= x.cur != prev;
            match x.anim { Anim::Move(v) => out.translation += v * x.cur, Anim::RotX(a) => out.rotation *= Quat::from_rotation_x(a * x.cur), Anim::RotY(a) => out.rotation *= Quat::from_rotation_y(a * x.cur), Anim::RotZ(a) => out.rotation *= Quat::from_rotation_z(a * x.cur), Anim::Scale(v) => out.scale *= Vec3::ONE.lerp(v, x.cur) }
        }
        if moved { *t = out; }
    }
}
fn bind_show(s: Res<Session>, mut q: Query<(&ShowIf, &mut Visibility)>) { for (f, mut v) in &mut q { v.set_if_neq(if (f.0)(&s.game) { Visibility::Inherited } else { Visibility::Hidden }); } }
fn bind_glow(time: Res<Time>, s: Res<Session>, mut mats: ResMut<Assets<StandardMaterial>>, mut q: Query<(&mut Glow, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (mut g, mut m) in &mut q {
        if !g.ready { let Some(c) = mats.get(&m.0).cloned() else { continue }; m.0 = mats.add(c); g.ready = true; g.cur = -1.0; }
        let goal = (g.f)(&s.game);
        if (g.cur - goal).abs() < 1e-3 { continue; }
        g.cur = if g.cur < 0.0 { goal } else { let c = g.cur + (goal - g.cur) * (1.0 - (-10.0 * time.delta_secs()).exp()); if (c - goal).abs() < 2e-3 { goal } else { c } };
        let e = hex(g.color).to_linear() * g.cur;
        if let Some(mut x) = mats.get_mut(&m.0) { x.emissive = e; }
    }
}
fn bind_faces(s: Res<Session>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, mut q: Query<(&mut LiveFace, &MeshMaterial3d<StandardMaterial>)>) {
    for (mut l, m) in &mut q {
        let face = (l.f)(&s.game);
        if l.last.as_ref() == Some(&face) { continue; }
        let tex = images.add(face::render(&face, l.px.0, l.px.1));
        if let Some(mut x) = mats.get_mut(&m.0) {
            x.base_color_texture = Some(tex.clone());
            x.alpha_mode = if face.bg.is_none() { AlphaMode::Blend } else { AlphaMode::Opaque };
            if l.glow > 0.0 { x.emissive_texture = Some(tex); x.emissive = LinearRgba::WHITE * l.glow; }
        }
        l.last = Some(face);
    }
}
fn idle(time: Res<Time>, settings: Res<crate::settings::Settings>, mut commands: Commands, mut q: Query<(Entity, &Idle, &mut Transform, Option<&IdleBase>)>) {
    let t = time.elapsed_secs() * if settings.reduce_motion { 0.35 } else { 1.0 };
    for (e, i, mut tr, base) in &mut q {
        let Some(b) = base else { commands.entity(e).insert(IdleBase(*tr)); continue };
        *tr = b.0;
        match i { Idle::Spin(v) => tr.rotation *= Quat::from_scaled_axis(*v * t), Idle::Swing(v, p) => tr.rotation *= Quat::from_scaled_axis(*v * (t * TAU / p).sin()), Idle::Bob(a, p) => tr.translation.y += a * (t * 2.0 * PI / p).sin() }
    }
}
