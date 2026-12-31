//! Player <-> world: camera, pointer/keyboard/gamepad input, highlights, pings.
use bevy::prelude::*;
pub mod camera; pub mod input; pub mod interact; pub mod look; pub mod ping;
#[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
pub(crate) mod ios;
pub fn plugin(app: &mut App) {
    app.add_plugins((camera::plugin, look::plugin, input::plugin, interact::plugin, ping::plugin));
    #[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
    app.add_plugins(ios::plugin);
}
