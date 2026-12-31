//! The illustrated front door. All layout measurements are in safe, scaled UI pixels.
use super::*;
use theme::Fill;

#[derive(Resource)]
pub(super) struct Art {
    pub(super) logo: Handle<Image>,
    rooms: [Handle<Image>; 2],
    /// In the order of `CASES`.
    pub(super) cases: [Handle<Image>; 6],
}

pub(super) fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Art {
        logo: assets.load("ui/wordmark.png"),
        rooms: [assets.load("ui/room-a.png"), assets.load("ui/room-b.png")],
        cases: ["tuesday", "sleeper", "gull-rock", "pigeon", "carousel", "marmalade"].map(|n| assets.load(format!("ui/case-{n}.png"))),
    });
}

fn label(s: impl Into<String>, size: f32) -> impl Bundle {
    (Pickable::IGNORE, Text::new(s), TextFont {
        font_size: FontSize::Px(size), ..default()
    }, TextColor(INK), theme::Ink(INK), TextLayout::justify(Justify::Center))
}

fn button(action: Do, name: &str, fill: Fill, node: Node) -> impl Bundle {
    (action, bevy::ui_widgets::Button, Btn::default(), theme::BtnSkin::filled(fill),
        Name::new(name.to_owned()), BorderColor::all(INK), BackgroundColor(Color::NONE), node)
}

/// Keep the same landscape behind every setup page and overlay in the menu.
pub(super) fn landscape(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let root = commands.spawn((DespawnOnExit(AppState::Menu), Pickable::IGNORE, GlobalZIndex(-1), Node {
        position_type: PositionType::Absolute, width: percent(100), height: percent(100),
        align_items: AlignItems::Center, justify_content: JustifyContent::Center,
        overflow: Overflow::clip(), ..default()
    }, BackgroundColor(theme::hex(0x92D5FE)))).id();

    // Cover the viewport. Limit stretch on either axis and crop the outer landscape.
    commands.spawn((ChildOf(root), Pickable::IGNORE, alive::Painting,
        ImageNode::new(assets.load("ui/manor.png")).with_mode(bevy::ui::widget::NodeImageMode::Stretch),
        Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100),
            min_width: vh(178), min_height: vw(46), ..default() })).with_children(|p| alive::populate(p, &mut images));
}

pub(super) fn show(commands: &mut Commands, ui: &mut Page_<'_>, art: &Art, usable: Vec2) {
    let slim = usable.y < 480.;
    let portrait = usable.x < usable.y;
    let width = (usable.x * if portrait { 0.88 } else { 0.44 })
        .min(usable.y * 0.86).clamp(1., 620.);
    let inset = if portrait { 0. } else { (usable.x * 0.25 - width / 2.).max(0.) };
    let root = commands.spawn((MenuRoot, FocusScope, Node {
        position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default()
    })).id();
    let safe = commands.spawn((ChildOf(root), crate::ui::safe_area::SafePad::default(),
        Node { width: percent(100), height: percent(100), ..default() })).id();
    let stage = commands.spawn((ChildOf(safe), Node {
        width: percent(100), height: percent(100), align_items: AlignItems::Center,
        justify_content: if portrait { JustifyContent::Center } else { JustifyContent::FlexStart }, ..default()
    })).id();

    let gap = (width * 0.04).clamp(10., 22.);
    let compact = slim && (ui.m.save.is_some() || ui.set.text_scale > 1.25);
    commands.spawn((ChildOf(stage), Body, ScrollArea, theme::Thumbed(INK), Node {
        margin: UiRect::left(px(inset)), width: px(width),
        max_height: percent(100), min_height: px(0),
        padding: UiRect::axes(px(8), px(12)),
        flex_direction: FlexDirection::Column, align_items: AlignItems::Center,
        row_gap: px(if compact { 6. } else { gap * 0.65 }),
        overflow: Overflow::scroll_y(), ..default()
    })).with_children(|p| {
        let scale = ui.set.text_scale.clamp(0.8, 2.);
        let logo = width.min(usable.y * if compact { 0.78 } else { 1.18 });
        p.spawn((Pickable::IGNORE, ImageNode::new(art.logo.clone()), Node {
            width: px(logo), height: px(logo * 0.275), flex_shrink: 0., ..default()
        }));
        if !compact && width > 305. * scale && !ui.set.high_contrast {
            p.spawn((theme::DisplayFace, label("Two Eras. One Brain Cell.", width * 0.052 * scale),
                Node { flex_shrink: 0., margin: UiRect::bottom(px(gap * 0.5)), ..default() }));
        }
        let detail = (width * 0.04).clamp(15., 22.) * scale;
        if let NetStatus::Failed(reason) = ui.status {
            p.spawn((Node { padding: px(9).all(), border_radius: BorderRadius::all(px(14)),
                flex_shrink: 0., ..default() }, BackgroundColor(theme::hex(0xFFF9E9))))
                .with_child(label(reason, detail));
        }
        if let Some(save) = &ui.m.save {
            let mode = if save.online { "online" } else { "solo" };
            let name = format!("Continue {mode} / {}", chapter_name(save.game.chapter));
            let mut b = p.spawn((button(Do::Continue, &name, Fill::Gold, Node {
                width: percent(100), min_height: px(50), border_radius: BorderRadius::MAX,
                padding: UiRect::axes(px(8), px(4)), ..theme::btn_node()
            }), theme::Tip(name.clone())));
            ui.first = Some(b.id());
            let visible = if slim { format!("Continue {mode}") } else { name };
            b.with_child(label(visible, detail));
        }
        let thumb = (width * 0.34).min(usable.y * if compact { 0.21 } else { 0.30 });
        let title_size = (width * 0.066).clamp(21., 38.) * scale;
        let local = if ui.m.save.is_some() { Fill::Sky } else { Fill::Gold };
        p.spawn(Node { width: percent(100), ..theme::grid(2, gap) }).with_children(|p| {
            for (i, page, title, caption, fill) in [
                (0, Page::Cases, "Local", "Play solo", local),
                (1, Page::Online, "Online", "Play together", Fill::Cream),
            ] {
                let act = Do::Page(page);
                let mut tile = p.spawn(button(act, title, fill, Node {
                    flex_direction: FlexDirection::Column, row_gap: px(1),
                    padding: UiRect::axes(px(4), px(if slim { 7. } else { 14. })),
                    border: px(if slim { 2 } else { 3 }).all(),
                    border_radius: BorderRadius::all(px((width * 0.065).clamp(18., 36.))),
                    ..theme::btn_node()
                }));
                ui.first.get_or_insert(tile.id());
                if ui.m.last == Some(act) { ui.again = Some(tile.id()); }
                tile.with_children(|p| {
                    p.spawn((Pickable::IGNORE, ImageNode::new(art.rooms[i].clone()),
                        Node { width: px(thumb), height: px(thumb * 440. / 480.), ..default() }));
                    p.spawn((theme::DisplayFace, label(title, title_size.min((width - gap - 40.) / 7.6).max(1.))));
                    if width > 250. * scale && !compact {
                        p.spawn(label(caption, detail));
                    }
                });
            }
        });
    });

    let space = if slim { 10. } else { 22. };
    commands.spawn((ChildOf(stage), Node {
        position_type: PositionType::Absolute, top: px(space), right: px(space),
        column_gap: px(if slim { 8. } else { 12. }), ..default()
    })).with_children(|p| toolbar(p, ui, slim));
}

fn toolbar(p: P, ui: &mut Page_<'_>, slim: bool) {
    let size = if slim { 50. } else { 54. };
    for (image, tip, act) in [
        (ui.icons.1.profile.clone(), format!("Profile / {}", settings::display_name(ui.set)), Do::Page(Page::Name)),
        (ui.icons.get(Glyph::Gear), "Settings".into(), Do::Open(Show::Settings)),
        (ui.icons.get(Glyph::Book), "Credits".into(), Do::Open(Show::Credits)),
        #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
        (ui.icons.1.power.clone(), "Quit".into(), Do::Quit),
    ] {
        let mut tool = p.spawn((button(act, &tip, Fill::Cream, Node {
            width: px(size), height: px(size), padding: UiRect::ZERO,
            border_radius: BorderRadius::MAX, ..theme::btn_node()
        }), theme::Tip(tip)));
        if ui.m.last == Some(act) { ui.again = Some(tool.id()); }
        tool.with_child((Pickable::IGNORE, ImageNode::new(image), theme::Ink(INK),
            Node { width: px(28), height: px(28), ..default() }));
    }
}
