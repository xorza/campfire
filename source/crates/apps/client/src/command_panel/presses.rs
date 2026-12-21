use std::fmt;

use bevy::ecs::system::{Commands, Res, ResMut, SystemParam};
use bevy::state::state::NextState;
use campfire_session::PendingOrders;
use campfire_sim::StableId;
use campfire_values::ActionId;

use crate::command_panel::aimed_command::{AimedCommand, PointCommand};
use crate::command_panel::button::{Button, Pressed};
use crate::input_mode::InputMode;
use crate::orders::cast_takes::CastTakes;
use crate::selection::Selection;
use crate::view::unit_looks::UnitLooks;

/// What a press of a button orders and starts: the selection, which a command orders, the
/// buildings' angles, which a build's preview takes, the orders sent, and the input's mode.
#[derive(SystemParam)]
pub(super) struct Presses<'w, 's> {
    selection: Res<'w, Selection>,
    looks: Res<'w, UnitLooks>,
    orders: ResMut<'w, PendingOrders>,
    mode: ResMut<'w, NextState<InputMode>>,
    commands: Commands<'w, 's>,
}

impl Presses<'_, '_> {
    /// Presses `button` of `unit`'s.
    pub(super) fn press(&mut self, unit: StableId, button: Button) {
        let angle = |building| self.looks.placement_angle(building);
        let pressed = button.pressed(unit, &self.selection, angle);
        self.start(pressed);
    }

    /// Presses the cast of `unit`'s `slot`, of its action `action` that takes `takes`, as a
    /// button of it does.
    pub(super) fn cast(&mut self, unit: StableId, slot: u8, action: ActionId, takes: CastTakes) {
        self.start(Some(Pressed::cast(unit, slot, action, takes)));
    }

    /// Starts placing the player's beacon, at the point the next left click on the ground picks
    /// (04-capabilities/control.md, Beacons).
    pub(super) fn place_beacon(&mut self) {
        self.start(Some(Pressed::Aim(AimedCommand::Point(
            PointCommand::Beacon,
        ))));
    }

    /// Starts what a press does, none for a press that does nothing.
    fn start(&mut self, pressed: Option<Pressed>) {
        match pressed {
            Some(Pressed::Order(order)) => self.orders.push(order),
            Some(Pressed::Place(placing)) => {
                self.commands.insert_resource(placing);
                self.mode.set_if_different(InputMode::Place);
            }
            Some(Pressed::Aim(aiming)) => {
                self.commands.insert_resource(aiming);
                self.mode.set_if_different(InputMode::Aim);
            }
            None => {}
        }
    }
}

/// A system param holds borrows of the world, whose fields print nothing of use.
impl fmt::Debug for Presses<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Presses")
    }
}
