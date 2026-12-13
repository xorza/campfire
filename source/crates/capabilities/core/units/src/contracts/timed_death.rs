use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::Has;
use bevy_ecs::system::{Query, ResMut};
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_sim::{DueIndex, SimComponent, StableId, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{NotSent, Replication};
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::kind::dead::Dead;
use crate::kind::unit_entity::UnitEntity;

/// A timed death, as a timed charge's or a detonation's its maker orders: the tick in whose Resolve
/// stage the unit's life ends whole, so it dies and its death actions run as any death's do, where
/// a `Lifespan` takes it out with none; a unit of no life keeps living, as Zero Hour's
/// `LifetimeUpdate` kills its object (04-capabilities/actions.md, A timed charge is a spawn's
/// life). It comes with a spawn or after it, a later write only ever sooner, and its hook pushes
/// its unit into the index of the deaths due at each insert, a spawn's and a restore's alike. State
/// of the core.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[component(immutable, on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct TimedDeath {
    at: Tick,
}

impl TimedDeath {
    pub const fn at(at: Tick) -> Self {
        Self { at }
    }

    pub const fn tick(self) -> Tick {
        self.at
    }

    /// Pushes the unit whose `Dead` goes into the index of the deaths due, at its tick, even one
    /// past, as it lives again: an observer of `Dead`'s removal, which runs while the unit is
    /// still dead, so `due` would read no time.
    pub(crate) fn revived(
        removed: On<'_, '_, Remove<Dead>>,
        deaths: Query<'_, '_, (&StableId, &Self)>,
        index: Option<ResMut<'_, DueIndex<Self>>>,
    ) {
        let entity = removed.entity;
        if let (Ok((&id, death)), Some(mut index)) = (deaths.get(entity), index) {
            index.push(death.at, id, entity);
        }
    }
}

/// A timed death comes due in its tick, which ends the unit's life; a dead unit's waits, as its
/// death owns it until it despawns or lives again.
impl TimedProcess for TimedDeath {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (death, dead): (&Self, bool)) -> Option<Tick> {
        (!dead).then_some(death.at)
    }
}

impl SimComponent for TimedDeath {
    const NAME: &'static str = "units.timed_death";
    type Host = UnitEntity;

    // Its decode keeps its tick within the limit.
    fn check(&self, _: &World, _: Entity) -> bool {
        true
    }
}

impl Replication for TimedDeath {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
