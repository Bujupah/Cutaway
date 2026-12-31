//! Plays the game through its real input path: moves the pointer, clicks props and panel buttons, types codes, presses Tab.
//! `Cutaway --playtest [--seed N] [--chapter study|tower|obs] [--menu] [--compact]`
//! `--online host` opens a room on the game server and prints its code; `--online CODE` joins it. Each bot plays its own era (headless). Exits with an error if anything cannot be reached.
use crate::{bridge::{camera::MainCam, input::Mouse, interact::{Hover, Overlaid}}, core::*, kit::PropTag, sim::*, ui::panel::Choice};
use bevy::{app::ScheduleRunnerPlugin, camera::{NormalizedRenderTarget, RenderTarget, primitives::Aabb}, input::{ButtonState, keyboard::{Key, KeyboardInput}, mouse::MouseButtonInput}, picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput}, prelude::*, render::render_resource::TextureFormat, time::TimeUpdateStrategy, window::ExitCondition, winit::WinitPlugin};
use std::time::Duration;
use web_time::Instant;
use crate::{bridge::camera::CamRig, ui::hud::HudBtn};

const PHONE: (u32, u32) = (844, 390);
fn arg(k: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned() }
pub fn wanted() -> bool {
    if cfg!(target_arch = "wasm32") { false } else { std::env::args().any(|a| a == "--playtest") }
}
fn online_run() -> bool { arg("--online").is_some() }
pub fn add(app: &mut App) {
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(33)))
        .add_systems(PostStartup, setup).add_systems(First, (
            front_door.run_if(in_state(AppState::Menu).or_else(in_state(AppState::Intro))),
            play.run_if(not(in_state(AppState::Menu).or_else(in_state(AppState::Intro)))).run_if(ready_for_input),
            cursor,
        ).chain());
}

// The headless loop can run many frames in one network round trip. Wait for
// the server to apply our click before asking the solver for another move.
fn ready_for_input(
    session: Res<Session>,
    mut sent: MessageReader<Intent>,
    mut applied: MessageReader<Authoritative>,
    mut reset: MessageReader<GameReset>,
    mut pending: Local<Option<(Action, Instant)>>,
) -> bool {
    if session.mode != Mode::Join { return true; }
    if let Some(intent) = sent.read().last() {
        *pending = Some((intent.action.clone(), Instant::now()));
    }
    if let Some((action, since)) = pending.as_ref() {
        let confirmed = applied.read().any(|a| a.0.era == session.era && a.0.action == *action);
        if !confirmed && reset.is_empty() && since.elapsed() < Duration::from_secs(5) {
            return false;
        }
        *pending = None;
    }
    applied.clear();
    reset.clear();
    true
}
#[derive(Resource)] struct Screen(Handle<Image>, Entity, (u32, u32));
#[derive(Default, Debug, Clone)] enum Step { #[default] Think, /// try candidate screen points until the prop is hovered
    Aim { id: PropId, pts: Vec<Vec2>, i: usize, hits: Vec<Vec2> }, Down { at: Vec2, ui: bool }, Up { at: Vec2, ui: bool, button: MouseButton }, Type(Vec<char>), Settle }
#[derive(Default)] struct Bot { zoom_checks: usize, step: Step, wait: u32, stuck: u32, done: usize, before: Option<Game>, small: Vec<(Era, PropId, usize, usize)>, frame: u32 }

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, cam: Query<Entity, With<MainCam>>, mut start: MessageWriter<StartGame>) {
    let size = if std::env::args().any(|a| a == "--compact") { PHONE } else { (1280, 800) };
    let img = images.add(Image::new_target_texture(size.0, size.1, TextureFormat::Rgba8UnormSrgb, None));
    for c in &cam { commands.entity(c).insert(RenderTarget::Image(img.clone().into())); }
    // Typed keys are only dispatched to text fields when a primary window exists; never shown, as there is no winit.
    let w = commands.spawn((bevy::window::PrimaryWindow, Window { resolution: size.into(), ..default() })).id();
    commands.insert_resource(Screen(img, w, size));
    let mut g = Game::new(arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(7));
    g.chapter = match arg("--chapter").as_deref() { Some("tower") => Chapter::Clocktower, Some("obs") => Chapter::Observatory, _ => Chapter::Study };
    if std::env::args().any(|a| a == "--menu") || arg("--online").is_some() { return; }
    start.write(StartGame { game: g, mode: Mode::Solo, era: Era::Curator, skip_intro: true });
}

fn play(mut b: Local<Bot>, screen: Option<Res<Screen>>, s: Res<Session>, ov: Res<Overlay>, h: Res<Hover>, mut mouse: ResMut<Mouse>, cam: Query<(&Camera, &GlobalTransform), With<MainCam>>,
    (tags, hud, rig): (Query<(Entity, &PropTag)>, Query<(&HudBtn, &UiGlobalTransform, &ComputedNode)>, Res<CamRig>), kids: Query<&Children>, parts: Query<(&Aabb, &GlobalTransform, &InheritedVisibility), Without<Overlaid>>, choices: Query<(&Choice, &UiGlobalTransform, &ComputedNode)>, (fields, focus, clock): (Query<(Entity, &bevy::text::EditableText)>, Res<bevy::input_focus::InputFocus>, Res<Time<Real>>),
    mut keys: MessageWriter<KeyboardInput>, mut btn: MessageWriter<MouseButtonInput>, mut ptr: MessageWriter<PointerInput>, mut exit: MessageWriter<AppExit>) {
    let (Some(screen), Ok((cam, gt))) = (screen, cam.single()) else { return };
    b.frame += 1;
    if b.frame < 40 { return; }
    if b.wait > 0 { b.wait -= 1; return; }
    let loc = |p: Vec2| Location { target: NormalizedRenderTarget::Image(screen.0.clone().into()), position: p };
    let mut key = |c: KeyCode, k: Key, t: Option<String>| for state in [ButtonState::Pressed, ButtonState::Released] { keys.write(KeyboardInput { key_code: c, logical_key: k.clone(), state, text: t.clone().map(Into::into), repeat: false, window: screen.1 }); };
    let mut fail = |b: &Bot, why: String| { error!("PLAYTEST FAILED after {} actions in {:?}: {why}", b.done, s.game.chapter); println!("PLAYTEST FAILED after {} actions in {:?}: {why}", b.done, s.game.chapter); exit.write(AppExit::error()); };
    let Some((era, action)) = s.game.solve() else { report(&b, &s); exit.write(AppExit::Success); return };
    if let (Some(c), Some(o)) = (arg("--chapter"), &b.before) { let _ = c; if o.chapter != s.game.chapter { report(&b, &s); exit.write(AppExit::Success); return; } }
    match std::mem::take(&mut b.step) {
        Step::Think => {
            // The offscreen image is 1:1. UI transforms already include UiScale.
            let point = |id| hud.iter().find(|(button, _, _)| **button == id)
                .map(|(_, transform, node)| (transform.translation, node.size()));
            if screen.2 == PHONE && b.before.is_none() {
                use HudBtn::*;
                let moves = [ZoomIn, ZoomOut, ZoomOut, Reset];
                let expected = [1.0, 1.1, 1.0, 1.0/1.1, 1.0][b.zoom_checks];
                let zoom = CamRig::default().height / rig.height;
                if (zoom - expected).abs() > 0.02 { return fail(&b, format!("expected {expected}x, got {zoom}x")); }
                if let Some(id) = moves.get(b.zoom_checks) {
                    let Some((at, size)) = point(*id) else { return fail(&b, format!("missing {id:?}")); };
                    if size.min_element() < 43.0 { return fail(&b, format!("small {id:?} at {size:?}")); }
                    b.zoom_checks += 1;
                    b.step = Step::Down { at, ui: true };
                    return;
                }
                println!("Compact HUD zoom and reset passed");
            }
            // Did the previous action do something?
            b.stuck += 1;
            if b.stuck > if s.mode == Mode::Solo { 120 } else { 1500 } { return fail(&b, format!("no progress; next is {era:?} {action:?}, overlay {:?}", *ov)); }
            if b.before.as_ref().is_none_or(|g| !same(g, &s.game)) { if b.before.is_some() { b.done += 1; } println!("  #{} frame {} next {era:?} {action:?} ({:.1}s)", b.done, b.frame, clock.elapsed_secs()); b.before = Some(s.game.clone()); b.stuck = 0; }
            let id = match &action { Action::Click(i) | Action::Alt(i) | Action::Button(i, _) | Action::Text(i, _) => *i, _ => return fail(&b, format!("solver wants {action:?}")) };
            if ov.open() && (s.mode == Mode::Solo || s.era == era) && (*ov != Overlay::Panel(id) || matches!(action, Action::Click(_)) || s.era != era) { key(KeyCode::Escape, Key::Escape, None); b.wait = 8; return; }
            if s.mode != Mode::Solo && s.era != era { b.wait = 2; return; }
            if s.era != era {
                if screen.2 == PHONE {
                    let Some((at, _)) = point(HudBtn::Swap) else { return fail(&b, "missing swap".into()) };
                    b.step = Step::Down { at, ui: true };
                } else {
                    key(KeyCode::Tab, Key::Tab, None);
                    b.wait = 24;
                }
                return;
            }
            if ov.open() {
                match &action {
                    Action::Button(_, n) => { let Some((_, t, _)) = choices.iter().find(|c| c.0.0 == *n) else { b.wait = 2; return }; let at = t.translation; b.step = Step::Down { at, ui: true }; }
                    Action::Text(_, t) => b.step = Step::Type(t.chars().collect()),
                    _ => {}
                }
                return;
            }
            let has = s.game.panel(era, id).is_some();
            if has && matches!(action, Action::Click(_) | Action::Alt(_)) { return fail(&b, format!("{era:?} must click {id:?}, but clicking it opens a panel")); }
            if !has && matches!(action, Action::Button(..) | Action::Text(..)) { return fail(&b, format!("{era:?} needs the panel of {id:?}, but it has none")); }
            let mut pts = vec![];
            for (root, t) in &tags { if t.era != era || t.id != id { continue; }
                for e in std::iter::once(root).chain(kids.iter_descendants(root)) { let Ok((bb, g, v)) = parts.get(e) else { continue }; if !v.get() { continue; }
                    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
                    for i in 0..8 { let q = |k: usize| if i >> k & 1 == 0 { 1.0 } else { -1.0 }; if let Ok(p) = cam.world_to_viewport(gt, g.transform_point(Vec3::from(bb.center) + Vec3::from(bb.half_extents) * vec3(q(0), q(1), q(2)))) { lo = lo.min(p); hi = hi.max(p); } }
                    if lo.x > hi.x { continue; }
                    for (x, y) in [(0.5, 0.5), (0.3, 0.3), (0.7, 0.3), (0.3, 0.7), (0.7, 0.7)] { pts.push(lo + (hi - lo) * vec2(x, y)); }
                } }
            pts.retain(|p| p.x > 0.0 && p.y > 0.0 && p.x < screen.2.0 as f32 && p.y < screen.2.1 as f32);
            if pts.is_empty() { return fail(&b, format!("{era:?} must use {id:?}, but it is not visible in the room")); }
            let step = (pts.len() / 40).max(1); let pts: Vec<_> = pts.into_iter().step_by(step).collect();
            mouse.pos = Some(pts[0]); ptr.write(PointerInput::new(PointerId::Mouse, loc(pts[0]), PointerAction::Move { delta: Vec2::ONE }));
            b.step = Step::Aim { id, pts, i: 0, hits: vec![] }; b.wait = 1;
        }
        Step::Aim { id, pts, mut i, mut hits } => {
            if h.prop.is_some_and(|p| p.1 == id) { hits.push(pts[i]); }
            i += 1;
            if i < pts.len() && hits.len() < 4 { mouse.pos = Some(pts[i]); ptr.write(PointerInput::new(PointerId::Mouse, loc(pts[i]), PointerAction::Move { delta: Vec2::ONE })); b.step = Step::Aim { id, pts, i, hits }; b.wait = 1; return; }
            let Some(at) = hits.first().copied() else { return fail(&b, format!("{era:?} cannot hit {id:?}: tried {} points near {:?}, last hover {:?}, over world {}", pts.len(), pts[0], h.prop.map(|p| p.1), mouse.world)) };
            if hits.len() * 10 < i * 3 && !b.small.iter().any(|x| x.0 == era && x.1 == id) { b.small.push((era, id, hits.len(), i)); }
            mouse.pos = Some(at); ptr.write(PointerInput::new(PointerId::Mouse, loc(at), PointerAction::Move { delta: Vec2::ONE }));
            b.step = Step::Down { at, ui: false }; b.wait = 1;
        }
        Step::Down { at, ui } => {
            let secondary = !ui && matches!(action, Action::Alt(_));
            let button = if secondary { MouseButton::Right } else { MouseButton::Left };
            let pointer = if secondary { PointerButton::Secondary } else { PointerButton::Primary };
            mouse.pos = Some(at);
            ptr.write(PointerInput::new(PointerId::Mouse, loc(at), PointerAction::Move { delta: Vec2::ONE }));
            ptr.write(PointerInput::new(PointerId::Mouse, loc(at), PointerAction::Press(pointer)));
            if !ui { btn.write(MouseButtonInput { button, state: ButtonState::Pressed, window: screen.1 }); }
            b.step = Step::Up { at, ui, button }; b.wait = 1;
        }
        Step::Up { at, ui, button } => {
            let pointer = if button == MouseButton::Right { PointerButton::Secondary } else { PointerButton::Primary };
            ptr.write(PointerInput::new(PointerId::Mouse, loc(at), PointerAction::Release(pointer)));
            if !ui { btn.write(MouseButtonInput { button, state: ButtonState::Released, window: screen.1 }); }
            b.step = Step::Settle; b.wait = if b.before.is_none() || s.era != era { 24 } else { 3 };
        }
        Step::Type(mut t) => {
            if t.is_empty() { println!("    typed, field now {:?}, focus {:?}", fields.iter().map(|f| (f.0, f.1.value().to_string())).collect::<Vec<_>>(), focus.get()); key(KeyCode::Enter, Key::Enter, None); b.step = Step::Settle; b.wait = 4; return; }
            let c = t.remove(0);
            key(KeyCode::KeyX, Key::Character(c.to_string().into()), Some(c.to_string()));
            b.step = Step::Type(t); b.wait = 1;
        }
        Step::Settle => { b.wait = 2; }
    }
}
/// `--menu`: start like a player would, by clicking through the menu and skipping the intro.
fn front_door(mut n: Local<(u32, usize)>, (mut hold, mut told, mut typed): (Local<Option<Vec2>>, Local<bool>, Local<bool>), (status, focus, fields, online_state): (Res<crate::net::NetStatus>, Res<bevy::input_focus::InputFocus>, Query<(Entity, &UiGlobalTransform, &ComputedNode), With<bevy::text::EditableText>>, Res<crate::online::Online>), state: Res<State<AppState>>, screen: Option<Res<Screen>>, btns: Query<(Entity, &UiGlobalTransform, &ComputedNode), With<crate::ui::focus::Btn>>, kids: Query<&Children>, texts: Query<&Text>, mut mouse: ResMut<Mouse>, mut ptr: MessageWriter<PointerInput>, mut keys: MessageWriter<KeyboardInput>, mut exit: MessageWriter<AppExit>) {
    let Some(screen) = screen else { return };
    n.0 += 1;
    if n.0 % 12 != 0 || n.0 < 48 { return; }
    if n.0 > if online_run() { 6000 } else { 1500 } { println!("PLAYTEST FAILED: stuck in {:?} after {} menu clicks", state.get(), n.1); exit.write(AppExit::error()); return; }
    let mut send = |at: Vec2, action| { ptr.write(PointerInput::new(PointerId::Mouse, Location { target: NormalizedRenderTarget::Image(screen.0.clone().into()), position: at }, action)); };
    if let Some(at) = hold.take() { send(at, PointerAction::Release(PointerButton::Primary)); return; }
    if *state.get() == AppState::Intro {
        for state in [ButtonState::Pressed, ButtonState::Released] { keys.write(KeyboardInput { key_code: KeyCode::Space, logical_key: Key::Space, state, text: Some(" ".into()), repeat: false, window: screen.1 }); }
        return;
    }
    let online = arg("--online");
    let route: &[&str] = match online.as_deref() { None => &["Local", "The Tuesday Protocol", "Begin"], Some("host") => &["Online", "Get a code", "Ready"], Some(_) => &["Online", "Join", "Join", "Ready"] };
    if let crate::net::NetStatus::Failed(why) = &*status { println!("PLAYTEST FAILED: {why}"); exit.write(AppExit::error()); return; }
    if let (Some("host"), crate::net::NetStatus::Room { code }) = (online.as_deref(), &*status) && !*told { *told = true; println!("ROOM {code}"); }
    let Some(want) = route.get(n.1) else {
        // Lobby buttons rebuild when a colleague arrives, so a Ready click can miss. Keep asking until the manor opens.
        let waiting = online_state.lobby.as_ref().is_some_and(|l| !l.ready[l.you as usize]);
        if online.is_some() && *state.get() == AppState::Menu && waiting {
            if let Some((_, t, _)) = btns.iter().find(|b| kids.iter_descendants(b.0).any(|k| texts.get(k).is_ok_and(|label| label.0 == "Ready"))) {
                let at = t.translation;
                mouse.pos = Some(at); *hold = Some(at);
                send(at, PointerAction::Move { delta: Vec2::ONE });
                send(at, PointerAction::Press(PointerButton::Primary));
            }
        }
        return;
    };
    if *want == "Ready" && online.as_deref() == Some("host") && !matches!(*status, crate::net::NetStatus::Connected) { return; }
    // Type the code the way a player would: click into the field first.
    if let (Some(code), "Join") = (&online, *want) && n.1 == 2 && !*typed {
        let Some((e, t, _)) = fields.iter().next() else { return };
        if focus.get() != Some(e) { let at = t.translation; mouse.pos = Some(at); *hold = Some(at); send(at, PointerAction::Move { delta: Vec2::ONE }); send(at, PointerAction::Press(PointerButton::Primary)); return; }
        for c in code.chars() { for state in [ButtonState::Pressed, ButtonState::Released] { keys.write(KeyboardInput { key_code: KeyCode::KeyX, logical_key: Key::Character(c.to_string().into()), state, text: Some(c.to_string().into()), repeat: false, window: screen.1 }); } }
        *typed = true;
        return;
    }
    let Some((_, t, _)) = btns.iter().find(|b| kids.iter_descendants(b.0).any(|k| texts.get(k).is_ok_and(|t| t.0 == *want))) else { return };
    let at = t.translation;
    println!("  menu: clicking {want:?}");
    mouse.pos = Some(at); n.1 += 1; *hold = Some(at);
    send(at, PointerAction::Move { delta: Vec2::ONE }); send(at, PointerAction::Press(PointerButton::Primary));
}
/// Move the real window cursor to where the bot points.
fn cursor(m: Res<Mouse>, mut w: Query<&mut Window>) { for mut w in &mut w { w.set_cursor_position(m.pos); } }
fn same(a: &Game, b: &Game) -> bool { let mut a = a.clone(); a.now = b.now; a.started = b.started; a == *b }
fn report(b: &Bot, s: &Session) {
    println!("PLAYTEST OK: {} actions through the real UI, now in {:?}", b.done + 1, s.game.chapter);
    for (e, id, h, n) in &b.small { println!("  hard to hit: {e:?} {id:?} ({h} of {n} points)"); }
}
