use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A winged flier that flies off: on along its facing at its speed, with no route and no walk, to
/// the map's bounds, which hold it as they hold every unit. A part of `navigation`'s wings, kept
/// here, as `Destination` is, for a capability above navigation to send a flier off by
/// (04-capabilities/airfields.md, A run flies straight and leaves past the map's bounds).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FliesOff;

impl SimComponent for FliesOff {
    const NAME: &'static str = "units.flies_off";
    type Host = UnitEntity;

    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for FliesOff {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
