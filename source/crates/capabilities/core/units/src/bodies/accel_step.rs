use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_declarations::PerId;
use campfire_math::Num;
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::bodies::move_step::MoveStep;
use crate::error::NegativeStep;
use crate::kind::unit_entity::UnitEntity;

/// How much faster a walker may move each tick, in meters a tick, never negative: the effect of its
/// acceleration, which its stats give, for a movement model that keeps a velocity
/// (04-capabilities/navigation.md, A mover keeps a velocity).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct AccelStep(Num);

impl AccelStep {
    /// `None` for a negative step.
    pub const fn new(step: Num) -> Option<Self> {
        if step.to_bits() < 0 {
            return None;
        }
        Some(Self(step))
    }

    pub const fn get(self) -> Num {
        self.0
    }
}

/// A snapshot is untrusted, so a negative step fails to decode.
impl TryFrom<Num> for AccelStep {
    type Error = NegativeStep;

    fn try_from(step: Num) -> Result<Self, NegativeStep> {
        Self::new(step).ok_or(NegativeStep)
    }
}

impl From<AccelStep> for Num {
    fn from(step: AccelStep) -> Self {
        step.0
    }
}

impl SimComponent for AccelStep {
    const NAME: &'static str = "units.accel_step";
    type Host = UnitEntity;

    // Its decode keeps it at 0 or more; only a unit that walks speeds up.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world.get::<MoveStep>(entity).is_some()
    }
}

impl Replication for AccelStep {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

impl PerId<UnitType> for AccelStep {
    const SCRIPTS_ONLY: bool = false;
}
