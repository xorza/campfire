use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::SimComponent;
use campfire_states::{Replication, SentPredicted};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::contracts::destination::WalkGoal;
use crate::kind::unit_entity::UnitEntity;

/// The most a unit walks in a tick on one walk, a part of each unit that walks: a formation's
/// slowest member's step, which holds while the unit walks to the walk's point, so a walk to any
/// other goal takes the unit's own step (04-capabilities/control.md, A formation keeps its offsets
/// at its slowest pace). An order sets it, a `Walk` drops it, and `navigation` reads it, through
/// `units` as `Destination`.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WalkPace(Option<PacedWalk>);

/// A walk at a pace: its goal, and the most its unit walks in a tick on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PacedWalk {
    pub goal: Vec3,
    pub step: Distance,
}

impl WalkPace {
    /// No pace: the unit walks at its own step.
    pub const NONE: Self = Self(None);

    /// The pace of `step` on the walk to `goal`.
    pub const fn to(goal: Vec3, step: Distance) -> Self {
        Self(Some(PacedWalk { goal, step }))
    }

    /// The step of a unit of its own `step` walking to `goal`: the least of its own and the
    /// pace's while it walks to the pace's point.
    pub fn step(self, goal: Option<WalkGoal>, step: Num) -> Num {
        match self.0 {
            Some(paced) if goal == Some(WalkGoal::Point(paced.goal)) => step.min(paced.step.get()),
            _ => step,
        }
    }

    pub const fn get(self) -> Option<PacedWalk> {
        self.0
    }
}

impl SimComponent for WalkPace {
    const NAME: &'static str = "units.pace";
    type Host = UnitEntity;

    // Its goal lies within the world's bound, as a destination's does.
    fn check(&self, _: &World, _: Entity) -> bool {
        self.0.is_none_or(|paced| paced.goal.within_bound())
    }
}

/// Public and predicted, as the destination it holds for is.
impl Replication for WalkPace {
    const KIND: DataKind = DataKind::Unit;
    type Sending = SentPredicted;
}
