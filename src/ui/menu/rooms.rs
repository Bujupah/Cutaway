//! Playing together: join with a code or get one, and the waiting room.
use super::*;
use theme::{Fill, SOFT};

/// One colour per seat, so that people can be told apart before the manor hands out eras.
const SEATS: [u32; 4] = [0xFFCA57, 0x8FD4FB, 0xFFB7A1, 0xB9DF9C];

impl Page_<'_> {
    /// Two doors: "Join" for somebody with a code, "Get a code" for somebody with friends.
    pub(super) fn online(&mut self, p: P) {
        self.top(p, "Play together", "");
        if let NetStatus::Failed(why) = self.status { self.banner(p, Glyph::Phone, why.clone()); }
        let short = self.layout.short;
        p.spawn(theme::grid(if self.layout.tight { 1 } else { 2 }, if short { 14. } else { 20. })).with_children(|p| {
            for (act, title, caption, icon, fill) in [
                (Do::Page(Page::Join), "Join", "A friend gave me a code", self.icons.get(Glyph::Key), Fill::Gold),
                (Do::OpenRoom, "Get a code", "Invite up to three friends", self.icons.1.people.clone(), Fill::Sky),
            ] {
                let mut b = p.spawn((act, bevy::ui_widgets::Button, Btn::default(), theme::BtnSkin::filled(fill), Name::new(title), BorderColor::all(INK), BackgroundColor(Color::NONE),
                    Node { flex_direction: FlexDirection::Column, row_gap: px(if short { 3 } else { 8 }), padding: UiRect::axes(px(10), px(if short { 14 } else { 26 })), border: px(3).all(), border_radius: BorderRadius::all(px(28)), ..theme::btn_node() }));
                self.first.get_or_insert(b.id());
                if self.m.last == Some(act) { self.again = Some(b.id()); }
                b.with_children(|p| {
                    let disc = if short { 62. } else { 88. };
                    p.spawn((Pickable::IGNORE, Node { width: px(disc), height: px(disc), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: px(2.5).all(), border_radius: BorderRadius::MAX, flex_shrink: 0., ..default() }, BorderColor::all(INK), BackgroundColor(theme::PAPER)))
                        .with_child((Pickable::IGNORE, ImageNode::new(icon), theme::Ink(INK), Node { width: px(disc * 0.56), height: px(disc * 0.56), ..default() }));
                    p.spawn((Pickable::IGNORE, theme::heading(title, 1.4, INK), TextLayout::justify(Justify::Center)));
                    p.spawn((Pickable::IGNORE, text(caption, 0.78, INK), TextLayout::justify(Justify::Center)));
                });
            }
        });
        #[cfg(not(target_arch = "wasm32"))]
        self.button(p, "Host on this Wi-Fi instead (2 players)", Do::OpenDoors);
        self.replaces_save(p);
    }

    pub(super) fn join(&mut self, p: P) {
        self.top(p, "Join a friend", "");
        if let NetStatus::Failed(why) = self.status { self.banner(p, Glyph::Phone, why.clone()); }
        p.spawn((Roomy, text(if cfg!(target_arch = "wasm32") { "Type the code from your friend's screen: two words and a number." } else { "Type the code from your friend's screen, or their address on this Wi-Fi." }, 0.82, SOFT), Node { flex_shrink: 0., ..default() }));
        p.spawn(Node { flex_direction: if self.layout.tight { FlexDirection::Column } else { FlexDirection::Row }, column_gap: px(12), row_gap: px(10), align_items: AlignItems::Center, flex_shrink: 0., ..default() }).with_children(|p| {
            p.spawn(Node { flex_grow: 1., flex_basis: if self.layout.tight { Val::Auto } else { px(0) }, min_width: px(0), ..default() }).with_children(|p| self.field(p, "", Field::Address, &self.m.address, "Your friend's code"));
            p.spawn(Node { width: rem(7), flex_shrink: 0., ..default() }).with_children(|p| { self.button(p, "Join", Do::Join); });
        });
    }

    pub(super) fn lobby(&mut self, p: P) {
        match self.status {
            NetStatus::Failed(why) => {
                self.heading(p, "The phone line is down", String::new());
                self.banner(p, Glyph::Phone, why.clone());
                self.button(p, "Try again", if self.m.joining { Do::Join } else if self.m.room { Do::OpenRoom } else { Do::OpenDoors });
            }
            _ if self.m.room && self.room.is_some() => return self.waiting_room(p),
            NetStatus::Hosting { port, lan_ip } => {
                self.heading(p, "The door is open", format!("Tell {} to choose Online, Join and type:", self.m.era.0.other().title()));
                self.big(p, format!("{lan_ip}:{port}"));
                self.note(p, format!("That works on the same network. Over the internet, forward UDP port {port} on your router and share your public address instead."), MUTED);
                self.button(p, "Enter the manor", Do::Enter);
                self.note(p, "They can join now or while you are already playing.", MUTED);
            }
            NetStatus::Connected if !self.m.room => { self.heading(p, "Your colleague is here", "Mind the goose.".into()); self.button(p, "Enter the manor", Do::Enter); }
            _ if self.m.joining => self.heading(p, "Knocking", join_wait_hint(&self.set.last_address, self.m.room, self.in_room, self.waking)),
            _ => self.heading(p, "Getting you a code", lobby_wait_hint(self.m.room, self.waking)),
        }
        self.button(p, "Cancel", Do::Cancel);
    }

    fn waiting_room(&mut self, p: P) {
        let Some(l) = self.room.cloned() else { return };
        let short = self.layout.short;
        self.top(p, "Waiting room", "");
        p.spawn(Node { flex_direction: if self.layout.narrow { FlexDirection::Column } else { FlexDirection::Row }, column_gap: px(if short { 16 } else { 24 }), row_gap: px(12), flex_shrink: 0., ..default() }).with_children(|p| {
            let half = Node { flex_grow: 1., flex_basis: if self.layout.narrow { Val::Auto } else { px(0) }, min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(if short { 7 } else { 12 }), ..default() };
            p.spawn(half.clone()).with_children(|p| {
                self.code(p, &l.code);
                p.spawn(theme::grid(if self.layout.tight { 1 } else { 2 }, if short { 7. } else { 10. })).with_children(|p| for i in 0..l.names.len() { self.seat(p, &l, i); });
                self.note(p, "Two are enough to start. Friends can also join later with the same code.", SOFT);
            });
            p.spawn(half).with_children(|p| {
                self.case_card(p, &l);
                if l.host && !l.continued {
                    self.field(p, "Puzzle seed", Field::Seed, &self.m.seed, "Random");
                    self.relaxed(p);
                } else { self.note(p, format!("Seed {}. Relaxed mode is {}.", l.seed, if l.relaxed { "on" } else { "off" }), SOFT); }
            });
        });
        let ready = l.ready.get(l.you as usize).copied().unwrap_or(false);
        let here = l.names.iter().flatten().count();
        let label = match l.countdown {
            Some(n) => format!("Starting in {n}... wait!"),
            None if ready => "Not ready".into(),
            None => "Ready".into(),
        };
        if ready && l.countdown.is_none() {
            self.note(p, if here < l.case.case().players[0] as usize { "Waiting for somebody to join." } else { "Waiting for everybody to be ready." }, TEAL);
        }
        self.button(p, &label, Do::Ready);
        self.first = self.primary;
    }
    /// The join code, large enough to read across a room.
    fn code(&mut self, p: P, code: &str) {
        p.spawn((Node { justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: px(10), padding: UiRect::axes(px(10), px(if self.layout.short { 5 } else { 10 })), border: px(2.5).all(), border_radius: BorderRadius::all(px(16)), flex_shrink: 0., ..default() }, BorderColor::all(INK), BackgroundColor(theme::SKY))).with_children(|p| {
            p.spawn((theme::heading(code, if self.layout.compact { 1.12 } else { 1.35 }, INK), TextLayout::justify(Justify::Center)));
            // Phones have no clipboard Bevy can write to.
            if !cfg!(any(target_os = "ios", target_os = "android")) { p.spawn((Do::Copy, theme::tool(self.icons.1.copy.clone(), if self.m.copied { "Copied" } else { "Copy the code" }))); }
        });
    }
    fn seat(&self, p: P, l: &Lobby, i: usize) {
        let name = l.names[i].as_deref();
        let color = theme::hex(SEATS[i % SEATS.len()]);
        let ready = name.is_some() && l.ready.get(i).copied().unwrap_or(false);
        p.spawn((Node { align_items: AlignItems::Center, column_gap: px(8), padding: UiRect::axes(px(7), px(5)), min_height: px(42), min_width: px(0), border: px(2).all(), border_radius: BorderRadius::MAX, ..default() },
            BorderColor::all(if name.is_some() { INK } else { INK.with_alpha(0.28) }), BackgroundColor(if ready { theme::hex(0xDFF3D3) } else if name.is_some() { Color::WHITE } else { Color::NONE }))).with_children(|p| {
            p.spawn((Node { width: px(28), height: px(28), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: px(2).all(), border_radius: BorderRadius::MAX, flex_shrink: 0., ..default() },
                BorderColor::all(if name.is_some() { INK } else { INK.with_alpha(0.28) }), BackgroundColor(if name.is_some() { color } else { Color::NONE }))).with_children(|p| {
                if let Some(c) = name.and_then(|n| n.chars().next()) { p.spawn(text(c.to_uppercase().to_string(), 0.76, INK)); }
            });
            let label = match name { Some(n) if l.you as usize == i => format!("{n} (you)"), Some(n) => n.into(), None => "Open seat".into() };
            p.spawn((text(label, 0.8, if name.is_some() { INK } else { MUTED }), TextLayout::no_wrap(), Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), overflow: Overflow::clip(), ..default() }));
            if ready { p.spawn(theme::icon(self.icons.get(Glyph::Check), 1.1, TEAL)); }
        });
    }
    /// What this room is about to play. The host may open the case files from here.
    fn case_card(&mut self, p: P, l: &Lobby) {
        let c = l.case.case();
        let row = Node { justify_content: JustifyContent::FlexStart, column_gap: px(10), padding: px(6).all(), border: px(2).all(), border_radius: BorderRadius::all(px(16)), ..theme::btn_node() };
        let edit = l.host && !l.continued;
        let mut card = if edit { p.spawn((Do::Page(Page::Cases), bevy::ui_widgets::Button, Btn::default(), theme::BtnSkin::default(), Name::new("Change case"), BorderColor::all(INK), BackgroundColor(Color::NONE), row)) }
            else { p.spawn((BorderColor::all(INK), BackgroundColor(Color::WHITE), row)) };
        if self.m.last == Some(Do::Page(Page::Cases)) && edit { self.again = Some(card.id()); }
        card.with_children(|p| {
            p.spawn((Pickable::IGNORE, ImageNode::new(self.art.cases[c.id as usize].clone()), Node { width: px(76), height: px(50), border_radius: BorderRadius::all(px(10)), flex_shrink: 0., ..default() }));
            p.spawn((Pickable::IGNORE, Node { flex_direction: FlexDirection::Column, flex_grow: 1., flex_basis: px(0), min_width: px(0), ..default() })).with_children(|p| {
                p.spawn((Pickable::IGNORE, theme::heading(c.name, 0.92, INK)));
                p.spawn((Pickable::IGNORE, text(if edit { format!("{}. {} to change.", l.mode.info().name, if TOUCH { "Tap" } else { "Click" }) } else { format!("{}.", l.mode.info().name) }, 0.72, INK)));
            });
        });
    }
}
