use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_sim::{SimComponent, StableId};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::unit_entity::UnitEntity;

/// The first rider of a container that hides by its rider's stealth, which interaction writes as
/// its riders change and vision reads to hide the container by the rider's stealth, as Zero Hour's
/// `StealthUpdate` of `UseRiderStealth` takes its first rider as its stealth's owner
/// (04-capabilities/vision.md, A container may hide as its rider does).
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StealthRider(Option<StableId>);

impl StealthRider {
    pub const fn new(rider: Option<StableId>) -> Self {
        Self(rider)
    }

    /// Its first rider, while one rides.
    pub const fn get(self) -> Option<StableId> {
        self.0
    }
}

impl SimComponent for StealthRider {
    const NAME: &'static str = "units.stealth_rider";
    type Host = UnitEntity;

    // A rider that left shows its container the tick its riders change, which interaction writes
    // before vision reads it.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for StealthRider {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
