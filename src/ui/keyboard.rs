//! The game's own on-screen keyboard, for fingers. It stands in for the system one, which covers half of a landscape
//! phone, knows nothing about join codes and looks like it came from another game.
//! It opens when a text field is focused by touch, and edits the field through the same filters as real keys.
//! `CUTAWAY_KEYS=1` shows it for the mouse as well (debug builds).
use super::{safe_area::SafeArea, theme::{self, INK}};
use crate::{audio::PlaySfx, core::Flow, face::GlyphIcons, settings::Settings, sim::{Sfx, wire::code_words}};
use bevy::{input::{ButtonState, InputSystems, keyboard::{Key, KeyboardInput}}, input_focus::{AcquireFocus, InputFocus},
    picking::pointer::{PointerAction, PointerId, PointerInput}, prelude::*, text::{EditableText, TextEdit}, ui_widgets::ScrollIntoView, window::PrimaryWindow};

/// Put on a text field: which keys it needs, and what its big key says.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keys { Code, Name, Seed, Chat, Answer }
impl Keys {
    fn enter(self) -> &'static str { match self { Keys::Code => "Join", Keys::Name | Keys::Seed => "Done", Keys::Chat => "Send", Keys::Answer => "Submit" } }
    /// Codes, seeds and answers do not care about case, so their keys are plain capitals.
    fn capitals(self) -> bool { !matches!(self, Keys::Name | Keys::Chat) }
    /// The key beside the space bar.
    fn mark(self) -> char { match self { Keys::Chat => '?', _ => '-' } }
    fn rows(self, numbers: bool) -> [&'static str; 3] {
        if !numbers { return ["QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM"]; }
        match self {
            Keys::Code => ["12345", "67890", ".:-_[]"],
            Keys::Seed => ["12345", "67890", "-"],
            _ => ["1234567890", "-/:;()'&@", ".,?!+=#"],
        }
    }
}

/// Unlabelled keys carry an icon.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Cap { Char(char), Space, Shift, Page, Erase, Hide, Enter, /// n-th suggestion
    Word(usize) }
#[derive(Component)] struct Root;
/// Text of a key, and of the bubble above it.
#[derive(Component, Clone, Copy)] struct Label(Cap);
#[derive(Component, Clone, Copy)] struct Bubble(char);

#[derive(Resource, Default)]
pub struct Keyboard {
    /// The last press came from a finger.
    touch: bool,
    /// Last field somebody pressed on.
    pub(crate) tapped: Option<Entity>,
    field: Option<Entity>,
    numbers: bool, shift: bool,
    /// Fingers down, and seconds until an erase repeats.
    held: Vec<(PointerId, Cap, f32)>,
    words: Vec<&'static str>,
    enter: bool, leave: bool,
    built: String, rise: f32,
}
impl Keyboard { pub fn open(&self) -> bool { self.field.is_some() } }

const MOBILE: bool = cfg!(any(target_os = "ios", target_os = "android"));
const WORDS: usize = 5;

pub fn plugin(app: &mut App) {
    app.init_resource::<Keyboard>().add_observer(notice)
        .add_systems(PreUpdate, enter.before(InputSystems))
        .add_systems(Update, (follow, erase, build, paint).chain().after(Flow::React))
        .add_systems(PostUpdate, no_system_keyboard);
}

/// What was pressed, and with what. Runs before the field takes the focus.
fn notice(ev: On<PointerPress>, mut k: ResMut<Keyboard>, fields: Query<(), With<EditableText>>, kids: Query<&Children>, keys: Query<(), Or<(With<Cap>, With<Root>)>>) {
    if ev.entity != ev.original_event_target() || keys.contains(ev.entity) { return; }
    k.touch = matches!(ev.pointer.id, PointerId::Touch(_));
    // The padded frame around a field can receive the tap as well.
    k.tapped = std::iter::once(ev.entity).chain(kids.iter_descendants(ev.entity)).find(|e| fields.contains(*e));
}

/// The big key is an ordinary Return for whoever owns the field.
fn enter(mut k: ResMut<Keyboard>, mut focus: ResMut<InputFocus>, window: Query<Entity, With<PrimaryWindow>>, mut keys: MessageWriter<KeyboardInput>) {
    if k.leave { k.leave = false; focus.clear(); }
    if !k.enter { return; }
    k.enter = false;
    let Ok(window) = window.single() else { return };
    for state in [ButtonState::Pressed, ButtonState::Released] {
        keys.write(KeyboardInput { key_code: KeyCode::Enter, logical_key: Key::Enter, state, text: Some("\r".into()), repeat: false, window });
    }
}

/// Half-typed word of a code, if it is still one of the two words.
fn stem(value: &str) -> Option<&str> { (value.matches('-').count() < 2).then(|| value.rsplit('-').next().unwrap_or("")).filter(|w| w.chars().all(|c| c.is_ascii_alphabetic())) }

/// Open for the focused field, close with it, and keep suggestions and shift in step with the text.
fn follow(mut k: ResMut<Keyboard>, mut focus: ResMut<InputFocus>, fields: Query<(Entity, Ref<EditableText>, &Keys)>, mut was: Local<String>, mut commands: Commands, mut frames: Local<u8>) {
    let forced = cfg!(debug_assertions) && std::env::var_os("CUTAWAY_KEYS").is_some();
    let now = focus.get().and_then(|e| fields.get(e).ok()).filter(|_| MOBILE || k.touch || forced);
    // Puzzle panels focus their field at once. With a finger, let people read the puzzle first.
    if let Some((e, _, Keys::Answer)) = now && k.tapped != Some(e) { focus.clear(); return; }
    let field = now.as_ref().map(|f| f.0);
    let fresh = k.field != field;
    if fresh { (k.field, k.numbers, k.shift) = (field, false, false); k.held.clear(); was.clear(); *frames = 0; }
    let Some((e, text, keys)) = now else { return };
    // The page has shrunk to make room by now.
    if *frames < 4 { *frames += 1; if *frames == 4 { commands.trigger(ScrollIntoView { entity: e }); } }
    let value = text.value().to_string();
    if !fresh && *was == value { return; }
    if fresh && *keys == Keys::Seed { k.numbers = true; }
    if !keys.capitals() { k.shift = value.is_empty() || *keys == Keys::Name && value.ends_with(' '); }
    if *keys == Keys::Code {
        k.words = stem(&value).map(|s| code_words(s).filter(|w| *w != s.to_uppercase() || !value.ends_with('-')).take(WORDS).collect()).unwrap_or_default();
        // Two words, then a number. Going back over the dash brings the letters back.
        let dashes = value.matches('-').count();
        if dashes == 2 && was.matches('-').count() < 2 { k.numbers = true; } else if dashes < 2 && was.matches('-').count() == 2 { k.numbers = false; }
    } else if !k.words.is_empty() { k.words.clear(); }
    *was = value;
}

fn act(k: &mut Keyboard, cap: Cap, kind: Keys, text: &mut EditableText, focus: &mut InputFocus) {
    let mut put = |s: String| text.queue_edit(TextEdit::Insert(s.into()));
    match cap {
        Cap::Char(c) => { put(if c.is_ascii_alphabetic() && !kind.capitals() && !k.shift { c.to_ascii_lowercase() } else { c }.to_string()); k.shift = false; }
        Cap::Space => put(if kind == Keys::Code { "-" } else { " " }.into()),
        Cap::Word(i) => {
            let value = text.value().to_string();
            if let (Some(word), Some(s)) = (k.words.get(i), stem(&value)) {
                for _ in 0..s.len() { text.queue_edit(TextEdit::Backspace); }
                text.queue_edit(TextEdit::Insert(format!("{word}-").into()));
            }
        }
        Cap::Shift => k.shift = !k.shift,
        Cap::Page => k.numbers = !k.numbers,
        Cap::Erase => text.queue_edit(TextEdit::Backspace),
        Cap::Hide => focus.clear(),
        Cap::Enter => { k.enter = true; k.leave = kind == Keys::Answer; }
    }
}

/// A press anywhere on the keyboard counts for the nearest key: thumbs miss.
fn press(ev: On<PointerPress>, mut k: ResMut<Keyboard>, keys: Query<(&Cap, &ComputedNode, &UiGlobalTransform, &ComputedUiRenderTargetInfo, &InheritedVisibility)>, scale: Res<UiScale>,
    mut fields: Query<(&mut EditableText, &Keys)>, mut focus: ResMut<InputFocus>, mut sfx: MessageWriter<PlaySfx>) {
    if ev.button != PointerButton::Primary { return; }
    let Some((mut text, kind)) = k.field.and_then(|f| fields.get_mut(f).ok()) else { return };
    let near = keys.iter().filter(|q| q.1.size.x > 0. && q.4.get()).map(|(cap, n, t, target, _)| {
        let at = ev.pointer.position * target.scale_factor() / scale.0;
        let r = Rect::from_center_size(t.translation, n.size);
        (*cap, (r.min - at).max(at - r.max).max(Vec2::ZERO).length() * n.inverse_scale_factor)
    }).min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((cap, _)) = near.filter(|n| n.1 < 24.) else { return };
    k.held.retain(|h| h.0 != ev.pointer.id);
    k.held.push((ev.pointer.id, cap, 0.4));
    sfx.write(PlaySfx(Sfx::UiClick));
    act(&mut k, cap, *kind, &mut text, &mut focus);
}

/// Fingers lift, wherever they went meanwhile. Holding the erase key repeats it.
fn erase(time: Res<Time<Real>>, mut inputs: MessageReader<PointerInput>, mut k: ResMut<Keyboard>, mut fields: Query<&mut EditableText>) {
    for i in inputs.read() { if matches!(i.action, PointerAction::Release(_) | PointerAction::Cancel) && k.held.iter().any(|h| h.0 == i.pointer_id) { k.held.retain(|h| h.0 != i.pointer_id); } }
    let (Some(field), true) = (k.field, k.held.iter().any(|h| h.1 == Cap::Erase)) else { return };
    let Ok(mut text) = fields.get_mut(field) else { return };
    for h in k.held.iter_mut().filter(|h| h.1 == Cap::Erase) {
        h.2 -= time.delta_secs();
        if h.2 <= 0. { h.2 = 0.07; text.queue_edit(TextEdit::Backspace); }
    }
}

/// Height of the keyboard and of one key, in logical pixels: a little more than half of a landscape phone.
fn measure(window: f32, bottom: f32, words: bool) -> (f32, f32) {
    let extra = bottom + 27. + if words { 36. } else { 0. };
    let key = ((window * 0.6 - extra) / 4.).clamp(34., 54.);
    (key * 4. + extra, key)
}

fn build(mut k: ResMut<Keyboard>, mut area: ResMut<SafeArea>, old: Query<Entity, With<Root>>, kinds: Query<&Keys>, camera: Query<&Camera, With<crate::bridge::camera::MainCam>>, scale: Res<UiScale>, set: Res<Settings>, icons: Res<GlyphIcons>, mut commands: Commands) {
    let size = camera.single().ok().and_then(Camera::logical_viewport_size).unwrap_or(vec2(844., 390.));
    let kind = k.field.and_then(|f| kinds.get(f).ok()).copied();
    let words = kind == Some(Keys::Code);
    let (height, cap) = measure(size.y, area.bottom, words);
    let want = if kind.is_some() { height } else { 0. };
    if area.keyboard != want { area.keyboard = want; }
    let key = kind.map(|kind| format!("{kind:?} {} {size} {} {area:?}", k.numbers, scale.0)).unwrap_or_default();
    if key == k.built { return; }
    if k.built.is_empty() { k.rise = 0.; }
    k.built = key;
    for e in &old { commands.entity(e).despawn(); }
    let Some(kind) = kind else { return };
    // From here on in UI units.
    let s = scale.0.max(0.01);
    let (cap, height) = (cap / s, height / s);
    let font = (20. * set.text_scale.clamp(0.8, 2.)).min(cap * 0.56);
    let gap = 5.;
    let row = || Node { width: percent(100), max_width: px(1000), height: px(cap), column_gap: px(gap), justify_content: JustifyContent::Center, ..default() };
    commands.spawn((Root, GlobalZIndex(200), Name::new("Keyboard"), Node {
        position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: px(-height), height: px(height),
        flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(gap / s),
        padding: UiRect::new(px(area.left / s + 6.), px(area.right / s + 6.), px(6), px(0)),
        border: UiRect::top(px(2.5)), border_radius: BorderRadius::top(px(18)), ..default()
    }, BackgroundColor(theme::hex(0xBFE6FB)), BorderColor::all(INK)))
        .observe(press)
        // Pressing a key must not take the focus away from the field.
        .observe(|mut ev: On<AcquireFocus>| ev.propagate(false))
        .with_children(|p| {
            let key = |p: &mut ChildSpawnerCommands, cap_: Cap, grow: f32| {
                let fill = match cap_ { Cap::Enter => theme::BRASS, Cap::Char(_) | Cap::Space | Cap::Word(_) => Color::WHITE, _ => theme::PAPER };
                let icon = match cap_ { Cap::Shift => Some(&icons.1.shift), Cap::Erase => Some(&icons.1.erase), Cap::Hide => Some(&icons.1.hide), _ => None };
                let title = match cap_ { Cap::Char(c) => c.to_string(), Cap::Enter => kind.enter().into(), Cap::Page => if k.numbers { "ABC" } else { "123" }.into(), Cap::Space if words => "-".into(), Cap::Space => "space".into(), _ => String::new() };
                let mut e = p.spawn((cap_, Name::new(match cap_ { Cap::Shift => "Shift".into(), Cap::Erase => "Erase".into(), Cap::Hide => "Hide keyboard".into(), _ => title.clone() }),
                    Node { flex_grow: grow, flex_basis: px(0), min_width: px(0), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::new(px(1.5), px(1.5), px(1.5), px(3)), border_radius: BorderRadius::all(px(10)), ..default() },
                    BorderColor::all(INK), BackgroundColor(fill)));
                e.with_children(|p| {
                    if let Some(i) = icon { p.spawn((Pickable::IGNORE, ImageNode { image: i.clone(), color: INK, ..default() }, Node { width: px(font * 1.25), height: px(font * 1.25), ..default() })); return; }
                    let small = !matches!(cap_, Cap::Char(_));
                    p.spawn((Pickable::IGNORE, Label(cap_), Text::new(title), TextFont { font_size: FontSize::Px(if small { font * 0.8 } else { font }), ..default() }, TextColor(INK), TextLayout::no_wrap()));
                    // The finger hides the key, so it shows above it.
                    if let Cap::Char(c) = cap_ {
                        p.spawn((Pickable::IGNORE, Bubble(c), Visibility::Hidden, ZIndex(5), Node { position_type: PositionType::Absolute, bottom: percent(104), width: px(cap * 1.15), height: px(cap * 1.1), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: px(2).all(), border_radius: BorderRadius::all(px(13)), ..default() },
                            BorderColor::all(INK), BackgroundColor(theme::hex(0xFFE395)))).with_child((Pickable::IGNORE, Label(cap_), Text::new(c), TextFont { font_size: FontSize::Px(font * 1.45), ..default() }, TextColor(INK)));
                    }
                });
            };
            if words { p.spawn((Pickable::IGNORE, Node { height: px((36. / s) - gap / s), ..row() })).with_children(|p| for i in 0..WORDS { key(p, Cap::Word(i), 1.); }); }
            let rows = kind.rows(k.numbers);
            for (i, letters) in rows.into_iter().enumerate() {
                p.spawn((Pickable::IGNORE, Node { padding: UiRect::horizontal(percent(if i == 1 && !k.numbers { 4.5 } else { 0. })), ..row() })).with_children(|p| {
                    if i == 2 && !k.numbers {
                        // The wide bar already types the dash of a code.
                        if words { p.spawn((Pickable::IGNORE, Node { flex_grow: 1.5, flex_basis: px(0), ..default() })); }
                        else { key(p, if kind.capitals() { Cap::Char(kind.mark()) } else { Cap::Shift }, 1.5); }
                    }
                    for c in letters.chars() { key(p, Cap::Char(c), 1.); }
                    if i == 2 { key(p, Cap::Erase, 1.5); }
                });
            }
            p.spawn((Pickable::IGNORE, row())).with_children(|p| {
                key(p, Cap::Page, 1.4);
                key(p, Cap::Hide, 1.2);
                key(p, Cap::Space, 4.6);
                if !kind.capitals() { key(p, Cap::Char(kind.mark()), 1.); }
                key(p, Cap::Enter, 2.4);
            });
        });
}

/// Slide in, press down, show capitals and suggestions.
fn paint(time: Res<Time<Real>>, mut k: ResMut<Keyboard>, set: Res<Settings>, mut root: Query<(&mut Node, &ComputedNode), With<Root>>, kinds: Query<&Keys>,
    mut caps: Query<(&Cap, &mut BackgroundColor, &mut Visibility), Without<Bubble>>, mut bubbles: Query<(&Bubble, &mut Visibility), Without<Cap>>, mut labels: Query<(&Label, &mut Text)>) {
    let Ok((mut node, _)) = root.single_mut() else { return };
    if k.rise < 1. {
        k.rise = if set.reduce_motion { 1. } else { (k.rise + time.delta_secs().min(0.05) / 0.16).min(1.) };
        if let Val::Px(h) = node.height { node.bottom = px(-h * (1. - k.rise).powi(3)); }
    } else if node.bottom != px(0) { node.bottom = px(0); }
    let Some(kind) = k.field.and_then(|f| kinds.get(f).ok()) else { return };
    let down = |c: Cap| k.held.iter().any(|h| h.1 == c);
    for (cap, mut bg, mut vis) in &mut caps {
        let base = match cap { Cap::Enter => theme::BRASS, Cap::Shift if k.shift => theme::BRASS, Cap::Char(_) | Cap::Space | Cap::Word(_) => Color::WHITE, _ => theme::PAPER };
        let want = if down(*cap) { theme::hex(0xFFE395) } else { base };
        if bg.0 != want { bg.0 = want; }
        if let Cap::Word(i) = cap { vis.set_if_neq(if *i < k.words.len() { Visibility::Inherited } else { Visibility::Hidden }); }
    }
    for (b, mut vis) in &mut bubbles { vis.set_if_neq(if down(Cap::Char(b.0)) { Visibility::Inherited } else { Visibility::Hidden }); }
    for (l, mut text) in &mut labels {
        let want = match l.0 {
            Cap::Char(c) if c.is_ascii_alphabetic() => if kind.capitals() || k.shift { c } else { c.to_ascii_lowercase() }.to_string(),
            Cap::Word(i) => k.words.get(i).copied().unwrap_or_default().into(),
            _ => continue,
        };
        if text.0 != want { text.0 = want; }
    }
}

/// Bevy asks the system for its keyboard whenever a field has focus. Take that back before the window hears of it.
fn no_system_keyboard(k: Res<Keyboard>, mut window: Query<&mut Window, With<PrimaryWindow>>) {
    if !MOBILE && !k.open() { return; }
    if let Ok(mut w) = window.single_mut() && w.ime_enabled { w.ime_enabled = false; }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn leaves_room_for_the_page() {
        for (h, bottom) in [(320., 0.), (360., 0.), (390., 21.), (430., 21.), (768., 20.), (1024., 20.)] {
            let (all, key) = measure(h, bottom, true);
            assert!(key >= 34. && h - all >= h * 0.33, "{h}: {all}, keys {key}");
        }
    }
    #[test]
    fn half_typed_words() {
        assert_eq!(stem("GO"), Some("GO"));
        assert_eq!(stem("GOOSE-"), Some(""));
        assert_eq!(stem("GOOSE-va"), Some("va"));
        assert_eq!(stem("GOOSE-VALVE-4"), None);
        assert_eq!(stem("192.168"), None);
    }
}
