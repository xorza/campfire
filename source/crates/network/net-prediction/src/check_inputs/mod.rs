use campfire_net_core::NetTick;

use crate::rollback_check_state::ForcedRollback;
use crate::rollback_kind::RollbackKind;
use crate::rollback_mode::RollbackMode;
use crate::rollback_refused::RollbackRefused;
use crate::rollback_window::{RollbackRequest, RollbackWindow};

/// What a frame's check knows before its surveys, each a plain value, so the decision is a
/// function of them (11-net-stack/replication.md, The check's decision is a pure function).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CheckInputs {
    pub(crate) window: RollbackWindow,
    pub(crate) mode: RollbackMode,
    /// The latest completed confirmed tick an earlier frame's check consumed.
    pub(crate) last_processed: Option<NetTick>,
    /// Whether the frame received replicated state, which the policy that rolls back on each
    /// new state asks.
    pub(crate) received_state: bool,
    pub(crate) forced: Option<ForcedRollback>,
    /// The newest completed confirmed tick at or before the local tick.
    pub(crate) candidate: Option<NetTick>,
    /// The earliest tick of a predicted despawn of an entity the server holds.
    pub(crate) server_held_despawn_tick_min: Option<NetTick>,
}

/// What the surveys of the predicted components add to the inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Surveyed {
    /// The tick the check may take: the candidate, or the newest completed confirmed tick
    /// before the earliest unresolved diff at or before it.
    pub(crate) checkable: Option<NetTick>,
    /// Whether any entity is a rollback-check target.
    pub(crate) has_check_entities: bool,
}

/// What a frame's check does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Decision {
    None,
    /// Each predicted component compares its states at the completed confirmed tick `at`, and
    /// the first mismatch rolls back to it.
    Scan {
        at: NetTick,
    },
    Rollback(RollbackRequest),
    Refused(RollbackRefused),
}

/// A frame's decision, and the latest completed confirmed tick the check has consumed with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Decided {
    pub(crate) decision: Decision,
    pub(crate) last_processed: Option<NetTick>,
}

impl CheckInputs {
    /// Whether `tick` is past the latest tick an earlier check consumed.
    fn advanced(&self, tick: NetTick) -> bool {
        self.last_processed.is_none_or(|last| tick > last)
    }

    /// The candidate, when this frame's policy looks at it: the surveys then report on it. A
    /// forced rollback comes before the policy, which then looks at nothing.
    pub(crate) fn surveyed(&self) -> Option<NetTick> {
        if self.forced.is_some() {
            return None;
        }
        match self.mode {
            RollbackMode::Always => self.candidate.filter(|_| self.received_state),
            // The unresolved diffs only lower the tick the check takes, so a candidate an
            // earlier check consumed needs no survey.
            RollbackMode::Check => self.candidate.filter(|&candidate| self.advanced(candidate)),
            RollbackMode::Disabled => None,
        }
    }

    /// What the frame's check does, given what the surveys found.
    ///
    /// A forced rollback runs whatever the policy's mode, so a one-shot mechanism, as a late-join
    /// snapshot, rolls back also where the policy is disabled. The policy takes the checkable
    /// tick C: on each new state it rolls back to C with no comparison, where any entity is a
    /// check target; else it scans C, once, as its completion certifies every replicated
    /// component there, an updated one by its sample and an unchanged one by its last value. A
    /// despawn predicted at or before C of an entity the server holds at C is a misprediction
    /// with no scan.
    pub(crate) fn decide(&self, surveyed: Surveyed) -> Decided {
        let request = |to, kind| match self.window.request(to, kind) {
            Ok(request) => Decision::Rollback(request),
            Err(refused) => Decision::Refused(refused),
        };
        let keeps = |decision| Decided {
            decision,
            last_processed: self.last_processed,
        };
        if let Some(forced) = self.forced {
            return keeps(request(forced.tick, forced.kind));
        }
        let Some(at) = self.surveyed().and(surveyed.checkable) else {
            return keeps(Decision::None);
        };
        debug_assert!(
            self.candidate.is_some_and(|candidate| at <= candidate),
            "the checkable tick {at:?} is past the candidate {:?}",
            self.candidate
        );
        let decision = match self.mode {
            RollbackMode::Always if surveyed.has_check_entities => {
                request(at, RollbackKind::Policy)
            }
            RollbackMode::Check if self.advanced(at) => {
                if self
                    .server_held_despawn_tick_min
                    .is_some_and(|despawned| despawned <= at)
                {
                    request(at, RollbackKind::Policy)
                } else {
                    Decision::Scan { at }
                }
            }
            RollbackMode::Always | RollbackMode::Check | RollbackMode::Disabled => {
                return keeps(Decision::None);
            }
        };
        Decided {
            decision,
            last_processed: Some(at),
        }
    }
}

#[cfg(test)]
mod tests;
