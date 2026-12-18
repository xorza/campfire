use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_math::Distance;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_values::{Team, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A unit seen as another: of the type `unit_type`, of the team `team` and the player `player_slot`, none for one no player owns, which a team that does
/// not regard `team` as one it may attack does not take as an enemy, until a detection of the
/// unit by a team hostile to its own, or its attack target within `reveal_range` of it, ends it
/// (04-capabilities/vision.md, A disguise is a look and a pass). Immutable, so a new disguise is an
/// insert, which every client sees.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Disguise {
    pub unit_type: UnitType,
    pub team: Team,
    pub player_slot: Option<PlayerSlot>,
    pub reveal_range: Option<Distance>,
}

impl SimComponent for Disguise {
    const NAME: &'static str = "units.disguise";
    type Host = UnitEntity;

    // Its effect takes its type and its team from a unit of the match.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Disguise {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
