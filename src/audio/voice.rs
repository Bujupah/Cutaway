//! Barnaby: a posh, unhurried mumble. A glottal buzz through three vowel formants, one blip per syllable.
use super::dsp::*;

/// Formant targets for a handful of plummy vowels.
fn vowel(c: char, long: bool) -> [f32; 3] { match (c, long) {
    ('a', true) => [680.0, 1080.0, 2450.0], ('a', false) => [740.0, 1450.0, 2450.0],
    ('e', true) => [320.0, 2050.0, 2650.0], ('e', false) => [540.0, 1700.0, 2450.0],
    ('i' | 'y', true) => [560.0, 1500.0, 2450.0], ('i' | 'y', false) => [390.0, 1880.0, 2550.0],
    ('o', true) => [470.0, 1000.0, 2350.0], ('o', false) => [590.0, 900.0, 2400.0],
    (_, true) => [340.0, 1050.0, 2250.0], _ => [600.0, 1200.0, 2400.0] } }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Onset { None, Hiss, Stop, Hum }
#[derive(Clone, Debug)]
struct Syl { at: f32, dur: f32, form: [f32; 3], pitch: [f32; 2], onset: Onset, loud: f32 }

/// Text to timed syllables (in natural speech time) and total length.
fn syllables(text: &str) -> (Vec<Syl>, f32) {
    let mut rng = Rng::new(text.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)));
    let mut out: Vec<Syl> = Vec::new();
    let (mut t, mut start) = (0.03, 0);
    for word in text.split_whitespace() {
        let w: Vec<char> = word.to_lowercase().chars().collect();
        let mut i = 0; let first = out.len();
        while i < w.len() {
            let from = i;
            while i < w.len() && !"aeiouy".contains(w[i]) { i += 1; }
            let onset = match w[from..i].iter().rev().find(|c| c.is_alphabetic()) { None => Onset::None, Some(c) if "sfcxzh".contains(*c) => Onset::Hiss, Some(c) if "tkpbdgqj".contains(*c) => Onset::Stop, _ => Onset::Hum };
            if i == w.len() { // no vowel left: digits still get spoken, trailing consonants do not
                if out.len() == first && w.iter().any(|c| c.is_alphanumeric()) { out.push(Syl { at: t, dur: 0.17, form: vowel('u', false), pitch: [1.0; 2], onset, loud: 0.8 }); t += 0.17; }
                break;
            }
            let v = w[i]; let vs = i;
            while i < w.len() && "aeiouy".contains(w[i]) { i += 1; }
            let silent_e = v == 'e' && i == w.len() && i - vs == 1 && out.len() > first;
            if silent_e { break; }
            let stressed = out.len() == first && w.len() > 3;
            let long = i - vs > 1 || (i + 1 < w.len() && w[i + 1] == 'e') || i == w.len();
            let dur = if stressed { 0.205 } else { 0.15 } * if long { 1.15 } else { 1.0 } * rng.range(0.92, 1.1);
            let lift = if stressed { 1.13 } else { 0.99 } * rng.range(0.97, 1.03);
            out.push(Syl { at: t, dur, form: vowel(v, long), pitch: [lift, lift * 0.95], onset, loud: if stressed { 1.0 } else { 0.72 } });
            t += dur;
        }
        t += 0.028;
        let end = w.iter().rev().find(|c| !"\"')]".contains(**c)).copied().unwrap_or(' ');
        let pause = match end { '.' | '!' | '?' | '\u{2026}' => 0.36, ',' | ';' | ':' | '\u{2014}' | '-' => 0.19, _ => 0.0 };
        if pause > 0.0 { phrase(&mut out[start..], end); start = out.len(); t += pause; }
    }
    if start < out.len() { phrase(&mut out[start..], '.'); }
    (out, t + 0.05)
}
/// Melody of one phrase: gentle declination, then a fall (statement), rise (question) or hover (comma).
fn phrase(s: &mut [Syl], end: char) {
    let n = s.len();
    for (i, y) in s.iter_mut().enumerate() {
        let k = if n > 1 { i as f32 / (n - 1) as f32 } else { 1.0 };
        let base = 114.0 - 16.0 * k + if end == '!' { 14.0 * (1.0 - k) } else { 0.0 };
        y.pitch = y.pitch.map(|p| p * base);
        let last = n - 1 - i;
        match end {
            '?' if last == 0 => { y.pitch = [104.0, 168.0]; y.dur *= 1.3; }
            '?' if last == 1 => y.pitch = [96.0, 102.0],
            ',' | ';' | ':' | '-' | '\u{2014}' if last == 0 => y.pitch = [104.0, 116.0],
            _ if last == 0 => { y.pitch = [100.0, 74.0]; y.dur *= 1.25; y.loud *= 0.9; }
            _ => {}
        }
    }
}

/// Speak. With `secs > 0` the pace bends (within reason) to finish inside that time. Returns samples and seconds.
pub fn babble(text: &str, secs: f32) -> (Buf, f32) {
    let (mut s, natural) = syllables(text);
    let pace = if secs > 0.0 { (secs * 0.92 / natural).clamp(0.72, 1.12) } else { 1.0 };
    for y in &mut s { y.at *= pace; y.dur *= pace; }
    let mut total = natural * pace + 0.12;
    if secs > 0.0 && total > secs { s.retain(|y| y.at + y.dur < secs - 0.05); total = secs; }
    let mut rng = Rng::new(text.len() as u32 + 17);
    let mut glottis = Osc::default();
    let mut tilt = 0.0;
    let mut form = [500.0, 1200.0, 2400.0];
    let mut f = [Svf::new(500.0, 6.0), Svf::new(1200.0, 9.0), Svf::new(2400.0, 11.0)];
    let (mut hiss, mut nose, mut amp, mut f0, mut j, mut i, mut jit) = (Svf::new(3600.0, 0.9), Svf::new(260.0, 1.5), 0.0f32, 105.0f32, 0usize, 0u32, 0.0f32);
    let mut b = synth(total, |t| {
        while j + 1 < s.len() && t >= s[j + 1].at { j += 1; }
        let Some(y) = s.get(j) else { return 0.0 };
        let (dt, k) = (t - y.at, ((t - y.at) / y.dur).clamp(0.0, 1.0));
        let joined = s.get(j + 1).is_some_and(|n| n.at - y.at - y.dur < 0.01);
        // loudness contour of the syllable
        let mut a = if dt < 0.0 || dt > y.dur { 0.0 } else { y.loud * (0.35 + 0.65 * (std::f32::consts::PI * (k * 0.9 + 0.08)).sin()) };
        if !joined { a *= 1.0 - ramp(0.72, 1.0, k); }
        if dt >= 0.0 { a *= match y.onset { Onset::Stop => ramp(0.028, 0.04, dt), Onset::Hiss => ramp(0.03, 0.075, dt), Onset::Hum => 0.45 + 0.55 * ramp(0.02, 0.07, dt), Onset::None => 1.0 }; }
        amp += 0.0035 * (a - amp);
        f0 += 0.0012 * (lerp(y.pitch[0], y.pitch[1], k) - f0);
        jit += 0.002 * (rng.bi() - jit);
        if i & 15 == 0 { for n in 0..3 { form[n] += 0.022 * (y.form[n] - form[n]); f[n].set(form[n], [6.0, 9.0, 11.0][n]); } }
        i += 1;
        tilt += 0.16 * (glottis.pulse(f0 * (1.0 + 0.5 * jit), 0.3) - tilt);
        let src = tilt + 0.02 * rng.bi();
        let v = f[0].run(src).bp + 1.5 * f[1].run(src).bp + 1.1 * f[2].run(src).bp + 0.10 * nose.run(src).lp;
        let c = match y.onset {
            Onset::Hiss if dt >= 0.0 => hiss.run(rng.bi()).bp * 0.11 * gate(dt, 0.0, 0.085, 0.025),
            Onset::Stop if dt >= 0.026 => hiss.run(rng.bi()).bp * 0.22 * hit(dt - 0.026, 0.001, 0.007),
            _ => 0.0 };
        v * amp + c * y.loud
    });
    highpass(&mut b, 75.0); lowpass(&mut b, 4600.0);
    let g = (0.15 / loudness(&b).max(1e-5)).min(0.8 / peak(&b).max(1e-5));
    let n = b.len(); let e = frames(0.02);
    for (i, x) in b.iter_mut().enumerate() { *x *= g * (i as f32 / 100.0).min(1.0) * ((n - 1 - i) as f32 / e as f32).min(1.0); }
    (b, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence() {
        let (q, _) = syllables("Did you press it?");
        assert!(q.last().unwrap().pitch[1] > 150.0);
        let (s, _) = syllables("You pressed it.");
        assert!(s.last().unwrap().pitch[1] < 80.0);
        let short = babble("Oh dear.", 0.0).1; let long = babble("Oh dear, it appears that the goose has eaten the instructions again.", 0.0).1;
        assert!(long > short * 3.0, "{short} {long}");
        let syl = syllables("Welcome to the manor, both of you, seventy years apart.").0.len();
        assert!((13..=19).contains(&syl), "{syl}");
        let (b, t) = babble("Oh dear, it appears that the goose has eaten the instructions again.", 2.0);
        assert!(t <= 2.0 && b.len() <= frames(2.0) + 1);
        for odd in ["", "...", "1924", "\u{2014} \"?\"", "H"] { let (b, _) = babble(odd, 0.0); assert!(b.iter().all(|x| x.is_finite())); }
    }
}
