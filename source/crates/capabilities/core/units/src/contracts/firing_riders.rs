use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{Replication, SentOnChange};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// The riders of a container that fire from it, in the order they entered, which interaction
/// writes as its riders and their fire change and orders reads to pass an attack the container is
/// ordered to them, as Zero Hour's `TransportAIUpdate` passes its attack to its riders
/// (04-capabilities/interaction.md, A container's attack is its riders').
#[derive(Component, Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FiringRiders(Vec<StableId>);

impl FiringRiders {
    /// Its riders that fire, in the order they entered.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = StableId> + '_ {
        self.0.iter().copied()
    }

    /// Holds `riders`, in their order, in place of those it held.
    pub fn set(&mut self, riders: impl IntoIterator<Item = StableId>) {
        self.0.clear();
        self.0.extend(riders);
    }
}

impl SimComponent for FiringRiders {
    const NAME: &'static str = "units.firing_riders";
    type Host = UnitEntity;

    // A rider's fire may change after the container's riders are read in a tick, as the arming
    // of a container's tags marks its riders by commands, which interaction reads the tick after.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for FiringRiders {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentOnChange;
}
