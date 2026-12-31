//! Device safe-area insets in logical window pixels.
//! Desktop and headless shots report zeros. iOS reads UIKit; the browser reads CSS env().
use bevy::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;

/// Insets that keep critical UI clear of notches, rounded corners and the home indicator.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeArea {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// Height of the game's own keyboard while it is open, bottom inset included. Pages move out of its way.
    pub keyboard: f32,
}

impl SafeArea {
    pub fn keyboard_open(self) -> bool { self.keyboard > 0.0 }

    pub fn any(self) -> bool {
        self.left > 0.5 || self.top > 0.5 || self.right > 0.5 || self.bottom > 0.5
    }
    /// Padding in UI units, after undoing `UiScale`.
    pub fn padding(self, scale: f32, extra: f32) -> UiRect {
        let s = scale.max(0.01);
        UiRect {
            left: px(self.left / s + extra),
            right: px(self.right / s + extra),
            top: px(self.top / s + extra),
            bottom: px(self.bottom.max(self.keyboard) / s + extra),
        }
    }
}

/// Marks a full-window root whose padding follows [`SafeArea`].
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct SafePad {
    /// Extra inset in UI pixels, after the OS safe area.
    pub extra: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<SafeArea>().add_systems(PreUpdate, refresh)
        .add_systems(PostUpdate, apply_pad.before(bevy::ui::UiSystems::Prepare));
}

pub(super) fn refresh(
    #[cfg(not(target_os = "android"))] shot: Option<Res<crate::shot::Shot>>,
    mut area: ResMut<SafeArea>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut last_size: Local<Vec2>,
    mut held: Local<SafeArea>,
    // UIKit view properties must be read on the main thread.
    #[cfg(target_os = "ios")] _main_thread: bevy::ecs::system::NonSendMarker,
) {
    let size = windows.single().map(|w| Vec2::new(w.width(), w.height())).unwrap_or(Vec2::ZERO);
    #[cfg(target_os = "android")]
    let next = crate::android_bridge::insets(windows.single().map_or(1., Window::scale_factor));
    #[cfg(not(target_os = "android"))]
    let next = shot.map_or_else(read, |s| s.safe);
    let rotated = last_size.x > 0.0 && size.x > 0.0 && ((size.x - last_size.y).abs() < 1.0 && (size.y - last_size.x).abs() < 1.0);
    // Rotation can report an empty rectangle for a frame. Keep the last good insets.
    let chosen = if !next.any() && held.any() && (rotated || size == Vec2::ZERO) { *held } else { next };
    if chosen.any() { *held = chosen; }
    if size.x > 0.0 { *last_size = size; }
    let keyboard = area.keyboard;
    area.set_if_neq(SafeArea { keyboard, ..chosen });
}

fn apply_pad(area: Res<SafeArea>, scale: Res<UiScale>, mut q: Query<(&SafePad, &mut Node)>) {
    if !area.is_changed() && !scale.is_changed() && q.iter().all(|(p, n)| n.padding == area.padding(scale.0, p.extra)) {
        return;
    }
    for (pad, mut node) in &mut q {
        let want = area.padding(scale.0, pad.extra);
        if node.padding != want { node.padding = want; }
    }
}

#[cfg(not(target_os = "android"))]
fn read() -> SafeArea {
    #[cfg(target_os = "ios")]
    { ios() }
    #[cfg(target_arch = "wasm32")]
    { web() }
    #[cfg(not(any(target_os = "ios", target_arch = "wasm32")))]
    { SafeArea::default() }
}

#[cfg(target_os = "ios")]
fn ios() -> SafeArea {
    unsafe extern "C" {
        fn cutaway_safe_area(left: *mut f32, top: *mut f32, right: *mut f32, bottom: *mut f32);
    }
    let mut v = [0.0f32; 4];
    unsafe { cutaway_safe_area(&mut v[0], &mut v[1], &mut v[2], &mut v[3]); }
    SafeArea { left: v[0], top: v[1], right: v[2], bottom: v[3], ..default() }
}

#[cfg(target_arch = "wasm32")]
fn web() -> SafeArea {
    let Some(window) = web_sys::window() else { return SafeArea::default() };
    let Ok(value) = js_sys::Reflect::get(&window, &wasm_bindgen::JsValue::from_str("cutawaySafeArea")) else { return SafeArea::default() };
    let Ok(func) = value.dyn_into::<js_sys::Function>() else { return SafeArea::default() };
    let Ok(result) = func.call0(&window) else { return SafeArea::default() };
    let arr = js_sys::Array::from(&result);
    let n = |i: u32| arr.get(i).as_f64().unwrap_or(0.0) as f32;
    SafeArea { left: n(0), top: n(1), right: n(2), bottom: n(3), ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padding_undoes_ui_scale() {
        let area = SafeArea { left: 44.0, top: 0.0, right: 44.0, bottom: 21.0, ..default() };
        let pad = area.padding(2.0, 8.0);
        assert_eq!(pad.left, px(30.0));
        assert_eq!(pad.bottom, px(18.5));
        // The keyboard already covers the home indicator.
        assert_eq!(SafeArea { keyboard: 200.0, ..area }.padding(2.0, 8.0).bottom, px(108.0));
    }
}
