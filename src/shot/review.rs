//! Optional input smoke tests for screenshot runs. Click actual rendered controls
//! by their label, send window keyboard events and verify the resulting state.
use super::*;
use crate::{settings::Settings, ui::{focus::Btn, hud::{ChatLog, HudBtn}, settings_menu::{Flag, Slide}, theme::Tip}};
use bevy::{camera::NormalizedRenderTarget, input::{ButtonState, keyboard::{Key, KeyboardInput}},
    input_focus::InputFocus, picking::pointer::{Location, PointerAction, PointerId, PointerInput},
    text::EditableText, window::PrimaryWindow};

#[derive(Resource)]
pub(super) struct Review {
    route: String,
    frame: usize,
    step: usize,
    release: Option<Vec2>,
    initial: Option<Settings>,
}

pub(super) fn install(app: &mut App, shot: &Shot) {
    let mut args = std::env::args();
    if !args.any(|a| a == "--review") { return; }
    let route = args.next().expect("missing review route");
    app.world_mut().spawn((PrimaryWindow, Window { resolution: shot.size.into(), ..default() }));
    app.insert_resource(Reviewing(true)).insert_resource(Review { route, frame: 0, step: 0, release: None, initial: None, })
        .add_systems(First, drive);
}

fn drive(mut running: ResMut<Reviewing>, mut review: ResMut<Review>, target: Option<Res<Target>>, window: Single<(Entity, &Window), With<PrimaryWindow>>,
    settings: Res<Settings>, ov: Res<Overlay>, log: Res<ChatLog>, focus: Res<InputFocus>,
    fields: Query<(Entity, &EditableText, &UiGlobalTransform)>,
    caps: Query<(&crate::ui::keyboard::Cap, &Name, &UiGlobalTransform, Option<&Children>)>, buttons: Query<(Entity, &ComputedNode, &UiGlobalTransform, Option<&Tip>, Option<&HudBtn>, Option<&Flag>, Option<&Slide>), With<Btn>>,
    children: Query<&Children>, texts: Query<&Text>, mut pointer: MessageWriter<PointerInput>,
    mut keys: MessageWriter<KeyboardInput>, mut intents: MessageWriter<Intent>) {
    let Some(target) = target else { return };
    if !running.0 { return; }
    review.frame += 1;
    if review.frame % 5 != 0 { return; }
    let mut send = |position, action| { pointer.write(PointerInput::new(PointerId::Mouse,
        Location { target: NormalizedRenderTarget::Image(target.0.clone().into()), position }, action)); };
    if let Some(at) = review.release.take() { send(at, PointerAction::Release(PointerButton::Primary)); return; }
    let prior = review.initial.get_or_insert_with(|| settings.clone()).clone();
    let label = |want: &str| buttons.iter().find_map(|(e,n,t,tip,hud,flag,slide)| {
        if n.size.min_element() < 1. { return None; }
        let matches = tip.is_some_and(|t| t.0 == want || (want == "Profile" && t.0.starts_with("Profile /")))
            || (want == "Chat" && hud == Some(&HudBtn::Chat))
            || (want == "Mute" && flag == Some(&Flag::Muted))
            || (want == "Master" && slide == Some(&Slide::Master))
            || children.iter_descendants(e).any(|c| texts.get(c).is_ok_and(|t| t.0 == want));
        matches.then_some(t.translation)
    });
    let actions: &[&str] = match review.route.as_str() {
        "home" => &["?closed", "Local", "Back", "?closed", "Online", "Back", "?closed",
            "Credits", "Back", "?closed"],
        "home-keys" => &["?closed", "right", "confirm", "?join", "back", "?closed"],
        // Needs CUTAWAY_KEYS=1: a mouse stands in for the finger.
        "keys" => &["Online", "Join", "?keys", "key:G", "word:GOOSE", "key:V", "key:Erase", "key:V", "word:VALVE", "key:4", "key:2", "key:7", "?code", "key:Erase", "key:Hide keyboard", "?nokeys", "field", "?keys"],
        "goose" => &["?closed", "goose", "goose", "goose", "goose", "goose", "?closed"],
        "first" => &["?first"],
        "register" => &["?first", "type:  ", "?blank", "type:Ada", "return", "?saved"],
        "restart" => &["?saved", "Profile", "?edit", "Cancel", "?saved"],
        "edit" => &["?saved", "Profile", "?edit", "type: Bell", "Save name", "?edited"],
        "edited" => &["?edited"],
        "settings" => &["Settings", "Mute", "?muted", "Mute", "Master", "?volume", "Gameplay", "Controls", "Audio", "Close settings", "?closed", "Settings", "?settings"],
        "chat" | "replies" => &["Chat", "receive", "field", "type:I found the key.", "Send", "field",
            "type:The clock is ready.", "return", "Quick replies", "Got it!", "?sent", "receive2", "?chat"],
        "scenery" => &["Hide results", "?hidden"],
        "victory" => &["Hide results", "?hidden", "Show results", "?shown"],
        "finish" => &["Main menu", "?closed"],
        other => panic!("unknown review route {other}"),
    };
    let Some(&action) = actions.get(review.step) else {
        send(Vec2::ONE, PointerAction::Move { delta: Vec2::ONE });
        println!("REVIEW OK {}", review.route);
        running.0 = false;
        return;
    };
    review.step += 1;
    println!("Review {action}");
    match action {
        "?first" => assert!(settings.username.is_empty() && label("Continue").is_some() && fields.single().is_ok()),
        "?blank" => assert!(settings.username.is_empty() && label("Continue").is_some()),
        "?saved" => assert!(settings.username == "Ada" && label("Local").is_some() && fields.is_empty()),
        "?edited" => assert!(settings.username == "Ada Bell" && label("Local").is_some()),
        "?edit" => assert_eq!(fields.single().unwrap().1.value().to_string(), "Ada"),
        "?settings" => assert_eq!(*ov, Overlay::Settings),
        "?closed" => assert!(label("Local").is_some() && *ov == Overlay::None),
        "?join" => assert!(label("Join").is_some()),
        "right" | "confirm" | "back" => {
            let (key_code, logical_key) = match action {
                "right" => (KeyCode::ArrowRight, Key::ArrowRight),
                "confirm" => (KeyCode::Enter, Key::Enter),
                _ => (KeyCode::Escape, Key::Escape),
            };
            for state in [ButtonState::Pressed, ButtonState::Released] {
                keys.write(KeyboardInput { key_code, logical_key: logical_key.clone(), state, text: None, repeat: false, window: window.0 });
            }
        }
        "?keys" => assert!(!caps.is_empty()),
        "?nokeys" => assert!(caps.is_empty() && fields.single().unwrap().1.value().to_string() == "GOOSE-VALVE-42"),
        "?code" => assert_eq!(fields.single().unwrap().1.value().to_string(), "GOOSE-VALVE-427"),
        "?muted" => assert_ne!(settings.muted, prior.muted),
        "?volume" => assert!((settings.master - 0.5).abs() < 0.06),
        "?hidden" => assert!(label("Show results").is_some() && label("Main menu").is_none()),
        "?shown" => assert!(label("Main menu").is_some() && label("Hide results").is_some()),
        "?sent" => {
            assert_eq!(log.lines.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(),
                ["Can you see the clock?", "I found the key.", "The clock is ready.", "Got it!"]);
            assert!(fields.single().unwrap().1.value().to_string().is_empty());
        }
        "?chat" if review.route == "chat" => assert_eq!(log.lines.len(), 5),
        "receive" | "receive2" => { intents.write(Intent { era: Era::Archivist, action: Action::Chat(
            if action == "receive" { "Can you see the clock?" } else { "Pull the lever on three." }.into()) }); }
        a if a.starts_with("type:") || a == "return" => {
            assert_eq!(focus.get(), Some(fields.single().unwrap().0));
            for c in a.strip_prefix("type:").unwrap_or("\r").chars() {
                let (key_code, logical_key) = if c == '\r' { (KeyCode::Enter, Key::Enter) }
                    else { (KeyCode::KeyX, Key::Character(c.to_string().into())) };
                for state in [ButtonState::Pressed, ButtonState::Released] {
                    keys.write(KeyboardInput { key_code, logical_key: logical_key.clone(), state, text: Some(c.to_string().into()), repeat: false, window: window.0 });
                }
            }
        }
        _ => {
            let at = match action {
                // Where the painting fills the window exactly, as at 844x390.
                "goose" => vec2(0.8, 0.7) * window.1.size(),
                a if a.starts_with("key:") => caps.iter().find(|c| c.1.as_str() == &a[4..]).unwrap_or_else(|| panic!("no {a}")).2.translation,
                a if a.starts_with("word:") => caps.iter().find(|c| matches!(c.0, crate::ui::keyboard::Cap::Word(_)) && c.3.is_some_and(|k| k.iter().any(|k| texts.get(k).is_ok_and(|t| t.0 == a[5..])))).unwrap_or_else(|| panic!("no {a}")).2.translation,
                "field" => fields.single().unwrap().2.translation,
                "?chat" => label("Quick replies").unwrap(),
                "Gameplay" => label("Gameplay").or_else(|| label("Play")).unwrap(),
                a => label(a).unwrap_or_else(|| panic!("No visible control for {a}")),
            };
            send(at, PointerAction::Move { delta: Vec2::ONE });
            send(at, PointerAction::Press(PointerButton::Primary));
            review.release = Some(at);
        }
    }
}
