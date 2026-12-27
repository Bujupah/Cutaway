//! One recipe per `Sfx`. Pitched cues lean on A, B and E, which fit the key of every chapter's music.
use super::{dsp::*, voice};
use crate::sim::Sfx;

pub const ALL: [Sfx; 56] = { use Sfx::*; [
    UiHover, UiClick, UiBack, PingLook, PingPress, PingWait, PingCode, WoodSlide, Clunk, GearTurn, Lever, Switch, Sputter, Success, Solve, ItemGet,
    MatchStrike, Bellows, Steam, PowerUp, Printer, Keys, Floppy, Crt, Tick, ClockChime, Wipe, ChessMove, Fizz, Pour, ToothPlink, BellShort, BellLong,
    Beep, BeepLong, Tube, Lens, Peck, Coo, PhoneRing, PhonePick, ErrorTone, VaultPress, VaultOpen, Honk, SlideWhistle, Clang, Boing, Thump, PartyHorn,
    PaperSlap, Fanfare, Babble, Alarm, Birdsong, Buzz] };

/// How far a cue's pitch may wander between repeats (musical and coded cues stay exact).
pub fn wander(s: Sfx) -> f32 { use Sfx::*; match s {
    Success | Solve | PingLook | PingPress | PingWait | PingCode | BellShort | BellLong | Beep | BeepLong | ClockChime | Fanfare | Alarm | PhoneRing | ErrorTone | Buzz => 0.0,
    Honk | Boing | Coo | PartyHorn | Sputter | SlideWhistle => 0.07,
    _ => 0.04 } }

const E5: f32 = 659.26; const A5: f32 = 880.0; const B5: f32 = 987.77; const E6: f32 = 1318.51;

/// Celesta-like bar.
fn bar(f: f32, secs: f32) -> Buf { partials(secs, f, &[(1.0, 1.0, secs), (2.0, 0.10, secs * 0.6), (4.0, 0.14, secs * 0.25), (6.8, 0.03, 0.12)]) }
/// Cast bell with the usual hum, prime, tierce, quint and nominal.
fn bell(f: f32, secs: f32) -> Buf {
    partials(secs, f, &[(0.5, 0.55, secs), (1.0, 0.7, secs * 0.8), (1.003, 0.3, secs * 0.8), (1.19, 0.55, secs * 0.6), (1.5, 0.3, secs * 0.45), (2.0, 0.8, secs * 0.45), (2.006, 0.3, secs * 0.4), (2.52, 0.22, secs * 0.25), (3.01, 0.2, secs * 0.2), (4.1, 0.12, secs * 0.12)])
}
/// Wooden body: low modes plus a contact tap.
fn wood(r: &mut Rng, f: f32, hard: f32) -> Buf {
    let mut b = modes(0.28, &[(f, 1.0, 0.16), (f * 2.3, 0.55, 0.10), (f * 3.9, 0.3, 0.06), (f * 5.6, 0.14, 0.04)]);
    add(&mut b, &tap(r, 0.03, f * 5.0, 0.8), 0.0, hard);
    b
}
/// Heavy iron or furniture.
fn heavy(r: &mut Rng, f: f32) -> Buf {
    let mut b = modes(0.7, &[(f, 1.0, 0.38), (f * 1.62, 0.7, 0.3), (f * 2.7, 0.45, 0.22), (f * 4.9, 0.25, 0.14), (f * 8.3, 0.12, 0.08)]);
    add(&mut b, &tap(r, 0.08, 420.0, 0.6), 0.0, 1.3);
    b
}
/// Small brass or steel part.
fn metal(r: &mut Rng, f: f32, ring: f32) -> Buf {
    let mut b = modes(ring * 1.2, &[(f, 1.0, ring), (f * 1.58, 0.6, ring * 0.8), (f * 2.41, 0.45, ring * 0.6), (f * 3.36, 0.22, ring * 0.4), (f * 0.51, 0.4, ring * 0.7)]);
    add(&mut b, &tap(r, 0.02, 2600.0, 0.8), 0.0, 0.7);
    b
}
fn ratchet(r: &mut Rng, out: &mut Buf, times: &[f32], f: f32, gain: f32) {
    for &t in times { let k = r.range(0.95, 1.06); add(out, &metal(r, f * k, 0.07), t, gain * r.range(0.75, 1.0)); add(out, &wood(r, f * 0.32, 0.3), t, gain * 0.5); }
}
/// Reed through a horn: buzzy source, three formants, a little rasp. Pitch and loudness are functions of time.
fn horn(r: &mut Rng, secs: f32, formants: [(f32, f32, f32); 3], rasp: f32, pitch: impl Fn(f32) -> f32, amp: impl Fn(f32) -> f32) -> Buf {
    let mut o = Osc::default();
    let mut fs = formants.map(|(f, q, _)| Svf::new(f, q));
    let mut slow = 0.0;
    synth(secs, |t| {
        slow += 0.02 * (r.bi() - slow);
        let a = amp(t);
        let src = o.pulse(pitch(t) * (1.0 + slow * rasp), 0.3) + r.bi() * rasp * 0.35;
        let x = (src * (0.5 + a)).tanh();
        let y: f32 = fs.iter_mut().zip(&formants).map(|(f, p)| f.run(x).bp * p.2).sum();
        (y * 1.6).tanh() * a
    })
}
/// Noise swept through a band-pass; `f` returns (centre, amplitude).
fn wind(r: &mut Rng, secs: f32, q: f32, f: impl Fn(f32) -> (f32, f32)) -> Buf {
    let mut s = Svf::new(500.0, q);
    let mut i = 0u32; let mut a = 0.0;
    synth(secs, |t| { if i & 15 == 0 { let (c, g) = f(t); s.set(c, q); a = g; } i += 1; s.run(r.bi()).bp * a })
}
fn beep(secs: f32) -> Buf { let (mut a, mut b) = (Osc::default(), Osc::default()); synth(secs + 0.02, |t| (a.sine(698.0) + 0.12 * b.sine(2094.0)) * gate(t, 0.0, secs, 0.008)) }
/// Two brass gongs struck by a trembling hammer.
fn phone_burst(r: &mut Rng, out: &mut Buf, at: f32) {
    for i in 0..10 { let f = if i % 2 == 0 { 1046.0 } else { 1318.5 }; let b = modes(0.7, &[(f, 1.0, 0.6), (f * 2.02, 0.4, 0.35), (f * 2.74, 0.3, 0.25), (f * 0.5, 0.2, 0.3)]); add(out, &b, at + i as f32 * 0.042, r.range(0.8, 1.0)); }
}
/// Synth brass note.
fn brass(f: f32, secs: f32) -> Buf {
    let mut o = [Osc(0.0), Osc(0.31), Osc(0.67)];
    let mut s = Svf::new(600.0, 0.8);
    let mut i = 0u32;
    synth(secs, |t| {
        let e = gate(t, 0.0, secs, 0.035) * (0.75 + 0.25 * hit(t, 0.03, 0.12));
        if i & 15 == 0 { s.set(300.0 + 2600.0 * e * (0.6 + 0.4 * hit(t, 0.03, 0.2)), 0.8); } i += 1;
        let v = 1.0 + 0.004 * ramp(0.2, 0.6, t) * (t * 33.0).sin();
        let x = o[0].saw(f * v) + o[1].saw(f * 1.004 * v) + o[2].saw(f * 0.996 * v);
        s.run(x).lp * e * 0.33
    })
}

/// Raw recipe plus finishing: loudness, top cut-off, room.
pub fn render(sfx: Sfx) -> Buf {
    use Sfx::*;
    let r = &mut Rng::new(sfx as u32 + 101);
    let mut b: Buf = Vec::new();
    let (level, top, room) = match sfx {
        UiHover => { b = modes(0.06, &[(784.0, 1.0, 0.05), (1568.0, 0.25, 0.03)]); (0.035, 5000.0, 0.0) }
        UiClick => { b = wood(r, 520.0, 0.5); (0.09, 6000.0, 0.0) }
        UiBack => { b = wood(r, 440.0, 0.4); add(&mut b, &wood(r, 330.0, 0.4), 0.07, 0.9); (0.09, 5000.0, 0.0) }
        PingLook => { add(&mut b, &bar(E5, 0.9), 0.0, 1.0); add(&mut b, &bar(B5, 1.1), 0.12, 1.0); (0.13, 7000.0, 0.15) }
        PingPress => { for i in 0..2 { add(&mut b, &bar(A5, 0.5), i as f32 * 0.13, 1.0); add(&mut b, &wood(r, 440.0, 0.3), i as f32 * 0.13, 0.4); } (0.13, 7000.0, 0.12) }
        PingWait => { add(&mut b, &bar(B5, 1.0), 0.0, 1.0); add(&mut b, &bar(E5, 1.4), 0.34, 1.0); (0.13, 6000.0, 0.18) }
        PingCode => { for (i, f) in [E5, A5, E5, B5].into_iter().enumerate() { add(&mut b, &bar(f, 0.6), i as f32 * 0.1, 1.0); } (0.13, 7000.0, 0.15) }
        WoodSlide => {
            let (mut grain, mut f1, mut f2, mut ph, mut j) = (0.0f32, Svf::new(260.0, 1.2), Svf::new(740.0, 2.5), Osc::default(), 0.0f32);
            let body = synth(0.95, |t| {
                j += 0.004 * (r.bi() - j);
                grain = (0.5 + 0.5 * ph.sine(34.0 + 22.0 * t + 200.0 * j)).powi(3); // stick-slip judder
                let x = r.bi() * (0.35 + grain);
                (f1.run(x).bp + 0.5 * f2.run(x).bp) * gate(t, 0.0, 0.92, 0.12)
            });
            add(&mut b, &body, 0.0, 0.7); add(&mut b, &heavy(r, 105.0), 0.88, 0.55);
            (0.17, 5000.0, 0.08) }
        Clunk => { b = heavy(r, 82.0); add(&mut b, &metal(r, 460.0, 0.16), 0.085, 0.3); add(&mut b, &heavy(r, 120.0), 0.1, 0.45); (0.26, 5000.0, 0.10) }
        GearTurn => { let ts = [0.0, 0.13, 0.25, 0.37, 0.50]; for (i, &t) in ts.iter().enumerate() { let f = if i % 2 == 0 { 520.0 } else { 610.0 }; let k = r.range(0.97, 1.03); add(&mut b, &metal(r, f * k, 0.22), t, 0.8); add(&mut b, &wood(r, 190.0, 0.4), t + 0.012, 0.7); }
            add(&mut b, &heavy(r, 130.0), 0.62, 0.7); (0.18, 6000.0, 0.10) }
        Lever => { ratchet(r, &mut b, &[0.0, 0.10, 0.19, 0.27, 0.34, 0.40], 880.0, 0.6); add(&mut b, &heavy(r, 95.0), 0.5, 1.1); add(&mut b, &metal(r, 420.0, 0.3), 0.5, 0.35); (0.23, 6000.0, 0.10) }
        Switch => { b = modes(0.12, &[(310.0, 1.0, 0.06), (930.0, 0.7, 0.04), (2100.0, 0.35, 0.025)]); add(&mut b, &tap(r, 0.02, 2400.0, 0.7), 0.0, 1.0); add(&mut b, &wood(r, 240.0, 0.8), 0.028, 0.9); (0.17, 7000.0, 0.03) }
        Sputter => {
            // a motor giving up: slowing, sagging puffs and one last apologetic pfft
            let (mut t0, mut gap, mut i) = (0.0, 0.052, 0);
            while i < 11 {
                let f = 128.0 - 6.0 * i as f32; let (mut o, mut s) = (Osc::default(), Svf::new(520.0, 1.6));
                let puff = synth(0.11, |t| s.run(o.pulse(f * (1.0 - 1.6 * t), 0.35) + 0.5 * r.bi()).lp * hit(t, 0.006, 0.026));
                add(&mut b, &puff, t0, 1.0 - 0.04 * i as f32); t0 += gap; gap *= 1.13; i += 1;
            }
            add(&mut b, &wind(r, 0.4, 1.3, |t| (1100.0 - 1500.0 * t, hit(t, 0.02, 0.10))), t0 + 0.03, 1.0);
            (0.19, 5000.0, 0.05) }
        Success => { for (i, f) in [A5, B5, E6].into_iter().enumerate() { add(&mut b, &bar(f, 1.3), i as f32 * 0.11, 0.9); add(&mut b, &bar(f * 0.5, 1.0), i as f32 * 0.11, 0.35); } (0.15, 7500.0, 0.22) }
        Solve => {
            for (i, f) in [E5 * 0.5, A5 * 0.5, B5 * 0.5, E5, A5, B5, E6].into_iter().enumerate() { let t = i as f32 * 0.085; add(&mut b, &bar(f, 1.9), t, 0.75); add(&mut b, &pluck(r, f * 0.5, 1.6, 0.6, 1.6), t, 0.3); }
            for f in [164.81, 246.94, 329.63, 440.0] { add(&mut b, &brass(f, 1.3), 0.6, 0.2); }
            for i in 0..6 { let f = E6 * [1.0, 1.5, 2.0][i % 3]; add(&mut b, &bar(f, 0.7), 0.75 + i as f32 * 0.09, 0.12); }
            (0.17, 7500.0, 0.25) }
        ItemGet => { for i in 0..7 { let f = r.range(2100.0, 3900.0); add(&mut b, &modes(0.3, &[(f, 1.0, 0.22), (f * 1.47, 0.4, 0.14)]), i as f32 * 0.045 + r.f() * 0.02, 0.2); } add(&mut b, &bar(B5, 0.8), 0.16, 0.8); add(&mut b, &bar(E6, 1.2), 0.28, 0.9); (0.13, 7500.0, 0.18) }
        MatchStrike => {
            add(&mut b, &wind(r, 0.24, 1.0, |t| (1500.0 + 6000.0 * t, ramp(0.0, 0.16, t) * (1.0 - ramp(0.19, 0.24, t)) * (0.6 + 0.4 * (t * 420.0).sin()))), 0.0, 0.7);
            add(&mut b, &wind(r, 1.2, 0.6, |t| (2300.0 * (-t * 2.2).exp() + 500.0, hit(t, 0.05, 0.28))), 0.2, 1.0);
            for _ in 0..16 { let t = 0.35 + r.f().powi(2) * 0.95; add(&mut b, &tap(r, 0.012, 1900.0, 1.0), t, 0.55); }
            (0.14, 6500.0, 0.05) }
        Bellows => {
            add(&mut b, &wind(r, 0.75, 1.4, |t| (330.0 + 420.0 * t, gate(t, 0.0, 0.72, 0.22) * (1.0 + 0.3 * (t * 90.0).sin()))), 0.0, 0.7);
            add(&mut b, &wind(r, 0.95, 1.0, |t| (820.0 - 420.0 * t, hit(t, 0.07, 0.32))), 0.72, 1.3);
            let mut o = Osc::default(); let mut f = Svf::new(700.0, 3.0);
            let creak = synth(0.5, |t| f.run(o.saw(62.0 + 40.0 * t)).bp * gate(t, 0.0, 0.45, 0.15)); // leather
            add(&mut b, &creak, 0.12, 0.35); add(&mut b, &wood(r, 150.0, 0.4), 0.7, 0.6);
            (0.16, 4500.0, 0.06) }
        Steam => {
            let mut hiss = wind(r, 1.6, 0.45, |t| (3400.0 - 900.0 * t, hit(t, 0.03, 0.42) * (1.0 + 0.25 * (t * 47.0).sin()))); highpass(&mut hiss, 700.0);
            add(&mut b, &hiss, 0.0, 1.0);
            let mut o = Osc::default(); add(&mut b, &synth(0.8, |t| o.sine(1150.0 + 160.0 * ramp(0.0, 0.2, t)) * gate(t, 0.0, 0.7, 0.2)), 0.05, 0.06); // valve whistle
            (0.12, 6500.0, 0.06) }
        PowerUp => {
            let (mut o, mut o2, mut s, mut i) = (Osc::default(), Osc::default(), Svf::new(200.0, 1.2), 0u32);
            add(&mut b, &metal(r, 300.0, 0.12), 0.0, 0.5);
            add(&mut b, &synth(1.9, |t| { let k = ramp(0.0, 1.3, t); if i & 15 == 0 { s.set(160.0 + 1100.0 * k * k, 1.2); } i += 1; (s.run(o.saw(lerp(41.2, 110.0, k))).lp + 0.16 * o2.sine(lerp(110.0, 880.0, k))) * gate(t, 0.0, 1.88, 0.3) }), 0.04, 0.8);
            add(&mut b, &heavy(r, 110.0), 1.32, 0.5); add(&mut b, &bar(A5, 0.7), 1.36, 0.25);
            (0.17, 6000.0, 0.06) }
        Printer => {
            for pass in 0..3 {
                let at = pass as f32 * 0.52; let up = pass % 2 == 0;
                let (mut p, mut f1, mut f2, mut col, mut on) = (Osc::default(), Svf::new(1500.0, 1.6), Svf::new(620.0, 2.0), -1, 0.0);
                let line = synth(0.40, |t| { // needles fire at a fixed rate, letters gate them
                    let c = (t / 0.017) as i32; if c != col { col = c; on = if r.f() < 0.2 { 0.0 } else { r.range(0.5, 1.0) }; }
                    let x = p.pulse(if up { 236.0 } else { 224.0 }, 0.18) + 0.5 * r.bi();
                    (f1.run(x).bp + 0.7 * f2.run(x).bp) * on * gate(t, 0.0, 0.4, 0.01) });
                add(&mut b, &line, at, 1.0);
                for i in 0..3 { add(&mut b, &wood(r, 260.0, 0.6), at + 0.43 + i as f32 * 0.022, 0.35); } // paper feed
            }
            (0.13, 5500.0, 0.03) }
        Keys => { let mut t = 0.0; for _ in 0..5 { let k = r.range(0.85, 1.2); add(&mut b, &wood(r, 430.0 * k, 0.8), t, r.range(0.6, 1.0)); add(&mut b, &tap(r, 0.015, 1900.0 * k, 1.0), t + 0.05, 0.35); t += r.range(0.075, 0.14); } (0.10, 6000.0, 0.0) }
        Floppy => {
            let (mut m, mut mf) = (Osc::default(), Svf::new(260.0, 1.0));
            add(&mut b, &synth(1.5, |t| mf.run(m.saw(60.0) + 0.6 * r.bi()).lp * gate(t, 0.0, 1.48, 0.12)), 0.0, 0.22);
            for (at, dur, f) in [(0.10, 0.16, 92.0), (0.32, 0.07, 148.0), (0.44, 0.07, 148.0), (0.60, 0.26, 116.0), (0.95, 0.05, 185.0), (1.04, 0.05, 185.0), (1.13, 0.2, 98.0)] {
                let (mut o, mut s) = (Osc::default(), Svf::new(900.0, 1.4));
                add(&mut b, &synth(dur + 0.03, |t| s.run(o.pulse(f, 0.4)).lp * gate(t, 0.0, dur + 0.02, 0.008)), at, 0.5); add(&mut b, &wood(r, 300.0, 0.6), at, 0.4);
            }
            (0.15, 5000.0, 0.03) }
        Crt => {
            let (mut h, mut w, mut s) = (Osc::default(), Osc::default(), Svf::new(420.0, 1.0));
            add(&mut b, &synth(1.4, |t| s.run(h.saw(55.0) * hit(t, 0.01, 0.28)).lp * (1.0 + 0.4 * (t * 38.0).sin())), 0.0, 0.8); // degauss
            add(&mut b, &synth(1.4, |t| w.sine(6900.0 + 500.0 * ramp(0.0, 0.5, t)) * gate(t, 0.02, 1.4, 0.3)), 0.0, 0.012); // whine, barely there
            for _ in 0..14 { let t = 0.08 + r.f() * 0.7; add(&mut b, &tap(r, 0.008, 2600.0, 0.9), t, 0.25); }
            add(&mut b, &wood(r, 180.0, 0.7), 0.0, 0.8);
            (0.13, 8500.0, 0.03) }
        Tick => { b = modes(0.09, &[(1250.0, 1.0, 0.04), (2230.0, 0.5, 0.03), (420.0, 0.6, 0.05)]); add(&mut b, &tap(r, 0.008, 2200.0, 0.8), 0.0, 0.5); (0.085, 6000.0, 0.04) }
        ClockChime => { for (i, f) in [329.63, 246.94, 220.0, 164.81].into_iter().enumerate() { add(&mut b, &bell(f, if i == 3 { 4.2 } else { 2.6 }), i as f32 * 0.48, 1.0); add(&mut b, &wood(r, 200.0, 0.3), i as f32 * 0.48, 0.25); } (0.16, 5000.0, 0.15) }
        Wipe => {
            for (at, up) in [(0.0, true), (0.34, false), (0.64, true)] {
                let (mut o, mut s, mut j) = (Osc::default(), Svf::new(1500.0, 1.4), 0.0f32);
                add(&mut b, &synth(0.27, |t| { let k = t / 0.27; j += 0.01 * (r.bi() - j); let f = if up { lerp(620.0, 980.0, k) } else { lerp(940.0, 640.0, k) }; let e = (std::f32::consts::PI * k).sin(); (s.run(o.saw(f * (1.0 + 0.5 * j))).lp * 0.6 * (0.7 + 0.3 * (t * 260.0).sin()) + 0.12 * r.bi()) * e }), at, 1.0);
            }
            (0.10, 4500.0, 0.05) }
        ChessMove => { b = wood(r, 310.0, 0.6); add(&mut b, &wood(r, 370.0, 0.3), 0.055, 0.3); (0.17, 5500.0, 0.08) }
        Fizz => {
            add(&mut b, &wind(r, 1.6, 0.5, |t| (3200.0, hit(t, 0.1, 0.5))), 0.0, 0.25);
            for _ in 0..90 { let at = r.f().powf(1.5) * 1.4; let f = r.range(900.0, 3200.0); let mut o = Osc::default(); add(&mut b, &synth(0.03, |t| o.sine(f * (1.0 + 9.0 * t)) * hit(t, 0.002, 0.006)), at, r.range(0.2, 0.8) * (1.0 - at / 2.0)); }
            (0.11, 6500.0, 0.05) }
        Pour => {
            add(&mut b, &wind(r, 1.45, 0.8, |t| (700.0 + 500.0 * t, gate(t, 0.0, 1.4, 0.2))), 0.0, 0.25);
            let mut at = 0.05;
            while at < 1.35 { let f = (320.0 + 420.0 * at) * r.range(0.8, 1.35); let mut o = Osc::default(); add(&mut b, &synth(0.09, |t| o.sine(f * (1.0 + 3.5 * t)) * hit(t, 0.004, 0.02)), at, r.range(0.35, 1.0)); at += r.range(0.018, 0.05); }
            (0.15, 5000.0, 0.06) }
        ToothPlink => { b = partials(1.0, 740.0, &[(1.0, 1.0, 0.9), (2.76, 0.35, 0.35), (5.4, 0.15, 0.15)]); add(&mut b, &tap(r, 0.01, 2500.0, 1.0), 0.0, 0.4); (0.14, 7000.0, 0.10) }
        BellShort => { b = bell(440.0, 1.1); for (i, x) in b.iter_mut().enumerate() { *x *= 1.0 - 0.995 * ramp(0.14, 0.3, i as f32 / SR); } add(&mut b, &wood(r, 210.0, 0.3), 0.2, 0.2); (0.19, 5500.0, 0.03) } // stopped by hand
        BellLong => { b = bell(440.0, 4.5); (0.19, 5500.0, 0.15) }
        Beep => { b = beep(0.11); (0.10, 5000.0, 0.0) }
        BeepLong => { b = beep(0.48); (0.10, 5000.0, 0.0) }
        Tube => {
            let shape = |t: f32| (260.0 + 1500.0 * ramp(0.0, 0.55, t) - 1200.0 * ramp(0.6, 1.0, t), ramp(0.0, 0.35, t) * (1.0 - ramp(0.55, 1.05, t)));
            add(&mut b, &heavy(r, 90.0), 0.0, 0.4);
            add(&mut b, &wind(r, 1.1, 2.2, shape), 0.05, 1.5); add(&mut b, &wind(r, 1.1, 5.0, move |t| { let (f, a) = shape(t); (f * 0.5, a) }), 0.05, 1.3);
            let mut o = Osc::default(); add(&mut b, &synth(0.22, |t| o.sine(210.0 - 420.0 * t) * hit(t, 0.004, 0.05)), 1.05, 1.0); add(&mut b, &wood(r, 160.0, 0.5), 1.05, 0.7);
            (0.19, 5000.0, 0.10) }
        Lens => { let (mut o, mut p) = (Osc::default(), Osc::default()); add(&mut b, &synth(0.8, |t| { let f = lerp(A5 * 0.5, E5, ramp(0.05, 0.6, t)); (o.sine(f) + 0.5 * p.sine(f * 2.004)) * gate(t, 0.0, 0.78, 0.25) }), 0.0, 0.5); add(&mut b, &wind(r, 0.75, 2.0, |t| (1300.0 + 500.0 * t, gate(t, 0.0, 0.7, 0.2))), 0.0, 0.25); add(&mut b, &metal(r, 900.0, 0.08), 0.68, 0.3); (0.10, 6000.0, 0.15) }
        Peck => { for (t, g) in [(0.0, 1.0), (0.11, 0.8), (0.2, 0.95)] { let k = r.range(0.97, 1.04); add(&mut b, &modes(0.2, &[(1640.0 * k, 0.8, 0.09), (2630.0 * k, 0.35, 0.06), (560.0 * k, 0.9, 0.06)]), t, g); add(&mut b, &tap(r, 0.01, 2400.0, 0.9), t, 0.5 * g); } (0.15, 6500.0, 0.05) }
        Coo => {
            let (mut o, mut o2, mut o3) = (Osc::default(), Osc::default(), Osc::default());
            for (at, dur, f0, f1, roll) in [(0.0, 0.24, 350.0, 390.0, 0.25), (0.3, 0.55, 400.0, 470.0, 0.55), (0.92, 0.42, 420.0, 345.0, 0.3)] {
                let s = synth(dur, |t| { let k = t / dur; let f = lerp(f0, f1, (k * 3.1).sin().max(0.0)); let a = (std::f32::consts::PI * k).sin().max(0.0).powf(0.6); (o.sine(f) + 0.22 * o2.sine(f * 2.0)) * a * (1.0 - roll * (0.5 + 0.5 * o3.sine(27.0))) + 0.015 * r.bi() * a });
                add(&mut b, &s, at, 1.0);
            }
            (0.17, 3500.0, 0.10) }
        PhoneRing => { phone_burst(r, &mut b, 0.0); phone_burst(r, &mut b, 0.62); (0.15, 6000.0, 0.10) }
        PhonePick => { b = wood(r, 380.0, 0.9); add(&mut b, &wood(r, 520.0, 0.8), 0.07, 0.7); add(&mut b, &metal(r, 1046.0, 0.25), 0.03, 0.12); let (mut o, mut p) = (Osc::default(), Osc::default()); add(&mut b, &synth(0.6, |t| (o.sine(350.0) + p.sine(440.0)) * gate(t, 0.0, 0.58, 0.05)), 0.2, 0.09); (0.15, 4000.0, 0.02) }
        ErrorTone => { // muted trombone, two sighs
            for (at, f, d) in [(0.0, 220.0, 0.26), (0.3, 196.0, 0.62)] {
                let (mut o, mut s, mut i) = (Osc::default(), Svf::new(500.0, 2.0), 0u32);
                let n = synth(d, |t| { let k = t / d; if i & 15 == 0 { s.set(380.0 + 700.0 * (std::f32::consts::PI * k).sin(), 2.2); } i += 1; let bend = if at > 0.0 { 1.0 - 0.07 * k * k + 0.008 * (t * 34.0).sin() } else { 1.0 }; s.run(o.saw(f * bend)).lp * gate(t, 0.0, d, 0.05) });
                add(&mut b, &n, at, 1.0);
            }
            (0.13, 3500.0, 0.08) }
        VaultPress => { b = heavy(r, 68.0); add(&mut b, &metal(r, 340.0, 0.35), 0.012, 0.45); (0.26, 4500.0, 0.15) }
        VaultOpen => {
            for (i, t) in [0.0, 0.26, 0.5].into_iter().enumerate() { add(&mut b, &heavy(r, 88.0 - 8.0 * i as f32), t, 1.0); add(&mut b, &metal(r, 390.0, 0.3), t, 0.35); }
            add(&mut b, &wind(r, 1.0, 0.7, |t| (2200.0 - 900.0 * t, hit(t, 0.04, 0.25))), 0.72, 0.35);
            let (mut o, mut s, mut j) = (Osc::default(), Svf::new(360.0, 2.5), 0.0f32);
            add(&mut b, &synth(1.5, |t| { j += 0.003 * (r.bi() - j); s.run(o.saw((48.0 + 16.0 * (t * 2.1).sin()) * (1.0 + 2.0 * j)) + 0.4 * r.bi()).lp * gate(t, 0.0, 1.48, 0.35) }), 0.85, 0.55);
            add(&mut b, &heavy(r, 58.0), 2.3, 1.1);
            (0.24, 4500.0, 0.20) }
        Honk => {
            let f = [(780.0, 2.2, 1.0), (1420.0, 3.0, 0.8), (2500.0, 3.5, 0.32)];
            let main = horn(r, 0.44, f, 0.5, |t| 300.0 + 150.0 * ramp(0.0, 0.06, t) - 150.0 * ramp(0.22, 0.44, t), |t| gate(t, 0.0, 0.43, 0.035) * (0.75 + 0.25 * hit(t, 0.02, 0.1)));
            add(&mut b, &main, 0.0, 1.0);
            let hiccup = horn(r, 0.16, f, 0.7, |t| 470.0 - 500.0 * t, |t| gate(t, 0.0, 0.15, 0.025)); // afterthought
            add(&mut b, &hiccup, 0.52, 0.5);
            (0.25, 6000.0, 0.10) }
        SlideWhistle => { let (mut o, mut o2) = (Osc::default(), Osc::default()); b = synth(1.5, |t| { let f = 420.0 * 2f32.powf(1.55 * ramp(0.0, 0.62, t) - 1.95 * ramp(0.68, 1.45, t)) * (1.0 + 0.012 * (t * 36.0).sin()); (o.sine(f) + 0.12 * o2.sine(f * 3.0) + 0.04 * r.bi()) * gate(t, 0.0, 1.48, 0.06) }); (0.13, 5000.0, 0.12) }
        Clang => { b = modes(1.7, &[(287.0, 0.8, 1.5), (291.0, 0.5, 1.4), (702.0, 1.0, 1.1), (709.0, 0.5, 1.0), (1187.0, 0.7, 0.8), (1730.0, 0.45, 0.55), (2480.0, 0.25, 0.35), (3390.0, 0.12, 0.2)]); add(&mut b, &tap(r, 0.03, 1800.0, 0.7), 0.0, 1.5); (0.20, 6000.0, 0.12) }
        Boing => { let (mut o, mut p) = (Osc::default(), Osc::default()); b = synth(1.0, |t| { let f = 190.0 + 70.0 * (-t * 3.0).exp() * (std::f32::consts::TAU * (17.0 - 6.0 * t) * t).sin() + 60.0 * t; let m = p.sine(f * 2.0) * 1.8 * (-t * 5.0).exp(); (std::f32::consts::TAU * { o.sine(f); o.0 } + m).sin() * hit(t, 0.003, 0.24) }); add(&mut b, &metal(r, 880.0, 0.1), 0.0, 0.25); (0.17, 5000.0, 0.08) }
        Thump => { let mut o = Osc::default(); b = synth(0.4, |t| o.sine(52.0 + 110.0 * (-t * 22.0).exp()) * hit(t, 0.003, 0.09)); add(&mut b, &wind(r, 0.45, 0.8, |t| (900.0 - 900.0 * t, hit(t, 0.01, 0.08))), 0.02, 0.6); add(&mut b, &wood(r, 140.0, 0.6), 0.0, 0.5); (0.26, 4000.0, 0.08) }
        PartyHorn => {
            // unrolls bravely, flutters, runs out of breath
            let pitch = |t: f32| 330.0 + 95.0 * ramp(0.0, 0.18, t) + 9.0 * (t * 88.0).sin() - 40.0 * ramp(0.45, 0.8, t) - 130.0 * ramp(0.8, 1.15, t);
            let toot = horn(r, 1.2, [(950.0, 2.0, 1.0), (1900.0, 2.5, 0.6), (2900.0, 3.0, 0.22)], 0.35, pitch, |t| gate(t, 0.0, 1.18, 0.05) * (1.0 - 0.55 * ramp(0.4, 1.1, t)) * (0.8 + 0.2 * (t * 88.0).sin()));
            add(&mut b, &toot, 0.0, 1.0); add(&mut b, &wind(r, 0.7, 1.2, |t| (1500.0 - 700.0 * t, gate(t, 0.0, 0.68, 0.2))), 0.75, 0.35);
            (0.17, 5500.0, 0.10) }
        PaperSlap => { b = tap(r, 0.12, 1100.0, 0.6); add(&mut b, &modes(0.1, &[(190.0, 0.7, 0.07)]), 0.0, 1.0); for i in 0..4 { add(&mut b, &tap(r, 0.05, 1700.0, 0.7), 0.06 + i as f32 * 0.035, 0.22 - 0.04 * i as f32); } (0.13, 5000.0, 0.02) }
        Fanfare => {
            for (at, d, ch) in [(0.0, 0.16, [57, 62, 66]), (0.2, 0.16, [57, 62, 66]), (0.4, 0.16, [57, 62, 66]), (0.6, 0.5, [62, 66, 69]), (1.12, 0.3, [59, 67, 71]), (1.45, 0.3, [61, 69, 73]), (1.8, 1.7, [62, 69, 74])] {
                for (i, n) in ch.into_iter().enumerate() { add(&mut b, &brass(midi(n as f32), d), at + i as f32 * 0.004, 0.55); }
                add(&mut b, &brass(midi(ch[0] as f32 - 12.0), d), at, 0.5);
            }
            for (i, n) in [74, 78, 81, 86, 90, 93, 98].into_iter().enumerate() { add(&mut b, &bar(midi(n as f32), 1.4), 1.85 + i as f32 * 0.075, 0.25); }
            add(&mut b, &bell(midi(62.0), 3.0), 1.8, 0.35);
            (0.19, 7000.0, 0.25) }
        Babble => { b = voice::babble("Hmm, quite so.", 0.0).0; (0.14, 4500.0, 0.03) }
        Alarm => { for i in 0..3 { let at = i as f32 * 0.5; add(&mut b, &bar(E5, 0.5), at, 1.0); add(&mut b, &bar(A5 * 0.5, 0.6), at + 0.2, 1.0); add(&mut b, &wood(r, 330.0, 0.2), at, 0.3); } (0.13, 5000.0, 0.10) }
        Birdsong => {
            for (at, kind) in [(0.0, 0), (0.75, 1), (1.35, 0), (2.0, 2), (2.7, 1)] {
                let g = r.range(0.5, 1.0); let base = r.range(2100.0, 2700.0); let mut o = Osc::default();
                let s = match kind {
                    0 => synth(0.42, |t| { let k = (t * 9.5).fract(); o.sine(base * (1.0 + 0.32 * (1.0 - k))) * (std::f32::consts::PI * k).sin().powi(2) * gate(t, 0.0, 0.42, 0.01) }),
                    1 => synth(0.34, |t| o.sine(base * (1.35 - 0.9 * t) + 130.0 * (t * 190.0).sin()) * gate(t, 0.0, 0.33, 0.08)),
                    _ => synth(0.5, |t| o.sine(base * if t < 0.2 { 1.25 } else { 1.0 } * (1.0 + 0.03 * (t * 14.0).sin())) * (gate(t, 0.0, 0.18, 0.05) + gate(t, 0.22, 0.48, 0.07))) };
                add(&mut b, &s, at, g);
            }
            (0.07, 5500.0, 0.35) }
        Buzz => { let (mut o, mut s) = (Osc::default(), Svf::new(1100.0, 0.8)); let mut fl = 1.0; let mut i = 0; b = synth(1.0, |t| { if i % 1500 == 0 { fl = if r.f() < 0.25 { 0.35 } else { 1.0 }; } i += 1; s.run(o.pulse(120.0, 0.3) * fl).lp * gate(t, 0.0, 0.98, 0.06) }); (0.06, 3000.0, 0.0) }
    };
    finish(b, level, top, room)
}
