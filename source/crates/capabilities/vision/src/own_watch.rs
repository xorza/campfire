use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::watch::Watch;

/// The watch a call gave a unit in place of its type's, which its stats scale as they scale its
/// type's (04-capabilities/vision.md, A unit watches to its own range).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(storage = "SparseSet")]
#[serde(transparent)]
pub struct OwnWatch(pub Watch);

impl SimComponent for OwnWatch {
    const NAME: &'static str = "vision.own_watch";
    type Host = UnitEntity;

    // Its watch's decode keeps it at 0 or more.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for OwnWatch {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
