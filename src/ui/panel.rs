//! Close-up panels: draws `Overlay::Panel(id)` from the declarative `sim::Panel`. (Owner: theme agent.)
use super::{focus::{Btn, FocusLast, FocusVisible, Pressed}, theme::{self, BtnSkin, Look, clean, corners, fade, hex, shadow}};
use crate::{bridge::input::{Act, Controls}, core::*, face::GlyphIcons, sim::*};
use bevy::{input_focus::{FocusCause, InputFocus, tab_navigation::TabIndex}, prelude::*, text::{EditableText, LetterSpacing, TextCursorStyle}, ui_widgets::{ScrollArea, TextInput}};

/// Seconds a panel stays up after the simulation withdrew it (puzzle solved).
const LINGER: f32 = 0.9;
#[derive(Component)] struct CloseBtn;
#[derive(Component)] pub struct Choice(pub u8);
#[derive(Component)] pub struct Submit;
#[derive(Component)] struct Placeholder;
/// Shortcut number on a button, shown while the keyboard is in use.
#[derive(Component)] struct Badge;
#[derive(Component)] struct Led;
/// Steps aside while the on-screen keyboard is up.
#[derive(Component)] struct Spare;
#[derive(Resource, Default)]
struct Open { key: Option<(PropId, Era)>, root: Option<Entity>, body: Option<Entity>, title: Option<Entity>, shown: Panel, rows: Vec<Entity>, gone: f32, sty: Option<Sty> }

/// What the panel is made of.
#[derive(Clone, Copy, PartialEq, Debug)] enum Stuff { /// cream card in a brass frame
    Museum, /// LCD in a moulded plastic bezel
    Plastic, /// cyanotype
    Blueprint }
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sty { small: bool, narrow: bool, /// enlarged text on a small screen
    large: bool, /// little to say: room for larger gaps
    airy: bool, /// centre short lines under the readouts and icons
    middle: bool, stuff: Stuff, id: PropId, era: Era, hc: bool, ink: Color, soft: Color, accent: Color, line: Color, tile: Color }
impl Sty {
    fn new(id: PropId, era: Era, hc: bool, layout: theme::Layout, rem: f32, p: &Panel) -> Self {
        let stuff = if id == PropId::Blueprint { Stuff::Blueprint } else if era == Era::Curator { Stuff::Museum } else { Stuff::Plastic };
        let [ink, soft, accent, line, tile] = match (hc, stuff) {
            (true, Stuff::Museum) => [0x000000, 0x000000, 0x000000, 0x000000, 0xFFFFFF],
            (true, _) => [0xFFFFFF, 0xFFFFFF, 0xFFE14D, 0xFFFFFF, 0x000000],
            (_, Stuff::Museum) => [0x153F3C, 0x415E58, 0x106E6C, 0x153F3C, 0xFFE395],
            (_, Stuff::Plastic) => [0xFFF9E9, 0xBCE7FD, 0xFFE395, 0x83C9C6, 0x106E6C],
            (_, Stuff::Blueprint) => [0xF0F7FF, 0xBCD6F2, 0xFFFFFF, 0x7FA8D6, 0x1B4A80],
        }.map(hex);
        Self { small: layout.compact, narrow: layout.narrow, large: layout.compact && rem > 24.0, airy: !layout.compact || bulk(p) * rem / 20.0 < 11.0,
            middle: !matches!(id, PropId::Phone | PropId::Chalkboard | PropId::Printer | PropId::Terminal), stuff, id, era, hc, ink, soft, accent, line, tile }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Open>().add_systems(Update, (input.in_set(Flow::Input), (sync, placeholder, badges, led, spare).chain().in_set(Flow::React)));
}

fn input(open: Res<Open>, keys: Res<ButtonInput<KeyCode>>, mut c: ResMut<Controls>, mut pressed: MessageReader<Pressed>, focus: Res<InputFocus>,
    closes: Query<(), With<CloseBtn>>, submits: Query<(), With<Submit>>, choices: Query<&Choice>, mut fields: Query<(Entity, &mut EditableText)>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut out: MessageWriter<Intent>) {
    let Some((id, era)) = open.key else { pressed.clear(); return };
    if *ov != Overlay::Panel(id) { pressed.clear(); return; }
    let mut close = c.just(Act::Back);
    let field = open.rows.iter().find_map(|r| fields.iter().find(|(e, _)| focus.get() == Some(*e) || *r == *e).map(|f| f.0)).or_else(|| fields.iter().next().map(|f| f.0));
    let typing = focus.get().is_some_and(|e| fields.contains(e));
    let mut submit = typing && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter));
    let mut send = |b: u8| if open.gone == 0.0 { out.write(Intent { era, action: Action::Button(id, b) }); };
    for Pressed(e) in pressed.read() {
        if closes.contains(*e) { close = true; }
        if submits.contains(*e) { submit = true; }
        if let Ok(b) = choices.get(*e) { send(b.0); }
    }
    if field.is_none() {
        const DIGITS: [(KeyCode, KeyCode); 9] = [(KeyCode::Digit1, KeyCode::Numpad1), (KeyCode::Digit2, KeyCode::Numpad2), (KeyCode::Digit3, KeyCode::Numpad3), (KeyCode::Digit4, KeyCode::Numpad4), (KeyCode::Digit5, KeyCode::Numpad5), (KeyCode::Digit6, KeyCode::Numpad6), (KeyCode::Digit7, KeyCode::Numpad7), (KeyCode::Digit8, KeyCode::Numpad8), (KeyCode::Digit9, KeyCode::Numpad9)];
        let all: Vec<u8> = open.shown.items.iter().filter_map(|i| if let PItem::Buttons(b) = i { Some(b) } else { None }).flatten().map(|b| b.id).collect();
        for (k, b) in DIGITS.iter().zip(all) { if keys.just_pressed(k.0) || keys.just_pressed(k.1) { send(b); } }
    }
    if submit && open.gone == 0.0 && let Some((_, mut t)) = field.and_then(|f| fields.get_mut(f).ok()) {
        let s = t.value().to_string();
        if !s.trim().is_empty() { out.write(Intent { era, action: Action::Text(id, s.trim().into()) }); }
        t.queue_edit(bevy::text::TextEdit::SelectAll);
    }
    if close { stack.pop(&mut ov); c.just.remove(&Act::Back); }
}

fn sync(screen: Res<theme::Layout>, rem: Res<RemSize>, mut commands: Commands, time: Res<Time<Real>>, s: Res<Session>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut open: ResMut<Open>, icons: Res<GlyphIcons>, mut focus: ResMut<InputFocus>, mut texts: Query<&mut Text>, look: Res<Look>, kids: Query<&Children>) {
    let want = if let Overlay::Panel(id) = *ov { Some((id, s.era)) } else { None };
    if want != open.key {
        if let Some(r) = open.root.take() { commands.entity(r).try_despawn(); focus.clear(); }
        *open = Open::default();
        let Some((id, era)) = want else { return };
        let Some(p) = s.game.panel(era, id) else { stack.pop(&mut ov); return };
        open.key = want;
        let sty = Sty::new(id, era, look.contrast, *screen, rem.0, &p);
        build(&mut commands, &mut open, p, &icons, &mut focus, sty);
        return;
    }
    let Some((id, era)) = open.key else { return };
    if open.sty.is_some_and(|x| x.hc != look.contrast || ((x.small != screen.compact || x.narrow != screen.narrow) && id != PropId::Terminal)) { open.key = None; return; }
    let Some(p) = s.game.panel(era, id) else { open.gone += time.delta_secs(); if open.gone > LINGER { stack.pop(&mut ov); } return };
    open.gone = 0.0;
    if p == open.shown { return; }
    // The chalk pad remains usable after the puzzle. Close the solved layer
    // before a repeated tap can hit a newly exposed stamp.
    if id == PropId::Blueprint && !s.game.active(era, id) && p.title != open.shown.title {
        stack.pop(&mut ov);
        return;
    }
    if p.title != open.shown.title && let Some(mut t) = open.title.and_then(|t| texts.get_mut(t).ok()) { t.0 = clean(&p.title); }
    // Only rows that changed are replaced, so typed text, focus and scroll survive.
    let (body, sty) = (open.body.unwrap(), open.sty.unwrap());
    for (i, item) in p.items.iter().enumerate() {
        if open.shown.items.get(i) == Some(item) { continue; }
        if let (Some(PItem::Buttons(old)), PItem::Buttons(new)) = (open.shown.items.get(i), item) && old.len() == new.len() {
            // Same keys, new faces: keep the entities so focus, hover and press animations carry on.
            for ((o, n), e) in old.iter().zip(new).zip(kids.get(open.rows[i]).map(|k| k.to_vec()).unwrap_or_default()) {
                if o != n { commands.entity(e).despawn_children().insert((Btn { disabled: false, on: n.on }, Choice(n.id))); face(&mut commands, e, n, &icons, sty, number(&p, i, n)); }
            }
            continue;
        }
        let num = |b: &PButton| number(&p, i, b);
        let e = row(&mut commands, item, &icons, &mut focus, sty, compact(&p), &num);
        if let Some(old) = open.rows.get(i).copied() { commands.entity(old).despawn(); open.rows[i] = e; } else { open.rows.push(e); }
        commands.entity(body).insert_children(i, &[e]);
    }
    for old in open.rows.drain(p.items.len()..) { commands.entity(old).despawn(); }
    open.shown = p;
}

/// Several rows of icon pairs: lay each out on one line, so they read as a table.
fn compact(p: &Panel) -> bool { p.items.iter().filter(|i| matches!(i, PItem::Glyphs(c) if c.len() == 2)).count() > 1 || p.items.iter().filter(|i| matches!(i, PItem::Glyphs(_))).count() > 2 }
/// Rough height of a panel's rows on a landscape phone, in rem.
fn bulk(p: &Panel) -> f32 {
    p.items.iter().map(|i| 0.5 + match i {
        PItem::Text(s) => s.len().div_ceil(70) as f32 * 1.3,
        PItem::Big(_) => 3.6,
        PItem::Glyphs(c) => if c.len() == 1 { 2.0 } else { c.len().div_ceil(6) as f32 * 3.4 },
        PItem::Buttons(b) => if b.iter().any(|b| b.label.len() > 16) { b.len() as f32 * 2.7 } else if b.len() == 8 { 5.4 } else { 3.4 },
        PItem::Input { .. } => 2.8,
        PItem::Graph(_) => 6.0,
        PItem::Mono(s) => s.lines().count() as f32 * 1.3 + 1.0,
    }).sum()
}
/// Card width in rem on a phone: a line or two of text should not sit in a long thin strip.
fn snug(p: &Panel) -> f32 {
    p.items.iter().map(|i| match i {
        PItem::Text(s) => 4.0 + s.len().min(74) as f32 * 0.57,
        PItem::Glyphs(c) => 3.0 + c.iter().map(|c| c.caption.len().max(5) as f32 * 0.5 + 1.6).sum::<f32>(),
        PItem::Buttons(b) if b.len() > 3 => 46.0,
        PItem::Big(s) if s.len() > 24 => 46.0,
        PItem::Graph(_) | PItem::Mono(_) | PItem::Input { .. } => 46.0,
        PItem::Buttons(_) | PItem::Big(_) => 30.0,
    }).fold(30.0, f32::max).min(46.0)
}
/// Shortcut digit of a button: its position among all buttons of the panel.
fn number(p: &Panel, row: usize, b: &PButton) -> Option<usize> {
    if p.items.iter().any(|i| matches!(i, PItem::Input { .. })) { return None; }
    let before: usize = p.items[..row].iter().map(|i| if let PItem::Buttons(b) = i { b.len() } else { 0 }).sum();
    let PItem::Buttons(bs) = &p.items[row] else { return None };
    bs.iter().position(|x| x.id == b.id).map(|i| before + i + 1).filter(|n| *n <= 9)
}

fn build(commands: &mut Commands, open: &mut Open, p: Panel, icons: &GlyphIcons, focus: &mut InputFocus, sty: Sty) {
    let root = commands.spawn((theme::overlay_root(), DespawnOnExit(AppState::Playing))).observe(|ev: On<PointerClick>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>| if ev.original_event_target() == ev.entity && matches!(*ov, Overlay::Panel(_)) { stack.pop(&mut ov); }).id();
    let radius = BorderRadius::all(px(25));
    let (fill, line) = match (sty.hc, sty.stuff) {
        (true, Stuff::Museum) => (fade(Color::WHITE, Color::WHITE), Color::BLACK),
        (true, _) => (fade(Color::BLACK, Color::BLACK), Color::WHITE),
        (_, Stuff::Museum) => (fade(theme::PAPER, hex(0xFFF1CA)), theme::INK),
        (_, Stuff::Plastic) => (fade(hex(0xF5FDFF), theme::SKY), theme::INK),
        (_, Stuff::Blueprint) => (fade(hex(0x225C7B), hex(0x174157)), theme::SKY),
    };
    // Use landscape width for choices so a full dial can sit in one row.
    let width = if sty.small { snug(&p) } else if matches!(sty.id, PropId::WallClock | PropId::Blueprint) { 46.0 } else { 37.0 };
    let pad = if sty.small { 0.75 } else if sty.stuff == Stuff::Plastic { 0.9 } else { 1.35 };
    let card = commands.spawn((theme::PopIn::default(), Node { width: Val::Rem(width), max_width: percent(100), max_height: percent(100), flex_direction: FlexDirection::Column, row_gap: Val::Rem(if sty.small { 0.27 } else { 0.65 }), padding: UiRect::all(Val::Rem(pad)), border: UiRect::all(px(3)), border_radius: radius, overflow: Overflow::clip(), flex_shrink: 1.0, min_height: px(0), ..default() },
        BackgroundGradient(vec![fill]), BorderColor::all(line), BoxShadow(vec![shadow(line, 5., 0., 0.), shadow(theme::INK.with_alpha(0.3), 12., 0., 24.)]))).id();
    commands.entity(root).add_child(card);
    let on_shell = if sty.stuff != Stuff::Blueprint && !sty.hc { theme::INK } else { sty.accent };
    let head = commands.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Rem(0.7), flex_shrink: 0.0, padding: UiRect::horizontal(Val::Rem(0.3)), ..default() }).id();
    if sty.stuff == Stuff::Plastic {
        let l = commands.spawn((Led, Node { width: Val::Rem(0.6), height: Val::Rem(0.6), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() }, BackgroundColor(hex(0x3BE07A)), BorderColor::all(hex(0x2B3A31)), BoxShadow(vec![shadow(hex(0x3BE07A).with_alpha(0.6), 0.0, 1.0, 7.0)]))).id();
        commands.entity(head).add_child(l);
    }
    let title = commands.spawn((theme::heading(p.title.clone(), 1.23, on_shell),
        Node { flex_grow: 1.0, min_width: px(0), ..default() })).id();
    let year = commands.spawn((theme::text(sty.era.year(), 0.85, on_shell), LetterSpacing::Rem(0.06))).id();
    let close = commands.spawn((CloseBtn, FocusLast, theme::tool(icons.get(Glyph::Cross),
        if crate::platform::TOUCH { "Close" } else { "Close (Esc)" }))).id();
    commands.entity(head).add_children(&[title, year, close]);
    commands.entity(card).add_child(head);
    // With enlarged text the field needs all the room above the keyboard.
    if sty.large { commands.entity(head).insert(Spare); }
    let body = commands.spawn((Node { row_gap: Val::Rem(if !sty.small { 0.8 } else if sty.airy { 0.65 } else { 0.3 }), padding: if sty.small { UiRect::axes(px(10), px(if sty.airy { 14 } else { 4 })) } else if sty.stuff == Stuff::Plastic { UiRect::all(Val::Rem(1.0)) } else { UiRect::axes(Val::Rem(0.5), Val::Rem(0.5)) }, border: UiRect::all(px(if sty.stuff == Stuff::Plastic { 3 } else { 0 })), border_radius: corners(0.7, 0.55), ..theme::card_body_fit() }, ScrollArea, theme::Thumbed(sty.line))).id();
    if sty.stuff == Stuff::Plastic {
        commands.entity(body).insert((BackgroundColor(if sty.hc { Color::BLACK } else { theme::INK }), BorderColor::all(sty.line)));
    } else {
        let rule = commands.spawn((Node { height: px(3), border: UiRect::vertical(px(1)), flex_shrink: 0.0, margin: UiRect::horizontal(Val::Rem(0.3)), ..default() }, BorderColor::all(sty.line))).id();
        commands.entity(card).add_child(rule);
    }
    let rows: Vec<Entity> = p.items.iter().enumerate().map(|(n, i)| row(commands, i, icons, focus, sty, compact(&p), &|b| number(&p, n, b))).collect();
    commands.entity(body).add_children(&rows);
    commands.entity(card).add_child(body);
    open.root = Some(root); open.body = Some(body); open.title = Some(title); open.rows = rows; open.shown = p; open.sty = Some(sty);
}

fn wrap_row() -> Node { Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Rem(0.7), row_gap: Val::Rem(0.7), align_items: AlignItems::Stretch, justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() } }

/// Contents of a choice button.
fn face(commands: &mut Commands, e: Entity, b: &PButton, icons: &GlyphIcons, sty: Sty, num: Option<usize>) {
    if let Some(g) = b.glyph { commands.entity(e).with_child(theme::icon(icons.get(g), if sty.small { 1.8 } else { 2.3 }, sty.ink)); }
    if !b.label.is_empty() { commands.entity(e).with_child((theme::text(b.label.clone(), if sty.large && sty.id == PropId::WallClock { 0.66 } else if b.label.len() > 16 && b.glyph.is_none() { 0.95 } else if b.glyph.is_some() || sty.small { 0.8 } else { 0.95 }, sty.ink), TextLayout::justify(Justify::Center))); }
    if let Some(n) = num {
        let (bg, fg) = if sty.hc { (Color::BLACK, Color::WHITE) } else { (theme::INK, theme::PAPER) };
        let chip = commands.spawn((Badge, Visibility::Hidden, Node { position_type: PositionType::Absolute, top: Val::Rem(-0.55), left: Val::Rem(-0.45), padding: UiRect::axes(Val::Rem(0.3), Val::Rem(0.02)), border: UiRect::all(px(1)), border_radius: corners(0.3, 0.3), ..default() }, BackgroundColor(bg), BorderColor::all(fg), Pickable::IGNORE))
            .with_child((Text::new(n.to_string()), TextFont { font_size: FontSize::Rem(0.7), ..default() }, TextColor(fg), Pickable::IGNORE)).id();
        commands.entity(e).add_child(chip);
    }
}

fn row(commands: &mut Commands, item: &PItem, icons: &GlyphIcons, focus: &mut InputFocus, sty: Sty, compact: bool, num: &dyn Fn(&PButton) -> Option<usize>) -> Entity {
    let center = TextLayout::justify(Justify::Center);
    match item {
        PItem::Text(s) => commands.spawn((theme::text(s.clone(), match s.len() { 0..=62 if sty.small && sty.airy => 1.05, 72..=84 if sty.small => 0.88, _ => 0.95 }, sty.ink), TextLayout::justify(if sty.middle { Justify::Center } else { Justify::Left }), Node { flex_shrink: 0.0, ..default() })).id(),
        PItem::Big(s) if s.len() > 24 => {
            // A quotation rather than a readout.
            commands.spawn((Node { border: UiRect::left(px(4)), padding: UiRect::axes(Val::Rem(0.9), Val::Rem(0.3)), flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line))).with_child(theme::text(s.clone(), 1.3, sty.accent)).id()
        }
        PItem::Big(s) => {
            // One line, always: "4 of 8" stacked word by word is not a readout.
            let size = if s.len() <= 9 { if sty.small { 2.6 } else { 3.0 } } else if sty.narrow && s.len() > 14 { 1.15 } else if sty.large && s.len() > 14 { 1.55 } else { 1.9 };
            let (fill, edge, ink, ghost) = match (sty.hc, sty.stuff) {
                (true, Stuff::Museum) => (fade(Color::WHITE, Color::WHITE), fade(Color::BLACK, Color::BLACK), Color::BLACK, Color::NONE),
                (true, _) => (fade(Color::BLACK, Color::BLACK), fade(Color::WHITE, Color::WHITE), Color::WHITE, Color::NONE),
                (_, Stuff::Plastic) => (fade(hex(0xBCE7FD), hex(0xDBF5FF)), fade(hex(0x050807), hex(0x3A5247)), hex(0x141F10), hex(0x141F10).with_alpha(0.2)),
                _ => (fade(hex(0xFFE395), hex(0xFFCA57)), fade(hex(0xFFF0C2), hex(0x7A5212)), hex(0x241808), hex(0xFFF3CF).with_alpha(0.8)),
            };
            let r = commands.spawn(wrap_row()).id();
            let plate = commands.spawn((Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: Val::Rem(0.9), max_width: percent(100), padding: UiRect::axes(Val::Rem(0.8), Val::Rem(0.45)), border: UiRect::all(px(3)), border_radius: if sty.stuff == Stuff::Plastic { corners(0.35, 0.35) } else { corners(1.0, 0.6) }, ..default() }, BackgroundGradient(vec![fill]), BorderColor::all(sty.line), BorderGradient(vec![edge]))).id();
            let screw = |commands: &mut Commands| commands.spawn((Node { width: Val::Rem(0.5), height: Val::Rem(0.5), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, display: if sty.stuff == Stuff::Museum && !sty.hc { Display::Flex } else { Display::None }, ..default() }, BackgroundGradient(vec![fade(hex(0x8A5C16), hex(0xE9BE5B))]), BorderColor::all(hex(0x6A4510)))).id();
            let a = screw(commands);
            let t = commands.spawn((theme::text(s.clone(), size, ink), LetterSpacing::Rem(0.09), TextLayout::no_wrap(), TextShadow { offset: if sty.stuff == Stuff::Plastic { vec2(3.0, 3.0) } else { vec2(0.0, 1.5) }, color: ghost }, Node { flex_shrink: 0.0, ..default() })).id();
            let b = screw(commands);
            commands.entity(plate).add_children(&[a, t, b]);
            commands.entity(r).add_child(plate);
            r
        }
        PItem::Mono(s) if sty.id == PropId::Printer => {
            // Fan-fold paper: green bars and sprocket holes.
            let r = commands.spawn((Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, border: UiRect::vertical(px(2)), ..default() }, BorderColor::all(hex(0x9FA79B)))).id();
            for (i, l) in s.lines().filter(|l| !sty.small || !l.is_empty()).enumerate() {
                let line = commands.spawn((Node { align_items: AlignItems::Center, column_gap: Val::Rem(0.7), padding: UiRect::axes(Val::Rem(0.45), Val::Rem(0.12)), min_height: Val::Rem(1.35), flex_shrink: 0.0, ..default() }, BackgroundColor(if sty.hc || i % 2 == 0 { hex(0xFBFBF4) } else { hex(0xD9EBD6) }))).id();
                let hole = |commands: &mut Commands| commands.spawn((Node { width: Val::Rem(0.5), height: Val::Rem(0.5), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() }, BackgroundColor(hex(0x0E1814)))).id();
                let a = hole(commands);
                let t = commands.spawn((Text::new(clean(l)), TextFont { font_size: FontSize::Rem(0.88), ..default() }, TextColor(hex(0x1E2430)), Node { width: percent(100), min_width: px(0), ..default() })).id();
                let b = hole(commands);
                commands.entity(line).add_children(&[a, t, b]);
                commands.entity(r).add_child(line);
            }
            r
        }
        PItem::Mono(s) => {
            let (bg, ink) = match (sty.hc, sty.stuff) { (true, Stuff::Museum) => (Color::WHITE, Color::BLACK), (true, _) => (Color::BLACK, Color::WHITE), (_, Stuff::Museum) => (hex(0xFFFDF4), hex(0x26211C)), _ => (hex(0x04120A), hex(0x7DFFA0)) };
            let r = commands.spawn((Spare, Node { padding: UiRect::axes(Val::Rem(1.1), Val::Rem(if sty.small { 0.5 } else { 0.9 })), border: UiRect::all(px(2)), border_radius: if sty.stuff == Stuff::Plastic { corners(1.1, 0.7) } else { corners(0.0, 0.0) }, flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line), BackgroundColor(bg))).id();
            if sty.stuff == Stuff::Plastic && !sty.hc { commands.entity(r).insert(BackgroundGradient(vec![RadialGradient { stops: vec![ColorStop::percent(hex(0x0C2E1B), 0.0), ColorStop::percent(hex(0x04120A), 100.0)], ..default() }.into()])); }
            let t = commands.spawn((theme::text(s.clone(), 0.95, ink), Node { width: percent(100), min_width: px(0), ..default() })).id();
            if sty.stuff == Stuff::Plastic && !sty.hc { commands.entity(t).insert(TextShadow { offset: vec2(0.0, 1.5), color: ink.with_alpha(0.28) }); }
            commands.entity(r).add_child(t);
            r
        }
        PItem::Glyphs(cells) => {
            let long = cells.iter().any(|c| c.caption.len() > 16) && cells.len() == 1;
            let inline = compact || long || (sty.small && cells.len() == 1);
            let r = commands.spawn(Node { justify_content: JustifyContent::Center, row_gap: Val::Rem(0.5), column_gap: Val::Rem(0.6), ..wrap_row() }).id();
            for g in cells {
                let quiet = sty.soft.with_alpha(if sty.hc { 1.0 } else { 0.55 });
                let c = commands.spawn((Node { flex_direction: if inline { FlexDirection::Row } else { FlexDirection::Column }, align_items: AlignItems::Center, column_gap: Val::Rem(0.6), row_gap: Val::Rem(0.35), padding: if sty.small { UiRect::axes(px(7), px(4)) } else if inline { UiRect::axes(Val::Rem(0.6), Val::Rem(0.3)) } else { UiRect::axes(Val::Rem(0.7), Val::Rem(0.55)) }, min_width: Val::Rem(if inline { 7.0 } else if sty.small { 3.5 } else if cells.len() == 5 { 5.4 } else { 6.2 }), flex_grow: if long { 1.0 } else { 0.0 }, border: UiRect::all(px(if g.lit { 2 } else { 1 })), border_radius: corners(0.6, 0.45), ..default() },
                    BorderColor::all(if g.lit { sty.line } else { sty.line.with_alpha(0.5) }), BackgroundColor(if g.lit { sty.tile } else { Color::NONE }))).id();
                let i = commands.spawn((theme::icon(icons.get(g.glyph), if sty.small { 1.65 } else if inline { 1.8 } else { 2.6 }, if g.lit { sty.ink } else { quiet }), UiTransform::from_rotation(Rot2::degrees(g.rot)))).id();
                let t = commands.spawn((theme::text(g.caption.clone(), if inline { 0.9 } else { 0.8 }, if g.lit { sty.ink } else { sty.soft }), TextLayout::justify(if long { Justify::Left } else { Justify::Center }), if long { Node { width: percent(100), min_width: px(0), ..default() } } else { Node { flex_shrink: if inline { 0.0 } else { 1.0 }, ..default() } })).id();
                commands.entity(c).add_children(&[i, t]);
                commands.entity(r).add_child(c);
            }
            r
        }
        PItem::Buttons(bs) => {
            // Equal cells prevent a selected symbol or a longer caption moving the
            // neighbouring targets. Match the blueprint's two rows of four stamps.
            let stamps = sty.id == PropId::Blueprint && bs.len() == 8;
            let tiles = !stamps && bs.iter().any(|b| b.glyph.is_some());
            let count = bs.len().max(1) as u16;
            let long = bs.iter().any(|b| b.label.len() > 16);
            let slim = stamps && sty.small && !sty.narrow;
            let cols = if slim { 8 } else if stamps { 4 } else if long { 1 }
                else if sty.narrow { count.min(if tiles { 3 } else { 2 }) } else { count };
            let r = commands.spawn(Node {
                padding: UiRect::axes(px(6), px(if sty.airy { 6 } else { 2 })), align_self: AlignSelf::Center, width: percent(100),
                max_width: rem(if slim { 40. } else if stamps { 23. } else if long { 34. } else { cols as f32 * 8. }),
                ..theme::grid(cols, if sty.small { 6. } else { 10. })
            }).id();
            for (i, b) in bs.iter().enumerate() {
                let full = i + 1 == bs.len() && count % cols == 1;
                let node = Node {
                    grid_column: GridPlacement::span(if full { cols } else { 1 }),
                    flex_direction: if tiles && !long { FlexDirection::Column } else { FlexDirection::Row },
                    row_gap: px(3), padding: UiRect::all(px(if sty.small { 4 } else { 7 })),
                    ..theme::btn_node()
                };
                let e = commands.spawn((Btn { disabled: false, on: b.on }, Choice(b.id), BtnSkin::era(sty.era), node, BorderColor::DEFAULT)).id();
                face(commands, e, b, icons, sty, num(b));
                commands.entity(r).add_child(e);
            }
            r
        }
        PItem::Graph(v) => {
            let paper = sty.id != PropId::Oscilloscope;
            let (bg, grid, pen) = match (sty.hc, paper) { (true, _) => (Color::BLACK, Color::WHITE.with_alpha(0.3), Color::WHITE), (_, true) => (hex(0xF3EBD3), hex(0xC98B7A).with_alpha(0.55), hex(0x8C1D18)), _ => (hex(0x04120A), hex(0x2C6B45).with_alpha(0.7), hex(0x7DFFA0)) };
            let r = commands.spawn((Node { height: Val::Rem(if sty.small { 5.6 } else { 7.5 }), align_items: AlignItems::Center, padding: UiRect::all(Val::Rem(0.5)), border: UiRect::all(px(2)), border_radius: corners(0.5, 0.4), overflow: Overflow::clip(), flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line), BackgroundColor(bg))).id();
            for i in 1..4 { let g = commands.spawn((Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: percent(i as f32 * 25.0), height: px(1), ..default() }, BackgroundColor(grid))).id(); commands.entity(r).add_child(g); }
            for i in 1..12 { let g = commands.spawn((Node { position_type: PositionType::Absolute, top: px(0), bottom: px(0), left: percent(i as f32 * 100.0 / 12.0), width: px(1), ..default() }, BackgroundColor(grid))).id(); commands.entity(r).add_child(g); }
            // Mirrored about the centre line, as a needle would draw it.
            for h in v { let b = commands.spawn((Node { flex_grow: 1.0, flex_basis: px(0), margin: UiRect::right(px(-1)), height: percent((*h).clamp(2, 100) as f32), ..default() }, BackgroundColor(pen))).id(); commands.entity(r).add_child(b); }
            r
        }
        PItem::Input { placeholder, max } => {
            let crt = sty.stuff == Stuff::Plastic;
            let (bg, ink, hint) = match (sty.hc, crt) { (true, true) => (Color::BLACK, Color::WHITE, Color::WHITE), (true, _) => (Color::WHITE, Color::BLACK, Color::BLACK), (_, true) => (hex(0x04120A), hex(0x9DFFB8), hex(0x6FA984)), _ => (hex(0xFFFDF4), hex(0x26211C), hex(0x6B5C49)) };
            let r = commands.spawn(Node { align_items: AlignItems::Center, ..wrap_row() }).id();
            let frame = commands.spawn((Node { width: Val::Rem(17.0), max_width: percent(100), padding: UiRect::axes(Val::Rem(0.8), Val::Rem(if sty.small { 0.3 } else { 0.5 })), border: UiRect::all(px(2)), border_radius: corners(0.5, 0.4), ..default() }, BorderColor::all(if sty.hc { ink } else { sty.accent }), BackgroundColor(bg))).id();
            let field = commands.spawn((super::keyboard::Keys::Answer, Name::new("Answer"), Node { width: percent(100), ..default() }, TextInput, TabIndex(0), EditableText { max_characters: Some(*max), allow_newlines: false, ..default() }, TextLayout::no_wrap(), TextFont { font_size: FontSize::Rem(if sty.small { 1.2 } else { 1.4 }), ..default() }, LetterSpacing::Rem(0.12), TextColor(ink), TextCursorStyle { color: ink, selection_color: ink, unfocused_selection_color: ink.with_alpha(0.25), selected_text_color: Some(bg), ..default() })).id();
            let hint = commands.spawn((Placeholder, Text::new(clean(placeholder)), TextFont { font_size: FontSize::Rem(1.05), ..default() }, TextColor(hint), Node { position_type: PositionType::Absolute, left: Val::Rem(1.15), top: Val::Rem(if sty.small { 0.39 } else { 0.72 }), ..default() }, Pickable::IGNORE)).id();
            commands.entity(frame).add_children(&[field, hint]);
            let go = commands.spawn((Btn::default(), Submit, BtnSkin::era(sty.era), theme::btn_node(), BorderColor::DEFAULT)).with_child(theme::text("Submit", 1.0, sty.ink)).id();
            commands.entity(r).add_children(&[frame, go]);
            focus.set(field, FocusCause::Auto);
            r
        }
    }
}

fn badges(vis: Res<FocusVisible>, mut q: Query<&mut Visibility, With<Badge>>) { for mut v in &mut q { v.set_if_neq(if vis.0 { Visibility::Inherited } else { Visibility::Hidden }); } }
/// Power light: turns off when the panel has nothing more to say.
fn led(open: Res<Open>, mut q: Query<(&mut BackgroundColor, &mut BoxShadow), With<Led>>) { for (mut c, mut s) in &mut q { let on = open.gone == 0.0; let want = BackgroundColor(hex(if on { 0x3BE07A } else { 0x3A4A40 })); if *c != want { *c = want; if !on { s.0.clear(); } } } }
fn placeholder(fields: Query<(&EditableText, &ChildOf)>, mut hints: Query<(&mut Visibility, &ChildOf), With<Placeholder>>) {
    for (mut v, p) in &mut hints {
        let empty = fields.iter().find(|f| f.1.0 == p.0).is_none_or(|f| f.0.value().to_string().is_empty());
        v.set_if_neq(if empty { Visibility::Inherited } else { Visibility::Hidden });
    }
}
fn spare(area: Res<super::safe_area::SafeArea>, open: Res<Open>, mut q: Query<&mut Node, With<Spare>>, mut bodies: Query<&mut Node, Without<Spare>>) {
    let typing = area.keyboard_open();
    let display = if typing { Display::None } else { Display::Flex };
    for mut n in &mut q { if n.display != display { n.display = display; } }
    let (Some(sty), Some(mut body)) = (open.sty.filter(|s| s.small), open.body.and_then(|b| bodies.get_mut(b).ok())) else { return };
    let pad = px(if typing { 2 } else if sty.airy { 14 } else { 4 });
    if body.padding.top != pad { (body.padding.top, body.padding.bottom) = (pad, pad); }
}
