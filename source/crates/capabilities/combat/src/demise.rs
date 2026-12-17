use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentOnInsert};
use campfire_units::UnitEntity;
use campfire_values::{DeathKind, UnitType};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::death_way_id::DeathWayId;
use crate::on_death::OnDeath;

/// How a dead unit died: the kind of its death, the way of its type's death it took, none of a
/// death no way took (04-capabilities/combat.md, A death takes a way of its type), and whether its
/// own damage killed it, as a suicide does (04-capabilities/combat.md, A death says whether its
/// unit killed itself). It is inserted as the unit dies, never changed in place, and reaches each
/// client that holds its unit, which plays the way's look and the effects of its kind, and tells
/// its player of a unit lost to another's hand.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Demise {
    pub kind: DeathKind,
    pub way: Option<TakenWay>,
    pub by_itself: bool,
}

/// A way a death took, and the tick its middle plays at, which the server draws as Zero Hour's
/// slow death draws its midpoint, so each client plays it at one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakenWay {
    pub id: DeathWayId,
    pub middle: Tick,
}

impl SimComponent for Demise {
    const NAME: &'static str = "combat.demise";
    type Host = UnitEntity;

    /// Its way is one of its unit's type's.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let Some(TakenWay { id: way, middle: _ }) = self.way else {
            return true;
        };
        let unit_type = world.get::<UnitType>(entity);
        let deaths = world.get_resource::<ById<UnitType, OnDeath>>();
        let death = unit_type
            .zip(deaths)
            .and_then(|(&unit_type, deaths)| deaths.get(unit_type));
        death.is_some_and(|death| way.index() < death.ways())
    }
}

impl Replication for Demise {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnInsert;
}
