use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use bevy_ecs::world::World;
use campfire_declarations::Cache;

use crate::route_planner::Scan;

/// The work a tick's routes may do, as many units as the pathing grid has cells, and the work
/// done since the tick began: every search and scan of the tick, a route's, a short route's, a
/// step aside's, a spawn's, a teleport's, collision's and a landing's, counts against it, and
/// only its holder spends, so a system's signature names it a spender
/// (04-capabilities/navigation.md, One work limit for every route).
#[derive(Resource, Debug)]
pub(crate) struct RouteBudget {
    limit: u64,
    spent: u64,
}

impl RouteBudget {
    /// A tick's budget of `limit` units of work, none spent.
    pub(crate) const fn new(limit: u64) -> Self {
        Self { limit, spent: 0 }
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
        self.spent = self.spent.saturating_add(work as u64);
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
    use crate::route_budget::RouteBudget;
    use crate::route_planner::Scan;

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
}
