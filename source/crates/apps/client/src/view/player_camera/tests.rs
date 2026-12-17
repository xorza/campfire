use bevy::ecs::change_detection::Tick;
use bevy::ecs::entity::Entity;
use bevy::ecs::system::RunSystemOnce;
use bevy::ecs::world::World;
use bevy::input::touch::TouchPhase;
use bevy::window::WindowResolution;
use campfire_client_files::{Chord, Key, KeyModifiers, KeysFile, ShakeCarry};
use campfire_common::PlayerSlot;
use campfire_console::CameraPose;
use campfire_sim::IdAllocator;

use super::*;
use crate::test_app;

#[test]
fn the_cursor_stays_in_the_window_while_it_has_the_focus() {
    let mut world = World::new();
    let window = world
        .spawn((
            Window {
                focused: true,
                ..Window::default()
            },
            CursorOptions::default(),
            PrimaryWindow,
        ))
        .id();
    let grab = |world: &mut World| {
        world.run_system_once(PlayerCameraPlugin::confine).unwrap();
        world.get::<CursorOptions>(window).unwrap().grab_mode
    };
    assert_eq!(grab(&mut world), CursorGrabMode::Confined);
    world.get_mut::<Window>(window).unwrap().focused = false;
    assert_eq!(grab(&mut world), CursorGrabMode::None);
    world.get_mut::<Window>(window).unwrap().focused = true;
    assert_eq!(grab(&mut world), CursorGrabMode::Confined);
}

/// The window's size, in pixels at a scale of 1.
const SCREEN: Vec2 = Vec2::new(800.0, 600.0);

/// A view app whose client plays the second player slot, with a window of `SCREEN` and the
/// player's camera, after its first frame; and its window.
fn camera_app() -> (App, Entity) {
    let mut app = test_app::view();
    test_app::play(&mut app);
    app.init_resource::<ButtonInput<KeyCode>>();
    app.init_resource::<ButtonInput<MouseButton>>();
    app.add_message::<MouseWheel>();
    let window = Window {
        resolution: WindowResolution::new(800, 600),
        ..Window::default()
    };
    let window = app.world_mut().spawn((window, PrimaryWindow)).id();
    app.add_plugins(PlayerCameraPlugin { start: None });
    app.update();
    (app, window)
}

fn rig(app: &App) -> CameraRig {
    app.world().resource::<CameraRig>().clone()
}

/// Where the camera stands, and the tick its place was last written at.
fn camera(app: &mut App) -> (Transform, Tick) {
    let world = app.world_mut();
    let mut camera = world.query_filtered::<Entity, With<Camera3d>>();
    let camera = world.entity(camera.single(world).unwrap());
    let placed = camera.get_ref::<Transform>().unwrap();
    (*placed, placed.last_changed())
}

#[test]
fn the_camera_homes_once_over_the_own_players_first_unit_and_is_placed_as_the_rig_changes() {
    let (mut app, window) = camera_app();
    // It starts over the origin of a map of no heights, placed as its rig says.
    assert_eq!(rig(&app).pose().pivot, [0.0, 0.0]);
    let (start, _) = camera(&mut app);
    assert_eq!(start, rig(&app).transform(0.0));
    // Another player's unit of the least id, then two of the own player's, slot 1: the camera
    // stands over the first of its own, and is placed there in that frame.
    let mut ids = IdAllocator::default();
    let mut unit = |app: &mut App, player_slot: u32, at: (i32, i32, i32)| {
        let owner = Owner::new(PlayerSlot::new(player_slot));
        let parts = (ids.allocate(), owner, Position::from(at));
        app.world_mut().spawn(parts).id()
    };
    unit(&mut app, 0, (99, 0, 99));
    let first = unit(&mut app, 1, (10, 0, 20));
    unit(&mut app, 1, (30, 0, 40));
    app.update();
    let homed = rig(&app);
    assert_eq!(homed.pose().pivot, [10.0, 20.0]);
    let (placed, written) = camera(&mut app);
    assert_eq!(placed, homed.transform(0.0));
    assert_ne!(placed, start);
    // A frame of no change writes no place.
    app.update();
    assert_eq!(camera(&mut app), (placed, written));
    // Its unit moves and the wheel zooms a notch: the camera, homed once, stays over where it
    // stood, and is placed at the rig's new height.
    *app.world_mut().get_mut::<Position>(first).unwrap() = Position::from((50, 0, 60));
    app.world_mut().write_message(MouseWheel {
        unit: MouseScrollUnit::Line,
        x: 0.0,
        y: 1.0,
        window,
        phase: TouchPhase::Moved,
    });
    app.update();
    let mut zoomed = homed.clone();
    zoomed.wheel(1.0);
    assert_eq!(rig(&app), zoomed);
    assert_ne!(zoomed.pose().height, homed.pose().height);
    assert_eq!(camera(&mut app).0, zoomed.transform(0.0));
    // A shake of 2 at the pivot moves the camera and its pivot together by 2 along its way, and
    // the camera stands back as the view stills.
    let carry = ShakeCarry {
        range: 150.0,
        most: 10.0,
        keep: 0.75,
        still: 0.01,
    };
    let mut shake = ViewShake::new(carry, 7);
    let pivot = Vec2::from(zoomed.pose().pivot);
    shake.add(2.0, pivot, pivot);
    shake.step();
    let offset = shake.offset();
    assert!((offset.length() - 2.0).abs() < 1e-6);
    app.insert_resource(shake);
    app.update();
    let mut shaken = zoomed.transform(0.0);
    shaken.translation += Vec3::new(offset.x, 0.0, offset.y);
    assert_eq!(camera(&mut app).0, shaken);
    app.insert_resource(ViewShake::new(carry, 7));
    app.update();
    assert_eq!(camera(&mut app).0, zoomed.transform(0.0));
}

#[test]
fn a_middle_press_begins_a_pan_and_with_the_orbits_modifiers_an_orbit() {
    let (mut app, window) = camera_app();
    let [from, to] = [Vec2::new(400.0, 300.0), Vec2::new(440.0, 320.0)];
    // A press of the middle button at `from`, with `held`, then a frame with the cursor at `to`:
    // the rig before the press, and its pose as the drag moved it.
    let mut drag = |held: &[KeyCode]| -> (CameraRig, CameraPose) {
        let before = rig(&app);
        let world = app.world_mut();
        let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
        for &key in held {
            keys.press(key);
        }
        let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
        buttons.press(MouseButton::Middle);
        let cursor = |world: &mut World, at: Vec2| {
            let mut window = world.get_mut::<Window>(window).unwrap();
            window.set_cursor_position(Some(at));
        };
        cursor(world, from);
        app.update();
        let world = app.world_mut();
        let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
        buttons.clear_just_pressed(MouseButton::Middle);
        cursor(world, to);
        app.update();
        let dragged = rig(&app).pose();
        let world = app.world_mut();
        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        world.resource_mut::<ButtonInput<KeyCode>>().reset_all();
        app.update();
        (before, dragged)
    };
    // No key held: a pan, which keeps the ground it grabbed under the cursor, and turns none.
    let (mut panned, pose) = drag(&[]);
    let at = |cursor: Vec2| ScreenPoint {
        cursor,
        screen: SCREEN,
    };
    let rest = panned.pose();
    panned.press_pan(at(from), 0.0, 0.0);
    panned.drag_to(to);
    assert_eq!(pose, panned.pose());
    assert_eq!((pose.yaw, pose.pitch), (rest.yaw, rest.pitch));
    assert_ne!(pose.pivot, rest.pivot);
    // Control held, the default keys' orbit: an orbit, which turns and tilts about its pivot.
    let (mut orbited, pose) = drag(&[KeyCode::ControlLeft]);
    let rest = orbited.pose();
    orbited.press_orbit(from, 0.0);
    orbited.drag_to(to);
    assert_eq!(pose, orbited.pose());
    assert_eq!(pose.pivot, rest.pivot);
    assert_ne!((pose.yaw, pose.pitch), (rest.yaw, rest.pitch));
}

#[test]
fn a_saved_view_is_the_rig_s_pose_which_its_recall_returns_to() {
    let (mut app, _) = camera_app();
    let control = KeyModifiers {
        control: true,
        ..KeyModifiers::NONE
    };
    app.insert_resource(InputMap::new(KeysFile {
        view_save: [Key::F1, Key::F2]
            .map(|key| Chord {
                key,
                modifiers: control,
            })
            .to_vec(),
        view_recall: [Key::F1, Key::F2].map(Chord::plain).to_vec(),
        ..KeysFile::default()
    }));
    let press = |app: &mut App, keys: &[KeyCode]| {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        for &key in keys {
            input.press(key);
        }
        app.update();
    };
    let pose = |app: &App| rig(app).pose();
    let set = |app: &mut App, pivot: [f32; 2], yaw: f32| {
        let mut rig = app.world_mut().resource_mut::<CameraRig>();
        let height = rig.pose().height;
        let pitch = rig.pose().pitch;
        rig.set_pose(CameraPose {
            pivot,
            yaw,
            pitch,
            height,
        });
    };
    // Saved on Control with F1 at (10, 20), turned 0.5: the camera, moved and turned since,
    // returns there on F1.
    set(&mut app, [10.0, 20.0], 0.5);
    let saved = pose(&app);
    press(&mut app, &[KeyCode::ControlLeft, KeyCode::F1]);
    set(&mut app, [-30.0, 5.0], -1.0);
    let moved = pose(&app);
    assert_ne!(moved, saved);
    // F2, never saved, leaves it.
    press(&mut app, &[KeyCode::F2]);
    assert_eq!(pose(&app), moved);
    press(&mut app, &[KeyCode::F1]);
    assert_eq!(pose(&app), saved);
    assert_eq!(saved.pivot, [10.0, 20.0]);
    assert_eq!(saved.yaw, 0.5);
}
