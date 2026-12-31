//! The case files: every map on one page, then one page per case with its house rules.
//! Open cases are drawn in colour. Locked ones are blueprints: anybody may look, nobody may enter yet.
use super::*;
use crate::sim::{CASES, MODES, cases::Case};
use theme::{Fill, SOFT};

const ART: Vec2 = vec2(640., 420.);
/// Part of a drawing that fills `size` without distorting it.
fn cover(size: Vec2) -> Rect {
    let k = (size.x / ART.x).max(size.y / ART.y).max(0.001);
    Rect::from_center_size(ART / 2., (size / k).min(ART))
}
fn picture(ui: &Page_, c: &Case, size: Vec2, radius: f32) -> impl Bundle + use<> {
    (Pickable::IGNORE, ImageNode { rect: Some(cover(size)), ..ImageNode::new(ui.art.cases[c.id as usize].clone()) },
        Node { width: px(size.x), height: px(size.y), flex_shrink: 0., border_radius: BorderRadius::all(px(radius)), ..default() })
}
pub(super) fn players(c: &Case) -> String { if c.players[0] == c.players[1] { c.players[0].to_string() } else { format!("{}-{}", c.players[0], c.players[1]) } }

/// Small rounded fact with an icon.
fn chip(p: P, icon: Option<Handle<Image>>, label: impl Into<String>, fill: Color) {
    p.spawn((Pickable::IGNORE, Node { column_gap: px(5), align_items: AlignItems::Center, padding: UiRect::axes(px(9), px(2)), border: px(1.5).all(), border_radius: BorderRadius::MAX, flex_shrink: 0., ..default() },
        BorderColor::all(INK), BackgroundColor(fill))).with_children(|p| {
        if let Some(i) = icon { p.spawn((Pickable::IGNORE, theme::icon(i, 0.85, INK))); }
        p.spawn((Pickable::IGNORE, text(label, 0.72, INK), TextLayout::no_wrap()));
    });
}

impl Page_<'_> {
    /// Six cards: three across, or two on a narrow window.
    pub(super) fn cases(&mut self, p: P, inner: Vec2) {
        self.top(p, if self.m.room { "Pick another case" } else { "Choose a case" }, "");
        let rem = 20. * self.set.text_scale;
        let columns = if self.layout.narrow { 2 } else { 3 };
        let gap = if self.layout.short { 9. } else { 16. };
        let name = 0.92 * rem * 1.3 + 8.;
        let width = (inner.x - gap * (columns - 1) as f32) / columns as f32;
        let frame = if self.layout.short { 4. } else { 7. };
        // Both rows fit where they can; otherwise the page scrolls.
        let rows = CASES.len().div_ceil(columns);
        let height = ((inner.y - 58. - gap * rows as f32) / rows as f32).min(width * 0.8).max(name + 84.);
        let art = vec2(width - 2. * frame - 6., height - name - 2. * frame - 4.).max(Vec2::ONE);
        p.spawn(theme::grid(columns as u16, gap)).with_children(|p| for c in &CASES {
            let act = Do::Page(Page::Brief(c.id));
            let label = if c.open { c.name.to_string() } else { format!("{} (locked)", c.name) };
            let mut b = p.spawn((act, bevy::ui_widgets::Button, Btn::default(), theme::BtnSkin::filled(if c.open { Fill::Gold } else { Fill::Cream }), Name::new(label), BorderColor::all(INK), BackgroundColor(Color::NONE),
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: px(frame).all(), border: px(2.5).all(), border_radius: BorderRadius::all(px(20)), row_gap: px(0), ..theme::btn_node() }));
            if c.open { self.first = Some(b.id()); }
            if self.m.last == Some(act) { self.again = Some(b.id()); }
            b.with_children(|p| {
                p.spawn(picture(self, c, art, 14.));
                p.spawn((Pickable::IGNORE, Node { min_height: px(name), align_items: AlignItems::Center, ..default() }))
                    .with_child((Pickable::IGNORE, theme::heading(c.name, if width < 13. * rem { 0.76 } else { 0.92 }, INK), TextLayout::justify(Justify::Center)));
                p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, left: px(frame + 6.), top: px(frame + 6.), column_gap: px(5), ..default() })).with_children(|p| {
                    chip(p, Some(self.icons.1.people.clone()), players(c), theme::PAPER);
                });
                if !c.open {
                    p.spawn((Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: px(frame + 6.), top: px(frame + 6.), width: px(32), height: px(32), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: px(2).all(), border_radius: BorderRadius::MAX, ..default() },
                        BorderColor::all(INK), BackgroundColor(BRASS))).with_child((Pickable::IGNORE, ImageNode::new(self.icons.1.lock.clone()), theme::Ink(INK), Node { width: px(19), height: px(19), ..default() }));
                }
            });
        });
    }

    pub(super) fn brief(&mut self, p: P, c: &'static Case, inner: Vec2) {
        self.top(p, c.name, c.place);
        let one = self.layout.narrow;
        let gap = if self.layout.short { 14. } else { 24. };
        let left = if one { inner.x } else { (inner.x * 0.4).min(400.) };
        let room = inner.y - if self.layout.short { 172. } else { 200. };
        let art = vec2(left - 10., (left * 0.656).min(room.max(110.)));
        p.spawn(Node { flex_direction: if one { FlexDirection::Column } else { FlexDirection::Row }, column_gap: px(gap), row_gap: px(12), flex_shrink: 0., ..default() }).with_children(|p| {
            p.spawn(Node { width: px(left), flex_shrink: 0., flex_direction: FlexDirection::Column, row_gap: px(if self.layout.short { 9 } else { 14 }), ..default() }).with_children(|p| {
                p.spawn((Pickable::IGNORE, Node { padding: px(3).all(), border: px(2.5).all(), border_radius: BorderRadius::all(px(18)), align_self: AlignSelf::Center, flex_shrink: 0., ..default() }, BorderColor::all(INK), BackgroundColor(Color::WHITE)))
                    .with_child(picture(self, c, art, 13.));
                p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), justify_content: JustifyContent::Center, ..default() }).with_children(|p| {
                    chip(p, None, format!("{} / {}", c.years[0], c.years[1]), theme::SKY);
                    chip(p, Some(self.icons.1.people.clone()), if self.m.room || !c.open { players(c) } else { format!("1-{}", c.players[1]) }, theme::PAPER);
                    chip(p, None, format!("{} enigmas", c.enigmas), theme::PAPER);
                });
                if !one { self.go(p, c); }
            });
            p.spawn(Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), flex_direction: FlexDirection::Column, row_gap: px(if self.layout.short { 8 } else { 14 }), ..default() }).with_children(|p| {
                p.spawn((text(c.hook, 0.86, INK), Node { flex_shrink: 0., ..default() }));
                if c.open { self.rules(p); } else { self.drawing_board(p, c); }
                if one { self.go(p, c); }
            });
        });
        self.first = self.primary.or(self.first);
    }
    /// The way in. A locked case keeps its button, shut.
    fn go(&mut self, p: P, c: &Case) {
        if !c.open {
            let b = self.button(p, "Locked", Do::Locked);
            p.commands_mut().entity(b).entry::<Btn>().and_modify(|mut b| b.disabled = true);
            return;
        }
        if self.m.room { self.button(p, "Play this one", Do::Pick(c.id)); } else { self.button(p, "Begin", Do::Begin); }
    }
    /// How to play it: modes, and for a solo game the seed and pace. A room keeps those two in its lobby.
    fn rules(&mut self, p: P) {
        p.spawn(theme::grid(if self.layout.tight { 1 } else if self.layout.narrow || self.set.text_scale > 1.2 { 2 } else { 3 }, 7.)).with_children(|p| for m in &MODES {
            let act = Do::Mode(m.id);
            let mut b = p.spawn((act, bevy::ui_widgets::Button, Btn { on: m.open && self.m.mode == m.id, ..default() }, theme::BtnSkin::default(), Name::new(if m.open { m.name.to_string() } else { format!("{} (locked)", m.name) }), BorderColor::all(INK), BackgroundColor(Color::NONE),
                Node { min_height: px(44), justify_content: JustifyContent::FlexStart, padding: UiRect::axes(px(8), px(3)), column_gap: px(6), ..theme::btn_node() }));
            if self.m.last == Some(act) { self.again = Some(b.id()); }
            b.with_children(|p| {
                p.spawn((Pickable::IGNORE, theme::icon(if m.open { self.icons.get(m.glyph) } else { self.icons.1.lock.clone() }, 1.05, INK)));
                p.spawn((Pickable::IGNORE, text(m.name, 0.74, INK), Node { min_width: px(0), flex_grow: 1., flex_basis: px(0), ..default() }));
            });
        });
        let m = self.m.peek.unwrap_or(self.m.mode).info();
        self.note(p, if m.open { m.blurb.to_string() } else { format!("{} Still on the drawing board.", m.blurb) }, SOFT);
        if self.m.room { return; }
        p.spawn(theme::grid(if self.layout.narrow { 1 } else { 2 }, 14.)).with_children(|p| {
            p.spawn(form_column()).with_children(|p| self.field(p, "Puzzle seed", Field::Seed, &self.m.seed, "Random"));
            p.spawn(form_column()).with_children(|p| self.relaxed(p));
        });
        self.note(p, if TOUCH { "Solo, you play both eras. Tap the hourglass to swap.".into() } else { format!("Solo, you play both eras. Press {} to swap.", key_name(key_for(Act::SwapEra, &self.set.bindings))) }, SOFT);
        self.replaces_save(p);
    }
    fn drawing_board(&mut self, p: P, c: &Case) {
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(6), row_gap: px(6), flex_shrink: 0., ..default() })
            .with_children(|p| for (i, name) in c.chapters.iter().enumerate() { chip(p, None, format!("{}. {name}", i + 1), theme::SKY); });
        self.banner(p, Glyph::Eye, c.twist);
        self.note(p, "Still on the drawing board. Barnaby is waiting for the ink to dry, and the goose has stepped in it twice.", SOFT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drawings_keep_their_shape() {
        for size in [vec2(200., 60.), vec2(100., 300.), vec2(640., 420.), vec2(1000., 700.)] {
            let r = cover(size);
            assert!(r.min.x >= -0.01 && r.min.y >= -0.01 && r.max.x <= ART.x + 0.01 && r.max.y <= ART.y + 0.01, "{r:?}");
            assert!((r.width() / r.height() - size.x / size.y).abs() < 0.01, "{r:?}");
        }
    }
}
