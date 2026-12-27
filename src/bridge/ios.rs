//! iOS room controls. Bevy's pointer picking handles the menu and HUD separately.
use super::input::{Act, Controls, Mouse};
use crate::core::{AppState, Overlay};
use bevy::{
    input::gestures::PinchGesture,
    picking::{hover::HoverMap, pointer::PointerId},
    prelude::*,
    ui_widgets::ScrollArea,
    window::PrimaryWindow,
};

pub fn plugin(app: &mut App) {
    app.add_observer(scroll).add_systems(PreUpdate, fit_ui);
}

fn fit_ui(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let factor = (window.height() / 620.)
        .min(window.width() / 960.)
        .clamp(0.48, 1.2);
    if scale.0 != factor {
        scale.0 = factor;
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
    *mouse = Mouse::default();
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
    let delta = touch.position() - touch.previous_position();
    if let Some(other) = touches.iter().find(|t| t.id() != id) {
        gesture.multiple = true;
        let old = touch
            .previous_position()
            .distance(other.previous_position());
        let new = touch.position().distance(other.position());
        if old > 1. && new > 1. {
            zoom.write(PinchGesture((new / old).ln() / 1.6));
        }
        mouse.pos = Some((touch.position() + other.position()) * 0.5);
        mouse.delta = (delta + other.position() - other.previous_position()) * 0.5;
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
