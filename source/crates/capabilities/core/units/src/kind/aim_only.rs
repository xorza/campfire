use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// Marks a unit its player commands only by aims: a move of it is an aim at its point, which no
/// walk takes, and any other order of its player drops, as Zero Hour's gunship of
/// `ForbidPlayerCommands` takes its player's clicks only as its override destination
/// (04-capabilities/airfields.md, A unit may aim only). State every client receives once.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct AimOnly;

impl SimComponent for AimOnly {
    const NAME: &'static str = "units.aim_only";
    type Host = UnitEntity;

    // A capability that aims a unit gives it with its spawn.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for AimOnly {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
