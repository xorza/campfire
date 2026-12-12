use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::{Facing, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A felled unit: the way it falls, away from the crusher that felled it on the ground plane,
/// and the tick it was felled, from which a client draws its fall. It is inserted once, never
/// changed (crush-and-topple.md, A type may topple).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Toppled {
    pub away: Facing,
    pub at: Tick,
}

impl SimComponent for Toppled {
    const NAME: &'static str = "navigation.toppled";
    type Host = UnitEntity;

    // A facing is any angle, and its tick within the limit its decode keeps.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Toppled {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
