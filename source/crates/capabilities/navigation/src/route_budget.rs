use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::route_planner::{Planned, Scan};

/// The work a tick's routes may do, as many units as the pathing grid has cells, and the work
/// done since the tick began: every search and scan of the tick, a route's, a short route's, a
/// step aside's, a spawn's, a teleport's, collision's and a landing's, counts against it, and
/// only its holder spends, so a system's signature names it a spender
/// (04-capabilities/navigation.md, One work limit for every route). It counts the work of every
/// tick too, and the routes planned and the cells they expanded, which its clear keeps
/// (02-engine-core.md, Work is counted where it is done).
#[derive(Resource, Debug)]
pub struct RouteBudget {
    limit: u64,
    spent: u64,
    work: Counter,
    searches: Counter,
    cells: Counter,
}

/// The routes' work in a window: every unit of it, the routes planned, and the cells their
/// searches expanded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteWork {
    pub work: u64,
    pub searches: u64,
    pub cells: u64,
}

impl RouteBudget {
    /// A tick's budget of `limit` units of work, none spent.
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            limit,
            spent: 0,
            work: Counter::default(),
            searches: Counter::default(),
            cells: Counter::default(),
        }
    }

    /// Starts a tick's work.
    pub(crate) const fn begin_tick(&mut self) {
        self.spent = 0;
    }

    /// Starts the tick's work as the tick begins, so every scan of the tick counts against one
    /// limit.
    pub(crate) fn begin(budget: Option<ResMut<'_, Self>>) {
        if let Some(mut budget) = budget {
            budget.begin_tick();
        }
    }

    /// Whether this tick did all the work it may: the plan that met the limit finished, and the
    /// rest wait for a later tick.
    pub(crate) const fn is_spent(&self) -> bool {
        self.spent >= self.limit
    }

    /// Counts `work` against the tick's.
    pub(crate) const fn count(&mut self, work: u32) {
        // A widening: `u64::from` is no const fn.
        let work = work as u64;
        self.spent = self.spent.saturating_add(work);
        self.work.add(work);
    }

    /// Counts a planned route: its work, and the cells its search expanded.
    pub(crate) const fn planned(&mut self, planned: Planned) {
        self.count(planned.work);
        self.searches.add(1);
        // A widening: `u64::from` is no const fn.
        // A widening: `u64::from` is no const fn.
        self.cells.add(planned.expanded as u64);
    }

    /// The routes' work since the last take of `window`.
    pub const fn take_work(&mut self, window: SampleWindow) -> RouteWork {
        RouteWork {
            work: self.work.take(window),
            searches: self.searches.take(window),
            cells: self.cells.take(window),
        }
    }

    /// The routes' work since the match began.
    pub const fn total_work(&self) -> RouteWork {
        RouteWork {
            work: self.work.total(),
            searches: self.searches.total(),
            cells: self.cells.total(),
        }
    }

    /// What `scan` found, its work counted against the tick's.
    pub(crate) fn take<T>(&mut self, scan: Scan<T>) -> T {
        self.count(scan.work);
        scan.found
    }
}

/// The map's install builds it, of the grid's cells.
impl Cache for RouteBudget {
    fn installed(_: &World) -> Option<Self> {
        None
    }

    fn clear(&mut self) {
        self.begin_tick();
    }
}

#[cfg(test)]
mod tests {
    use campfire_vitals::SampleWindow;

    use crate::route_budget::{RouteBudget, RouteWork};
    use crate::route_planner::{Planned, Scan};

    #[test]
    fn a_budget_is_spent_once_the_work_counted_meets_its_limit() {
        // Of 32: 31 leave a unit, and one more spends it; a tick's start gives it whole again.
        let mut budget = RouteBudget::new(32);
        assert!(!budget.is_spent());
        budget.count(31);
        assert!(!budget.is_spent());
        let scan = Scan {
            found: "cell",
            work: 1,
        };
        assert_eq!(budget.take(scan), "cell");
        assert!(budget.is_spent());
        budget.count(u32::MAX);
        assert!(budget.is_spent());
        budget.begin_tick();
        assert!(!budget.is_spent());
        // A budget of none is spent before any work.
        assert!(RouteBudget::new(0).is_spent());
    }

    #[test]
    fn a_take_holds_the_work_the_routes_planned_and_the_cells_they_expanded() {
        let mut budget = RouteBudget::new(1000);
        let planned = |work, expanded| Planned {
            cost: 0,
            expanded,
            work,
            reached: true,
            through: false,
        };
        budget.planned(planned(30, 12));
        budget.planned(planned(5, 0));
        budget.count(7);
        // Two routes, 12 cells, and the work 30 + 5 + 7 = 42, which a tick's start keeps.
        budget.begin_tick();
        let work = RouteWork {
            work: 42,
            searches: 2,
            cells: 12,
        };
        assert_eq!(budget.take_work(SampleWindow::Second), work);
        assert_eq!(budget.take_work(SampleWindow::Second), RouteWork::default());
        assert_eq!(budget.total_work(), work);
    }
}
