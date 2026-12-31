//! Main menu, pause menu and the save file. (Owner: menu agent.)
//! Pages rebuild from scratch whenever what they show changes; pressed buttons carry a `Do` that says what happens.
use super::{keyboard::Keys, focus::{Btn, Focus, FocusScope, Pressed}, settings_menu::{Flag, MUTED, key_name, toggle}, theme::{self, BRASS, INK, TEAL, text}};
use crate::{bridge::{camera::MainCam, input::{Act, Controls, key_for}}, core::*, face::GlyphIcons, net::{DEFAULT_PORT, NetCmd, NetStatus}, online::{Online, RoomCmd}, platform::TOUCH, settings::{self, Settings}, shot::Shot, sim::{CaseId, Chapter, Era, Game, Glyph, PlayMode, wire::{Lobby, parse_code}}};
use bevy::{input_focus::{FocusCause, InputFocus}, prelude::*, settings::{SaveSettingsDeferred, SaveSettingsSync},
    text::{EditableText, EditableTextFilter, TextCursorStyle, TextEdit}, ui_widgets::{ScrollArea, ScrollIntoView, TextInput}};
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

/// Play the opening cinematic for new games.
const INTRO: bool = true;

#[derive(Clone, Copy, Debug, PartialEq, Default)] enum Page { Name, #[default] Main, Cases, Brief(CaseId), Online, Join, Lobby }
impl Page {
    /// One step out. The case files open from the front page, and from a waiting room.
    fn back(self, room: bool) -> Self { match self {
        Page::Brief(_) => Page::Cases,
        Page::Cases if room => Page::Lobby,
        Page::Join | Page::Lobby => Page::Online,
        _ => Page::Main,
    } }
    /// Looking through the case files does not hang up on the people in the waiting room.
    fn keeps_line(self, room: bool) -> bool { self == Page::Name || room && matches!(self, Page::Cases | Page::Brief(_) | Page::Lobby) }
}
#[derive(Clone, Copy, Debug, PartialEq)] enum Field { Name, Seed, Address }
/// What a button does.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Do { Continue, Page(Page), Back, Open(Show), Mode(PlayMode), Pick(CaseId), Locked, Begin, OpenRoom, OpenDoors, Enter, Ready, Copy, Edit(Field), Join, Name, Cancel, Resume, Leave, Quit }
#[derive(Clone, Copy, Debug, PartialEq)] enum Show { Settings, Credits, Journal }

#[derive(Component)] struct MenuRoot;
#[derive(Component)] struct PauseRoot;
/// Keyboard focus scrolls itself into view inside this.
#[derive(Component)] struct Body;
/// The text input itself (the button around it is `Do::Edit`).
#[derive(Component, Clone, Copy)] struct Input(Field);
#[derive(Component)] struct Placeholder(Field);
mod alive;
mod cases;
mod home;
mod rooms;

#[derive(Resource, Default)]
struct Menu {
    page: Page,
    /// Era picked for the next game.
    era: Era1,
    seed: String,
    address: String,
    /// Draft of the name being typed.
    name: String,
    save: Option<Save>,
    /// Game waiting in the lobby, and whether it is a continued one.
    lobby: Option<(Game, bool)>,
    /// The lobby is a room on the server (join code), not a direct connection.
    room: bool,
    /// ... and somebody else's.
    joining: bool,
    /// Picked for the next game, or for the waiting room.
    case: CaseId,
    mode: PlayMode,
    /// A locked mode somebody is reading about.
    peek: Option<PlayMode>,
    /// The join code is on the clipboard.
    copied: bool,
    /// What the visible page was built from; rebuild when it differs.
    built: String,
    shown: Option<Page>,
    last: Option<Do>,
    /// A text field had the keyboard last frame.
    typing: bool,
}
/// `Era` has no default.
#[derive(Clone, Copy, Debug, PartialEq)] struct Era1(Era);
impl Default for Era1 { fn default() -> Self { Self(Era::Curator) } }
pub fn plugin(app: &mut App) {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    app.add_systems(Last, save_on_suspend);
    // For screenshots of the other pages.
    let page = if cfg!(debug_assertions) { match std::env::var("CUTAWAY_PAGE").as_deref() { Ok("local") | Ok("cases") => Page::Cases, Ok("solo") | Ok("brief") => Page::Brief(CaseId::Tuesday), Ok("locked") => Page::Brief(CaseId::Sleeper), Ok("online") | Ok("host") => Page::Online, Ok("join") => Page::Join, Ok("lobby") => Page::Lobby, Ok("name") => Page::Name, _ => Page::Main } } else { Page::Main };
    app.insert_resource(Menu { page, ..default() })
        .init_resource::<alive::Honks>().add_systems(Update, alive::live.after(Flow::React).run_if(in_state(AppState::Menu)))
        .add_systems(Startup, home::load).add_systems(PostStartup, ui_camera)
        .add_systems(OnEnter(AppState::Menu), (enter, home::landscape)).add_systems(OnExit(AppState::Menu), leave)
        .add_systems(Update, (fields, press, back_key, pause_key, hung_up, sync_lobby, menu_ui, pause_ui, profile, placeholders, follow_focus).chain().in_set(Flow::Net))
        .add_systems(Update, autosave.in_set(Flow::React))
        .add_systems(Last, save_on_exit);
}
/// Screenshots render to an image, which Bevy does not pick as the UI camera by itself.
fn ui_camera(mut commands: Commands, q: Query<Entity, (With<MainCam>, Without<IsDefaultUiCamera>)>) { for e in &q { commands.entity(e).insert(IsDefaultUiCamera); } }

// ---------------------------------------------------------------- behind the menu

fn enter(mut m: ResMut<Menu>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut s: ResMut<Session>, set: Res<Settings>, shot: Option<Res<Shot>>, mut first: Local<bool>) {
    stack.clear(&mut ov);
    s.mode = Mode::Solo;
    if *first { m.page = if settings::named(&set) { Page::Main } else { Page::Name }; }
    *first = true;
    if !settings::named(&set) { m.page = Page::Name; }
    if cfg!(debug_assertions) && std::env::var("CUTAWAY_PAGE").as_deref() == Ok("lobby") { m.page = Page::Lobby; m.room = std::env::var_os("CUTAWAY_LOBBY").is_some(); if m.room { m.seed = "12".into(); } }
    m.save = if shot.is_some() { None } else { load_save() };
    #[cfg(debug_assertions)]
    if shot.is_some() && std::env::var("CUTAWAY_PAGE").as_deref() == Ok("continue") {
        let mut game = Game::new(7);
        game.chapter = Chapter::Clocktower;
        m.save = Some(Save { version: SAVE_VERSION, era: Era::Curator, online: false, room: false, game });
    }
    (m.joining, m.copied, m.peek, m.case, m.mode) = (false, false, None, CaseId::default(), PlayMode::default());
    if let Some(sv) = &m.save { m.era = Era1(sv.era); }
    (m.address, m.name, m.lobby, m.last, m.typing) = (set.last_address.clone(), set.username.clone(), None, None, false);
    if !m.room { m.seed.clear(); }
    m.built.clear();
}
fn leave(mut commands: Commands, q: Query<Entity, With<MenuRoot>>, mut input: ResMut<InputFocus>) {
    for e in &q { commands.entity(e).despawn(); }
    input.clear();
}

// ---------------------------------------------------------------- pages

fn menu_ui(compact: Res<theme::Layout>, mut commands: Commands, state: Res<State<AppState>>, ov: Res<Overlay>, set: Res<Settings>, status: Res<NetStatus>, online: Res<Online>, home_art: Res<home::Art>, viewport: (Query<&Camera, With<MainCam>>, Res<UiScale>, Res<super::safe_area::SafeArea>), icons: Res<GlyphIcons>, q: Query<Entity, With<MenuRoot>>, mut m: ResMut<Menu>, mut focus: ResMut<Focus>) {
    if *state.get() != AppState::Menu || *ov != Overlay::None {
        for e in &q { commands.entity(e).despawn(); }
        if !m.built.is_empty() { m.built.clear(); }
        return;
    }
    if !settings::named(&set) && m.page != Page::Name { m.page = Page::Name; }
    let in_room = online.waiting_for_host();
    let waking = online.waking();
    let layout = *compact;
    let size = viewport.0.single().ok().and_then(Camera::logical_viewport_size).unwrap_or_default();
    // The window has no size at all in its first frame.
    let usable = (size - vec2(viewport.2.left + viewport.2.right, viewport.2.top + viewport.2.bottom)) / viewport.1.0;
    let usable = usable.max(vec2(260., 200.));
    let sized = matches!(m.page, Page::Main | Page::Cases | Page::Brief(_) | Page::Lobby).then(|| (usable.round(), set.text_scale, set.high_contrast));
    let key = format!("{sized:?} {:?} {:?} {:?} {:?} {layout:?} {waking} {in_room} {} {} {:?} {:?} {}", m.page, m.era, *status, online.lobby, set.username, set.relaxed, m.mode, m.peek, m.copied);
    if key == m.built { return; }
    for e in &q { commands.entity(e).despawn(); }
    let mut ui = Page_ { m: &m, set: &set, status: &status, room: online.lobby.as_ref(), icons: &icons, art: &home_art, layout, waking, in_room, first: None, primary: None, again: None };
    if m.page == Page::Main {
        home::show(&mut commands, &mut ui, &home_art, usable);
        let (first, again) = (ui.first, ui.again);
        focus.0 = again.or(first);
        (m.built, m.shown) = (key, Some(Page::Main));
        return;
    }
    // The case files and the waiting room take the whole width; short forms leave the goose in view beside them.
    let wide = matches!(m.page, Page::Cases | Page::Brief(_)) || m.page == Page::Lobby && m.room && online.lobby.is_some() && !matches!(*status, NetStatus::Failed(_));
    let width = if wide { 1020_f32.min(usable.x - 20.) } else { (match m.page { Page::Name => 24., _ => 32. }) * 20. * set.text_scale };
    let pad = if layout.short { 12. } else { 24. };
    let inner = vec2(width.min(usable.x - 20.) - 2. * pad - 14., usable.y.min(780.) - 20. - 2. * pad - 6.);
    commands.spawn((MenuRoot, FocusScope, super::safe_area::SafePad { extra: 10. }, Node {
        position_type: PositionType::Absolute, width: percent(100), height: percent(100),
        align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default()
    })).with_children(|p| {
        p.spawn(Node { width: px(width), max_width: percent(100), max_height: percent(100),
            margin: UiRect::right(percent(if layout.compact || wide { 0. } else { 23. })),
            flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(18),
            ..default() }).with_children(|p| {
            if !layout.short && !wide {
                p.spawn((Pickable::IGNORE, ImageNode::new(home_art.logo.clone()), Node {
                    width: px(360), max_width: percent(90), aspect_ratio: Some(1600. / 440.),
                    flex_shrink: 0., ..default()
                }));
            }
            let mut card = p.spawn((Body, theme::card(1.)));
            card.entry::<Node>().and_modify(move |mut n| {
                n.width = percent(100);
                n.overflow = Overflow::scroll_y();
                n.row_gap = px(if layout.short { 8 } else { 14 });
                n.padding = UiRect::axes(px(pad + 4.), px(pad));
            });
            // Slide in when the page changes, not when somebody presses Ready.
            if m.shown != Some(m.page) { card.insert(theme::PopIn::default()); }
            card.with_children(|p| match m.page {
                Page::Name => ui.name(p), Page::Main => unreachable!(), Page::Cases => ui.cases(p, inner), Page::Brief(c) => ui.brief(p, c.case(), inner),
                Page::Online => ui.online(p), Page::Join => ui.join(p), Page::Lobby => ui.lobby(p),
            });
        });
    });
    let page = m.page;
    let (first, again) = (ui.first, ui.again);
    m.shown = Some(page);
    focus.0 = again.or(first);
    m.built = key;
}

/// Everything a page needs while it is being built.
struct Page_<'a> { m: &'a Menu, set: &'a Settings, status: &'a NetStatus, room: Option<&'a Lobby>, icons: &'a GlyphIcons, art: &'a home::Art, layout: theme::Layout, waking: bool, in_room: bool, first: Option<Entity>, primary: Option<Entity>, again: Option<Entity> }
type P<'a, 'b> = &'a mut ChildSpawnerCommands<'b>;
impl Page_<'_> {
    fn button(&mut self, p: P, label: &str, act: Do) -> Entity {
        let primary = matches!(act, Do::Continue | Do::Name | Do::Join | Do::Begin | Do::Pick(_) | Do::Ready | Do::Enter);
        let mut b = p.spawn((theme::button(label), act));
        b.entry::<Node>().and_modify(|mut n| {
            n.width = percent(100);
            n.padding = UiRect::axes(px(6), px(6));
        });
        if primary { self.primary = Some(b.id()); b.entry::<Btn>().and_modify(|mut b| b.on = true); }
        let e = b.id();
        self.first.get_or_insert(e);
        if self.m.last == Some(act) { self.again = Some(e); }
        e
    }
    fn actions(&mut self, p: P, actions: &[(&str, Do)]) {
        p.spawn(theme::grid(if self.layout.tight { 1 } else { actions.len() as u16 }, 9.)).with_children(|p| {
            for &(label, act) in actions { self.button(p, label, act); }
        });
    }
    /// Title row with the way back.
    fn top(&mut self, p: P, title: &str, aside: &str) {
        p.spawn(Node { align_items: AlignItems::Center, column_gap: px(12), flex_shrink: 0., ..default() }).with_children(|p| {
            let mut b = p.spawn((Do::Back, theme::tool(self.icons.1.back.clone(), "Back")));
            b.entry::<Node>().and_modify(|mut n| { (n.min_width, n.min_height) = (px(46), px(46)); n.flex_shrink = 0.; });
            if self.m.last == Some(Do::Back) { self.again = Some(b.id()); }
            p.spawn((theme::heading(title, if self.layout.compact { 1.28 } else { 1.5 }, INK), Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), ..default() }));
            if !aside.is_empty() && !self.layout.narrow { p.spawn((text(aside, 0.82, theme::SOFT), TextLayout::no_wrap(), Node { flex_shrink: 0., ..default() })); }
        });
    }
    /// Something to read out over the phone.
    fn big(&self, p: P, what: String) {
        p.spawn((Node { justify_content: JustifyContent::Center, padding: UiRect::axes(rem(0.5), rem(0.6)), border: px(2).all(), border_radius: BorderRadius::all(rem(0.5)), flex_shrink: 0.0, ..default() }, BorderColor::all(INK), BackgroundColor(theme::SKY))).with_children(|p| { p.spawn(text(what, if self.layout.compact { 1.12 } else { 1.35 }, INK)); });
    }
    fn heading(&self, p: P, title: &str, hint: String) {
        p.spawn((theme::heading(title, 1.42, INK), Node { flex_shrink: 0.0, ..default() }));
        if !hint.is_empty() { self.note(p, hint, MUTED); }
    }
    fn note(&self, p: P, s: impl Into<String>, color: Color) { p.spawn((text(s, 0.75, color), Node { flex_shrink: 0.0, ..default() })); }
    /// Bordered message, with a symbol so that it does not depend on colour.
    fn banner(&self, p: P, g: Glyph, s: impl Into<String>) {
        p.spawn((Node { column_gap: rem(0.5), align_items: AlignItems::Center, padding: UiRect::all(rem(0.5)), border: UiRect::left(px(4)), flex_shrink: 0.0, ..default() }, BorderColor::all(BRASS), BackgroundColor(BRASS.with_alpha(0.32)))).with_children(|p| {
            p.spawn(theme::icon(self.icons.get(g), 1.3, TEAL)).entry::<Node>().and_modify(|mut n| n.flex_shrink = 0.0);
            p.spawn((text(s, 0.8, INK), Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: px(0), ..default() }));
        });
    }
    fn field(&mut self, p: P, label: &str, f: Field, value: &str, placeholder: &str) {
        if !label.is_empty() { self.note(p, label, INK); }
        let mut b = p.spawn((Do::Edit(f), Btn::default(), Node { width: percent(100), height: rem(2.4), overflow: Overflow::clip(), flex_shrink: 0.0, align_items: AlignItems::Center, padding: UiRect::horizontal(rem(0.7)), border: px(2).all(), border_radius: BorderRadius::all(rem(0.5)), ..default() }, BorderColor::all(INK), BackgroundColor(Color::WHITE)));
        b.with_children(|p| {
            p.spawn((Input(f), match f { Field::Name => Keys::Name, Field::Seed => Keys::Seed, Field::Address => Keys::Code }, Name::new(match f { Field::Name => "Your name", Field::Seed => "Puzzle seed", Field::Address => "Join code or address" }), TextInput, EditableText { allow_newlines: false, max_characters: Some(if f == Field::Name { 20 } else { 48 }), ..EditableText::new(value) }, EditableTextFilter::new(move |c| match f { Field::Name => !c.is_control(), Field::Seed => c.is_ascii_alphanumeric() || c == ' ' || c == '-', Field::Address => c.is_ascii_alphanumeric() || " .:-_[]".contains(c) }),
                TextLayout::no_wrap(), TextFont { font_size: FontSize::Rem(0.95), ..default() }, TextColor(INK), TextCursorStyle { color: INK, selection_color: theme::SKY, ..default() }, Node { width: percent(100), ..default() }));
            p.spawn((Placeholder(f), text(placeholder, 0.95, MUTED), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: rem(0.9), ..default() }));
        });
        if f != Field::Seed { self.first.get_or_insert(b.id()); }
        if self.m.last == Some(Do::Edit(f)) { self.again = Some(b.id()); }
    }
    fn relaxed(&self, p: P) {
        p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: rem(0.6), flex_shrink: 0.0, ..default() }).with_children(|p| {
            p.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }).with_children(|p| { p.spawn(text("Relaxed mode", 0.9, INK)); p.spawn(text("No time pressure in any puzzle.", 0.7, MUTED)); });
            toggle(p, Flag::Relaxed, self.set, false);
        });
    }
    fn replaces_save(&self, p: P) { if let Some(s) = &self.m.save { self.banner(p, Glyph::Book, format!("This replaces your saved game ({}).", chapter_name(s.game.chapter))); } }

    fn name(&mut self, p: P) {
        let editing = !self.set.username.trim().is_empty();
        p.spawn((Roomy, Node { column_gap: px(12), align_items: AlignItems::Center, flex_shrink: 0., ..default() }))
            .with_children(|p| {
                p.spawn(theme::icon(self.icons.1.profile.clone(), 1.6, TEAL));
                p.spawn(theme::heading(if editing { "Your profile" } else { "Welcome to Cutaway" }, 1.28, INK));
            });
        p.spawn((Roomy, text("Choose the name your colleagues see.", 0.81, theme::SOFT)));
        self.field(p, "", Field::Name, &self.m.name, "Your name");
        p.spawn((Roomy, NameGuide, text("", 0.76, TEAL)));
        if editing {
            self.actions(p, &[("Cancel", Do::Page(Page::Main)), ("Save name", Do::Name)]);
        } else { self.button(p, "Continue", Do::Name); }
    }
}
fn form_column() -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(7), min_width: px(0), justify_content: JustifyContent::Center, ..default() }
}
fn chapter_name(c: Chapter) -> &'static str { match c { Chapter::Study => "Chapter 1: The Study", Chapter::Clocktower => "Chapter 2: The Clocktower", Chapter::Observatory => "Chapter 3: The Observatory", Chapter::Victory => "The End" } }
fn lobby_wait_hint(room: bool, waking: bool) -> String {
    if !room { "One moment.".into() }
    else if waking { "Waking the server. If nobody has played for a while, this can take a minute.".into() }
    else { "Connecting to the server. One moment.".into() }
}
fn join_wait_hint(address: &str, code: bool, in_room: bool, waking: bool) -> String {
    if in_room { "Your host is still in the lobby. The game starts as soon as they enter.".into() }
    else if code && waking { format!("Connecting to {address}. The server may be waking up; if nobody has played for a while, this can take a minute.") }
    else { format!("Connecting to {address}. One moment.") }
}

fn pause_ui(compact: Res<theme::Layout>, mut commands: Commands, ov: Res<Overlay>, state: Res<State<AppState>>, s: Res<Session>, status: Res<NetStatus>, q: Query<Entity, With<PauseRoot>>, mut focus: ResMut<Focus>, mut built: Local<String>) {
    let open = *ov == Overlay::Pause && *state.get() != AppState::Menu;
    let key = if open { format!("{:?} {} {:?} {}", s.mode, s.partner, *status, compact.narrow) } else { String::new() };
    if key == *built { return; }
    for e in &q { commands.entity(e).despawn(); }
    *built = key;
    if !open { return; }
    let mut first = None;
    commands.spawn((theme::overlay_root(), PauseRoot)).with_children(|p| {
        p.spawn(theme::card(30.)).with_children(|p| {
            p.spawn((theme::heading("Paused", 1.5, INK), Node { flex_shrink: 0.0, ..default() }));
        let line = match (s.mode, s.partner) {
            (Mode::Solo, _) => format!("{}. Both eras are waiting for you.", chapter_name(s.game.chapter)),
            (_, true) => "The manor does not stop: your colleague is still at work.".into(),
            (Mode::Host, false) => match &*status { NetStatus::Hosting { port, lan_ip } => format!("Waiting for your colleague. They can join at {lan_ip}:{port}"), NetStatus::Failed(w) => w.clone(), _ => "Your colleague is not connected.".into() },
            (Mode::Join, false) if matches!(*status, NetStatus::Room { .. }) => if let NetStatus::Room { code } = &*status { format!("Waiting for your colleague. They can join with the code {code}") } else { String::new() },
            (Mode::Join, false) => "The line to your host is quiet.".into(),
        };
        p.spawn((text(line, 0.8, INK), Node { flex_shrink: 0.0, ..default() }));
        p.spawn((Body, ScrollArea, theme::Thumbed::default(), Node {
            padding: UiRect::all(px(6)), ..theme::card_body_fit()
        })).with_children(|p| {
            let guest = s.mode == Mode::Join && !s.owner;
            let mut resume = p.spawn((theme::button("Resume"), Do::Resume));
            resume.entry::<Btn>().and_modify(|mut b| b.on = true);
            first = Some(resume.id());
            p.spawn(theme::grid(2, 10.)).with_children(|p| {
                p.spawn((theme::button("Journal"), Do::Open(Show::Journal)));
                p.spawn((theme::button("Settings"), Do::Open(Show::Settings)));
                let leave = if guest { "Leave game" } else { "Save & go to menu" };
                let mut b = p.spawn((theme::button(leave), Do::Leave));
                if TOUCH { b.entry::<Node>().and_modify(|mut n| n.grid_column = GridPlacement::span(2)); }
                else { p.spawn((theme::button(if guest { "Quit" } else { "Save and quit" }), Do::Quit)); }
            });
        });
    }); });
    focus.0 = first;
}

// ---------------------------------------------------------------- input

fn press(mut ev: MessageReader<Pressed>, q: Query<&Do>, inputs: Query<(Entity, &Input)>, mut texts: Query<&mut EditableText>, mut m: ResMut<Menu>, mut set: ResMut<Settings>, (s, online): (Res<Session>, Res<Online>), state: Res<State<AppState>>, mut start: MessageWriter<StartGame>, (mut net, mut room, status, mut clipboard): (MessageWriter<NetCmd>, MessageWriter<RoomCmd>, Res<NetStatus>, Option<ResMut<bevy::clipboard::Clipboard>>), mut next: ResMut<NextState<AppState>>, (mut ov, mut stack): (ResMut<Overlay>, ResMut<OverlayStack>), mut input: ResMut<InputFocus>, mut exit: MessageWriter<AppExit>, mut commands: Commands, shot: Option<Res<Shot>>) {
    let ready_now = online.lobby.as_ref().and_then(|l| l.ready.get(l.you as usize).copied());
    for e in ev.read() {
        let Ok(&d) = q.get(e.0) else { continue };
        if m.last != Some(d) { m.last = Some(d); }
        // The game follows the player's settings from its first moment.
        let rules = |mut g: Game| { g.relaxed = set.relaxed; g.sync_secs = set.sync_secs.clamp(6, 12); g };
        match d {
            Do::Continue => if let Some(sv) = m.save.clone() {
                m.era = Era1(sv.era);
                if sv.room { m.page = Page::Lobby; m.room = true; m.lobby = Some((sv.game.clone(), true)); m.seed = sv.game.seed.to_string(); room.write(RoomCmd::Create { game: Box::new(rules(sv.game)), era: Some(sv.era) }); }
                else if sv.online { m.room = false; m.lobby = Some((sv.game, true)); m.page = Page::Lobby; net.write(NetCmd::Host { port: DEFAULT_PORT, host_era: sv.era }); }
                else { start.write(StartGame { game: rules(sv.game), mode: Mode::Solo, era: sv.era, skip_intro: true }); }
            },
            // Moving on also clears an old connection error.
            Do::Page(to) => {
                if to == Page::Name { m.name = set.username.clone(); }
                input.clear();
                if to != m.page { m.peek = None; }
                m.page = to;
                if !to.keeps_line(m.room) { net.write(NetCmd::Disconnect); (m.room, m.joining) = (false, false); }
                if to == Page::Join { m.address = parse_code(&set.last_address).filter(|_| matches!(*status, NetStatus::Failed(_))).unwrap_or_default(); }
            }
            Do::Back => step_back(&mut m, &mut net, &mut input),
            Do::Mode(id) => { if id.info().open { m.mode = id; } m.peek = (m.mode != id).then_some(id); }
            Do::Pick(id) => if id.case().open { m.case = id; m.page = Page::Lobby; },
            Do::Locked => {}
            Do::Copy => if let (Some(l), Some(c)) = (&online.lobby, clipboard.as_mut()) { m.copied = c.set_text(l.code.as_str()).inspect_err(|e| warn!("Could not copy the code: {e:?}")).is_ok(); },
            Do::Open(x) => stack.push(&mut ov, match x { Show::Settings => Overlay::Settings, Show::Credits => Overlay::Credits, Show::Journal => Overlay::Journal }),
            Do::Begin => { start.write(StartGame { game: rules(Game { mode: m.mode, ..Game::new(seed_from(&m.seed)) }), mode: Mode::Solo, era: Era::Curator, skip_intro: !INTRO }); }
            Do::Name => {
                if commit_name(&mut m, &mut set, &mut commands) { input.clear(); }
            }
            Do::OpenRoom => {
                let game = rules(Game::new(seed_from(&m.seed)));
                m.seed = game.seed.to_string();
                m.lobby = Some((game.clone(), false));
                (m.page, m.room, m.joining, m.copied) = (Page::Lobby, true, false, false);
                room.write(RoomCmd::Create { game: Box::new(game), era: None });
            }
            Do::OpenDoors => {
                (m.room, m.joining) = (false, false);
                if m.lobby.is_none() { m.lobby = Some((Game::new(seed_from(&m.seed)), false)); }
                m.page = Page::Lobby;
                net.write(NetCmd::Host { port: DEFAULT_PORT, host_era: m.era.0 });
            }
            // The server answers with the game itself, which starts it.
            Do::Enter if m.room => { m.lobby = None; room.write(RoomCmd::Begin); }
            Do::Enter => if let Some((g, live)) = m.lobby.take() { start.write(StartGame { game: rules(g), mode: Mode::Host, era: m.era.0, skip_intro: live || !INTRO }); },
            Do::Edit(f) => if !m.typing && let Some((e, _)) = inputs.iter().find(|(_, i)| i.0 == f) {
                input.set(e, FocusCause::Navigated);
                if let Ok(mut t) = texts.get_mut(e) { t.queue_edit(TextEdit::SelectAll); }
            },
            Do::Join => join(&mut m, &mut set, &mut net, &mut room, &mut commands),
            Do::Ready => if let Some(ready) = ready_now { room.write(RoomCmd::Ready(!ready)); },
            Do::Cancel => step_back(&mut m, &mut net, &mut input),
            Do::Resume => stack.pop(&mut ov),
            Do::Leave => {
                if shot.is_none() { save_session(&s); }
                if s.mode != Mode::Solo { net.write(NetCmd::Disconnect); }
                stack.clear(&mut ov);
                next.set(AppState::Menu);
            }
            // `save_on_exit` writes the save.
            Do::Quit => { if s.mode != Mode::Solo && *state.get() != AppState::Menu { net.write(NetCmd::Disconnect); } exit.write(AppExit::Success); }
        }
    }
}
/// Out of a page. Leaving the waiting room, or anything before it, hangs up.
fn step_back(m: &mut Menu, net: &mut MessageWriter<NetCmd>, input: &mut InputFocus) {
    let to = if m.page == Page::Lobby && m.joining { Page::Join } else { m.page.back(m.room) };
    input.clear();
    if !to.keeps_line(m.room) { net.write(NetCmd::Disconnect); (m.lobby, m.room, m.joining) = (None, false, false); }
    m.page = to;
    m.peek = None;
}
/// The call ended while setting up a game: a guest goes back to the code they typed, a host to the lobby, where they can try again.
fn hung_up(status: Res<NetStatus>, state: Res<State<AppState>>, mut m: ResMut<Menu>) {
    if *state.get() != AppState::Menu || !status.is_changed() || !matches!(*status, NetStatus::Failed(_)) || !matches!(m.page, Page::Lobby | Page::Cases | Page::Brief(_)) { return; }
    if m.joining { (m.page, m.room, m.joining, m.address) = (Page::Join, false, false, m.address.clone()); } else if m.room { m.page = Page::Lobby; }
}
fn join(m: &mut Menu, set: &mut Settings, net: &mut MessageWriter<NetCmd>, room: &mut MessageWriter<RoomCmd>, commands: &mut Commands) {
    let a = m.address.trim().to_string();
    if a.is_empty() { return; }
    if set.last_address != a { set.last_address = a.clone(); commands.queue(SaveSettingsDeferred::default()); }
    let code = parse_code(&a);
    (m.page, m.room, m.joining, m.copied) = (Page::Lobby, code.is_some(), true, false);
    match code { Some(code) => { room.write(RoomCmd::Join { code }); } None => { net.write(NetCmd::Join { address: a }); } }
}
/// Host seed and relaxed mode follow the waiting room until the game starts.
fn sync_lobby(m: Res<Menu>, set: Res<Settings>, online: Res<Online>, mut room: MessageWriter<RoomCmd>, mut last: Local<Option<(u64, bool, CaseId, PlayMode)>>) {
    let Some(lobby) = online.lobby.as_ref().filter(|l| l.host && !l.continued) else { *last = None; return };
    if m.page != Page::Lobby { return; }
    let want = (if m.seed.trim().is_empty() { lobby.seed } else { seed_from(&m.seed) }, set.relaxed, m.case, m.mode);
    if (lobby.seed, lobby.relaxed, lobby.case, lobby.mode) == want { *last = Some(want); return; }
    if *last == Some(want) { return; }
    *last = Some(want);
    room.write(RoomCmd::Setup { seed: want.0, relaxed: want.1, case: want.2, mode: want.3 });
}
#[derive(Component)] struct NameGuide;
/// Extra words that make way for the on-screen keyboard.
#[derive(Component)] struct Roomy;
fn profile(m: Res<Menu>, area: Res<super::safe_area::SafeArea>, mut details: Query<&mut Node, With<Roomy>>, mut guide: Query<&mut Text, With<NameGuide>>,
    mut buttons: Query<(&Do, &mut Btn)>, fields: Query<(Entity, &Input), Added<Input>>,
    mut input: ResMut<InputFocus>) {
    // These pages are for typing: be ready for it.
    for (e, i) in &fields {
        if i.0 == Field::Address || i.0 == Field::Name && !TOUCH { input.set(e, FocusCause::Navigated); }
    }
    for mut n in &mut details {
        let display = if area.keyboard_open() { Display::None } else { Display::Flex };
        if n.display != display { n.display = display; }
    }
    let Ok(mut text) = guide.single_mut() else { return };
    let empty = m.name.trim().is_empty();
    let label = if empty && !m.name.is_empty() { "Enter a name with more than spaces.".into() }
        else { format!("{} / 20 characters", m.name.chars().count()) };
    if text.0 != label { text.0 = label; }
    for (d, mut b) in &mut buttons {
        if *d == Do::Name && b.disabled != empty { b.disabled = empty; }
    }
}

fn commit_name(m: &mut Menu, set: &mut Settings, commands: &mut Commands) -> bool {
    let name = m.name.trim();
    if name.is_empty() || name.chars().count() > 20 || name.chars().any(char::is_control) { return false; }
    if name != set.username {
        set.username = name.to_owned();
        commands.queue(SaveSettingsSync::Always);
    }
    m.page = Page::Main;
    true
}

/// Text fields: Enter (or a click) starts typing, Enter again finishes, arrows and Tab leave.
fn fields(mut events: MessageReader<bevy::input::keyboard::KeyboardInput>, keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<InputFocus>, q: Query<(Entity, &Input, &EditableText, &ChildOf)>, mut m: ResMut<Menu>, mut focus: ResMut<Focus>, mut set: ResMut<Settings>, mut net: MessageWriter<NetCmd>, mut room: MessageWriter<RoomCmd>, mut commands: Commands) {
    let submit = super::return_pressed(&keys, &mut events);
    for (_, i, t, _) in &q {
        let v = t.value().to_string();
        if i.0 == Field::Seed && m.seed != v { m.seed = v; } else if i.0 == Field::Address && m.address != v { m.address = v; } else if i.0 == Field::Name && m.name != v { m.name = v; }
    }
    let Some((_, i, field, wrap)) = input.get().and_then(|e| q.get(e).ok()) else { return };
    focus.0 = Some(wrap.parent());
    if !m.typing { return; } // the key press that opened the field
    let hit = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k));
    let done = !field.is_composing() && submit;
    if done && i.0 == Field::Address { join(&mut m, set.bypass_change_detection(), &mut net, &mut room, &mut commands); set.set_changed(); }
    if done && i.0 == Field::Name && !commit_name(&mut m, &mut set, &mut commands) { return; }
    if done || hit(&[KeyCode::Escape, KeyCode::Tab, KeyCode::ArrowUp, KeyCode::ArrowDown]) { input.clear(); }
}
/// Back steps out of a page. Escape inside a text field only leaves the field.
fn back_key(mut c: ResMut<Controls>, state: Res<State<AppState>>, ov: Res<Overlay>, mut input: ResMut<InputFocus>, q: Query<(), With<Input>>, mut m: ResMut<Menu>, mut net: MessageWriter<NetCmd>, mut prev: Local<bool>) {
    let was_typing = m.typing;
    let typing = input.get().is_some_and(|e| q.contains(e));
    if was_typing != typing { m.typing = typing; }
    // `prev`: the menu itself was in front last frame, so this press did not just close Settings or Credits.
    let front = *state.get() == AppState::Menu && *ov == Overlay::None;
    if front && *prev && !typing && !was_typing && m.page != Page::Main && c.just(Act::Back) {
        c.just.remove(&Act::Back);
        step_back(&mut m, &mut net, &mut input);
    }
    *prev = front;
}
/// Pause opens and closes the pause menu, but only when nobody else reacted to the same key press.
fn pause_key(mut c: ResMut<Controls>, state: Res<State<AppState>>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut prev: Local<Overlay>) {
    if *state.get() == AppState::Playing && *prev == *ov && (c.just(Act::Pause) || c.just(Act::Back)) {
        match *ov {
            Overlay::None => { stack.push(&mut ov, Overlay::Pause); c.just.remove(&Act::Pause); c.just.remove(&Act::Back); }
            Overlay::Pause => { stack.pop(&mut ov); c.just.remove(&Act::Pause); c.just.remove(&Act::Back); }
            _ => {}
        }
    }
    if *prev != *ov { *prev = ov.clone(); }
}
fn placeholders(m: Res<Menu>, mut q: Query<(&Placeholder, &mut Visibility)>) {
    for (p, mut v) in &mut q { let empty = match p.0 { Field::Seed => m.seed.is_empty(), Field::Address => m.address.is_empty(), Field::Name => m.name.is_empty() }; v.set_if_neq(if empty { Visibility::Inherited } else { Visibility::Hidden }); }
}
fn follow_focus(focus: Res<Focus>, parents: Query<&ChildOf>, bodies: Query<(), With<Body>>, mut last: Local<Option<Entity>>, mut commands: Commands) {
    if *last == focus.0 { return; }
    *last = focus.0;
    if let Some(e) = focus.0 && parents.iter_ancestors(e).any(|a| bodies.contains(a)) { commands.trigger(ScrollIntoView { entity: e }); }
}

/// Numbers are used as they are, words are hashed, nothing means a surprise.
fn seed_from(s: &str) -> u64 {
    let s = s.trim();
    if s.is_empty() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64);
        return (n ^ (n >> 21)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40;
    }
    s.parse().unwrap_or_else(|_| s.to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))
}

// ---------------------------------------------------------------- saves

const SAVE_VERSION: u32 = 1;
const AUTOSAVE_SECS: f32 = 20.0;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Save { version: u32, pub era: Era, /// hosted game: Continue opens the lobby again
    pub online: bool, /// ... with a join code from the server
    #[serde(default)] pub room: bool, pub game: Game }

#[cfg(target_arch = "wasm32")]
const WEB_SAVE: &str = "cutaway.save";
fn load_save() -> Option<Save> {
    #[cfg(target_arch = "wasm32")]
    { return load_web(); }
    #[cfg(not(target_arch = "wasm32"))]
    data_dir().and_then(|d| load(&d))
}
fn write_save(save: &Save) {
    #[cfg(target_arch = "wasm32")]
    { if let Err(e) = store_web(save) { warn!("Could not save the game: {e}"); } }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(Err(e)) = data_dir().map(|d| store(&d, save)) { warn!("Could not save the game: {e}"); }
}
fn clear_save() {
    #[cfg(target_arch = "wasm32")]
    { let _ = web_storage().and_then(|s| s.remove_item(WEB_SAVE).ok()); }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(d) = data_dir() { let _ = std::fs::remove_file(save_path(&d)); }
}
#[cfg(target_arch = "wasm32")]
fn web_storage() -> Option<web_sys::Storage> { web_sys::window()?.local_storage().ok()? }
#[cfg(target_arch = "wasm32")]
fn load_web() -> Option<Save> {
    let raw = web_storage()?.get_item(WEB_SAVE).ok()??;
    match serde_json::from_str::<Save>(&raw) {
        Ok(s) if s.version == SAVE_VERSION => (s.game.chapter != Chapter::Victory).then_some(s),
        _ => { let _ = web_storage().and_then(|s| s.remove_item(WEB_SAVE).ok()); None }
    }
}
#[cfg(target_arch = "wasm32")]
fn store_web(save: &Save) -> Result<(), String> {
    let raw = serde_json::to_string(save).map_err(|e| e.to_string())?;
    web_storage().ok_or_else(|| "no local storage".to_string())?.set_item(WEB_SAVE, &raw).map_err(|_| "local storage refused the save".to_string())
}
/// Per-user folder for save files; None when the environment does not say.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    if let Some(app) = bevy::android::ANDROID_APP.get() {
        return app.internal_data_path();
    }
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(any(target_os = "macos", target_os = "ios")) { Some(var("HOME")?.join("Library/Application Support/Cutaway")) }
    else if cfg!(target_os = "windows") { Some(var("APPDATA")?.join("Cutaway")) }
    else { Some(var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("cutaway")) }
}
#[cfg(not(target_arch = "wasm32"))]
fn save_path(dir: &Path) -> PathBuf { dir.join("save.json") }
/// Written next to the old file, then renamed over it: a crash never leaves half a save.
#[cfg(not(target_arch = "wasm32"))]
fn store(dir: &Path, save: &Save) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("save.json.new");
    { use std::io::Write; let mut f = std::fs::File::create(&tmp)?; f.write_all(&serde_json::to_vec(save)?)?; f.sync_all()?; }
    std::fs::rename(&tmp, save_path(dir))
}
/// Unreadable or outdated saves are set aside as `save.json.bad` instead of being overwritten.
#[cfg(not(target_arch = "wasm32"))]
fn load(dir: &Path) -> Option<Save> {
    let path = save_path(dir);
    let bytes = std::fs::read(&path).ok()?;
    match serde_json::from_slice::<Save>(&bytes) {
        Ok(s) if s.version == SAVE_VERSION => (s.game.chapter != Chapter::Victory).then_some(s),
        other => {
            warn!("Cannot use the save file ({}); keeping it as save.json.bad", other.map_or_else(|e| e.to_string(), |s| format!("version {}", s.version)));
            let _ = std::fs::rename(&path, dir.join("save.json.bad"));
            None
        }
    }
}
#[cfg(any(target_os = "ios", target_os = "android"))]
fn save_on_suspend(mut events: MessageReader<bevy::window::AppLifecycle>, state: Res<State<AppState>>, s: Res<Session>) {
    if events.read().any(|e| matches!(e, bevy::window::AppLifecycle::WillSuspend)) && *state.get() == AppState::Playing {
        save_session(&s);
    }
}
fn save_session(s: &Session) {
    if crate::settings::headless() { return; }
    if s.mode == Mode::Join && !s.owner || s.game.chapter == Chapter::Victory { return; }
    let save = Save { version: SAVE_VERSION, era: s.era, online: s.mode != Mode::Solo, room: s.owner, game: s.game.clone() };
    write_save(&save);
}
fn autosave(time: Res<Time<Real>>, s: Res<Session>, state: Res<State<AppState>>, shot: Option<Res<Shot>>, mut timer: Local<f32>, mut chapter: Local<Option<Chapter>>) {
    if shot.is_some() || crate::settings::headless() || s.mode == Mode::Join && !s.owner || !matches!(state.get(), AppState::Playing | AppState::Victory) { (*timer, *chapter) = (0.0, None); return; }
    *timer += time.delta_secs();
    if *chapter == Some(s.game.chapter) && *timer < AUTOSAVE_SECS { return; }
    let changed = *chapter != Some(s.game.chapter);
    (*timer, *chapter) = (0.0, Some(s.game.chapter));
    // The story is over: nothing left to continue.
    if s.game.chapter == Chapter::Victory { if changed { clear_save(); } } else { save_session(&s); }
}
fn save_on_exit(mut exit: MessageReader<AppExit>, s: Res<Session>, state: Res<State<AppState>>, shot: Option<Res<Shot>>) { if exit.read().next().is_some() && shot.is_none() && *state.get() == AppState::Playing { save_session(&s); } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Stamped;
    fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("cutaway-test-{}-{name}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }
    #[test]
    fn save_round_trip() {
        let d = temp("round");
        assert!(load(&d).is_none(), "no folder yet");
        let mut game = Game::new(42);
        for i in 0..25 { let Some((era, action)) = game.solve() else { break }; game.apply(&Stamped { t: 1 + i * 300, era, action }); }
        let save = Save { version: SAVE_VERSION, era: Era::Archivist, online: true, room: false, game };
        store(&d, &save).unwrap();
        store(&d, &save).unwrap(); // overwriting works too
        assert_eq!(load(&d), Some(save));
        assert!(!d.join("save.json.new").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn broken_saves_are_set_aside() {
        let d = temp("bad");
        std::fs::create_dir_all(&d).unwrap();
        let old = serde_json::to_string(&Save { version: 0, era: Era::Curator, online: false, room: false, game: Game::new(1) }).unwrap();
        for bad in ["", "{", "null", "{\"version\":1}", "\u{0}\u{1}", old.as_str(), &old[..old.len() / 2]] {
            std::fs::write(save_path(&d), bad).unwrap();
            assert!(load(&d).is_none());
            assert!(!save_path(&d).exists());
            assert_eq!(std::fs::read(d.join("save.json.bad")).unwrap(), bad.as_bytes());
        }
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn finished_games_are_not_continued() {
        let d = temp("done");
        let mut game = Game::new(3);
        game.chapter = Chapter::Victory;
        store(&d, &Save { version: SAVE_VERSION, era: Era::Curator, online: false, room: false, game }).unwrap();
        assert!(load(&d).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn pages_step_back() {
        for p in [Page::Name, Page::Main, Page::Online, Page::Join, Page::Lobby, Page::Cases, Page::Brief(CaseId::Sleeper)] {
            let mut at = p;
            for _ in 0..4 { at = at.back(false); }
            assert_eq!(at, Page::Main, "{p:?}");
        }
        assert_eq!(Page::Brief(CaseId::Tuesday).back(true).back(true), Page::Lobby);
        assert!(Page::Cases.keeps_line(true) && !Page::Cases.keeps_line(false) && !Page::Online.keeps_line(true));
    }
    #[test]
    fn seeds() { assert_eq!(seed_from(" 123 "), 123); assert_eq!(seed_from("Goose"), seed_from("goose")); assert_ne!(seed_from("goose"), seed_from("pigeon")); }
    #[test]
    fn connecting_copy_stays_quiet_until_the_server_is_slow() {
        assert_eq!(lobby_wait_hint(true, false), "Connecting to the server. One moment.");
        assert!(lobby_wait_hint(true, true).contains("Waking the server"));
        assert_eq!(lobby_wait_hint(false, true), "One moment.");
        assert_eq!(join_wait_hint("GOOSE-VALVE-427", true, false, false), "Connecting to GOOSE-VALVE-427. One moment.");
        assert!(join_wait_hint("GOOSE-VALVE-427", true, false, true).contains("waking up"));
        assert_eq!(join_wait_hint("192.168.0.4:5924", false, false, true), "Connecting to 192.168.0.4:5924. One moment.");
        assert!(join_wait_hint("GOOSE-VALVE-427", true, true, true).contains("host is still in the lobby"));
    }
}
