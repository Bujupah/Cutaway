//! Flat graphics on 3D surfaces and in UI: text and glyphs rasterised to textures. (Owner: face agent.)
use crate::sim::Glyph;
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use std::{collections::HashMap, sync::OnceLock};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Cell { Text(String), /// glyph + clockwise rotation in degrees
    Glyph(Glyph, i32) }
/// Rows of cells, centred, auto-fitted to the surface. Colours are 0xRRGGBB. `bg: None` = transparent.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Face { pub rows: Vec<Vec<Cell>>, pub fg: u32, pub bg: Option<u32> }
impl Face {
    pub fn text(s: impl Into<String>, fg: u32, bg: Option<u32>) -> Self { Self { rows: s.into().lines().map(|l| vec![Cell::Text(l.into())]).collect(), fg, bg } }
    pub fn glyph(g: Glyph, fg: u32, bg: Option<u32>) -> Self { Self { rows: vec![vec![Cell::Glyph(g, 0)]], fg, bg } }
    pub fn glyphs(gs: &[Glyph], fg: u32, bg: Option<u32>) -> Self { Self { rows: vec![gs.iter().map(|g| Cell::Glyph(*g, 0)).collect()], fg, bg } }
    pub fn blank(bg: Option<u32>) -> Self { Self { rows: vec![], fg: 0, bg } }
}
/// White-on-transparent icon textures for UI (tint with ImageNode.color).
#[derive(Resource, Default)] pub struct GlyphIcons(pub HashMap<Glyph, Handle<Image>>, pub Tools);

/// Menu art stays separate from the puzzle glyphs sent over the wire.
#[derive(Default)]
pub struct Tools {
    pub profile: Handle<Image>,
    pub power: Handle<Image>,
    pub replies: Handle<Image>,
    pub music: Handle<Image>,
    pub voice: Handle<Image>,
    pub lock: Handle<Image>,
    pub people: Handle<Image>,
    pub back: Handle<Image>,
    pub copy: Handle<Image>,
    pub shift: Handle<Image>,
    pub erase: Handle<Image>,
    pub hide: Handle<Image>,
}
impl GlyphIcons { pub fn get(&self, g: Glyph) -> Handle<Image> { self.0.get(&g).cloned().unwrap_or_default() } }

pub fn plugin(app: &mut App) { app.init_resource::<GlyphIcons>().add_systems(PreStartup, make_icons); }
fn make_icons(mut icons: ResMut<GlyphIcons>, mut images: ResMut<Assets<Image>>) {
    let mut render_tool = |art: &Art| {
        let mut cv = Canvas { w: 96, h: 96, a: vec![0.; 96 * 96] };
        cv.draw(art, Vec2::splat(48.), 45., 0, 0.);
        let pixels = cv.a.into_iter().flat_map(|a| [255, 255, 255, (255. * a) as u8]).collect();
        images.add(Image::new(Extent3d { width: 96, height: 96, depth_or_array_layers: 1 },
            TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))
    };
    icons.1.profile = render_tool(Art::new().ring(0., 0.39, 0.36, 0.105)
        .curve(0.105, "-.78,-.81 -.67,-.51 0,-.19 .67,-.51 .78,-.81"));
    icons.1.power = render_tool(Art::new().ring(0., -0.07, 0.74, 0.11)
        .cut().poly("0,0 -.65,1 .65,1").add().pen(0.12, "0,.89 0,.01"));
    icons.1.replies = render_tool(Art::new().pen(0.095, "-.89,.65,.2 .89,.65,.2 .89,-.5,.2 -.1,-.5 -.55,-.86 -.55,-.5 -.89,-.5,.2 z")
        .pen(0.115, "-.43,.08 -.41,.08;0,.08 .02,.08;.41,.08 .43,.08"));
    icons.1.music = render_tool(Art::new().pen(0.11, "-.29,-.52 -.29,.52 .74,.78 .74,-.33")
        .pen(0.24, "-.55,-.55 -.44,-.55;.48,-.37 .59,-.37"));
    icons.1.voice = render_tool(Art::new().pen(0.29, "0,.59 0,.13")
        .curve(0.105, "-.62,.1 -.48,-.28 0,-.5 .48,-.28 .62,.1")
        .pen(0.1, "0,-.5 0,-.87;-.31,-.87 .31,-.87"));
    icons.1.lock = render_tool(Art::new().place(0., 0., 180., 1.).curve(0.12, "-.4,0 -.42,-.42 0,-.8 .42,-.42 .4,0")
        .poly("-.68,-.12,.16 .68,-.12,.16 .68,.85,.2 -.68,.85,.2").cut().disc(0., 0.27, 0.14).pen(0.075, "0,.3 0,.56"));
    icons.1.people = render_tool(Art::new().place(0., 0., 180., 1.).disc(-0.36, -0.36, 0.31).disc(0.45, -0.27, 0.25)
        .poly("-.95,.72 -.9,.3,.3 -.6,.08,.2 -.12,.08,.2 .18,.3,.3 .23,.72").poly(".42,.72 .38,.28 .3,.1 .62,.1,.2 .92,.34,.25 .97,.72"));
    icons.1.back = render_tool(Art::new().pen(0.13, ".78,0 -.76,0;-.12,-.66 -.78,0 -.12,.66"));
    icons.1.copy = render_tool(Art::new().pen(0.1, "-.3,-.3,.15 .8,-.3,.15 .8,.8,.15 -.3,.8,.15 z;-.56,.3 -.8,.3,.15 -.8,-.8,.15 .3,-.8,.15 .3,-.56"));
    icons.1.shift = render_tool(Art::new().place(0., 0., 180., 1.).pen(0.1, "0,-.8 .82,.06 .38,.06 .38,.72 -.38,.72 -.38,.06 -.82,.06 z"));
    icons.1.erase = render_tool(Art::new().pen(0.1, "-.92,0 -.36,-.58 .9,-.58,.1 .9,.58,.1 -.36,.58 z;-.02,-.22 .42,.22;.42,-.22 -.02,.22"));
    icons.1.hide = render_tool(Art::new().place(0., 0., 180., 1.).pen(0.1, "-.85,-.75,.12 .85,-.75,.12 .85,.2,.12 -.85,.2,.12 z;-.4,-.28 .4,-.28;-.3,.55 0,.85 .3,.55"));
    for g in Glyph::ALL { icons.0.insert(g, images.add(render(&Face::glyph(g, 0xFFFFFF, None), 128, 128))); }
}
/// Rasterise a face into an sRGB RGBA image of w x h pixels.
pub fn render(face: &Face, w: u32, h: u32) -> Image {
    let (w, h) = (w.max(1), h.max(1));
    Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, pixels(face, w, h), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

// ---- Layout. One unit = cap height of the lettering. ----
const PEN: f32 = 0.076; // half stroke width of the lettering
const TRACK: f32 = 0.27; // space between letter centre lines
const GLYPH: f32 = 0.78; // half size of a glyph cell
const CELL_GAP: f32 = 0.34;
const ROW_GAP: f32 = 0.42;

fn text_width(s: &str) -> f32 { let n = s.chars().count(); if n == 0 { 0.0 } else { s.chars().map(|c| letter(c).1).sum::<f32>() + (n - 1) as f32 * TRACK + 2.0 * PEN } }

fn pixels(face: &Face, w: u32, h: u32) -> Vec<u8> {
    let rgb = |c: u32| [(c >> 16) as u8 as f32, (c >> 8) as u8 as f32, c as u8 as f32];
    let mut cov = Canvas { w: w as i32, h: h as i32, a: vec![0.0; (w * h) as usize] };
    let scale = layout(face, &mut cov);
    let fg = rgb(face.fg);
    let mut out = Vec::with_capacity(cov.a.len() * 4);
    let Some(bg) = face.bg else {
        for a in &cov.a { out.extend([fg[0] as u8, fg[1] as u8, fg[2] as u8, (a * 255.0 + 0.5) as u8]); }
        return out;
    };
    let bg = rgb(bg);
    // Big lettering gets a hairline bevel, as if cut into the plate: shaded upper-left lip, lit lower-right lip.
    let o = if scale < 36.0 { 0 } else { (scale * 0.018).round().clamp(1.0, 4.0) as i32 };
    for y in 0..cov.h {
        for x in 0..cov.w {
            let a = cov.a[(y * cov.w + x) as usize];
            let b = if o == 0 { a } else if x < o || y < o { 0.0 } else { cov.a[((y - o) * cov.w + x - o) as usize] };
            let (lit, shade) = ((b - a).max(0.0) * 0.16, (a - b).max(0.0) * 0.22);
            for i in 0..3 {
                let v = bg[i] + (fg[i] - bg[i]) * a;
                out.push((v + (255.0 - v) * lit - v * shade + 0.5) as u8);
            }
            out.push(255);
        }
    }
    out
}

/// Draws every cell into the coverage canvas; returns pixels per unit.
fn layout(face: &Face, cv: &mut Canvas) -> f32 {
    struct Row { w: f32, up: f32, down: f32 }
    let rows: Vec<Row> = face.rows.iter().map(|r| {
        let mut m = Row { w: 0.0, up: 0.5 + PEN, down: 0.5 + PEN };
        for (i, c) in r.iter().enumerate() {
            if i > 0 { m.w += CELL_GAP; }
            match c {
                Cell::Text(s) => { m.w += text_width(s); if s.contains(['g', 'j', 'p', 'q', 'y', 'Q', ',', ';', '$', '@', '(', ')', '[', ']', '_']) { m.down = m.down.max(0.78 + PEN); } }
                Cell::Glyph(..) => { m.w += 2.0 * GLYPH; m.up = m.up.max(GLYPH); m.down = m.down.max(GLYPH); }
            }
        }
        m
    }).collect();
    let tw = rows.iter().fold(0.0f32, |a, r| a.max(r.w));
    let th = rows.iter().map(|r| r.up + r.down).sum::<f32>() + rows.len().saturating_sub(1) as f32 * ROW_GAP;
    if tw <= 0.0 { return 0.0; }
    let (w, h) = (cv.w as f32, cv.h as f32);
    let m = w.min(h) * 0.07;
    let k = ((w - 2.0 * m) / tw).min((h - 2.0 * m) / th);
    let mut y = (h - th * k) / 2.0;
    for (r, m) in face.rows.iter().zip(&rows) {
        let mid = y + m.up * k;
        let mut x = (w - m.w * k) / 2.0;
        for c in r {
            match c {
                Cell::Text(s) => {
                    let mut pen = x + PEN * k;
                    for ch in s.chars() {
                        let (art, adv) = letter(ch);
                        // Hairlines never get thinner than about a pixel, so tiny labels stay readable.
                        cv.draw(art, vec2(pen, mid + 0.5 * k), k, 0, (0.5 / k - PEN).max(0.0));
                        pen += (adv + TRACK) * k;
                    }
                    x += text_width(s) * k;
                }
                Cell::Glyph(g, rot) => { cv.draw(glyph_art(*g), vec2(x + GLYPH * k, mid), GLYPH * k, *rot, 0.0); x += 2.0 * GLYPH * k; }
            }
            x += CELL_GAP * k;
        }
        y += (m.up + m.down + ROW_GAP) * k;
    }
    k
}

// ---- Rasteriser: exact signed distances, quadtree descent so only edges cost anything. ----
struct Canvas { w: i32, h: i32, a: Vec<f32> }
impl Canvas {
    /// `at` = pixel position of the art's origin, `k` = pixels per art unit, `rot` clockwise degrees.
    fn draw(&mut self, art: &Art, at: Vec2, k: f32, rot: i32, fat: f32) {
        if art.ops.is_empty() || !(k > 0.0) { return; }
        let (s, c) = ((rot.rem_euclid(360)) as f32).to_radians().sin_cos();
        let mut lo = Vec2::MAX; let mut hi = Vec2::MIN;
        for p in [art.lo, art.hi, vec2(art.lo.x, art.hi.y), vec2(art.hi.x, art.lo.y)] {
            let q = at + vec2(c * p.x + s * p.y, s * p.x - c * p.y) * k;
            lo = lo.min(q); hi = hi.max(q);
        }
        let pad = 1.5 + fat * k;
        let (x0, y0) = (((lo.x - pad) as i32).max(0), ((lo.y - pad) as i32).max(0));
        let (x1, y1) = (((hi.x + pad) as i32 + 1).min(self.w), ((hi.y + pad) as i32 + 1).min(self.h));
        let dist = |x: f32, y: f32| { let q = (vec2(x, y) - at) / k; (art.dist(vec2(c * q.x + s * q.y, s * q.x - c * q.y)) - fat) * k };
        for y in (y0..y1).step_by(16) { for x in (x0..x1).step_by(16) { self.tile(x, y, 16, x1, y1, &dist); } }
    }
    fn tile(&mut self, x: i32, y: i32, n: i32, x1: i32, y1: i32, dist: &impl Fn(f32, f32) -> f32) {
        if x >= x1 || y >= y1 { return; }
        let half = n as f32 / 2.0;
        let d = dist(x as f32 + half, y as f32 + half);
        if n > 1 && d.abs() < half * 1.4143 + 0.5 {
            if n == 4 { for i in 0..16 { self.tile(x + i % 4, y + i / 4, 1, x1, y1, dist); } return; }
            let m = n / 2;
            for (dx, dy) in [(0, 0), (m, 0), (0, m), (m, m)] { self.tile(x + dx, y + dy, m, x1, y1, dist); }
            return;
        }
        let a = (0.5 - d).clamp(0.0, 1.0);
        if a <= 0.0 { return; }
        for yy in y..(y + n).min(y1) { for v in &mut self.a[(yy * self.w + x) as usize..(yy * self.w + (x + n).min(x1)) as usize] { *v = v.max(a); } }
    }
}

// ---- Vector art: an ordered list of "add" and "cut" shapes. x right, y up. ----
#[derive(Clone, Copy)]
enum Seg { Line(Vec2, Vec2), /// centre, radius, mid direction, cos(half sweep), ends
    Arc(Vec2, f32, Vec2, f32, Vec2, Vec2) }
enum Shape { Disc(Vec2, f32), Stroke(Vec<Seg>, f32), Poly(Vec<Vec2>) }
fn seg_dist2(p: Vec2, a: Vec2, b: Vec2) -> f32 { let (e, q) = (b - a, p - a); let l = e.length_squared(); let t = if l > 0.0 { (q.dot(e) / l).clamp(0.0, 1.0) } else { 0.0 }; (q - e * t).length_squared() }
impl Shape {
    fn dist(&self, p: Vec2) -> f32 {
        match self {
            Shape::Disc(c, r) => (p - *c).length() - r,
            Shape::Stroke(segs, hw) => segs.iter().map(|s| match *s {
                Seg::Line(a, b) => seg_dist2(p, a, b),
                Seg::Arc(c, r, mid, cos, a, b) => { let q = p - c; let l = q.length(); if q.dot(mid) >= l * cos { (l - r) * (l - r) } else { (p - a).length_squared().min((p - b).length_squared()) } }
            }).fold(f32::MAX, f32::min).sqrt() - hw,
            Shape::Poly(v) => {
                let (mut d, mut inside, mut a) = (f32::MAX, false, v[v.len() - 1]);
                for &b in v {
                    d = d.min(seg_dist2(p, a, b));
                    if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { inside = !inside; }
                    a = b;
                }
                if inside { -d.sqrt() } else { d.sqrt() }
            }
        }
    }
}

/// A path node: position, fillet radius (straight paths), sharp corner flag (curves).
#[derive(Clone, Copy)]
struct Node { p: Vec2, r: f32, sharp: bool }
/// "x,y x,y,radius x,y!"
fn nodes(s: &str) -> Vec<Node> {
    s.split_whitespace().map(|t| {
        let sharp = t.ends_with('!');
        let mut n = t.trim_end_matches('!').split(',').map(|v| v.parse::<f32>().unwrap_or(0.0));
        let mut f = || n.next().unwrap_or(0.0);
        Node { p: vec2(f(), f()), r: f(), sharp }
    }).collect()
}
/// Mirror a right-hand outline (top to bottom) into a closed symmetric one.
fn mirrored(mut v: Vec<Node>) -> Vec<Node> { let back: Vec<_> = v.iter().rev().filter(|n| n.p.x.abs() > 1e-4).map(|n| Node { p: vec2(-n.p.x, n.p.y), ..*n }).collect(); v.extend(back); v }

/// Straight path with rounded corners -> lines and arcs.
fn fillet(v: &[Node], closed: bool) -> Vec<Seg> {
    let n = v.len();
    let mut out = vec![];
    let mut cur = v[0].p;
    let mut first = None;
    for i in 0..n {
        let b = v[i];
        let (prev, next) = (v[(i + n - 1) % n], v[(i + 1) % n]);
        let end = !closed && (i == 0 || i == n - 1);
        let (u, w) = (prev.p - b.p, next.p - b.p);
        let (lu, lw) = (u.length(), w.length());
        let (mut s, mut e, mut arc) = (b.p, b.p, None);
        if !end && b.r > 0.0 && lu > 1e-5 && lw > 1e-5 {
            let (u, w) = (u / lu, w / lw);
            let half = (u.dot(w).clamp(-1.0, 1.0).acos()) / 2.0;
            if half < 1.55 && half > 0.02 {
                let t = (b.r / half.tan()).min(lu * b.r / (b.r + prev.r)).min(lw * b.r / (b.r + next.r));
                let r = t * half.tan();
                let mid = (u + w).normalize();
                (s, e) = (b.p + u * t, b.p + w * t);
                // The arc spans pi - 2*half around the direction pointing back at the corner.
                arc = Some(Seg::Arc(b.p + mid * (r / half.sin()), r, -mid, half.sin(), s, e));
            }
        }
        if first.is_none() { first = Some(s); } else { out.push(Seg::Line(cur, s)); }
        out.extend(arc);
        cur = e;
    }
    if closed { out.push(Seg::Line(cur, first.unwrap_or(cur))); }
    out
}
fn flatten(segs: &[Seg]) -> Vec<Vec2> {
    let mut v = vec![];
    for s in segs {
        match *s {
            Seg::Line(a, b) => v.extend([a, b]),
            Seg::Arc(c, r, _, cos, a, b) => {
                let sweep = 2.0 * cos.clamp(-1.0, 1.0).acos();
                let n = (sweep / 0.14).ceil().max(1.0) as i32;
                let (a0, ccw) = ((a - c).to_angle(), if (a - c).perp_dot(b - c) >= 0.0 { 1.0 } else { -1.0 });
                v.extend((1..=n).map(|i| c + Vec2::from_angle(a0 + ccw * sweep * i as f32 / n as f32) * r));
            }
        }
    }
    v.dedup_by(|a, b| a.distance_squared(*b) < 1e-9);
    v
}
/// Smooth curve through the nodes (Catmull-Rom), with optional sharp corners.
fn smooth(v: &[Node], closed: bool) -> Vec<Vec2> {
    let n = v.len();
    let mut out = vec![v[0].p];
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (v[i], v[(i + 1) % n]);
        let chord = b.p - a.p;
        let ta = if a.sharp || (!closed && i == 0) { chord } else { (b.p - v[(i + n - 1) % n].p) / 2.0 };
        let tb = if b.sharp || (!closed && i == n - 2) { chord } else { (v[(i + 2) % n].p - a.p) / 2.0 };
        let steps = ((chord.length() * 18.0) as i32).clamp(3, 12);
        out.extend((1..=steps).map(|s| {
            let t = s as f32 / steps as f32; let (t2, t3) = (t * t, t * t * t);
            a.p * (2.0 * t3 - 3.0 * t2 + 1.0) + ta * (t3 - 2.0 * t2 + t) + b.p * (3.0 * t2 - 2.0 * t3) + tb * (t3 - t2)
        }));
    }
    if closed { out.pop(); }
    out
}

struct Op { cut: bool, lo: Vec2, hi: Vec2, shape: Shape }
struct Art { ops: Vec<Op>, lo: Vec2, hi: Vec2, /// builder state: next shapes are cut out / placed by this transform
    cutting: bool, at: Vec2, rot: Vec2, k: f32 }
impl Art {
    fn new() -> Self { Art { ops: vec![], lo: Vec2::MAX, hi: Vec2::MIN, cutting: false, at: Vec2::ZERO, rot: Vec2::X, k: 1.0 } }
    fn dist(&self, p: Vec2) -> f32 { self.ops.iter().fold(f32::MAX, |d, o| {
        // Distance to the bounding box tells whether this shape can matter here at all.
        let near = (o.lo - p).max(p - o.hi).max(Vec2::ZERO).length();
        if o.cut { if near > 0.0 && -near <= d { d } else { d.max(-o.shape.dist(p)) } } else if near >= d.max(0.0) && near > 0.0 { d } else { d.min(o.shape.dist(p)) }
    }) }
    fn add(&mut self) -> &mut Self { self.cutting = false; self }
    fn cut(&mut self) -> &mut Self { self.cutting = true; self }
    /// Place the following shapes: offset, counter-clockwise degrees, scale.
    fn place(&mut self, x: f32, y: f32, deg: f32, k: f32) -> &mut Self { self.at = vec2(x, y); self.rot = Vec2::from_angle(deg.to_radians()); self.k = k; self }
    fn t(&self, p: Vec2) -> Vec2 { self.at + self.rot.rotate(p) * self.k }
    fn tn(&self, v: Vec<Node>) -> Vec<Node> { v.into_iter().map(|n| Node { p: self.t(n.p), r: n.r * self.k, sharp: n.sharp }).collect() }
    fn push(&mut self, s: Shape) -> &mut Self {
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        let mut grow = |p: Vec2, r: f32| { lo = lo.min(p - r); hi = hi.max(p + r); };
        match &s {
            Shape::Disc(c, r) => grow(*c, *r),
            Shape::Poly(v) => v.iter().for_each(|p| grow(*p, 0.0)),
            Shape::Stroke(v, w) => for s in v { match *s { Seg::Line(a, b) => { grow(a, *w); grow(b, *w); } Seg::Arc(c, r, ..) => grow(c, r + w) } },
        }
        if !self.cutting { self.lo = self.lo.min(lo); self.hi = self.hi.max(hi); }
        self.ops.push(Op { cut: self.cutting, lo, hi, shape: s });
        self
    }
    fn disc(&mut self, x: f32, y: f32, r: f32) -> &mut Self { let c = self.t(vec2(x, y)); self.push(Shape::Disc(c, r * self.k)) }
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32) -> &mut Self { let v = (0..56).map(|i| self.t(vec2(x, y) + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 56.0) * vec2(rx, ry))).collect(); self.push(Shape::Poly(v)) }
    fn ring(&mut self, x: f32, y: f32, r: f32, hw: f32) -> &mut Self { let c = self.t(vec2(x, y)); let r = r * self.k; let e = c - Vec2::X * r; self.push(Shape::Stroke(vec![Seg::Arc(c, r, Vec2::X, -1.01, e, e)], hw * self.k)) }
    /// Filled polygon with fillets.
    fn poly(&mut self, s: &str) -> &mut Self { let v = flatten(&fillet(&self.tn(nodes(s)), true)); self.push(Shape::Poly(v)) }
    fn sym(&mut self, s: &str) -> &mut Self { let v = flatten(&fillet(&self.tn(mirrored(nodes(s))), true)); self.push(Shape::Poly(v)) }
    /// Filled smooth outline.
    fn blob(&mut self, s: &str) -> &mut Self { let v = smooth(&self.tn(nodes(s)), true); self.push(Shape::Poly(v)) }
    fn symblob(&mut self, s: &str) -> &mut Self { let v = smooth(&self.tn(mirrored(nodes(s))), true); self.push(Shape::Poly(v)) }
    /// Pen strokes with fillets: paths separated by ';', a trailing 'z' closes the path.
    fn pen(&mut self, hw: f32, s: &str) -> &mut Self {
        let mut segs = vec![];
        for p in s.split(';') { let p = p.trim(); let c = p.ends_with('z'); segs.extend(fillet(&self.tn(nodes(p.trim_end_matches('z'))), c)); }
        self.push(Shape::Stroke(segs, hw * self.k))
    }
    /// Smooth pen stroke.
    fn curve(&mut self, hw: f32, s: &str) -> &mut Self { let v = smooth(&self.tn(nodes(s)), false); self.line(hw, v) }
    fn line(&mut self, hw: f32, v: Vec<Vec2>) -> &mut Self { let segs = v.windows(2).map(|w| Seg::Line(w[0], w[1])).collect(); self.push(Shape::Stroke(segs, hw * self.k)) }
    /// Closed outline from polar points (degrees counter-clockwise from the right, radius).
    fn polar(&mut self, pts: impl Iterator<Item = (f32, f32)>) -> &mut Self { let v = pts.map(|(a, r)| self.t(Vec2::from_angle(a.to_radians()) * r)).collect(); self.push(Shape::Poly(v)) }
}

fn glyph_art(g: Glyph) -> &'static Art {
    static ART: OnceLock<HashMap<Glyph, Art>> = OnceLock::new();
    &ART.get_or_init(|| Glyph::ALL.into_iter().map(|g| (g, draw_glyph(g))).collect())[&g]
}

/// The icon set, drawn in a box from -1 to 1.
fn draw_glyph(g: Glyph) -> Art {
    let mut art = Art::new();
    let a = &mut art;
    const CHESS_BASE: &str = ".66,-.95,.06 .66,-.74,.1 .5,-.66,.05 .46,-.52,.05 -.46,-.52,.05 -.5,-.66,.05 -.66,-.74,.1 -.66,-.95,.06";
    match g {
        Glyph::Circle => { a.ring(0., 0., 0.74, 0.17); }
        Glyph::Triangle => { a.pen(0.16, "0,.72 .8,-.66 -.8,-.66 z"); }
        Glyph::Square => { a.pen(0.17, "-.69,-.69 -.69,.69 .69,.69 .69,-.69 z"); }
        Glyph::Spiral => { let v = (0..=84).map(|i| { let t = i as f32 / 84.0; Vec2::from_angle(0.6 - t * 15.2) * (0.02 + 0.84 * t) }).collect(); a.line(0.105, v); }
        Glyph::Wave => { for y in [0.5, 0.0, -0.5] { let v = (0..=40).map(|i| { let x = i as f32 / 20.0 - 1.0; vec2(x * 0.86, y + 0.17 * (x * 6.283).sin()) }).collect(); a.line(0.115, v); } }
        Glyph::Star => { a.polar((0..10).map(|i| (90.0 + 36.0 * i as f32, if i % 2 == 0 { 0.98 } else { 0.42 }))); }
        Glyph::Diamond => { a.poly("0,.98 .66,0 0,-.98 -.66,0").cut().pen(0.05, "0,.6 .4,0 0,-.6 -.4,0 z"); }
        Glyph::Cross => { a.pen(0.21, "-.66,.66 .66,-.66;-.66,-.66 .66,.66"); }
        Glyph::Bird => {
            a.poly("-.3,.02 -.98,.34,.05 -.98,.08,.05 -.42,-.32").blob(".34,.72 .6,.6 .7,.34 .64,-.1 .36,-.46 -.06,-.54 -.44,-.3 -.5,.0 -.22,.22 .06,.52");
            a.poly(".6,.54 .99,.32 .64,.16").pen(0.055, ".02,-.5 -.06,-.88 .16,-.88;.3,-.46 .24,-.88 .46,-.88");
            a.cut().disc(0.42, 0.42, 0.085).curve(0.045, "-.34,.02 -.2,-.24 .1,-.24 .26,.04");
        }
        Glyph::Goose => {
            a.blob("-.42,.98 -.2,.86 -.19,.6 -.28,.3 -.2,.06 .08,.0 .46,.08 .99,.36! .9,-.14 .54,-.5 .02,-.6 -.42,-.46 -.6,-.12 -.52,.3 -.46,.56 -.6,.7 -.6,.88");
            a.poly("-.54,.9 -.99,.66,.05 -.96,.56,.04 -.5,.6").pen(0.06, ".06,-.5 .06,-.9 -.16,-.9;.4,-.5 .4,-.9 .18,-.9");
            a.cut().disc(-0.41, 0.8, 0.065).curve(0.045, "-.12,-.16 .08,-.36 .42,-.32 .72,.02");
        }
        Glyph::Cog => { a.polar((0..32).map(|i| { let t = (i / 4) as f32 * 45.0 + 22.5; [(t - 15.0, 0.68), (t - 10.5, 0.98), (t + 10.5, 0.98), (t + 15.0, 0.68)][i % 4] })).cut().disc(0., 0., 0.32); }
        Glyph::Gear => {
            a.polar((0..24).map(|i| { let t = (i / 2) as f32 * 30.0; if i % 2 == 0 { (t, 0.99) } else { (t + 5.0, 0.74) } })).cut().disc(0., 0., 0.57);
            a.add().ring(0., 0., 0.18, 0.09).pen(0.065, "-.6,0 -.2,0;.6,0 .2,0;0,.6 0,.2;0,-.6 0,-.2");
        }
        Glyph::Sun => { a.disc(0., 0., 0.44); for i in 0..8 { a.place(0., 0., 45.0 * i as f32, 1.0).poly(".58,.15 .99,0,.03 .58,-.15"); } }
        Glyph::Hourglass => {
            a.sym("0,.97 .7,.97,.06 .7,.75,.06 0,.75").sym("0,-.75 .7,-.75,.06 .7,-.97,.06 0,-.97");
            a.pen(0.075, "-.5,.78 -.5,.4,.3 -.05,0,.1 -.5,-.4,.3 -.5,-.78;.5,.78 .5,.4,.3 .05,0,.1 .5,-.4,.3 .5,-.78");
            a.sym("0,.36 .4,.36 0,-.04").sym("0,-.3 .42,-.62,.1 .42,-.76 0,-.76").pen(0.035, "0,0 0,-.4");
        }
        Glyph::Keyhole => { a.sym("0,.98 .66,.98,.62 .52,-.98,.5 0,-.98").cut().disc(0., 0.3, 0.27).sym("0,.3 .1,.3 .25,-.52,.04 0,-.52"); }
        Glyph::Moth => {
            // broad triangular wings, furry body, feathered antennae
            a.symblob("0,.34! .4,.44 .99,.34! .84,-.14 .46,-.24 .64,-.52 .44,-.88 .16,-.7 0,-.3!");
            a.oval(0., -0.16, 0.17, 0.58).disc(0., 0.44, 0.17);
            for s in [-1.0f32, 1.0] {
                for (hw, v) in [(0.045, [(0.06, 0.5), (0.22, 0.76), (0.5, 0.96)]), (0.035, [(0.16, 0.9), (0.2, 0.74), (0.4, 0.68)]), (0.035, [(0.3, 0.98), (0.34, 0.86), (0.54, 0.8)])] { a.line(hw, v.iter().map(|(x, y)| vec2(x * s, *y)).collect()); }
            }
            a.cut().disc(0.55, 0.16, 0.12).disc(-0.55, 0.16, 0.12).disc(0.4, -0.55, 0.07).disc(-0.4, -0.55, 0.07).pen(0.035, "-.12,-.2 .12,-.2;-.1,-.42 .1,-.42;-.13,.02 .13,.02");
            a.add().disc(0.55, 0.16, 0.05).disc(-0.55, 0.16, 0.05);
        }
        Glyph::Crown => {
            a.sym("0,.56 .3,.0 .86,.5 .68,-.72,.06 0,-.72").disc(0., 0.68, 0.15).disc(0.85, 0.54, 0.13).disc(-0.85, 0.54, 0.13);
            a.cut().pen(0.045, "-.8,-.36 .8,-.36");
        }
        Glyph::Moon => { a.disc(0.02, 0., 0.94).cut().disc(0.42, 0.16, 0.76); }
        Glyph::Comet => {
            a.poly("-.78,-.08 .1,.52 -.2,.1 .98,.98 .1,-.2 .52,.1 -.08,-.78").cut().disc(-0.42, -0.42, 0.56).add().disc(-0.42, -0.42, 0.47);
        }
        Glyph::Planet => {
            a.disc(0., 0., 0.6).cut().place(0., 0., 22.0, 1.0).oval(0., -0.04, 0.9, 0.3).add().oval(0., 0., 1.0, 0.3).cut().oval(0., 0.05, 0.8, 0.16);
            // the near half of the ring passes in front, the far half is hidden by the globe
            a.add().polar((2..=28).map(|i| (6.0 * i as f32, 0.6)));
        }
        Glyph::Eye => {
            a.symblob("0,.5 .5,.32 .98,-.12! .5,-.54 0,-.68").cut().symblob("0,.32 .4,.2 .74,-.1! .4,-.38 0,-.5");
            a.add().disc(0., -0.09, 0.33).cut().disc(0.11, 0.03, 0.1);
            a.add().pen(0.065, "0,.62 0,.88;.42,.52 .56,.76;-.42,.52 -.56,.76");
        }
        Glyph::Hand => {
            // pointing hand: palm and cuff, then index, thumb and three curled fingers
            a.poly("-.36,.1 .7,.1 .7,-.36,.3 .5,-.7,.1 -.2,-.7,.1 -.36,-.4").pen(0.16, "-.2,.82 -.2,-.2").pen(0.145, "-.68,-.06 -.2,-.56");
            a.poly("-.04,-.2 -.04,.3,.13 .24,.3,.13 .24,-.2").poly(".22,-.2 .22,.24,.13 .5,.24,.13 .5,-.2").poly(".48,-.2 .48,.14,.13 .76,.14,.13 .7,-.4");
            a.cut().pen(0.035, "-.01,.4 -.01,-.16;.25,.4 .25,-.16;.51,.3 .51,-.16").add().poly("-.28,-.78,.04 .58,-.78,.04 .58,-.98,.04 -.28,-.98,.04");
        }
        Glyph::Key => {
            a.place(0., 0., 45.0, 1.0).ring(-0.62, 0., 0.36, 0.15).pen(0.115, "-.2,0 1.1,0").poly(".5,0 .5,-.42,.03 .72,-.42,.03 .72,0").poly(".88,0 .88,-.36,.03 1.12,-.36,.03 1.12,0");
        }
        Glyph::Bell => {
            a.sym("0,.74 .4,.74,.36 .5,-.2,.4 .88,-.56,.08 .88,-.66,.05 0,-.66").ring(0., 0.8, 0.11, 0.06).disc(0., -0.78, 0.18);
            a.cut().pen(0.04, "-.62,-.4 .62,-.4");
        }
        Glyph::Drop => { a.symblob("0,.98! .28,.4 .58,-.08 .6,-.52 .34,-.88 0,-.98").cut().curve(0.065, "-.34,-.4 -.26,-.62 -.06,-.73"); }
        Glyph::Flask => {
            a.pen(0.085, "-.2,.86 -.2,.3 -.76,-.86,.16 .76,-.86,.16 .2,.3 .2,.86;-.34,.88 .34,.88").poly("-.44,-.24 .44,-.24 .76,-.86,.14 -.76,-.86,.14");
            a.cut().disc(-0.2, -0.54, 0.11).disc(0.18, -0.64, 0.075).disc(0.06, -0.36, 0.06);
        }
        Glyph::Ticket => {
            a.place(0., 0., 24.0, 0.93).poly("-.98,-.5,.05 -.98,.5,.05 .98,.5,.05 .98,-.5,.05").cut().disc(-0.98, 0., 0.2).disc(0.98, 0., 0.2);
            a.pen(0.045, ".36,.34 .36,.34;.36,.12 .36,.12;.36,-.12 .36,-.12;.36,-.34 .36,-.34").pen(0.055, "-.5,.18 .08,.18;-.5,-.16 .08,-.16");
        }
        Glyph::Fork => { a.pen(0.105, "-.32,.88 -.32,-.12,.3 .32,-.12,.3 .32,.88").pen(0.1, "0,-.14 0,-.72").disc(0., -0.82, 0.16).pen(0.05, "-.6,.8 -.74,.54,.4 -.6,.28;.6,.8 .74,.54,.4 .6,.28;-.82,.92 -1.04,.54,.6 -.82,.16;.82,.92 1.04,.54,.6 .82,.16"); }
        Glyph::Cartridge => {
            a.poly("-.8,.92,.1 .8,.92,.1 .8,-.5,.05 .6,-.62,.05 .6,-.9,.04 -.6,-.9,.04 -.6,-.62,.05 -.8,-.5,.05");
            a.cut().poly("-.54,.42,.05 .54,.42,.05 .54,-.24,.05 -.54,-.24,.05").pen(0.04, "-.5,.68 .5,.68").pen(0.055, "-.36,-.6 -.36,-1;-.12,-.6 -.12,-1;.12,-.6 .12,-1;.36,-.6 .36,-1");
            a.add().poly("-.12,.32 .32,.09 -.12,-.14");
        }
        Glyph::Lever => { a.pen(0.1, "-.05,-.5 .46,.52").disc(0.52, 0.66, 0.29).sym("0,-.12 .34,-.12,.3 .4,-.52 0,-.52").poly("-.84,-.5,.08 .84,-.5,.08 .84,-.92,.06 -.84,-.92,.06").cut().disc(-0.6, -0.71, 0.07).disc(0.6, -0.71, 0.07).disc(0., -0.34, 0.08); }
        Glyph::Valve => {
            a.pen(0.12, "-.6,.8 .6,.8").pen(0.09, "0,.8 0,.1").sym("0,.36 .22,.36 .3,.12 0,.12").disc(0., -0.38, 0.5).poly("-.9,-.12 .9,-.12 .9,-.64 -.9,-.64");
            a.poly("-.98,.06,.04 -.72,.06,.04 -.72,-.82,.04 -.98,-.82,.04").poly(".98,.06,.04 .72,.06,.04 .72,-.82,.04 .98,-.82,.04").cut().pen(0.05, "-.22,-.16 .22,-.6;-.22,-.6 .22,-.16");
        }
        Glyph::Clock => {
            a.ring(0., 0., 0.82, 0.13).pen(0.085, "0,.42 0,0 .32,-.2");
            for i in 0..4 { a.place(0., 0., 90.0 * i as f32, 1.0).disc(0.57, 0., 0.055); }
        }
        Glyph::Phone => {
            a.symblob("0,.8 .56,.74 .92,.5 .98,.16! .62,.16! .54,.36 .3,.42 0,.44").sym("0,.24 .36,.24,.1 .84,-.52,.2 .84,-.86,.08 0,-.86").pen(0.07, "-.22,.5 -.22,.2;.22,.5 .22,.2");
            a.cut().disc(0., -0.28, 0.3).add().ring(0., -0.28, 0.13, 0.055);
        }
        Glyph::Book => {
            a.symblob("0,.56! .3,.74 .62,.74 .98,.62! .98,-.6! .62,-.5 .3,-.54 0,-.76!").cut().pen(0.045, "0,.7 0,-.9");
            for y in [0.38, 0.1, -0.18] { for s in [-1.0f32, 1.0] { let v = [0.24, 0.5, 0.78].iter().zip([0.0, 0.07, 0.04]).map(|(x, d)| Node { p: vec2(x * s, y + d), r: 0.0, sharp: false }).collect::<Vec<_>>(); a.line(0.045, smooth(&v, false)); } }
        }
        Glyph::Speaker => {
            a.poly("-.96,.3,.05 -.6,.3 -.1,.78,.05 -.1,-.78,.05 -.6,-.3 -.96,-.3,.05").pen(0.085, ".16,.32 .42,0,.36 .16,-.32;.46,.62 1.02,0,.78 .46,-.62");
        }
        Glyph::Pause => { a.poly("-.7,.84,.08 -.2,.84,.08 -.2,-.84,.08 -.7,-.84,.08").poly(".7,.84,.08 .2,.84,.08 .2,-.84,.08 .7,-.84,.08"); }
        Glyph::Rook => {
            a.poly(CHESS_BASE).sym("0,.72 .6,.72 .6,.42,.05 .36,.24 .42,-.56 0,-.56").poly(".34,.6 .34,.95,.03 .6,.95,.03 .6,.6").poly("-.34,.6 -.34,.95,.03 -.6,.95,.03 -.6,.6").poly("-.14,.6 -.14,.95,.03 .14,.95,.03 .14,.6");
            a.cut().pen(0.035, "-.5,.24 .5,.24;-.6,-.5 .6,-.5");
        }
        Glyph::Knight => {
            a.poly(CHESS_BASE).blob(".5,-.56! .56,-.1 .44,.42 .12,.76 .02,.99! -.16,.76! -.42,.56 -.62,.22 -.8,-.06 -.68,-.26 -.46,-.2 -.1,-.08! -.26,-.32 -.42,-.56!");
            a.cut().disc(-0.26, 0.42, 0.075).curve(0.04, ".16,.62 .32,.3 .36,-.1").pen(0.035, "-.6,-.5 .6,-.5");
        }
        Glyph::Bishop => {
            a.poly(CHESS_BASE).symblob("0,.78! .26,.52 .36,.2 .22,-.06! .3,-.56! 0,-.56").disc(0., 0.84, 0.13).pen(0.075, "-.34,-.1 .34,-.1");
            a.cut().pen(0.05, ".06,.24 .3,.58").pen(0.035, "-.6,-.5 .6,-.5");
        }
        Glyph::Arrow => { a.sym("0,.96,.04 .78,.12,.05 .28,.12 .28,-.92,.06 0,-.92"); }
        Glyph::Check => { a.pen(0.19, "-.72,-.06 -.24,-.56 .74,.56"); }
        Glyph::Dot => { a.disc(0., 0., 0.42); }
        Glyph::Dash => { a.pen(0.24, "-.7,0 .7,0"); }
        Glyph::Heart => { a.symblob("0,.5! .24,.78 .62,.82 .92,.52 .88,.08 .5,-.42 0,-.9!"); }
        Glyph::Skull => {
            a.symblob("0,.95 .5,.84 .84,.42 .78,-.08 .5,-.36 0,-.4").poly("-.46,-.2 .46,-.2 .42,-.92,.12 -.42,-.92,.12");
            a.cut().oval(0.35, 0.16, 0.22, 0.24).oval(-0.35, 0.16, 0.22, 0.24).sym("0,-.08 .11,-.32,.02 0,-.32").pen(0.045, "0,-.58 0,-1;-.22,-.58 -.22,-1;.22,-.58 .22,-1");
        }
    }
    art
}

// ---- Lettering: a routed-nameplate alphabet (single round pen, lines and arcs). Baseline 0, caps 1, x-height 0.68. ----
/// The strokes of a character and its width between outer centre lines.
fn letter(c: char) -> &'static (Art, f32) {
    static FONT: OnceLock<(HashMap<char, (Art, f32)>, (Art, f32))> = OnceLock::new();
    let make = |w: f32, s: &str| { let mut a = Art::new(); if !s.is_empty() { a.pen(PEN, s); } (a, w) };
    let (map, unknown) = FONT.get_or_init(|| {
        let mut m: HashMap<char, (Art, f32)> = LETTERS.iter().map(|(c, w, s)| (*c, make(*w, s))).collect();
        let mut dot = Art::new(); dot.disc(0.2, 0.5, 0.2); m.insert('•', (dot, 0.4));
        (m, make(0.5, "0,0 0,1 .5,1 .5,0 z"))
    });
    let c = match c { '’' | '‘' => '\'', '“' | '”' => '"', '\t' | '\u{a0}' => ' ', '−' => '-', c => c };
    map.get(&c).unwrap_or(unknown)
}
#[rustfmt::skip]
const LETTERS: &[(char, f32, &str)] = &[
    (' ', 0.22, ""),
    ('A', 0.68, "0,0 .34,1 .68,0;.12,.32 .56,.32"),
    ('B', 0.58, "0,0 0,1 .53,1,.23 .53,.54,.23 0,.54;.3,.54 .58,.54,.27 .58,0,.27 0,0"),
    ('C', 0.60, ".6,.7 .6,1,.3 0,1,.3 0,0,.3 .6,0,.3 .6,.3"),
    ('D', 0.60, "0,0 0,1 .6,1,.34 .6,0,.34 0,0"),
    ('E', 0.50, ".5,1 0,1 0,0 .5,0;0,.53 .4,.53"),
    ('F', 0.48, ".48,1 0,1 0,0;0,.51 .38,.51"),
    ('G', 0.62, ".6,.74 .6,1,.3 0,1,.3 0,0,.3 .62,0,.3 .62,.46 .36,.46"),
    ('H', 0.60, "0,0 0,1;.6,0 .6,1;0,.52 .6,.52"),
    ('I', 0.36, "0,0 .36,0;0,1 .36,1;.18,0 .18,1"),
    ('J', 0.48, "0,.28 0,0,.24 .48,0,.24 .48,1 .22,1"),
    ('K', 0.58, "0,0 0,1;.56,1 0,.4;.2,.614 .58,0"),
    ('L', 0.48, "0,1 0,0 .48,0"),
    ('M', 0.76, "0,0 0,1 .38,.36 .76,1 .76,0"),
    ('N', 0.62, "0,0 0,1 .62,0 .62,1"),
    ('O', 0.64, "0,0,.32 0,1,.32 .64,1,.32 .64,0,.32 z"),
    ('P', 0.56, "0,0 0,1 .56,1,.27 .56,.46,.27 0,.46"),
    ('Q', 0.64, "0,0,.32 0,1,.32 .64,1,.32 .64,0,.32 z;.38,.26 .68,-.06"),
    ('R', 0.58, "0,0 0,1 .56,1,.26 .56,.48,.26 0,.48;.3,.48 .58,0"),
    ('S', 0.56, ".55,.78 .55,1,.26 0,1,.26 0,.53,.24 .56,.53,.24 .56,0,.26 0,0,.26 0,.22"),
    ('T', 0.60, "0,1 .6,1;.3,1 .3,0"),
    ('U', 0.60, "0,1 0,0,.3 .6,0,.3 .6,1"),
    ('V', 0.66, "0,1 .33,0 .66,1"),
    ('W', 0.90, "0,1 .22,0 .45,.72 .68,0 .9,1"),
    ('X', 0.60, "0,0 .6,1;0,1 .6,0"),
    ('Y', 0.62, "0,1 .31,.48 .62,1;.31,.48 .31,0"),
    ('Z', 0.56, "0,1 .56,1 0,0 .56,0"),
    ('0', 0.56, "0,0,.28 0,1,.28 .56,1,.28 .56,0,.28 z;.2,.36 .36,.64"),
    ('1', 0.48, ".02,.76 .26,1 .26,0;0,0 .48,0"),
    ('2', 0.56, "0,.72 0,1,.27 .55,1,.27 .55,.56,.2 0,0 .56,0"),
    ('3', 0.56, "0,.8 0,1,.23 .52,1,.23 .52,.54,.23 .22,.54;.22,.54 .56,.54,.27 .56,0,.27 0,0,.25 0,.2"),
    ('4', 0.60, ".44,0 .44,1 0,.28 .6,.28"),
    ('5', 0.56, ".51,1 .06,1 .04,.6 .56,.6,.29 .56,0,.29 0,0,.25 0,.2"),
    ('6', 0.56, "0,0,.28 0,.6,.28 .56,.6,.28 .56,0,.28 z;.46,1 0,1,.42 0,.3"),
    ('7', 0.54, "0,1 .54,1 .18,0"),
    ('8', 0.56, ".03,1,.23 .53,1,.23 .53,.54,.23 .03,.54,.23 z;0,.54,.27 .56,.54,.27 .56,0,.27 0,0,.27 z"),
    ('9', 0.56, "0,1,.28 .56,1,.28 .56,.4,.28 0,.4,.28 z;.1,0 .56,0,.42 .56,.7"),
    ('a', 0.46, ".03,.58 .03,.68,.18 .46,.68,.2 .46,0;.46,.4 0,.4,.2 0,0,.2 .46,0,.2 .46,.2"),
    ('b', 0.50, "0,1 0,0;0,0,.25 0,.68,.25 .5,.68,.25 .5,0,.25 z"),
    ('c', 0.46, ".46,.5 .46,.68,.23 0,.68,.25 0,0,.25 .46,0,.23 .46,.18"),
    ('d', 0.50, ".5,1 .5,0;0,0,.25 0,.68,.25 .5,.68,.25 .5,0,.25 z"),
    ('e', 0.50, "0,.36 .5,.36 .5,.68,.25 0,.68,.25 0,0,.25 .47,0,.2 .47,.12"),
    ('é', 0.50, "0,.36 .5,.36 .5,.68,.25 0,.68,.25 0,0,.25 .47,0,.2 .47,.12;.2,.92 .34,1.08"),
    ('f', 0.36, ".36,1 .13,1,.2 .13,0;0,.66 .32,.66"),
    ('g', 0.50, "0,0,.25 0,.68,.25 .5,.68,.25 .5,0,.25 z;.5,.68 .5,-.28,.24 .04,-.28"),
    ('h', 0.48, "0,1 0,0;0,.4 0,.68,.24 .48,.68,.24 .48,0"),
    ('i', 0.30, ".02,.66 .15,.66 .15,0;0,0 .3,0;.15,.95 .15,.95"),
    ('j', 0.24, ".06,.66 .24,.66 .24,-.28,.2 0,-.28;.24,.95 .24,.95"),
    ('k', 0.46, "0,1 0,0;.43,.68 0,.25;.15,.4 .46,0"),
    ('l', 0.22, "0,1 0,0,.18 .22,0"),
    ('m', 0.76, "0,.68 0,0;0,.4 0,.68,.2 .38,.68,.2 .38,0;.38,.4 .38,.68,.2 .76,.68,.2 .76,0"),
    ('n', 0.48, "0,.68 0,0;0,.4 0,.68,.24 .48,.68,.24 .48,0"),
    ('o', 0.52, "0,0,.26 0,.68,.26 .52,.68,.26 .52,0,.26 z"),
    ('p', 0.50, "0,.68 0,-.3;0,0,.25 0,.68,.25 .5,.68,.25 .5,0,.25 z"),
    ('q', 0.50, ".5,.68 .5,-.3;0,0,.25 0,.68,.25 .5,.68,.25 .5,0,.25 z"),
    ('r', 0.34, "0,.68 0,0;0,.36 0,.68,.24 .34,.68"),
    ('s', 0.44, ".42,.56 .42,.68,.16 0,.68,.17 0,.35,.16 .44,.35,.16 .44,0,.17 0,0,.16 0,.12"),
    ('t', 0.36, ".13,.94 .13,0,.18 .36,0;0,.66 .34,.66"),
    ('u', 0.48, "0,.68 0,0,.24 .48,0,.24 .48,.68;.48,.68 .48,0"),
    ('v', 0.50, "0,.68 .25,0 .5,.68"),
    ('w', 0.74, "0,.68 .18,0 .37,.5 .56,0 .74,.68"),
    ('x', 0.46, "0,0 .46,.68;0,.68 .46,0"),
    ('y', 0.50, "0,.68 .25,.02;.5,.68 .2,-.12,.1 .04,-.28"),
    ('z', 0.44, "0,.68 .44,.68 0,0 .44,0"),
    ('.', 0.02, "0,.01 .02,.01;0,.03 .02,.03"),
    (',', 0.10, ".08,.02 .06,.02;.08,.02 0,-.2"),
    (':', 0.02, "0,.1 .02,.1;0,.12 .02,.12;0,.6 .02,.6;0,.62 .02,.62"),
    (';', 0.08, ".07,.1 0,-.12;.06,.12 .08,.12;.06,.6 .08,.6;.06,.62 .08,.62"),
    ('!', 0.02, ".01,1 .01,.34;0,.01 .02,.01;0,.03 .02,.03"),
    ('?', 0.48, "0,.78 0,1,.24 .48,1,.24 .48,.56,.2 .23,.5,.1 .23,.3;.22,.01 .24,.01;.22,.03 .24,.03"),
    ('\'', 0.0, "0,1 0,.76"),
    ('"', 0.22, "0,1 0,.76;.22,1 .22,.76"),
    ('-', 0.32, "0,.46 .32,.46"),
    ('–', 0.5, "0,.46 .5,.46"),
    ('—', 0.74, "0,.46 .74,.46"),
    ('+', 0.48, "0,.46 .48,.46;.24,.22 .24,.7"),
    ('=', 0.46, "0,.32 .46,.32;0,.62 .46,.62"),
    ('/', 0.46, "0,-.06 .46,1.06"),
    ('\\', 0.46, "0,1.06 .46,-.06"),
    ('|', 0.0, "0,-.1 0,1.1"),
    ('(', 0.22, ".22,1.1 0,.88,.5 0,.12,.5 .22,-.1"),
    (')', 0.22, "0,1.1 .22,.88,.5 .22,.12,.5 0,-.1"),
    ('[', 0.22, ".22,1.08 0,1.08 0,-.08 .22,-.08"),
    (']', 0.22, "0,1.08 .22,1.08 .22,-.08 0,-.08"),
    ('<', 0.42, ".42,.78 0,.46 .42,.14"),
    ('>', 0.42, "0,.78 .42,.46 0,.14"),
    ('_', 0.56, "0,-.08 .56,-.08"),
    ('#', 0.64, ".14,.06 .24,.94;.4,.06 .5,.94;.02,.34 .6,.34;.04,.66 .62,.66"),
    ('%', 0.76, "0,.62,.17 0,1,.17 .32,1,.17 .32,.62,.17 z;.44,0,.17 .44,.38,.17 .76,.38,.17 .76,0,.17 z;.1,-.02 .66,1.02"),
    ('&', 0.64, ".64,0 .09,.7,.12 .09,1,.17 .45,1,.17 .45,.66,.14 0,.42,.16 0,0,.21 .44,0,.22 .64,.36"),
    ('*', 0.42, ".21,.98 .21,.5;0,.86 .42,.62;0,.62 .42,.86"),
    ('@', 0.90, ".28,.28,.17 .28,.7,.17 .62,.7,.17 .62,.28,.17 z;.62,.7 .62,.24,.1 .9,.24,.14 .9,1,.42 0,1,.42 0,-.04,.42 .7,-.04"),
    ('$', 0.56, ".55,.76 .55,.94,.24 0,.94,.24 0,.52,.22 .56,.52,.22 .56,.06,.24 0,.06,.24 0,.24;.28,1.12 .28,-.12"),
    ('…', 0.66, "0,.02 .02,.02;.32,.02 .34,.02;.64,.02 .66,.02"),
    ('→', 0.78, "0,.46 .78,.46;.5,.74 .78,.46 .5,.18"),
    ('←', 0.78, "0,.46 .78,.46;.28,.74 0,.46 .28,.18"),
    ('↑', 0.56, ".28,0 .28,.96;0,.68 .28,.96 .56,.68"),
    ('↓', 0.56, ".28,0 .28,.96;0,.28 .28,0 .56,.28"),
    ('×', 0.42, "0,.25 .42,.67;0,.67 .42,.25"),
    ('·', 0.06, "0,.46 .06,.46"),
    ('°', 0.26, "0,.74,.13 0,1,.13 .26,1,.13 .26,.74,.13 z"),
    ('^', 0.40, "0,.7 .2,1 .4,.7"),
    ('~', 0.52, "0,.4 .13,.54,.1 .39,.38,.1 .52,.52"),
];

#[cfg(test)]
mod tests {
    use super::*;
    fn mask(g: Glyph, n: u32) -> Vec<f32> { pixels(&Face::glyph(g, 0xFFFFFF, None), n, n).chunks(4).map(|p| p[3] as f32 / 255.0).collect() }

    #[test]
    fn glyphs_are_distinct() {
        let m: Vec<_> = Glyph::ALL.iter().map(|g| (*g, mask(*g, 48))).collect();
        for (i, (g, a)) in m.iter().enumerate() {
            let area = a.iter().sum::<f32>() / a.len() as f32;
            assert!(area > 0.08 && area < 0.8, "{g:?} covers {area}");
            for (h, b) in &m[i + 1..] {
                let (lo, hi) = a.iter().zip(b).fold((0.0, 0.0), |(l, u), (x, y)| (l + x.min(*y), u + x.max(*y)));
                assert!(lo / hi < 0.8, "{g:?} and {h:?} look alike: IoU {}", lo / hi);
            }
        }
    }
    #[test]
    fn letters_are_distinct() {
        let printable: String = (33u8..127).map(char::from).filter(|c| !"`{}".contains(*c)).chain("—•…→".chars()).collect();
        let img = |c: char| { let mut cv = Canvas { w: 40, h: 48, a: vec![0.0; 40 * 48] }; cv.draw(&letter(c).0, vec2(4.0, 36.0), 28.0, 0, 0.0); cv.a };
        let unknown = img('\u{1}');
        for c in printable.chars() {
            let a = img(c);
            assert!(a.iter().sum::<f32>() > 5.0, "{c} is empty");
            assert!(a != unknown, "{c} is missing");
            for d in printable.chars().filter(|d| *d > c) {
                let (lo, hi) = a.iter().zip(&img(d)).fold((0.0, 0.0), |(l, u), (x, y)| (l + x.min(*y), u + x.max(*y)));
                assert!(lo / hi < 0.9, "{c} and {d} look alike: {}", lo / hi);
            }
        }
    }
    #[test]
    fn arrow_turns_clockwise() {
        // Mass of the arrow head: above the middle at 0 degrees, right of it at 90.
        let spread = |rot| {
            let p = pixels(&Face { rows: vec![vec![Cell::Glyph(Glyph::Arrow, rot)]], fg: 0, bg: None }, 64, 64);
            let at = |x: usize, y: usize| p[(y * 64 + x) * 4 + 3] as u32;
            let row = |y| (0..64).map(|x| at(x, y)).sum::<u32>(); let col = |x| (0..64).map(|y| at(x, y)).sum::<u32>();
            (row(26), row(50), col(38), col(14))
        };
        let (up, down, ..) = spread(0); let (.., right, left) = spread(90);
        assert!(up > down && right > left, "{up} {down} {right} {left}");
    }
    #[test]
    fn odd_sizes_are_exact() {
        let f = Face { rows: vec![vec![Cell::Text("Agj 12\u{7}é☃".into()), Cell::Glyph(Glyph::Goose, -450)], vec![], vec![Cell::Text(String::new())], vec![Cell::Glyph(Glyph::Key, 33)]], fg: 0x123456, bg: None };
        for (w, h) in [(0, 0), (1, 1), (1, 300), (300, 1), (3, 2), (17, 91), (1024, 33)] {
            for f in [&f, &Face { bg: Some(0xFFEEDD), ..f.clone() }, &Face::blank(None), &Face::text("", 0, Some(0))] { assert_eq!(render(f, w, h).data.unwrap().len(), (w.max(1) * h.max(1) * 4) as usize); }
        }
        assert!(pixels(&f, 40, 40).chunks(4).all(|p| p[..3] == [0x12, 0x34, 0x56]));
    }
}
