use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::Vec3;
use campfire_sim::SimComponent;
use campfire_states::{NotSent, Replication};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::wander_book::WanderBook;

/// The place a unit ordered to wander wanders about, where it stood as the order came, until
/// another order (04-capabilities/control.md, A wander may be ordered about a place).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(storage = "SparseSet")]
pub struct WanderAbout(pub(crate) Vec3);

impl WanderAbout {
    /// The place it wanders about.
    pub const fn place(self) -> Vec3 {
        self.0
    }

    /// Whether a unit may wander about a place: only in a mode that says how far.
    pub(crate) fn admits(world: &World) -> bool {
        world
            .get_resource::<WanderBook>()
            .is_some_and(|book| book.0.is_some())
    }
}

impl SimComponent for WanderAbout {
    const NAME: &'static str = "orders.wander_about";
    type Host = UnitEntity;

    fn check(&self, world: &World, _: Entity) -> bool {
        Self::admits(world)
    }
}

/// The server's, as the hunt is: a client sees the walks it sets.
impl Replication for WanderAbout {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
