use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::PerId;
use campfire_math::{Distance, Num};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::bodies::body::Body;
use crate::kind::unit_entity::UnitEntity;

/// How far a unit walks in one tick, in meters, a length: the effect of its move speed, which
/// its stats give. A snapshot is untrusted, so a negative step fails to decode, as a distance
/// does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MoveStep(Distance);

impl MoveStep {
    /// `None` for a negative step.
    pub const fn new(step: Num) -> Option<Self> {
        match Distance::new(step) {
            Some(step) => Some(Self(step)),
            None => None,
        }
    }

    pub const fn get(self) -> Num {
        self.0.get()
    }
}

impl SimComponent for MoveStep {
    const NAME: &'static str = "units.move_step";
    type Host = UnitEntity;

    // Its decode keeps it at 0 or more; a unit that walks has a circle for a body, or none, as
    // a box never walks.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world
            .get::<Body>(entity)
            .is_none_or(|body| body.radius().is_some())
    }
}

impl Replication for MoveStep {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

impl PerId<UnitType> for MoveStep {
    const SCRIPTS_ONLY: bool = false;
}
