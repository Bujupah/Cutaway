//! Fonts, colours and widget builders shared by all UI. (Owner: theme agent; signatures below are stable.)
//! Sizes: `text()` takes multiples of the root size, so everything follows Settings::text_scale through `RemSize`.
//! Paper surfaces, ink outlines and golden selections match the illustrated menu.
//! Cooler accents identify the Archivist's era. High contrast keeps solid surfaces.
use super::focus::{Btn, Focus, FocusVisible, Pressed};
use crate::{core::{AppState, Flow, Session}, settings::Settings, sim::Era};
use bevy::{color::Mix, picking::hover::Hovered, prelude::*, ui::{ComputedUiRenderTargetInfo, IgnoreScroll}, ui_widgets::ScrollArea};

pub const INK: Color = Color::srgb_u8(21, 63, 60);
pub const PAPER: Color = Color::srgb_u8(255, 249, 233);
pub const BRASS: Color = Color::srgb_u8(255, 202, 87);
pub const SKY: Color = Color::srgb_u8(188, 231, 253);
pub const TEAL: Color = Color::srgb_u8(16, 110, 108);
pub const SOFT: Color = Color::srgb_u8(65, 94, 88);
pub const CARD: Color = INK;
pub const DIM: Color = Color::srgba(0.035, 0.145, 0.14, 0.55);

#[derive(Resource)]
struct Fonts { body: Handle<Font>, display: Handle<Font> }
#[derive(Component)]
pub(super) struct DisplayFace;

fn load_fonts(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Fonts {
        body: assets.load("fonts/nunito.ttf"),
        display: assets.load("fonts/caprasimo.ttf"),
    });
}

// Also cover editable fields and spans created outside the widget builders.
fn typefaces(fonts: Res<Fonts>, mut q: Query<(&mut TextFont, Has<DisplayFace>), Added<TextFont>>) {
    for (mut font, heading) in &mut q {
        font.font = if heading { fonts.display.clone() } else { fonts.body.clone() }.into();
    }
}

pub fn heading(s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (text(s, size, color), DisplayFace)
}

/// How the UI looks right now. Follows the viewed era and the accessibility settings.
#[derive(Resource, Clone, Copy, PartialEq, Debug)] pub struct Look { pub era: Era, pub contrast: bool, /// reduce motion: snap instead of animating
    pub still: bool }
impl Default for Look { fn default() -> Self { Self { era: Era::Curator, contrast: false, still: false } } }
/// The colour asked for by the author of a text or icon; what is shown may be adjusted (buttons, high contrast).
#[derive(Component, Clone, Copy, Debug)] pub struct Ink(pub Color);
/// Era skin of a card. `None` follows `Look`.
#[derive(Component, Clone, Copy, Debug, Default)] #[require(ScrollArea, Thumbed, BoxShadow, BackgroundGradient, BorderGradient)] pub struct CardSkin(pub Option<Era>);
/// Skin and animation state of a themed button. `None` follows `Look`.
#[derive(Component, Clone, Copy, Debug, Default)] #[require(UiTransform, BoxShadow, BackgroundGradient)] pub struct BtnSkin { pub era: Option<Era>, fill: Option<Fill>, hover: f32, press: f32, on: f32, ring: f32, painted: bool }
/// Explicit fills for primary actions and era-specific shortcuts.
#[derive(Clone, Copy, Debug)]
pub(super) enum Fill { Cream, Gold, Sky }
impl BtnSkin {
    pub fn era(e: Era) -> Self { Self { era: Some(e), ..default() } }
    pub(super) fn filled(fill: Fill) -> Self { Self { fill: Some(fill), ..default() } }
}
/// Tooltip, shown on hover or keyboard focus. Flips and slides to stay inside the window.
#[derive(Component, Clone, Debug)] #[require(Hovered)] pub struct Tip(pub String);
/// Grow in from 94% when spawned (no-op with reduce motion).
#[derive(Component, Clone, Copy, Debug, Default)] #[require(UiTransform)] pub struct PopIn(pub f32);
/// Shows a slim scroll thumb while a `ScrollArea` overflows.
#[derive(Component, Clone, Copy, Debug)] pub struct Thumbed(pub Color);
impl Default for Thumbed { fn default() -> Self { Self(TEAL) } }
#[derive(Component)] struct Thumb;
#[derive(Component)] struct TipBox(Entity);

/// Text at `rem` times the base size (1.0 = 20 px at 100%).
pub fn text(s: impl Into<String>, rem: f32, color: Color) -> impl Bundle { (Text::new(clean(&s.into())), TextFont { font_size: FontSize::Rem(rem), ..default() }, TextColor(color), Ink(color)) }
/// Icon image (`GlyphIcons::get`) tinted with `color`, `size` in rem.
pub fn icon(img: Handle<Image>, size: f32, color: Color) -> impl Bundle { (ImageNode { image: img, color, ..default() }, Node { width: Val::Rem(size), height: Val::Rem(size), flex_shrink: 0.0, ..default() }, Ink(color)) }
/// Standard button with a label. React to `focus::Pressed(entity)`.
pub fn button(label: impl Into<String>) -> impl Bundle { (btn_base(), children![(text(label, 0.95, PAPER), TextLayout::justify(Justify::Center))]) }
/// Icon-only or icon + label button.
pub fn icon_button(img: Handle<Image>, label: impl Into<String>) -> impl Bundle {
    let label = label.into();
    let gap = if label.is_empty() { 0.0 } else { 0.4 };
    (Btn::default(), BtnSkin::default(), Node { column_gap: Val::Rem(gap), ..btn_node() }, BorderColor::all(BRASS), BackgroundColor(Color::NONE), children![icon(img, 1.6, PAPER), text(label, 0.85, PAPER)])
}
/// A fixed hit area independent of text scale. The same label powers focus
/// and pointer hints and the accessible name of the Bevy button.
pub fn tool(img: Handle<Image>, label: impl Into<String>) -> impl Bundle {
    let label = label.into();
    (bevy::ui_widgets::Button, Btn::default(), BtnSkin::default(), Tip(label.clone()), Name::new(label),
        Node { min_width: px(50), min_height: px(50), padding: UiRect::all(px(7)),
            border_radius: BorderRadius::MAX, ..btn_node() },
        BorderColor::all(BRASS), BackgroundColor(Color::NONE),
        children![(Pickable::IGNORE, ImageNode { image: img, color: PAPER, ..default() },
            Node { width: px(29), height: px(29), ..default() }, Ink(PAPER))])
}
fn tool_names(mut buttons: Query<(&Tip, &mut bevy::a11y::AccessibilityNode), Changed<Tip>>) {
    for (tip, mut node) in &mut buttons { node.0.set_label(tip.0.as_str()); }
}

/// Layout of a themed button, for custom ones: `(Btn::default(), BtnSkin::default(), btn_node(), BorderColor::DEFAULT, children..)`.
pub fn btn_node() -> Node { Node { min_height: px(48), min_width: px(0), padding: UiRect::axes(rem(0.55), rem(0.32)), column_gap: Val::Rem(0.4), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(18)), flex_shrink: 0.0, ..default() } }
fn btn_base() -> impl Bundle { (Btn::default(), BtnSkin::default(), btn_node(), BorderColor::all(BRASS), BackgroundColor(Color::NONE)) }
/// Four equal elliptical corners, radii in rem.
pub fn corners(x: f32, y: f32) -> BorderRadius { let c = CornerRadius { x: Val::Rem(x), y: Val::Rem(y) }; BorderRadius { top_left: c, top_right: c, bottom_right: c, bottom_left: c } }
/// Rounded card used for overlays (column layout). Use dark ink on paper.
/// Width is a rem preference; the padded shell caps both axes so short screens scroll instead of clipping.
pub fn card(width_rem: f32) -> impl Bundle { (CardSkin::default(), Node { width: Val::Rem(width_rem), max_width: percent(100), max_height: percent(100), flex_direction: FlexDirection::Column, row_gap: px(10), padding: UiRect::all(px(15)), border: UiRect::all(px(3)), border_radius: BorderRadius::all(px(26)), overflow: Overflow::clip(), flex_shrink: 1.0, min_height: px(0), ..default() }, BorderColor::all(INK), BackgroundColor(PAPER)) }
/// Body that fills leftover card space and scrolls. Pair with a header that does not shrink.
/// Use `flex_basis: 0` inside a card with a definite height so leftover space scrolls instead of clipping.
pub fn card_body() -> Node { Node { flex_direction: FlexDirection::Column, row_gap: Val::Rem(0.6), flex_grow: 1.0, flex_shrink: 1.0, flex_basis: px(0), min_height: px(0), overflow: Overflow { x: OverflowAxis::Clip, y: OverflowAxis::Scroll }, ..default() } }
/// Content-sized body that still shrinks and scrolls when the card hits `max_height`.
pub fn card_body_fit() -> Node { Node { flex_basis: Val::Auto, ..card_body() } }
/// Full-screen dimmed root that centres its child inside the safe area. Add your own marker; despawn to close.
pub fn overlay_root() -> impl Bundle { (Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }, BackgroundColor(DIM), GlobalZIndex(50), super::focus::FocusScope, super::safe_area::SafePad { extra: 10.0 }) }

/// The embedded font only has ASCII: swap typographic characters for ones that render. `text()` and every `Text` already go through this.
pub fn clean(s: &str) -> String {
    if s.is_ascii() { return s.into(); }
    let mut o = String::with_capacity(s.len());
    for c in s.chars() { match c {
        '\u{2014}' => o.push_str("--"), '\u{2013}' | '\u{2212}' | '\u{2010}' | '\u{2011}' | '\u{00B7}' => o.push('-'), '\u{2026}' => o.push_str("..."), '\u{2022}' | '\u{25CF}' => o.push('*'),
        '\u{201C}' | '\u{201D}' | '\u{00AB}' | '\u{00BB}' => o.push('"'), '\u{2018}' | '\u{2019}' => o.push('\''), '\u{2192}' => o.push_str("->"), '\u{2190}' => o.push_str("<-"), '\u{2191}' => o.push('^'), '\u{2193}' => o.push('v'),
        '\u{00D7}' => o.push('x'), '\u{00A0}' | '\u{202F}' => o.push(' '), '\u{00E9}' | '\u{00E8}' | '\u{00EA}' => o.push('e'), '\u{00E0}' | '\u{00E2}' | '\u{00E4}' => o.push('a'), '\u{00FC}' | '\u{00FB}' => o.push('u'), '\u{00F6}' | '\u{00F4}' => o.push('o'), '\u{00DF}' => o.push_str("ss"), '\u{00E7}' => o.push('c'), '\u{00B0}' => o.push_str(" deg"),
        c if c.is_ascii() => o.push(c), _ => o.push('?') } }
    o
}

pub fn hex(h: u32) -> Color { crate::palette::hex(h) }
/// Top-to-bottom two-colour gradient.
pub fn fade(top: Color, bottom: Color) -> Gradient { LinearGradient::to_bottom(vec![ColorStop::percent(top, 0.0), ColorStop::percent(bottom, 100.0)]).into() }
pub fn shadow(color: Color, y: f32, spread: f32, blur: f32) -> ShadowStyle { ShadowStyle { color, x_offset: px(0), y_offset: px(y), spread_radius: px(spread), blur_radius: px(blur) } }
/// WCAG relative luminance.
pub fn luminance(c: Color) -> f32 { let l = c.to_linear(); 0.2126 * l.red + 0.7152 * l.green + 0.0722 * l.blue }
/// High contrast: push light inks towards white and dark inks towards black until 7:1 on black / white.
fn lift(c: Color) -> Color {
    let light = luminance(c) > 0.18;
    let mut o = c.with_alpha(1.0);
    for _ in 0..12 { let l = luminance(o); if if light { l >= 0.32 } else { l <= 0.06 } { break; } o = o.mix(&if light { Color::WHITE } else { Color::BLACK }, 0.2); }
    o
}

/// Breakpoints use the space available after insets, UI scale and the player's text size.
/// A desktop browser can use the wide layout even though it accepts touch events.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Layout {
    pub narrow: bool,
    pub short: bool,
    pub tight: bool,
    pub compact: bool,
}

impl Layout {
    fn for_size(size: Vec2, scale: f32, text_size: f32) -> Self {
        let units = size / (scale * text_size);
        let narrow = units.x < 27.0 || size.x < 510.0;
        let short = units.y < 29.0 || size.y < 540.0;
        Self { narrow, short, tight: units.x < 19.0, compact: narrow || short || units.x < 51.0 }
    }
}

pub fn grid(columns: u16, gap: f32) -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::flex(columns, 1.0),
        column_gap: px(gap), row_gap: px(gap),
        flex_shrink: 0.0, min_width: px(0),
        ..default()
    }
}

fn fit_ui(camera: Query<&Camera, With<crate::bridge::camera::MainCam>>, area: Res<super::safe_area::SafeArea>,
    mut scale: ResMut<UiScale>, mut layout: ResMut<Layout>, root: Res<RemSize>) {
    let Some(size) = camera.single().ok().and_then(Camera::logical_viewport_size) else { return };
    let usable = size - vec2(area.left + area.right, area.top + area.bottom);
    if usable.min_element() <= 0.0 { return; }
    let factor = (size.x / 1280.0).min(size.y / 800.0).clamp(0.9, 1.2);
    if scale.0 != factor { scale.0 = factor; }
    layout.set_if_neq(Layout::for_size(usable, factor, root.0));
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, load_fonts)
        .add_systems(PostUpdate, typefaces.before(bevy::ui::UiSystems::Prepare));
    app.add_systems(Update, (tool_names, touch_targets).after(Flow::React));
    app.init_resource::<Layout>().init_resource::<Look>().add_systems(PreUpdate, (look, (update_rem, fit_ui).chain().after(super::safe_area::refresh)))
        .add_systems(Update, (thumbs, (cards, pop, buttons, inks, tips).chain().after(Flow::React)))
        .add_systems(PostUpdate, clean_all.before(bevy::ui::UiSystems::Prepare));
}

/// Keep the authored minimum for large tiles and restore it on a wider window.
#[derive(Component)]
struct OriginalMinimum(Val);
fn touch_targets(layout: Res<Layout>, scale: Res<UiScale>, rem: Res<RemSize>,
    mut buttons: Query<(Entity, &mut Node, Option<&OriginalMinimum>), With<Btn>>, mut commands: Commands) {
    let minimum = 44.0 / scale.0;
    for (e, mut n, original) in &mut buttons {
        let authored = original.map_or(n.min_height, |m| m.0);
        let height = match authored {
            Val::Auto => 0.0,
            Val::Px(px) => px,
            Val::Rem(r) => r * rem.0,
            _ => continue,
        };
        if (layout.compact || crate::platform::TOUCH) && height < minimum {
            if original.is_none() { commands.entity(e).try_insert(OriginalMinimum(authored)); }
            if n.min_height != px(minimum) { n.min_height = px(minimum); }
        } else if original.is_some() {
            n.min_height = authored;
            commands.entity(e).try_remove::<OriginalMinimum>();
        }
    }
}

fn clean_all(mut q: Query<&mut Text, Changed<Text>>) { for mut t in &mut q { if !t.0.is_ascii() { t.0 = clean(&t.0); } } }
fn update_rem(s: Res<Settings>, mut r: ResMut<RemSize>) { let v = 20.0 * s.text_scale.clamp(0.8, 2.0); if r.0 != v { r.0 = v; } }
fn look(s: Res<Settings>, session: Res<Session>, state: Res<State<AppState>>, mut l: ResMut<Look>) {
    l.set_if_neq(Look { era: if *state.get() == AppState::Playing { session.era } else { Era::Curator }, contrast: s.high_contrast, still: s.reduce_motion });
}

fn cards(l: Res<Look>, new: Query<Entity, Changed<CardSkin>>, mut q: Query<(Entity, &CardSkin, &mut BackgroundColor, &mut BackgroundGradient, &mut BorderColor, &mut BorderGradient, &mut BoxShadow)>) {
    let all = l.is_changed();
    if !all && new.is_empty() { return; }
    for (e, skin, mut bg, mut fill, mut line, mut edge, mut sh) in &mut q {
        if !all && !new.contains(e) { continue; }
        let bottom = if skin.0.unwrap_or(l.era) == Era::Curator { hex(0xFFF1CA) } else { hex(0xDDF4FF) };
        let outline = if l.contrast { Color::BLACK } else { INK };
        bg.0 = if l.contrast { Color::WHITE } else { PAPER };
        fill.0 = if l.contrast { vec![] } else { vec![fade(hex(0xFFFEF7), bottom)] };
        edge.0.clear();
        *line = BorderColor::all(outline);
        sh.0 = vec![shadow(outline, 5., 0., 0.), shadow(INK.with_alpha(0.30), 12., 0., 24.)];
    }
}
fn pop(time: Res<Time<Real>>, l: Res<Look>, mut q: Query<(Entity, &mut PopIn, &mut UiTransform)>, mut commands: Commands) {
    for (e, mut p, mut t) in &mut q {
        p.0 = if l.still { 1.0 } else { (p.0 + time.delta_secs().min(0.034) / 0.18).min(1.0) };
        let k = 1.0 - (1.0 - p.0).powi(3);
        t.scale = Vec2::splat(0.94 + 0.06 * k);
        t.translation = Val2::new(px(0), px(14.0 * (1.0 - k)));
        if p.0 >= 1.0 { *t = UiTransform::IDENTITY; commands.entity(e).try_remove::<PopIn>(); }
    }
}

struct Paint { top: Color, bottom: Color, edge: Color, ink: Color, under: Color }
fn mix(a: &Paint, b: &Paint, t: f32) -> Paint { let m = |a: Color, b: Color| a.mix(&b, t); Paint { top: m(a.top, b.top), bottom: m(a.bottom, b.bottom), edge: m(a.edge, b.edge), ink: m(a.ink, b.ink), under: m(a.under, b.under) } }
fn paint(era: Era, contrast: bool, s: &BtnSkin, disabled: bool) -> Paint {
    let p = |top, bottom, edge, ink, under| Paint { top: hex(top), bottom: hex(bottom), edge: hex(edge), ink: hex(ink), under: hex(under) };
    let (rest, hover, on) = match (contrast, era) {
        (true, _) => (p(0, 0, 0xFFFFFF, 0xFFFFFF, 0), p(0x202020, 0x202020, 0xFFE14D, 0xFFE14D, 0), p(0xFFE14D, 0xFFE14D, 0xFFFFFF, 0, 0)),
        (false, _) => {
            let paper = |top, bottom| p(top, bottom, 0x153F3C, 0x153F3C, 0x153F3C);
            let default = if era == Era::Archivist { Fill::Sky } else { Fill::Cream };
            let (rest, hover) = match s.fill.unwrap_or(default) {
                Fill::Cream => (paper(0xFFFCF1, 0xFFF3CF), paper(0xFFFFFF, 0xFFF9E9)),
                Fill::Gold => (paper(0xFFE395, 0xFFCA57), paper(0xFFEDB6, 0xFFDA76)),
                Fill::Sky => (paper(0xF5FDFF, 0xBCE7FD), paper(0xFFFFFF, 0xDBF5FF)),
            };
            (rest, hover, paper(0xFFE395, 0xFFCA57))
        }
    };
    let hot = mix(&rest, &hover, s.hover);
    let on = mix(&on, &Paint { top: on.top.mix(&Color::WHITE, 0.12), bottom: on.bottom.mix(&Color::WHITE, 0.12), ..on }, s.hover);
    let mut o = mix(&hot, &on, s.on);
    if disabled { let g = o.top.mix(&o.bottom, 0.5); o.ink = o.ink.mix(&g, 0.45); o.edge = o.edge.mix(&g, 0.7); o.top = g; o.bottom = g; }
    else if s.press > 0.0 { o.top = o.top.mix(&o.bottom, s.press * 0.9); }
    o
}
fn buttons(time: Res<Time<Real>>, l: Res<Look>, mouse: Res<ButtonInput<MouseButton>>, focus: Res<Focus>, vis: Res<FocusVisible>, mut pressed: MessageReader<Pressed>, children: Query<&Children>,
    mut q: Query<(Entity, Ref<Btn>, &Hovered, &mut BtnSkin, &mut BackgroundGradient, &mut BorderColor, &mut BoxShadow, &mut UiTransform)>, mut inks: Query<(Option<&mut TextColor>, Option<&mut ImageNode>), With<Ink>>, fresh: Query<(), Added<Ink>>) {
    let hits: Vec<Entity> = pressed.read().map(|p| p.0).collect();
    let dt = time.delta_secs().min(0.05);
    for (e, b, h, mut s, mut fill, mut edge, mut sh, mut tf) in &mut q {
        let over = h.0 && !b.disabled;
        let ring = vis.0 && focus.0 == Some(e);
        let goal = [over || ring, over && mouse.pressed(MouseButton::Left), b.on, ring].map(|x| if x { 1.0 } else { 0.0 });
        let mut now = [s.hover, s.press, s.on, s.ring];
        if hits.contains(&e) { now[1] = 1.0; }
        let was = now;
        for i in 0..4 { let step = if l.still || !s.painted { 1.0 } else { dt / [0.11, 0.09, 0.14, 0.08][i] }; now[i] += (goal[i] - now[i]).clamp(-step, step); }
        let kids = children.iter_descendants(e).any(|c| fresh.contains(c));
        if s.painted && was == now && !hits.contains(&e) && !b.is_changed() && !l.is_changed() && !kids { continue; }
        [s.hover, s.press, s.on, s.ring] = now;
        s.painted = true;
        let era = s.era.unwrap_or(l.era);
        let p = paint(era, l.contrast, &s, b.disabled);
        fill.0 = vec![fade(p.top, p.bottom)];
        *edge = BorderColor::all(p.edge);
        // The key sits on a solid lip and sinks into it when pressed or selected.
        let sink = if b.disabled { 1.0 } else { s.press.max(s.on * 0.6) };
        let depth = if s.fill.is_some() { 4.0 } else { 3.0 };
        let lip = depth * (1.0 - sink);
        sh.0 = vec![shadow(p.under, lip, 0.0, 0.0)];
        if s.ring > 0.0 { sh.0.push(shadow(Color::BLACK.with_alpha(0.85 * s.ring), 0.0, 7.0, 1.0)); }
        let lift = if s.fill.is_some() { 3.0 * s.hover } else { 1.5 * s.hover };
        tf.translation = Val2::new(px(0), px(if l.still { 0.0 } else { depth * sink - lift }));
        for c in children.iter_descendants(e) { if let Ok((t, i)) = inks.get_mut(c) { if let Some(mut t) = t { t.0 = p.ink; } if let Some(mut i) = i { i.color = p.ink; } } }
    }
}
/// High contrast for loose text: remembers the authored colour so it can be restored.
fn inks(l: Res<Look>, mut q: Query<(Ref<TextColor>, &mut Ink)>, mut set: Query<Entity, With<Ink>>, mut commands: Commands, mut was: Local<bool>) {
    let flip = *was != l.contrast;
    if !l.contrast && !flip { return; }
    *was = l.contrast;
    for e in &mut set {
        let Ok((c, mut ink)) = q.get_mut(e) else { continue };
        if l.contrast {
            if !flip && !c.is_changed() { continue; }
            if c.0 != lift(ink.0) { ink.0 = c.0; }
            let v = lift(ink.0);
            if c.0 != v { commands.entity(e).try_insert(TextColor(v)); }
        } else { commands.entity(e).try_insert(TextColor(ink.0)); }
    }
}

/// Top-left corner for a popup of `size` next to `anchor`: above, or below when there is no room, slid sideways to fit.
pub fn place_tip(anchor: Rect, size: Vec2, window: Vec2) -> Vec2 {
    const GAP: f32 = 10.0; const EDGE: f32 = 8.0;
    let above = anchor.min.y - GAP - size.y;
    let y = if above >= EDGE { above } else { anchor.max.y + GAP };
    vec2(anchor.center().x - size.x / 2.0, y).clamp(Vec2::splat(EDGE), (window - size - EDGE).max(Vec2::splat(EDGE)))
}
fn tips(mut clicks: MessageReader<Pressed>, time: Res<Time<Real>>, l: Res<Look>, focus: Res<Focus>, vis: Res<FocusVisible>, q: Query<(Entity, &Tip, &Hovered, &ComputedNode, &UiGlobalTransform, &ComputedUiRenderTargetInfo, &InheritedVisibility)>,
    mut open: Query<(Entity, &TipBox, &mut Node, &ComputedNode, &mut Visibility), Without<Tip>>, mut commands: Commands, mut wait: Local<(Option<Entity>, f32)>) {
    let target = q.iter().filter(|t| t.6.get() && !t.1.0.is_empty() && (t.2.0 || vis.0 && focus.0 == Some(t.0))).min_by(|a, b| (a.3.size.x * a.3.size.y).total_cmp(&(b.3.size.x * b.3.size.y)));
    let id = target.as_ref().map(|t| t.0);
    if wait.0 != id { *wait = (id, 0.0); }
    // Once activated, don't obscure a newly opened chooser or the scenery.
    if clicks.read().any(|p| Some(p.0) == id) { wait.1 = f32::NEG_INFINITY; }
    wait.1 += time.delta_secs();
    let mut live = false;
    for (e, of, mut n, c, mut v) in &mut open {
        let Some(t) = target.as_ref().filter(|t| t.0 == of.0 && wait.1 > 0.35) else { commands.entity(e).try_despawn(); continue };
        live = true;
        if c.size.x <= 0.0 { continue; }
        let k = t.3.inverse_scale_factor;
        let p = place_tip(Rect::from_center_size(t.4.translation * k, t.3.size * k), c.size * k, t.5.logical_size());
        if (n.left, n.top) != (px(p.x), px(p.y)) { n.left = px(p.x); n.top = px(p.y); }
        v.set_if_neq(Visibility::Inherited);
    }
    if live || wait.1 <= 0.35 { return; }
    let Some(t) = target else { return };
    let (bg, edge) = if l.contrast { (Color::BLACK, Color::WHITE) } else { (INK, BRASS) };
    commands.spawn((TipBox(t.0), Node { position_type: PositionType::Absolute, max_width: Val::Rem(18.0), padding: UiRect::axes(Val::Rem(0.6), Val::Rem(0.35)), border: UiRect::all(px(1)), border_radius: corners(0.5, 0.35), ..default() },
        BackgroundColor(bg), BorderColor::all(edge), GlobalZIndex(900), Visibility::Hidden, Pickable::IGNORE)).with_child((text(t.1.0.clone(), 0.8, PAPER), Pickable::IGNORE));
}

fn thumbs(l: Res<Look>, q: Query<(Entity, &Thumbed, &ComputedNode, &ScrollPosition, Option<&Children>)>, mut t: Query<(&mut Node, &mut BackgroundColor), With<Thumb>>, mut commands: Commands) {
    for (e, c, n, pos, kids) in &q {
        let (view, all) = (n.size.y, n.content_size.y);
        let over = view > 0.0 && all > view + 2.0;
        let mine = kids.and_then(|k| k.iter().find(|k| t.contains(*k)));
        let Some(id) = mine else {
            if over { commands.entity(e).with_child((Thumb, Node { position_type: PositionType::Absolute, right: px(3), width: px(5), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(c.0), IgnoreScroll(BVec2::TRUE), Pickable::IGNORE)); }
            continue;
        };
        let (mut node, mut bg) = t.get_mut(id).unwrap();
        let k = n.inverse_scale_factor;
        let (track, inset) = ((view * k - 28.0).max(1.0), 14.0);
        let frac = (view / all).clamp(0.08, 1.0);
        let at = (pos.y / ((all - view) * k).max(1.0)).clamp(0.0, 1.0);
        let want = Node { display: if over { Display::Flex } else { Display::None }, top: px((inset + at * track * (1.0 - frac)).round()), height: px((track * frac).round()), ..node.clone() };
        if *node != want { *node = want; }
        bg.set_if_neq(BackgroundColor(if l.contrast { Color::BLACK } else { c.0 }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breakpoints_respect_orientation_and_type() {
        let landscape = Layout::for_size(vec2(756., 369.), 0.9, 20.);
        let portrait = Layout::for_size(vec2(390., 760.), 0.9, 20.);
        assert!(landscape.short && !landscape.narrow);
        assert!(portrait.narrow && !portrait.short);
        assert!(!Layout::for_size(vec2(1280., 720.), 0.9, 20.).compact);
        assert!(Layout::for_size(vec2(844., 390.), 0.9, 40.).narrow);
    }
}
