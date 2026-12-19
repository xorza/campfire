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
