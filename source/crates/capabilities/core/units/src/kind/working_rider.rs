use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_values::ActionId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// Marks a rider that works inside its container, by the action it works, out of the world as
/// every rider is: the casts and the channels name it, by `Casting`, beside the units in the world
/// (04-capabilities/interaction.md, A rider may work inside). Interaction sets it as the rider
/// enters, orders its work while nothing else is under way, and takes it as the rider leaves:
/// interaction's state, kept here, as `FiringRider` is, so the casts name it with no dependency on
/// interaction.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
#[serde(transparent)]
pub struct WorkingRider(ActionId);

impl WorkingRider {
    pub const fn new(action: ActionId) -> Self {
        Self(action)
    }

    /// The action it works.
    pub const fn action(self) -> ActionId {
        self.0
    }
}

impl SimComponent for WorkingRider {
    const NAME: &'static str = "units.working_rider";
    type Host = UnitEntity;

    // An action no slot of the rider holds orders nothing.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for WorkingRider {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
