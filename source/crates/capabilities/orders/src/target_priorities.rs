use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::priority_set_id::PrioritySetId;

/// The set of target priorities a unit ranks its targets by, once a script gave it one
/// (04-capabilities/control.md, A unit may rank its targets by a set of priorities): few units hold
/// one, so it is stored apart.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(storage = "SparseSet")]
#[serde(transparent)]
pub struct TargetPriorities(pub PrioritySetId);

impl SimComponent for TargetPriorities {
    const NAME: &'static str = "orders.target_priorities";
    type Host = UnitEntity;

    // Each id names a set: one no script changed ranks as the default.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

/// The server's, as the scans that read it are (04-capabilities/control.md, The scan is the
/// server's).
impl Replication for TargetPriorities {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
