use bevy::app::{App, Plugin, Startup, Update};
use bevy::camera::{Camera3d, PerspectiveProjection, Projection};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::message::MessageReader;
use bevy::ecs::query::{Allow, Changed, With};
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::schedule::common_conditions::{not, resource_exists};
use bevy::ecs::system::{Commands, Local, Query, Res, ResMut, Single};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input::mouse::{MouseButton, MouseScrollUnit, MouseWheel};
use bevy::math::{Rect, Vec2, Vec3};
use bevy::pbr::ScreenSpaceTransmission;
use bevy::state::condition::in_state;
use bevy::time::Time;
use bevy::transform::components::Transform;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, Window};
use campfire_host::ReportCamera;
use campfire_sim::{MatchRate, Position, StableId, Unpredicted};
use campfire_units::{Owner, PlayArea};

use crate::input_map::{Act, ChordRow, InputMap};
use crate::input_mode::InputMode;
use crate::own_player::OwnPlayer;
use crate::player_settings;
use crate::view::camera_rig::{CameraRig, CameraTurn, ScreenPoint, Zoom};
use crate::view::client_data::ClientLoad;
use crate::view::float_num::{self, FloatNum};
use crate::view::ground_heights::GroundHeights;
use crate::view::homed::Homed;
use crate::view::saved_views::SavedViews;
use crate::view::scene_camera::SceneCamera;
use crate::view::scene_lights::EXPOSURE;
use crate::view::view_shake::ViewShake;
use crate::view::view_systems::ViewSystems;
use crate::view::view_tremor::ViewTremor;

/// The player's camera, as its package's camera file and the key map move it: the scroll chords and
/// the window's edges scroll it, the wheel and the zoom chords zoom it, the turn chords turn it, a
/// drag of the middle button pans it, keeping the ground it grabbed under the cursor, as an
/// editor's and an RTS's do, and with the orbit's modifiers orbits it, turning and tilting; a click
/// of the middle button or the reset chord sets it back, and a view's save chord keeps its pose,
/// which its recall chord returns to. It starts over the middle of the map's
/// heightmap, or the origin, then over the player's first unit as the client first holds one, as
/// Zero Hour starts its camera over the player's start, which a shrouded map's middle hides; or
/// where a replayed report's camera stood, `start` (02-engine-core.md, The camera starts over the
/// player's first unit). A scene of the match's moves it too, until the player does. It stays over
/// the match's play area on the heightmap. The window keeps the cursor within it while it has the focus, so the cursor
/// reaches the edges that scroll, and lets it go when it loses the focus.
#[derive(Debug)]
pub(crate) struct PlayerCameraPlugin {
    pub(crate) start: Option<ReportCamera>,
}

/// Where a replayed report's camera stood, where the player's starts (08-sessions.md, The client
/// opens a report).
#[derive(Resource, Debug)]
struct CameraStart(ReportCamera);

/// The primary window and its cursor, in a frame the window changed.
type FocusChanged<'w, 's> = Query<
    'w,
    's,
    (&'static Window, &'static mut CursorOptions),
    (With<PrimaryWindow>, Changed<Window>),
>;

/// The pixels of a trackpad's scroll that count as a notch of a wheel.
const PIXELS_PER_NOTCH: f32 = 50.0;

impl Plugin for PlayerCameraPlugin {
    fn build(&self, app: &mut App) {
        if let Some(start) = self.start {
            app.insert_resource(CameraStart(start));
            app.insert_resource(Homed);
        }
        app.init_resource::<SavedViews>();
        app.init_resource::<SceneCamera>();
        app.init_resource::<ViewTremor>();
        app.add_systems(Startup, Self::spawn);
        app.add_systems(
            Update,
            (
                Self::keep_within,
                Self::home.run_if(not(resource_exists::<Homed>)),
                Self::views,
                Self::steer.run_if(not(in_state(InputMode::Off))),
                SceneCamera::direct.run_if(resource_exists::<MatchRate>),
                ViewTremor::play.run_if(resource_exists::<MatchRate>),
                ViewTremor::step.run_if(resource_exists::<MatchRate>),
                Self::place.run_if(Self::is_moved),
            )
                .chain()
                .before(ViewSystems),
        );
        app.add_systems(Update, Self::confine);
    }
}

impl PlayerCameraPlugin {
    fn spawn(
        (load, heights): (Res<'_, ClientLoad>, Option<Res<'_, GroundHeights>>),
        (input, start): (Res<'_, InputMap>, Option<Res<'_, CameraStart>>),
        mut commands: Commands<'_, '_>,
    ) {
        let file =
            player_settings::camera(&load.settings, load.camera.unwrap_or(CameraRig::DEFAULT));
        let grid = heights.as_deref().map(GroundHeights::grid);
        let bounds = grid.map(|grid| {
            let [x, z] = grid.origin().map(FloatNum::float);
            let [far_x, far_z] = grid.far_corner().map(FloatNum::float);
            [
                Vec2::new(x.min(far_x), z.min(far_z)),
                Vec2::new(x.max(far_x), z.max(far_z)),
            ]
        });
        let pivot = bounds.map_or(Vec2::ZERO, |[least, most]| (least + most) / 2.0);
        let mut rig = CameraRig::new(file, pivot, bounds).with_press(input.press());
        if let Some(CameraStart(start)) = start.as_deref() {
            rig.put(start);
        }
        // No tonemapping: the default one needs lookup tables the client does not build with. With
        // none, Bevy dithers nothing, so the dither its camera requires goes too. Its view copies
        // what the opaque pass drew for the smudges, a frame of none copying nothing
        // (02-engine-core.md, A smudge bends what lies behind it).
        commands.spawn((
            Camera3d::default(),
            Tonemapping::None,
            DebandDither::Disabled,
            ScreenSpaceTransmission::default(),
            EXPOSURE,
            rig.transform(0.0),
        ));
        commands.insert_resource(rig);
    }

    /// Keeps the camera over the match's play area, as that changes
    /// (03-game-scripting.md, A mode moves the play area).
    fn keep_within(
        area: Query<'_, '_, &PlayArea, (Changed<PlayArea>, Allow<Unpredicted>)>,
        mut rig: ResMut<'_, CameraRig>,
    ) {
        if let Ok(area) = area.single() {
            let Rect { min, max } = float_num::rect(area.bounds());
            rig.keep_within([min, max]);
        }
    }

    /// Puts the camera over the player's first unit, of the least stable id, as the client first
    /// holds one of the player's.
    fn home(
        own: OwnPlayer<'_, '_>,
        units: Query<'_, '_, (&StableId, &Owner, &Position), Allow<Unpredicted>>,
        mut rig: ResMut<'_, CameraRig>,
        mut commands: Commands<'_, '_>,
    ) {
        let Some(player_slot) = own.player_slot() else {
            return;
        };
        let owned = units
            .iter()
            .filter(|(_, owner, _)| owner.player_slot() == player_slot);
        let Some((_, _, position)) = owned.min_by_key(|&(&id, _, _)| id) else {
            return;
        };
        let at = position.get();
        rig.look_at(Vec2::new(at.x.float(), at.z.float()));
        commands.insert_resource(Homed);
    }

    /// Saves the rig's pose as the view of each save chord that went down this frame, then sets
    /// the rig to the view of each recall chord that did, within its limits; a view never saved
    /// recalls nothing (02-engine-core.md, A view is the camera's pose).
    fn views(
        (keys, input): (Res<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        mut saved: ResMut<'_, SavedViews>,
        mut rig: ResMut<'_, CameraRig>,
    ) {
        let pressed = |row| {
            let chords = input.row(row).iter().enumerate();
            chords
                .filter_map(|(slot, &chord)| InputMap::chord_pressed(chord, &keys).then_some(slot))
        };
        for slot in pressed(ChordRow::ViewSave) {
            saved.save(slot, rig.pose());
        }
        for slot in pressed(ChordRow::ViewRecall) {
            if let Some(pose) = saved.recall(slot) {
                rig.set_pose(pose);
            }
        }
    }

    /// Moves the camera by this frame's keys, wheel and cursor.
    fn steer(
        (keys, input): (Res<'_, ButtonInput<KeyCode>>, Res<'_, InputMap>),
        buttons: Res<'_, ButtonInput<MouseButton>>,
        mut wheel: MessageReader<'_, '_, MouseWheel>,
        window: Single<'_, '_, &Window, With<PrimaryWindow>>,
        time: Res<'_, Time>,
        heights: Option<Res<'_, GroundHeights>>,
        mut rig: ResMut<'_, CameraRig>,
    ) {
        let seconds = time.delta_secs();
        let now = time.elapsed_secs_f64();
        let held = |act| input.is_held(act, &keys);
        let axis = |minus: bool, plus: bool| f32::from(i8::from(plus) - i8::from(minus));
        let cursor = window.cursor_position();
        let width = rig.edge();
        let edge = |at: Option<f32>, size: f32| {
            at.map_or([false; 2], |at| [at < width, at >= size - width])
        };
        let [left, right] = edge(cursor.map(|cursor| cursor.x), window.width());
        let [top, bottom] = edge(cursor.map(|cursor| cursor.y), window.height());
        let across = axis(
            held(Act::ScrollLeft) || left,
            held(Act::ScrollRight) || right,
        );
        let along = axis(held(Act::ScrollDown) || bottom, held(Act::ScrollUp) || top);
        if across != 0.0 || along != 0.0 {
            rig.scroll(across, along, seconds);
        }
        let notches: f32 = wheel
            .read()
            .map(|turn| match turn.unit {
                MouseScrollUnit::Line => turn.y,
                MouseScrollUnit::Pixel => turn.y / PIXELS_PER_NOTCH,
            })
            .sum();
        if notches != 0.0 {
            rig.wheel(notches);
        }
        match (held(Act::ZoomIn), held(Act::ZoomOut)) {
            (true, false) => rig.zoom_key(Zoom::In, seconds),
            (false, true) => rig.zoom_key(Zoom::Out, seconds),
            _ => {}
        }
        match (held(Act::TurnLeft), held(Act::TurnRight)) {
            (true, false) => rig.turn_key(CameraTurn::Clockwise, seconds),
            (false, true) => rig.turn_key(CameraTurn::Counterclockwise, seconds),
            _ => {}
        }
        if input.pressed(Act::ResetCamera, &keys) {
            rig.reset();
        }
        if let Some(cursor) = cursor {
            if buttons.just_pressed(MouseButton::Middle) {
                if input.orbits(&keys) {
                    rig.press_orbit(cursor, now);
                } else {
                    let pivot = rig.pivot();
                    let ground = heights
                        .as_deref()
                        .map_or(0.0, |heights| heights.at(pivot.x, pivot.y));
                    let screen = Vec2::new(window.width(), window.height());
                    rig.press_pan(ScreenPoint { cursor, screen }, ground, now);
                }
            }
            // A rig changes only as it moves, so the camera is placed only then.
            if rig.is_dragging() {
                rig.drag_to(cursor);
            }
        }
        if buttons.just_released(MouseButton::Middle) && rig.is_dragging() {
            rig.release(now);
        }
    }

    /// Whether the camera's place or field of view may differ from the rig's: the rig moved, or
    /// the window changed its size, not merely its cursor.
    fn is_moved(
        (rig, shake, tremor): (
            Res<'_, CameraRig>,
            Option<Res<'_, ViewShake>>,
            Res<'_, ViewTremor>,
        ),
        window: Option<Single<'_, '_, &Window, With<PrimaryWindow>>>,
        mut shown_size: Local<'_, Vec2>,
    ) -> bool {
        let size = window.map_or(Vec2::ZERO, |window| window.size());
        let resized = *shown_size != size;
        *shown_size = size;
        rig.is_changed()
            || resized
            || tremor.is_changed()
            || shake.is_some_and(|shake| shake.is_changed())
    }

    /// Keeps the cursor within the window while the window has the focus, and lets it go when
    /// the window loses it, as a window's focus changes.
    fn confine(mut windows: FocusChanged<'_, '_>) {
        for (window, mut cursor) in &mut windows {
            let grab = if window.focused {
                CursorGrabMode::Confined
            } else {
                CursorGrabMode::None
            };
            if cursor.grab_mode != grab {
                cursor.grab_mode = grab;
            }
        }
    }

    /// Puts the camera where the rig says, its pivot on the ground, moved with its pivot by the
    /// view's shake, in a mode of effects (02-engine-core.md, A shake is an effect's), and turned by
    /// its tremors, its field of view on the window's shape, and its far plane past the map's far
    /// corner, a power of two, so it seldom moves.
    fn place(
        (rig, shake, tremor): (
            Res<'_, CameraRig>,
            Option<Res<'_, ViewShake>>,
            Res<'_, ViewTremor>,
        ),
        heights: Option<Res<'_, GroundHeights>>,
        window: Single<'_, '_, &Window, With<PrimaryWindow>>,
        camera: Single<'_, '_, (&mut Transform, &mut Projection), With<Camera3d>>,
    ) {
        let pivot = rig.pivot();
        let ground = heights
            .as_deref()
            .map_or(0.0, |heights| heights.at(pivot.x, pivot.y));
        let (mut transform, mut projection) = camera.into_inner();
        let mut placed = rig.transform(ground);
        if let Some(shake) = shake {
            let offset = shake.offset();
            placed.translation += Vec3::new(offset.x, 0.0, offset.y);
        }
        placed.rotation *= tremor.rotation();
        if *transform != placed {
            *transform = placed;
        }
        let aspect = window.width() / window.height().max(1.0);
        let fov = rig.vertical_fov(aspect);
        let least = PerspectiveProjection::default().far;
        let far = rig.reach().max(least).log2().ceil().exp2();
        if let Projection::Perspective(shown) = &*projection
            && [shown.fov, shown.far].map(f32::to_bits) == [fov, far].map(f32::to_bits)
        {
            return;
        }
        *projection = Projection::Perspective(PerspectiveProjection {
            fov,
            far,
            ..PerspectiveProjection::default()
        });
    }
}

#[cfg(test)]
mod tests;
