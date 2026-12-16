use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// The unit a builder or a site rebuilds for, a part of each that a rebuild spawns, the server's
/// alone (04-capabilities/production.md, A hole rebuilds its building).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RebuildOf(pub(crate) StableId);

impl SimComponent for RebuildOf {
    const NAME: &'static str = "production.rebuild_of";
    type Host = UnitEntity;

    // Any unit by its stable id, which may be gone.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for RebuildOf {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
