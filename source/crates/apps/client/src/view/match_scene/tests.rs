use bevy::app::App;
use bevy::camera::primitives::MeshAabb;
use bevy::math::Vec3A;
use campfire_client_files::CameraFile;
use campfire_common::Tick;
use campfire_geometry::Bounds;
use campfire_math::Num;
use campfire_mode::MatchResult;

use super::*;
use crate::test_app;

#[test]
fn a_map_of_no_terrain_is_drawn_on_a_plane_over_its_bounds() {
    // Bounds from (−10, −4) to (30, 6): a plane 40 by 10 m, centered at (10, 1).
    let bounds = Bounds::new([Num::int(-10), Num::int(-4)], [Num::int(30), Num::int(6)]).unwrap();
    let mut app = test_app::match_view(|app| {
        app.insert_resource(MapBook {
            bounds,
            play: bounds,
            ..MapBook::default()
        });
    });
    let world = app.world_mut();
    let mut ground = world.query_filtered::<(&Mesh3d, &Transform), With<SceneGround>>();
    let (mesh, place) = ground.single(world).unwrap();
    assert_eq!(place.translation, Vec3::new(10.0, 0.0, 1.0));
    let aabb = world
        .resource::<Assets<Mesh>>()
        .get(&mesh.0)
        .unwrap()
        .get_aabb()
        .unwrap();
    assert_eq!(aabb.half_extents, Vec3A::new(20.0, 0.0, 5.0));
    // A mode of no camera file clears to the default camera's dark blue.
    let clear = world.resource::<ClearColor>().0;
    assert_eq!(clear, Color::srgb_u8(20, 23, 28));
}

#[test]
fn the_view_clears_to_its_camera_files_background() {
    let app = test_app::match_view(|app| {
        let camera = CameraFile {
            background: [0, 0, 0],
            ..CameraRig::DEFAULT
        };
        app.world_mut().resource_mut::<ClientLoad>().camera = Some(camera);
    });
    assert_eq!(
        app.world().resource::<ClearColor>().0,
        Color::srgb_u8(0, 0, 0)
    );
}

#[test]
fn the_end_shows_on_the_ground_and_in_the_title_once_it_reaches_the_matchs_entity() {
    // A client that plays on no team, as it waits for its offer: a draw turns the view's own
    // ground gray, and names the end in the window's title, in the frame the end arrives,
    // whatever frames follow.
    let mut app = test_app::match_view(|_| {});
    let window = app.world_mut().spawn(Window::default()).id();
    let ground = |app: &mut App| {
        let world = app.world_mut();
        let mut ground =
            world.query_filtered::<&MeshMaterial3d<StandardMaterial>, With<SceneGround>>();
        let material = ground.single(world).unwrap().0.clone();
        world
            .resource::<Assets<StandardMaterial>>()
            .get(&material)
            .unwrap()
            .base_color
    };
    let before = ground(&mut app);
    app.update();
    assert_eq!(ground(&mut app), before);
    let end = MatchEnd::new(Tick::new(9), MatchResult::Draw);
    app.world_mut().spawn(end);
    app.update();
    assert_eq!(ground(&mut app), Color::srgb(0.35, 0.35, 0.35));
    let title = &app.world().get::<Window>(window).unwrap().title;
    assert_eq!(title, "Campfire: the match ended");
}
