//! All sound is synthesised in code: no samples. (Owner: audio agent.)
//!
//! `audio/dsp.rs` toolbox, `audio/sfx.rs` one recipe per cue, `audio/music.rs` the score, `audio/voice.rs` Barnaby.
//! Everything is rendered on background tasks; until a cue is ready it is simply skipped.
//! Music and room tone play through one `Stems` source per theme, which holds the 1924 and 1994 loops and cross-fades them
//! inside the audio thread, so the two arrangements can never drift apart.
use crate::{core::*, settings::Settings, sim::{Chapter, Effect, Era, Sfx}, ui::{focus::{Btn, Focus, Pressed}, subtitles::{ClearSpeech, Speak}}};
use bevy::{audio::{AddAudioSource, ChannelCount, SampleRate, Source, Volume}, picking::hover::Hovered, platform::collections::HashMap, prelude::*, tasks::AsyncComputeTaskPool};
use std::{collections::VecDeque, sync::{Arc, Mutex, atomic::{AtomicU32, Ordering::Relaxed}, mpsc::{Receiver, Sender, channel}}, time::Duration};
use web_time::Instant;

mod dsp;
mod music;
mod sfx;
mod voice;
use music::{Theme, Track};

/// Play a cue from cinematics/UI (gameplay cues arrive through `core::Fx`).
#[derive(Message, Clone, Copy, Debug)] pub struct PlaySfx(pub Sfx);

pub fn plugin(app: &mut App) {
    app.add_message::<PlaySfx>();
    // Headless screenshots and playtests stay silent and spend no time composing waltzes.
    if app.world().contains_resource::<crate::shot::Shot>() || crate::playtest::wanted() { return; }
    app.add_audio_source::<Stems>().init_resource::<Workshop>().init_resource::<Jukebox>().init_resource::<Barnaby>()
        .add_systems(Startup, |w: Res<Workshop>| w.cues())
        .add_systems(Update, (collect, ui_cues, cues, speech, direct, one_shots).chain().after(Flow::React));
}

// ---- background rendering ----
enum Built { Cue(Sfx, Vec<u8>), Theme(Theme, Track), Line(u32, Vec<u8>, f32) }
#[derive(Resource)]
struct Workshop { tx: Sender<Built>, rx: Mutex<Receiver<Built>>, cues: HashMap<Sfx, Handle<AudioSource>>, last: HashMap<Sfx, f32>, rng: dsp::Rng }
impl Default for Workshop { fn default() -> Self { let (tx, rx) = channel(); Self { tx, rx: Mutex::new(rx), cues: default(), last: default(), rng: dsp::Rng::new(5) } } }
impl Workshop {
    fn run(&self, f: impl FnOnce(Sender<Built>) + Send + 'static) { let tx = self.tx.clone(); AsyncComputeTaskPool::get().spawn(async move { f(tx) }).detach(); }
    fn cues(&self) { self.run(|tx| {
        let t = Instant::now();
        for s in sfx::ALL { let _ = tx.send(Built::Cue(s, dsp::wav(&sfx::render(s)))); }
        debug!("{} cues synthesised in {:?}", sfx::ALL.len(), t.elapsed());
    }); }
    fn theme(&self, th: Theme) { self.run(move |tx| { let t = Instant::now(); let _ = tx.send(Built::Theme(th, music::render(th))); debug!("{th:?} composed in {:?}", t.elapsed()); }); }
}
fn collect(mut w: ResMut<Workshop>, mut juke: ResMut<Jukebox>, mut barnaby: ResMut<Barnaby>, mut assets: ResMut<Assets<AudioSource>>) {
    let got: Vec<Built> = w.rx.get_mut().unwrap().try_iter().collect();
    for b in got { match b {
        Built::Cue(s, bytes) => { let h = assets.add(AudioSource { bytes: bytes.into() }); w.cues.insert(s, h); }
        Built::Theme(t, track) => { juke.shelf.insert(t, Some(track)); }
        Built::Line(id, bytes, secs) => if let Some(l) = barnaby.now.as_mut().filter(|l| l.id == id) { l.ready = Some((assets.add(AudioSource { bytes: bytes.into() }), secs)); },
    } }
}

// ---- one-shots ----
#[derive(Component)] struct OneShot { voice: bool, gain: f32, age: f32, fade: Option<f32> }
fn bus(s: &Settings, level: f32) -> f32 { if s.muted { 0.0 } else { (s.master * level).clamp(0.0, 1.0) } }

fn ui_cues(hov: Query<(&Btn, &Hovered), Changed<Hovered>>, focus: Res<Focus>, mut pressed: MessageReader<Pressed>, ov: Res<Overlay>, mut was_open: Local<bool>, mut out: MessageWriter<PlaySfx>) {
    if pressed.read().count() > 0 { out.write(PlaySfx(Sfx::UiClick)); }
    else if *was_open && !ov.open() { out.write(PlaySfx(Sfx::UiBack)); }
    else if hov.iter().any(|(b, h)| h.0 && !b.disabled) || (focus.is_changed() && focus.0.is_some()) { out.write(PlaySfx(Sfx::UiHover)); }
    *was_open = ov.open();
}

/// Repeats inside this window are one event heard twice.
fn throttle(s: Sfx) -> f32 { match s { Sfx::UiHover => 0.07, Sfx::Tick | Sfx::Keys | Sfx::ToothPlink | Sfx::Beep => 0.03, Sfx::Honk => 0.12, _ => 0.06 } }

fn cues(time: Res<Time<Real>>, set: Res<Settings>, ses: Res<Session>, mut fx: MessageReader<Fx>, mut own: MessageReader<PlaySfx>, mut w: ResMut<Workshop>, playing: Query<&OneShot>, mut commands: Commands) {
    let now = time.elapsed_secs();
    let world = fx.read().filter_map(|f| match f.0 { Effect::Sfx { sfx, era } if era.is_none_or(|e| e == ses.era) => Some(sfx), _ => None });
    let wanted: Vec<Sfx> = world.chain(own.read().map(|p| p.0)).collect();
    let mut room = 24usize.saturating_sub(playing.iter().count());
    for s in wanted {
        if room == 0 { break; }
        if w.last.get(&s).is_some_and(|t| now - t < throttle(s)) { continue; }
        let Some(h) = w.cues.get(&s).cloned() else { continue };
        w.last.insert(s, now); room -= 1;
        let speed = 1.0 + sfx::wander(s) * w.rng.bi();
        commands.spawn((AudioPlayer::new(h), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(bus(&set, set.sfx))).with_speed(speed), OneShot { voice: false, gain: 1.0, age: 0.0, fade: None }));
    }
}

/// Live volume, quick fade when interrupted, and cleanup when there is no audio device to finish the sound.
fn one_shots(time: Res<Time<Real>>, set: Res<Settings>, mut q: Query<(Entity, &mut OneShot, Option<&mut AudioSink>)>, mut commands: Commands) {
    let dt = time.delta_secs();
    for (e, mut o, sink) in &mut q {
        o.age += dt;
        if let Some(f) = &mut o.fade { *f -= dt / 0.09; o.gain = f.max(0.0); if o.gain == 0.0 { commands.entity(e).despawn(); continue; } }
        match sink {
            Some(mut s) => if set.is_changed() || o.fade.is_some() { s.set_volume(Volume::Linear(o.gain * bus(&set, if o.voice { set.voice } else { set.sfx }))); },
            None => if o.age > 3.0 { commands.entity(e).despawn(); },
        }
    }
}

// ---- Barnaby ----
struct Line { id: u32, barnaby: bool, text: String, secs: f32, ready: Option<(Handle<AudioSource>, f32)>, ends: Option<f32> }
#[derive(Resource, Default)]
struct Barnaby { queue: VecDeque<Line>, now: Option<Line>, next_id: u32, talking: bool }

/// How long the subtitle bar shows a line without a given duration (15 characters a second, pages of about 75).
fn reading_time(text: &str) -> f32 { let n = text.chars().count() as f32; (n / 15.0 + 0.5 * (n / 75.0).ceil()).max(1.5) }

fn speech(time: Res<Time<Real>>, set: Res<Settings>, state: Res<State<AppState>>, mut clear: MessageReader<ClearSpeech>, mut speak: MessageReader<Speak>, mut b: ResMut<Barnaby>, w: Res<Workshop>, mut shots: Query<&mut OneShot>, mut commands: Commands) {
    let now = time.elapsed_secs();
    if clear.read().count() > 0 || (state.is_changed() && *state.get() == AppState::Menu) {
        b.queue.clear(); b.now = None;
        for mut o in &mut shots { if o.voice && o.fade.is_none() { o.fade = Some(1.0); } }
    }
    for s in speak.read() {
        b.next_id += 1;
        let line = Line { id: b.next_id, barnaby: s.speaker.trim().eq_ignore_ascii_case("barnaby"), text: s.text.clone(), secs: s.secs, ready: None, ends: None };
        b.queue.push_back(line);
    }
    if b.now.as_ref().is_some_and(|l| l.ends.is_some_and(|e| now >= e)) { b.now = None; }
    if b.now.is_none() && let Some(mut l) = b.queue.pop_front() {
        if l.barnaby { let (id, text, secs) = (l.id, l.text.clone(), if l.secs > 0.0 { l.secs } else { reading_time(&l.text) }); w.run(move |tx| { let (buf, secs) = voice::babble(&text, secs); let _ = tx.send(Built::Line(id, dsp::wav(&buf), secs)); }); }
        else { l.ends = Some(now + if l.secs > 0.0 { l.secs } else { reading_time(&l.text) }); }
        b.now = Some(l);
    }
    let mut talking = false;
    if let Some(l) = &mut b.now {
        if let Some((h, secs)) = l.ready.take() {
            commands.spawn((AudioPlayer::new(h), PlaybackSettings::DESPAWN.with_volume(Volume::Linear(bus(&set, set.voice))), OneShot { voice: true, gain: 1.0, age: 0.0, fade: None }));
            l.ends = Some(now + secs.max(if l.secs > 0.0 { l.secs } else { reading_time(&l.text) }));
        }
        talking = l.barnaby && l.ends.is_some();
    }
    b.talking = talking;
}

// ---- music ----
/// Controls shared with the audio thread (f32 bits).
#[derive(Default)]
struct Ctl { mix: AtomicU32, music: AtomicU32, amb: AtomicU32 }
fn put(a: &AtomicU32, v: f32) { a.store(v.to_bits(), Relaxed); }
fn get(a: &AtomicU32) -> f32 { f32::from_bits(a.load(Relaxed)) }

/// Both arrangements of a theme plus room tone, played as one endless stereo source.
#[derive(Asset, TypePath, Clone)]
struct Stems { track: Track, ctl: Arc<Ctl> }
struct StemsPlay { track: Track, ctl: Arc<Ctl>, i: usize, right: Option<f32>, mix: f32, music: f32, amb: f32 }
impl Decodable for Stems {
    type Decoder = StemsPlay;
    fn decoder(&self) -> StemsPlay { StemsPlay { track: self.track.clone(), ctl: self.ctl.clone(), i: 0, right: None, mix: get(&self.ctl.mix), music: 0.0, amb: 0.0 } }
}
impl Iterator for StemsPlay {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() { return Some(r); }
        const STEP: f32 = 1.0 / (1.4 * dsp::SR); // full era cross-fade in 1.4 s
        const GLIDE: f32 = 1.0 / (0.07 * dsp::SR);
        let want = get(&self.ctl.mix); self.mix += (want - self.mix).clamp(-STEP, STEP);
        self.music += GLIDE * (get(&self.ctl.music) - self.music);
        self.amb += GLIDE * (get(&self.ctl.amb) - self.amb);
        let (gb, ga) = (self.mix * std::f32::consts::FRAC_PI_2).sin_cos();
        let i = self.i; let [a, b] = &self.track.music; let [x, y] = &self.track.amb;
        let n = |v: i16| v as f32 / 32_768.0;
        let k = i % x.len();
        let room = (n(x[k]) * ga + n(y[k]) * gb) * self.amb;
        // the same loop on both sides must not get louder half way
        let (ga, gb) = if Arc::ptr_eq(a, b) { (1.0, 0.0) } else { (ga, gb) };
        let l = (n(a[2 * i]) * ga + n(b[2 * i]) * gb) * self.music + room;
        self.right = Some((n(a[2 * i + 1]) * ga + n(b[2 * i + 1]) * gb) * self.music + room);
        self.i += 1; if self.i * 2 >= a.len() { self.i = 0; }
        Some(l)
    }
}
impl Source for StemsPlay {
    fn current_span_len(&self) -> Option<usize> { None }
    fn channels(&self) -> ChannelCount { ChannelCount::new(2).unwrap() }
    fn sample_rate(&self) -> SampleRate { SampleRate::new(dsp::RATE).unwrap() }
    fn total_duration(&self) -> Option<Duration> { None }
}

struct Deck { theme: Theme, entity: Entity, ctl: Arc<Ctl>, fade: f32 }
#[derive(Resource)]
struct Jukebox { /// None = being composed
    shelf: HashMap<Theme, Option<Track>>, decks: Vec<Deck>, duck: f32 }
impl Default for Jukebox { fn default() -> Self { Self { shelf: default(), decks: vec![], duck: 1.0 } } }

/// Theme for the moment, and the one worth composing in advance.
fn programme(state: AppState, ch: Chapter) -> (Theme, Option<Theme>) { match (state, ch) {
    (AppState::Menu, _) => (Theme::Menu, Some(Theme::Study)),
    (AppState::Victory, _) | (_, Chapter::Victory) => (Theme::Victory, Some(Theme::Menu)),
    (_, Chapter::Study) => (Theme::Study, Some(Theme::Tower)),
    (_, Chapter::Clocktower) => (Theme::Tower, Some(Theme::Observatory)),
    (_, Chapter::Observatory) => (Theme::Observatory, Some(Theme::Victory)),
} }

fn direct(time: Res<Time<Real>>, set: Res<Settings>, ses: Res<Session>, state: Res<State<AppState>>, ov: Res<Overlay>, barnaby: Res<Barnaby>, w: Res<Workshop>, mut juke: ResMut<Jukebox>, mut stems: ResMut<Assets<Stems>>, mut commands: Commands) {
    let dt = time.delta_secs().min(0.1);
    let (want, soon) = programme(*state.get(), ses.game.chapter);
    let juke = &mut *juke;
    juke.shelf.retain(|t, track| track.is_none() || *t == want || Some(*t) == soon);
    if !juke.shelf.contains_key(&want) { juke.shelf.insert(want, None); w.theme(want); }
    let mix = if ses.era == Era::Archivist && *state.get() != AppState::Menu { 1.0 } else { 0.0 };
    if let Some(Some(track)) = juke.shelf.get(&want) {
        if let Some(s) = soon && !juke.shelf.contains_key(&s) { let _ = w.theme(s); juke.shelf.insert(s, None); }
        else if juke.decks.last().is_none_or(|d| d.theme != want) {
            let ctl = Arc::new(Ctl::default()); put(&ctl.mix, mix);
            let entity = commands.spawn((AudioPlayer(stems.add(Stems { track: track.clone(), ctl: ctl.clone() })), PlaybackSettings::ONCE)).id();
            juke.decks.push(Deck { theme: want, entity, ctl, fade: 0.0 });
        }
    }
    let quiet = if barnaby.talking { 0.5 } else { 1.0 } * if matches!(*ov, Overlay::Pause) { 0.6 } else { 1.0 };
    juke.duck += (quiet - juke.duck) * (1.0 - (-dt / 0.25).exp());
    let last = juke.decks.len().saturating_sub(1);
    let duck = juke.duck; let mut i = 0;
    juke.decks.retain_mut(|d| {
        let live = i == last; i += 1;
        d.fade = (d.fade + if live { dt / 2.0 } else { -dt / 2.5 }).clamp(0.0, 1.0);
        put(&d.ctl.mix, mix); put(&d.ctl.music, bus(&set, set.music) * d.fade * duck); put(&d.ctl.amb, bus(&set, set.sfx) * d.fade);
        if !live && d.fade == 0.0 { commands.entity(d.entity).despawn(); return false; }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use dsp::*;

    #[test]
    fn cues_are_clean() {
        let t = Instant::now();
        println!("{:<14}{:>7}{:>7}{:>7}{:>7}{:>9}{:>8}{:>7}", "cue", "secs", "peak", "loud", "rms", "dc", "centroid", ">6k%");
        for s in sfx::ALL {
            let b = sfx::render(s);
            let (p, l, secs) = (peak(&b), loudness(&b), b.len() as f32 / SR);
            let dc = b.iter().sum::<f32>() / b.len() as f32;
            let (c, high) = spectrum(&b);
            println!("{:<14}{secs:>7.2}{p:>7.2}{l:>7.3}{:>7.3}{dc:>9.5}{c:>8.0}{:>7.1}", format!("{s:?}"), rms(&b), high * 100.0);
            assert!(b.iter().all(|x| x.is_finite()), "{s:?}");
            assert!((0.03..=0.86).contains(&p), "{s:?} peak {p}");
            assert!((0.02..=0.30).contains(&l), "{s:?} loudness {l}");
            assert!((0.02..=6.5).contains(&secs), "{s:?} lasts {secs}");
            assert!(dc.abs() < 0.002, "{s:?} dc {dc}");
            assert!(b[0].abs() < 0.005 && b[b.len() - 1].abs() < 0.005, "{s:?} edges");
            assert!(high < 0.25, "{s:?} harsh {high}");
        }
        println!("all cues in {:?}", t.elapsed());
        let set: std::collections::HashSet<_> = sfx::ALL.into_iter().collect();
        assert_eq!(set.len(), Sfx::Buzz as usize + 1, "every variant must be listed");
        // The two halves of the bell and telegraph alphabets must be told apart by ear.
        let len = |s| sfx::render(s).len();
        assert!(len(Sfx::BellLong) > 4 * len(Sfx::BellShort) && len(Sfx::BeepLong) > 3 * len(Sfx::Beep));
    }

    #[test]
    fn plucks_are_in_tune() {
        for f in [73.4, 146.8, 220.0, 440.0, 659.3] {
            let b = pluck(&mut Rng::new(3), f, 1.0, 0.4, 2.0);
            // best autocorrelation lag near the period, parabola-refined
            let s = &b[8000..28000]; let p = SR / f;
            let ac = |lag: usize| s[..15000].iter().zip(&s[lag..]).map(|(a, b)| (a * b) as f64).sum::<f64>();
            let best = ((p * 0.9) as usize..(p * 1.1) as usize + 2).max_by(|a, b| ac(*a).total_cmp(&ac(*b))).unwrap();
            let (a, m, c) = (ac(best - 1), ac(best), ac(best + 1));
            let lag = best as f64 + 0.5 * (a - c) / (a - 2.0 * m + c);
            let cents = 1200.0 * (SR as f64 / lag / f as f64).log2();
            assert!(cents.abs() < 6.0, "{f} Hz is {cents:.1} cents off");
        }
    }

    #[test]
    fn loops_are_seamless_and_matched() {
        for t in Theme::ALL {
            let clock = Instant::now(); let tr = music::render(t); let took = clock.elapsed();
            assert_eq!(tr.music[0].len(), tr.music[1].len());
            assert_eq!(tr.music[0].len() / 2 % tr.amb[0].len(), 0);
            for (name, m, ch) in [("1924", &tr.music[0], 2), ("1994", &tr.music[1], 2), ("room24", &tr.amb[0], 1), ("room94", &tr.amb[1], 1)] {
                let x: Buf = m.iter().step_by(ch).map(|v| *v as f32 / 32768.0).collect();
                let n = x.len();
                // step over the seam compared with the steps around it
                let step = (x[0] - x[n - 1]).abs();
                let near = (1..2000).map(|i| (x[i] - x[i - 1]).abs()).chain((n - 2000..n).map(|i| (x[i] - x[i - 1]).abs())).fold(0.0, f32::max);
                let (at, quiet) = x.chunks(SR as usize).map(rms).enumerate().fold((0, 1.0), |m, q| if q.1 < m.1 { q } else { m });
                let (c, high) = spectrum(&x[..n.min(1 << 20)]);
                println!("{t:?} {name:<7} {:>5.1}s peak {:.2} rms {:.4} quietest s {quiet:.4} at {at} seam {step:.4}/{near:.4} centroid {c:.0} >6k {:.2}% ({took:?})", n as f32 / SR, peak(&x), rms(&x), high * 100.0);
                assert!(step <= near * 1.5 + 1e-3, "{t:?} {name} seam {step} vs {near}");
                assert!(peak(&x) < 0.9 && (x.iter().sum::<f32>() / n as f32).abs() < 1e-3);
                if ch == 2 { assert!((0.05..0.12).contains(&rms(&x)), "{t:?} {name}"); assert!(quiet > 0.008); assert!((45.0..70.0).contains(&(n as f32 / SR))); } else { assert!(rms(&x) < 0.03); }
            }
        }
    }

    #[test]
    fn stems_crossfade_and_loop() {
        let flat = |v: f32, n: usize| -> Arc<[i16]> { vec![to_i16(v); n].into() };
        let ctl = Arc::new(Ctl::default()); put(&ctl.music, 1.0);
        let s = Stems { track: Track { music: [flat(0.5, 2000), flat(-0.5, 2000)], amb: [flat(0.1, 500), flat(0.1, 500)] }, ctl: ctl.clone() };
        let mut d = s.decoder();
        let first: Buf = d.by_ref().take(RATE as usize * 2).collect();
        assert!(first[0].abs() < 0.01 && (first[first.len() - 1] - 0.5).abs() < 0.01);
        put(&ctl.mix, 1.0);
        let second: Buf = d.by_ref().take(RATE as usize * 4).collect();
        assert!((second[second.len() - 1] + 0.5).abs() < 0.01);
        assert!(second.windows(3).all(|w| (w[2] - w[0]).abs() < 0.001), "fade must be smooth");
    }

    #[test]
    fn wav_decodes() {
        let b = sfx::render(Sfx::Honk);
        let d = AudioSource { bytes: wav(&b).into() }.decoder();
        assert_eq!((d.channels().get(), d.sample_rate().get()), (1, RATE));
        assert_eq!(d.count(), b.len());
    }

    /// Goertzel-free summary: (spectral centroid in Hz, share of energy above 6 kHz), averaged FFT frames.
    fn spectrum(b: &[f32]) -> (f32, f32) {
        let p = power(b, 2048, 2048);
        let (mut e, mut m, mut h) = (1e-12, 0.0, 0.0);
        for f in &p { for (i, x) in f.iter().enumerate() { let hz = i as f32 * SR / 2048.0; e += x; m += x * hz; if hz > 6000.0 { h += x; } } }
        (m / e, h / e)
    }
    fn power(b: &[f32], n: usize, hop: usize) -> Vec<Vec<f32>> {
        let mut out = vec![]; let mut at = 0;
        while at == 0 || at + n / 2 < b.len() {
            let mut re: Buf = (0..n).map(|i| b.get(at + i).copied().unwrap_or(0.0) * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
            let mut im = vec![0.0; n]; fft(&mut re, &mut im);
            out.push((0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()); at += hop;
        }
        out
    }
    fn fft(re: &mut [f32], im: &mut [f32]) {
        let n = re.len(); let bits = n.trailing_zeros();
        for i in 0..n { let j = i.reverse_bits() >> (usize::BITS - bits); if j > i { re.swap(i, j); im.swap(i, j); } }
        let mut len = 2;
        while len <= n {
            for k in 0..len / 2 { let (s, c) = (-std::f32::consts::TAU * k as f32 / len as f32).sin_cos();
                let mut i = k; while i < n { let j = i + len / 2; let (x, y) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c); re[j] = re[i] - x; im[j] = im[i] - y; re[i] += x; im[i] += y; i += len; } }
            len *= 2;
        }
    }

    /// Writes WAVs and log-frequency spectrograms (PPM) to $CUTAWAY_DUMP for inspection.
    #[test] #[ignore]
    fn dump() {
        let dir = std::env::var("CUTAWAY_DUMP").expect("set CUTAWAY_DUMP");
        let save = |name: String, b: &[f32]| {
            std::fs::write(format!("{dir}/{name}.wav"), wav(b)).unwrap();
            let (w, h) = (420usize, 200usize); let n = 4096;
            let p = power(b, n, (b.len() / w).max(32));
            let mut px = format!("P6 {w} {h} 255\n").into_bytes(); let top = p.iter().flatten().fold(1e-9f32, |a, x| a.max(*x));
            for y in 0..h { for x in 0..w {
                let hz = |v: f32| 50.0 * 240f32.powf(1.0 - v / h as f32); let (hi, lo) = (hz(y as f32), hz(y as f32 + 1.0));
                let (a, z) = ((lo * n as f32 / SR) as usize, (hi * n as f32 / SR) as usize);
                let e = p.get(x).map_or(0.0, |f| f[a..=z.min(n / 2 - 1).max(a)].iter().fold(0.0f32, |m, v| m.max(*v)));
                let v = ((10.0 * (e / top + 1e-9).log10() + 65.0) / 65.0).clamp(0.0, 1.0);
                px.extend([(v * 255.0) as u8, (v * v * 230.0) as u8, ((1.0 - v) * v * 3.0 * 160.0) as u8]);
            } }
            std::fs::write(format!("{dir}/{name}.ppm"), px).unwrap();
        };
        for s in sfx::ALL { save(format!("{s:?}"), &sfx::render(s)); }
        for (i, line) in ["Welcome to the manor, both of you. Seventy years apart, and already late.", "Did you press it?"].iter().enumerate() { save(format!("barnaby{i}"), &voice::babble(line, 0.0).0); }
        for t in Theme::ALL { let tr = music::render(t); for (e, m) in tr.music.iter().enumerate() { save(format!("{t:?}_{e}"), &m.chunks(2).map(|c| (c[0] as f32 + c[1] as f32) / 65536.0).collect::<Buf>()); } }
    }

    /// Real app, real device, muted: themes swap, one-shots finish, speech ends and is cleared.
    #[test] #[ignore]
    fn plays_on_a_device() {
        use bevy::{app::ScheduleRunnerPlugin, audio::AudioPlugin, state::app::StatesPlugin};
        let mut app = App::new();
        app.add_plugins((MinimalPlugins.set(ScheduleRunnerPlugin::run_once()), AssetPlugin::default(), StatesPlugin, AudioPlugin::default()));
        app.init_resource::<Focus>().add_message::<Pressed>().add_message::<Speak>().add_message::<ClearSpeech>();
        app.insert_resource(Settings { muted: true, ..default() });
        crate::core::plugin(&mut app); plugin(&mut app);
        app.finish(); app.cleanup();
        let run = |app: &mut App, secs: f32| { let t = Instant::now(); while t.elapsed().as_secs_f32() < secs { app.update(); std::thread::sleep(Duration::from_millis(8)); } };
        let worst = std::cell::Cell::new(0.0f32);
        let until = |app: &mut App, what: &str, f: &dyn Fn(&mut App) -> bool| { let t = Instant::now(); while !f(app) { let u = Instant::now(); app.update(); worst.set(worst.get().max(u.elapsed().as_secs_f32())); std::thread::sleep(Duration::from_millis(8)); assert!(t.elapsed().as_secs() < 60, "timed out: {what}"); } println!("{what}: {:?}", t.elapsed()); };
        let theme = |app: &App| app.world().resource::<Jukebox>().decks.last().map(|d| d.theme);
        app.update(); // opens the asset server and the schedules
        until(&mut app, "cues ready", &|a| a.world().resource::<Workshop>().cues.len() == sfx::ALL.len());
        until(&mut app, "menu theme", &|a| theme(a) == Some(Theme::Menu));
        until(&mut app, "study composed", &|a| matches!(a.world().resource::<Jukebox>().shelf.get(&Theme::Study), Some(Some(_))));
        println!("slowest frame while composing: {:.1} ms", worst.get() * 1000.0);
        assert!(worst.get() < 0.1, "synthesis must stay off the main thread");
        app.world_mut().write_message(StartGame { game: crate::sim::Game::new(1), mode: Mode::Solo, era: Era::Curator, skip_intro: true });
        run(&mut app, 3.2);
        assert_eq!(theme(&app), Some(Theme::Study)); assert_eq!(app.world().resource::<Jukebox>().decks.len(), 1, "menu deck gone");
        for (s, era) in [(Sfx::Clunk, None), (Sfx::Clunk, None), (Sfx::Steam, Some(Era::Archivist)), (Sfx::Tick, Some(Era::Curator))] { app.world_mut().write_message(Fx(Effect::Sfx { sfx: s, era }, None)); }
        app.world_mut().write_message(PlaySfx(Sfx::Honk));
        app.update(); app.update();
        let shots = |a: &mut App| { let mut q = a.world_mut().query::<(&OneShot, &AudioSink)>(); q.iter(a.world()).count() };
        assert_eq!(shots(&mut app), 3, "one clunk, one tick, one honk; steam belongs to the other era");
        until(&mut app, "one-shots finish", &|a| { let mut q = a.world_mut().query::<&OneShot>(); q.iter(a.world()).count() == 0 });
        app.world_mut().write_message(Speak { speaker: "Barnaby".into(), text: "Oh dear, oh dear.".into(), secs: 0.0 });
        app.world_mut().write_message(Speak { speaker: "THE GOOSE".into(), text: "Honk.".into(), secs: 0.5 });
        until(&mut app, "speaks", &|a| a.world().resource::<Barnaby>().talking);
        until(&mut app, "line over", &|a| !a.world().resource::<Barnaby>().talking);
        assert_eq!(shots(&mut app), 0, "the goose is not voiced");
        app.world_mut().write_message(Speak { speaker: "BARNABY".into(), text: "I could go on about this for a very long time indeed, and I shall.".into(), secs: 0.0 });
        until(&mut app, "speaks again", &|a| a.world().resource::<Barnaby>().talking);
        app.world_mut().write_message(ClearSpeech); run(&mut app, 0.3);
        assert!(!app.world().resource::<Barnaby>().talking && shots(&mut app) == 0);
    }
}
