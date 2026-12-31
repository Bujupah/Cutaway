//! Headless screenshots for development:
//! `cargo run -- --shot out.png [--chapter study|tower|obs] [--era a|b] [--steps N] [--yaw DEG] [--zoom H] [--at x,y,z] [--ui none|menu|intro|victory|journal|settings|pause|chat|credits|panel:JSON] [--secs S] [--size WxH] [--safe left,top,right,bottom] [--text-scale 1.0] [--both]`
//! `--steps N` plays N solver actions first; `--steps all` finishes the chapter's puzzles up to (not including) the last action.
use crate::{bridge::camera::{CamRig, MainCam}, core::*, rooms::{ShowBoth, room_origin}, sim::*};
use bevy::{app::ScheduleRunnerPlugin, camera::RenderTarget, prelude::*, render::{render_resource::TextureFormat, view::screenshot::{Screenshot, save_to_disk}}, window::ExitCondition, winit::WinitPlugin};
use std::time::Duration;
use crate::ui::safe_area::SafeArea;
#[cfg(debug_assertions)]
mod review;
#[cfg(debug_assertions)]
mod panels;
#[derive(Resource, Default)] struct Reviewing(bool);

#[derive(Resource, Clone, Debug)]
pub struct Shot { pub safe: SafeArea, text_scale: Option<f32>, out: String, chapter: Chapter, era: Era, steps: String, yaw: f32, zoom: f32, at: Option<Vec3>, ui: String, secs: f32, size: (u32, u32), both: bool }
pub fn parse_args() -> Option<Shot> {
    if cfg!(target_arch = "wasm32") { return None; }
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let size = get("--size").and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))).unwrap_or((1280, 800));
    let out = get("--shot")?;
    let safe = get("--safe").map(|value| {
        let values: Vec<f32> = value.split(',').map(|n| n.parse().expect("invalid inset")).collect();
        let [left, top, right, bottom] = values.try_into().expect("use --safe left,top,right,bottom");
        SafeArea { left, top, right, bottom, ..default() }
    }).unwrap_or_default();
    Some(Shot { safe, text_scale: get("--text-scale").map(|s| s.parse().expect("invalid text scale")), out, chapter: match get("--chapter").as_deref() { Some("tower") => Chapter::Clocktower, Some("obs") => Chapter::Observatory, _ => Chapter::Study }, era: if get("--era").as_deref() == Some("b") { Era::Archivist } else { Era::Curator },
        steps: get("--steps").unwrap_or("0".into()), yaw: get("--yaw").and_then(|s| s.parse().ok()).unwrap_or(45.0), zoom: get("--zoom").and_then(|s| s.parse().ok()).unwrap_or(15.5),
        at: get("--at").and_then(|s| { let v: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect(); (v.len() == 3).then(|| vec3(v[0], v[1], v[2])) }), ui: get("--ui").unwrap_or("none".into()), secs: get("--secs").and_then(|s| s.parse().ok()).unwrap_or(2.0), size, both: a.iter().any(|x| x == "--both") })
}
pub fn add_headless_plugins(app: &mut App, s: Shot) {
    app.init_resource::<Reviewing>();
    #[cfg(debug_assertions)]
    { review::install(app, &s); panels::install(app, &s); }
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() }).disable::<WinitPlugin>())
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)))
        .insert_resource(s).add_systems(PostStartup, setup).add_systems(Update, shoot.after(Flow::React));
}
#[derive(Resource)] struct Target(Handle<Image>);
fn setup(shot: Res<Shot>, mut settings: ResMut<crate::settings::Settings>, mut commands: Commands, mut images: ResMut<Assets<Image>>, cam: Query<Entity, With<MainCam>>, mut start: MessageWriter<StartGame>, mut both: ResMut<ShowBoth>) {
    settings.bypass_change_detection().text_scale = shot.text_scale.unwrap_or(1.0);
    let img = images.add(Image::new_target_texture(shot.size.0, shot.size.1, TextureFormat::Rgba8UnormSrgb, None));
    for c in &cam { commands.entity(c).insert(RenderTarget::Image(img.clone().into())); }
    commands.insert_resource(Target(img));
    if shot.both { both.0 = true; }
    if shot.ui == "menu" { return; }
    let mut g = Game::new(7);
    g.chapter = shot.chapter;
    if shot.ui == "victory" { g.chapter = Chapter::Victory; g.finished = Some(5_400_000); }
    let limit = if shot.steps == "all" { 1000 } else { shot.steps.parse().unwrap_or(0) };
    for i in 0..limit { let Some((era, action)) = g.solve() else { break }; let mut n = g.clone(); n.apply(&Stamped { t: 1 + i * 300, era, action }); if n.chapter != shot.chapter { break; } g = n; }
    start.write(StartGame { game: g, mode: Mode::Solo, era: shot.era, skip_intro: shot.ui != "intro" });
}
fn shoot(review: Res<Reviewing>, time: Res<Time<Real>>, shot: Res<Shot>, target: Option<Res<Target>>, mut rig: ResMut<CamRig>, mut ov: ResMut<Overlay>, mut stack: ResMut<OverlayStack>, mut commands: Commands, mut stage: Local<u8>, mut frames: Local<u32>, mut exit: MessageWriter<AppExit>) {
    if review.0 { return; }
    *frames += 1;
    if *frames == 10 {
        match shot.ui.as_str() { "journal" => stack.show(&mut ov, Overlay::Journal), "settings" => stack.show(&mut ov, Overlay::Settings), "pause" => stack.show(&mut ov, Overlay::Pause), "chat" => stack.show(&mut ov, Overlay::Chat), "credits" => stack.show(&mut ov, Overlay::Credits), "ping" => stack.show(&mut ov, Overlay::PingWheel { pos: room_origin(shot.era), prop: None, screen: vec2(640.0, 400.0) }),
            u => if let Some(j) = u.strip_prefix("panel:") { stack.show(&mut ov, Overlay::Panel(serde_json::from_str(j).or_else(|_| serde_json::from_str(&format!("\"{j}\""))).expect("bad PropId"))); } }
    }
    if !matches!(shot.ui.as_str(), "menu" | "intro" | "victory") { rig.yaw = shot.yaw.to_radians(); rig.height = shot.zoom; if let Some(a) = shot.at { rig.cinematic = true; rig.target = room_origin(shot.era) + a; } if shot.both { rig.cinematic = true; rig.target = Vec3::Y; rig.height = shot.zoom.max(26.0); } }
    let Some(target) = target else { return };
    let t = time.elapsed_secs();
    if *stage == 0 && t > shot.secs && *frames > 30 { *stage = 1; *frames = 1000; commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(shot.out.clone())); }
    if *stage == 1 && *frames > 1030 && std::path::Path::new(&shot.out).exists() { exit.write(AppExit::Success); }
}
