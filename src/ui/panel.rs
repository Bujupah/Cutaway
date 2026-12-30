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
#[derive(Resource, Default)]
struct Open { key: Option<(PropId, Era)>, root: Option<Entity>, body: Option<Entity>, title: Option<Entity>, shown: Panel, rows: Vec<Entity>, gone: f32, sty: Option<Sty> }

/// What the panel is made of.
#[derive(Clone, Copy, PartialEq, Debug)] enum Stuff { /// cream card in a brass frame
    Museum, /// LCD in a moulded plastic bezel
    Plastic, /// cyanotype
    Blueprint }
#[derive(Clone, Copy, PartialEq, Debug)]
struct Sty { small: bool, narrow: bool, stuff: Stuff, id: PropId, era: Era, hc: bool, ink: Color, soft: Color, accent: Color, line: Color, tile: Color }
impl Sty {
    fn new(id: PropId, era: Era, hc: bool, layout: theme::Layout) -> Self {
        let stuff = if id == PropId::Blueprint { Stuff::Blueprint } else if era == Era::Curator { Stuff::Museum } else { Stuff::Plastic };
        let [ink, soft, accent, line, tile] = match (hc, stuff) {
            (true, Stuff::Museum) => [0x000000, 0x000000, 0x000000, 0x000000, 0xFFFFFF],
            (true, _) => [0xFFFFFF, 0xFFFFFF, 0xFFE14D, 0xFFFFFF, 0x000000],
            (_, Stuff::Museum) => [0x2A2018, 0x57432E, 0x70480C, 0xB98A35, 0xFFF9E8],
            (_, Stuff::Plastic) => [0xD9F3E0, 0x9CC7AC, 0x86F2A8, 0x3E6B58, 0x16261F],
            (_, Stuff::Blueprint) => [0xF0F7FF, 0xBCD6F2, 0xFFFFFF, 0x7FA8D6, 0x1B4A80],
        }.map(hex);
        Self { small: layout.compact, narrow: layout.narrow, stuff, id, era, hc, ink, soft, accent, line, tile }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Open>().add_systems(Update, (input.in_set(Flow::Input), (sync, placeholder, badges, led).chain().in_set(Flow::React)));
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

fn sync(screen: Res<theme::Layout>, mut commands: Commands, time: Res<Time<Real>>, s: Res<Session>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut open: ResMut<Open>, icons: Res<GlyphIcons>, mut focus: ResMut<InputFocus>, mut texts: Query<&mut Text>, look: Res<Look>, kids: Query<&Children>) {
    let want = if let Overlay::Panel(id) = *ov { Some((id, s.era)) } else { None };
    if want != open.key {
        if let Some(r) = open.root.take() { commands.entity(r).try_despawn(); focus.clear(); }
        *open = Open::default();
        let Some((id, era)) = want else { return };
        let Some(p) = s.game.panel(era, id) else { stack.pop(&mut ov); return };
        open.key = want;
        build(&mut commands, &mut open, p, &icons, &mut focus, Sty::new(id, era, look.contrast, *screen));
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
    if p.title != open.shown.title && let Some(mut t) = open.title.and_then(|t| texts.get_mut(t).ok()) { t.0 = clean(&heading(&p.title, open.sty)); }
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

fn heading(t: &str, sty: Option<Sty>) -> String { if sty.is_some_and(|s| s.stuff != Stuff::Plastic) { t.to_uppercase() } else { t.into() } }
/// Three or more icon rows: lay each out on one line.
fn compact(p: &Panel) -> bool { p.items.iter().filter(|i| matches!(i, PItem::Glyphs(_))).count() > 2 }
/// Shortcut digit of a button: its position among all buttons of the panel.
fn number(p: &Panel, row: usize, b: &PButton) -> Option<usize> {
    if p.items.iter().any(|i| matches!(i, PItem::Input { .. })) { return None; }
    let before: usize = p.items[..row].iter().map(|i| if let PItem::Buttons(b) = i { b.len() } else { 0 }).sum();
    let PItem::Buttons(bs) = &p.items[row] else { return None };
    bs.iter().position(|x| x.id == b.id).map(|i| before + i + 1).filter(|n| *n <= 9)
}

fn build(commands: &mut Commands, open: &mut Open, p: Panel, icons: &GlyphIcons, focus: &mut InputFocus, sty: Sty) {
    let root = commands.spawn((theme::overlay_root(), DespawnOnExit(AppState::Playing))).observe(|ev: On<PointerClick>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>| if ev.original_event_target() == ev.entity && matches!(*ov, Overlay::Panel(_)) { stack.pop(&mut ov); }).id();
    let abs = |inset: f32| Node { position_type: PositionType::Absolute, left: Val::Rem(inset), right: Val::Rem(inset), top: Val::Rem(inset), bottom: Val::Rem(inset), ..default() };
    let (radius, border) = match sty.stuff { Stuff::Museum => (corners(1.9, 1.2), 5.0), Stuff::Plastic => (corners(1.2, 1.0), 3.0), Stuff::Blueprint => (corners(0.25, 0.25), 3.0) };
    let (fill, edge, line) = match (sty.hc, sty.stuff) {
        (true, Stuff::Museum) => (fade(Color::WHITE, Color::WHITE), fade(Color::BLACK, Color::BLACK), Color::BLACK),
        (true, _) => (fade(Color::BLACK, Color::BLACK), fade(Color::WHITE, Color::WHITE), Color::WHITE),
        (_, Stuff::Museum) => (fade(hex(0xF9F0D9), hex(0xE9D9B4)), theme::brass(), theme::BRASS),
        (_, Stuff::Plastic) => (fade(hex(0xDCD6C6), hex(0xB4AE9D)), fade(hex(0xF7F4EA), hex(0x7D786C)), hex(0xB5AF9E)),
        (_, Stuff::Blueprint) => (fade(hex(0x21588F), hex(0x163F70)), fade(hex(0xEAF3FF), hex(0xBCD6F2)), Color::WHITE),
    };
    // Use landscape width for choices so a full dial can sit in one row.
    let width = if sty.small || matches!(sty.id, PropId::WallClock | PropId::Blueprint) { 46.0 } else { 37.0 };
    let pad = if sty.small { 0.75 } else if sty.stuff == Stuff::Plastic { 0.9 } else { 1.35 };
    let card = commands.spawn((theme::PopIn::default(), Node { width: Val::Rem(width), max_width: percent(100), max_height: percent(100), flex_direction: FlexDirection::Column, row_gap: Val::Rem(if sty.small { 0.27 } else { 0.65 }), padding: UiRect::all(Val::Rem(pad)), border: UiRect::all(px(border)), border_radius: radius, overflow: Overflow::clip(), flex_shrink: 1.0, min_height: px(0), ..default() },
        BackgroundGradient(vec![fill]), BorderColor::all(line), BorderGradient(vec![edge]), BoxShadow(vec![shadow(Color::BLACK.with_alpha(0.5), 14.0, -4.0, 34.0), shadow(Color::BLACK.with_alpha(0.55), 2.0, 1.0, 0.0)]))).id();
    commands.entity(root).add_child(card);
    if sty.stuff != Stuff::Plastic {
        // Hairline rule inside the frame, like a printed label.
        let r = commands.spawn((Node { border: UiRect::all(px(if sty.stuff == Stuff::Museum { 1.5 } else { 1.0 })), border_radius: if sty.stuff == Stuff::Museum { corners(1.5, 0.8) } else { corners(0.0, 0.0) }, ..abs(0.45) }, BorderColor::all(sty.line), Pickable::IGNORE)).id();
        commands.entity(card).add_child(r);
    }
    let on_shell = if sty.stuff == Stuff::Plastic && !sty.hc { hex(0x1C2326) } else { sty.accent };
    let head = commands.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Rem(0.7), flex_shrink: 0.0, padding: UiRect::horizontal(Val::Rem(0.3)), ..default() }).id();
    if sty.stuff == Stuff::Plastic {
        let l = commands.spawn((Led, Node { width: Val::Rem(0.6), height: Val::Rem(0.6), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() }, BackgroundColor(hex(0x3BE07A)), BorderColor::all(hex(0x2B3A31)), BoxShadow(vec![shadow(hex(0x3BE07A).with_alpha(0.6), 0.0, 1.0, 7.0)]))).id();
        commands.entity(head).add_child(l);
    }
    let title = commands.spawn((theme::text(heading(&p.title, Some(sty)), if sty.stuff == Stuff::Plastic { 1.15 } else { 1.25 }, on_shell), LetterSpacing::Rem(if sty.stuff == Stuff::Plastic { 0.02 } else { 0.11 }), Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: px(0), ..default() })).id();
    let year = commands.spawn((theme::text(sty.era.year(), 0.8, if sty.stuff == Stuff::Plastic && !sty.hc { hex(0x3C4340) } else { sty.soft }), LetterSpacing::Rem(0.08))).id();
    let close = commands.spawn((Btn::default(), BtnSkin::era(sty.era), Node { min_width: Val::Rem(3.0), padding: UiRect::all(Val::Rem(0.35)), ..theme::btn_node() }, BorderColor::DEFAULT, CloseBtn, FocusLast, theme::Tip(if crate::platform::TOUCH { "Close" } else { "Close (Esc)" }.into()))).with_child(theme::icon(icons.get(Glyph::Cross), 1.2, sty.ink)).id();
    commands.entity(head).add_children(&[title, year, close]);
    commands.entity(card).add_child(head);
    let body = commands.spawn((Node { row_gap: Val::Rem(if sty.small { 0.3 } else { 0.8 }), padding: if sty.small { UiRect::axes(px(10), px(5)) } else if sty.stuff == Stuff::Plastic { UiRect::all(Val::Rem(1.0)) } else { UiRect::axes(Val::Rem(0.5), Val::Rem(0.5)) }, border: UiRect::all(px(if sty.stuff == Stuff::Plastic { 3 } else { 0 })), border_radius: corners(0.7, 0.55), ..theme::card_body_fit() }, ScrollArea, theme::Thumbed(sty.line))).id();
    if sty.stuff == Stuff::Plastic {
        // The LCD sits in a recess: dark lip above, light lip below.
        commands.entity(body).insert((BackgroundColor(if sty.hc { Color::BLACK } else { hex(0x0E1814) }), BorderColor::all(sty.line), BorderGradient(vec![if sty.hc { fade(Color::WHITE, Color::WHITE) } else { fade(hex(0x5E5A50), hex(0xF1EDE1)) }])));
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
    if !b.label.is_empty() { commands.entity(e).with_child((theme::text(b.label.clone(), if b.glyph.is_some() || sty.small { 0.8 } else { 0.95 }, sty.ink), TextLayout::justify(Justify::Center))); }
    if let Some(n) = num {
        let (bg, fg) = if sty.hc { (Color::BLACK, Color::WHITE) } else { (hex(0x15110E), hex(0xFFE9A8)) };
        let chip = commands.spawn((Badge, Visibility::Hidden, Node { position_type: PositionType::Absolute, top: Val::Rem(-0.55), left: Val::Rem(-0.45), padding: UiRect::axes(Val::Rem(0.3), Val::Rem(0.02)), border: UiRect::all(px(1)), border_radius: corners(0.3, 0.3), ..default() }, BackgroundColor(bg), BorderColor::all(fg), Pickable::IGNORE))
            .with_child((Text::new(n.to_string()), TextFont { font_size: FontSize::Rem(0.7), ..default() }, TextColor(fg), Pickable::IGNORE)).id();
        commands.entity(e).add_child(chip);
    }
}

fn row(commands: &mut Commands, item: &PItem, icons: &GlyphIcons, focus: &mut InputFocus, sty: Sty, compact: bool, num: &dyn Fn(&PButton) -> Option<usize>) -> Entity {
    let center = TextLayout::justify(Justify::Center);
    match item {
        PItem::Text(s) => commands.spawn((theme::text(s.clone(), 0.95, sty.ink), Node { flex_shrink: 0.0, ..default() })).id(),
        PItem::Big(s) if s.len() > 24 => {
            // A quotation rather than a readout.
            commands.spawn((Node { border: UiRect::left(px(4)), padding: UiRect::axes(Val::Rem(0.9), Val::Rem(0.3)), flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line))).with_child(theme::text(s.clone(), 1.3, sty.accent)).id()
        }
        PItem::Big(s) => {
            let size = if s.len() <= 9 { 3.0 } else { 1.9 };
            let (fill, edge, ink, ghost) = match (sty.hc, sty.stuff) {
                (true, Stuff::Museum) => (fade(Color::WHITE, Color::WHITE), fade(Color::BLACK, Color::BLACK), Color::BLACK, Color::NONE),
                (true, _) => (fade(Color::BLACK, Color::BLACK), fade(Color::WHITE, Color::WHITE), Color::WHITE, Color::NONE),
                (_, Stuff::Plastic) => (fade(hex(0xA3B48F), hex(0xB6C6A1)), fade(hex(0x050807), hex(0x3A5247)), hex(0x141F10), hex(0x141F10).with_alpha(0.2)),
                _ => (fade(hex(0xF6D98B), hex(0xCF9A3B)), fade(hex(0xFFF0C2), hex(0x7A5212)), hex(0x241808), hex(0xFFF3CF).with_alpha(0.8)),
            };
            let r = commands.spawn(wrap_row()).id();
            let plate = commands.spawn((Node { align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: Val::Rem(0.9), max_width: percent(100), padding: UiRect::axes(Val::Rem(0.8), Val::Rem(0.45)), border: UiRect::all(px(3)), border_radius: if sty.stuff == Stuff::Plastic { corners(0.35, 0.35) } else { corners(1.0, 0.6) }, ..default() }, BackgroundGradient(vec![fill]), BorderColor::all(sty.line), BorderGradient(vec![edge]))).id();
            let screw = |commands: &mut Commands| commands.spawn((Node { width: Val::Rem(0.5), height: Val::Rem(0.5), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, flex_shrink: 0.0, display: if sty.stuff == Stuff::Museum && !sty.hc { Display::Flex } else { Display::None }, ..default() }, BackgroundGradient(vec![fade(hex(0x8A5C16), hex(0xE9BE5B))]), BorderColor::all(hex(0x6A4510)))).id();
            let a = screw(commands);
            let t = commands.spawn((theme::text(s.clone(), size, ink), LetterSpacing::Rem(0.09), center, TextShadow { offset: if sty.stuff == Stuff::Plastic { vec2(3.0, 3.0) } else { vec2(0.0, 1.5) }, color: ghost }, Node { min_width: px(0), ..default() })).id();
            let b = screw(commands);
            commands.entity(plate).add_children(&[a, t, b]);
            commands.entity(r).add_child(plate);
            r
        }
        PItem::Mono(s) if sty.id == PropId::Printer => {
            // Fan-fold paper: green bars and sprocket holes.
            let r = commands.spawn((Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, border: UiRect::vertical(px(2)), ..default() }, BorderColor::all(hex(0x9FA79B)))).id();
            for (i, l) in s.lines().enumerate() {
                let line = commands.spawn((Node { align_items: AlignItems::Center, column_gap: Val::Rem(0.7), padding: UiRect::axes(Val::Rem(0.45), Val::Rem(0.12)), min_height: Val::Rem(1.35), flex_shrink: 0.0, ..default() }, BackgroundColor(if sty.hc || i % 2 == 0 { hex(0xFBFBF4) } else { hex(0xD9EBD6) }))).id();
                let hole = |commands: &mut Commands| commands.spawn((Node { width: Val::Rem(0.5), height: Val::Rem(0.5), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() }, BackgroundColor(hex(0x0E1814)))).id();
                let a = hole(commands);
                let t = commands.spawn((Text::new(clean(l)), TextFont { font_size: FontSize::Rem(0.88), ..default() }, TextColor(hex(0x1E2430)), Node { flex_grow: 1.0, flex_shrink: 1.0, min_width: px(0), ..default() })).id();
                let b = hole(commands);
                commands.entity(line).add_children(&[a, t, b]);
                commands.entity(r).add_child(line);
            }
            r
        }
        PItem::Mono(s) => {
            let (bg, ink) = match (sty.hc, sty.stuff) { (true, Stuff::Museum) => (Color::WHITE, Color::BLACK), (true, _) => (Color::BLACK, Color::WHITE), (_, Stuff::Museum) => (hex(0xFFFDF4), hex(0x26211C)), _ => (hex(0x04120A), hex(0x7DFFA0)) };
            let r = commands.spawn((Node { padding: UiRect::axes(Val::Rem(1.1), Val::Rem(0.9)), border: UiRect::all(px(2)), border_radius: if sty.stuff == Stuff::Plastic { corners(1.1, 0.7) } else { corners(0.0, 0.0) }, flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line), BackgroundColor(bg))).id();
            if sty.stuff == Stuff::Plastic && !sty.hc { commands.entity(r).insert(BackgroundGradient(vec![RadialGradient { stops: vec![ColorStop::percent(hex(0x0C2E1B), 0.0), ColorStop::percent(hex(0x04120A), 100.0)], ..default() }.into()])); }
            let t = commands.spawn((theme::text(s.clone(), 0.95, ink), Node { min_width: px(0), ..default() })).id();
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
                let c = commands.spawn((Node { flex_direction: if inline { FlexDirection::Row } else { FlexDirection::Column }, align_items: AlignItems::Center, column_gap: Val::Rem(0.6), row_gap: Val::Rem(0.35), padding: if sty.small { UiRect::axes(px(7), px(4)) } else if inline { UiRect::axes(Val::Rem(0.6), Val::Rem(0.3)) } else { UiRect::axes(Val::Rem(0.7), Val::Rem(0.55)) }, min_width: Val::Rem(if inline { 7.0 } else if sty.small { 3.5 } else { 6.2 }), flex_grow: if long { 1.0 } else { 0.0 }, border: UiRect::all(px(if g.lit { 2 } else { 1 })), border_radius: corners(0.6, 0.45), ..default() },
                    BorderColor::all(if g.lit { sty.line } else { sty.line.with_alpha(0.5) }), BackgroundColor(if g.lit { sty.tile } else { Color::NONE }))).id();
                let i = commands.spawn((theme::icon(icons.get(g.glyph), if sty.small { 1.65 } else if inline { 1.8 } else { 2.6 }, if g.lit { sty.ink } else { quiet }), UiTransform::from_rotation(Rot2::degrees(g.rot)))).id();
                let t = commands.spawn((theme::text(g.caption.clone(), if inline { 0.9 } else { 0.8 }, if g.lit { sty.ink } else { sty.soft }), TextLayout::justify(Justify::Center), Node { min_width: if inline { px(0) } else { Val::Auto }, ..default() })).id();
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
            let cols = if stamps { 4 } else if long { 1 }
                else if sty.narrow { count.min(if tiles { 3 } else { 2 }) } else { count };
            let r = commands.spawn(Node {
                padding: UiRect::all(px(6)), align_self: AlignSelf::Center, width: percent(100),
                max_width: rem(if stamps { 23. } else if long { 34. } else { cols as f32 * 8. }),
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
            let r = commands.spawn((Node { height: Val::Rem(7.5), align_items: AlignItems::Center, padding: UiRect::all(Val::Rem(0.5)), border: UiRect::all(px(2)), border_radius: corners(0.5, 0.4), overflow: Overflow::clip(), flex_shrink: 0.0, ..default() }, BorderColor::all(sty.line), BackgroundColor(bg))).id();
            for i in 1..4 { let g = commands.spawn((Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: percent(i as f32 * 25.0), height: px(1), ..default() }, BackgroundColor(grid))).id(); commands.entity(r).add_child(g); }
            for i in 1..12 { let g = commands.spawn((Node { position_type: PositionType::Absolute, top: px(0), bottom: px(0), left: percent(i as f32 * 100.0 / 12.0), width: px(1), ..default() }, BackgroundColor(grid))).id(); commands.entity(r).add_child(g); }
            // Mirrored about the centre line, as a needle would draw it.
            for h in v { let b = commands.spawn((Node { flex_grow: 1.0, flex_basis: px(0), height: percent((*h).clamp(2, 100) as f32), ..default() }, BackgroundColor(pen))).id(); commands.entity(r).add_child(b); }
            r
        }
        PItem::Input { placeholder, max } => {
            let crt = sty.stuff == Stuff::Plastic;
            let (bg, ink, hint) = match (sty.hc, crt) { (true, true) => (Color::BLACK, Color::WHITE, Color::WHITE), (true, _) => (Color::WHITE, Color::BLACK, Color::BLACK), (_, true) => (hex(0x04120A), hex(0x9DFFB8), hex(0x6FA984)), _ => (hex(0xFFFDF4), hex(0x26211C), hex(0x6B5C49)) };
            let r = commands.spawn(Node { align_items: AlignItems::Center, ..wrap_row() }).id();
            let frame = commands.spawn((Node { width: Val::Rem(17.0), max_width: percent(100), padding: UiRect::axes(Val::Rem(0.8), Val::Rem(0.5)), border: UiRect::all(px(2)), border_radius: corners(0.5, 0.4), ..default() }, BorderColor::all(if sty.hc { ink } else { sty.accent }), BackgroundColor(bg))).id();
            let field = commands.spawn((Node { width: percent(100), ..default() }, TextInput, TabIndex(0), EditableText { max_characters: Some(*max), allow_newlines: false, ..default() }, TextLayout::no_wrap(), TextFont { font_size: FontSize::Rem(1.4), ..default() }, LetterSpacing::Rem(0.12), TextColor(ink), TextCursorStyle { color: ink, selection_color: ink, unfocused_selection_color: ink.with_alpha(0.25), selected_text_color: Some(bg), ..default() })).id();
            let hint = commands.spawn((Placeholder, Text::new(clean(placeholder)), TextFont { font_size: FontSize::Rem(1.05), ..default() }, TextColor(hint), Node { position_type: PositionType::Absolute, left: Val::Rem(1.15), top: Val::Rem(0.72), ..default() }, Pickable::IGNORE)).id();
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
