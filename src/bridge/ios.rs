//! iOS room controls. Bevy's pointer picking handles the menu and HUD separately.
use super::input::{Act, Controls, Mouse};
use crate::core::{AppState, Overlay};
use bevy::{
    input::gestures::PinchGesture,
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    ui_widgets::ScrollArea,
};
#[cfg(target_os = "ios")]
use bevy::window::{PrimaryWindow, RawHandleWrapper};
#[cfg(target_os = "ios")]
use raw_window_handle::RawWindowHandle;

pub fn plugin(app: &mut App) {
    #[cfg(target_os = "ios")]
    app.add_observer(attach_scene);
    app.add_observer(scroll);
}

#[cfg(target_os = "ios")]
fn attach_scene(
    event: On<Insert<RawHandleWrapper>>,
    windows: Query<&RawHandleWrapper, With<PrimaryWindow>>,
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    unsafe extern "C" {
        fn cutaway_set_game_view(view: *mut std::ffi::c_void);
    }
    let Ok(window) = windows.get(event.entity) else {
        return;
    };
    if let RawWindowHandle::UiKit(handle) = window.get_window_handle() {
        // SAFETY: winit inserts this handle on the main thread. The borrowed
        // wrapper keeps the UIView alive throughout this synchronous call.
        unsafe { cutaway_set_game_view(handle.ui_view.as_ptr()) };
    }
}

fn scroll(
    mut drag: On<PointerDrag>,
    scale: Res<UiScale>,
    mut areas: Query<(&mut ScrollPosition, &ComputedNode), With<ScrollArea>>,
) {
    if let Ok((mut offset, node)) = areas.get_mut(drag.entity) {
        let max = (node.content_size().y - node.size().y) * node.inverse_scale_factor();
        if max > 0. {
            offset.0.y = (offset.0.y - drag.delta.y / scale.0).clamp(0., max);
            drag.propagate(false);
        }
    }
}

#[derive(Default)]
pub struct Gesture {
    finger: Option<u64>,
    started: f64,
    dragged: bool,
    multiple: bool,
}

pub fn pointer(
    touches: Res<Touches>,
    mut events: MessageReader<TouchInput>,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    overlay: Res<Overlay>,
    hover: Res<HoverMap>,
    ui: Query<(), With<Node>>,
    mut gesture: Local<Gesture>,
    mut mouse: ResMut<Mouse>,
    mut controls: ResMut<Controls>,
    mut zoom: MessageWriter<PinchGesture>,
) {
    // Desktop browsers still drive the diorama with a mouse. Leave that state
    // alone until a finger actually lands.
    #[cfg(target_arch = "wasm32")]
    if touches.iter().next().is_none() && !touches.any_just_pressed() && !touches.any_just_released() {
        events.clear();
        return;
    }
    *mouse = Mouse::default();
    // Bevy retains the previous event's delta until the next touch event.
    // Holding still after a pinch must not keep zooming on idle frames.
    let moved = !events.is_empty();
    events.clear();
    if *state.get() != AppState::Playing || overlay.open() {
        *gesture = Gesture::default();
        if *state.get() == AppState::Intro && touches.any_just_pressed() {
            controls.just.insert(Act::Confirm);
        }
        return;
    }

    let over_ui = |id| {
        hover
            .get(&PointerId::Touch(id))
            .is_some_and(|hits| hits.keys().any(|e| ui.contains(*e)))
    };
    if gesture.finger.is_none() {
        let Some(first) = touches.iter_just_pressed().find(|t| !over_ui(t.id())) else {
            return;
        };
        *gesture = Gesture {
            finger: Some(first.id()),
            started: time.elapsed_secs_f64(),
            ..default()
        };
    }
    let id = gesture.finger.unwrap();
    let Some(touch) = touches.get_pressed(id).or_else(|| touches.get_released(id)) else {
        *gesture = Gesture::default();
        return;
    };
    mouse.pos = Some(touch.position());
    mouse.world = true;
    let delta = if moved { touch.delta() } else { Vec2::ZERO };
    if let Some(other) = touches.iter().find(|t| t.id() != id && !over_ui(t.id())) {
        gesture.multiple = true;
        let old = touch
            .previous_position()
            .distance(other.previous_position());
        let new = touch.position().distance(other.position());
        if moved && old > 1. && new > 1. {
            zoom.write(PinchGesture((new / old).ln() / 1.6));
        }
        mouse.pos = Some((touch.position() + other.position()) * 0.5);
        if moved { mouse.delta = (delta + other.delta()) * 0.5; }
        mouse.drag[2] = true;
    } else if !gesture.multiple {
        gesture.dragged |= touch.start_position().distance(touch.position()) > 7.;
        mouse.delta = delta;
        mouse.drag[0] = gesture.dragged;
        let held = time.elapsed_secs_f64() - gesture.started > 0.5;
        if touches.just_released(id) && !gesture.dragged && !over_ui(id) {
            mouse.click[usize::from(held)] = true;
        }
    }
    if touches.just_released(id) {
        *gesture = Gesture::default();
    }
}
