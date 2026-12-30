//! Player settings, persisted through Bevy's settings framework.
use bevy::{prelude::*, settings::{ReflectSettingsGroup, SettingsGroup, SettingsPlugin}};

#[derive(Resource, SettingsGroup, Reflect, Clone, Debug, PartialEq)]
#[reflect(Resource, SettingsGroup, Default)]
#[cfg_attr(target_os = "ios", derive(serde::Serialize, serde::Deserialize), serde(default))]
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
    /// Shown to the other player in an online waiting room.
    pub username: String,
    /// Remapped keys as "action=KeyCode" strings, see bridge/input.rs.
    pub bindings: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self { master: 0.8, music: 0.5, sfx: 0.8, voice: 0.8, muted: false, subtitles: true, captions: true, hold_subtitles: false, text_scale: 1.0, high_contrast: false, reduce_motion: false, relaxed: false, sync_secs: 6, toggle_drag: false, always_markers: false, last_address: "127.0.0.1:5924".into(), username: String::new(), bindings: vec![] }
    }
}
pub fn plugin(app: &mut App) {
    let key = if profile_test() { "com.cutaway.game.profile-test" }
        else if headless() { "com.cutaway.game.test" } else { "com.cutaway.game" };
    // SettingsPlugin discovers groups at build time, before Startup.
    app.register_type::<Settings>().add_plugins(SettingsPlugin::new(key)).init_resource::<Settings>();
    #[cfg(target_os = "ios")]
    if !headless() {
        app.add_systems(PreStartup, load_ios).add_systems(Last, save_ios);
    }
}

// Bevy 0.20 has no preferences_dir on iOS. Keep the same Settings schema in
// Application Support, independent of the per-campaign save (deleted on victory).
#[cfg(target_os = "ios")]
fn load_ios(mut settings: ResMut<Settings>) {
    if let Some(dir) = crate::ui::menu::data_dir()
        && let Ok(raw) = std::fs::read(dir.join("settings.json"))
        && let Ok(saved) = serde_json::from_slice(&raw) { *settings = saved; }
}
#[cfg(target_os = "ios")]
fn save_ios(settings: Res<Settings>, mut saved: Local<Option<Settings>>) {
    if !settings.is_changed() || saved.as_ref() == Some(&*settings) { return; }
    let Some(dir) = crate::ui::menu::data_dir() else { return };
    let save = || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        let tmp = dir.join("settings.json.new");
        std::fs::write(&tmp, serde_json::to_vec(&*settings)?)?;
        std::fs::rename(tmp, dir.join("settings.json"))
    };
    match save() {
        Ok(()) => *saved = Some(settings.clone()),
        Err(err) => warn!("Could not save settings: {err}"),
    }
}
fn profile_test() -> bool {
    cfg!(debug_assertions) && headless() && std::env::args().any(|s| s == "--profile-test")
}
/// Screenshot and playtest runs must never touch the player's own settings or saves.
pub fn headless() -> bool { std::env::args().any(|a| a == "--shot" || a == "--playtest") }
/// Headless runs skip the name screen; a real player must type a name once.
pub fn named(s: &Settings) -> bool { (headless() && !profile_test()) || !s.username.trim().is_empty() }
pub fn display_name(s: &Settings) -> String { crate::sim::wire::clean_name(if s.username.trim().is_empty() { "Player" } else { &s.username }) }
