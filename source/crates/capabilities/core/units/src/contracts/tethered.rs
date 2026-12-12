use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A unit tethered to its maker, by stable id: it leaves with no death as its maker dies or leaves,
/// and its maker's `kill_spawns` takes its life, as Zero Hour's remote charge goes with the
/// Colonel who placed it and blows at his command (demolitions-and-mines.md, A remote charge waits
/// for its maker). It comes with its spawn and never changes. State of the server's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
#[serde(transparent)]
pub struct Tethered {
    maker: StableId,
}

impl Tethered {
    pub const fn to(maker: StableId) -> Self {
        Self { maker }
    }

    pub const fn maker(self) -> StableId {
        self.maker
    }
}

impl SimComponent for Tethered {
    const NAME: &'static str = "units.tethered";
    type Host = UnitEntity;

    // Its maker may leave before it, which its pass reads as a maker gone.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Tethered {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
