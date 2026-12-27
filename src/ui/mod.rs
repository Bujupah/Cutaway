//! Screen-space UI.
use bevy::prelude::*;
pub mod focus; pub mod hud; pub mod journal; pub mod menu; pub mod panel; pub mod settings_menu; pub mod subtitles; pub mod theme;
pub fn plugin(app: &mut App) { app.add_plugins((theme::plugin, focus::plugin, hud::plugin, journal::plugin, menu::plugin, panel::plugin, settings_menu::plugin, subtitles::plugin)); }
