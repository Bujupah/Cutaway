//! Small synthesis toolbox: noise, oscillators, filters, struck modes, plucks, reverb, WAV packing. Deterministic.
use std::f32::consts::{PI, TAU};

pub const RATE: u32 = 44_100;
pub const SR: f32 = RATE as f32;
pub type Buf = Vec<f32>;

pub fn frames(secs: f32) -> usize { (secs * SR).round() as usize }

/// xorshift32: enough randomness for noise, identical everywhere.
#[derive(Clone)]
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self { let mut r = Self(seed.wrapping_mul(0x9E37_79B9) ^ 0xA5A5_1234 | 1); for _ in 0..8 { r.next(); } r }
    fn next(&mut self) -> u32 { let x = &mut self.0; *x ^= *x << 13; *x ^= *x >> 17; *x ^= *x << 5; *x }
    /// 0..1
    pub fn f(&mut self) -> f32 { (self.next() >> 8) as f32 / 16_777_216.0 }
    /// -1..1
    pub fn bi(&mut self) -> f32 { self.f() * 2.0 - 1.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
}

/// Fill a buffer from a closure of time in seconds.
pub fn synth(secs: f32, mut f: impl FnMut(f32) -> f32) -> Buf { (0..frames(secs)).map(|i| f(i as f32 / SR)).collect() }

/// Add `src` into `dst` at a time, growing `dst` when needed.
pub fn add(dst: &mut Buf, src: &[f32], at: f32, gain: f32) {
    let o = frames(at.max(0.0));
    if dst.len() < o + src.len() { dst.resize(o + src.len(), 0.0); }
    for (d, s) in dst[o..].iter_mut().zip(src) { *d += s * gain; }
}

/// Linear attack, exponential decay (`tau` = time to fall to 37%).
pub fn hit(t: f32, attack: f32, tau: f32) -> f32 { if t < 0.0 { 0.0 } else if t < attack { t / attack } else { (-(t - attack) / tau).exp() } }
/// Smoothstep from 0 at `a` to 1 at `b`.
pub fn ramp(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Smooth on/off window between `a` and `b` with soft edges.
pub fn gate(t: f32, a: f32, b: f32, edge: f32) -> f32 { ramp(a, a + edge, t) * (1.0 - ramp(b - edge, b, t)) }
pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

/// Phase accumulator with band-limited shapes.
#[derive(Default, Clone)]
pub struct Osc(pub f32);
impl Osc {
    fn step(&mut self, f: f32) -> (f32, f32) { let dt = f / SR; self.0 += dt; self.0 -= self.0.floor(); (self.0, dt) }
    pub fn sine(&mut self, f: f32) -> f32 { (self.step(f).0 * TAU).sin() }
    pub fn saw(&mut self, f: f32) -> f32 { let (p, dt) = self.step(f); 2.0 * p - 1.0 - blep(p, dt) }
    pub fn pulse(&mut self, f: f32, width: f32) -> f32 {
        let (p, dt) = self.step(f);
        let q = (p + 1.0 - width).fract();
        (2.0 * p - 1.0 - blep(p, dt)) - (2.0 * q - 1.0 - blep(q, dt))
    }
}
fn blep(p: f32, dt: f32) -> f32 {
    if p < dt { let t = p / dt; t + t - t * t - 1.0 } else if p > 1.0 - dt { let t = (p - 1.0) / dt; t * t + t + t + 1.0 } else { 0.0 }
}

/// Zero-delay state variable filter: stable while its frequency moves.
#[derive(Default, Clone)]
pub struct Svf { k: f32, a1: f32, a2: f32, a3: f32, s1: f32, s2: f32, pub lp: f32, pub bp: f32, pub hp: f32 }
impl Svf {
    pub fn new(f: f32, q: f32) -> Self { let mut s = Self::default(); s.set(f, q); s }
    pub fn set(&mut self, f: f32, q: f32) {
        let g = (PI * f.clamp(10.0, SR * 0.45) / SR).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k)); self.a2 = g * self.a1; self.a3 = g * self.a2;
    }
    /// `bp` is scaled to unity gain at its centre.
    pub fn run(&mut self, x: f32) -> &Self {
        let v3 = x - self.s2;
        let v1 = self.a1 * self.s1 + self.a2 * v3;
        let v2 = self.s2 + self.a2 * self.s1 + self.a3 * v3;
        self.s1 = 2.0 * v1 - self.s1; self.s2 = 2.0 * v2 - self.s2;
        self.lp = v2; self.bp = v1 * self.k; self.hp = x - self.bp - v2;
        self
    }
}
pub fn lowpass(b: &mut [f32], f: f32) { let mut s = Svf::new(f, 0.707); for x in b { *x = s.run(*x).lp; } }
pub fn highpass(b: &mut [f32], f: f32) { let mut s = Svf::new(f, 0.707); for x in b { *x = s.run(*x).hp; } }

/// Struck resonances (frequency, amplitude, time to fall 60 dB). Every mode starts at zero, so there is no click.
pub fn modes(secs: f32, list: &[(f32, f32, f32)]) -> Buf {
    let mut out = vec![0.0; frames(secs)];
    for &(f, a, t60) in list {
        if f > 15_000.0 { continue; }
        let w = std::f64::consts::TAU * f as f64 / RATE as f64;
        let r = (-6.9078 / (t60 as f64 * RATE as f64)).exp();
        let (c1, c2) = (2.0 * r * w.cos(), -r * r);
        let (mut y1, mut y2) = (0.0f64, -(a as f64) * w.sin() / r);
        for o in &mut out { let y = c1 * y1 + c2 * y2; y2 = y1; y1 = y; *o += y as f32; }
    }
    out
}
/// `modes` with frequencies as multiples of a base.
pub fn partials(secs: f32, base: f32, list: &[(f32, f32, f32)]) -> Buf { modes(secs, &list.iter().map(|&(f, a, t)| (f * base, a, t)).collect::<Vec<_>>()) }

/// Short filtered noise burst: contact sound of a strike.
pub fn tap(rng: &mut Rng, secs: f32, centre: f32, q: f32) -> Buf {
    let mut f = Svf::new(centre, q);
    synth(secs, |t| f.run(rng.bi()).bp * hit(t, 0.0008, secs / 5.0))
}

/// Karplus-Strong string. `bright` 0..1, `t60` decay in seconds at the fundamental.
pub fn pluck(rng: &mut Rng, freq: f32, secs: f32, bright: f32, t60: f32) -> Buf {
    let damp = 0.5 - 0.42 * bright; // weight of the older sample in the loop filter
    let period = SR / freq;
    let whole = (period - damp - 0.2).floor();
    let frac = period - damp - whole; // 0.2..1.2, done by an all-pass
    let ap = (1.0 - frac) / (1.0 + frac);
    let len = whole as usize;
    let rho = 10f32.powf(-3.0 * period / (t60 * SR));
    // Excitation: soft noise with the plucking position notched out.
    let mut lp = 0.0;
    let ex: Buf = (0..len).map(|_| { lp += (0.12 + 0.6 * bright) * (rng.bi() - lp); lp }).collect();
    let pos = (len as f32 * 0.21) as usize;
    let mut line: Buf = (0..len).map(|i| ex[i] - 0.8 * ex[(i + len - pos) % len]).collect();
    let mean = line.iter().sum::<f32>() / len as f32;
    let top = line.iter().fold(1e-6f32, |m, x| m.max((x - mean).abs()));
    for x in &mut line { *x = (*x - mean) / top; }
    let (mut i, mut prev, mut ax, mut ay) = (0, 0.0, 0.0, 0.0);
    let total = secs;
    synth(secs, |t| {
        let x = line[i];
        let y = rho * ((1.0 - damp) * x + damp * prev);
        prev = x;
        let z = ap * y + ax - ap * ay; ax = y; ay = z;
        line[i] = z;
        i += 1; if i == len { i = 0; }
        x * (t / 0.0015).min(1.0) * (1.0 - ramp(total - 0.08, total, t))
    })
}

/// Stereo feedback delay network, 8 lines.
pub struct Reverb { lines: [Buf; 8], pos: [usize; 8], gain: [f32; 8], lp: [f32; 8], damp: f32, ap: [(Buf, usize); 2] }
impl Reverb {
    pub fn new(size: f32, t60: f32, damp: f32) -> Self {
        const L: [f32; 8] = [1123.0, 1291.0, 1447.0, 1613.0, 1783.0, 1999.0, 2203.0, 2389.0];
        let lines = L.map(|l| vec![0.0; (l * size) as usize | 1]);
        let gain = std::array::from_fn(|i| 10f32.powf(-3.0 * lines[i].len() as f32 / (t60 * SR)));
        Self { lines, pos: [0; 8], gain, lp: [0.0; 8], damp, ap: [(vec![0.0; 225], 0), (vec![0.0; 341], 0)] }
    }
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut inp = [l, r];
        for (x, (b, p)) in inp.iter_mut().zip(&mut self.ap) { let d = b[*p]; let y = d - 0.6 * *x; b[*p] = *x + 0.6 * y; *p += 1; if *p == b.len() { *p = 0; } *x = y; }
        let mut v = [0.0; 8];
        let mut sum = 0.0;
        for i in 0..8 { let x = self.lines[i][self.pos[i]] * self.gain[i]; self.lp[i] += (1.0 - self.damp) * (x - self.lp[i]); v[i] = self.lp[i]; sum += v[i]; }
        sum *= 0.25;
        for i in 0..8 { let p = self.pos[i]; self.lines[i][p] = v[i] - sum + inp[i & 1]; self.pos[i] = if p + 1 == self.lines[i].len() { 0 } else { p + 1 }; }
        (0.4 * (v[0] - v[2] + v[4] - v[6]), 0.4 * (v[1] - v[3] + v[5] - v[7]))
    }
}

pub fn midi(note: f32) -> f32 { 440.0 * 2f32.powf((note - 69.0) / 12.0) }
pub fn peak(b: &[f32]) -> f32 { b.iter().fold(0.0, |m, x| m.max(x.abs())) }
pub fn rms(b: &[f32]) -> f32 { (b.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / b.len().max(1) as f64).sqrt() as f32 }
/// Loudest 50 ms window: a decent stand-in for perceived loudness of short cues.
pub fn loudness(b: &[f32]) -> f32 { let w = frames(0.05); let mut m = 0.0f32; let mut i = 0; while i < b.len() { let s = &b[i..(i + w).min(b.len())]; m = m.max((s.iter().map(|x| x * x).sum::<f32>() / w as f32).sqrt()); i += w / 2; } m }

/// Common finishing for one-shots: room, no DC, no harsh top, loudness target, faded edges.
pub fn finish(mut b: Buf, level: f32, top: f32, room: f32) -> Buf {
    if room > 0.0 {
        let mut rv = Reverb::new(0.7, 0.9, 0.45);
        b.resize(b.len() + frames(0.8), 0.0);
        for x in &mut b { let (l, r) = rv.run(*x, *x); *x += room * (l + r); }
    }
    highpass(&mut b, 32.0);
    lowpass(&mut b, top);
    // drop an inaudible tail
    let floor = peak(&b) * 0.0012;
    let end = b.iter().rposition(|x| x.abs() > floor).unwrap_or(0) + 1;
    b.truncate((end + frames(0.02)).min(b.len()));
    let g = (level / loudness(&b).max(1e-6)).min(0.85 / peak(&b).max(1e-6));
    let (len, fi, fo) = (b.len(), frames(0.0015), frames(0.015).min(b.len() / 3));
    for (i, x) in b.iter_mut().enumerate() { *x *= g * (i as f32 / fi as f32).min(1.0) * ((len - 1 - i) as f32 / fo as f32).min(1.0); }
    b
}

pub fn to_i16(x: f32) -> i16 { (x.clamp(-1.0, 1.0) * 32_767.0).round() as i16 }
/// 16-bit mono PCM WAV.
pub fn wav(b: &[f32]) -> Vec<u8> {
    let n = b.len() as u32 * 2;
    let mut o = Vec::with_capacity(44 + n as usize);
    o.extend(b"RIFF"); o.extend((36 + n).to_le_bytes()); o.extend(b"WAVEfmt "); o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes()); o.extend(1u16.to_le_bytes()); o.extend(RATE.to_le_bytes()); o.extend((RATE * 2).to_le_bytes());
    o.extend(2u16.to_le_bytes()); o.extend(16u16.to_le_bytes()); o.extend(b"data"); o.extend(n.to_le_bytes());
    for x in b { o.extend(to_i16(*x).to_le_bytes()); }
    o
}
