//! Focusable buttons with mouse, keyboard and gamepad support. (Owner: theme agent.)
//! Usage: spawn `theme::button(..)` (or anything with `Btn`), then react to `Pressed(entity)` messages.
//! Arrows, d-pad and stick move between `Btn`s (and text fields) by screen position inside the topmost `FocusScope`.
//! Without a visible `FocusScope`, directions and Confirm are left to the 3D world.
use super::theme::Look;
use crate::{bridge::input::{Act, Controls}, core::{Flow, OverlayStack}};
use bevy::{input_focus::{FocusCause, InputFocus}, picking::hover::Hovered, prelude::*, text::EditableText, ui::ComputedStackIndex, ui_widgets::{ScrollArea, ScrollIntoView}};
/// Any clickable UI element.
#[derive(Component, Default, Clone, Debug)] #[require(Hovered)] pub struct Btn { pub disabled: bool, /// drawn as selected
    pub on: bool }
/// This Btn was clicked, or activated with Enter / gamepad South while focused.
#[derive(Message, Clone, Copy, Debug)] pub struct Pressed(pub Entity);
/// Entity that currently has keyboard/gamepad focus. May be set directly.
#[derive(Resource, Default)] pub struct Focus(pub Option<Entity>);
/// Whether to draw the focus ring: true after keyboard or gamepad navigation, false after a mouse press.
#[derive(Resource, Default)] pub struct FocusVisible(pub bool);
/// Put on an overlay root: focus stays inside the topmost FocusScope.
#[derive(Component, Default, Clone, Copy, Debug)] pub struct FocusScope;
/// Preferred first focus of its scope.
#[derive(Component, Default, Clone, Copy, Debug)] pub struct FocusFirst;
/// Never picked as first focus while there is something else (close buttons).
#[derive(Component, Default, Clone, Copy, Debug)] pub struct FocusLast;
/// Left/Right belong to this Btn while it is focused (sliders): read them from `Controls`.
#[derive(Component, Default, Clone, Copy, Debug)] pub struct GrabX;
/// True while a text field has the keyboard. `Controls` is emptied then; anything reading raw keys must check this.
#[derive(Resource, Default)] pub struct Typing(pub bool);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Navigate;

pub fn plugin(app: &mut App) {
    app.add_message::<Pressed>().init_resource::<Focus>().init_resource::<FocusVisible>().init_resource::<Typing>().add_observer(click).add_observer(hide_ring)
        .add_systems(Update, ((typing, navigate.in_set(Navigate)).chain().before(Flow::Input), (scrollable, ring).after(Flow::React)));
}
fn click(ev: On<PointerClick>, touches: Res<Touches>, q: Query<&Btn>, mut focus: ResMut<Focus>, mut out: MessageWriter<Pressed>) {
    // Releasing a scroll over the button where it began isn't a tap.
    if let bevy::picking::pointer::PointerId::Touch(id) = ev.pointer.id
        && let Some(t) = touches.get_released(id)
        && t.distance().length() > 7.0 { return; }
    if ev.button == PointerButton::Primary && let Ok(b) = q.get(ev.entity) && !b.disabled { focus.0 = Some(ev.entity); out.write(Pressed(ev.entity)); }
}
fn hide_ring(_: On<PointerPress>, mut v: ResMut<FocusVisible>) { v.0 = false; }
/// Everything that scrolls also follows the wheel and trackpad.
fn scrollable(q: Query<(Entity, &Node), (Added<Node>, Without<ScrollArea>)>, mut commands: Commands) { for (e, n) in &q { if n.overflow.y == OverflowAxis::Scroll { commands.entity(e).try_insert(ScrollArea); } } }

fn typing(f: Res<InputFocus>, q: Query<(), With<EditableText>>, keys: Res<ButtonInput<KeyCode>>, mut t: ResMut<Typing>, mut c: ResMut<Controls>) {
    t.0 = f.get().is_some_and(|e| q.contains(e));
    // Without a key down, whatever is in Controls came from a gamepad and stays.
    if !t.0 || keys.get_pressed().next().is_none() { return; }
    let keep = |c: &std::collections::HashSet<Act>| c.iter().copied().filter(|a| match a { Act::Back => keys.just_pressed(KeyCode::Escape), Act::Up => keys.pressed(KeyCode::ArrowUp), Act::Down => keys.pressed(KeyCode::ArrowDown), _ => false }).collect();
    c.just = keep(&c.just);
    c.held = keep(&c.held);
}

/// Best candidate from `from` towards `dir` (any of 8 directions, y down).
fn step(from: Rect, dir: Vec2, all: &[(Entity, Rect)]) -> Option<Entity> {
    let c = from.center();
    let gap = |a0: f32, a1: f32, b0: f32, b1: f32| (b0 - a1).max(a0 - b1).max(0.0);
    let score = |r: &Rect| {
        let d = r.center() - c;
        if dir.x != 0.0 && dir.y != 0.0 { let cos = d.normalize_or_zero().dot(dir.normalize()); return (cos > 0.8).then(|| d.length() / cos.powi(2)); }
        let (ahead, near, side, off) = if dir.x != 0.0 { (d.x * dir.x, gap(from.min.x, from.max.x, r.min.x, r.max.x), gap(from.min.y, from.max.y, r.min.y, r.max.y), d.y.abs()) } else { (d.y * dir.y, gap(from.min.y, from.max.y, r.min.y, r.max.y), gap(from.min.x, from.max.x, r.min.x, r.max.x), d.x.abs()) };
        // Items beside the current one do not count as above or below it.
        let half = if dir.x != 0.0 { from.width().min(r.width()) } else { from.height().min(r.height()) } * 0.5;
        (ahead > half.max(1.0) && (dir.x == 0.0 || side <= near)).then(|| near + 3.0 * side + 0.3 * off)
    };
    all.iter().filter_map(|(e, r)| score(r).map(|s| (*e, s))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| a.0)
}

#[derive(Default)] struct Nav { scope: Option<Entity>, last: Rect, past: Vec<(Entity, Entity)>, hold: f32 }
type Spot<'a> = (Entity, Option<&'a Btn>, &'a ComputedNode, &'a UiGlobalTransform, &'a InheritedVisibility, Has<FocusFirst>, Has<FocusLast>);
fn navigate(time: Res<Time<Real>>, mut c: ResMut<Controls>, mut focus: ResMut<Focus>, mut vis: ResMut<FocusVisible>, mut input: ResMut<InputFocus>, mut out: MessageWriter<Pressed>, mut commands: Commands, mut nav: Local<Nav>, mut stack: ResMut<OverlayStack>,
    scopes: Query<(Entity, &ComputedNode, &InheritedVisibility, Option<&ComputedStackIndex>), With<FocusScope>>, zs: Query<&GlobalZIndex>, parents: Query<&ChildOf>, q: Query<Spot, Or<(With<Btn>, With<EditableText>)>>, fields: Query<(), With<EditableText>>, grab: Query<(), With<GrabX>>) {
    let z = |e: Entity| std::iter::once(e).chain(parents.iter_ancestors(e)).find_map(|a| zs.get(a).ok()).map_or(0, |z| z.0);
    let Some(scope) = scopes.iter().filter(|s| s.2.get()).max_by_key(|s| (z(s.0), s.3.map_or(0, |i| i.0), s.0)).filter(|s| s.1.size.x > 0.0) .map(|s| s.0) else {
        if scopes.is_empty() { nav.scope = None; if focus.0.is_some() { focus.0 = None; } }
        return;
    };
    let inside = |e: Entity| e == scope || parents.iter_ancestors(e).any(|a| a == scope);
    let mut spots: Vec<_> = q.iter().filter(|s| s.2.size.x > 0.0 && s.4.get() && s.1.is_none_or(|b| !b.disabled) && inside(s.0)
        && !(s.1.is_none() && parents.get(s.0).is_ok_and(|p| q.get(p.parent()).is_ok_and(|parent| parent.1.is_some())))).map(|s| (s.0, Rect::from_center_size(s.3.translation, s.2.size), s.5, s.6)).collect();
    if spots.is_empty() { return; }
    spots.sort_by(|a, b| (a.3, !a.2, (a.1.min.y / 12.0) as i32).cmp(&(b.3, !b.2, (b.1.min.y / 12.0) as i32)).then(a.1.min.x.total_cmp(&b.1.min.x)));
    let all: Vec<(Entity, Rect)> = spots.iter().map(|s| (s.0, s.1)).collect();
    if let Some(i) = stack.restore {
        if let Some(&(e, _)) = all.get(i.min(all.len().saturating_sub(1))) {
            focus.0 = Some(e);
            stack.restore = None;
        }
    }
    if let Some(f) = input.get().filter(|f| fields.contains(*f) && inside(*f)) {
        focus.0 = std::iter::once(f).chain(parents.iter_ancestors(f)).find(|e| all.iter().any(|a| a.0 == *e));
    }

    // Keep focus alive: same entity, else what this scope had before, else the nearest to where focus was.
    let known = focus.0.filter(|f| all.iter().any(|a| a.0 == *f)).and_then(|f| q.get(f).ok());
    let fresh = nav.scope != Some(scope);
    nav.scope = Some(scope);
    nav.past.retain(|p| scopes.contains(p.0));
    let mut moved = false;
    if known.is_none() {
        let back = nav.past.iter().find(|p| p.0 == scope).map(|p| p.1).filter(|e| all.iter().any(|a| a.0 == *e));
        let near = || all.iter().min_by(|a, b| a.1.center().distance(nav.last.center()).total_cmp(&b.1.center().distance(nav.last.center()))).map(|a| a.0);
        let pick = if fresh { back.or(Some(all[0].0)) } else { near() };
        if focus.0 != pick { focus.0 = pick; moved = pick.is_some(); }
    }

    // Directions, with repeat while held.
    let axis = |a: Act, b: Act| (c.held(b) || c.just(b)) as i32 as f32 - (c.held(a) || c.just(a)) as i32 as f32;
    let mut dir = vec2(axis(Act::Left, Act::Right), axis(Act::Up, Act::Down));
    let tap = [Act::Up, Act::Down, Act::Left, Act::Right].iter().any(|a| c.just(*a));
    if focus.0.is_some_and(|f| grab.contains(f)) { dir.x = 0.0; } else { for a in [Act::Left, Act::Right] { c.just.remove(&a); c.held.remove(&a); } }
    for a in [Act::Up, Act::Down] { c.just.remove(&a); c.held.remove(&a); }
    let mut go = false;
    if dir == Vec2::ZERO { nav.hold = 0.0; } else if tap { nav.hold = -0.38; go = true; } else { nav.hold += time.delta_secs().min(0.05); if nav.hold > 0.0 { nav.hold = -0.1; go = true; } }
    if go {
        vis.0 = true;
        let from = focus.0.and_then(|f| q.get(f).ok()).map(|s| Rect::from_center_size(s.3.translation, s.2.size));
        let next = match from {
            None => Some(all[0].0),
            Some(r) => step(r, dir, &all).or_else(|| (dir.x != 0.0 && dir.y != 0.0).then(|| step(r, vec2(0.0, dir.y), &all).or_else(|| step(r, vec2(dir.x, 0.0), &all))).flatten())
                // A fresh tap at the end of a column wraps round.
                .or_else(|| (tap && dir.x == 0.0).then(|| all.iter().filter(|a| a.1.max.x > r.min.x && a.1.min.x < r.max.x).min_by(|a, b| (a.1.center().y * dir.y).total_cmp(&(b.1.center().y * dir.y))).map(|a| a.0)).flatten()),
        };
        if next.is_some() && next != focus.0 { focus.0 = next; moved = true; }
    }
    if c.just(Act::Confirm) {
        c.just.remove(&Act::Confirm);
        match focus.0 {
            None => { vis.0 = true; focus.0 = Some(all[0].0); moved = true; }
            Some(f) if fields.contains(f) => input.set(f, FocusCause::Navigated),
            Some(f) => if q.get(f).is_ok_and(|s| s.1.is_some_and(|b| !b.disabled)) { out.write(Pressed(f)); }
        }
    }
    let Some(f) = focus.0 else { return };
    if let Ok(s) = q.get(f) { nav.last = Rect::from_center_size(s.3.translation, s.2.size); }
    nav.past.retain(|p| p.0 != scope);
    nav.past.push((scope, f));
    stack.remember_focus(all.iter().position(|a| a.0 == f));
    if moved && vis.0 {
        commands.trigger(ScrollIntoView { entity: f });
        if fields.contains(f) { input.set(f, FocusCause::Navigated); } else if input.get().is_some_and(|i| fields.contains(i)) { input.clear(); }
    }
}

/// The ring settles onto the focused item. A dark halo from the button skin keeps it visible on any background.
fn ring(time: Res<Time<Real>>, l: Res<Look>, focus: Res<Focus>, vis: Res<FocusVisible>, q: Query<(), With<Btn>>, mut commands: Commands, mut was: Local<(Option<Entity>, f32)>) {
    let want = focus.0.filter(|f| vis.0 && q.contains(*f));
    if was.0 != want {
        if let Some(o) = was.0 && let Ok(mut o) = commands.get_entity(o) { o.try_remove::<Outline>(); }
        *was = (want, if l.still { 1.0 } else { 0.0 });
    } else if was.1 > 1.0 { return; }
    let Some(e) = want else { return };
    let k = was.1.min(1.0);
    commands.entity(e).try_insert(Outline::new(px(3), px(1.0 + 7.0 * (1.0 - k) * (1.0 - k)), if l.contrast { Color::srgb(0.0, 1.0, 1.0) } else { Color::srgb(1.0, 0.93, 0.62) }));
    was.1 = if was.1 >= 1.0 { 2.0 } else { was.1 + time.delta_secs().min(0.05) / 0.12 };
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(i: u32, x: f32, y: f32) -> (Entity, Rect) { (Entity::from_raw_u32(i).unwrap(), Rect::from_center_size(vec2(x, y), vec2(80.0, 40.0))) }
    #[test] fn grid_and_uneven_rows() {
        // 3 on top, 2 centred below (typical wrapped row)
        let a = [at(0, 0.0, 0.0), at(1, 100.0, 0.0), at(2, 200.0, 0.0), at(3, 50.0, 60.0), at(4, 150.0, 60.0)];
        let go = |i: usize, x: f32, y: f32| step(a[i].1, vec2(x, y), &a).map(|e| a.iter().position(|b| b.0 == e).unwrap());
        assert_eq!(go(0, 1.0, 0.0), Some(1)); assert_eq!(go(2, 1.0, 0.0), None); assert_eq!(go(0, 0.0, 1.0), Some(3)); assert_eq!(go(2, 0.0, 1.0), Some(4));
        assert_eq!(go(4, 0.0, -1.0).map(|i| i == 1 || i == 2), Some(true)); assert_eq!(go(1, 1.0, 1.0), Some(4)); assert_eq!(go(3, -1.0, 0.0), None);
    }
    #[test] fn tips_stay_inside() {
        let w = vec2(1280.0, 800.0);
        for c in [vec2(5.0, 5.0), vec2(1275.0, 5.0), vec2(5.0, 795.0), vec2(1275.0, 795.0), vec2(640.0, 400.0)] {
            let s = vec2(300.0, 60.0); let p = super::super::theme::place_tip(Rect::from_center_size(c, Vec2::splat(30.0)), s, w);
            assert!(p.x >= 0.0 && p.y >= 0.0 && p.x + s.x <= w.x && p.y + s.y <= w.y, "{c} {p}");
        }
    }
}
