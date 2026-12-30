//! Screen-space UI.
use bevy::prelude::*;
pub mod focus; pub mod hud; pub mod journal; pub mod menu; pub mod panel; pub mod safe_area; pub mod settings_menu; pub mod subtitles; pub mod theme;
pub fn plugin(app: &mut App) {
    #[cfg(target_arch = "wasm32")]
    app.add_observer(touch_edit);
    app.add_plugins((safe_area::plugin, theme::plugin, focus::plugin, hud::plugin, journal::plugin, menu::plugin, panel::plugin, settings_menu::plugin, subtitles::plugin)); }

/// UIKit sends Return as a character with no physical key code.
fn return_pressed(keys: &ButtonInput<KeyCode>, events: &mut MessageReader<bevy::input::keyboard::KeyboardInput>) -> bool {
    let newline = events.read().any(|e| e.state.is_pressed() && matches!(e.text.as_deref(), Some("\r" | "\n")));
    newline || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
}

// Winit's web backend cannot open an on-screen keyboard. For a touch tap,
// use the browser editor and feed its value through the same Bevy filters.
#[cfg(target_arch = "wasm32")]
fn touch_edit(ev: On<PointerClick>, mut fields: Query<(&mut bevy::text::EditableText, &Name)>,
    mut focus: ResMut<bevy::input_focus::InputFocus>) {
    use bevy::text::TextEdit;
    if !matches!(ev.pointer.id, bevy::picking::pointer::PointerId::Touch(_)) { return; }
    let Ok((mut field, title)) = fields.get_mut(ev.entity) else { return };
    if let Some(w) = web_sys::window()
        && let Ok(Some(value)) = w.prompt_with_message_and_default(title.as_str(), &field.value().to_string()) {
        field.queue_edit(TextEdit::SelectAll);
        field.queue_edit(TextEdit::Insert(value.into()));
    }
    focus.clear();
}
