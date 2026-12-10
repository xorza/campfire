use campfire_net_core::NetTick;
use campfire_net_timeline::Rollback;

use crate::rollback_kind::RollbackKind;
use crate::rollback_refused::RollbackRefused;

/// The ticks a rollback may restore: from `max_ticks` before the local tick, `now`, through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollbackWindow {
    pub(crate) now: NetTick,
    pub(crate) max_ticks: u16,
}

impl RollbackWindow {
    /// The request of a rollback to `to` for `kind`, or why none runs: `to` is outside the
    /// window (11-net-stack/replication.md, A rollback is made inside its window).
    pub(crate) fn request(
        self,
        to: NetTick,
        kind: RollbackKind,
    ) -> Result<RollbackRequest, RollbackRefused> {
        Rollback::within(to, self.now, self.max_ticks)
            .map(|rollback| RollbackRequest { rollback, kind })
            .ok_or_else(|| RollbackRefused {
                rollback_tick: to.get(),
                tick: self.now.get(),
                max_rollback_ticks: self.max_ticks,
            })
    }
}

/// A rollback the check asks for, and what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollbackRequest {
    pub(crate) rollback: Rollback,
    pub(crate) kind: RollbackKind,
}
