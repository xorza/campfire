use bevy::ecs::bundle::Bundle;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::MouseButton;
use bevy::picking::PickingSettings;
use bevy::shader::ShaderCacheError;
use bevy::state::app::{AppExtStates, StatesPlugin};
use bevy::state::state::State;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorOptions, WindowResolution};
use campfire_client_files::{Chord, Key, KeyModifiers, KeysFile};
use campfire_common::{Tick, Ticks};
use campfire_mode::{MatchEnd, MatchResult};
use campfire_sim::IdAllocator;

use super::*;
use crate::input_map::InputMap;
use crate::input_mode::InputMode;
use crate::selection::Selection;
use crate::test_app;
use crate::test_shaders::Shaders;
use crate::view::camera_rig::CameraRig;
use crate::view::view_clock::ViewClockPlugin;

#[test]
fn the_bars_leave_a_view_of_sixteen_to_nine() {
    // 800 wide leaves 450 of 600 tall, 75 above and below; a window of 16 to 9 or wider has none.
    for (size, height) in [
        ([800.0, 600.0], 75.0),
        ([1600.0, 900.0], 0.0),
        ([3840.0, 1080.0], 0.0),
        ([0.0, 0.0], 0.0),
    ] {
        assert_eq!(bar_height(Vec2::from_array(size)), height, "{size:?}");
    }
}

#[test]
fn the_grays_shader_is_valid() {
    let mut shaders = Shaders::new(());
    let shader = include_str!("gray.wesl");
    let composed = shaders.compose(1, shader, gray_view::SHADER, &[]);
    assert!(composed.is_ok(), "{composed:?}");
    // A component its colors lack fails it, as wgpu's validation does.
    let misspelled = shader.replace("seen.a)", "seen.q)");
    assert!(matches!(
        shaders.compose(2, &misspelled, gray_view::SHADER, &[]),
        Err(ShaderCacheError::CreateShaderModule(_))
    ));
}

/// An app of a window of 800 by 600, whose match runs 10 ticks a second and whose frames last
/// 250 ms, with the scene's view, a camera, and a panel, after its first frame; and the match's
/// entity.
fn scene_app() -> (App, Entity) {
    let mut app = test_app::view();
    test_app::at_rate(&mut app, 10);
    app.add_plugins((StatesPlugin, ViewClockPlugin));
    app.init_state::<InputMode>();
    app.init_resource::<PickingSettings>();
    app.init_resource::<ButtonInput<MouseButton>>();
    app.insert_resource(CameraRig::new(CameraRig::DEFAULT, Vec2::ZERO, None));
    let window = Window {
        resolution: WindowResolution::new(800, 600),
        ..Window::default()
    };
    let world = app.world_mut();
    world.spawn((window, PrimaryWindow));
    world.spawn(Camera3d::default());
    world.spawn((Node::default(), PanelRoot));
    let entity = world.spawn_empty().id();
    app.add_plugins(SceneViewPlugin);
    app.update();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        250,
    )));
    (app, entity)
}

/// The one component of `C` on an entity of `W`.
fn the<C: Component + Clone, W: Component>(app: &mut App) -> C {
    let world = app.world_mut();
    let mut found = world.query_filtered::<&C, With<W>>();
    found.single(world).unwrap().clone()
}

fn give(app: &mut App, entity: Entity, part: impl Bundle) {
    app.world_mut().entity_mut(entity).insert(part);
}

#[test]
fn a_letterbox_fades_its_bars_in_with_the_panels_out_and_a_gray_takes_its_pass_along() {
    let (mut app, entity) = scene_app();
    let bars = |app: &mut App| {
        let world = app.world_mut();
        let mut bars = world.query_filtered::<(&Node, &BackgroundColor), With<LetterboxBar>>();
        let drawn: Vec<_> = (bars.iter(world))
            .map(|(node, color)| (node.height, color.0.alpha()))
            .collect();
        assert_eq!(drawn.len(), 2);
        assert_eq!(drawn[0], drawn[1]);
        drawn[0]
    };
    let panel = |app: &mut App| the::<Node, PanelRoot>(app).display;
    let gray = |app: &mut App| {
        let world = app.world_mut();
        let mut views = world.query::<&GrayView>();
        views.single(world).ok().copied()
    };
    assert_eq!(bars(&mut app), (Val::Px(75.0), 0.0));
    assert_eq!((panel(&mut app), gray(&mut app)), (Display::Flex, None));
    // Over 10 ticks, 1 s, a quarter a frame of 250 ms; the gray over 5 ticks, a half a frame.
    let fade = |on, lasts| StageFade {
        on,
        lasts: Ticks::new(lasts),
    };
    let stage = MatchStage {
        letterbox: fade(true, 10),
        gray: fade(true, 5),
        ..MatchStage::default()
    };
    give(&mut app, entity, stage);
    for (alpha, share) in [(0.25, 0.5), (0.5, 1.0), (0.75, 1.0), (1.0, 1.0), (1.0, 1.0)] {
        app.update();
        assert_eq!(bars(&mut app), (Val::Px(75.0), alpha));
        assert_eq!(gray(&mut app), Some(GrayView::new(share)));
        assert_eq!(panel(&mut app), Display::None);
    }
    // The letterbox goes over 5 ticks, the panels back at once, and the gray at once with its pass.
    let stage = MatchStage {
        letterbox: fade(false, 5),
        gray: fade(false, 0),
        ..MatchStage::default()
    };
    give(&mut app, entity, stage);
    for alpha in [0.5, 0.0, 0.0] {
        app.update();
        assert_eq!(bars(&mut app), (Val::Px(75.0), alpha));
        assert_eq!((panel(&mut app), gray(&mut app)), (Display::Flex, None));
    }
}

#[test]
fn a_scene_hides_the_marks_over_units() {
    let (mut app, entity) = scene_app();
    let drawn = |app: &mut App| the::<RenderLayers, Camera3d>(app);
    assert_eq!(drawn(&mut app), RenderLayers::from_layers(&[0, 1]));
    let mut stage = MatchStage {
        marks_hidden: true,
        ..MatchStage::default()
    };
    give(&mut app, entity, stage);
    app.update();
    assert_eq!(drawn(&mut app), RenderLayers::layer(0));
    stage.marks_hidden = false;
    give(&mut app, entity, stage);
    app.update();
    assert_eq!(drawn(&mut app), RenderLayers::from_layers(&[0, 1]));
}

#[test]
fn a_scene_holds_the_players_input_until_it_gives_it_back_or_the_match_ends() {
    let (mut app, entity) = scene_app();
    // Control and P pauses.
    app.insert_resource(InputMap::new(KeysFile {
        pause: vec![Chord {
            modifiers: KeyModifiers {
                control: true,
                ..KeyModifiers::default()
            },
            key: Key::KeyP,
        }],
        ..KeysFile::default()
    }));
    let unit = IdAllocator::default().allocate();
    let press = |app: &mut App, key| {
        let world = app.world_mut();
        (world.resource_mut::<ButtonInput<KeyCode>>()).press(key);
        (world.resource_mut::<ButtonInput<MouseButton>>()).press(MouseButton::Left);
        app.update();
        let world = app.world();
        [
            world.resource::<ButtonInput<KeyCode>>().pressed(key),
            (world.resource::<ButtonInput<MouseButton>>()).pressed(MouseButton::Left),
        ]
    };
    let mode = |app: &App| *app.world().resource::<State<InputMode>>().get();
    let cursor = |app: &mut App| the::<CursorOptions, PrimaryWindow>(app).visible;
    let mut selection = app.world_mut().resource_mut::<Selection>();
    selection.pick(&[unit], |_| None);
    assert_eq!(press(&mut app, KeyCode::KeyA), [true, true]);
    let held = MatchStage {
        input_held: true,
        ..MatchStage::default()
    };
    give(&mut app, entity, held);
    // A key and a click go, and what they held with them; the selection and the cursor too.
    assert_eq!(press(&mut app, KeyCode::KeyB), [false, false]);
    let keys = app.world().resource::<ButtonInput<KeyCode>>();
    assert!(!keys.pressed(KeyCode::KeyA));
    assert_eq!(mode(&app), InputMode::Off);
    assert!(!cursor(&mut app));
    assert!(!app.world().resource::<PickingSettings>().is_input_enabled);
    assert_eq!(app.world().resource::<Selection>().get(), []);
    // The pause's chord stays, its modifier kept from the frame before.
    assert_eq!(press(&mut app, KeyCode::ControlLeft), [true, false]);
    assert_eq!(press(&mut app, KeyCode::KeyP), [true, false]);
    // The match's end gives the input back, as the scene itself does.
    let end = MatchEnd::new(Tick::new(1), MatchResult::Draw);
    let ended = app.world_mut().spawn(end).id();
    for step in 0..2 {
        app.update();
        assert_eq!(mode(&app), InputMode::Select);
        assert!(cursor(&mut app));
        assert!(app.world().resource::<PickingSettings>().is_input_enabled);
        assert_eq!(press(&mut app, KeyCode::KeyC), [true, true]);
        if step == 0 {
            app.world_mut().despawn(ended);
            app.update();
            assert_eq!(mode(&app), InputMode::Off);
            give(&mut app, entity, MatchStage::default());
        }
    }
}
