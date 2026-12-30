//! Clue journal overlay: clues, leads with a three-step hint, and pockets. (Owner: hud agent.)
use super::{focus::{Btn, Focus, Pressed}, hud::{chapter_name, chapter_numeral}, theme::{self, INK, PAPER}};
use crate::{bridge::input::{Act, Controls}, core::*, face::GlyphIcons, palette::hex, sim::*};
use bevy::{prelude::*, text::LetterSpacing};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)] enum Tab { #[default] Clues, Leads, Pockets }
const TABS: [(Tab, Glyph, &str); 3] = [(Tab::Clues, Glyph::Book, "Clues"), (Tab::Leads, Glyph::Eye, "Leads"), (Tab::Pockets, Glyph::Key, "Pockets")];
#[derive(Component)] struct Root;
#[derive(Component)] struct Page;
#[derive(Component)] struct Title;
#[derive(Component, Clone, Copy, PartialEq)] enum Do { Tab(Tab), Hint, Close }
#[derive(Component)] struct HintLabel;
/// Chosen tab, and how much of the current lead has been given away (0..=3).
#[derive(Resource, Default)] struct Book { tab: Tab, level: u8, lead: (Option<Chapter>, Option<Era>, String) }
#[derive(PartialEq, Clone)] struct Key { tab: Tab, level: u8, era: Era, chapter: Chapter, journal: Vec<JournalEntry>, inv: Vec<Item>, lead: String, other: Option<String> }

pub fn plugin(app: &mut App) {
    app.init_resource::<Book>()
        .add_systems(Update, scroll.before(super::focus::Navigate))
        .add_systems(Update, (press, open, page).chain().in_set(Flow::React));
}

/// The book itself: cream ledger in 1924, pale office pad in 1994.
struct Look { page: Color, card: Color, line: Color, soft: Color }
fn look(era: Era) -> Look {
    match era {
        Era::Curator => Look { page: PAPER, card: hex(0xFFFBEF), line: hex(0xB07C22), soft: hex(0x5A4520) },
        Era::Archivist => Look { page: hex(0xDDE6E5), card: hex(0xF7FAF9), line: hex(0x3F6B6E), soft: hex(0x2C4A4D) },
    }
}

fn press(mut ev: MessageReader<Pressed>, q: Query<&Do>, mut st: ResMut<Book>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>) {
    for Pressed(e) in ev.read() {
        match q.get(*e) { Ok(Do::Tab(t)) => st.tab = *t, Ok(Do::Hint) => st.level = (st.level + 1).min(3), Ok(Do::Close) => stack.pop(&mut ov), _ => {} }
    }
}

fn open(mut commands: Commands, ov: Res<Overlay>, state: Res<State<AppState>>, icons: Res<GlyphIcons>, layout: Res<theme::Layout>, book: Res<Book>, s: Res<Session>, q: Query<Entity, With<Root>>, mut focus: ResMut<Focus>) {
    let want = *ov == Overlay::Journal && *state.get() == AppState::Playing;
    if !want { for e in &q { commands.entity(e).try_despawn(); } return; }
    if !q.is_empty() && !layout.is_changed() { return; }
    for e in &q { commands.entity(e).despawn(); }
    let mut first = None;
    commands.spawn((Root, theme::overlay_root())).with_children(|p| { let mut card = p.spawn(theme::card(46.0)); card.insert(BorderColor::all(look(s.era).line)); card.entry::<Node>().and_modify(|mut n| n.height = percent(100)); card.with_children(|p| {
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center,
            column_gap: px(9), row_gap: px(6), flex_wrap: FlexWrap::Wrap, flex_shrink: 0., ..default() }).with_children(|p| {
            if !layout.narrow { p.spawn((Title, theme::text("", 1.12, PAPER))); }
            p.spawn(Node { column_gap: px(7), flex_wrap: FlexWrap::Wrap, row_gap: px(6), ..default() }).with_children(|p| {
                for (t, g, l) in TABS {
                    let mut b = if layout.compact { p.spawn((Do::Tab(t), theme::button(l))) }
                        else { p.spawn((Do::Tab(t), theme::icon_button(icons.get(g), l))) };
                    b.entry::<Node>().and_modify(|mut n| n.padding = UiRect::axes(px(10), px(5)));
                    if book.tab == t { first = Some(b.id()); }
                }
                p.spawn((Do::Close, theme::icon_button(icons.get(Glyph::Cross), ""), theme::Tip("Close".into())))
                    .entry::<Node>().and_modify(|mut n| { n.min_width = px(50); n.padding = UiRect::all(px(5)); });
            });
        });
        p.spawn((Page, theme::Thumbed(look(s.era).line), Node { padding: UiRect::all(px(12)), border_radius: BorderRadius::all(Val::Rem(0.6)), ..theme::card_body() }, ScrollPosition::default(), BackgroundColor(PAPER)));
        p.spawn((Do::Hint, theme::button(""))).insert(HintLabel).entry::<Node>().and_modify(|mut n| n.flex_shrink = 0.0);
    }); });
    focus.0 = first;
}

fn page(layout: Res<theme::Layout>, mut commands: Commands, s: Res<Session>, icons: Res<GlyphIcons>, mut st: ResMut<Book>, mut pages: Query<(Entity, &mut BackgroundColor, &mut ScrollPosition), With<Page>>, added: Query<(), Added<Page>>, mut title: Query<&mut Text, With<Title>>,
    mut btns: Query<(&Do, &mut Btn)>, mut hint: Query<(&mut Node, &Children), With<HintLabel>>, mut labels: Query<&mut Text, Without<Title>>, mut last: Local<Option<Key>>) {
    let Ok((page, mut bg, mut sp)) = pages.single_mut() else { return };
    let g = &s.game;
    let i = s.era.idx();
    let lead = g.objective(s.era);
    let now = (Some(g.chapter), Some(s.era), lead.clone());
    if st.lead != now { st.lead = now; st.level = 0; }
    let key = Key { tab: st.tab, level: st.level, era: s.era, chapter: g.chapter, journal: g.journal[i].clone(), inv: g.inv[i].clone(), lead, other: (s.mode == Mode::Solo).then(|| g.objective(s.era.other())) };
    if added.is_empty() && last.as_ref() == Some(&key) { return; }
    if last.as_ref().is_none_or(|l| l.tab != key.tab || l.era != key.era) || !added.is_empty() { sp.0 = Vec2::ZERO; }
    let l = look(s.era);
    bg.0 = l.page;
    for mut t in &mut title { t.0 = if layout.compact { "Journal".into() } else { format!("{}'s journal", s.era.title().trim_start_matches("The ")) }; }
    for (d, mut b) in &mut btns { match d {
        Do::Tab(t) => if b.on != (*t == key.tab) { b.on = *t == key.tab; },
        Do::Hint => { let off = key.level >= 3; if b.disabled != off { b.disabled = off; } }
        Do::Close => {}
    } }
    for (mut n, kids) in &mut hint {
        n.display = if key.tab == Tab::Leads { Display::Flex } else { Display::None };
        n.align_self = AlignSelf::Center; n.flex_shrink = 0.0;
        for k in kids { if let Ok(mut t) = labels.get_mut(*k) { t.0 = ["Give me a hint", "A bigger hint", "Oh, just tell me", "That is everything we have"][key.level.min(3) as usize].into(); } }
    }
    commands.entity(page).despawn_children().with_children(|p| match key.tab {
        Tab::Clues => {
            if key.journal.is_empty() { blank(p, "Nothing noted yet.", "Poke about. Clues are written down for you, legibly for once.", &l); }
            let mut order = [Chapter::Study, Chapter::Clocktower, Chapter::Observatory];
            order.sort_by_key(|c| (*c != key.chapter, std::cmp::Reverse(*c as u8)));
            for c in order {
                let list: Vec<_> = key.journal.iter().filter(|e| e.chapter == c).collect();
                if list.is_empty() { continue; }
                heading(p, &format!("{}. {}", chapter_numeral(c), chapter_name(c)), if c == key.chapter { "now" } else { "done" }, &l);
                p.spawn(theme::grid(if layout.narrow || list.len() == 1 { 1 } else { 2 }, 9.)).with_children(|p| for e in list.iter().rev() {
                    note(p, &l).with_children(|p| {
                        p.spawn(theme::text(e.title.clone(), 0.9, INK));
                        if !e.glyphs.is_empty() { p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Rem(0.45), row_gap: Val::Rem(0.3), padding: UiRect::vertical(Val::Rem(0.1)), ..default() }).with_children(|p| for g in &e.glyphs { p.spawn(theme::icon(icons.get(*g), 1.7, l.soft)); }); }
                        p.spawn(theme::text(e.text.clone(), 0.78, INK));
                    });
                });
            }
        }
        Tab::Leads => {
            heading(p, "What you might do", key.era.year(), &l);
            for line in key.lead.lines() { lead_row(p, &icons, Glyph::Eye, line, &l); }
            if let Some(o) = &key.other {
                heading(p, "Meanwhile, elsewhen", key.era.other().year(), &l);
                for line in o.lines() { lead_row(p, &icons, Glyph::Hourglass, line, &l); }
            }
            if key.level > 0 {
                heading(p, "Hints, since you asked", &format!("{} of 3", key.level), &l);
                for h in hints(g, s.era).iter().take(key.level as usize) { lead_row(p, &icons, Glyph::Hand, h, &l); }
            }
        }
        Tab::Pockets => {
            if key.inv.is_empty() { blank(p, "Your pockets are empty.", "Very tidy. Slightly unhelpful.", &l); }
            p.spawn(theme::grid(if layout.narrow || key.inv.len() < 2 { 1 } else { 2 }, 9.)).with_children(|p| for it in &key.inv {
                note(p, &l).insert(Node { padding: UiRect::all(px(9)), column_gap: Val::Rem(0.8), align_items: AlignItems::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(Val::Rem(0.4)), flex_shrink: 0.0, ..default() }).with_children(|p| {
                    p.spawn(theme::icon(icons.get(it.glyph()), 2.2, l.soft));
                    p.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }).with_children(|p| { p.spawn(theme::text(it.name(), 0.9, INK)); p.spawn(theme::text(it.blurb(), 0.78, INK)); });
                });
            });
        }
    });
    *last = Some(key);
}

fn heading(p: &mut ChildSpawnerCommands, t: &str, side: &str, l: &Look) {
    p.spawn((Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::End, column_gap: Val::Rem(0.6), border: UiRect::bottom(px(2)), padding: UiRect::bottom(Val::Rem(0.15)), flex_shrink: 0.0, ..default() }, BorderColor::all(l.line))).with_children(|p| {
        p.spawn(theme::text(t, 1.0, l.soft));
        p.spawn((theme::text(side.to_uppercase(), 0.65, l.soft), LetterSpacing::Rem(0.08)));
    });
}
/// An index card.
fn note<'a>(p: &'a mut ChildSpawnerCommands, l: &Look) -> EntityCommands<'a> {
    p.spawn((Node { flex_direction: FlexDirection::Column, row_gap: Val::Rem(0.25), padding: UiRect::all(px(9)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(Val::Rem(0.4)), min_width: px(0), ..default() }, BackgroundColor(l.card), BorderColor::all(l.line.with_alpha(0.5))))
}
fn lead_row(p: &mut ChildSpawnerCommands, icons: &GlyphIcons, g: Glyph, t: &str, l: &Look) {
    p.spawn(Node { column_gap: Val::Rem(0.7), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() }).with_children(|p| {
        p.spawn(theme::icon(icons.get(g), 1.4, l.soft)).entry::<Node>().and_modify(|mut n| n.flex_shrink = 0.0);
        p.spawn((theme::text(t, 0.88, INK), Node { flex_shrink: 1.0, ..default() }));
    });
}
fn blank(p: &mut ChildSpawnerCommands, a: &str, b: &str, l: &Look) {
    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, row_gap: Val::Rem(0.3), flex_grow: 1.0, ..default() }).with_children(|p| {
        p.spawn(theme::text(a, 1.1, l.soft));
        p.spawn((theme::text(b, 0.85, INK), TextLayout::justify(Justify::Center)));
    });
}

/// Three hints, each giving away more: which era, which thing, exactly what.
fn hints(g: &Game, me: Era) -> [String; 3] {
    let wait = || ["Nothing needs doing this very second.".to_string(), "Truly. Give it a moment.".into(), "Patience was the answer all along.".into()];
    let Some((era, action)) = g.solve() else { return wait() };
    let prop = match &action { Action::Click(p) | Action::Alt(p) | Action::Button(p, _) | Action::Text(p, _) => *p, _ => return wait() };
    let name = g.label(era, prop);
    let mine = era == me;
    let who = if mine { "The next move is yours, here in" } else { "The next move belongs to your colleague in" };
    let exact = match &action {
        Action::Click(_) if crate::platform::TOUCH => format!("Tap the {name}."),
        Action::Alt(_) if crate::platform::TOUCH => format!("Hold the {name}, then release."),
        Action::Click(_) => format!("Click it: {name}."),
        Action::Alt(_) => format!("Right-click it: {name}."),
        Action::Text(_, t) => format!("Enter {t} there."),
        Action::Button(_, id) => {
            let b = g.panel(era, prop).and_then(|p| p.items.into_iter().find_map(|i| if let PItem::Buttons(b) = i { b.into_iter().find(|b| b.id == *id) } else { None }));
            match b.map(|b| match (b.label.is_empty(), b.glyph) { (true, Some(g)) => g.name(), (false, Some(g)) if b.label != g.name() => format!("{} ({})", b.label, g.name()), _ => b.label }) { Some(l) if !l.is_empty() => format!("Press this there: {l}."), _ => format!("Press button {} there.", id + 1) }
        }
        _ => String::new(),
    };
    [format!("{who} {}.", era.year()), format!("Look at this{}: {name}.", if mine { "" } else { " (or rather, have them look)" }), exact]
}

/// Up/Down (keyboard or gamepad) and Page keys turn over long pages.
fn scroll(time: Res<Time<Real>>, mut c: ResMut<Controls>, keys: Res<ButtonInput<KeyCode>>, mut q: Query<(&mut ScrollPosition, &ComputedNode), With<Page>>, rem: Res<RemSize>) {
    let v = c.held(Act::Down) as i32 as f32 - c.held(Act::Up) as i32 as f32 + 2.0 * (keys.pressed(KeyCode::PageDown) as i32 as f32 - keys.pressed(KeyCode::PageUp) as i32 as f32);
    if v == 0.0 { return; }
    for (mut sp, n) in &mut q {
        let before = sp.0.y;
        nudge(&mut sp, n, v * rem.0 * 22.0 * time.delta_secs());
        // Let focus move to the hint button once the end of the page is reached.
        if before != sp.0.y {
            for a in [Act::Up, Act::Down] {
                c.just.remove(&a);
                c.held.remove(&a);
            }
        }
    }
}
fn nudge(sp: &mut ScrollPosition, n: &ComputedNode, d: f32) {
    let max = ((n.content_size().y - n.size().y) * n.inverse_scale_factor()).max(0.0);
    sp.0.y = (sp.0.y + d).clamp(0.0, max);
}
