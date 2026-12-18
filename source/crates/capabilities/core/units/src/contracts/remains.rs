use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::{ById, PerId};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnce};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;
use crate::map::surface::Surface;

/// The surface the static body of a unit is of once the unit is dead, of a type of `remains`: it
/// blocks the walkers that do not move on it for as long as the dead unit stays, and a build
/// clears it (04-capabilities/navigation.md, A dead body leaves ground of its remains;
/// 04-capabilities/production.md, A build clears the remains under it).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Remains(pub Surface);

impl PerId<UnitType> for Remains {
    const SCRIPTS_ONLY: bool = false;
}

impl SimComponent for Remains {
    const NAME: &'static str = "units.remains";
    type Host = UnitEntity;

    // Its type's own.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let book = world.get_resource::<ById<UnitType, Self>>();
        let typed = world.get::<UnitType>(entity);
        typed.is_some_and(|&unit_type| book.and_then(|book| book.get(unit_type)) == Some(self))
    }
}

impl Replication for Remains {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnce;
}
