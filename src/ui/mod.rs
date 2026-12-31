//! Screen-space UI.
use bevy::prelude::*;
pub mod focus; pub mod hud; pub mod journal; pub mod keyboard; pub mod menu; pub mod panel; pub mod safe_area; pub mod settings_menu; pub mod subtitles; pub mod theme;
pub fn plugin(app: &mut App) {
    app.add_plugins((safe_area::plugin, theme::plugin, focus::plugin, hud::plugin, journal::plugin, keyboard::plugin, menu::plugin, panel::plugin, settings_menu::plugin, subtitles::plugin)); }

/// UIKit sends Return as a character with no physical key code.
fn return_pressed(keys: &ButtonInput<KeyCode>, events: &mut MessageReader<bevy::input::keyboard::KeyboardInput>) -> bool {
    let newline = events.read().any(|e| e.state.is_pressed() && matches!(e.text.as_deref(), Some("\r" | "\n")));
    newline || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
}
