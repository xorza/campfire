use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_names::MatchNames;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::UnitEntity;
use campfire_values::NameId;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::stance_id::StanceId;

/// The stance a call gave a unit, `id`, which holds while the unit keeps the owner it had then,
/// `owner`, none for a unit of no player (04-capabilities/control.md, A unit may hold a stance).
/// Immutable, so a new stance is an insert, which every client sees.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable, storage = "SparseSet")]
pub struct UnitStance {
    pub id: StanceId,
    pub owner: Option<PlayerSlot>,
}

impl SimComponent for UnitStance {
    const NAME: &'static str = "orders.stance";
    type Host = UnitEntity;

    // A snapshot is untrusted: its stance is one the mode names.
    fn check(&self, world: &World, _: Entity) -> bool {
        self.id.index() < world.resource::<MatchNames>().count::<StanceId>()
    }
}

impl Replication for UnitStance {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
