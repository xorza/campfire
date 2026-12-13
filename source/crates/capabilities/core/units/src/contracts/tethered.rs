use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// A unit tethered to its maker, by stable id, as `tether` ends it: its maker's `end_tethered`
/// ends it, as Zero Hour's remote charge blows at the command of the Colonel who placed it
/// (04-capabilities/actions.md, A remote charge waits for its maker; 04-capabilities/actions.md, A
/// tie names its end). It comes with its spawn and never changes. State of the server's.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable)]
pub struct Tethered {
    maker: StableId,
    tether: Tether,
}

/// How a tethered unit ends as its maker dies or leaves: it leaves with no death, as a remote
/// charge goes with its Colonel; it stays orphaned, its tie gone, as a mine regrows no more
/// once the building that laid it is gone; or it dies, as a drone falls with its vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tether {
    Leaves,
    Orphans,
    Dies,
}

impl Tethered {
    pub const fn to(maker: StableId, tether: Tether) -> Self {
        Self { maker, tether }
    }

    pub const fn maker(self) -> StableId {
        self.maker
    }

    pub const fn tether(self) -> Tether {
        self.tether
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
