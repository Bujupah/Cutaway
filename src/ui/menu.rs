//! Main menu, pause menu and the save file. (Owner: menu agent.)
//! Pages rebuild from scratch whenever what they show changes; pressed buttons carry a `Do` that says what happens.
use super::{focus::{Btn, Focus, FocusScope, Pressed}, settings_menu::{Flag, MUTED, key_name, toggle}, theme::{self, BRASS, INK, PAPER, TEAL, text}};
use crate::{bridge::{camera::{CamRig, MainCam}, input::{Act, Controls, key_for}}, core::*, face::GlyphIcons, kit::RoomRoot, net::{DEFAULT_PORT, NetCmd, NetStatus}, online::{Online, RoomCmd}, platform::TOUCH, rooms::{ShowBoth, room_origin}, settings::{self, Settings}, shot::Shot, sim::{Chapter, Era, Game, Glyph, wire::{Lobby, parse_code}}};
use bevy::{asset::RenderAssetUsages, input_focus::{FocusCause, InputFocus}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}, settings::{SaveSettingsDeferred, SaveSettingsSync},
    text::{EditableText, EditableTextFilter, TextCursorStyle, TextEdit}, ui_widgets::{ScrollArea, ScrollIntoView, TextInput}};
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

/// Play the opening cinematic for new games.
const INTRO: bool = true;

#[derive(Clone, Copy, Debug, PartialEq, Default)] enum Page { Name, #[default] Main, Local, Online, Lobby }
#[derive(Clone, Copy, Debug, PartialEq)] enum Field { Name, Seed, Address }
/// What a button does.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Do { Continue, Page(Page), Open(Show), Begin, OpenRoom, OpenDoors, Enter, Ready, Edit(Field), Join, Name, Cancel, Resume, Leave, Quit }
#[derive(Clone, Copy, Debug, PartialEq)] enum Show { Settings, Credits, Journal }

#[derive(Component)] struct MenuRoot;
#[derive(Component)] struct PauseRoot;
/// Keyboard focus scrolls itself into view inside this.
#[derive(Component)] struct Body;
/// The text input itself (the button around it is `Do::Edit`).
#[derive(Component, Clone, Copy)] struct Input(Field);
#[derive(Component)] struct Placeholder(Field);
#[derive(Resource)] struct Title(Handle<Image>);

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
    /// What the visible page was built from; rebuild when it differs.
    built: String,
    last: Option<Do>,
    /// A text field had the keyboard last frame.
    typing: bool,
}
/// `Era` has no default.
#[derive(Clone, Copy, Debug, PartialEq)] struct Era1(Era);
impl Default for Era1 { fn default() -> Self { Self(Era::Curator) } }
/// Whether both rooms were visible before the menu took over the camera.
#[derive(Resource, Default)] struct Backdrop(Option<bool>);

pub fn plugin(app: &mut App) {
    #[cfg(any(target_os = "ios", target_os = "android"))]
    app.add_systems(Last, save_on_suspend);
    // For screenshots of the other pages.
    let page = if cfg!(debug_assertions) { match std::env::var("CUTAWAY_PAGE").as_deref() { Ok("local") | Ok("solo") => Page::Local, Ok("online") | Ok("host") | Ok("join") => Page::Online, Ok("lobby") => Page::Lobby, Ok("name") => Page::Name, _ => Page::Main } } else { Page::Main };
    app.insert_resource(Menu { page, ..default() }).init_resource::<Backdrop>()
        .add_systems(Startup, make_title).add_systems(PostStartup, ui_camera)
        .add_systems(OnEnter(AppState::Menu), enter).add_systems(OnExit(AppState::Menu), leave)
        .add_systems(Update, (fields, press, back_key, pause_key, sync_lobby, menu_ui, pause_ui, profile, placeholders, follow_focus).chain().in_set(Flow::Net))
        .add_systems(Update, backdrop.run_if(in_state(AppState::Menu)).before(Flow::React).after(Flow::Apply))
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
    if let Some(sv) = &m.save { m.era = Era1(sv.era); }
    (m.address, m.name, m.lobby, m.last, m.typing) = (set.last_address.clone(), set.username.clone(), None, None, false);
    if !m.room { m.seed.clear(); }
    m.built.clear();
}
fn leave(mut commands: Commands, q: Query<Entity, With<MenuRoot>>, mut rig: ResMut<CamRig>, mut both: ResMut<ShowBoth>, mut b: ResMut<Backdrop>, mut rooms: Query<(&RoomRoot, &mut Transform)>, mut input: ResMut<InputFocus>) {
    for e in &q { commands.entity(e).despawn(); }
    input.clear();
    if let Some(was) = b.0.take() { both.0 = was; *rig = CamRig::default(); }
    for (r, mut t) in &mut rooms { *t = Transform::from_translation(room_origin(r.0)); }
}
/// Both dioramas float side by side, swaying gently. The menu sits in the gap between them.
fn mode_width(layout: &theme::Layout) -> f32 { if layout.short { 17. } else { 21. } }
fn backdrop(layout: Res<theme::Layout>, scale: Res<UiScale>, rem: Res<RemSize>, time: Res<Time>, set: Res<Settings>, mut b: ResMut<Backdrop>, mut rig: ResMut<CamRig>, mut both: ResMut<ShowBoth>, mut rooms: Query<(&RoomRoot, &mut Transform)>, cam: Query<&Camera, With<MainCam>>) {
    if b.0.is_none() { b.0 = Some(both.0); }
    if !both.0 { both.0 = true; }
    let t = if set.reduce_motion { 0.0 } else { time.elapsed_secs_wrapped() };
    let size = cam.iter().find_map(Camera::logical_viewport_size).unwrap_or(vec2(1280., 800.));
    let aspect = size.x / size.y.max(1.);
    let d = CamRig::default();
    // Fit a pair of 16-unit-wide rooms around the central mode selector.
    let center = mode_width(&layout) * rem.0 * scale.0;
    let share = (center / size.x.max(1.)).min(0.62);
    let span = (36.0 / (1.0 - share)).max(23. * aspect);
    let margin = (span - 18.) / (2. * room_origin(Era::Curator).length());
    *rig = CamRig { target: Vec3::Y * 2.6, yaw: d.yaw + 0.035 * (t * 0.23).sin(), pitch: 0.55 + 0.03 * (t * 0.31).sin(), height: span / aspect.max(0.1), cinematic: true };
    for (r, mut tr) in &mut rooms {
        let p = t * 0.42 + r.0.idx() as f32 * 2.1;
        *tr = Transform::from_translation(room_origin(r.0) * margin + Vec3::Y * (0.35 * p.sin())).with_rotation(Quat::from_rotation_y(0.10 * (p * 0.7).sin()));
    }
}

// ---------------------------------------------------------------- pages

fn menu_ui(compact: Res<theme::Layout>, mut commands: Commands, state: Res<State<AppState>>, ov: Res<Overlay>, set: Res<Settings>, status: Res<NetStatus>, online: Res<Online>, title: Res<Title>, icons: Res<GlyphIcons>, q: Query<Entity, With<MenuRoot>>, mut m: ResMut<Menu>, mut focus: ResMut<Focus>) {
    if *state.get() != AppState::Menu || *ov != Overlay::None {
        for e in &q { commands.entity(e).despawn(); }
        if !m.built.is_empty() { m.built.clear(); }
        return;
    }
    if !settings::named(&set) && m.page != Page::Name { m.page = Page::Name; }
    let in_room = online.waiting_for_host();
    let waking = online.waking();
    let layout = *compact;
    let key = format!("{:?} {:?} {:?} {:?} {layout:?} {waking} {in_room} {} {}", m.page, m.era, *status, online.lobby, set.username, set.relaxed);
    if key == m.built { return; }
    for e in &q { commands.entity(e).despawn(); }
    let mut ui = Page_ { m: &m, set: &set, status: &status, lobby: online.lobby.as_ref(), icons: &icons, layout, waking, in_room, first: None, primary: None, again: None };
    let home = m.page == Page::Main;
    let fade = |a: f32| INK.with_alpha(a);
    commands.spawn((MenuRoot, FocusScope, super::safe_area::SafePad { extra: 10.0 }, Node {
        position_type: PositionType::Absolute, width: percent(100), height: percent(100),
        flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(8), ..default()
    }, BackgroundGradient::from(LinearGradient::to_bottom(vec![
        ColorStop::percent(fade(0.96), 0), ColorStop::percent(fade(0.35), 35),
        ColorStop::percent(fade(0.22), 60), ColorStop::percent(fade(0.96), 100)
    ])))).with_children(|p| {
        if !layout.short || (home && !layout.narrow) {
            p.spawn((ImageNode::new(title.0.clone()), Node {
                width: percent(if layout.narrow { 90. } else if layout.short { 39. } else { 55. }),
                max_width: vh(if layout.short { 88 } else { 96 }),
                aspect_ratio: Some(TITLE_SIZE.0 as f32 / TITLE_SIZE.1 as f32), flex_shrink: 0.0, ..default()
            }));
            if !layout.short {
                p.spawn((text("Two Eras. One Brain Cell.", 1.05, PAPER), TextLayout::justify(Justify::Center),
                    TextShadow { offset: Vec2::splat(2.0), color: INK }, Node { flex_shrink: 0.0, ..default() }));
            }
        }
        let width = match m.page {
            Page::Main => mode_width(&layout), Page::Name => 24., Page::Local => 30., Page::Online | Page::Lobby => 38.,
        };
        p.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), width: percent(100),
            align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
            p.spawn((Body, ScrollArea, theme::Thumbed::default(), Node {
                width: rem(width), max_width: percent(100), max_height: percent(100), min_height: px(0),
                flex_direction: FlexDirection::Column, row_gap: px(if layout.short { 7 } else { 12 }),
                padding: UiRect::all(px(if home { 7 } else if layout.short { 16 } else { 24 })),
                border: px(if home { 0 } else { 2 }).all(),
                border_radius: BorderRadius::all(px(20)), overflow: Overflow::scroll_y(), ..default()
            }, BorderColor::all(BRASS), BorderGradient(vec![theme::brass()]),
                BackgroundColor(if home { Color::NONE } else if set.high_contrast { Color::BLACK } else { fade(0.96) }),
                BoxShadow(if home { vec![] } else { vec![theme::shadow(Color::BLACK.with_alpha(0.45), 9., -2., 24.)] })
            )).with_children(|p| match m.page {
                Page::Name => ui.name(p), Page::Main => ui.main(p), Page::Local => ui.local(p),
                Page::Online => ui.online(p), Page::Lobby => ui.lobby(p),
            });
        });
        if home {
            p.spawn(Node { column_gap: px(10), flex_shrink: 0., padding: UiRect::bottom(px(5)),
                align_items: AlignItems::Center, ..default() }).with_children(|p| {
                for (image, tip, act) in [
                    (icons.1.profile.clone(), format!("Profile / {}", settings::display_name(&set)), Do::Page(Page::Name)),
                    (icons.get(Glyph::Gear), "Settings".into(), Do::Open(Show::Settings)),
                    (icons.get(Glyph::Book), "Credits".into(), Do::Open(Show::Credits)),
                    #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
                    (icons.1.power.clone(), "Quit".into(), Do::Quit),
                ] {
                    let button = p.spawn((theme::tool(image, tip), act));
                    if m.last == Some(act) { ui.again = Some(button.id()); }
                }
            });
        }
    });
    focus.0 = ui.again.or(ui.first);
    m.built = key;
}

/// Everything a page needs while it is being built.
struct Page_<'a> { m: &'a Menu, set: &'a Settings, status: &'a NetStatus, lobby: Option<&'a Lobby>, icons: &'a GlyphIcons, layout: theme::Layout, waking: bool, in_room: bool, first: Option<Entity>, primary: Option<Entity>, again: Option<Entity> }
type P<'a, 'b> = &'a mut ChildSpawnerCommands<'b>;
impl Page_<'_> {
    fn button(&mut self, p: P, label: &str, act: Do) -> Entity {
        let primary = matches!(act, Do::Continue | Do::Name | Do::Join | Do::Begin | Do::Ready | Do::Enter);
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
    /// Something to read out over the phone.
    fn big(&self, p: P, what: String) {
        p.spawn((Node { justify_content: JustifyContent::Center, padding: UiRect::axes(rem(0.5), rem(0.6)), border: px(2).all(), border_radius: BorderRadius::all(rem(0.5)), flex_shrink: 0.0, ..default() }, BorderColor::all(PAPER.with_alpha(0.5)), BackgroundColor(PAPER))).with_children(|p| { p.spawn(text(what, if self.layout.compact { 1.12 } else { 1.35 }, INK)); });
    }
    fn heading(&self, p: P, title: &str, hint: String) {
        p.spawn((text(title, 1.3, BRASS), Node { flex_shrink: 0.0, ..default() }));
        if !hint.is_empty() { self.note(p, hint, MUTED); }
    }
    fn note(&self, p: P, s: impl Into<String>, color: Color) { p.spawn((text(s, 0.75, color), Node { flex_shrink: 0.0, ..default() })); }
    /// Bordered message, with a symbol so that it does not depend on colour.
    fn banner(&self, p: P, g: Glyph, s: impl Into<String>) {
        p.spawn((Node { column_gap: rem(0.5), align_items: AlignItems::Center, padding: UiRect::all(rem(0.5)), border: UiRect::left(px(4)), flex_shrink: 0.0, ..default() }, BorderColor::all(BRASS), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.06)))).with_children(|p| {
            p.spawn(theme::icon(self.icons.get(g), 1.3, BRASS)).entry::<Node>().and_modify(|mut n| n.flex_shrink = 0.0);
            p.spawn((text(s, 0.8, PAPER), Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: px(0), ..default() }));
        });
    }
    fn field(&mut self, p: P, label: &str, f: Field, value: &str, placeholder: &str) {
        if !label.is_empty() { self.note(p, label, PAPER); }
        let mut b = p.spawn((Do::Edit(f), Btn::default(), Node { width: percent(100), height: rem(2.4), overflow: Overflow::clip(), flex_shrink: 0.0, align_items: AlignItems::Center, padding: UiRect::horizontal(rem(0.7)), border: px(2).all(), border_radius: BorderRadius::all(rem(0.5)), ..default() }, BorderColor::all(BRASS), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35))));
        b.with_children(|p| {
            p.spawn((Input(f), Name::new(match f { Field::Name => "Your name", Field::Seed => "Puzzle seed", Field::Address => "Join code or address" }), TextInput, EditableText { allow_newlines: false, max_characters: Some(if f == Field::Name { 20 } else { 48 }), ..EditableText::new(value) }, EditableTextFilter::new(move |c| match f { Field::Name => !c.is_control(), Field::Seed => c.is_ascii_alphanumeric() || c == ' ' || c == '-', Field::Address => c.is_ascii_alphanumeric() || " .:-_[]".contains(c) }),
                TextLayout::no_wrap(), TextFont { font_size: FontSize::Rem(0.95), ..default() }, TextColor(PAPER), TextCursorStyle { color: BRASS, selection_color: TEAL, ..default() }, Node { width: percent(100), ..default() }));
            p.spawn((Placeholder(f), text(placeholder, 0.95, MUTED), Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: rem(0.9), ..default() }));
        });
        if f != Field::Seed { self.first.get_or_insert(b.id()); }
        if self.m.last == Some(Do::Edit(f)) { self.again = Some(b.id()); }
    }
    fn relaxed(&self, p: P) {
        p.spawn(Node { align_items: AlignItems::Center, justify_content: JustifyContent::SpaceBetween, column_gap: rem(0.6), flex_shrink: 0.0, ..default() }).with_children(|p| {
            p.spawn(Node { flex_direction: FlexDirection::Column, flex_shrink: 1.0, ..default() }).with_children(|p| { p.spawn(text("Relaxed mode", 0.9, PAPER)); p.spawn(text("No time pressure in any puzzle.", 0.7, MUTED)); });
            toggle(p, Flag::Relaxed, self.set, false);
        });
    }
    fn replaces_save(&self, p: P) { if let Some(s) = &self.m.save { self.banner(p, Glyph::Book, format!("This replaces your saved game ({}).", chapter_name(s.game.chapter))); } }

    fn name(&mut self, p: P) {
        let editing = !self.set.username.trim().is_empty();
        p.spawn((ProfileDetail, Node { column_gap: px(12), align_items: AlignItems::Center, flex_shrink: 0., ..default() }))
            .with_children(|p| {
                p.spawn(theme::icon(self.icons.1.profile.clone(), 1.6, BRASS));
                p.spawn(text(if editing { "Your profile" } else { "Welcome to Cutaway" }, 1.28, PAPER));
            });
        p.spawn((ProfileDetail, text("Choose the name your partner sees in the waiting room.", 0.81, theme::SOFT)));
        self.field(p, "", Field::Name, &self.m.name, "Your name");
        p.spawn((ProfileDetail, NameGuide, text("", 0.76, theme::TEAL_TEXT)));
        if editing {
            self.actions(p, &[("Cancel", Do::Page(Page::Main)), ("Save name", Do::Name)]);
        } else { self.button(p, "Continue", Do::Name); }
    }
    fn main(&mut self, p: P) {
        if let NetStatus::Failed(why) = self.status { self.banner(p, Glyph::Phone, why.clone()); }
        if let Some(s) = &self.m.save {
            let label = format!("Continue {}  /  {}", if s.online { "online" } else { "solo" }, super::hud::chapter_name(s.game.chapter));
            self.button(p, &label, Do::Continue);
        }
        p.spawn(theme::grid(2, 10.)).with_children(|p| {
            for (page, glyph, label, detail) in [
                (Page::Local, Glyph::Hourglass, "Local", "Solo"),
                (Page::Online, Glyph::Phone, "Online", "Co-op"),
            ] {
                let act = Do::Page(page);
                let mut tile = p.spawn((act, Btn::default(), theme::BtnSkin::era(if page == Page::Local { Era::Curator } else { Era::Archivist }),
                    BorderColor::DEFAULT, Node {
                        flex_direction: FlexDirection::Column,
                        min_height: if self.layout.short { px(118) } else { rem(7.0) },
                        row_gap: px(4), padding: UiRect::all(px(5)), ..theme::btn_node()
                    }));
                tile.with_children(|p| {
                    if !self.layout.tight { p.spawn(theme::icon(self.icons.get(glyph), if self.layout.short { 2.0 } else { 2.35 }, PAPER)); }
                    p.spawn(text(label, 1.16, PAPER));
                    p.spawn(text(detail, 0.78, PAPER));
                });
                self.first.get_or_insert(tile.id());
                if self.m.last == Some(act) { self.again = Some(tile.id()); }
            }
        });
    }
    fn local(&mut self, p: P) {
        self.heading(p, "Local", if TOUCH {
            "Play both eras. Tap the hourglass to swap.".into()
        } else { format!("Play both eras. Press {} to swap.", key_name(key_for(Act::SwapEra, &self.set.bindings))) });
        p.spawn(theme::grid(if self.layout.narrow { 1 } else { 2 }, 14.)).with_children(|p| {
            p.spawn(form_column()).with_children(|p| self.field(p, "Puzzle seed", Field::Seed, &self.m.seed, "Random"));
            p.spawn(form_column()).with_children(|p| self.relaxed(p));
        });
        self.replaces_save(p);
        self.actions(p, &[("Back", Do::Page(Page::Main)), ("Begin", Do::Begin)]);
        self.first = self.primary.or(self.first);
    }
    fn online(&mut self, p: P) {
        self.heading(p, "Online", String::new());
        if *self.status == NetStatus::Connecting && !self.m.room {
            self.banner(p, Glyph::Hourglass, join_wait_hint(&self.set.last_address, parse_code(&self.set.last_address).is_some(), self.in_room, self.waking));
            self.button(p, "Cancel", Do::Cancel);
            return;
        }
        if let NetStatus::Failed(why) = self.status { self.banner(p, Glyph::Phone, why.clone()); }
        let columns = if self.layout.narrow { 1 } else { 2 };
        p.spawn(theme::grid(columns, 16.)).with_children(|p| {
            p.spawn(form_column()).with_children(|p| {
                self.note(p, if cfg!(target_arch = "wasm32") { "Join code" } else { "Join code or LAN address" }, PAPER);
                self.field(p, "", Field::Address, &self.m.address, "GOOSE-VALVE-427");
                self.button(p, "Join", Do::Join);
            });
            p.spawn(form_column()).with_children(|p| {
                self.note(p, "Host a game", PAPER);
                self.button(p, "Get a join code", Do::OpenRoom);
                #[cfg(not(target_arch = "wasm32"))]
                self.button(p, "Host on LAN", Do::OpenDoors);
            });
        });
        self.replaces_save(p);
        self.button(p, "Back", Do::Page(Page::Main));
    }
    fn lobby(&mut self, p: P) {
        match self.status {
            NetStatus::Failed(why) => { self.heading(p, "The phone line is down", String::new()); self.banner(p, Glyph::Phone, why.clone()); self.button(p, "Try again", if self.m.room { Do::OpenRoom } else { Do::OpenDoors }); }
            _ if self.m.room && self.lobby.is_some() => return self.room_lobby(p),
            NetStatus::Room { .. } if !self.m.room => self.heading(p, "Opening the lobby", "One moment.".into()),
            NetStatus::Hosting { port, lan_ip } => {
                self.heading(p, "The lobby is open", format!("Tell {} to choose Online and type:", self.m.era.0.other().title()));
                self.big(p, format!("{lan_ip}:{port}"));
                self.note(p, format!("That works on the same network. Over the internet, forward UDP port {port} on your router and share your public address instead."), MUTED);
                self.button(p, "Enter the manor", Do::Enter);
                self.note(p, "They can join now or while you are already playing.", MUTED);
            }
            NetStatus::Connected if !self.m.room => { self.heading(p, "Your colleague is here", "Mind the goose.".into()); self.button(p, "Enter the manor", Do::Enter); }
            _ => self.heading(p, "Opening the lobby", lobby_wait_hint(self.m.room, self.waking)),
        }
        self.button(p, "Cancel", Do::Cancel);
    }
    fn room_lobby(&mut self, p: P) {
        let Some(lobby) = self.lobby.cloned() else { self.heading(p, "Opening the lobby", lobby_wait_hint(true, self.waking)); return };
        self.heading(p, "Waiting room", if self.layout.short { String::new() } else {
            "Share this code. The manor assigns your eras when both players are ready.".into()
        });
        p.spawn(theme::grid(if self.layout.narrow { 1 } else { 2 }, 14.)).with_children(|p| {
            p.spawn(form_column()).with_children(|p| {
                self.big(p, lobby.code.clone());
                for i in 0..2 {
                    let name = lobby.names[i].as_deref().unwrap_or("Waiting for guest");
                    let ready = if lobby.names[i].is_none() { "" } else if lobby.ready[i] { " - Ready" } else { " - Not ready" };
                    let you = if lobby.you as usize == i { " (you)" } else { "" };
                    self.note(p, format!("{name}{you}{ready}"), if lobby.ready[i] { theme::TEAL_TEXT } else { PAPER });
                }
            });
            p.spawn(form_column()).with_children(|p| {
                if lobby.host && !lobby.continued {
                    self.field(p, "Puzzle seed", Field::Seed, &self.m.seed, "Random");
                    self.relaxed(p);
                } else {
                    self.note(p, format!("Seed {}", lobby.seed), PAPER);
                    self.note(p, if lobby.relaxed { "Relaxed mode is on." } else { "Relaxed mode is off." }, MUTED);
                }
            });
        });
        if let Some(n) = lobby.countdown { self.banner(p, Glyph::Hourglass, format!("Starting in {n}...")); }
        let ready = lobby.ready[lobby.you as usize];
        self.actions(p, &[("Cancel", Do::Cancel), (if ready { "Not ready" } else { "Ready" }, Do::Ready)]);
        self.first = self.primary;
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
            p.spawn((text("Paused", 1.45, BRASS), Node { flex_shrink: 0.0, ..default() }));
        let line = match (s.mode, s.partner) {
            (Mode::Solo, _) => format!("{}. Both eras are waiting for you.", chapter_name(s.game.chapter)),
            (_, true) => "The manor does not stop: your colleague is still at work.".into(),
            (Mode::Host, false) => match &*status { NetStatus::Hosting { port, lan_ip } => format!("Waiting for your colleague. They can join at {lan_ip}:{port}"), NetStatus::Failed(w) => w.clone(), _ => "Your colleague is not connected.".into() },
            (Mode::Join, false) if matches!(*status, NetStatus::Room { .. }) => if let NetStatus::Room { code } = &*status { format!("Waiting for your colleague. They can join with the code {code}") } else { String::new() },
            (Mode::Join, false) => "The line to your host is quiet.".into(),
        };
        p.spawn((text(line, 0.8, PAPER), Node { flex_shrink: 0.0, ..default() }));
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

fn press(mut ev: MessageReader<Pressed>, q: Query<&Do>, inputs: Query<(Entity, &Input)>, mut texts: Query<&mut EditableText>, mut m: ResMut<Menu>, mut set: ResMut<Settings>, (s, online): (Res<Session>, Res<Online>), state: Res<State<AppState>>, mut start: MessageWriter<StartGame>, (mut net, mut room): (MessageWriter<NetCmd>, MessageWriter<RoomCmd>), mut next: ResMut<NextState<AppState>>, (mut ov, mut stack): (ResMut<Overlay>, ResMut<OverlayStack>), mut input: ResMut<InputFocus>, mut exit: MessageWriter<AppExit>, mut commands: Commands, shot: Option<Res<Shot>>) {
    let ready_now = online.lobby.as_ref().map(|l| l.ready[l.you as usize]);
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
                m.page = to; if to != Page::Name { net.write(NetCmd::Disconnect); } }
            Do::Open(x) => stack.push(&mut ov, match x { Show::Settings => Overlay::Settings, Show::Credits => Overlay::Credits, Show::Journal => Overlay::Journal }),
            Do::Begin => { start.write(StartGame { game: rules(Game::new(seed_from(&m.seed))), mode: Mode::Solo, era: Era::Curator, skip_intro: !INTRO }); }
            Do::Name => {
                if commit_name(&mut m, &mut set, &mut commands) { input.clear(); }
            }
            Do::OpenRoom => {
                let game = rules(Game::new(seed_from(&m.seed)));
                m.seed = game.seed.to_string();
                m.lobby = Some((game.clone(), false));
                (m.page, m.room) = (Page::Lobby, true);
                room.write(RoomCmd::Create { game: Box::new(game), era: None });
            }
            Do::OpenDoors => {
                m.room = false;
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
            Do::Cancel => { net.write(NetCmd::Disconnect); m.lobby = None; m.page = if m.room { Page::Online } else { Page::Main }; m.room = false; }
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
fn join(m: &mut Menu, set: &mut Settings, net: &mut MessageWriter<NetCmd>, room: &mut MessageWriter<RoomCmd>, commands: &mut Commands) {
    let a = m.address.trim().to_string();
    if a.is_empty() { return; }
    if set.last_address != a { set.last_address = a.clone(); commands.queue(SaveSettingsDeferred::default()); }
    if let Some(code) = parse_code(&a) { m.page = Page::Lobby; m.room = true; room.write(RoomCmd::Join { code }); } else { m.page = Page::Lobby; m.room = false; net.write(NetCmd::Join { address: a }); }
}
/// Host seed and relaxed mode follow the waiting room until the game starts.
fn sync_lobby(m: Res<Menu>, set: Res<Settings>, online: Res<Online>, mut room: MessageWriter<RoomCmd>, mut last: Local<Option<(u64, bool)>>) {
    let Some(lobby) = online.lobby.as_ref().filter(|l| l.host && !l.continued) else { *last = None; return };
    if m.page != Page::Lobby { return; }
    let want = (if m.seed.trim().is_empty() { lobby.seed } else { seed_from(&m.seed) }, set.relaxed);
    if lobby.seed == want.0 && lobby.relaxed == want.1 { *last = Some(want); return; }
    if *last == Some(want) { return; }
    *last = Some(want);
    room.write(RoomCmd::Setup { seed: want.0, relaxed: want.1 });
}
#[derive(Component)] struct NameGuide;
#[derive(Component)] struct ProfileDetail;
fn profile(m: Res<Menu>, area: Res<super::safe_area::SafeArea>, mut details: Query<&mut Node, With<ProfileDetail>>, mut guide: Query<&mut Text, With<NameGuide>>,
    mut buttons: Query<(&Do, &mut Btn)>, fields: Query<(Entity, &Input), Added<Input>>,
    mut input: ResMut<InputFocus>) {
    let Ok(mut text) = guide.single_mut() else { return };
    for (e, i) in &fields {
        if i.0 == Field::Name && !TOUCH { input.set(e, FocusCause::Navigated); }
    }
    for mut n in &mut details {
        let display = if area.keyboard_open() { Display::None } else { Display::Flex };
        if n.display != display { n.display = display; }
    }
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
fn back_key(mut c: ResMut<Controls>, state: Res<State<AppState>>, ov: Res<Overlay>, input: Res<InputFocus>, q: Query<(), With<Input>>, mut m: ResMut<Menu>, mut net: MessageWriter<NetCmd>, mut prev: Local<bool>) {
    let was_typing = m.typing;
    let typing = input.get().is_some_and(|e| q.contains(e));
    if was_typing != typing { m.typing = typing; }
    // `prev`: the menu itself was in front last frame, so this press did not just close Settings or Credits.
    let front = *state.get() == AppState::Menu && *ov == Overlay::None;
    if front && *prev && !typing && !was_typing && m.page != Page::Main && c.just(Act::Back) {
        c.just.remove(&Act::Back);
        net.write(NetCmd::Disconnect);
        m.lobby = None;
        m.room = false;
        m.page = if m.page == Page::Lobby { Page::Online } else { Page::Main };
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

// ---------------------------------------------------------------- title

const TITLE_SIZE: (u32, u32) = (1590, 290);
/// "CUTAWAY", sliced in two: engraved brass above the cut, a glowing CRT below it.
fn make_title(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let (w, h) = TITLE_SIZE;
    commands.insert_resource(Title(images.add(Image::new(Extent3d { width: w, height: h, depth_or_array_layers: 1 }, TextureDimension::D2, draw_title(w, h), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))));
}
/// Strokes of one letter in a box `width` x 1 (y down). Strokes that leave the box are cut off flat.
struct Letter { x: f32, width: f32, lines: Vec<[Vec2; 2]> }
const STROKE: f32 = 0.095;
fn letters() -> Vec<Letter> {
    let mut out: Vec<Letter> = vec![];
    let mut x = 0.0;
    for c in "CUTAWAY".chars() {
        let w = STROKE;
        let arc = |c: Vec2, r: Vec2, a: f32, b: f32| -> Vec<Vec2> { (0..=20).map(|i| { let t = (a + (b - a) * i as f32 / 20.0).to_radians(); c + vec2(t.cos(), t.sin()) * r }).collect() };
        let (width, strokes): (f32, Vec<Vec<Vec2>>) = match c {
            'C' => (0.84, vec![arc(vec2(0.46, 0.5), vec2(0.46 - w, 0.5 - w), 48.0, 312.0)]),
            'U' => { let (width, r) = (0.80, 0.40 - w); let mut v = vec![vec2(w, -1.0)]; v.extend(arc(vec2(0.40, 1.0 - w - r), Vec2::splat(r), 180.0, 0.0)); v.push(vec2(width - w, -1.0)); (width, vec![v]) }
            'T' => (0.78, vec![vec![vec2(-1.0, w), vec2(2.0, w)], vec![vec2(0.39, w), vec2(0.39, 2.0)]]),
            'A' => (0.98, vec![vec![vec2(0.0, 1.265), vec2(0.49, 0.0), vec2(0.98, 1.265)], vec![vec2(0.22, 0.70), vec2(0.76, 0.70)]]),
            'W' => (1.34, vec![vec![vec2(0.0, -0.36), vec2(0.36, 1.0), vec2(0.67, 0.12), vec2(0.98, 1.0), vec2(1.34, -0.36)]]),
            _ => (0.94, vec![vec![vec2(-0.06, -0.3), vec2(0.47, 0.54), vec2(1.0, -0.3)], vec![vec2(0.47, 0.54), vec2(0.47, 2.0)]]),
        };
        out.push(Letter { x, width, lines: strokes.iter().flat_map(|s| s.windows(2).map(|p| [p[0], p[1]])).collect() });
        // Optical kerning: slanted neighbours tuck in.
        x += width + match c { 'T' | 'A' | 'W' => 0.02, _ => 0.15 };
    }
    out
}
/// (distance to the outline, distance to the stroke's centre line), in letter heights.
fn title_distance(ls: &[Letter], p: Vec2) -> (f32, f32) {
    let mut best = (1.0f32, 1.0f32);
    for l in ls {
        let q = p - vec2(l.x, 0.0);
        if q.x < -0.12 || q.x > l.width + 0.12 { continue; }
        let centre = l.lines.iter().map(|[a, b]| { let ab = *b - *a; (q - *a - ab * ((q - *a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)).length() }).fold(1.0, f32::min);
        let d = (centre - STROKE).max(-q.x).max(q.x - l.width).max(-q.y).max(q.y - 1.0);
        if d < best.0 { best = (d, centre); }
    }
    best
}
fn draw_title(w: u32, h: u32) -> Vec<u8> {
    const S: f32 = 200.0; // pixels per letter height
    let ls = letters();
    let total = ls.last().map_or(1.0, |l| l.x + l.width) * S;
    let origin = vec2((w as f32 - total) / 2.0, 40.0);
    let col = |c: u32| Vec3::new((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32);
    let ink = col(0x0E1519);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h { for x in 0..w {
        let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
        // The cut climbs slightly; the lower half has slipped along it.
        let cut = p.y - (origin.y + S * 0.53 - (p.x - w as f32 / 2.0) * 0.035);
        let upper = cut < 0.0;
        let q = p - origin - if upper { vec2(-5.0, -2.0) } else { vec2(7.0, 5.0) };
        let (d, centre) = title_distance(&ls, q / S);
        let (d, centre) = ((d * S).max(3.0 - cut.abs()), centre * S);
        let v = (q.y / S).clamp(0.0, 1.0);
        let mut c = if upper { col(0xFBE3A0).lerp(col(0xD6942A), (v * 1.9).min(1.0)) } else { col(0x7FE9DE).lerp(col(0x1E8F93), ((v - 0.5) * 2.0).clamp(0.0, 1.0)) };
        if upper { c = c.lerp(col(0x7A4A12), (1.0 - ((centre - 2.2) / 1.5).clamp(0.0, 1.0)) * 0.8); } // engraved line
        else if y % 7 < 2 { c *= 0.72; } // scanlines
        let fill = (0.5 - d).clamp(0.0, 1.0);
        let edge = (4.5 - d).clamp(0.0, 1.0);
        let shadow = (1.0 - (title_distance(&ls, (q - vec2(4.0, 8.0)) / S).0 * S / 9.0)).clamp(0.0, 1.0) * 0.55;
        // The blade's path, fading out towards both ends.
        let glint = ((2.0 - cut.abs()).clamp(0.0, 1.0)) * (1.0 - (2.0 * p.x / w as f32 - 1.0).abs().powi(3)).max(0.0);
        let mut a = edge.max(shadow);
        let mut rgb = ink.lerp(c, fill);
        rgb = rgb.lerp(col(0xFFF6DC), glint);
        a = a.max(glint);
        out.extend_from_slice(&[rgb.x as u8, rgb.y as u8, rgb.z as u8, (a * 255.0) as u8]);
    } }
    out
}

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
