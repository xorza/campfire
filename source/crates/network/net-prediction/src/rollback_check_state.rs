use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use campfire_net_connection::NetworkingState;
use campfire_net_core::NetTick;

use crate::rollback_kind::RollbackKind;

/// A one-shot rollback asked for from outside the check's policy, and what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect)]
pub(crate) struct ForcedRollback {
    pub(crate) tick: NetTick,
    pub(crate) kind: RollbackKind,
}

/// What the rollback check keeps from one frame to the next, and nothing a frame's check alone
/// reads: that is the `RollbackCheck`.
#[derive(Resource, Clone, Debug, Default, Reflect)]
pub struct RollbackCheckState {
    /// The latest completed confirmed tick the check consumed: scanned, or rolled back to on
    /// each new state. A tick at or before it is not checked again.
    ///
    /// It is at or before the local tick when it is stored, so it lags Replicon's latest
    /// completed tick while that one is in the local simulation's future, or while an
    /// unresolved predicted diff makes a newer one unsafe to check.
    pub(crate) last_processed: Option<NetTick>,
    /// The one-shot rollback asked for and not yet taken by a frame's check.
    forced: Option<ForcedRollback>,
}

impl RollbackCheckState {
    /// The check's state is one connection's.
    pub(crate) fn reset_on_topology_change(
        networking: Res<'_, NetworkingState>,
        mut state: ResMut<'_, Self>,
    ) {
        if networking.is_changed() {
            *state = Self::default();
        }
    }

    /// Asks for a one-shot rollback to `tick`, whatever the policy's mode: for an app that
    /// deposited confirmed state there, as a snapshot it applies to a late-joining client, and
    /// needs the simulation to run again from it. It ends every spawn protection of
    /// [`LocallyPredicted`](crate::locally_predicted::LocallyPredicted), as the deposited state
    /// is authoritative for every entity.
    pub fn request_forced_rollback(&mut self, tick: NetTick) {
        self.request_rollback(tick, RollbackKind::Snapshot);
    }

    /// Asks for the one-shot rollback of a timeline switch to `tick`, which keeps spawn
    /// protections.
    pub(crate) fn request_switch_rollback(&mut self, tick: NetTick) {
        self.request_rollback(tick, RollbackKind::Switch);
    }

    /// The earliest tick asked for in a frame wins, and a snapshot's kind outranks a switch's.
    fn request_rollback(&mut self, tick: NetTick, kind: RollbackKind) {
        self.forced = Some(match self.forced {
            Some(forced) => ForcedRollback {
                tick: forced.tick.min(tick),
                kind: forced.kind.max(kind),
            },
            None => ForcedRollback { tick, kind },
        });
    }

    /// The tick of a one-shot rollback asked for and not yet taken by a frame's check. While it
    /// is `Some`, nothing may change the prediction histories of the entities it restores, as a
    /// checksum system that reads them destructively would: the restore would not find its value.
    pub fn forced_rollback_tick(&self) -> Option<NetTick> {
        self.forced.map(|forced| forced.tick)
    }

    /// The one-shot rollback asked for, which the frame's check takes.
    pub(crate) const fn take_forced(&mut self) -> Option<ForcedRollback> {
        self.forced.take()
    }

    /// The latest completed confirmed tick the check consumed. It is a watermark of the check,
    /// not the target of a rollback under way, which is the
    /// [`Rollback`](campfire_net_timeline::Rollback) resource's tick.
    pub const fn last_processed_confirmed_tick(&self) -> Option<NetTick> {
        self.last_processed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The earliest tick asked for wins, and a snapshot's kind outranks a switch's in either
    /// order; the check takes the request once.
    #[test]
    fn requests_merge_to_the_earliest_tick_and_the_strongest_kind() {
        let forced = |tick, kind| {
            Some(ForcedRollback {
                tick: NetTick::new(tick),
                kind,
            })
        };
        let mut state = RollbackCheckState::default();
        state.request_switch_rollback(NetTick::new(10));
        assert_eq!(state.forced, forced(10, RollbackKind::Switch));
        state.request_forced_rollback(NetTick::new(12));
        assert_eq!(state.forced_rollback_tick(), Some(NetTick::new(10)));
        assert_eq!(state.forced, forced(10, RollbackKind::Snapshot));

        let mut state = RollbackCheckState::default();
        state.request_forced_rollback(NetTick::new(12));
        state.request_switch_rollback(NetTick::new(10));
        assert_eq!(state.take_forced(), forced(10, RollbackKind::Snapshot));
        assert_eq!(state.take_forced(), None);
        assert_eq!(state.forced_rollback_tick(), None);
    }
}
