use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// An aircraft of a run, which leaves the match with no death once it flies off past the map's
/// bounds (strikes-from-the-air.md, A run flies straight and leaves past the map's bounds).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run;

impl SimComponent for Run {
    const NAME: &'static str = "airfields.run";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Run {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
