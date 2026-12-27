//! Cutaway: two eras, one brain cell. See docs/ARCHITECTURE.md.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]
mod audio;
mod bridge;
mod core;
mod face;
mod intro;
mod kit;
mod net;
mod online;
mod palette;
mod playtest;
mod rooms;
mod settings;
mod shot;
mod ui;
mod victory;

use bevy::prelude::*;
use cutaway_sim as sim;

fn main() -> AppExit {
    let shot = shot::parse_args();
    let mut app = App::new();
    if playtest::wanted() { playtest::add(&mut app); }
    else {
    match &shot {
        Some(s) => shot::add_headless_plugins(&mut app, s.clone()),
        None => {
            app.add_plugins(DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window { title: "Cutaway".into(), resolution: (1280, 800).into(), ..default() }),
                ..default()
            }));
        }
    }
    }
    app.add_plugins((MeshPickingPlugin, settings::plugin, core::plugin, face::plugin, kit::plugin, rooms::plugin))
        .add_plugins((bridge::plugin, ui::plugin, audio::plugin, net::plugin, online::plugin, intro::plugin, victory::plugin));
    app.run()
}
