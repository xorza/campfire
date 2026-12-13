use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::PerId;
use campfire_math::Num;
use campfire_sim::{
    DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns, UnitDues,
};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A unit that may dock at a dock that mends, as one that walks in a match of docks: its dock
/// order, none while it has none. Any other order ends it (04-capabilities/production.md, A dock
/// mends one unit at a time). Its hook pushes its unit into the index of the dockers at each
/// insert, a spawn's and a restore's alike.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct Docker(Option<DockOrder>);

/// A dock order: the dock, and the life a second it heals the unit while it is docked there,
/// none before it docks (04-capabilities/production.md, A dock mends one unit at a time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DockOrder {
    pub dock: StableId,
    pub docked: Option<Num>,
}

impl Docker {
    pub const fn order(self) -> Option<DockOrder> {
        self.0
    }

    /// Gives it `order`, or none; with one, its unit is due at once in `dues`.
    pub(crate) fn set(&mut self, order: Option<DockOrder>, dues: &mut UnitDues<'_, Self>) {
        self.0 = order;
        dues.push(Self::due(&(), self));
    }
}

impl PerId<UnitType> for Docker {
    const SCRIPTS_ONLY: bool = false;
}

/// A docker is due at once while it has an order, as its walk and its dock run in each tick
/// (04-capabilities/00-overview.md, One due index for each timed process).
impl TimedProcess for Docker {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), docker: &Self) -> Option<Tick> {
        docker.0.map(|_| Tick::ZERO)
    }
}

impl SimComponent for Docker {
    const NAME: &'static str = "production.docker";
    type Host = UnitEntity;

    // A dock any value names is checked as the order runs, which ends an order of no dock it
    // takes; a rate heals, and takes no life.
    fn check(&self, _: &World, _: Entity) -> bool {
        let docked = self.0.and_then(|order| order.docked);
        docked.is_none_or(|rate| rate >= Num::ZERO)
    }
}

impl Replication for Docker {
    const KIND: DataKind = DataKind::Prediction;
    type Sending = SentPredicted;
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::docker::{DockOrder, Docker};

    impl Docker {
        /// A docker of `order`, as a test gives a unit its dock order.
        pub(crate) const fn of(order: Option<DockOrder>) -> Self {
            Self(order)
        }
    }
}
