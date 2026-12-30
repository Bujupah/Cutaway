// Cutaway: two eras, one brain cell. See docs/ARCHITECTURE.md.
#[cfg(target_os = "android")]
mod android_bridge;
mod audio;
mod bridge;
mod core;
mod face;
mod intro;
mod kit;
#[cfg_attr(target_arch = "wasm32", path = "net_web.rs")]
mod net;
mod online;
mod palette;
mod platform;
mod playtest;
mod rooms;
mod settings;
mod shot;
mod ui;
mod victory;

use bevy::prelude::*;
use cutaway_sim as sim;

#[cfg_attr(target_os = "android", bevy_main)]
fn main() -> AppExit {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();
    let shot = shot::parse_args();
    let mut app = App::new();
    if playtest::wanted() { playtest::add(&mut app); }
    else {
    match &shot {
        Some(s) => shot::add_headless_plugins(&mut app, s.clone()),
        None => {
            app.add_plugins(DefaultPlugins.set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Cutaway".into(),
                    #[cfg(not(any(target_os = "ios", target_os = "android", target_arch = "wasm32")))]
                    resolution: (1280, 800).into(),
                    #[cfg(target_os = "ios")]
                    mode: bevy::window::WindowMode::BorderlessFullscreen(bevy::window::MonitorSelection::Primary),
                    #[cfg(target_arch = "wasm32")]
                    canvas: Some("#cutaway".into()),
                    #[cfg(target_arch = "wasm32")]
                    fit_canvas_to_parent: true,
                    #[cfg(target_arch = "wasm32")]
                    prevent_default_event_handling: false,
                    prefers_status_bar_hidden: true,
                    prefers_home_indicator_hidden: true,
                    ..default()
                }),
                ..default()
            }));
            #[cfg(windows)]
            app.add_systems(Startup, set_window_icon);
        }
    }
    }
    app.add_plugins((MeshPickingPlugin, settings::plugin, core::plugin, face::plugin, kit::plugin, rooms::plugin))
        .add_plugins((bridge::plugin, ui::plugin, audio::plugin, net::plugin, online::plugin, intro::plugin, victory::plugin));
    #[cfg(target_os = "android")]
    app.add_plugins(android_bridge::plugin);
    app.run()
}

#[cfg(windows)]
fn set_window_icon(world: &mut World) {
    use bevy::{window::PrimaryWindow, winit::WINIT_WINDOWS};
    use winit::{platform::windows::{IconExtWindows, WindowExtWindows}, window::Icon};

    // The release package embeds the icon as Windows resource 1.
    let Ok(icon) = Icon::from_resource(1, None) else { return };
    let Ok(entity) = world.query_filtered::<Entity, With<PrimaryWindow>>().single(world) else { return };
    WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(entity) {
            window.set_window_icon(Some(icon.clone()));
            window.set_taskbar_icon(Some(icon));
        }
    });
}
