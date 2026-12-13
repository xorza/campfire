use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A unit stuck to its host, by stable id, as `stick` ends it: it stands at its host's place each
/// tick after the moves, as Zero Hour's `StickyBombUpdate` rides its target
/// (04-capabilities/actions.md, A charge is a unit stuck to its target). It comes with its spawn
/// and never changes. State of the server's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Stuck {
    host: StableId,
    stick: Stick,
}

/// How a stuck unit ends with its host: a rider leaves with no death as its host dies or leaves,
/// as a charge goes with its target; a trap dies as its host dies, and as a unit not friendly to
/// it acts on its host where its action trips, as a booby trap goes off
/// (04-capabilities/actions.md, A booby trap goes off as its building is used).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stick {
    Rider,
    Trap,
}

impl Stuck {
    pub const fn to(host: StableId, stick: Stick) -> Self {
        Self { host, stick }
    }

    pub const fn host(self) -> StableId {
        self.host
    }

    pub const fn stick(self) -> Stick {
        self.stick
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
