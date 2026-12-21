//! The apps a test of the client's systems runs them in.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use bevy::DefaultPlugins;
use bevy::app::{App, PluginGroup};
use bevy::asset::io::{AssetSourceBuilder, AssetSourceId};
use bevy::asset::{AssetApp, AssetPlugin};
use bevy::camera::NormalizedRenderTarget;
use bevy::ecs::entity::Entity;
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::log::LogPlugin;
use bevy::math::Vec2;
use bevy::mesh::Mesh;
use bevy::pbr::StandardMaterial;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Pointer, PointerClick, PointerPress};
use bevy::picking::pointer::{Location, PointerButton, PointerId};
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuSettings;
use bevy::time::{Fixed, Time, TimePlugin, TimeUpdateStrategy};
use bevy::window::{ExitCondition, WindowPlugin};
use bevy::winit::WinitPlugin;
use bevy::world_serialization::WorldAsset;
use campfire_actions::{ActionBook, SlotKindBook, SlotKinds};
use campfire_app_threads::OneThreadPlugins;
use campfire_client_files::{HudFile, PickingFile, SelectingFile};
use campfire_common::Tick;
use campfire_geometry::Metric;
use campfire_host::{JoinState, ReceivedTick, ShownTick, TickRun};
use campfire_sim::{EntityIndex, MatchRate, SimTick, Unpredicted};
use campfire_test_packages::TestMode;
use campfire_units::{MapBook, MatchDecks, MatchGround};

use crate::input_map::InputMap;
use crate::selection::Selection;
use crate::view::ViewPlugin;
use crate::view::client_data::ClientLoad;
use crate::view::map_metric::MapMetric;
use crate::view::match_colors::{ColorSources, MatchColors};
use crate::view::match_hud::MatchHud;
use crate::view::match_picking::MatchPicking;
use crate::view::match_selecting::MatchSelecting;
use crate::view::unit_looks::UnitLooks;

/// An app with no window of what a client's match holds before any plugin of the client's end, as
/// `add_match` adds it, with a clock and the assets of meshes and materials, loaded on the test's
/// pools of one thread.
pub(crate) fn view() -> App {
    let mut app = App::new();
    app.add_plugins((OneThreadPlugins, TimePlugin, AssetPlugin::default()));
    app.init_asset::<Mesh>();
    app.init_asset::<StandardMaterial>();
    add_match(&mut app);
    app
}

/// Runs the match of `app` at `hz` ticks a second, the rate of its session and of its clock.
pub(crate) fn at_rate(app: &mut App, hz: u32) {
    let rate = MatchRate::new(NonZeroU32::new(hz).expect("a rate"));
    let mut fixed = app.world_mut().resource_mut::<Time<Fixed>>();
    fixed.set_timestep(rate.length());
    app.insert_resource(rate);
}

/// Has the client of `app` play its match: the second player slot of the lane mode, of its
/// second team, in place of a client that waits for its offer.
pub(crate) fn play(app: &mut App) {
    let hz = NonZeroU32::new(30).expect("a rate");
    let packages = Arc::new(TestMode::Lane.packages());
    app.insert_resource(JoinState::in_match(packages, hz));
}

/// The view of a match with no window: `view` with the view's plugin, which `setup` gives what it
/// adds before the view's first frame, after that frame.
pub(crate) fn match_view(setup: impl FnOnce(&mut App)) -> App {
    let mut app = view();
    app.add_plugins(ViewPlugin);
    setup(&mut app);
    app.update();
    app
}

/// An app of Bevy's default plugins, as a window's end adds them, but with no window, no event
/// loop and no render backend.
pub(crate) fn headless() -> App {
    let mut app = App::new();
    let render = RenderPlugin {
        render_creation: WgpuSettings {
            backends: None,
            ..WgpuSettings::default()
        }
        .into(),
        ..RenderPlugin::default()
    };
    let window = WindowPlugin {
        primary_window: None,
        exit_condition: ExitCondition::DontExit,
        ..WindowPlugin::default()
    };
    app.add_plugins(
        DefaultPlugins
            .set(render)
            .set(window)
            .disable::<WinitPlugin>()
            .disable::<LogPlugin>(),
    );
    app
}

/// Adds to `app` what a client's match holds before any plugin of the client's end: the match's
/// books and tick, empty, a tick predicted the first time, a state received before the first tick,
/// which the client shows, the world's bounds for its map, and its ground, the client's join,
/// waiting for its offer, no looks, an empty selection, the engine's keys, none held, and a clock
/// that moves only as a test sets it.
pub(crate) fn add_match(app: &mut App) {
    app.init_resource::<EntityIndex>();
    app.init_resource::<SimTick>();
    app.insert_resource(ReceivedTick::new(Some(Tick::new(0))));
    app.init_resource::<ShownTick>();
    app.init_resource::<TickRun>();
    app.init_resource::<MapBook>();
    app.insert_resource(MatchGround::of(&MapBook::default()));
    app.init_resource::<MatchDecks>();
    app.init_resource::<ActionBook>();
    app.insert_resource(SlotKindBook::new(SlotKinds::default()));
    let hz = NonZeroU32::new(30).expect("a rate");
    app.insert_resource(JoinState::waiting(Arc::new(TestMode::Lane.packages()), hz));
    app.init_resource::<Selection>();
    app.init_resource::<InputMap>();
    app.init_resource::<ButtonInput<KeyCode>>();
    app.init_resource::<UnitLooks>();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
    Unpredicted::register(app.world_mut());
    app.init_resource::<ClientLoad>();
    app.insert_resource(MapMetric(Metric::Planar));
    app.insert_resource(MatchColors::new(ColorSources {
        player_slots: 4,
        ..ColorSources::default()
    }));
    app.insert_resource(MatchHud(HudFile::default()));
    app.insert_resource(MatchPicking(PickingFile::default()));
    app.insert_resource(MatchSelecting(SelectingFile::default()));
}

/// An app with no window that loads assets on the test's thread from `source` as well, under
/// `id`, a source registered before the asset plugin builds, as Bevy asks.
pub(crate) fn assets_with(id: AssetSourceId<'static>, source: AssetSourceBuilder) -> App {
    let mut app = App::new();
    app.register_asset_source(id, source);
    app.add_plugins((OneThreadPlugins, AssetPlugin::default()));
    app
}

/// An app with no window that loads assets on the test's thread, models among them.
pub(crate) fn assets() -> App {
    let mut app = App::new();
    app.add_plugins((OneThreadPlugins, AssetPlugin::default()));
    app.init_asset::<WorldAsset>();
    app
}

/// Presses the pointer's `button` on `entity`, as a press there comes before a click, and runs a
/// frame.
pub(crate) fn press(app: &mut App, entity: Entity, button: PointerButton) {
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 800,
            height: 600,
        },
        position: Vec2::ZERO,
    };
    app.world_mut().trigger(PointerPress {
        entity,
        pointer: Pointer::new(PointerId::Mouse, location),
        button,
        hit: HitData::new(entity, 0.0, None, None),
        count: 1,
    });
    app.update();
}

/// Clicks `entity` with `button`, as the pointer pressed and released over it, and runs a frame.
pub(crate) fn click(app: &mut App, entity: Entity, button: PointerButton) {
    click_of(app, entity, button, 1);
}

/// Clicks `entity` twice with the primary button, as a double click comes: a click, then a
/// second of the count 2, a frame each.
pub(crate) fn double_click(app: &mut App, entity: Entity) {
    click_of(app, entity, PointerButton::Primary, 1);
    click_of(app, entity, PointerButton::Primary, 2);
}

fn click_of(app: &mut App, entity: Entity, button: PointerButton, count: u8) {
    let location = Location {
        target: NormalizedRenderTarget::None {
            width: 800,
            height: 600,
        },
        position: Vec2::ZERO,
    };
    app.world_mut().trigger(PointerClick {
        entity,
        pointer: Pointer::new(PointerId::Mouse, location),
        button,
        hit: HitData::new(entity, 0.0, None, None),
        duration: Duration::from_millis(80),
        count,
    });
    app.update();
}
