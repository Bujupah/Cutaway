//! In-game HUD: era badge, chapter gears, inventory, toasts, banners, control hints, chat. (Owner: hud agent.)
use super::{focus::{Btn, Focus, Pressed}, theme::{self, BRASS, CARD, INK, PAPER}};
use crate::{bridge::{camera::{CamRig, View}, input::{Act, Controls, key_for}}, core::*, face::GlyphIcons, net::NetStatus, palette::hex, settings::Settings, sim::{*, wire::Mate}};
use bevy::{input_focus::{FocusCause, InputFocus, tab_navigation::TabIndex}, picking::hover::Hovered, prelude::*, settings::SaveSettingsDeferred, text::{EditableText, LetterSpacing, TextCursorStyle}, ui_widgets::{ScrollArea, TextInput}};

const CREAM: Color = theme::BRASS;
const COOL: Color = theme::SKY;
const BUBBLE_SECS: f32 = 8.0;

/// Everything said this session, oldest first. Cleared on `GameReset`.
#[derive(Resource, Default)] pub struct ChatLog { pub lines: Vec<Line> }
pub struct Line { pub from: Era, pub text: String, /// seat and name of the sender, in a room on the server
    by: Option<u8>, name: Option<String> }
/// Hover/focus tooltip for any HUD element.
#[derive(Component, Clone, PartialEq, Default)] pub struct Tip { pub title: String, pub body: String }
/// Opacity of a whole UI subtree, 0..=1.
#[derive(Component)] pub struct Fade(pub f32);
#[derive(Component, Clone, Copy)] struct BaseAlpha { bg: f32, border: f32, text: f32, image: f32 }

#[derive(Component)] struct HudShell;
#[derive(Component)] struct Left;
#[derive(Component)] struct Right;
#[derive(Component)] struct ZoomDock;
#[derive(Component)] struct ZoomLabel;
#[derive(Component)] struct SwapDock;
#[derive(Component)] struct Lane;
#[derive(Component)] struct Notice;
#[derive(Component)] struct Strip;
#[derive(Component)] struct Hints;
#[derive(Component)] struct Bubbles;
#[derive(Component)] struct TipBox;
#[derive(Component)] struct Slot(Item);
/// Toasts, banners, bubbles: slide in, stay, fade out.
#[derive(Component)] struct Life { age: f32, secs: f32, slide: Vec2 }
#[derive(Component)] struct Toast(String);
#[derive(Component)] struct Bubble;
/// Overshooting scale-in, `delay` seconds from now.
#[derive(Component)] struct Pop(f32);
/// A gear turning at `dir` radians per second from `phase`.
#[derive(Component)] struct Gear { dir: f32, phase: f32 }
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)] pub(crate) enum HudBtn { Mute, Journal, Chat, Pause, Swap, Reveal, ZoomIn, ZoomOut, Reset }
#[derive(Component)] struct Count(HudBtn);
#[derive(Component)] struct Slash;
#[derive(Component)] struct ChatRoot;
#[derive(Component)] struct ChatHistory;
#[derive(Component)] struct ScrollToLatest;
#[derive(Component)] enum ChatPart { Heading, Messages, Replies, Composer }
#[derive(Component)] struct ChatTitle;
#[derive(Resource, Default)] struct QuickOpen(bool);
#[derive(Component)] struct ChatInput;
#[derive(Component)] struct ChatPlaceholder;
#[derive(Component, Clone, Copy)] enum ChatBtn { Replies, Quick(u8), Send, Close }

#[derive(Resource, Default)] struct Seen { journal: [usize; 2], chat: usize }
#[derive(Resource, Default)] struct HintState { used: [bool; 6], t: f32, fresh: bool }
/// Gear flourish: extra speed that decays, and the angle so far.
#[derive(Resource, Default)] struct Spin { angle: f32, boost: f32 }
/// Newly received item whose tooltip shows by itself for a moment.
#[derive(Resource, Default)] struct Fresh(Option<(Item, f32)>);
/// The overlay when this frame began: shortcuts only act if nobody else has already reacted to the same key.
#[derive(Resource, Default)] struct AtStart(Overlay);

pub fn plugin(app: &mut App) {
    app.init_resource::<QuickOpen>().init_resource::<ChatLog>().init_resource::<Seen>().init_resource::<HintState>().init_resource::<Spin>().init_resource::<Fresh>().init_resource::<AtStart>()
        .add_systems(OnEnter(AppState::Playing), setup)
        .add_systems(PostUpdate, scroll_to_latest.after(bevy::ui::UiSystems::Layout))
        .add_systems(First, |ov: Res<Overlay>, mut a: ResMut<AtStart>| if a.0 != *ov { a.0 = ov.clone(); })
        .add_systems(PostUpdate, shortcuts.run_if(in_state(AppState::Playing)))
        .add_systems(Update, (reset, chat_close).in_set(Flow::React))
        .add_systems(Update, ((buttons, left, right, inventory, effects, notice, hints, layout, hide_hud).chain(), (chat_ui, chat_actions, chat_layout, chat_input, chat_history).chain(), (tips, gears).chain()).chain().in_set(Flow::React).after(reset).run_if(in_state(AppState::Playing)))
        .add_systems(Update, (lives, pops, fade).chain().in_set(Flow::React).after(tips).after(gears));
}

// ---- small builders ----

/// Short display name of a key: "KeyQ" -> "Q".
pub fn key_name(k: KeyCode) -> String {
    let s = format!("{k:?}");
    let s = s.strip_prefix("Key").or(s.strip_prefix("Digit")).or(s.strip_prefix("Arrow")).unwrap_or(&s);
    match s { "Escape" => "Esc".into(), "ControlLeft" | "ControlRight" => "Ctrl".into(), "ShiftLeft" | "ShiftRight" => "Shift".into(), "AltLeft" | "AltRight" => "Alt".into(), s => s.into() }
}
pub fn chapter_numeral(c: Chapter) -> &'static str { match c { Chapter::Study => "I", Chapter::Clocktower => "II", _ => "III" } }
pub fn chapter_name(c: Chapter) -> &'static str { match c { Chapter::Study => "The Study", Chapter::Clocktower => "The Clocktower Workshop", _ => "The Observatory" } }
fn chapter_quip(c: Chapter) -> &'static str { match c { Chapter::Study => "Two eras, one house, no supervision.", Chapter::Clocktower => "Mind the stairs. They were built by an optimist.", _ => "The stars are in order. The pigeon is not." } }
fn enigma_name(id: &str) -> &'static str { match id {
    "E1.1" => "The Ticket, Reunited", "E1.2" => "Soot and Breakers", "E1.3" => "The Crow's Password", "E1.4" => "Two Levers, One Moment", "E1.5" => "The Brass Parade",
    "E2.1" => "The Seventy-Year Draw", "E2.2" => "The Calcified Cog", "E2.3" => "Dentistry by Oscilloscope", "E2.4" => "The Hymn by Telegraph", "E2.5" => "Going Up",
    "E3.1" => "The Heavens, Arranged", "E3.2" => "The Party Line", "E3.3" => "The Vault", "E3.4" => "A Private Eclipse", _ => "Something Clever" } }
fn era_color(e: Era) -> Color { match e { Era::Curator => CREAM, Era::Archivist => COOL } }
/// Dark rounded plate everything on the HUD sits on, so it reads over any room.
fn plate(pad: f32) -> impl Bundle {
    (Pickable::IGNORE, Node { padding: UiRect::axes(Val::Rem(pad), Val::Rem(pad * 0.5)), column_gap: Val::Rem(0.4), align_items: AlignItems::Center, border: UiRect::all(px(1)), border_radius: BorderRadius::all(Val::Rem(0.7)), ..default() }, BackgroundColor(CARD), BorderColor::all(BRASS.with_alpha(0.55)))
}
/// Little key cap.
pub fn keycap(label: impl Into<String>) -> impl Bundle {
    (Pickable::IGNORE, Node { padding: UiRect::axes(Val::Rem(0.35), Val::Rem(0.08)), border: UiRect { left: px(1), right: px(1), top: px(1), bottom: px(3) }, border_radius: BorderRadius::all(Val::Rem(0.3)), justify_content: JustifyContent::Center, min_width: Val::Rem(1.3), flex_shrink: 0.0, ..default() }, BorderColor::all(PAPER.with_alpha(0.75)), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.1)), children![(Pickable::IGNORE, theme::text(label, 0.65, PAPER), TextLayout::no_wrap())])
}
fn abs(left: Val, top: Val, w: Val, h: Val) -> Node { Node { position_type: PositionType::Absolute, left, top, width: w, height: h, ..default() } }
fn centred(w: f32, h: f32) -> Node { abs(percent(50.0 - w / 2.0), percent(50.0 - h / 2.0), percent(w), percent(h)) }

/// A gear drawn from four crossed bars, a disc and a hub showing a numeral or a tick.
fn gear(p: &mut ChildSpawnerCommands, icons: &GlyphIcons, size: f32, i: usize, progress: usize) {
    let (body, done, now) = (if i < progress { BRASS } else if i == progress { CREAM } else { Color::srgb(0.36, 0.42, 0.45) }, i < progress, i == progress);
    p.spawn((Pickable::IGNORE, Node { width: Val::Rem(size), height: Val::Rem(size), margin: UiRect::left(Val::Rem(if i == 0 { 0.0 } else { -0.15 * size })), flex_shrink: 0.0, ..default() })).with_children(|p| {
        let phase = if i % 2 == 0 { 0.0 } else { std::f32::consts::PI / 8.0 };
        p.spawn((Pickable::IGNORE, centred(100.0, 100.0), Gear { dir: if i % 2 == 0 { 1.0 } else { -1.0 }, phase }, UiTransform::from_rotation(Rot2::radians(phase)))).with_children(|p| {
            for k in 0..4 { p.spawn((Pickable::IGNORE, Node { border_radius: BorderRadius::all(percent(20)), ..centred(100.0, 20.0) }, BackgroundColor(body), UiTransform::from_rotation(Rot2::degrees(45.0 * k as f32)))); }
            p.spawn((Pickable::IGNORE, Node { border_radius: BorderRadius::MAX, ..centred(76.0, 76.0) }, BackgroundColor(body)));
        });
        p.spawn((Pickable::IGNORE, Node { border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..centred(54.0, 54.0) }, BackgroundColor(INK))).with_children(|p| {
            if done { p.spawn((Pickable::IGNORE, theme::icon(icons.get(Glyph::Check), size * 0.42, BRASS))); }
            else { p.spawn((Pickable::IGNORE, theme::text(["I", "II", "III"][i.min(2)], size * 0.26, if now { CREAM } else { Color::srgb(0.68, 0.74, 0.77) }))); }
        });
    });
}
fn gears(time: Res<Time>, set: Res<Settings>, mut spin: ResMut<Spin>, mut q: Query<(&Gear, &mut UiTransform)>) {
    let dt = time.delta_secs();
    if set.reduce_motion { return; }
    spin.boost *= (-1.2 * dt).exp();
    let speed = 0.18 + spin.boost;
    spin.angle = (spin.angle + speed * dt) % std::f32::consts::TAU;
    for (g, mut t) in &mut q { t.rotation = Rot2::radians(g.phase + g.dir * spin.angle); }
}

/// Brass pocket watch (1924) or LCD label (1994), with the role on a name plate.
fn badge(p: &mut ChildSpawnerCommands, era: Era) {
    p.spawn((Pickable::IGNORE, Node { align_items: AlignItems::Center, ..default() }, Pop(0.0))).with_children(|p| match era {
        Era::Curator => {
            p.spawn((Pickable::IGNORE, ZIndex(1), Node { width: Val::Rem(3.2), height: Val::Rem(3.2), margin: UiRect::top(Val::Rem(0.45)), ..default() })).with_children(|p| {
                // Bow and crown, then case and dial.
                p.spawn((Pickable::IGNORE, Node { border: UiRect::all(Val::Rem(0.14)), border_radius: BorderRadius::MAX, ..abs(Val::Rem(1.15), Val::Rem(-0.75), Val::Rem(0.9), Val::Rem(0.9)) }, BorderColor::all(hex(0xB07C22))));
                p.spawn((Pickable::IGNORE, Node { border_radius: BorderRadius::all(Val::Rem(0.12)), ..abs(Val::Rem(1.3), Val::Rem(-0.2), Val::Rem(0.6), Val::Rem(0.4)) }, BackgroundColor(hex(0xB07C22))));
                p.spawn((Pickable::IGNORE, Node { border: UiRect::all(Val::Rem(0.1)), border_radius: BorderRadius::MAX, ..centred(100.0, 100.0) }, BackgroundColor(BRASS), BorderColor::all(hex(0x8A5E14))));
                p.spawn((Pickable::IGNORE, Node { border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..centred(78.0, 78.0) }, BackgroundColor(PAPER), BorderColor::all(hex(0x8A5E14)))).with_children(|p| {
                    for k in 0..12 {
                        let (s, c) = (k as f32 * std::f32::consts::TAU / 12.0).sin_cos();
                        let (w, h) = if k % 3 == 0 { (6.0, 6.0) } else { (3.5, 3.5) };
                        p.spawn((Pickable::IGNORE, Node { border_radius: BorderRadius::MAX, ..abs(percent(50.0 + s * 42.0 - w / 2.0), percent(50.0 - c * 42.0 - h / 2.0), percent(w), percent(h)) }, BackgroundColor(INK)));
                    }
                    p.spawn((Pickable::IGNORE, theme::text("1924", 0.68, INK)));
                });
            });
            p.spawn((Pickable::IGNORE, Node { padding: UiRect { left: Val::Rem(1.3), right: Val::Rem(0.9), top: Val::Rem(0.25), bottom: Val::Rem(0.25) }, margin: UiRect { left: Val::Rem(-0.9), top: Val::Rem(0.45), ..default() }, border: UiRect::all(px(1)), border_radius: BorderRadius { top_right: CornerRadius { x: Val::Rem(1.1), y: Val::Rem(0.8) }, bottom_right: CornerRadius { x: Val::Rem(1.1), y: Val::Rem(0.8) }, ..default() }, ..default() }, BackgroundColor(PAPER), BorderColor::all(INK)))
                .with_child((Pickable::IGNORE, theme::heading(era.title(), 0.95, INK), TextLayout::no_wrap()));
        }
        Era::Archivist => {
            p.spawn((Pickable::IGNORE, Node { padding: UiRect::all(Val::Rem(0.28)), column_gap: Val::Rem(0.5), align_items: AlignItems::Center, border: UiRect { bottom: px(3), ..UiRect::all(px(1)) }, border_radius: BorderRadius::all(Val::Rem(0.35)), ..default() }, BackgroundColor(theme::SKY), BorderColor::all(INK))).with_children(|p| {
                p.spawn((Pickable::IGNORE, Node { padding: UiRect::axes(Val::Rem(0.45), Val::Rem(0.1)), border: UiRect { top: px(3), left: px(2), ..default() }, border_radius: BorderRadius::all(Val::Rem(0.15)), ..default() }, BackgroundColor(hex(0xA9BC98)), BorderColor::all(hex(0x7C8F6E)))).with_children(|p| {
                    // Unlit segments behind the lit ones.
                    p.spawn((Pickable::IGNORE, theme::text("1994", 1.5, hex(0x1D2A1C)), LetterSpacing::Rem(0.06)));
                    p.spawn((Pickable::IGNORE, theme::text("8888", 1.5, hex(0x1D2A1C).with_alpha(0.12)), LetterSpacing::Rem(0.06), abs(Val::Rem(0.45), Val::Rem(0.1), Val::Auto, Val::Auto)));
                });
                p.spawn((Pickable::IGNORE, Node { flex_direction: FlexDirection::Column, padding: UiRect::right(Val::Rem(0.5)), ..default() })).with_children(|p| {
                    p.spawn((Pickable::IGNORE, theme::text("USER", 0.5, theme::SOFT), LetterSpacing::Rem(0.08)));
                    p.spawn((Pickable::IGNORE, theme::heading(era.title(), 0.88, INK), TextLayout::no_wrap()));
                });
            });
        }
    });
}

// ---- layout ----

fn setup(mut commands: Commands, s: Res<Session>, mut hint: ResMut<HintState>, icons: Res<GlyphIcons>, set: Res<Settings>) {
    let root = |z: i32| (DespawnOnExit(AppState::Playing), Pickable::IGNORE, GlobalZIndex(z));
    let gap = Val::Rem(0.7);
    let safe = commands.spawn((HudShell, root(10), super::safe_area::SafePad { extra: 0.0 }, Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() })).id();
    let shell = commands.spawn((ChildOf(safe), Pickable::IGNORE, Node { width: percent(100), height: percent(100), ..default() })).id();
    commands.spawn((Left, ChildOf(shell), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: gap, top: gap, flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, row_gap: Val::Rem(0.45), ..default() }));
    commands.spawn((Right, ChildOf(shell), Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: gap, top: gap, column_gap: Val::Rem(0.35), ..default() })).with_children(|p| {
        for b in [HudBtn::Reveal, HudBtn::Mute, HudBtn::Journal, HudBtn::Chat, HudBtn::Pause] {
            p.spawn((b, Tip::default(), hud_btn(0.0, 2.5))).with_children(|p| {
                match b {
                    // Speech bubble: no such glyph, so it is drawn.
                    HudBtn::Chat => { p.spawn((Pickable::IGNORE, Node { width: Val::Rem(1.45), height: Val::Rem(1.05), margin: UiRect::bottom(Val::Rem(0.15)), border_radius: BorderRadius { bottom_left: CornerRadius::circular(Val::Rem(0.05)), ..BorderRadius::all(Val::Rem(0.4)) }, align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: Val::Rem(0.14), ..default() }, BackgroundColor(INK))).with_children(|p| for _ in 0..3 { p.spawn((Pickable::IGNORE, Node { width: Val::Rem(0.2), height: Val::Rem(0.2), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(PAPER))); }); }
                    b => { p.spawn((Pickable::IGNORE, theme::icon(icons.get(match b { HudBtn::Reveal => Glyph::Eye, HudBtn::Mute => Glyph::Speaker, HudBtn::Journal => Glyph::Book, _ => Glyph::Pause }), 1.5, PAPER))); }
                }
                if b == HudBtn::Mute { p.spawn((Slash, Pickable::IGNORE, Node { border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..centred(92.0, 12.0) }, BackgroundColor(CREAM), BorderColor::all(INK), UiTransform::from_rotation(Rot2::degrees(-45.0)), Visibility::Hidden)); }
                if matches!(b, HudBtn::Journal | HudBtn::Chat) {
                    p.spawn((Count(b), Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: Val::Rem(-0.35), bottom: Val::Rem(-0.35), min_width: Val::Rem(1.05), height: Val::Rem(1.05), padding: UiRect::horizontal(Val::Rem(0.2)), border_radius: BorderRadius::MAX, border: UiRect::all(px(1)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, display: Display::None, ..default() }, BackgroundColor(BRASS), BorderColor::all(INK)))
                        .with_child((Pickable::IGNORE, theme::text("", 0.6, INK)));
                }
            });
        }
    });
    // The thumb controls share a baseline with the inventory. Keep the room clear.
    commands.spawn((SwapDock, ChildOf(shell), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: gap, bottom: gap, ..default() }));
    commands.spawn((ZoomDock, ChildOf(shell), Pickable::IGNORE, Node {
        position_type: PositionType::Absolute, right: gap, bottom: gap,
        align_items: AlignItems::Center, column_gap: px(4), ..default()
    })).with_children(|p| {
        for (b, label) in [(HudBtn::ZoomOut, "-"), (HudBtn::Reset, "100%"), (HudBtn::ZoomIn, "+")] {
            let mut button = p.spawn((b, Tip::default(), hud_btn(0.0, 2.5)));
            if b == HudBtn::Reset {
                button.entry::<Node>().and_modify(|mut n| n.flex_direction = FlexDirection::Column);
                button.with_child((ZoomLabel, Pickable::IGNORE, theme::text(label, 0.96, CREAM), TextLayout::no_wrap()));
                button.with_child((Pickable::IGNORE, theme::text("RESET", 0.58, PAPER), LetterSpacing::Rem(0.08)));
            } else {
                button.with_child((Pickable::IGNORE, theme::text(label, 1.65, PAPER)));
            }
        }
    });
    commands.spawn((Lane, ChildOf(shell), Pickable::IGNORE, GlobalZIndex(58), Node { position_type: PositionType::Absolute, left: px(0), right: px(0), top: gap, flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Rem(0.35), ..default() }))
        .with_child((Notice, Pickable::IGNORE, Node::default()));
    commands.spawn((Strip, ChildOf(shell), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(0), right: px(0), bottom: gap, justify_content: JustifyContent::Center, column_gap: Val::Rem(0.4), ..default() }));
    commands.spawn((Hints, ChildOf(shell), Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: gap, bottom: Val::Rem(4.4), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: Val::Rem(0.3), ..default() }));
    commands.spawn((Bubbles, ChildOf(shell), Pickable::IGNORE, GlobalZIndex(57), Node { position_type: PositionType::Absolute, left: gap, bottom: Val::Rem(4.4), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, row_gap: Val::Rem(0.4), max_width: Val::Rem(17.0), ..default() }));
    commands.spawn((TipBox, ChildOf(shell), Pickable::IGNORE, GlobalZIndex(80), Visibility::Hidden, Node { position_type: PositionType::Absolute, max_width: Val::Rem(17.0), padding: UiRect::axes(Val::Rem(0.7), Val::Rem(0.45)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(Val::Rem(0.5)), flex_direction: FlexDirection::Column, row_gap: Val::Rem(0.15), ..default() }, BackgroundColor(CARD.with_alpha(0.98)), BorderColor::all(BRASS))).with_children(|p| {
        p.spawn((Pickable::IGNORE, theme::text("", 0.8, CREAM)));
        p.spawn((Pickable::IGNORE, theme::text("", 0.7, PAPER)));
    });
    // Opening title and control hints only for a new game, not when continuing or joining halfway.
    let untouched = s.game.chapter == Chapter::Study && s.game.journal.iter().all(|j| j.is_empty());
    hint.fresh = untouched;
    if untouched && !s.live { title_card(&mut commands, &icons, Chapter::Study, &set); }
}
/// Match the main toolbar while keeping the hit area independent of icon size.
fn hud_btn(pad_x: f32, w: f32) -> impl Bundle {
    (Btn::default(), theme::BtnSkin::default(), Node {
        min_width: Val::Rem(w), height: Val::Rem(2.5), padding: UiRect::horizontal(Val::Rem(pad_x)),
        border_radius: BorderRadius::MAX, ..theme::btn_node()
    }, BorderColor::all(INK))
}

/// Corner anchors sit inside the safe-area shell. Compact keeps the same corners.
fn layout(view: Res<theme::Layout>, scale: Res<UiScale>, rem: Res<RemSize>, rig: Res<CamRig>,
    mut label: Query<&mut Text, With<ZoomLabel>>,
    mut roots: Query<(&mut Node, Has<Left>, Has<SwapDock>, Has<ZoomDock>, Has<Hints>, Has<Bubbles>, Has<Strip>),
        (Without<HudBtn>, Or<(With<Left>, With<Right>, With<SwapDock>, With<ZoomDock>, With<Hints>, With<Bubbles>, With<Strip>)>)>,
    mut buttons: Query<(&HudBtn, &mut Node)>) {
    let zoom = (100.0 * CamRig::default().height / rig.height).round() as u32;
    for mut t in &mut label { t.set_if_neq(Text::new(format!("{zoom}%"))); }
    let edge = px(if view.compact { 10. } else { 16. });
    let bottom = edge;
    let size = (2.5 * rem.0).max(44.0 / scale.0);
    for (mut n, left, swap, dock, hints, bubbles, strip) in &mut roots {
        if !strip {
            if left || swap || bubbles { if n.left != edge { n.left = edge; } }
            else if n.right != edge { n.right = edge; }
        }
        if !swap && !dock && !hints && !bubbles && !strip && n.top != edge { n.top = edge; }
        if strip {
            let y = if view.narrow { px(size + 21.) } else { bottom };
            if n.bottom != y { n.bottom = y; }
        } else if swap || dock {
            if n.bottom != bottom { n.bottom = bottom; }
        } else if hints || bubbles {
            let y = px(size * if view.narrow { 2. } else { 1. } + 24.);
            if n.bottom != y { n.bottom = y; }
        }
    }
    for (id, mut n) in &mut buttons {
        let width = px(if *id == HudBtn::Reset { size.max(3.8 * rem.0) } else { size });
        if n.min_width != width { n.min_width = width; }
        if n.height != px(size) { n.height = px(size); }
    }
}

/// Hide the HUD while a modal covers the room.
fn hide_hud(ov: Res<Overlay>, mut shell: Query<&mut Visibility, With<HudShell>>) {
    let want = if ov.open() { Visibility::Hidden } else { Visibility::Inherited };
    for mut v in &mut shell { v.set_if_neq(want); }
}

/// Badge, chapter gears, and either the era swap button (Solo) or the partner's status.
fn left(compact: Res<theme::Layout>, dock: Query<Entity, With<SwapDock>>, mut commands: Commands, s: Res<Session>, set: Res<Settings>, icons: Res<GlyphIcons>, net: Res<NetStatus>, root: Query<Entity, With<Left>>, added: Query<(), Added<Left>>, mut last: Local<Option<(Era, usize, Mode, bool, KeyCode, NetStatus, Vec<Mate>)>>) {
    let key = (s.era, s.game.progress(), s.mode, s.partner, key_for(Act::SwapEra, &set.bindings), net.clone(), s.crew.clone());
    if !compact.is_changed() && added.is_empty() && last.as_ref() == Some(&key) { return; }
    let Ok(root) = root.single() else { return };
    let other = s.era.other();
    let Ok(dock) = dock.single() else { return };
    commands.entity(dock).despawn_children().with_children(|p| {
        if s.mode != Mode::Solo { return; }
        p.spawn((HudBtn::Swap, hud_btn(if compact.compact { 0.45 } else { 0.8 }, 2.5), Tip { title: format!("Visit {}", other.year()), body: format!("Be {} for a while.", other.title()) })).with_children(|p| {
            p.spawn((Pickable::IGNORE, theme::icon(icons.get(Glyph::Hourglass), 1.45, era_color(other))));
            p.spawn((Pickable::IGNORE, theme::text(if compact.narrow { other.year().into() } else { format!("Swap  {}", other.year()) }, 0.95, era_color(other)), TextLayout::no_wrap()));
            if !compact.compact && !crate::platform::TOUCH { p.spawn(keycap(key_name(key.4))); }
        });
    });
    commands.entity(root).despawn_children().with_children(|p| {
        if compact.compact {
            p.spawn(plate(0.45)).with_children(|p| {
                p.spawn((Pickable::IGNORE, theme::text(s.era.year(), 1.08, era_color(s.era))));
                if !compact.narrow { p.spawn((Pickable::IGNORE, theme::text(s.era.title(), 0.82, PAPER))); }
            });
        } else { badge(p, s.era); }
        p.spawn((Pickable::IGNORE, Node { column_gap: Val::Rem(0.4), align_items: AlignItems::Center, ..default() })).with_children(|p| {
            let ch = s.game.chapter;
            p.spawn((plate(0.45), Hovered::default(), Tip { title: format!("Chapter {}", chapter_numeral(ch)), body: format!("{}. {} of 3 chapters finished.", chapter_name(ch), s.game.progress()) })).insert(Pickable { should_block_lower: false, is_hoverable: true })
                .with_child((Pickable::IGNORE, Node { align_items: AlignItems::Center, ..default() })).with_children(|p| for i in 0..3 { gear(p, &icons, if compact.compact { 1.35 } else { 1.9 }, i, s.game.progress()); });
            if s.mode != Mode::Solo {
                let (g, t) = if s.partner { (Glyph::Check, format!("{} is here", other.title())) } else { (Glyph::Hourglass, format!("{} is away", other.title())) };
                let others: Vec<&Mate> = s.others().collect();
                p.spawn(plate(0.6)).with_children(|p| {
                    if others.is_empty() {
                        p.spawn((Pickable::IGNORE, theme::icon(icons.get(g), 1.1, era_color(other))));
                        p.spawn((Pickable::IGNORE, theme::text(t, 0.7, PAPER), TextLayout::no_wrap()));
                    }
                    for m in &others { mate(p, m); }
                    // One colleague: there is room to say it in words.
                    if let [m] = others[..] { p.spawn((Pickable::IGNORE, theme::text(format!("{} is {}", m.name, if m.here { "here" } else { "away" }), 0.7, PAPER), TextLayout::no_wrap())); }
                });
            }
        });
    });
    *last = Some(key);
}

/// A colleague: their initial on the colour of their era, hollow while they are away.
fn mate(p: &mut ChildSpawnerCommands, m: &Mate) {
    let color = era_color(m.era);
    let initial: String = m.name.chars().find(|c| c.is_ascii_alphanumeric()).unwrap_or('?').to_uppercase().collect();
    p.spawn((Hovered::default(), Pickable { should_block_lower: false, is_hoverable: true }, Tip { title: m.name.clone(), body: format!("{}, {}. {}", m.era.title(), m.era.year(), if m.here { "At work." } else { "Away." }) },
        Node { width: Val::Rem(1.35), height: Val::Rem(1.35), flex_shrink: 0.0, align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() },
        BorderColor::all(color.with_alpha(if m.here { 1.0 } else { 0.6 })), BackgroundColor(if m.here { color } else { Color::NONE })))
        .with_child((Pickable::IGNORE, theme::text(initial, 0.72, if m.here { INK } else { color })));
}

/// Mute slash, unread counters and tooltips of the top-right buttons.
fn right(s: Res<Session>, set: Res<Settings>, ov: Res<Overlay>, log: Res<ChatLog>, mut seen: ResMut<Seen>, mut slash: Query<&mut Visibility, With<Slash>>, mut tips: Query<(&HudBtn, &mut Tip, &mut Btn)>, mut counts: Query<(&Count, &mut Node, &Children)>, mut text: Query<&mut Text>) {
    let e = s.era.idx();
    if *ov == Overlay::Journal { seen.journal[e] = s.game.journal[e].len(); }
    if *ov == Overlay::Chat { seen.chat = log.lines.len(); }
    for mut v in &mut slash { v.set_if_neq(if set.muted { Visibility::Inherited } else { Visibility::Hidden }); }
    for (c, mut n, kids) in &mut counts {
        let k = if c.0 == HudBtn::Journal { s.game.journal[e].len().saturating_sub(seen.journal[e]) } else { log.lines.len().saturating_sub(seen.chat) };
        let d = if k > 0 { Display::Flex } else { Display::None };
        if n.display != d { n.display = d; }
        if k > 0 { for c in kids { if let Ok(mut t) = text.get_mut(*c) { let l = if k > 9 { "9+".into() } else { k.to_string() }; if t.0 != l { t.0 = l; } } } }
    }
    let k = |a| key_name(key_for(a, &set.bindings));
    for (b, mut t, mut btn) in &mut tips {
        let (title, body, on) = match b {
            HudBtn::Mute => if set.muted { ("Sound is off".to_string(), "Blissful silence. Click to regret it.", true) } else { ("Sound is on".into(), "Click to mute.", false) },
            HudBtn::Journal => (format!("Clue journal ({})", k(Act::Journal)), "Everything you noticed, in better handwriting.", *ov == Overlay::Journal),
            HudBtn::Chat => (format!("Chat ({})", k(Act::Chat)), if s.mode == Mode::Solo { "Talk to yourself, across seventy years." } else { "Shout across seventy years." }, *ov == Overlay::Chat),
            HudBtn::Pause => (format!("Pause ({})", k(Act::Pause)), if s.mode == Mode::Solo { "Time can wait. It usually does." } else { "Your colleague carries on without you." }, *ov == Overlay::Pause),
            HudBtn::Swap => continue,
            HudBtn::ZoomIn => (format!("Zoom in ({})", k(Act::ZoomIn)), "Move 10% closer.", false),
            HudBtn::ZoomOut => (format!("Zoom out ({})", k(Act::ZoomOut)), "Step back a little.", false),
            HudBtn::Reset => (format!("Reset view ({})", k(Act::ResetView)), "Centre the room and restore the camera.", false),
            HudBtn::Reveal => ("Prop markers".into(), if set.always_markers { "Hide markers." } else { "Show usable objects." }, set.always_markers),
        };
        t.set_if_neq(Tip { title, body: body.into() });
        if btn.on != on { btn.on = on; }
    }
}

/// Item cards of the viewed era. New arrivals pop.
fn inventory(compact: Res<theme::Layout>, mut commands: Commands, s: Res<Session>, icons: Res<GlyphIcons>, set: Res<Settings>, mut fresh: ResMut<Fresh>, root: Query<Entity, With<Strip>>, added: Query<(), Added<Strip>>, mut last: Local<Option<(Era, Chapter, Vec<Item>, bool)>>) {
    let key = (s.era, s.game.chapter, s.game.inv[s.era.idx()].clone(), set.high_contrast);
    if !compact.is_changed() && added.is_empty() && last.as_ref() == Some(&key) { return; }
    let Ok(root) = root.single() else { return };
    let known = last.take().filter(|l| added.is_empty() && l.0 == key.0 && l.1 == key.1).map(|l| l.2);
    let ellipse = CornerRadius { x: Val::Rem(1.7), y: Val::Rem(1.15) };
    let radius = BorderRadius { top_left: ellipse, top_right: ellipse, bottom_left: ellipse, bottom_right: ellipse };
    let node = Node { width: Val::Rem(if compact.compact { 2.7 } else { 3.7 }), height: Val::Rem(if compact.compact { 2.5 } else { 2.9 }), border: UiRect::all(px(2)), border_radius: radius, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    commands.entity(root).despawn_children().with_children(|p| {
        for i in 0..key.2.len().max(if compact.compact { 0 } else { 3 }) {
            let Some(&item) = key.2.get(i) else {
                p.spawn((Pickable::IGNORE, node.clone(), BackgroundColor(PAPER.with_alpha(0.38)), BorderColor::all(INK.with_alpha(0.6)))).with_child((Pickable::IGNORE, Node { width: Val::Rem(0.35), height: Val::Rem(0.35), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(PAPER.with_alpha(0.35))));
                continue;
            };
            let mut slot = p.spawn((Slot(item), Btn::default(), Tip { title: item.name().into(), body: item.blurb().into() }, node.clone(), theme::BtnSkin::default(), BorderColor::all(INK)));
            slot.with_child((Pickable::IGNORE, theme::icon(icons.get(item.glyph()), 2.0, if key.3 { Color::WHITE } else { era_color(key.0) })));
            // The two ticket halves and the three keys share a glyph: letter them.
            let letter = match item { Item::TicketLeft => "L", Item::TicketRight => "R", Item::Chronokey => "C", Item::PendulumKey => "P", Item::FuseKey => "F", _ => "" };
            if !letter.is_empty() { slot.with_child((Pickable::IGNORE, theme::text(letter, 0.6, PAPER), Node { position_type: PositionType::Absolute, right: Val::Rem(0.55), bottom: Val::Rem(0.15), ..default() })); }
            if known.as_ref().is_some_and(|k| !k.contains(&item)) { slot.insert(Pop(0.0)); fresh.0 = Some((item, 4.0)); }
        }
    });
    *last = Some(key);
}

// ---- messages from the simulation ----

fn effects(mut commands: Commands, mut fx: MessageReader<Fx>, s: Res<Session>, set: Res<Settings>, icons: Res<GlyphIcons>, ov: Res<Overlay>, mut log: ResMut<ChatLog>, mut spin: ResMut<Spin>, lane: Query<Entity, With<Lane>>, bubbles: Query<(Entity, Option<&Children>), With<Bubbles>>, mut toasts: Query<(Entity, &Toast, &mut Life)>, alive: Query<(), With<Bubble>>) {
    let Ok(lane) = lane.single() else { return };
    let mut shown = Vec::new();
    for Fx(e, by) in fx.read() {
        match e {
            Effect::Toast { era, text } if *era == s.era || s.mode == Mode::Solo => {
                if shown.contains(&text) { continue; }
                shown.push(text);
                let secs = (text.chars().count() as f32 / 14.0 + 1.2).max(2.6);
                if let Some((_, _, mut l)) = toasts.iter_mut().find(|t| t.1.0 == *text) { l.age = l.age.min(0.3); continue; }
                let mut old: Vec<_> = toasts.iter().map(|t| (t.2.age, t.0)).collect();
                old.sort_by(|a, b| b.0.total_cmp(&a.0));
                if old.len() >= 3 { commands.entity(old[0].1).try_despawn(); }
                let here = *era == s.era;
                let id = commands.spawn((Toast(text.clone()), Life { age: 0.0, secs, slide: vec2(0.0, -1.0) }, Fade(0.0), plate(0.8))).with_children(|p| {
                    // In Solo the other era's news is labelled, not hidden.
                    if !here { p.spawn((Pickable::IGNORE, Node { padding: UiRect::axes(Val::Rem(0.35), Val::Rem(0.05)), border_radius: BorderRadius::all(Val::Rem(0.25)), flex_shrink: 0.0, ..default() }, BackgroundColor(era_color(*era)))).with_child((Pickable::IGNORE, theme::text(format!("In {}", era.year()), 0.65, INK), TextLayout::no_wrap())); }
                    p.spawn((Pickable::IGNORE, theme::text(text.clone(), 0.8, PAPER), TextLayout::justify(Justify::Center), Node { max_width: Val::Rem(25.0), ..default() }));
                }).id();
                commands.entity(lane).add_child(id);
            }
            Effect::Solved(id) => {
                spin.boost = 5.0;
                let b = commands.spawn((Life { age: 0.0, secs: 3.6, slide: vec2(0.0, -2.0) }, Fade(0.0), Pop(0.0), Pickable::IGNORE, Node { padding: UiRect::axes(Val::Rem(1.2), Val::Rem(0.5)), column_gap: Val::Rem(0.9), align_items: AlignItems::Center, border: UiRect::all(px(2)), border_radius: BorderRadius::all(Val::Rem(1.4)), ..default() }, BackgroundColor(CARD), BorderColor::all(BRASS))).with_children(|p| {
                    gear(p, &icons, 2.1, 0, 1);
                    p.spawn((Pickable::IGNORE, Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() })).with_children(|p| {
                        p.spawn((Pickable::IGNORE, theme::text("ENIGMA SOLVED", 0.65, BRASS), LetterSpacing::Rem(0.14)));
                        p.spawn((Pickable::IGNORE, theme::heading(enigma_name(id), 1.15, PAPER), TextLayout::justify(Justify::Center)));
                    });
                    gear(p, &icons, 2.1, 0, 1);
                }).id();
                commands.entity(lane).insert_children(0, &[b]);
            }
            Effect::Sent { item } => {
                // The card floats up and away.
                commands.spawn((DespawnOnExit(AppState::Playing), Pickable::IGNORE, GlobalZIndex(11), Life { age: 0.0, secs: 1.4, slide: vec2(0.0, 0.0) }, Fade(1.0), Rising, Node { position_type: PositionType::Absolute, left: percent(50), margin: UiRect::left(Val::Rem(-1.2)), bottom: Val::Rem(3.2), ..default() }))
                    .with_child((Pickable::IGNORE, theme::icon(icons.get(item.glyph()), 2.4, BRASS)));
            }
            Effect::ChapterDone(c) => { spin.boost = 8.0; if let Some(n) = match c { Chapter::Study => Some(Chapter::Clocktower), Chapter::Clocktower => Some(Chapter::Observatory), _ => None } { title_card(&mut commands, &icons, n, &set); } }
            Effect::Chat { from, text } => {
                let name = s.name(*by).map(str::to_owned);
                log.lines.push(Line { from: *from, text: text.clone(), by: *by, name: name.clone() });
                if *ov == Overlay::Chat { continue; }
                let Ok((root, kids)) = bubbles.single() else { continue };
                let shown: Vec<Entity> = kids.map(|k| k.iter().filter(|e| alive.contains(*e)).collect()).unwrap_or_default();
                if shown.len() >= 3 { commands.entity(shown[0]).try_despawn(); }
                let id = commands.spawn((Bubble, Life { age: 0.0, secs: BUBBLE_SECS, slide: vec2(-1.5, 0.0) }, Fade(0.0), Pickable::IGNORE, Node::default())).with_children(|p| speech(p, &icons, *from, text, name.as_deref(), s.mine(*from, *by))).id();
                commands.entity(root).add_child(id);
            }
            _ => {}
        }
    }
}

/// One chat bubble: cream paper for 1924, terminal grey for 1994, always with the sender's name.
fn speech(p: &mut ChildSpawnerCommands, icons: &GlyphIcons, from: Era, text: &str, name: Option<&str>, me: bool) {
    let (bg, line) = match from { Era::Curator => (PAPER, hex(0xB07C22)), Era::Archivist => (hex(0xCFE0DF), hex(0x3F6B6E)) };
    let r = CornerRadius::circular(Val::Rem(if from == Era::Curator { 0.9 } else { 0.35 }));
    p.spawn((Pickable::IGNORE, Node { flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Rem(0.75), Val::Rem(0.35)), border: UiRect::all(px(2)), border_radius: BorderRadius { top_left: r, top_right: r, bottom_right: r, bottom_left: CornerRadius::circular(px(2)) }, max_width: Val::Rem(17.0), ..default() }, BackgroundColor(bg), BorderColor::all(line))).with_children(|p| {
        p.spawn((Pickable::IGNORE, theme::text(format!("{}{}, {}", name.unwrap_or(from.title()), if me { " (you)" } else { "" }, from.year()), 0.6, hex(0x4A3A1C))));
        p.spawn((Pickable::IGNORE, Node { column_gap: Val::Rem(0.4), align_items: AlignItems::Center, ..default() })).with_children(|p| {
            if let Some((g, _)) = QUICK_CHAT.iter().find(|q| q.1 == text) { p.spawn((Pickable::IGNORE, theme::icon(icons.get(*g), 1.2, INK))); }
            p.spawn((Pickable::IGNORE, theme::text(text, 0.85, INK), TextLayout::linebreak(LineBreak::WordOrCharacter)));
        });
    });
}

fn title_card(commands: &mut Commands, icons: &GlyphIcons, c: Chapter, set: &Settings) {
    let progress = match c { Chapter::Study => 0, Chapter::Clocktower => 1, _ => 2 };
    commands.spawn((DespawnOnExit(AppState::Playing), Pickable::IGNORE, GlobalZIndex(65), Life { age: -0.2, secs: 5.0, slide: Vec2::ZERO }, Fade(0.0), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })).with_children(|p| {
        p.spawn((Pickable::IGNORE, Node { width: percent(100), padding: UiRect::axes(Val::Rem(1.0), Val::Rem(1.6)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Rem(0.35), border: UiRect::vertical(px(2)), ..default() }, BackgroundColor(INK.with_alpha(if set.high_contrast { 1.0 } else { 0.9 })), BorderColor::all(BRASS))).with_children(|p| {
            p.spawn((Pickable::IGNORE, Node { margin: UiRect::bottom(Val::Rem(0.4)), ..default() })).with_children(|p| for i in 0..3 { gear(p, icons, 2.8, i, progress); });
            p.spawn((Pickable::IGNORE, theme::text(format!("CHAPTER {}", chapter_numeral(c)), 0.95, BRASS), LetterSpacing::Rem(0.3)));
            p.spawn((Pickable::IGNORE, theme::heading(chapter_name(c), 2.15, PAPER), TextLayout::justify(Justify::Center)));
            p.spawn((Pickable::IGNORE, theme::text(chapter_quip(c), 0.95, COOL), TextLayout::justify(Justify::Center)));
        });
    });
}

/// Online only: "waiting for your partner", with the address to read out.
fn notice(mut commands: Commands, s: Res<Session>, net: Res<NetStatus>, icons: Res<GlyphIcons>, root: Query<Entity, With<Notice>>, added: Query<(), Added<Notice>>, mut last: Local<Option<(Mode, bool, NetStatus, Era)>>) {
    let key = (s.mode, s.partner, net.clone(), s.era);
    if added.is_empty() && last.as_ref() == Some(&key) { return; }
    let Ok(root) = root.single() else { return };
    let who = s.era.other().title();
    let lines = match (&*net, s.mode, s.partner) {
        (_, Mode::Solo, _) | (_, _, true) => None,
        (NetStatus::Failed(e), ..) => Some(("The line has gone dead".to_string(), e.clone())),
        (NetStatus::Connecting, ..) => Some(("Reconnecting".into(), "Shouting down the decades. One moment.".into())),
        (NetStatus::Hosting { port, lan_ip }, ..) => Some((format!("Waiting for {who}"), if lan_ip.is_empty() { format!("They may join on port {port}. Do look around meanwhile.") } else { format!("They may join at {lan_ip}:{port}") })),
        (NetStatus::Room { code }, ..) => Some((format!("Waiting for {who}"), format!("They may join with the code {code}"))),
        (_, Mode::Host, _) => Some((format!("Waiting for {who}"), "Do look around meanwhile.".into())),
        _ => None,
    };
    let shown = if lines.is_some() { Display::Flex } else { Display::None };
    commands.entity(root).insert(Node { display: shown, ..default() }).despawn_children();
    if let Some((a, b)) = lines {
        commands.entity(root).with_children(|p| { p.spawn(plate(0.9)).with_children(|p| {
            p.spawn((Pickable::IGNORE, theme::icon(icons.get(Glyph::Hourglass), 1.6, CREAM)));
            p.spawn((Pickable::IGNORE, Node { flex_direction: FlexDirection::Column, max_width: Val::Rem(22.0), ..default() })).with_children(|p| {
                p.spawn((Pickable::IGNORE, theme::text(a, 0.85, CREAM)));
                p.spawn((Pickable::IGNORE, theme::text(b, 0.75, PAPER), TextLayout::linebreak(LineBreak::WordOrCharacter)));
            });
        }); });
    }
    *last = Some(key);
}

/// First-minute control reminders. Each disappears once used; all fade after a while.
fn hints(compact: Res<theme::Layout>, mut commands: Commands, time: Res<Time>, s: Res<Session>, set: Res<Settings>, c: Res<Controls>, ov: Res<Overlay>, rig: Res<CamRig>, target: Query<&ComputedUiRenderTargetInfo, With<Hints>>, rem: Res<RemSize>, mut st: ResMut<HintState>, mut intents: MessageReader<Intent>, mut swaps: MessageReader<SwapEra>, root: Query<Entity, With<Hints>>, added: Query<(), Added<Hints>>, mut last: Local<(Vec<usize>, f32)>) {
    let Ok(root) = root.single() else { return };
    let mut used = st.used;
    for i in intents.read() {
        if matches!(i.action, Action::Click(_) | Action::Alt(_) | Action::Button(..)) { used[0] = true; }
        if crate::platform::TOUCH { used[4] |= matches!(i.action, Action::Alt(_)); }
        else { used[3] |= matches!(i.action, Action::Ping { .. }); }
    }
    if !added.is_empty() { last.1 = rig.yaw; }
    used[0] |= matches!(*ov, Overlay::Panel(_));
    used[1] |= !rig.cinematic && (rig.yaw - last.1).abs() > 0.15;
    used[2] |= swaps.read().count() > 0;
    used[3] |= matches!(*ov, Overlay::PingWheel { .. });
    if crate::platform::TOUCH {
        used[3] |= (rig.height - CamRig::default().height).abs() > 0.1;
    } else { used[4] |= c.just(Act::Reveal) || set.always_markers; }
    used[5] |= *ov == Overlay::Journal;
    if used != st.used { st.used = used; }
    if !ov.open() { st.t += time.delta_secs(); }
    let room = target.single().map(|t| t.logical_size().x / rem.0).unwrap_or(64.0);
    let show: Vec<usize> = if !st.fresh || st.t > (if compact.compact { 35.0 } else { 90.0 }) { vec![] } else { (0..6).filter(|i| !st.used[*i] && (*i != 2 || s.mode == Mode::Solo)).take(if compact.compact { 1 } else if room < 45.0 { 2 } else { 4 }).collect() };
    if added.is_empty() && last.0 == show { return; }
    let k = |a| key_name(key_for(a, &set.bindings));
    commands.entity(root).despawn_children().with_children(|p| for i in &show {
        let (key, what) = if crate::platform::TOUCH {
            match i {
                0 => ("Tap".into(), "use a thing"),
                1 => ("Drag".into(), "look around"),
                2 => ("Hourglass".into(), "swap era"),
                3 => ("Pinch".into(), "zoom"),
                4 => ("Hold".into(), "second action"),
                _ => ("Book".into(), "open journal"),
            }
        } else { match i { 0 => ("Click".into(), "use a thing"), 1 => (if set.toggle_drag { "Right-click".into() } else { "Right-drag".to_string() }, "look around"), 2 => (k(Act::SwapEra), "swap era"), 3 => (k(Act::Ping), "ping a spot"), 4 => (k(Act::Reveal), "show what is usable"), _ => (k(Act::Journal), "open the journal") } };
        p.spawn(plate(0.45)).with_children(|p| { p.spawn(keycap(key)); p.spawn((Pickable::IGNORE, theme::text(what, 0.7, PAPER), TextLayout::no_wrap())); });
    });
    last.0 = show;
}

// ---- input ----

fn typing(focus: &InputFocus, fields: &Query<(), With<EditableText>>) -> bool { focus.get().is_some_and(|e| fields.contains(e)) }
fn shortcuts(mut quick: ResMut<QuickOpen>, c: Res<Controls>, at: Res<AtStart>, focus: Res<InputFocus>, fields: Query<(), With<EditableText>>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>) {
    // Someone else (panel, menu) already dealt with this key press.
    if c.just.is_empty() || *ov != at.0 { return; }
    if c.just(Act::Back) {
        if *ov == Overlay::Chat && quick.0 { quick.0 = false; return; }
        match *ov { Overlay::Journal | Overlay::Chat => stack.pop(&mut ov), Overlay::None => stack.push(&mut ov, Overlay::Pause), _ => {} }
    } else if typing(&focus, &fields) {
    } else if c.just(Act::Journal) {
        match &*ov {
            Overlay::Journal => stack.pop(&mut ov),
            Overlay::None | Overlay::Panel(_) | Overlay::Chat | Overlay::Pause => stack.push(&mut ov, Overlay::Journal),
            _ => {}
        }
    } else if c.just(Act::Chat) && matches!(*ov, Overlay::None | Overlay::Chat | Overlay::Journal | Overlay::Pause) { stack.toggle(&mut ov, Overlay::Chat); }
    else if c.just(Act::Pause) && matches!(*ov, Overlay::None | Overlay::Pause) { stack.toggle(&mut ov, Overlay::Pause); }
}

fn buttons(mut view: MessageWriter<View>, slots: Query<&Slot>, mut fresh: ResMut<Fresh>, mut commands: Commands, mut ev: MessageReader<Pressed>, q: Query<&HudBtn>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut set: ResMut<Settings>, mut swap: MessageWriter<SwapEra>) {
    for Pressed(e) in ev.read() {
        if let Ok(slot) = slots.get(*e) { fresh.0 = Some((slot.0, 4.0)); }
        if let Ok(b) = q.get(*e) {
            if ov.open() { continue; }
            let to = match b {
                HudBtn::Mute => { set.muted = !set.muted; commands.queue(SaveSettingsDeferred::default()); continue; }
                HudBtn::Swap => { swap.write(SwapEra); continue; }
                HudBtn::Reveal => { set.always_markers = !set.always_markers; commands.queue(SaveSettingsDeferred::default()); continue; }
                HudBtn::ZoomIn => { view.write(View::In); continue; }
                HudBtn::ZoomOut => { view.write(View::Out); continue; }
                HudBtn::Reset => { view.write(View::Reset); continue; }
                HudBtn::Journal => Overlay::Journal, HudBtn::Chat => Overlay::Chat, HudBtn::Pause => Overlay::Pause,
            };
            stack.toggle(&mut ov, to);
        }
    }
}

fn chat_actions(mut pressed: MessageReader<Pressed>, buttons: Query<&ChatBtn>, mut quick: ResMut<QuickOpen>,
    mut input: ResMut<InputFocus>, mut field: Query<(Entity, &mut EditableText), With<ChatInput>>,
    mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, session: Res<Session>, mut intent: MessageWriter<Intent>) {
    for Pressed(e) in pressed.read() {
        if *ov != Overlay::Chat { return; }
        let Ok(action) = buttons.get(*e) else { continue };
        match action {
            ChatBtn::Replies => { quick.0 = !quick.0; input.clear(); }
            ChatBtn::Quick(i) if quick.0 => {
                intent.write(Intent { era: session.era, action: Action::Quick(*i) });
                quick.0 = false;
            }
            ChatBtn::Send if !quick.0 => if let Ok((e, mut f)) = field.single_mut() {
                if !f.is_composing() { send(&mut f, session.era, &mut intent); }
                if crate::platform::TOUCH { input.clear(); } else { input.set(e, FocusCause::Navigated); }
            },
            ChatBtn::Close => { input.clear(); stack.pop(&mut ov); }
            _ => {}
        }
    }
}
fn send(f: &mut EditableText, era: Era, out: &mut MessageWriter<Intent>) {
    let t = f.value().to_string();
    if !t.trim().is_empty() { out.write(Intent { era, action: Action::Chat(t.trim().into()) }); f.clear(); }
}

// ---- chat overlay ----

fn chat_close(mut commands: Commands, ov: Res<Overlay>, state: Res<State<AppState>>,
    q: Query<Entity, With<ChatRoot>>, mut quick: ResMut<QuickOpen>, mut focus: ResMut<InputFocus>,
    fields: Query<(), With<ChatInput>>) {
    if *ov == Overlay::Chat && *state.get() == AppState::Playing { return; }
    if quick.0 { quick.0 = false; }
    if focus.get().is_some_and(|e| fields.contains(e)) { focus.clear(); }
    for e in &q { commands.entity(e).try_despawn(); }
}

fn chat_ui(mut commands: Commands, ov: Res<Overlay>, s: Res<Session>, icons: Res<GlyphIcons>,
    old: Query<(), With<ChatRoot>>, mut focus: ResMut<InputFocus>, mut nav: ResMut<Focus>, bubbles: Query<Entity, With<Bubble>>) {
    if *ov != Overlay::Chat || !old.is_empty() { return; }
    for b in &bubbles { commands.entity(b).try_despawn(); }
    commands.spawn((ChatRoot, theme::overlay_root())).with_children(|p| {
        let mut card = p.spawn(theme::card(37.));
        card.entry::<Node>().and_modify(|mut n| {
            n.height = rem(26);
            n.padding = UiRect::all(px(12));
            n.row_gap = px(9);
        });
        card.with_children(|p| {
            p.spawn((ChatPart::Heading, Node { align_items: AlignItems::Center, column_gap: px(10),
                flex_shrink: 0., padding: UiRect::left(px(6)), ..default() })).with_children(|p| {
                p.spawn(theme::icon(icons.get(Glyph::Phone), 1.5, theme::TEAL));
                p.spawn((ChatTitle, theme::heading(format!("{}  /  {}", s.era.other().title(), s.era.other().year()), 1.1, INK),
                    Node { flex_grow: 1., min_width: px(0), ..default() }));
                p.spawn((ChatBtn::Replies, theme::tool(icons.1.replies.clone(), "Quick replies")));
                p.spawn((ChatBtn::Close, theme::tool(icons.get(Glyph::Cross), "Close chat")));
            });
            p.spawn((ChatHistory, ChatPart::Messages, theme::Thumbed::default(), ScrollArea,
                Node { padding: UiRect::all(px(11)), row_gap: px(7), border_radius: BorderRadius::all(px(11)),
                    ..theme::card_body() }, BackgroundColor(theme::TEAL.with_alpha(0.08))));
            p.spawn((ChatPart::Replies, ScrollArea, theme::Thumbed::default(),
                Node { padding: UiRect::axes(px(5), px(4)), ..theme::card_body() })).with_children(|p| {
                p.spawn(theme::grid(2, 7.)).with_children(|p| {
                    for (i, (g, t)) in QUICK_CHAT.iter().enumerate() {
                        p.spawn((ChatBtn::Quick(i as u8), Btn::default(), theme::BtnSkin::default(),
                            BorderColor::DEFAULT, Node { padding: UiRect::axes(px(9), px(4)),
                                justify_content: JustifyContent::FlexStart, ..theme::btn_node() }))
                            .with_children(|p| {
                                p.spawn((Pickable::IGNORE, theme::icon(icons.get(*g), 1.25, CREAM)));
                                p.spawn((Pickable::IGNORE, theme::text(*t, 0.87, PAPER)));
                            });
                    }
                });
            });
            p.spawn((ChatPart::Composer, Node { column_gap: px(10), flex_shrink: 0., ..default() })).with_children(|p| {
                p.spawn((Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(12)), align_items: AlignItems::Center, overflow: Overflow::clip(), ..default() },
                    BackgroundColor(Color::WHITE), BorderColor::all(INK))).with_children(|p| {
                    let e = p.spawn((ChatInput, super::keyboard::Keys::Chat, Name::new("Message"), TextInput, EditableText {
                        max_characters: Some(120), allow_newlines: false, ..default() },
                        TextLayout::no_wrap(), TextFont { font_size: FontSize::Rem(0.95), ..default() }, TextColor(INK),
                        TextCursorStyle { color: INK, ..default() }, TabIndex(0), Node { width: percent(100),
                            padding: UiRect::axes(px(13), px(10)), ..default() })).id();
                    nav.0 = Some(e);
                    if !crate::platform::TOUCH { focus.set(e, FocusCause::Navigated); }
                    p.spawn((ChatPlaceholder, Pickable::IGNORE, theme::text("Write a message", 0.87, INK.with_alpha(0.72)),
                        TextLayout::no_wrap(), Node { position_type: PositionType::Absolute, left: px(14), ..default() }));
                });
                p.spawn((ChatBtn::Send, theme::button("Send"))).entry::<Btn>().and_modify(|mut b| b.on = true);
            });
        });
    });
}

// Switch panes in place so opening the chooser preserves the cursor and draft.
fn chat_layout(quick: Res<QuickOpen>, area: Res<super::safe_area::SafeArea>, session: Res<Session>,
    mut parts: Query<(&mut Node, Ref<ChatPart>)>, mut buttons: Query<(Entity, &ChatBtn, &mut Btn)>,
    mut title: Query<&mut Text, With<ChatTitle>>, mut nav: ResMut<Focus>, field: Query<Entity, With<ChatInput>>) {
    let mut changed = quick.is_changed();
    for (mut n, part) in &mut parts {
        changed |= part.is_added();
        if !changed && !area.is_changed() { continue; }
        let shown = match *part {
            ChatPart::Heading => !area.keyboard_open(),
            ChatPart::Messages | ChatPart::Composer => !quick.0,
            ChatPart::Replies => quick.0,
        };
        n.display = if shown { Display::Flex } else { Display::None };
    }
    if !changed { return; }
    for mut t in &mut title {
        t.0 = if quick.0 { "Quick replies".into() }
            else { format!("{}  /  {}", session.era.other().title(), session.era.other().year()) };
    }
    for (e, action, mut b) in &mut buttons {
        if matches!(action, ChatBtn::Replies) { b.on = quick.0; }
        if quick.0 && matches!(action, ChatBtn::Quick(0)) { nav.0 = Some(e); }
    }
    if !quick.0 && let Ok(e) = field.single() { nav.0 = Some(e); }
}

fn chat_input(keys: Res<ButtonInput<KeyCode>>, mut events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut focus: ResMut<InputFocus>, s: Res<Session>, mut f: Query<(Entity, &mut EditableText), With<ChatInput>>,
    mut hint: Query<&mut Visibility, With<ChatPlaceholder>>, mut buttons: Query<(&ChatBtn, &mut Btn)>, mut out: MessageWriter<Intent>) {
    let submit = super::return_pressed(&keys, &mut events);
    let Ok((e, mut f)) = f.single_mut() else { return };
    let value = f.value().to_string();
    for mut v in &mut hint { v.set_if_neq(if value.is_empty() { Visibility::Inherited } else { Visibility::Hidden }); }
    for (action, mut b) in &mut buttons {
        let disabled = value.trim().is_empty();
        if matches!(action, ChatBtn::Send) && b.disabled != disabled { b.disabled = disabled; }
    }
    if focus.get() == Some(e) && !f.is_composing() && submit {
        send(&mut f, s.era, &mut out);
        if crate::platform::TOUCH { focus.clear(); }
    }
}

fn chat_history(mut commands: Commands, log: Res<ChatLog>, s: Res<Session>,
    q: Query<Entity, With<ChatHistory>>, new: Query<(), Added<ChatHistory>>,
    quick: Res<QuickOpen>, area: Res<super::safe_area::SafeArea>) {
    if quick.0 || (new.is_empty() && !log.is_changed() && !quick.is_changed() && !area.is_changed()) { return; }
    for e in &q {
        commands.entity(e).insert(ScrollToLatest).despawn_children().with_children(|p| {
            if log.lines.is_empty() {
                p.spawn((theme::text("Send a message across the decades.", 0.84, theme::SOFT),
                    Node { align_self: AlignSelf::Center, margin: UiRect::vertical(Val::Auto), ..default() }));
            }
            for Line { from, text: message, by, name } in &log.lines {
                let me = s.mine(*from, *by);
                let mut corners = BorderRadius::all(px(15));
                if me { corners.bottom_right = CornerRadius::circular(px(3)); }
                else { corners.bottom_left = CornerRadius::circular(px(3)); }
                let ink = INK;
                let label = if me { "You" } else { name.as_deref().unwrap_or(from.title().trim_start_matches("The ")) };
                let accent = if me { hex(0x77420B) } else { hex(0x12556D) };
                p.spawn(Node {
                    width: percent(100), flex_shrink: 0.,
                    justify_content: if me { JustifyContent::FlexEnd } else { JustifyContent::FlexStart },
                    ..default()
                }).with_children(|p| {
                    p.spawn((Node { max_width: percent(83), min_width: px(0), padding: UiRect::axes(px(14), px(8)),
                        border_radius: corners, border: px(1.5).all(), ..default() }, BorderColor::all(INK),
                        BackgroundColor(if me { hex(0xFFE395) } else { theme::SKY })))
                        .with_child((theme::text(format!("{label}  "), 0.75, accent),
                            TextLayout::linebreak(LineBreak::WordOrCharacter),
                            children![(TextSpan::new(theme::clean(message)), TextFont { font_size: FontSize::Rem(0.9), ..default() }, TextColor(ink))]));
                });
            }
        });
    }
}

// Wait for actual text wrapping. A sentinel offset would keep the wheel
// pinned to the bottom when the player tries to read earlier messages.
fn scroll_to_latest(mut commands: Commands,
    mut q: Query<(Entity, &ComputedNode, &mut ScrollPosition), With<ScrollToLatest>>) {
    for (e, n, mut scroll) in &mut q {
        if n.size.y == 0. { continue; }
        scroll.0.y = ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.);
        commands.entity(e).remove::<ScrollToLatest>();
    }
}

// ---- upkeep ----

fn reset(mut ev: MessageReader<GameReset>, s: Res<Session>, mut log: ResMut<ChatLog>, mut seen: ResMut<Seen>, mut hint: ResMut<HintState>, mut fresh: ResMut<Fresh>) {
    if ev.read().count() == 0 { return; }
    log.lines.clear();
    *seen = Seen { journal: [s.game.journal[0].len(), s.game.journal[1].len()], chat: 0 };
    *hint = HintState::default();
    fresh.0 = None;
}

/// One shared tooltip: hovered element, else keyboard focus, else a just-received item.
fn tips(time: Res<Time>, c: Res<Controls>, mouse: Option<Res<ButtonInput<MouseButton>>>, focus: Res<Focus>, q: Query<(Entity, &Tip, Option<&Hovered>, &ComputedNode, &UiGlobalTransform, Option<&Slot>), Without<TipBox>>, mut bx: Query<(&mut Node, &mut Visibility, &ComputedNode, &ComputedUiRenderTargetInfo, &Children), With<TipBox>>, mut text: Query<&mut Text>, mut fresh: ResMut<Fresh>, ov: Res<Overlay>, mut st: Local<(Option<Entity>, f32, bool)>) {
    let Ok((mut n, mut vis, cn, target, kids)) = bx.single_mut() else { return };
    // Focus tooltips only for people who navigate without the mouse.
    if [Act::Up, Act::Down, Act::Left, Act::Right].iter().any(|a| c.just(*a)) { st.2 = true; }
    if mouse.is_some_and(|m| m.get_just_pressed().next().is_some()) { st.2 = false; }
    if let Some((_, t)) = &mut fresh.0 { *t -= time.delta_secs(); if *t <= 0.0 { fresh.0 = None; } }
    let hover = q.iter().find(|x| x.2.is_some_and(|h| h.0)).map(|x| (x.0, 0.25));
    let focused = focus.0.filter(|e| st.2 && q.contains(*e)).map(|e| (e, 0.0));
    let new = fresh.0.and_then(|(i, _)| q.iter().find(|x| x.5.is_some_and(|s| s.0 == i))).map(|x| (x.0, 0.5));
    let pick = if ov.open() { None } else { hover.or(focused).or(new) };
    let was = st.0;
    if was != pick.map(|p| p.0) { st.0 = pick.map(|p| p.0); st.1 = 0.0; }
    st.1 += time.delta_secs();
    let Some((e, delay)) = pick else { vis.set_if_neq(Visibility::Hidden); return };
    let Ok((_, tip, _, tn, tt, _)) = q.get(e) else { return };
    for (k, s) in kids.iter().zip([&tip.title, &tip.body]) { if let Ok(mut t) = text.get_mut(k) { if t.0 != **s { t.0 = s.clone(); st.1 = st.1.min(delay - 0.03); } } }
    let screen = target.logical_size();
    let (size, mine) = (tn.size() * tn.inverse_scale_factor(), cn.size() * cn.inverse_scale_factor());
    let at = tt.translation * tn.inverse_scale_factor();
    let x = (at.x - mine.x / 2.0).clamp(8.0, (screen.x - mine.x - 8.0).max(8.0));
    let y = if at.y > screen.y / 2.0 { at.y - size.y / 2.0 - mine.y - 8.0 } else { at.y + size.y / 2.0 + 8.0 };
    if n.left != px(x) || n.top != px(y) { n.left = px(x); n.top = px(y); }
    vis.set_if_neq(if st.1 >= delay && mine.x > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
}

/// Marks an icon that floats upwards during its life.
#[derive(Component)] struct Rising;
fn lives(mut commands: Commands, time: Res<Time>, set: Res<Settings>, mut q: Query<(Entity, &mut Life, &mut Fade, &mut UiTransform, Has<Rising>)>) {
    for (e, mut l, mut f, mut t, rising) in &mut q {
        l.age += time.delta_secs();
        if l.age >= l.secs { commands.entity(e).try_despawn(); continue; }
        let (a, b) = ((l.age / 0.3).clamp(0.0, 1.0), ((l.secs - l.age) / 0.5).clamp(0.0, 1.0));
        let v = a.min(b);
        if (f.0 - v).abs() > 0.001 { f.0 = v; }
        if set.reduce_motion { continue; }
        let k = (1.0 - a).powi(3);
        let y = if rising { -9.0 * (l.age / l.secs).powi(2) } else { l.slide.y * k };
        if a < 1.0 || rising { t.translation = Val2::new(Val::Rem(l.slide.x * k), Val::Rem(y)); } else if t.translation != Val2::ZERO { t.translation = Val2::ZERO; }
    }
}
fn pops(mut commands: Commands, time: Res<Time>, set: Res<Settings>, mut q: Query<(Entity, &mut Pop, &mut UiTransform)>) {
    for (e, mut p, mut t) in &mut q {
        p.0 += time.delta_secs() / 0.4;
        if p.0 >= 1.0 || set.reduce_motion { t.scale = Vec2::ONE; commands.entity(e).remove::<Pop>(); continue; }
        // Ease-out-back.
        let x = p.0 - 1.0;
        t.scale = Vec2::splat((1.0 + 2.7 * x * x * x + 1.7 * x * x).max(0.3));
    }
}
/// Multiply the alpha of every colour under a `Fade` by its value, remembering the originals.
fn fade(mut commands: Commands, q: Query<(Entity, &Fade), Changed<Fade>>, kids: Query<&Children>, mut c: Query<(Option<&mut BackgroundColor>, Option<&mut BorderColor>, Option<&mut TextColor>, Option<&mut ImageNode>, Option<&BaseAlpha>)>) {
    for (root, f) in &q {
        for e in std::iter::once(root).chain(kids.iter_descendants(root)) {
            let Ok((bg, border, text, image, base)) = c.get_mut(e) else { continue };
            let b = base.copied().unwrap_or_else(|| {
                let b = BaseAlpha { bg: bg.as_ref().map_or(0.0, |x| x.0.alpha()), border: border.as_ref().map_or(0.0, |x| x.top.alpha()), text: text.as_ref().map_or(0.0, |x| x.0.alpha()), image: image.as_ref().map_or(0.0, |x| x.color.alpha()) };
                commands.entity(e).try_insert(b);
                b
            });
            if let Some(mut x) = bg { x.0.set_alpha(b.bg * f.0); }
            if let Some(mut x) = border { let c = x.top.with_alpha(b.border * f.0); *x = BorderColor::all(c); }
            if let Some(mut x) = text { x.0.set_alpha(b.text * f.0); }
            if let Some(mut x) = image { x.color.set_alpha(b.image * f.0); }
        }
    }
}
