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

/// How far a walker turns in one tick, in degrees, never negative: the effect of its turn rate,
/// which its stats give (04-capabilities/navigation.md, A walker faces its leg and turns at its
/// turn rate). A walker of none turns at once.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct TurnStep(Num);

impl TurnStep {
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
impl TryFrom<Num> for TurnStep {
    type Error = NegativeStep;

    fn try_from(step: Num) -> Result<Self, NegativeStep> {
        Self::new(step).ok_or(NegativeStep)
    }
}

impl From<TurnStep> for Num {
    fn from(step: TurnStep) -> Self {
        step.0
    }
}

impl SimComponent for TurnStep {
    const NAME: &'static str = "units.turn_step";
    type Host = UnitEntity;

    // Its decode keeps it at 0 or more; only a unit that walks turns.
    fn check(&self, world: &World, entity: Entity) -> bool {
        world.get::<MoveStep>(entity).is_some()
    }
}

impl Replication for TurnStep {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}

impl PerId<UnitType> for TurnStep {
    const SCRIPTS_ONLY: bool = false;
}
