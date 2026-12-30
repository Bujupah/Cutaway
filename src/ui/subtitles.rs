//! Subtitle and SFX caption bar. (Owner: hud agent.)
use super::{safe_area::SafeArea, theme};
use crate::{bridge::input::{Act, Controls, key_for}, core::*, settings::Settings, sim::Effect};
use bevy::prelude::*;
use std::collections::VecDeque;
/// Queue a spoken line. `voiced` also triggers Barnaby's babble voice in audio.rs. secs = 0 => derive from length.
#[derive(Message, Clone, Debug)] pub struct Speak { pub speaker: String, pub text: String, pub secs: f32 }
/// Immediate SFX caption such as "HONK".
#[derive(Message, Clone, Debug)] pub struct Caption(pub String);
/// Drop everything queued (cinematic skipped).
#[derive(Message, Clone, Copy, Debug)] pub struct ClearSpeech;

/// Longest line in characters, and a comfortable reading speed in characters per second.
const LINE: usize = 40;
const CPS: f32 = 15.0;
const CAPTION_SECS: f32 = 1.8;
/// A caption stays at least this long before a newer one may push it out.
const CAPTION_MIN: f32 = 0.6;
const TAG: Color = Color::srgb(1.0, 0.83, 0.48);
const TEXT: Color = Color::srgb(0.98, 0.97, 0.94);

#[derive(Clone, Debug, PartialEq)] struct Page { tag: String, text: String, secs: f32 }
#[derive(Resource, Default)] struct Speech { pages: VecDeque<Page>, shown: f32, captions: Vec<(String, f32)> }
#[derive(Component)] struct Bar;
#[derive(Component)] struct Panel;
#[derive(Component)] struct Tag;
#[derive(Component)] struct Body;
#[derive(Component)] struct More;
#[derive(Component)] struct Sfx;
#[derive(Component)] struct SfxText;

pub fn plugin(app: &mut App) {
    app.add_message::<Speak>().add_message::<Caption>().add_message::<ClearSpeech>().init_resource::<Speech>()
        .add_systems(Startup, setup)
        .add_systems(Update, (forward, intake, advance, draw).chain().in_set(Flow::React));
}

fn setup(mut commands: Commands) {
    let chip = |pad: f32| Node { padding: UiRect::axes(Val::Rem(pad), Val::Rem(pad * 0.45)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(Val::Rem(0.6)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, max_width: percent(96), display: Display::None, ..default() };
    commands.spawn((Bar, Pickable::IGNORE, GlobalZIndex(60), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: Val::Rem(1.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Rem(0.3), ..default() })).with_children(|p| {
        p.spawn((Sfx, Pickable::IGNORE, chip(0.5), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE)))
            .with_child((SfxText, Pickable::IGNORE, theme::text("", 0.75, TEXT), TextLayout::justify(Justify::Center)));
        p.spawn((Panel, Pickable::IGNORE, chip(0.9), BackgroundColor(Color::NONE), BorderColor::all(Color::NONE))).with_children(|p| {
            p.spawn((Tag, Pickable::IGNORE, theme::text("", 1.0, TAG), TextLayout::justify(Justify::Center))).with_child((Body, TextSpan::default(), TextFont { font_size: FontSize::Rem(1.0), ..default() }, TextColor(TEXT)));
            p.spawn((More, Pickable::IGNORE, theme::text("", 0.65, TAG)));
        });
    });
}

/// Gameplay effects become speech and captions. Sounds of the other era are inaudible, so they are not captioned either.
fn forward(mut fx: MessageReader<Fx>, s: Res<Session>, state: Res<State<AppState>>, mut speak: MessageWriter<Speak>, mut cap: MessageWriter<Caption>) {
    for Fx(e) in fx.read() {
        match e {
            Effect::Say(t) => { speak.write(Speak { speaker: "BARNABY".into(), text: t.clone(), secs: 0.0 }); }
            Effect::Sfx { sfx, era } if *state.get() != AppState::Playing || era.is_none_or(|e| e == s.era) => if !sfx.caption().is_empty() { cap.write(Caption(sfx.caption().into())); },
            _ => {}
        }
    }
}

fn intake(mut speak: MessageReader<Speak>, mut cap: MessageReader<Caption>, mut clear: MessageReader<ClearSpeech>, state: Res<State<AppState>>, set: Res<Settings>, mut q: ResMut<Speech>) {
    // Clear first: a skip may be followed by a new line in the same frame.
    if clear.read().count() > 0 || (state.is_changed() && *state.get() == AppState::Menu) { *q = Speech::default(); }
    for s in speak.read() {
        if !set.subtitles || s.text.trim().is_empty() { continue; }
        q.pages.extend(pages(s));
        while q.pages.len() > 12 { q.pages.pop_front(); q.shown = 0.0; }
    }
    for Caption(t) in cap.read() {
        if !set.captions || t.is_empty() { continue; }
        if let Some(c) = q.captions.iter_mut().find(|c| c.0 == *t) { c.1 = c.1.max(CAPTION_SECS * 0.7); continue; }
        if q.captions.len() >= 3 { if CAPTION_SECS - q.captions[0].1 < CAPTION_MIN { continue; } q.captions.remove(0); }
        q.captions.push((t.clone(), CAPTION_SECS));
    }
}

fn advance(touches: Res<Touches>, time: Res<Time>, set: Res<Settings>, c: Res<Controls>, mouse: Option<Res<ButtonInput<MouseButton>>>, mut q: ResMut<Speech>) {
    let dt = time.delta_secs();
    if !q.captions.is_empty() { q.captions.iter_mut().for_each(|c| c.1 -= dt); q.captions.retain(|c| c.1 > 0.0); }
    let Some(page) = q.pages.front() else { return };
    let secs = page.secs;
    q.shown += dt;
    let poke = touches.any_just_pressed() || c.just(Act::Confirm) || c.just(Act::SkipCutscene) || mouse.is_some_and(|m| m.just_pressed(MouseButton::Left));
    if if set.hold_subtitles { poke && q.shown > 0.25 } else { q.shown >= secs } { q.pages.pop_front(); q.shown = 0.0; }
}

fn draw(q: Res<Speech>, set: Res<Settings>, state: Res<State<AppState>>, ov: Res<Overlay>, area: Res<SafeArea>, scale: Res<UiScale>, rem: Res<RemSize>, score: Query<(&ComputedNode, &UiGlobalTransform), With<crate::victory::ScorePanel>>,
    mut last: Local<Option<(Option<Page>, String, bool, bool, bool, usize, i32, i32)>>,
    mut nodes: Query<(&mut Node, Has<Bar>, Has<Panel>, Has<Sfx>, Has<More>), Or<(With<Bar>, With<Panel>, With<Sfx>, With<More>)>>,
    mut text: Query<(&mut Text, Has<Tag>, Has<More>), Or<(With<Tag>, With<SfxText>, With<More>)>>, mut body: Query<&mut TextSpan, With<Body>>,
    mut paint: Query<(&mut BackgroundColor, &mut BorderColor), Or<(With<Panel>, With<Sfx>)>>) {
    let page = if set.subtitles { q.pages.front().cloned() } else { None };
    let caps = if set.captions && score.is_empty() { q.captions.iter().map(|c| format!("[{}]", c.0)).collect::<Vec<_>>().join("  ") } else { String::new() };
    // Clear of the inventory strip while playing, low otherwise. Stay inside the safe area.
    let raised = *state.get() == AppState::Playing && !ov.open();
    let lift = area.bottom / scale.0.max(0.01) + if raised { 5.0 * rem.0 } else { rem.0 };
    // The final lines can outlast the film. Keep them in the open space beside the results.
    let space = score.single().ok().filter(|(n, _)| n.size.x > 0.).map(|(n, t)| {
        (t.translation.x - n.size.x * 0.5) * n.inverse_scale_factor - area.left / scale.0 - 18.
    }).filter(|w| *w > 140.);
    let key = (page, caps, raised, set.high_contrast, set.hold_subtitles, q.pages.len().min(2),
        lift.round() as i32, space.unwrap_or_default().round() as i32);
    if !area.is_changed() && !scale.is_changed() && last.as_ref() == Some(&key) { return; }
    for (mut n, bar, panel, sfx, _) in &mut nodes {
        if bar {
            n.bottom = px(lift);
            n.max_width = space.map_or(Val::Auto, px);
            n.left = px(area.left / scale.0.max(0.01) + 10.0);
            n.right = px(area.right / scale.0.max(0.01) + 10.0);
        }
        else { n.display = if if panel { key.0.is_some() } else if sfx { !key.1.is_empty() } else { set.hold_subtitles } { Display::Flex } else { Display::None }; }
    }
    // 0.9 keeps cream on black above 6:1 and the brass tag above 4.5:1 even over pure white.
    let (bg, line) = if set.high_contrast { (Color::BLACK, Color::WHITE) } else { (Color::srgba(0.02, 0.03, 0.04, 0.9), Color::srgba(1.0, 0.83, 0.48, 0.35)) };
    for (mut b, mut l) in &mut paint { b.0 = bg; *l = BorderColor::all(line); }
    for (mut t, tag, more) in &mut text {
        t.0 = if tag { key.0.as_ref().map(|p| p.tag.clone()).unwrap_or_default() } else if more && crate::platform::TOUCH { "Tap to continue".into() } else if more { format!("{} or click to continue", super::hud::key_name(key_for(Act::Confirm, &set.bindings))) } else { key.1.clone() };
    }
    for mut b in &mut body { b.0 = key.0.as_ref().map(|p| p.text.clone()).unwrap_or_default(); }
    *last = Some(key);
}

/// Split a spoken line into timed pages of at most two short lines, preferring sentence ends.
fn pages(s: &Speak) -> Vec<Page> {
    let tag = if s.speaker.trim().is_empty() { String::new() } else { format!("[{}]: ", s.speaker.trim().to_uppercase()) };
    let indent = tag.chars().count();
    let mut out: Vec<Vec<String>> = vec![];
    let mut cur: Vec<String> = vec![];
    for sentence in sentences(&s.text) {
        let joined = if cur.is_empty() { sentence.clone() } else { format!("{} {sentence}", cur.join(" ")) };
        let w = wrap(&joined, if out.is_empty() { indent } else { 0 });
        if w.len() <= 2 { cur = w; continue; }
        if !cur.is_empty() { out.push(std::mem::take(&mut cur)); }
        let w = wrap(&sentence, if out.is_empty() { indent } else { 0 });
        for c in w.chunks(2) { if !cur.is_empty() { out.push(std::mem::take(&mut cur)); } cur = c.to_vec(); }
    }
    if !cur.is_empty() { out.push(cur); }
    let total: usize = out.iter().flatten().map(|l| l.chars().count()).sum::<usize>().max(1);
    out.into_iter().enumerate().map(|(i, lines)| {
        let n: usize = lines.iter().map(|l| l.chars().count()).sum();
        Page { tag: if i == 0 { tag.clone() } else { String::new() }, text: lines.join("\n"), secs: (n as f32 / CPS + 0.5).max(1.5).max(s.secs * n as f32 / total as f32) }
    }).collect()
}
fn sentences(t: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for w in t.split_whitespace() {
        let cur = out.last_mut().unwrap();
        if !cur.is_empty() { cur.push(' '); }
        cur.push_str(w);
        if w.ends_with(['.', '!', '?']) { out.push(String::new()); }
    }
    out.retain(|s| !s.is_empty());
    out
}
/// Greedy wrap, then tighten the limit while the line count stays the same, so no word is left alone on a line.
fn wrap(t: &str, indent: usize) -> Vec<String> {
    let greedy = |max: usize| {
        let mut lines = vec![String::new()];
        let mut len = indent;
        for w in t.split_whitespace() {
            let n = w.chars().count();
            if len > 0 && len + 1 + n > max && !(lines.len() == 1 && lines[0].is_empty()) { lines.push(String::new()); len = 0; }
            let l = lines.last_mut().unwrap();
            if !l.is_empty() { l.push(' '); len += 1; }
            l.push_str(w); len += n;
        }
        lines
    };
    let mut best = greedy(LINE);
    for max in (indent + 8..LINE).rev() { let w = greedy(max); if w.len() > best.len() || w.iter().enumerate().any(|(i, l)| l.chars().count() + if i == 0 { indent } else { 0 } > max) { break; } best = w; }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_are_short_and_readable() {
        let long = "The window is clean. Seventy years later, a chalkboard is grateful. Please do not lean on the glass, the glazier has been dead since the war and his rates have only gone up!";
        let p = pages(&Speak { speaker: "Barnaby".into(), text: long.into(), secs: 0.0 });
        assert!(p.len() > 1);
        assert_eq!(p[0].tag, "[BARNABY]: ");
        for (i, x) in p.iter().enumerate() {
            let lines: Vec<_> = x.text.lines().collect();
            assert!(lines.len() <= 2, "{x:?}");
            for (j, l) in lines.iter().enumerate() { assert!(l.chars().count() + if i == 0 && j == 0 { x.tag.len() } else { 0 } <= LINE, "{x:?}"); }
            assert!(x.secs * CPS >= x.text.chars().count() as f32);
        }
        let back: Vec<String> = p.iter().map(|x| x.text.replace('\n', " ")).collect();
        assert_eq!(back.join(" "), long);
        assert!(pages(&Speak { speaker: "".into(), text: "HONK.".into(), secs: 4.0 })[0].secs >= 4.0);
    }
}
