use bevy::app::{App, PreUpdate};
use bevy::ecs::query::{Allow, With};
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Query, Res, ResMut};
use bevy::input::keyboard::{KeyCode, keyboard_input_system};
use bevy::input::mouse::{MouseButton, mouse_button_input_system};
use bevy::input::{ButtonInput, InputSystems};
use bevy::picking::PickingSettings;
use bevy::picking::pointer::PointerLocation;
use bevy::state::state::{NextState, OnEnter, OnExit, State};
use bevy::window::{CursorOptions, PrimaryWindow};
use campfire_mode::{MatchEnd, MatchStage};
use campfire_sim::Unpredicted;

use crate::input_map::{Act, InputMap};
use crate::input_mode::InputMode;
use crate::selection::Selection;
use crate::view::camera_rig::CameraRig;

/// The player's input while a scene holds it: the input's mode is off, each click and key goes
/// before any reader of the frame's sees it but those of the client itself, and the cursor is
/// hidden, over nothing, as `doDisableInput` leaves them.
#[derive(Debug)]
pub(super) struct HeldInput;

impl HeldInput {
    /// The acts of the client itself, which a scene leaves the player, as `CommandXlat` lets the
    /// system's messages through.
    const KEPT: [Act; 7] = [
        Act::Pause,
        Act::Slower,
        Act::Faster,
        Act::Save,
        Act::Load,
        Act::Report,
        Act::Vitals,
    ];

    pub(super) fn add(app: &mut App) {
        app.add_systems(
            PreUpdate,
            Self::hold
                .in_set(InputSystems)
                .after(keyboard_input_system)
                .after(mouse_button_input_system),
        );
        app.add_systems(OnEnter(InputMode::Off), Self::take);
        app.add_systems(OnExit(InputMode::Off), Self::give_back);
    }

    /// Turns the input's mode off while a scene holds the input of a match that has not ended, and
    /// on as it stops, and drops the clicks and keys of a frame it is held in.
    fn hold(
        stages: Query<'_, '_, &MatchStage, Allow<Unpredicted>>,
        ends: Query<'_, '_, (), (With<MatchEnd>, Allow<Unpredicted>)>,
        (mode, mut next): (Res<'_, State<InputMode>>, ResMut<'_, NextState<InputMode>>),
        input: Res<'_, InputMap>,
        (mut keys, mut buttons): (
            ResMut<'_, ButtonInput<KeyCode>>,
            ResMut<'_, ButtonInput<MouseButton>>,
        ),
    ) {
        let held = stages.single().is_ok_and(|stage| stage.input_held) && ends.is_empty();
        if !held {
            if *mode.get() == InputMode::Off {
                next.set(InputMode::Select);
            }
            return;
        }
        next.set_if_different(InputMode::Off);
        buttons.reset_all();
        if !Self::KEPT.iter().any(|&act| input.pressed(act, &keys)) {
            InputMap::drop_keys(&mut keys);
        }
    }

    /// Selects nothing, lets go of the camera, and hides the cursor, over nothing.
    fn take(
        mut selection: ResMut<'_, Selection>,
        mut rig: ResMut<'_, CameraRig>,
        mut picking: ResMut<'_, PickingSettings>,
        mut pointers: Query<'_, '_, &mut PointerLocation>,
        mut cursors: Query<'_, '_, &mut CursorOptions, With<PrimaryWindow>>,
    ) {
        selection.clear();
        rig.let_go();
        picking.is_input_enabled = false;
        for mut pointer in &mut pointers {
            pointer.location = None;
        }
        for mut cursor in &mut cursors {
            cursor.visible = false;
        }
    }

    fn give_back(
        mut picking: ResMut<'_, PickingSettings>,
        mut cursors: Query<'_, '_, &mut CursorOptions, With<PrimaryWindow>>,
    ) {
        picking.is_input_enabled = true;
        for mut cursor in &mut cursors {
            cursor.visible = true;
        }
    }
}
