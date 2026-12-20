use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::sight::Sight;

/// The sight a call gave a unit in place of its type's, which its stats scale as they scale its
/// type's (04-capabilities/vision.md, A call may give a unit its own sight).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(storage = "SparseSet")]
#[serde(transparent)]
pub struct OwnSight(pub Sight);

impl SimComponent for OwnSight {
    const NAME: &'static str = "vision.own_sight";
    type Host = UnitEntity;

    // Its sight's decode keeps it at 0 or more.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for OwnSight {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
