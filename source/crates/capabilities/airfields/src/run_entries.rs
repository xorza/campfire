use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_common::Tick;
use campfire_math::Vec3;
use campfire_navigation::FliesOff;
use campfire_sim::{SimResource, StableId};
use campfire_units::{AimOnly, Facing, SpawnAt, Spawner};
use campfire_values::{Allegiance, UnitType};
use serde::{Deserialize, Serialize};

use crate::run::{Run, RunDelivery};
use crate::run_dive::RunDive;
use crate::run_orbit::RunOrbit;

/// The aircraft of runs yet to enter the map, each where its flight from its start would be, by
/// the tick each is due, in the order made on a tie. Bounded by the
/// runs in flight, as each entry is due within the ticks its flight takes to cross the world.
#[derive(Resource, Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunEntries(Vec<RunEntry>);

/// An aircraft of a run yet to enter: due at `due`, the unit `id` of `unit_type` for `side`, at
/// `at`, facing `facing`, with its `run`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunEntry {
    pub(crate) due: Tick,
    pub(crate) id: StableId,
    pub(crate) unit_type: UnitType,
    pub(crate) side: Allegiance,
    pub(crate) at: Vec3,
    pub(crate) facing: Facing,
    pub(crate) run: Run,
}

impl RunEntries {
    /// Holds `entry` until its tick, after every entry due by then.
    pub(crate) fn push(&mut self, entry: &RunEntry) {
        let at = self.0.partition_point(|held| held.due <= entry.due);
        self.0.insert(at, *entry);
    }

    /// Takes each entry due by `now` into `due`, in their order.
    pub(crate) fn take_due(&mut self, now: Tick, due: &mut Vec<RunEntry>) {
        let count = self.0.partition_point(|held| held.due <= now);
        due.extend(self.0.drain(..count));
    }
}

impl RunEntry {
    /// Spawns the aircraft, which flies on along its heading as it approaches, or, of an orbit,
    /// which its orbit flies from this tick on and its player commands only by aims
    /// (04-capabilities/airfields.md, An orbit fires at its mark).
    pub(crate) fn enter(self, world: &mut World) {
        let at = SpawnAt {
            id: self.id,
            unit_type: self.unit_type,
            side: self.side,
            position: self.at,
            angle: self.facing.degrees(),
            variation: None,
        };
        if self.run.orbit.is_some() {
            Spawner::spawn(world, at, (self.run, AimOnly));
        } else {
            Spawner::spawn(world, at, (self.run, FliesOff));
        }
    }
}

impl SimResource for RunEntries {
    const NAME: &'static str = "airfields.run_entries";

    /// Its entries go by their ticks, each at a place within the world's bound, delivering at
    /// places within it, with all its drops and no new approach, diving at a place within it, its
    /// dive not started, and orbiting a place within it, flying in.
    fn check(&self, _: &World) -> bool {
        self.0.is_sorted_by_key(|entry| entry.due)
            && self.0.iter().all(|entry| {
                entry.at.within_bound()
                    && entry.run.delivery.is_none_or(|delivery| {
                        delivery == RunDelivery::new(delivery.drops, delivery.target, delivery.aim)
                            && delivery.target.within_bound()
                            && delivery.aim.within_bound()
                    })
                    && entry.run.dive.is_none_or(|dive| {
                        dive == RunDive::new(dive.plan, dive.target) && dive.target.within_bound()
                    })
                    && entry.run.orbit.is_none_or(|orbit| {
                        orbit == RunOrbit::new(orbit.plan, orbit.target) && orbit.holds()
                    })
            })
    }
}
