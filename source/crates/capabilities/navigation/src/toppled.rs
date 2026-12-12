use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::{Facing, MoveStep, UnitEntity};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A felled unit: the way it falls, away from the crusher that felled it on the ground plane, the
/// crusher's move step, whose speed its fall takes, and the tick it was felled, from which a client
/// draws its fall. It is inserted once, never changed (04-capabilities/navigation.md, A type may
/// topple).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Toppled {
    pub away: Facing,
    pub step: MoveStep,
    pub at: Tick,
}

impl SimComponent for Toppled {
    const NAME: &'static str = "navigation.toppled";
    type Host = UnitEntity;

    // A facing is any angle, a step at least 0 and a tick within the limits their decodes keep.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Toppled {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
