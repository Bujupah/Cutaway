//! Builds both eras' dioramas for the current chapter.
use crate::{core::*, kit::*, sim::{Chapter, Era}};
use bevy::prelude::*;
pub mod observatory_a; pub mod observatory_b; pub mod study_a; pub mod study_b; pub mod tower_a; pub mod tower_b;

/// World position of a room's origin. The two float side by side as seen from the default camera.
pub fn room_origin(era: Era) -> Vec3 { match era { Era::Curator => vec3(-9.0, 0.0, 9.0), Era::Archivist => vec3(9.0, 0.0, -9.0) } }
/// When true both dioramas are drawn (intro, victory, menu); otherwise only the viewed era.
#[derive(Resource, Default)] pub struct ShowBoth(pub bool);

pub fn plugin(app: &mut App) {
    app.init_resource::<ShowBoth>().add_systems(Update, (build, visibility).chain().in_set(Flow::React));
}
fn build(mut commands: Commands, s: Res<Session>, mut last: Local<Option<Chapter>>, mut reset: MessageReader<GameReset>, old: Query<Entity, With<RoomRoot>>,
    mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>, assets: Res<AssetServer>, mut cache: ResMut<KitCache>) {
    let forced = reset.read().count() > 0;
    // The victory scene keeps the observatory.
    let ch = if s.game.chapter == Chapter::Victory { Chapter::Observatory } else { s.game.chapter };
    if *last == Some(ch) && !forced { return; }
    *last = Some(ch);
    for e in &old { commands.entity(e).despawn(); }
    for era in [Era::Curator, Era::Archivist] {
        let root = commands.spawn((RoomRoot(era), Transform::from_translation(room_origin(era)), Visibility::default())).id();
        let mut k = Kit { commands: &mut commands, meshes: &mut meshes, mats: &mut mats, images: &mut images, assets: &assets, cache: &mut cache, era, parent: root };
        match (ch, era) {
            (Chapter::Study, Era::Curator) => study_a::build(&mut k), (Chapter::Study, Era::Archivist) => study_b::build(&mut k),
            (Chapter::Clocktower, Era::Curator) => tower_a::build(&mut k), (Chapter::Clocktower, Era::Archivist) => tower_b::build(&mut k),
            (_, Era::Curator) => observatory_a::build(&mut k), (_, Era::Archivist) => observatory_b::build(&mut k),
        }
    }
}
fn visibility(s: Res<Session>, both: Res<ShowBoth>, mut q: Query<(&RoomRoot, &mut Visibility)>) {
    for (r, mut v) in &mut q { v.set_if_neq(if both.0 || r.0 == s.era { Visibility::Inherited } else { Visibility::Hidden }); }
}
