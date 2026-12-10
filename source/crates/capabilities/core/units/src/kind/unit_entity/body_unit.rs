use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{EntityKind, KindAudience};
use campfire_sim::{KindMarker, SimComponent, StableId};
use campfire_states::{Replication, SentOnce};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::entity_kinds::EntityKinds;
use crate::kind::unit_entity::UnitEntity;

/// The kind of a unit with a body of its own, which a mode, a train or a test spawns: every unit
/// but a delivery. It is state, so a unit stays of its kind through a restore.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable, on_add = EntityKinds::one)]
#[require(UnitEntity)]
pub struct BodyUnit;

impl KindMarker for BodyUnit {}

impl EntityKind for BodyUnit {
    const AUDIENCE: KindAudience = KindAudience::Seers;
    const OWNER_PREDICTS: bool = true;
}

impl SimComponent for BodyUnit {
    const NAME: &'static str = "units.body_unit";
    type Host = Self;

    // A unit of a named id would stand where a player's or the match's entity is looked for; and
    // an entity is of one kind.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world
            .get::<StableId>(entity)
            .is_some_and(|id| id.is_allocated())
            && EntityKinds::is_alone(world, entity)
    }
}

impl Replication for BodyUnit {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
