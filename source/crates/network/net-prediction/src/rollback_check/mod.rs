//! The check that decides whether a frame rolls back: from the latest tick whose mutations
//! completed, an entity no update of that tick named holds its last confirmed value then, as a
//! reliable update the server sent and the client lacks would come again in that tick's message.
//! So at each completed tick every replicated predicted component is compared, an updated
//! entity's other components among them, and a rollback starts there, using the confirmed values
//! of later ticks that arrived before it.
//!
//! Let T be the local tick, S the latest completed confirmed tick, C0 the latest one at or before
//! T, the candidate, and P the earliest unresolved diff at or before C0. Usually the client is
//! ahead of the server, so S <= T and C0 = S; when S > T, Replicon's completion history gives C0.
//! An unresolved diff at P leaves the authoritative state unknown from P on, so the tick the check
//! takes, C, is C0 with no such P, and else the latest completed tick before P: from the
//! completion history, not a component's, which holds its own updates and chosen anchors and not
//! every completed tick.
use bevy_ecs::prelude::*;
use bevy_replicon::client::server_mutate_ticks::ServerMutateTicks;
use bevy_replicon::prelude::{ClientMessages, Remote};
use bevy_replicon::shared::backend::channels::ServerChannel;
use bevy_replicon::shared::replication::diff::Diffable;
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use campfire_log::LogEvent;
use campfire_net_core::NetTick;
use campfire_net_replication::ComponentRegistry;
use campfire_net_replication::ComponentTypeId;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::HistoryComponent;
use campfire_net_replication::HistoryDiffReceiver;
use campfire_net_replication::Predicted;
use campfire_net_sync::{InputTimelineSetup, SyncedLocalTimeline};
use tracing::{debug, trace};

use crate::check_inputs::{CheckInputs, Decision, Surveyed};
use crate::misprediction::CheckTarget;
use crate::misprediction::needs_rollback;
use crate::prediction_despawned::PredictionDespawned;
use crate::prediction_history::PredictionHistory;
use crate::prediction_registry::PredictionRegistry;
use crate::prediction_setup::PredictionSetup;
use crate::rollback_check_state::RollbackCheckState;
use crate::rollback_kind::RollbackKind;
use crate::rollback_mode::RollbackMode;
use crate::rollback_refused::RollbackRefused;
use crate::rollback_window::{RollbackRequest, RollbackWindow};

/// What the surveys of the predicted components report on the candidate the policy looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct SurveyReport {
    pub(crate) has_check_entities: bool,
    /// The earliest unresolved predicted diff at or before the candidate.
    pub(crate) earliest_pending: Option<NetTick>,
}

/// One frame's rollback check. Each stage replaces the value with the next one's, so a stage
/// reads what the one before it made and nothing a stage may have left unset.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RollbackCheck {
    /// No check is under way, and the frame received no replicated state.
    #[default]
    Idle,
    /// The frame received replicated state, which its check has not looked at yet.
    Received,
    /// The inputs are gathered, and each predicted component reports on the candidate the
    /// policy looks at.
    Survey {
        inputs: CheckInputs,
        report: SurveyReport,
    },
    /// Each predicted component compares its states at `at`, and the first entity found
    /// mispredicted is the `mismatch`.
    Scan {
        window: RollbackWindow,
        at: NetTick,
        mismatch: Option<Entity>,
    },
    /// The frame rolls back.
    Rollback(RollbackRequest),
}

impl RollbackCheck {
    /// What the rollback the check asked for is for. One a caller started with no check, as a
    /// test's, is the policy's.
    pub(crate) const fn kind(&self) -> RollbackKind {
        match self {
            Self::Rollback(request) => request.kind,
            Self::Idle | Self::Received | Self::Survey { .. } | Self::Scan { .. } => {
                RollbackKind::Policy
            }
        }
    }

    /// Starts the frame's check with whether its packets hold replicated state, read before
    /// Replicon's receive drains them.
    pub(crate) fn note_received(
        client_messages: Option<Res<'_, ClientMessages>>,
        mut check: ResMut<'_, Self>,
    ) {
        let received = client_messages.is_some_and(|messages| {
            messages.received_count(ServerChannel::Updates) > 0
                || messages.received_count(ServerChannel::Mutations) > 0
        });
        *check = if received { Self::Received } else { Self::Idle };
    }

    /// Gathers the inputs of the frame's check, once the timeline is synced: a frame before
    /// that asks for no rollback, and leaves a forced one for the frame that can run it.
    #[expect(
        clippy::too_many_arguments,
        reason = "a Bevy system takes each resource it reads"
    )]
    pub(crate) fn begin(
        timeline: Option<SyncedLocalTimeline<'_, '_>>,
        prediction_setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        server_mutate_ticks: Res<'_, ServerMutateTicks>,
        server_held_disabled: Query<
            '_,
            '_,
            &PredictionDespawned,
            (With<Predicted>, With<Remote>, Allow<PredictionDespawned>),
        >,
        mut state: ResMut<'_, RollbackCheckState>,
        mut check: ResMut<'_, Self>,
    ) {
        let received_state = *check == Self::Received;
        let Some(timeline) = timeline else {
            *check = Self::Idle;
            return;
        };
        let now = timeline.tick();
        let candidate = match confirmed_ticks.last_confirmed_tick() {
            Some(confirmed_tick) if confirmed_tick <= now => Some(confirmed_tick),
            Some(_) => confirmed_ticks
                .latest_completed_at_or_before(&server_mutate_ticks, now)
                .map(|confirmed_tick| confirmed_tick.tick),
            None => None,
        };
        let inputs = CheckInputs {
            window: RollbackWindow {
                now,
                max_ticks: prediction_setup.max_rollback_ticks(&input_setup),
            },
            mode: prediction_setup.rollback_setup.mode,
            last_processed: state.last_processed,
            received_state,
            forced: state.take_forced(),
            candidate,
            server_held_despawn_tick_min: server_held_disabled
                .iter()
                .map(|despawned| despawned.tick)
                .min(),
        };
        *check = Self::Survey {
            inputs,
            report: SurveyReport::default(),
        };
    }

    /// Reports whether an entity is a check target through `C`, a component a network replicates,
    /// when this frame's policy rolls back on each new state.
    pub(crate) fn survey_check_targets<C: Component>(
        component_registry: Res<'_, ComponentRegistry>,
        targets: Query<'_, '_, (), (With<PredictionHistory<C>>, CheckTarget)>,
        mut check: ResMut<'_, Self>,
    ) {
        if let Self::Survey { inputs, report } = &mut *check
            && inputs.mode == RollbackMode::Always
            && inputs.surveyed().is_some()
            && !report.has_check_entities
            && component_registry.contains(&ComponentTypeId::of::<C>())
            && !targets.is_empty()
        {
            report.has_check_entities = true;
        }
    }

    /// Reports the earliest diff of `C` at or before the candidate the policy looks at that is
    /// not resolved yet: the authoritative state is unknown from there on.
    pub(crate) fn survey_pending_diffs<C: HistoryComponent + Diffable>(
        storage: Option<Res<'_, ReplicationStorage>>,
        targets: Query<'_, '_, Entity, (With<PredictionHistory<C>>, CheckTarget)>,
        mut check: ResMut<'_, Self>,
    ) {
        let Self::Survey { inputs, report } = &mut *check else {
            return;
        };
        let (Some(candidate), Some(storage)) = (inputs.surveyed(), storage) else {
            return;
        };
        let pending = targets.iter().filter_map(|entity| {
            storage
                .get::<HistoryDiffReceiver<C>>(entity)?
                .earliest_pending_tick_at_or_before(candidate)
        });
        report.earliest_pending = pending.chain(report.earliest_pending).min();
    }

    /// Decides on the frame's check from its inputs and its surveys, and records the completed
    /// confirmed tick it consumes with it: a scan of C ends this stage of the frame's check, so
    /// C is processed.
    pub(crate) fn decide(
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        server_mutate_ticks: Res<'_, ServerMutateTicks>,
        mut state: ResMut<'_, RollbackCheckState>,
        mut check: ResMut<'_, Self>,
    ) {
        let Self::Survey { inputs, report } = *check else {
            return;
        };
        let checkable = match report.earliest_pending {
            // The diff at the pending tick itself is unresolved, so the bound is strict.
            Some(pending) => confirmed_ticks
                .latest_completed_before(&server_mutate_ticks, pending)
                .map(|confirmed_tick| confirmed_tick.tick),
            None => inputs.candidate,
        };
        let decided = inputs.decide(Surveyed {
            checkable,
            has_check_entities: report.has_check_entities,
        });
        trace!(
            now = ?inputs.window.now,
            ?checkable,
            ?decided,
            "the rollback check decided"
        );
        state.last_processed = decided.last_processed;
        *check = match decided.decision {
            Decision::None => Self::Idle,
            Decision::Scan { at } => Self::Scan {
                window: inputs.window,
                at,
                mismatch: None,
            },
            Decision::Rollback(request) => Self::requested(request, inputs.window),
            Decision::Refused(refused) => Self::refused(refused),
        };
    }

    /// Compares `C`'s predicted state at the scan's completed confirmed tick with the
    /// authoritative one, and reports the first entity that mispredicted.
    ///
    /// For a diff component, the choice of the tick has already established that no update at or
    /// before it remains pending, so the authoritative state there is either a received sample
    /// or, with no update at the tick, the one before it, which global completion proves carried
    /// forward. Both states are compared by reference; each entity the scan passes then keeps the
    /// carried-forward state as an exact anchor at the tick, which a later replay over the tick
    /// snaps to, as it snaps only to exact confirmed states. The anchor does not mark the history
    /// changed, as [`ConfirmedHistory`] defines.
    pub(crate) fn scan_mismatches<C: HistoryComponent>(
        component_registry: Res<'_, ComponentRegistry>,
        registry: Res<'_, PredictionRegistry>,
        mut histories: Query<
            '_,
            '_,
            (Entity, &mut ConfirmedHistory<C>, &PredictionHistory<C>),
            CheckTarget,
        >,
        mut check: ResMut<'_, Self>,
    ) {
        let Self::Scan { at, mismatch, .. } = &mut *check else {
            return;
        };
        if mismatch.is_some() || !component_registry.contains(&ComponentTypeId::of::<C>()) {
            return;
        }
        let mismatch_fn = registry.mismatch::<C>();
        for (entity, mut confirmed, predicted) in &mut histories {
            let confirmed = confirmed.bypass_change_detection();
            // No confirmed value yet, as for an entity just spawned, or no predicted state
            // retained, as for one whose local history starts after the tick, proves nothing.
            // A state is compared and not a value: a missing sample is not a predicted removal,
            // which must still be checked.
            let Some(confirmed_state) = confirmed.get_state_at_or_before(*at) else {
                continue;
            };
            let Some(predicted_state) = predicted.get_state_at_or_before(*at) else {
                continue;
            };
            let mispredicted = needs_rollback(
                mismatch_fn,
                confirmed_state.value(),
                predicted_state.value(),
            );
            confirmed.add_unchanged(*at);
            if mispredicted {
                *mismatch = Some(entity);
                return;
            }
        }
    }

    /// Ends the frame's check: a scan that found a mismatch asks for the rollback to its tick,
    /// and the rollback the check asked for starts.
    pub(crate) fn end(mut check: ResMut<'_, Self>, mut commands: Commands<'_, '_>) {
        if let Self::Scan {
            window,
            at,
            mismatch,
        } = *check
        {
            *check = match mismatch {
                Some(entity) => {
                    debug!(?at, ?entity, "a mismatch at the confirmed tick");
                    match window.request(at, RollbackKind::Policy) {
                        Ok(request) => Self::requested(request, window),
                        Err(refused) => Self::refused(refused),
                    }
                }
                None => Self::Idle,
            };
        }
        if let Self::Rollback(request) = *check {
            commands.insert_resource(request.rollback);
        }
    }

    fn requested(request: RollbackRequest, window: RollbackWindow) -> Self {
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "rollback_requested",
            local_tick = window.now.get(),
            rollback_tick = request.rollback.tick().get(),
            rollback_kind = ?request.kind,
            "rollback requested"
        );
        Self::Rollback(request)
    }

    fn refused(refused: RollbackRefused) -> Self {
        refused.log();
        Self::Idle
    }
}

#[cfg(test)]
mod tests;
