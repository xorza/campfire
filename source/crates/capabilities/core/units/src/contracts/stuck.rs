use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A unit stuck to its host, by stable id: it stands at its host's place each tick after the
/// moves, and leaves with no death as its host dies or leaves, as Zero Hour's `StickyBombUpdate`
/// rides its target and goes with it (demolitions-and-mines.md, A charge is a unit stuck to its
/// target). It comes with its spawn and never changes. State of the server's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
#[serde(transparent)]
pub struct Stuck {
    host: StableId,
}

impl Stuck {
    pub const fn to(host: StableId) -> Self {
        Self { host }
    }

    pub const fn host(self) -> StableId {
        self.host
    }
}

impl SimComponent for Stuck {
    const NAME: &'static str = "units.stuck";
    type Host = UnitEntity;

    // Its host may leave before it, which its pass reads as a host gone.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Stuck {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
