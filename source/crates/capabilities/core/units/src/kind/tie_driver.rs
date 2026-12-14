use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// Marks a unit that drives the units tied to it: a move of it, though it walks not, is an aim,
/// their goal, as Zero Hour's Particle Cannon's beam goes where its player clicks with its building
/// selected (04-capabilities/production.md, A tied unit may be driven). State every client receives
/// once.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct TieDriver;

impl SimComponent for TieDriver {
    const NAME: &'static str = "units.tie_driver";
    type Host = UnitEntity;

    // Its type drives, which the check of its drive, production's, holds.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for TieDriver {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
