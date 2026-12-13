use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{
    DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns, UnitDues,
};
use campfire_states::{Replication, SentPredicted};
use campfire_units::UnitEntity;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

/// A unit that repairs, as one of a type of `repair`: its repair order, none while it has none. Any
/// other order ends it (04-capabilities/production.md, Repair is a builder's own). Its hook pushes
/// its unit into the index of the repairers at each insert, a spawn's and a restore's alike.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct Repairer(Option<RepairOrder>);

/// A repair order: the unit it repairs, and whether its repairer holds it, as the one that heals
/// it, within its reach (04-capabilities/production.md, One repairer at a time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairOrder {
    pub target: StableId,
    pub holds: bool,
}

impl Repairer {
    pub const fn order(self) -> Option<RepairOrder> {
        self.0
    }

    /// Gives it `order`, or none; with one, its unit is due at once in `dues`.
    pub(crate) fn set(&mut self, order: Option<RepairOrder>, dues: &mut UnitDues<'_, Self>) {
        self.0 = order;
        dues.push(Self::due(&(), self));
    }
}

/// A repairer is due at once while it has an order, as its walk and its repair run in each tick
/// (04-capabilities/00-overview.md, One due index for each timed process).
impl TimedProcess for Repairer {
    const RUNS: TimedRuns = TimedRuns::EveryRole;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = &'static Self;
    type Books = ();

    fn due((): &(), repairer: &Self) -> Option<Tick> {
        repairer.0.map(|_| Tick::ZERO)
    }
}

impl SimComponent for Repairer {
    const NAME: &'static str = "production.repairer";
    type Host = UnitEntity;

    // A target any value names is checked as the order runs, which ends an order of no target
    // it takes.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for Repairer {
    const KIND: DataKind = DataKind::Prediction;
    type Sending = SentPredicted;
}

#[cfg(test)]
pub(crate) mod reach_in {
    use crate::repairer::{RepairOrder, Repairer};

    impl Repairer {
        /// A repairer of `order`, as a test gives a unit its repair.
        pub(crate) const fn of(order: Option<RepairOrder>) -> Self {
            Self(order)
        }
    }
}
