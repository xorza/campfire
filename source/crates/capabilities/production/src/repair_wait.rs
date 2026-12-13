use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::Has;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_sim::{DueIndex, SimComponent, SimTick, TimedKept, TimedProcess, TimedRuns};
use campfire_states::{NotSent, Replication};
use campfire_units::{Dead, UnitEntity};
use campfire_values::UnitType;
use campfire_visibility::DataKind;
use serde::{Deserialize, Serialize};

use crate::repair_spec::RepairSpec;

/// The tick an idle repairer searches for a unit to repair, none while it does something, a part of
/// each unit of a type with an idle search, the server's alone (04-capabilities/production.md, An
/// idle builder repairs). Its hook pushes its unit into the index of the searches at each insert, a
/// spawn's and a restore's alike.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[component(on_insert = DueIndex::<Self>::pushed)]
#[serde(transparent)]
pub struct RepairWait(Option<Tick>);

impl RepairWait {
    pub const fn get(self) -> Option<Tick> {
        self.0
    }

    /// Waits until `until`, or no more.
    pub(crate) const fn set(&mut self, until: Option<Tick>) {
        self.0 = until;
    }
}

/// A living repairer is due as its search comes (04-capabilities/00-overview.md, One due index
/// for each timed process).
impl TimedProcess for RepairWait {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = TimedKept::BySetters;
    type Parts = (&'static Self, Has<Dead>);
    type Books = ();

    fn due((): &(), (wait, dead): (&Self, bool)) -> Option<Tick> {
        wait.0.filter(|_| !dead)
    }
}

impl SimComponent for RepairWait {
    const NAME: &'static str = "production.repair_wait";
    type Host = UnitEntity;

    // A wait starts at most its type's time before its search, so it ends at most that time
    // after the tick the match runs next; a later tick would keep its repairer from its search.
    fn check(&self, world: &World, entity: Entity) -> bool {
        let Some(until) = self.0 else {
            return true;
        };
        let now = world.resource::<SimTick>().start();
        let idle = world.get::<UnitType>(entity).and_then(|&unit_type| {
            let spec = world
                .resource::<ById<UnitType, RepairSpec>>()
                .get(unit_type)?;
            spec.idle
        });
        idle.is_some_and(|idle| until <= now.after(idle.wait))
    }
}

impl Replication for RepairWait {
    const KIND: DataKind = DataKind::Server;
    type Sending = NotSent;
}
