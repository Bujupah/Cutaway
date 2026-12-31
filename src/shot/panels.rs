//! `--shot DIR/x.png --panels [--chapter ..]`: photograph every kind of close-up the chapter can
//! show, in both eras, and report icons out of shape, clipped text and bodies that scroll.
use super::*;
use crate::ui::{focus::Btn, theme::Thumbed};
use std::collections::BTreeMap;

struct Page { game: Game, era: Era, id: PropId, typing: bool }
#[derive(Resource)]
pub(super) struct Gallery { pages: Vec<Page>, at: usize, frame: usize, dir: std::path::PathBuf }

pub(super) fn install(app: &mut App, shot: &Shot) {
    if !std::env::args().any(|a| a == "--panels") { return; }
    let dir = std::path::Path::new(&shot.out).parent().unwrap().to_path_buf();
    app.insert_resource(Reviewing(true)).insert_resource(Gallery { pages: pages(shot.chapter), at: 0, frame: 0, dir })
        .add_systems(PreUpdate, drive);
}

fn props() -> Vec<PropId> {
    use PropId::*;
    let mut v = vec![Blueprint, Portrait, WallClock, Crow, Mirror, GrandfatherClock, CardReader, SootFlue, Printer, Terminal, WallDisplay,
        Window, BoilerPlate, Automaton, BellCard, Chalkboard, Oscilloscope, Seismograph, DomeFloor, Projector, Phone, VaultDial, VaultMonitor];
    v.extend((0..4).map(Cylinder));
    v
}

/// One example of each arrangement: the wordiest found across a few seeds of the solved campaign.
fn pages(chapter: Chapter) -> Vec<Page> {
    let mut best: BTreeMap<String, (usize, Page)> = default();
    let mut keep = |g: &Game| for era in [Era::Curator, Era::Archivist] { for id in props() {
        let Some(p) = g.panel(era, id) else { continue };
        let (mut key, mut words) = (format!("{era:?} {id:?} {}", p.title), 0);
        for i in &p.items {
            let (kind, n) = match i {
                PItem::Text(s) => ("text", s.len()), PItem::Big(s) => ("big", s.len()), PItem::Mono(s) => ("mono", s.len()),
                PItem::Glyphs(c) => ("icons", c.iter().map(|c| c.caption.len()).sum()),
                PItem::Buttons(b) => (if b.iter().any(|b| b.glyph.is_some()) { "stamps" } else { "buttons" }, b.iter().map(|b| b.label.len()).sum()),
                PItem::Graph(_) => ("graph", 0), PItem::Input { .. } => ("input", 0),
            };
            key += &format!(" {kind}");
            words += n;
        }
        if best.get(&key).is_none_or(|b| b.0 < words) { best.insert(key, (words, Page { game: g.clone(), era, id, typing: false })); }
        // The same again with the on-screen keyboard up (needs CUTAWAY_KEYS=1).
        if id == PropId::Terminal { best.insert("typing".into(), (0, Page { game: g.clone(), era, id, typing: true })); }
    } };
    for seed in 1..=12 {
        let mut g = Game::new(seed);
        let mut t = 0;
        while let Some((era, action)) = g.solve() {
            if g.chapter == chapter {
                keep(&g);
                let mut stamped = g.clone();
                for b in 0..8 { for _ in 0..=b { stamped.apply(&Stamped { t, era, action: Action::Button(PropId::Blueprint, b) }); } }
                keep(&stamped);
            }
            t += 300;
            g.apply(&Stamped { t, era, action });
        }
    }
    best.into_values().map(|b| b.1).collect()
}

fn drive(mut g: ResMut<Gallery>, target: Option<Res<Target>>, state: Res<State<AppState>>, mut s: ResMut<Session>, mut ov: ResMut<Overlay>,
    mut stack: ResMut<OverlayStack>, mut commands: Commands, mut keyboard: ResMut<crate::ui::keyboard::Keyboard>, mut focus: ResMut<bevy::input_focus::InputFocus>,
    fields: Query<Entity, With<bevy::text::EditableText>>, mut exit: MessageWriter<AppExit>,
    icons: Query<(&ComputedNode, &InheritedVisibility), With<ImageNode>>, bodies: Query<&ComputedNode, With<Thumbed>>,
    buttons: Query<&ComputedNode, With<Btn>>, texts: Query<(&Text, &ComputedNode, &ChildOf)>, nodes: Query<&ComputedNode>) {
    let Some(target) = target else { return };
    if *state.get() != AppState::Playing { return; }
    g.frame += 1;
    // Give the room a moment to appear before the first picture.
    if g.at == 0 && g.frame < 60 { return; }
    let base = if g.at == 0 { 60 } else { 1 };
    let Some(page) = g.pages.get(g.at) else {
        if g.frame > base + 40 { exit.write(AppExit::Success); }
        return;
    };
    let name = format!("{:02}-{}-{:?}", g.at, page.era.year(), page.id).replace(['(', ')'], "");
    match g.frame - base {
        0 => { stack.pop(&mut ov); }
        3 => { s.era = page.era; s.game = page.game.clone(); }
        5 => { stack.show(&mut ov, Overlay::Panel(page.id)); }
        15 if page.typing => if let Ok(field) = fields.single() {
            keyboard.tapped = Some(field);
            focus.set(field, bevy::input_focus::FocusCause::Pressed);
        },
        45 => {
            let mut notes = vec![];
            for (n, _) in icons.iter().filter(|x| x.1.get() && x.0.size.min_element() > 0. && x.0.size.max_element() < 140.) {
                if (n.size.x - n.size.y).abs() > 1.5 { notes.push(format!("icon {:.0}x{:.0}", n.size.x, n.size.y)); }
            }
            for b in &bodies {
                let more = b.content_size.y - b.size.y;
                if more > 1. { notes.push(format!("scrolls {more:.0} of {:.0}", b.content_size.y)); }
            }
            for b in &buttons { if b.size.x > 0. && b.size.min_element() < 40. { notes.push(format!("button {:.0}x{:.0}", b.size.x, b.size.y)); } }
            for (t, n, p) in &texts {
                if let Ok(p) = nodes.get(p.0) && !t.0.is_empty() && p.size.x > 0. && n.size.x > p.size.x + 1. { notes.push(format!("wide text {:?}", t.0)); }
            }
            println!("PANEL {name}: {}", if notes.is_empty() { "ok".into() } else { notes.join(", ") });
            commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(g.dir.join(format!("{name}.png"))));
        }
        50 => { g.at += 1; g.frame = 0; }
        _ => {}
    }
}
