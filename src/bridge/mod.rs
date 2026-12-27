//! Player <-> world: camera, pointer/keyboard/gamepad input, highlights, pings.
use bevy::prelude::*;
pub mod camera; pub mod input; pub mod interact; pub mod look; pub mod ping;
pub fn plugin(app: &mut App) { app.add_plugins((camera::plugin, look::plugin, input::plugin, interact::plugin, ping::plugin)); }
