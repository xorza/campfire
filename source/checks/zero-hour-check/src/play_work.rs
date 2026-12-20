use std::cell::Cell;
use std::rc::Rc;

use bevy_ecs::world::World;
use campfire_navigation::{CollisionWork, RouteBudget, RouteWork};
use campfire_script::{ScriptOperations, ScriptWork};
use serde::{Deserialize, Serialize};

/// The work a play's match did over its ticks, as its modules count it, with the most operations the
/// mode's calls of one tick ran, which the mode's limit must hold, which the golden file pins
/// by the play's name, as each is the same in every run of one build (09-zero-hour.md, The Zero
/// Hour check pins work).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayWork {
    pub(crate) scripts: ScriptOperations,
    pub(crate) routes: RouteWork,
    pub(crate) pairs: u64,
    pub(crate) mode_tick_most: u64,
}

/// Where a play's match leaves its work as it ends, for the run that started the play to read
/// after it: the play's tools carry it into the match, and the plays' steps never see it.
#[derive(Debug, Clone, Default)]
pub(crate) struct WorkSlot(Rc<Cell<Option<PlayWork>>>);

impl PlayWork {
    /// The work `world`'s match did since it began, whose mode ran at most `mode_tick_most`
    /// operations in a tick.
    pub(crate) fn of(world: &World, mode_tick_most: u64) -> Self {
        Self {
            scripts: world.resource::<ScriptWork>().total(),
            routes: world.resource::<RouteBudget>().total_work(),
            pairs: world.resource::<CollisionWork>().total(),
            mode_tick_most,
        }
    }

    /// Its work of every kind summed: the scripts' operations, the routes' work and the
    /// broadphase's pairs, a play's cost as the check orders its plays by.
    pub(crate) fn cost(&self) -> u64 {
        let ScriptOperations {
            action,
            modifier,
            mode,
            ai,
            bot,
        } = self.scripts;
        [
            action,
            modifier,
            mode,
            ai,
            bot,
            self.routes.work,
            self.pairs,
        ]
        .into_iter()
        .fold(0, u64::saturating_add)
    }
}

impl WorkSlot {
    /// Leaves `work`, the work of the play's one match.
    pub(crate) fn fill(&self, work: PlayWork) {
        let held = self.0.replace(Some(work));
        assert!(held.is_none(), "a play plays one match");
    }

    /// The work its match left; none when the play ended before its match did.
    pub(crate) fn take(&self) -> Option<PlayWork> {
        self.0.take()
    }
}

#[cfg(test)]
mod tests {
    use campfire_navigation::RouteWork;
    use campfire_script::ScriptOperations;

    use crate::play_work::PlayWork;

    #[test]
    fn a_plays_cost_sums_its_operations_its_routes_work_and_its_pairs() {
        // 1 + 2 + 30 + 4 + 500 operations, 60 of route work and 7,000 pairs: 7,597; the
        // searches, the cells and the tick's most are no work of their own and add nothing.
        let work = |pairs| PlayWork {
            scripts: ScriptOperations {
                action: 1,
                modifier: 2,
                mode: 30,
                ai: 4,
                bot: 500,
            },
            routes: RouteWork {
                work: 60,
                searches: 9,
                cells: 90,
            },
            pairs,
            mode_tick_most: 900,
        };
        assert_eq!(work(7_000).cost(), 7_597);
        assert_eq!(work(u64::MAX).cost(), u64::MAX);
    }
}
