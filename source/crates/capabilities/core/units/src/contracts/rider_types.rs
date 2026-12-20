use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// The types of a container's riders, in the order they entered, which interaction writes as its
/// riders change and orders reads to rank a container by its riders, as Zero Hour's
/// `AI::findClosestEnemy` ranks a container by the highest priority of what it holds
/// (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RiderTypes(Vec<UnitType>);

impl RiderTypes {
    /// Its riders' types, in the order they entered.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = UnitType> + '_ {
        self.0.iter().copied()
    }

    /// Holds `types`, in their order, in place of those it held.
    pub fn set(&mut self, types: impl IntoIterator<Item = UnitType>) {
        self.0.clear();
        self.0.extend(types);
    }
}

impl SimComponent for RiderTypes {
    const NAME: &'static str = "units.rider_types";
    type Host = UnitEntity;

    // Its riders, which units does not know, are interaction's: a rider that entered or left
    // shows in it once interaction's pass runs after the change.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

/// The server's, as the scans that read it are.
impl Replication for RiderTypes {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
