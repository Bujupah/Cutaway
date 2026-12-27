//! The score. Each theme is one written tune over one chord chart, arranged twice: for 1924 (harp, music box, celesta) and
//! for 1994 (analogue pads, FM electric piano, soft pulse). Both arrangements share tempo, key and length to the sample, so
//! they can be cross-faded at any moment. Everything is written into a circular buffer: tails wrap, so loops have no seam.
use super::dsp::*;
use std::{f32::consts::{FRAC_PI_2, PI, TAU}, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Theme { Menu, Study, Tower, Observatory, Victory }
impl Theme { #[cfg(test)] pub const ALL: [Theme; 5] = [Theme::Menu, Theme::Study, Theme::Tower, Theme::Observatory, Theme::Victory]; }

/// Finished loops. Index 0 is 1924, 1 is 1994. Music is interleaved stereo; ambience is mono and a whole fraction as long.
#[derive(Clone)]
pub struct Track { pub music: [Arc<[i16]>; 2], pub amb: [Arc<[i16]>; 2] }

struct Score { bpm: f32, /// beats per bar
    meter: usize, chords: &'static str, tune: &'static str, /// ambience length in beats
    amb: usize, /// lowest note of the chord voicing
    floor: i32 }

fn score(t: Theme) -> Score { match t {
    // G major waltz with a borrowed minor wink
    Theme::Menu => Score { bpm: 88.0, meter: 3, amb: 12, floor: 57,
        chords: "G Em C D7 G B7 C D7  Em B7 C G Am Cm G/D D7  G Em C D7 G Cm G G",
        tune: "D5 G5:.5 A5:.5 B5 | G5:2 E5 | E5 G5:.5 A5:.5 C6 | A5:2 F#5 | D5 G5:.5 A5:.5 B5 | D#6:1.5 B5:.5 F#5 | E6 D6:.5 C6:.5 G5 | A5:2 - |
               B5 G5 E5 | A5 F#5 D#5 | E5:.5 G5:.5 C6 B5 | D5:2 - | C6 A5 E5 | Eb5:.5 G5:.5 C6 Eb6 | D6:1.5 B5:.5 G5 | F#5 A5 C6 |
               B5 G5:.5 A5:.5 B5 | G5:2 E5 | E5 G5:.5 A5:.5 C6 | A5:2 F#5 | D5 G5 B5 | C6 G5:.5 Eb5:.5 C5 | D5 F#5:.5 A5:.5 G5 | G5:2 -" },
    // D minor, dusty and curious
    Theme::Study => Score { bpm: 76.0, meter: 3, amb: 12, floor: 55,
        chords: "Dm Bbmaj7 Gm6 A7 Dm F Em7b5 A7  Fmaj7 C/E Gm Dm Bb F Em7b5 A7  Dm Bbmaj7 Gm6 A7 Bb C Dm Dm",
        tune: "A5 D5:.5 E5:.5 F5 | A5:1.5 F5:.5 D5 | Bb4 D5:.5 E5:.5 G5 | C#5:2 - | A5 D5:.5 E5:.5 F5 | C6:1.5 A5:.5 F5 | G5 Bb5:.5 G5:.5 E5 | A5:2 - |
               C6 A5 E5 | G5:2 E5 | Bb5 G5 D5 | F5:2 - | D5:.5 F5:.5 Bb5 A5 | A5 G5:.5 F5:.5 C5 | E5 G5 Bb5 | A5 G5:.5 E5:.5 C#5 |
               A5 D5:.5 E5:.5 F5 | A5:1.5 F5:.5 D5 | Bb4 D5:.5 E5:.5 G5 | C#5:2 - | D5:.5 F5:.5 Bb5 D6 | C6:1.5 G5:.5 E5 | D5:2 A4 | D5 -:2" },
    // E minor clockwork, with rests where a gear is missing
    Theme::Tower => Score { bpm: 80.0, meter: 4, amb: 16, floor: 55,
        chords: "Em G/D C B7 Em Am F#m7b5 B7  G D C B7  Em G/D C B7 Am C B7 Em",
        tune: "E5:.5 G5:.5 B5 -:.5 A5:.5 G5 | F#5:.5 G5:.5 D5 -:2 | E5:.5 G5:.5 C6 -:.5 B5:.5 G5 | F#5:1.5 D#5:.5 B4:2 |
               E5:.5 G5:.5 B5 -:.5 E6:.5 D6 | C6 A5:.5 B5:.5 C6 - | A5:.5 G5:.5 F#5 E5 C5 | D#5 F#5 B5 - |
               D6:1.5 B5:.5 G5 - | A5:1.5 F#5:.5 D5 - | G5 E5:.5 G5:.5 C6 E6 | D#6:2 B5 - |
               E5:.5 G5:.5 B5 -:.5 A5:.5 G5 | F#5:.5 G5:.5 D5 -:2 | E5:.5 G5:.5 C6 -:.5 B5:.5 G5 | F#5:1.5 D#5:.5 B4:2 |
               C6 B5:.5 A5:.5 E5 - | G5 E5:.5 D5:.5 C5 - | D#5 F#5 A5 F#5 | E5:2 -:2" },
    // A lydian, weightless
    Theme::Observatory => Score { bpm: 66.0, meter: 4, amb: 16, floor: 56,
        chords: "Amaj7 B/A Amaj7 B/A F#m7 G#m7 Dmaj7 E  C#m7 B Amaj7 G#m7 F#m7 G#m7 Amaj7 B/A",
        tune: "E5:2 G#5 C#6 | D#6:2 B5:2 | C#6 B5 G#5 E5 | F#5:3 - | A5 C#6 E6:2 | D#6 B5 G#5:2 | F#5 A5 C#6:2 | B5:3 - |
               E6:1.5 D#6:.5 C#6 G#5 | F#5:2 B5 D#6 | C#6:2 A5 E5 | D#5:3 - | E5 F#5 A5 C#6 | B5:2 G#5:2 | C#6 B5 G#5 E5 | D#5:2 -:2" },
    // D major, golden
    Theme::Victory => Score { bpm: 96.0, meter: 4, amb: 16, floor: 57,
        chords: "D A/C# Bm G D/F# G Em7 A  Bm F#m G D Em D/F# G A  G A D D",
        tune: "D5 F#5 A5:1.5 F#5:.5 | E5:3 C#5 | D5 F#5 B5:1.5 A5:.5 | G5:3 - | A5 D6 F#6:1.5 E6:.5 | D6:2 B5:2 | G5 B5 D6 E6 | C#6:3 - |
               D6:1.5 C#6:.5 B5 F#5 | A5:2 C#6:2 | B5:1.5 A5:.5 G5 D5 | F#5:3 - | G5 A5:.5 G5:.5 E5 B5 | A5:2 F#5 D5 | G5 B5 D6 G6 | E6:2 C#6 A5 |
               B5 D6 G6 F#6 | E6:1.5 D6:.5 C#6 E6 | D6:3 A5 | F#5 A5 D6 -" },
} }

/// "F#" -> semitone and the unread rest.
fn letter(s: &str) -> (i32, &str) {
    let n = match s.as_bytes()[0] { b'C' => 0, b'D' => 2, b'E' => 4, b'F' => 5, b'G' => 7, b'A' => 9, _ => 11 };
    match s.as_bytes().get(1) { Some(b'#') => (n + 1, &s[2..]), Some(b'b') => (n - 1, &s[2..]), _ => (n, &s[1..]) }
}
struct Chord { bass: i32, tones: Vec<i32> }
fn chord(s: &str) -> Chord {
    let (body, bass) = s.split_once('/').map_or((s, None), |(a, b)| (a, Some(letter(b).0)));
    let (root, kind) = letter(body);
    let steps: &[i32] = match kind { "" => &[0, 4, 7], "m" => &[0, 3, 7], "7" => &[0, 4, 7, 10], "maj7" => &[0, 4, 7, 11], "m7" => &[0, 3, 7, 10], "m6" => &[0, 3, 7, 9], "m7b5" => &[0, 3, 6, 10], k => panic!("chord {k}") };
    Chord { bass: bass.unwrap_or(root).rem_euclid(12), tones: steps.iter().map(|i| (root + i).rem_euclid(12)).collect() }
}
impl Chord {
    /// Four notes, each chord tone in the octave above `floor`: neighbours then move by small steps on their own.
    fn voicing(&self, floor: i32) -> Vec<i32> {
        let mut v: Vec<i32> = self.tones.iter().map(|t| floor + (t - floor).rem_euclid(12)).collect();
        v.sort();
        if v.len() == 3 { v.push(v[0] + 12); }
        v
    }
}
struct Note { beat: f32, len: f32, midi: i32 }
fn tune(s: &str) -> (Vec<Note>, f32) {
    let (mut out, mut beat) = (vec![], 0.0);
    for tok in s.split_whitespace().filter(|t| *t != "|") {
        let (n, len) = tok.split_once(':').map_or((tok, 1.0), |(n, l)| (n, l.parse().unwrap()));
        if n != "-" { let (p, oct) = letter(n); out.push(Note { beat, len, midi: p + 12 * (oct.parse::<i32>().unwrap() + 1) }); }
        beat += len;
    }
    (out, beat)
}

/// Circular stereo canvas.
struct Loop { l: Buf, r: Buf, spb: usize }
impl Loop {
    fn new(beats: usize, spb: usize) -> Self { Self { l: vec![0.0; beats * spb], r: vec![0.0; beats * spb], spb } }
    /// `pan` -1..1. `late` in seconds may be negative.
    fn put(&mut self, src: &[f32], beat: f32, late: f32, gain: f32, pan: f32) {
        let n = self.l.len();
        let mut i = ((beat * self.spb as f32 + late * SR) as i64).rem_euclid(n as i64) as usize;
        let a = (pan + 1.0) * PI / 4.0; let (gl, gr) = (gain * a.cos(), gain * a.sin());
        for s in src { self.l[i] += s * gl; self.r[i] += s * gr; i += 1; if i == n { i = 0; } }
    }
    /// Reverb, tone and level. Filters run around the loop once more before being recorded, so their state matches at the seam.
    fn master(self, wet: f32, size: f32, t60: f32, top: f32, level: f32) -> Arc<[i16]> {
        let n = self.l.len(); let warm = frames(9.0).min(n);
        let mut rv = Reverb::new(size, t60, 0.45);
        let mut f = [Svf::new(top, 0.707), Svf::new(top, 0.707), Svf::new(38.0, 0.707), Svf::new(38.0, 0.707)];
        let mut out = Vec::with_capacity(n * 2);
        for (k, i) in (n - warm..n).chain(0..n).enumerate() {
            let (wl, wr) = rv.run(self.l[i], self.r[i]);
            let l = self.l[i] + wet * wl; let r = self.r[i] + wet * wr;
            let l = f[0].run(l).lp; let l = f[2].run(l).hp; let r = f[1].run(r).lp; let r = f[3].run(r).hp;
            if k >= warm { out.push(l); out.push(r); }
        }
        let g = (level / rms(&out)).min(0.8 / peak(&out));
        out.iter().map(|x| to_i16(x * g)).collect()
    }
}

// ---- instruments ----
fn music_box(f: f32) -> Buf { let k = (700.0 / f).sqrt(); partials(1.9 * k, f, &[(1.0, 1.0, 1.7 * k), (2.0, 0.16, 0.9), (3.01, 0.05, 0.5), (5.4, 0.07, 0.16)]) }
fn celesta(f: f32) -> Buf { partials(2.4, f, &[(1.0, 1.0, 2.2), (2.0, 0.08, 1.2), (4.0, 0.12, 0.45)]) }
/// FM electric piano: a mellow tine over a sine body.
fn e_piano(f: f32, secs: f32, vel: f32) -> Buf {
    let (w, tau) = (TAU * f, 0.9 * (300.0 / f).sqrt());
    synth(secs + 0.25, |t| {
        let m = (w * t).sin() * vel * 1.3 * (-t / (tau * 0.45)).exp() + (w * 7.0 * t).sin() * 0.12 * vel * (-t / 0.05).exp();
        (w * t + m).sin() * hit(t, 0.004, tau) * (1.0 - ramp(secs, secs + 0.25, t))
    })
}
/// Slow detuned saws through a breathing filter. Returns left and right.
fn pad(notes: &[i32], secs: f32, cut: f32, seed: u32) -> (Buf, Buf) {
    let mut r = Rng::new(seed);
    let tail = 1.6; let n = frames(secs + tail);
    let (mut l, mut rr) = (vec![0.0; n], vec![0.0; n]);
    for &m in notes {
        for (side, cents) in [(0, -6.0), (1, 5.0), (0, 2.5), (1, -2.0)] {
            let f = midi(m as f32 + cents / 100.0); let mut o = Osc(r.f());
            for x in if side == 0 { &mut l } else { &mut rr } { *x += o.saw(f); }
        }
    }
    for (b, ph) in [(&mut l, 0.0), (&mut rr, 0.9)] {
        let mut s = Svf::new(cut, 0.8);
        for (i, x) in b.iter_mut().enumerate() {
            let t = i as f32 / SR;
            if i & 31 == 0 { s.set(cut * (0.75 + 0.35 * (PI * t / (secs + tail)).sin() + 0.12 * (t * 1.7 + ph).sin()), 0.8); }
            let e = ramp(0.0, 1.1, t) * (1.0 - ramp(secs - 0.1, secs + tail, t));
            *x = s.run(*x).lp * e / notes.len() as f32;
        }
    }
    (l, rr)
}
/// Warm horn section note for the finale.
fn horns(f: f32, secs: f32) -> Buf {
    let (mut a, mut b, mut s) = (Osc(0.0), Osc(0.4), Svf::new(500.0, 0.75));
    let mut i = 0u32;
    synth(secs + 0.3, |t| { let e = gate(t, 0.0, secs + 0.3, 0.16); if i & 31 == 0 { s.set(280.0 + 1300.0 * e, 0.75); } i += 1; s.run(a.saw(f) + b.saw(f * 1.003)).lp * e * 0.5 })
}

fn arrange_1924(t: Theme, sc: &Score, chords: &[Chord], notes: &[Note], spb: usize) -> Loop {
    let mut lp = Loop::new(chords.len() * sc.meter, spb);
    let r = &mut Rng::new(1924 + t as u32);
    let beat = spb as f32 / SR;
    for (i, c) in chords.iter().enumerate() {
        let at = (i * sc.meter) as f32; let v = c.voicing(sc.floor); let bass = 36 + (c.bass - 36i32).rem_euclid(12);
        // (beat, note, velocity); every other bar thins out so the harp breathes
        let pat: Vec<(f32, i32, f32)> = match (t, i % 2) {
            (Theme::Tower, _) => vec![(0.0, bass, 1.0), (1.0, v[0], 0.45), (1.0, v[2], 0.4), (2.0, bass + if i % 4 == 3 { 0 } else { 7 }, 0.6), (2.5, v[1], 0.28), (3.0, v[1], 0.42), (3.0, v[3], 0.36)],
            (Theme::Observatory, 0) => vec![(0.0, bass, 0.9), (0.5, v[0], 0.4), (1.0, v[1], 0.45), (1.5, v[2], 0.5), (2.0, v[3], 0.55), (2.5, v[2] + 12, 0.35), (3.0, v[3], 0.35), (3.5, v[1], 0.3)],
            (Theme::Observatory, _) => vec![(0.0, bass, 0.85), (0.5, v[1], 0.4), (1.0, v[2], 0.45), (2.0, v[3], 0.45), (2.5, bass + 12, 0.5), (3.0, v[0] + 12, 0.42), (3.5, v[2], 0.4)],
            (Theme::Victory, _) => vec![(0.0, bass, 1.0), (0.5, v[0], 0.4), (1.0, v[1], 0.5), (1.5, v[2], 0.5), (2.0, bass + 12, 0.6), (2.5, v[2], 0.45), (3.0, v[3], 0.5), (3.5, v[1], 0.35)],
            (_, 0) => vec![(0.0, bass, 0.95), (1.0, v[0], 0.42), (1.5, v[1], 0.38), (2.0, v[2], 0.46), (2.5, v[3], 0.32)],
            _ => vec![(0.0, bass, 0.85), (1.0, v[1], 0.42), (1.0, v[2], 0.36), (2.0, v[0], 0.34), (2.0, v[3], 0.36)],
        };
        for (b, m, vel) in pat {
            let f = midi(m as f32); let short = t == Theme::Tower && m >= sc.floor;
            let s = pluck(r, f, if short { 0.7 } else { 2.6 }, 0.16 + 0.24 * vel, if short { 0.6 } else { 4.2 * (150.0 / f).powf(0.35) });
            lp.put(&s, at + b, r.bi() * 0.008, 0.22 * vel * r.range(0.9, 1.05), ((m - 60) as f32 / 40.0).clamp(-0.45, 0.45));
        }
    }
    let bars = chords.len();
    for n in notes {
        let bar = n.beat as usize / sc.meter; let mid = bar >= bars / 3 && bar < bars * 2 / 3; let f = midi(n.midi as f32);
        let accent = if n.beat.fract() == 0.0 { 1.0 } else { 0.8 } * r.range(0.88, 1.04);
        let late = r.bi() * 0.007 + 0.004;
        let (s, g) = if mid || t == Theme::Observatory { (celesta(f), 0.16) } else { (music_box(f), 0.16) };
        lp.put(&s, n.beat, late, g * accent, 0.18);
        if mid || t == Theme::Victory { lp.put(&celesta(f * 0.5), n.beat, late, 0.05 * accent, -0.2); }
        // a grace note now and then: the mechanism is old
        if n.len >= 2.0 && n.beat as usize % 4 == 0 { lp.put(&music_box(f * 2.0), n.beat + 1.0, 0.0, 0.028, -0.35); }
    }
    if t == Theme::Victory { sections(&mut lp, sc, chords, beat, 0.10); }
    lp
}

fn sections(lp: &mut Loop, sc: &Score, chords: &[Chord], beat: f32, gain: f32) {
    for (i, c) in chords.iter().enumerate() { for (k, m) in c.voicing(sc.floor - 7).into_iter().take(3).enumerate() {
        lp.put(&horns(midi(m as f32), sc.meter as f32 * beat - 0.15), (i * sc.meter) as f32, 0.0, gain, [-0.5, 0.1, 0.5][k]);
    } }
}

fn arrange_1994(t: Theme, sc: &Score, chords: &[Chord], notes: &[Note], spb: usize) -> Loop {
    let mut lp = Loop::new(chords.len() * sc.meter, spb);
    let r = &mut Rng::new(1994 + t as u32);
    let beat = spb as f32 / SR; let bar = sc.meter as f32 * beat;
    let cut = match t { Theme::Study => 850.0, Theme::Tower => 760.0, Theme::Observatory => 1100.0, _ => 1000.0 };
    for (i, c) in chords.iter().enumerate() {
        let at = (i * sc.meter) as f32; let v = c.voicing(sc.floor); let bass = 36 + (c.bass - 36i32).rem_euclid(12);
        let mut low = v.clone(); low.push(bass + 12);
        let (l, rr) = pad(&low, bar, cut, i as u32 * 7 + 1);
        lp.put(&l, at, 0.0, 0.34, -0.7); lp.put(&rr, at, 0.0, 0.34, 0.7);
        // round bass, then a muffled heartbeat of eighths
        for h in 0..sc.meter * 2 {
            let strong = h == 0; let f = midi((bass + if h % 4 == 3 { 12 } else { 0 }) as f32);
            let (mut o, mut s) = (Osc::default(), Svf::new(if strong { 420.0 } else { 300.0 }, 0.9));
            let n = synth(if strong { 0.9 } else { 0.3 }, |t| s.run(o.pulse(f, 0.42)).lp * hit(t, 0.008, if strong { 0.3 } else { 0.07 }) * (1.0 - ramp(0.2, 0.3, t * if strong { 0.33 } else { 1.0 })));
            lp.put(&n, at + h as f32 * 0.5, 0.0, if strong { 0.20 } else { 0.075 }, 0.0);
        }
        // sparse electric piano comping, off the beat
        let comp: &[(f32, f32)] = if sc.meter == 3 { if i % 2 == 0 { &[(1.5, 1.2)] } else { &[(1.0, 0.6), (2.5, 0.4)] } } else if i % 2 == 0 { &[(1.5, 1.5)] } else { &[(0.5, 0.5), (2.5, 1.0)] };
        for &(b, len) in comp { for &m in &v[1..] { lp.put(&e_piano(midi(m as f32), len * beat, 0.5), at + b, r.bi() * 0.006, 0.05, (m - 64) as f32 / 24.0); } }
    }
    // the same tune, remembered more simply and an octave lower, with a tape-style echo
    for n in notes {
        if n.len < 1.0 && n.beat.fract() != 0.0 { continue; }
        let s = e_piano(midi((n.midi - 12) as f32), n.len.max(1.0) * beat, 0.8); let late = r.bi() * 0.008;
        lp.put(&s, n.beat, late, 0.19, -0.12);
        lp.put(&s, n.beat + 0.75, late, 0.040, 0.5); lp.put(&s, n.beat + 1.5, late, 0.016, -0.5);
    }
    lp
}

/// Mono noise that loops: the overhang is cross-faded back into the start.
fn loop_noise(n: usize, r: &mut Rng, lo: f32, hi: f32) -> Buf {
    let x = frames(0.5);
    let mut b: Buf = (0..n + x).map(|_| r.bi()).collect();
    highpass(&mut b, lo); lowpass(&mut b, hi);
    for i in 0..x { let k = i as f32 / x as f32 * FRAC_PI_2; b[i] = b[i] * k.sin() + b[n + i] * k.cos(); }
    b.truncate(n); b
}
/// Room tone. 1924: clockwork and hearth, on the beat of the music. 1994: mains hum, fans and strip lights.
fn ambience(t: Theme, sc: &Score, spb: usize) -> [Arc<[i16]>; 2] {
    let n = sc.amb * spb; let secs = n as f32 / SR; let r = &mut Rng::new(77 + t as u32);
    let whole = |f: f32| (f * secs).round() / secs; // frequency that fits the loop
    let mut a = loop_noise(n, r, 60.0, 260.0);
    let (w1, w2) = (whole(0.1), whole(0.23));
    for (i, x) in a.iter_mut().enumerate() { let s = i as f32 / SR; *x *= 0.05 * (1.0 + 0.5 * (TAU * w1 * s).sin() + 0.3 * (TAU * w2 * s).sin()); }
    let mut put = |b: &[f32], at: usize, g: f32| for (k, x) in b.iter().enumerate() { let i = (at + k) % n; a[i] += x * g; };
    let (tick_f, step, g) = match t { Theme::Tower => (210.0, 1, 0.05), Theme::Study | Theme::Menu => (560.0, 1, 0.028), _ => (480.0, 2, 0.014) };
    if t != Theme::Victory { for i in (0..sc.amb).step_by(step) { let f = tick_f * if (i / step) % 2 == 0 { 1.0 } else { 0.84 }; put(&modes(0.16, &[(f, 1.0, 0.09), (f * 2.7, 0.5, 0.05), (f * 4.6, 0.25, 0.03)]), i * spb, g); } }
    if matches!(t, Theme::Study | Theme::Menu) { for _ in 0..(secs * 2.2) as usize { let c = r.range(700.0, 2000.0); let b = tap(r, 0.018, c, 1.2); put(&b, (r.f() * n as f32) as usize, r.range(0.02, 0.09)); } }
    if t == Theme::Victory { let mut b = super::sfx::render(crate::sim::Sfx::Birdsong); lowpass(&mut b, 4500.0); put(&b, spb, 0.35); put(&b, spb * 9, 0.22); }
    let mut b = loop_noise(n, r, 180.0, 700.0);
    let hum: Vec<(f32, f32)> = [(100.0, 1.0), (200.0, 0.5), (300.0, 0.22), (500.0, 0.08), (50.0, 0.4)].iter().map(|&(f, g)| (whole(f), g)).collect();
    let slow = whole(0.17); let vic = if t == Theme::Victory { 0.25 } else { 1.0 };
    for (i, x) in b.iter_mut().enumerate() {
        let s = i as f64 / SR as f64; let wob = 1.0 + 0.2 * (TAU * slow * s as f32).sin();
        let h: f32 = hum.iter().map(|&(f, g)| g * ((s * f as f64).fract() as f32 * TAU).sin()).sum();
        *x = (*x * 0.035 + h * 0.011) * wob * vic;
    }
    [a, b].map(|v| v.iter().map(|x| to_i16(*x)).collect())
}

pub fn render(t: Theme) -> Track {
    let sc = score(t);
    let spb = (60.0 / sc.bpm * SR).round() as usize;
    let chords: Vec<Chord> = sc.chords.split_whitespace().map(chord).collect();
    let (notes, _) = tune(sc.tune);
    let old = arrange_1924(t, &sc, &chords, &notes, spb);
    let mut new = arrange_1994(t, &sc, &chords, &notes, spb);
    if t == Theme::Victory { sections(&mut new, &sc, &chords, spb as f32 / SR, 0.07); }
    let (wet, size, t60) = match t { Theme::Study => (0.30, 1.0, 1.6), Theme::Tower => (0.36, 1.25, 2.3), Theme::Observatory => (0.45, 1.4, 3.0), _ => (0.34, 1.1, 2.0) };
    let (a, b) = if matches!(t, Theme::Menu | Theme::Victory) { // both eras at once
        let mut both = old; let k = if t == Theme::Menu { 0.45 } else { 0.5 };
        for (x, y) in both.l.iter_mut().zip(&new.l) { *x += y * k; } for (x, y) in both.r.iter_mut().zip(&new.r) { *x += y * k; }
        let m = both.master(wet, size, t60, 7000.0, 0.10); (m.clone(), m)
    } else { (old.master(wet, size, t60, 7500.0, 0.085), new.master(wet, size, t60, 5500.0, 0.085)) };
    Track { music: [a, b], amb: ambience(t, &sc, spb) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scores_add_up() {
        for t in Theme::ALL {
            let s = score(t);
            let bars = s.chords.split_whitespace().count();
            for (i, b) in s.tune.split('|').enumerate() { assert!((tune(b).1 - s.meter as f32).abs() < 1e-3, "{t:?} bar {} has {} beats", i + 1, tune(b).1); }
            assert_eq!(tune(s.tune).1 as usize, bars * s.meter, "{t:?}");
            assert_eq!(bars * s.meter % s.amb, 0);
            let secs = (bars * s.meter) as f32 * 60.0 / s.bpm; assert!((45.0..75.0).contains(&secs), "{t:?} {secs}");
            // no strong-beat tune note may rub a semitone against the chord below it unless it belongs to the chord
            for n in tune(s.tune).0 { if n.beat.fract() == 0.0 && n.len >= 1.5 { let c = chord(s.chords.split_whitespace().nth(n.beat as usize / s.meter).unwrap()); let p = n.midi.rem_euclid(12); assert!(c.tones.contains(&p) || !c.tones.contains(&((p + 11) % 12)), "{t:?} beat {}", n.beat); } }
        }
    }
}
