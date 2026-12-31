//! Small life on the painted front page: clouds, chimney smoke, petals, butterflies, and a goose with opinions.
//! Everything is placed in fractions of the painting, so it stays on its chimney at any window size.
use super::*;
use crate::{audio::PlaySfx, sim::Sfx};

/// Painting that the others are placed on.
#[derive(Component)] pub(super) struct Painting;
#[derive(Component, Clone, Copy, Debug)]
pub(super) enum Life { /// drifting: height, size, speed
    Cloud { y: f32, size: f32, speed: f32 }, /// from a chimney
    Smoke(Vec2), /// colour is the node's own
    Petal, /// around a flower bed
    Butterfly(Vec2), /// one flap of it, -1 or 1
    Wing(f32), /// from an insulted goose, by age
    Feather(f32) }
/// Personal offset in time.
#[derive(Component)] pub(super) struct Phase(f32);
#[derive(Component)] pub(super) struct Goose;
#[derive(Component)] pub(super) struct Speech(f32);
#[derive(Resource, Default)] pub(super) struct Honks(u32);

const CHIMNEYS: [Vec2; 2] = [vec2(0.668, 0.235), vec2(0.918, 0.235)];
const GOOSE: Rect = Rect { min: vec2(0.74, 0.49), max: vec2(0.88, 0.9) };

/// Called while the landscape is spawned.
pub(super) fn populate(p: &mut ChildSpawnerCommands, images: &mut Assets<Image>) {
    let cloud = images.add(crate::bridge::look::cloud());
    let free = |w: Val, h: Val| Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: w, height: h, ..default() };
    let mut seed = 11u32;
    let mut rnd = || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / (1u32 << 24) as f32 };
    for (y, size, speed, phase) in [(0.06, 0.17, 0.006, 10.), (0.2, 0.24, 0.0045, 90.), (0.33, 0.13, 0.008, 60.)] {
        p.spawn((Life::Cloud { y, size, speed }, Phase(phase), Pickable::IGNORE, ImageNode::new(cloud.clone()), UiTransform::default(), Node { aspect_ratio: Some(2.), ..free(percent(size * 100.), Val::Auto) }));
    }
    for c in CHIMNEYS { for i in 0..5 {
        p.spawn((Life::Smoke(c), Phase(i as f32 / 5.), Pickable::IGNORE, UiTransform::default(), BackgroundColor(Color::WHITE), Node { border_radius: BorderRadius::MAX, aspect_ratio: Some(1.), ..free(percent(2.), Val::Auto) }));
    } }
    for i in 0..14 {
        let size = 5. + 5. * rnd();
        p.spawn((Life::Petal, Phase(rnd() * 100.), Pickable::IGNORE, UiTransform::default(), BackgroundColor(theme::hex([0xFFC2CF, 0xFFFFFF, 0xFFE07A][i % 3])),
            Node { border_radius: BorderRadius::new(px(size), px(1), px(size), px(1)), ..free(px(size), px(size * 0.75)) }));
    }
    for (i, home) in [vec2(0.6, 0.72), vec2(0.93, 0.76), vec2(0.14, 0.82)].into_iter().enumerate() {
        p.spawn((Life::Butterfly(home), Phase(i as f32 * 17.), Pickable::IGNORE, UiTransform::default(), free(px(0), px(0)))).with_children(|p| for side in [-1., 1.] {
            p.spawn((Life::Wing(side), Phase(i as f32 * 0.4), Pickable::IGNORE, UiTransform::default(), BackgroundColor(theme::hex([0xFF9F43, 0x6EC6F5, 0xFFD84D][i])), BorderColor::all(INK),
                Node { left: px(if side < 0. { -9. } else { 0. }), border: px(1).all(), border_radius: BorderRadius::new(px(8), px(8), px(4), px(4)), ..free(px(9), px(11)) }));
        });
    }
    // In front of the menu's empty space, but only on the front page.
    p.spawn((Goose, GlobalZIndex(1), Node { left: percent(GOOSE.min.x * 100.), top: percent(GOOSE.min.y * 100.), display: Display::None, ..free(percent(GOOSE.width() * 100.), percent(GOOSE.height() * 100.)) }))
        .observe(honk);
}

fn remark(n: u32) -> &'static str {
    if n % 20 == 0 { return "Grievance filed. In triplicate."; }
    if n % 5 == 0 { return "Please stop. I'm on the payroll."; }
    ["Honk!", "Honk honk!", "Honk?", "HONK."][(n as usize - 1) % 4]
}
fn honk(ev: On<PointerClick>, mut honks: ResMut<Honks>, old: Query<Entity, With<Speech>>, mut sfx: MessageWriter<PlaySfx>, set: Res<Settings>, mut commands: Commands) {
    honks.0 += 1;
    sfx.write(PlaySfx(Sfx::Honk));
    for e in &old { commands.entity(e).despawn(); }
    commands.entity(ev.event_target()).with_children(|p| {
        p.spawn((Speech(0.), theme::PopIn::default(), Pickable::IGNORE, Node { position_type: PositionType::Absolute, right: percent(88), top: percent(-14), width: px(if remark(honks.0).len() > 12 { 215 } else { 140 }), justify_content: JustifyContent::Center, padding: UiRect::axes(px(14), px(7)),
            border: px(2.5).all(), border_radius: BorderRadius::new(px(20), px(20), px(3), px(20)), ..default() }, BorderColor::all(INK), BackgroundColor(theme::PAPER)))
            .with_child((Pickable::IGNORE, theme::heading(remark(honks.0), 0.95, INK), TextLayout::justify(Justify::Center)));
        if set.reduce_motion { return; }
        for i in 0..7 {
            p.spawn((Life::Feather(0.), Phase(i as f32), Pickable::IGNORE, UiTransform::default(), BackgroundColor(Color::WHITE), BorderColor::all(INK.with_alpha(0.5)),
                Node { position_type: PositionType::Absolute, left: percent(60), top: percent(50), width: px(13), height: px(6), border: px(1).all(), border_radius: BorderRadius::new(px(9), px(1), px(9), px(1)), ..default() }));
        }
    });
}

/// 0 at both ends of 0..1, 1 in between.
fn fade(t: f32, edge: f32) -> f32 { (t.min(1. - t) / edge).clamp(0., 1.) }

pub(super) fn live(time: Res<Time<Real>>, set: Res<Settings>, m: Res<Menu>, layout: Res<theme::Layout>, art: Query<&ComputedNode, With<Painting>>, mut goose: Query<&mut Node, With<Goose>>, mut speech: Query<(Entity, &mut Speech)>,
    mut q: Query<(Entity, &mut Life, &Phase, &mut UiTransform, Option<&mut BackgroundColor>, Option<&mut ImageNode>)>, mut commands: Commands) {
    let show = if m.page == Page::Main && !layout.narrow { Display::Flex } else { Display::None };
    for mut n in &mut goose { if n.display != show { n.display = show; } }
    let dt = time.delta_secs().min(0.05);
    for (e, mut s) in &mut speech { s.0 += dt; if s.0 > 2.6 { commands.entity(e).despawn(); } }
    let Ok(art) = art.single() else { return };
    let size = art.size * art.inverse_scale_factor;
    let quiet = set.reduce_motion || set.high_contrast;
    let t = if set.reduce_motion { 0. } else { time.elapsed_secs() };
    let at = |p: Vec2| Val2::px(p.x * size.x, p.y * size.y);
    for (e, mut life, phase, mut tr, bg, image) in &mut q {
        let ph = phase.0;
        let tint = |a: f32| if let Some(mut bg) = bg { bg.0 = bg.0.with_alpha(a); };
        match &mut *life {
            Life::Cloud { y, size, speed } => {
                // Across the open sky, gone before the tower.
                let k = ((t + ph) * *speed).fract();
                tr.translation = at(vec2(-*size + k * (0.6 + *size * 0.5), *y));
                if let Some(mut i) = image { i.color = Color::WHITE.with_alpha(if set.high_contrast { 0. } else { 0.85 * fade(k, 0.2) }); }
            }
            Life::Smoke(from) => {
                let k = (t * 0.16 + ph).fract();
                tr.translation = at(*from + vec2(-0.01 + 0.035 * k * k + 0.004 * (t + ph * 9.).sin(), -0.03 - 0.15 * k));
                tr.scale = Vec2::splat(0.35 + 1.1 * k);
                tint(if quiet { 0. } else { 0.55 * fade(k, 0.35) });
            }
            Life::Petal => {
                let k = ((t + ph) * 0.035).fract();
                let lane = (ph * 7.31).fract();
                tr.translation = at(vec2(lane * 1.3 - 0.35 + 0.4 * k + 0.02 * (t * 0.9 + ph).sin(), -0.03 + 1.05 * k));
                tr.rotation = Rot2::radians(t * 0.8 + ph + (t + ph).sin());
                tr.scale = vec2(1., 0.55 + 0.45 * (t * 1.7 + ph).cos());
                tint(if quiet { 0. } else { 0.9 * fade(k, 0.12) });
            }
            Life::Butterfly(home) => {
                let a = t * 0.5 + ph;
                tr.translation = at(*home + vec2(0.05 * a.sin() + 0.012 * (a * 3.7).sin(), 0.05 * (a * 1.6).sin() + 0.012 * (a * 5.3).cos()));
                tr.rotation = Rot2::radians(0.35 * (a * 1.3).cos());
            }
            Life::Wing(side) => {
                let open = 0.25 + 0.75 * (t * 9. + ph).sin().abs();
                tr.scale = vec2(open, 1.);
                // Hinged on the body.
                tr.translation = Val2::px(-*side * 4.5 * (1. - open), 0.);
                tr.rotation = Rot2::radians(*side * 0.25);
                tint(if quiet { 0. } else { 1. });
                if quiet { commands.entity(e).insert(BorderColor::all(Color::NONE)); }
            }
            Life::Feather(age) => {
                *age += dt / 1.5;
                if *age >= 1. { commands.entity(e).despawn(); continue; }
                let dir = Rot2::radians(-0.4 - ph * 0.38) * vec2(120., 0.);
                tr.translation = Val2::px(dir.x * *age * (2. - *age), dir.y * *age * (2. - *age) + 90. * *age * *age);
                tr.rotation = Rot2::radians(ph + *age * 5.);
                tint(1. - *age * *age);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_goose_escalates() {
        assert_eq!(remark(1), "Honk!");
        assert!(remark(5).contains("payroll") && remark(20).contains("triplicate"));
        for n in 1..60 { remark(n); }
    }
}
