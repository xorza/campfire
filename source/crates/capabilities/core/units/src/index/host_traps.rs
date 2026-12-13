use std::fmt::{self, Debug, Formatter};

use bevy_ecs::entity::Entity;
use bevy_ecs::query::Without;
use bevy_ecs::system::{Commands, Query, SystemParam};
use campfire_common::Tick;
use campfire_sim::StableId;
use campfire_values::Team;

use crate::contracts::stuck::{Stick, Stuck};
use crate::contracts::timed_death::TimedDeath;
use crate::kind::dead::Dead;

/// The living traps stuck to their hosts, which an action that trips sets off
/// (04-capabilities/actions.md, A booby trap goes off as its building is used).
#[derive(SystemParam)]
pub struct HostTraps<'w, 's> {
    traps: Query<
        'w,
        's,
        (
            Entity,
            &'static Stuck,
            &'static Team,
            Option<&'static TimedDeath>,
        ),
        Without<Dead>,
    >,
    commands: Commands<'w, 's>,
}

impl Debug for HostTraps<'_, '_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostTraps").finish_non_exhaustive()
    }
}

impl HostTraps<'_, '_> {
    /// Sets off each trap on `host` whose team `spares` does not, at `now`: it dies in this
    /// tick's Resolve stage, unless its death comes sooner. Whether any went off. It reads every
    /// stuck unit, as few as their makers' casts left.
    pub fn trip(&mut self, host: StableId, now: Tick, spares: impl Fn(Team) -> bool) -> bool {
        let mut tripped = false;
        for (entity, stuck, &team, death) in &self.traps {
            if stuck.host() != host || stuck.stick() != Stick::Trap || spares(team) {
                continue;
            }
            tripped = true;
            if death.is_none_or(|death| death.tick() > now) {
                self.commands.entity(entity).insert(TimedDeath::at(now));
            }
        }
        tripped
    }
}
