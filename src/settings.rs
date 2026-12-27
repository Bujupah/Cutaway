//! Player settings, persisted through Bevy's settings framework.
use bevy::{prelude::*, settings::{ReflectSettingsGroup, SettingsGroup, SettingsPlugin}};

#[derive(Resource, SettingsGroup, Reflect, Clone, Debug, PartialEq)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct Settings {
    pub master: f32, pub music: f32, pub sfx: f32, pub voice: f32,
    pub muted: bool,
    pub subtitles: bool, pub captions: bool,
    /// Pause auto-advancing subtitles until dismissed.
    pub hold_subtitles: bool,
    /// 0.8..=2.0
    pub text_scale: f32,
    pub high_contrast: bool,
    pub reduce_motion: bool,
    pub relaxed: bool,
    /// 6..=12 seconds
    pub sync_secs: u8,
    /// Click once to start orbiting, click again to stop (instead of hold-drag).
    pub toggle_drag: bool,
    /// Always show markers on interactive props.
    pub always_markers: bool,
    pub last_address: String,
    /// Remapped keys as "action=KeyCode" strings, see bridge/input.rs.
    pub bindings: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self { master: 0.8, music: 0.5, sfx: 0.8, voice: 0.8, muted: false, subtitles: true, captions: true, hold_subtitles: false, text_scale: 1.0, high_contrast: false, reduce_motion: false, relaxed: false, sync_secs: 6, toggle_drag: false, always_markers: false, last_address: "127.0.0.1:5924".into(), bindings: vec![] }
    }
}
pub fn plugin(app: &mut App) { app.add_plugins(SettingsPlugin::new(if headless() { "com.cutaway.game.test" } else { "com.cutaway.game" })).init_resource::<Settings>(); }
/// Screenshot and playtest runs must never touch the player's own settings or saves.
pub fn headless() -> bool { std::env::args().any(|a| a == "--shot" || a == "--playtest") }
