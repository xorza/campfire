use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::ById;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::wander_data::WanderData;

/// Marks a unit of a type that wanders, from its spawn (04-capabilities/control.md, A unit may
/// wander).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(storage = "SparseSet")]
pub struct Wanders;

impl SimComponent for Wanders {
    const NAME: &'static str = "orders.wanders";
    type Host = UnitEntity;

    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, WanderData>>();
        world
            .get::<UnitType>(entity)
            .is_some_and(|&unit_type| book.is_some_and(|book| book.get(unit_type).is_some()))
    }
}

impl Replication for Wanders {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
