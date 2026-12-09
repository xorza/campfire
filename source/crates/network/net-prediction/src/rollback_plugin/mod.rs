//! Rollback from the latest tick whose mutations completed: an entity no update of that tick
//! named holds its last confirmed value then, as a reliable update the server sent and the client
//! lacks would come again in that tick's message. So at each completed tick every replicated
//! predicted component is compared, an updated entity's other components among them, and a
//! rollback starts there, using the confirmed values of later ticks that arrived before it.
//!
//! The replay rewinds `Time<Fixed>` and `Time<()>`, which the stack holds. Any other clock that
//! `FixedMain` advances, as a physics engine's, rolls back as other state does:
//! `register_component::<Time<C>>().local_rollback()` keeps its history, and its writer runs before
//! [`PredictionSystems::UpdateHistory`](crate::prediction_systems::PredictionSystems), so the
//! history holds the value of each tick.
use core::fmt::Debug;

use bevy_app::FixedMain;
use bevy_app::prelude::*;
use bevy_ecs::component::Mutable;
use bevy_ecs::entity::EntityHashSet;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::client::server_mutate_ticks::ServerMutateTicks;
use bevy_replicon::prelude::{ClientMessages, ClientSystems, Remote};
use bevy_replicon::shared::backend::channels::ServerChannel;
use bevy_time::{Fixed, Time};
use bevy_utils::prelude::DebugName;
use campfire_net_connection::{Client, Connected, NetworkingState};
use campfire_net_core::NetTick;
use campfire_net_despawns::DespawnReplicated;
use campfire_net_frame_interpolation::FrameInterpolationSystems;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::DeferredEntityCommands;
use campfire_net_replication::HistoryState;
use campfire_net_replication::Interpolated;
use campfire_net_replication::PreSpawned;
use campfire_net_replication::Predicted;
use campfire_net_replication::ReplicationReceiver;
use campfire_net_replication::ReplicationSystems;
use campfire_net_sync::{InputTimelineSetup, SyncedLocalTimeline};
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::Rollback;
use campfire_net_timeline::TimelineRate;
use tracing::{debug, debug_span, trace};

use crate::disable_rollback::DisableRollback;
use crate::disabled_during_rollback::DisabledDuringRollback;
use crate::locally_predicted::LocallyPredicted;
use crate::prediction_counts::PredictionCounts;
use crate::prediction_despawned::PredictionDespawned;
use crate::prediction_history::PredictionHistory;
use crate::prediction_registry::PredictionRegistry;
use crate::prediction_setup::PredictionSetup;
use crate::prediction_systems::PredictionSystems;
use crate::previous_visual::PreviousVisual;
use crate::rollback_check_state::{RollbackCheckState, RollbackKind};
use crate::rollback_check_systems::RollbackCheckSystems;
use crate::rollback_mode::RollbackMode;
use crate::rollback_scan::RollbackScan;
use crate::rollback_systems::RollbackSystems;
use crate::tick_period_history::TickPeriodHistory;

/// Installs prediction rollback detection, restoration, and replay.
#[derive(Debug)]
pub(crate) struct RollbackPlugin;

impl Plugin for RollbackPlugin {
    fn build(&self, app: &mut App) {
        // The other layers' resources come from their plugins: the connection's topology, and
        // replication's registries, confirmed ticks and pre-spawn receiver.
        app.init_resource::<RollbackCheckState>();
        app.init_resource::<RollbackScan>();
        app.init_resource::<PredictionCounts>();
        app.init_resource::<TickPeriodHistory>();
        app.add_observer(TickPeriodHistory::shift_with_local_timeline);
        app.add_observer(RollbackCheckState::shift_with_local_timeline);
        app.add_observer(Self::list_pre_spawn);
        app.add_observer(Self::forget_matched);
        app.add_observer(Self::forget_despawned);
        app.add_systems(FixedPostUpdate, TickPeriodHistory::record_tick);

        app.configure_sets(
            PreUpdate,
            (
                RollbackSystems::Check,
                RollbackSystems::RestoreDespawned.run_if(Rollback::is_active),
                RollbackSystems::Prepare.run_if(Rollback::is_active),
                RollbackSystems::Rollback.run_if(Rollback::is_active),
                RollbackSystems::EndRollback.run_if(Rollback::is_active),
            )
                .chain()
                .in_set(PredictionSystems::Rollback),
        );
        app.configure_sets(
            PreUpdate,
            (
                RollbackCheckSystems::Begin,
                RollbackCheckSystems::Survey,
                RollbackCheckSystems::Decide,
                RollbackCheckSystems::Scan,
                RollbackCheckSystems::Finish,
            )
                .chain()
                .in_set(RollbackSystems::Check),
        );
        app.configure_sets(
            PreUpdate,
            RollbackSystems::Check.after(ReplicationSystems::Receive),
        );
        app.configure_sets(
            PostUpdate,
            // The correction offsets the visual the frame interpolation wrote.
            RollbackSystems::VisualCorrection
                .after(FrameInterpolationSystems::Interpolate)
                .in_set(PredictionSystems::All),
        );

        app.add_systems(
            PreUpdate,
            (
                Self::reset_rollback_check_state_on_topology_change
                    .before(ReplicationSystems::Receive)
                    .before(RollbackSystems::Check),
                Self::check_received_replication_messages
                    .after(ClientSystems::ReceivePackets)
                    .before(ClientSystems::Receive),
                Self::begin_rollback_check.in_set(RollbackCheckSystems::Begin),
                Self::check_rollback.in_set(RollbackCheckSystems::Decide),
                Self::end_rollback_check.in_set(RollbackCheckSystems::Finish),
                (Self::begin_rollback, Self::remove_prediction_despawned)
                    .chain()
                    .in_set(RollbackSystems::RestoreDespawned),
                Self::run_rollback.in_set(RollbackSystems::Rollback),
                Self::end_rollback.in_set(RollbackSystems::EndRollback),
                Self::prune_local_despawn
                    .after(RollbackSystems::EndRollback)
                    .in_set(PredictionSystems::Rollback),
            ),
        );
    }
}

impl RollbackPlugin {
    /// Before we start preparing for rollback, restore each predicted entity whose despawn the
    /// rollback undoes: one the server holds, as its authority wins, and one a prediction despawned
    /// after the rollback tick, as the replay predicts its despawn again. A locally predicted
    /// entity despawned at or before the tick was already gone there, and stays disabled.
    pub(crate) fn remove_prediction_despawned(
        mut commands: Commands<'_, '_>,
        rollback: Res<'_, Rollback>,
        query: Query<
            '_,
            '_,
            (Entity, &PredictionDespawned, Has<Remote>),
            (
                Allow<PredictionDespawned>,
                Or<(With<Predicted>, With<LocallyPredicted>, With<PreSpawned>)>,
            ),
        >,
    ) {
        for (entity, disable, server_held) in &query {
            if server_held || disable.tick > rollback.tick() {
                trace!(
                    ?entity,
                    "Removing PredictionDespawned marker before rollback preparation"
                );
                commands.entity(entity).try_remove::<PredictionDespawned>();
            }
        }
    }

    /// If there is a mismatch, prepares `C` for the rollback, on each entity that keeps its history
    /// and is not kept out of rollbacks.
    ///
    /// This function:
    /// 1. Clears all **predicted** values from rollback_tick onwards (we will re-predict them)
    /// 2. Preserves all **confirmed** values (we know the real server values and will snap to them
    ///    during re-simulation)
    /// 3. Reverts the component to the value at rollback_tick
    ///
    /// Neither history is marked changed, as their types define.
    pub(crate) fn prepare_rollback<C: Component<Mutability = Mutable> + Clone>(
        timeline: Res<'_, LocalTimeline>,
        rollback: Res<'_, Rollback>,
        registry: Res<'_, PredictionRegistry>,
        mut query: Query<
            '_,
            '_,
            (
                Entity,
                Option<&mut C>,
                Option<&ConfirmedHistory<C>>,
                &mut PredictionHistory<C>,
                Has<Interpolated>,
            ),
            Without<DisableRollback>,
        >,
        mut deferred: Deferred<'_, DeferredEntityCommands>,
    ) {
        let current_tick = timeline.tick();
        let rollback_tick = rollback.tick();
        let kind = DebugName::type_name::<C>();
        // Interpolated visuals are presentation-owned: rollback must still rewind these components
        // for replay consistency, but it must not capture them for a correction. The stack's own
        // correction saves the visual it shows in a system of its own.
        let corrected = registry.corrects_custom::<C>();
        for (entity_id, mut live, confirmed_history, mut predicted_history, interpolated) in
            &mut query
        {
            let predicted_history = predicted_history.bypass_change_detection();
            let restore_state = if let Some(confirmed_history) = confirmed_history {
                // A policy-driven state rollback uses the diff-aware completed confirmed tick C
                // stored in PredictionSetup as its rollback target. Completion of C proves that a
                // component without an explicit update is unchanged since its previous confirmed
                // state, even if the check wrote no anchor at C because it stopped at the first
                // mismatch.
                //
                // A forced state rollback uses the same lookup, but relies on the caller's stronger
                // precondition: its explicit rollback target has already been seeded with
                // authoritative confirmed history.
                confirmed_history
                    .get_state_at_or_before(rollback_tick)
                    .cloned()
            } else {
                // State rollback can also cover predicted-only local components
                // that have no authoritative history yet.
                predicted_history
                    .get_state_at_or_before(rollback_tick)
                    .cloned()
            };
            // Only the entries past the target go, as the replay writes them again: those at or
            // before it are the floor a deeper rollback in the same frame needs, which would
            // otherwise seed the history with the current tick's live value, a future value in
            // the past that no later update mends.
            predicted_history.clear_after_tick(rollback_tick);
            if let Some(state) = restore_state.clone() {
                predicted_history.add_state(rollback_tick, state);
            } else if let Some(live) = &live {
                // No state exists at rollback_tick (e.g. the entity was revealed to
                // this client after the rollback target). Prefer the oldest present
                // confirmed sample when one exists: it is the nearest known data
                // to the target (its interval to any tick in the youth gap is a
                // subset of the live value's), so a later restore that floors onto
                // this seed starts from real data instead of a future value. The
                // live component is still left in place either way, and replay
                // snap-corrects onto confirmed samples tick by tick as it reaches
                // them. Without any confirmed data, the replay starts from the
                // current component value, so seed the history with it.
                let seed = confirmed_history
                    .and_then(ConfirmedHistory::start_present)
                    .map_or_else(|| (**live).clone(), |entry| entry.value.clone());
                predicted_history.add_state(rollback_tick, HistoryState::Updated(seed));
            }
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "prepare_rollback_component",
                entity = ?entity_id,
                component = ?kind,
                local_tick = current_tick.0,
                rollback_tick = rollback_tick.0,
                history_len = predicted_history.len(),
                "prepared component rollback"
            );

            // Keep track of the value before the rollback so the app's correction can smooth
            // the jump from it, whatever the rollback is about to do to the component: it may
            // leave the value alone, remove it, or replace it. The component may also be
            // removed now and re-added later in the replay, and the saved value is what the
            // correction is measured against when it comes back.
            if corrected
                && !interpolated
                && let Some(predicted_component) = live.as_deref().cloned()
            {
                // The slot came with the history, so the write moves no table.
                deferred.insert(entity_id, PreviousVisual(Some(predicted_component)));
                trace!(
                    target: "campfire_net_debug::prediction",
                    kind = "previous_visual_stored",
                    entity = ?entity_id,
                    component = ?kind,
                    local_tick = current_tick.0,
                    rollback_tick = rollback_tick.0,
                    "stored previous visual for correction"
                );
            }

            match restore_state {
                // No state exists at rollback_tick. This is not an explicit
                // removal, so leave the current component value in place.
                None => {
                    trace!(
                        entity = ?entity_id,
                        ?kind,
                        ?rollback_tick,
                        "No history entry for component at rollback tick; leaving current value in place"
                    );
                }
                // An explicit removal means the component was authoritatively removed at
                // rollback_tick.
                Some(HistoryState::Removed) => {
                    if live.is_some() {
                        deferred.remove::<C>(entity_id);
                    }
                    trace!("Removing component from predicted entity for rollback");
                }
                Some(HistoryState::Updated(correct)) => {
                    if let Some(live) = &mut live {
                        **live = correct;
                    } else {
                        debug!("Re-adding deleted component to predicted");
                        deferred.insert(entity_id, correct);
                    }
                }
            }
        }
    }

    pub(crate) fn run_rollback(
        world: &mut World,
        disable_rollback: &mut QueryState<Entity, With<DisableRollback>>,
        mut disabled_entities: Local<'_, Vec<Entity>>,
    ) {
        let current_tick = world.resource::<LocalTimeline>().tick();
        let rollback_start_tick = world.resource::<Rollback>().tick();
        // A rollback is made within its window: one to a tick after the present would move the
        // timeline forward for good and replay nothing.
        assert!(
            rollback_start_tick <= current_tick,
            "a rollback restores {rollback_start_tick:?}, after the present {current_tick:?}"
        );

        // The components hold their state at the end of `rollback_start_tick`, so the timeline goes
        // back there and the replay runs forward to the end of `current_tick`.
        let rollback_ticks = current_tick - rollback_start_tick;
        world.resource_mut::<LocalTimeline>().shift(-rollback_ticks);
        debug!(
            "Rollback between {:?} and {:?}",
            rollback_start_tick, current_tick
        );
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "rollback_start",
            local_tick = current_tick.0,
            rollback_tick = rollback_start_tick.0,
            rollback_ticks,
            "starting rollback"
        );

        let time_resource = *world.resource::<Time>();

        let current_fixed_time = *world.resource::<Time<Fixed>>();
        let current_period = current_fixed_time.timestep();
        *world.resource_mut::<Time<Fixed>>() = world.resource::<TickPeriodHistory>().rewind(
            &current_fixed_time,
            rollback_start_tick,
            current_tick,
        );

        // Bevy disables an entity only while it holds a disabling component, so the replay inserts
        // and removes one: a slot that held its state would leave the entity in every query.
        disabled_entities.clear();
        disabled_entities.extend(disable_rollback.iter(world));
        for &entity in &*disabled_entities {
            world.entity_mut(entity).insert(DisabledDuringRollback);
        }

        // The replay runs the fixed schedule, which holds every predicted component and
        // resource, as `bevy_time::fixed::run_fixed_main_schedule()` runs it.
        for i in 0..rollback_ticks {
            // A run of the fixed schedule starts by incrementing the tick.
            let rollback_tick = rollback_start_tick + i + 1;
            let _span = debug_span!("rollback", tick = ?rollback_tick).entered();
            debug!(?rollback_tick, "rollback");
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "rollback_tick",
                local_tick = rollback_tick.0,
                rollback_tick = rollback_tick.0,
                rollback_iteration = i,
                rollback_ticks,
                "running rollback tick"
            );
            let period = world
                .resource::<TickPeriodHistory>()
                .period_or(rollback_tick, current_period);
            let mut fixed_time = world.resource_mut::<Time<Fixed>>();
            fixed_time.set_timestep(period);
            fixed_time.advance_by(period);
            *world.resource_mut::<Time>() = world.resource::<Time<Fixed>>().as_generic();

            world.run_schedule(FixedMain);
        }

        // The replay can despawn an entity.
        for &entity in &*disabled_entities {
            if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                entity_mut.remove::<DisabledDuringRollback>();
            }
        }

        // `current_fixed_time` and the fixed time resource in use (e.g. the
        // rollback fixed time) should be the same after the rollback except that
        // `current_fixed_time` may have an overstep. Use `current_fixed_time` so
        // its overstep isn't lost.
        *world.resource_mut::<Time<Fixed>>() = current_fixed_time;
        // A replayed `SetTickRate` changed the rate after the restored timestep was read.
        let period = world.resource::<TimelineRate>().0.period();
        world.resource_mut::<Time<Fixed>>().set_timestep(period);

        *world.resource_mut::<Time>() = time_resource;
        debug!("Finished rollback. Current tick: {:?}", current_tick);
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "rollback_finish",
            local_tick = current_tick.0,
            rollback_tick = rollback_start_tick.0,
            rollback_ticks,
            "finished rollback"
        );

        let mut counts = world.resource_mut::<PredictionCounts>();
        counts.rollbacks = counts.rollbacks.saturating_add(1);
        counts.rollback_ticks = counts
            .rollback_ticks
            .saturating_add(rollback_ticks.unsigned_abs());
    }

    pub(crate) fn end_rollback(
        rollback: Res<'_, Rollback>,
        mut check_state: ResMut<'_, RollbackCheckState>,
        mut commands: Commands<'_, '_>,
    ) {
        check_state.rollback_kind = RollbackKind::Policy;
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "rollback_end",
            rollback_tick = rollback.tick().0,
            "ending rollback"
        );
        commands.remove_resource::<Rollback>();
    }

    /// Set a flag if we received any replication message this frame.
    /// Also reset the per-frame state.
    fn check_received_replication_messages(
        client_messages: Option<Res<'_, ClientMessages>>,
        mut check_state: ResMut<'_, RollbackCheckState>,
    ) {
        check_state.reset_frame_state();

        if client_messages.is_some_and(|messages| {
            messages.received_count(ServerChannel::Updates) > 0
                || messages.received_count(ServerChannel::Mutations) > 0
        }) {
            check_state.received_messages_this_frame = true;
        }
    }

    fn reset_rollback_check_state_on_topology_change(
        networking: Res<'_, NetworkingState>,
        mut check_state: ResMut<'_, RollbackCheckState>,
    ) {
        if networking.is_changed() {
            check_state.reset_connection_state();
        }
    }

    /// Check if we need to do a rollback. We do this separately from
    /// `RollbackPlugin::prepare_rollback` because even if we stop the
    /// `RollbackPlugin::check_rollback` function early as soon as we find a mismatch, but we need
    /// to rollback all components to the original state.
    ///
    /// Key invariant: a completed confirmed tick C guarantees that for all entities, we have
    /// complete information at C:
    /// - entities that received an update at C have their confirmed value in history;
    /// - entities that did not receive an update have the same value as their last confirmation
    ///   before C.
    #[expect(
        clippy::too_many_arguments,
        reason = "a Bevy system takes each resource it reads"
    )]
    fn check_rollback(
        timeline: SyncedLocalTimeline<'_, '_>,
        input_setup: Res<'_, InputTimelineSetup>,
        prediction_setup: Res<'_, PredictionSetup>,
        mut check_state: ResMut<'_, RollbackCheckState>,
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        server_mutate_ticks: Res<'_, ServerMutateTicks>,
        server_held_disabled: Query<
            '_,
            '_,
            (Entity, &PredictionDespawned),
            (With<Predicted>, With<Remote>, Allow<PredictionDespawned>),
        >,
        mut scan: ResMut<'_, RollbackScan>,
    ) {
        let tick = timeline.tick();
        let received_state = check_state.received_messages_this_frame;
        let max_rollback_ticks = prediction_setup.max_rollback_ticks(&input_setup);
        let server_confirmed_tick = confirmed_ticks.last_confirmed_tick();
        let candidate_confirmed_tick = scan.candidate;

        // Forced rollbacks (requested externally via
        // `RollbackCheckState::request_forced_rollback`) take precedence over
        // policy-driven rollbacks and fire regardless of `rollback_setup.mode`.
        // This lets one-shot mechanisms (e.g. a late-join snapshot) trigger a
        // rollback even on a client whose normal rollback policy is `Disabled`.
        let forced_rollback_kind = core::mem::take(&mut check_state.forced_rollback_kind);
        if let Some(forced_tick) = check_state.forced_rollback_tick.take() {
            debug!(
                ?forced_tick,
                ?forced_rollback_kind,
                "Forced rollback requested via RollbackCheckState::request_forced_rollback"
            );
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "forced_rollback",
                local_tick = tick.0,
                rollback_tick = forced_tick.0,
                "forced rollback requested"
            );
            scan.request(forced_tick, max_rollback_ticks, forced_rollback_kind);
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "policy_rollbacks_skipped_forced",
                local_tick = tick.0,
                "policy-driven rollback checks skipped because a forced rollback is already requested"
            );
            return;
        }

        // Start from the newest globally completed confirmed tick at or before the local tick, then
        // constrain it by unresolved diffs on predicted diff-replicated components.
        //
        // We might be in a situation where a tick is confirmed in ServerMutateTicks, but the diff
        // is not ready and is instead in 'pending' state. The surveys found the earliest 'pending'
        // tick before our candidate. If there are none, we can use C0. Else we find the earliest
        // confirmed tick before that.
        let earliest_pending_tick = scan.earliest_pending;
        let confirmed_tick = |candidate: NetTick| {
            let confirmed = match earliest_pending_tick {
                // P itself is unresolved, so the bound is strict. The selected rollback target is
                // still required to be a globally completed Replicon confirmed tick.
                Some(pending_tick) => confirmed_ticks
                    .latest_completed_before(&server_mutate_ticks, pending_tick)
                    .map(|confirmed_tick| confirmed_tick.tick),
                None => Some(candidate),
            };
            debug_assert!(confirmed.is_none_or(|confirmed| confirmed <= candidate));
            confirmed
        };

        // If we check for rollback on both state and input, state takes precedence.
        match prediction_setup.rollback_setup.mode {
            // if we received a state update, we don't check for mismatches and just set the
            // rollback tick
            RollbackMode::Always => {
                if received_state
                    && scan.has_check_entities
                    && let Some(candidate) = candidate_confirmed_tick
                    && let Some(confirmed_tick) = confirmed_tick(candidate)
                {
                    debug!(
                        ?confirmed_tick,
                        "Rollback because we have received a new confirmed state. (no mismatch check)"
                    );
                    scan.request(confirmed_tick, max_rollback_ticks, RollbackKind::Policy);
                    check_state.set_last_processed_confirmed_tick(confirmed_tick);
                }
            }
            RollbackMode::Check => {
                // Do a rollback check using the confirmed state at C (which is guaranteed to
                // be complete) and the predicted history state at C.
                // The pending-diff bound only lowers the candidate, so a candidate the check
                // already handled skips the scan for it.
                if let Some(candidate) = candidate_confirmed_tick
                    && check_state.has_confirmed_tick_advanced(candidate)
                    && let Some(confirmed_tick) = confirmed_tick(candidate)
                    && check_state.has_confirmed_tick_advanced(confirmed_tick)
                {
                    // A completed mutate tick C certifies every replicated component at C, so
                    // always scan all of them. Explicitly updated components use their received
                    // samples, while unchanged components use their last authoritative value
                    // because completion proves it carried forward to C.
                    trace!(
                        ?tick,
                        ?confirmed_tick,
                        latest_completed_tick = ?server_confirmed_tick,
                        "Checking for state-based rollback at completed mutate tick"
                    );

                    // A despawn predicted at or before C of an entity the server still holds
                    // at C is a misprediction: the rollback brings the entity back.
                    if let Some(entity) =
                        server_held_disabled.iter().find_map(|(entity, disable)| {
                            (disable.tick <= confirmed_tick).then_some(entity)
                        })
                    {
                        debug!(
                            ?confirmed_tick,
                            ?entity,
                            "Rollback because a predicted despawn of a server-held entity is at or before the confirmed tick"
                        );
                        scan.request(confirmed_tick, max_rollback_ticks, RollbackKind::Policy);
                    } else {
                        // Each predicted component compares its predicted value at C with its
                        // effective authoritative value, in the scan stage.
                        scan.scan_tick = Some(confirmed_tick);
                    }

                    // The scan of C ends this stage of the frame's check, so C is processed.
                    check_state.set_last_processed_confirmed_tick(confirmed_tick);
                }
            }
            RollbackMode::Disabled => {}
        }
    }

    /// Selects the newest completed confirmed tick at or before the local tick, and whether this
    /// frame's policy looks at it, for the components' surveys. It resets the frame's scan first,
    /// so a frame before the timeline syncs asks for no rollback.
    fn begin_rollback_check(
        timeline: Option<SyncedLocalTimeline<'_, '_>>,
        prediction_setup: Res<'_, PredictionSetup>,
        check_state: Res<'_, RollbackCheckState>,
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        server_mutate_ticks: Res<'_, ServerMutateTicks>,
        mut scan: ResMut<'_, RollbackScan>,
    ) {
        *scan = RollbackScan::default();
        let Some(timeline) = timeline else {
            return;
        };
        let tick = timeline.tick();
        scan.tick = Some(tick);
        // Let:
        // - T be the current local simulation tick;
        // - S be the globally latest confirmed confirmed tick;
        // - C0 be the latest confirmed confirmed tick with C0 <= T;
        // - P be the earliest unresolved diff tick at or before C0;
        // - C be C0 when no such P exists, otherwise the latest completed confirmed tick before P.
        //
        // In the usual case, the client is ahead of the server so S <= T and C0 = S. The
        // completed-confirmed tick scan checks all replicated predicted components. This is
        // required for correctness: Replicon's confirmation marker is
        // entity-level, so a receive-time check would skip an updated entity even when
        // another predicted component on that entity was unchanged and mismatched.
        //
        // If S > T, Replicon's completion history lets us find C0 even though the latest completed
        // confirmed tick is still in the local future. Diff replication adds one more constraint:
        // an unresolved diff at P makes the effective authoritative state unknown at every tick
        // from P onward. We therefore cannot use C0 when P <= C0. In that case, choose the latest
        // globally completed confirmed tick strictly before the earliest such P. We intentionally
        // derive that fallback from ServerMutateTicks rather than ConfirmedHistory: histories
        // contain explicit component updates and selected unchanged anchors, not every globally
        // completed confirmed tick.
        let candidate = match confirmed_ticks.last_confirmed_tick() {
            Some(confirmed_tick) if confirmed_tick <= tick => Some(confirmed_tick),
            Some(_) => confirmed_ticks
                .latest_completed_at_or_before(&server_mutate_ticks, tick)
                .map(|confirmed_tick| confirmed_tick.tick),
            None => None,
        };
        scan.candidate = candidate;
        // A forced rollback skips the policy, which then looks at nothing.
        if check_state.forced_rollback_tick.is_some() {
            return;
        }
        match prediction_setup.rollback_setup.mode {
            RollbackMode::Always => {
                scan.surveys = check_state.received_messages_this_frame && candidate.is_some();
                scan.counts_targets = scan.surveys;
            }
            RollbackMode::Check => {
                scan.surveys = candidate
                    .is_some_and(|candidate| check_state.has_confirmed_tick_advanced(candidate));
            }
            RollbackMode::Disabled => {}
        }
    }

    /// Asks for the rollback the frame decided on, or the one a component's mismatch at the scan
    /// tick asks for.
    fn end_rollback_check(
        input_setup: Res<'_, InputTimelineSetup>,
        prediction_setup: Res<'_, PredictionSetup>,
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        mut check_state: ResMut<'_, RollbackCheckState>,
        mut scan: ResMut<'_, RollbackScan>,
        mut commands: Commands<'_, '_>,
    ) {
        if let (Some(confirmed_tick), Some(entity)) = (scan.scan_tick, scan.mismatch) {
            let tick = scan.tick.expect("a scan runs once the timeline is synced");
            debug!(
                ?confirmed_tick,
                "Rollback because of mismatch at confirmed tick"
            );
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "confirmed_tick_mismatch",
                entity = ?entity,
                local_tick = tick.0,
                latest_completed_tick = confirmed_ticks.last_confirmed_tick().map(|tick| tick.0),
                completed_tick = confirmed_tick.0,
                rollback_tick = confirmed_tick.0,
                "rollback mismatch detected at confirmed tick"
            );
            let max_rollback_ticks = prediction_setup.max_rollback_ticks(&input_setup);
            scan.request(confirmed_tick, max_rollback_ticks, RollbackKind::Policy);
        }
        // if we have a rollback, despawn any PreSpawned/LocallyPredicted entities that were spawned
        // since the rollback tick (they will get respawned during the rollback)
        //
        // NOTE: if rollback happened at rollback_tick, then we will start running systems starting
        // from rollback_tick + 1. so if the entity was spawned at tick >= rollback_tick + 1, we
        // despawn it, and it can get respawned again
        if let Some(rollback) = scan.requested {
            commands.insert_resource(rollback);
            check_state.rollback_kind = scan.kind;
        }
    }

    /// Lists a receiver's new pre-spawned entity, one no server entity matched yet, for the
    /// rollbacks that despawn it: a pre-spawn is made in `FixedMain`, as its replay makes it again.
    fn list_pre_spawn(
        trigger: On<'_, '_, Add<PreSpawned>>,
        timeline: Res<'_, LocalTimeline>,
        unmatched: Query<'_, '_, (), (With<PreSpawned>, Without<ConfirmHistory>)>,
        receivers: Query<'_, '_, (), (With<Client>, With<Connected>, With<ReplicationReceiver>)>,
        mut state: ResMut<'_, RollbackCheckState>,
    ) {
        if receivers.is_empty() || !unmatched.contains(trigger.entity) {
            return;
        }
        if let Some(tick) = timeline.simulated_tick() {
            state.list_replayed(tick, trigger.entity);
        }
    }

    /// Takes a pre-spawn the server's entity matched, as its first confirmation tells, off the
    /// rollbacks' list: it is the server's entity from then on, which no rollback despawns, as
    /// the server spawns it once and no replayed pre-spawn could match it again
    /// (11-net-stack/replication.md, A matched pre-spawn is the server's entity). The entity is
    /// read by its id, as a query would miss one a predicted despawn disabled.
    fn forget_matched(trigger: On<'_, '_, Add<ConfirmHistory>>, mut world: DeferredWorld<'_>) {
        if world.entity(trigger.entity).contains::<PreSpawned>() {
            world
                .resource_mut::<RollbackCheckState>()
                .forget_replayed(trigger.entity);
        }
    }

    /// Takes a despawned entity off the rollbacks' list.
    fn forget_despawned(
        trigger: On<'_, '_, Despawn<(PreSpawned, LocallyPredicted)>>,
        mut state: ResMut<'_, RollbackCheckState>,
    ) {
        state.forget_replayed(trigger.entity);
    }

    /// At the start of a rollback, despawns the pre-spawned and locally predicted entities that
    /// spawned after its tick, which the replay spawns again, and sets which locally predicted
    /// entities the rollback leaves alone.
    fn begin_rollback(
        rollback: Res<'_, Rollback>,
        mut check_state: ResMut<'_, RollbackCheckState>,
        locally_predicted: Query<'_, '_, &LocallyPredicted>,
        mut protected: Local<'_, EntityHashSet>,
        mut commands: Commands<'_, '_>,
    ) {
        let rollback_tick = rollback.tick();
        let ends_protection = check_state.rollback_kind == RollbackKind::Snapshot;
        debug!(
            ?rollback_tick,
            "Rollback! Despawning all PreSpawned/LocallyPredicted entities spawned after the rollback tick"
        );
        protected.clear();
        protected.extend(check_state.local_skip_despawn.iter().filter_map(
            |(protection_tick, entity)| (*protection_tick > rollback_tick).then_some(*entity),
        ));
        // An entity that spawned after the rollback tick is despawned, as the replay spawns it
        // again, but a protected one; the older ones stay listed until they leave the rollback
        // window. A pre-spawn that is locally predicted too, and protected, is kept.
        let kept = |entity| {
            protected.contains(&entity)
                || (ends_protection
                    && locally_predicted.get(entity).is_ok_and(|predicted| {
                        matches!(predicted, LocallyPredicted::Protected { .. })
                    }))
        };
        let list = &mut check_state.replay_despawn;
        let first_after = list.partition_point(|(spawn_tick, _)| *spawn_tick <= rollback_tick);
        let mut stays = first_after;
        for at in first_after..list.len() {
            let (spawn_tick, entity) = list[at];
            if kept(entity) {
                list[stays] = (spawn_tick, entity);
                stays += 1;
            } else if let Ok(mut despawned) = commands.get_entity(entity) {
                debug!(
                    ?entity,
                    "despawning an entity the rollback's replay spawns again"
                );
                despawned.queue_silenced(DespawnReplicated);
            }
        }
        list.truncate(stays);

        // A protection's tick is the first one a rollback to which takes the entity again: an
        // entity whose tick the rollback is at or past is enabled again and leaves the list, and
        // each remaining one gets `DisableRollback`.
        //
        // A snapshot is an explicit one-shot reconcile (e.g. a late-join snapshot) where the caller
        // has already deposited authoritative confirmed state at `rollback_tick` for every relevant
        // entity. Stamping `DisableRollback` on protected entities during such a reconcile would
        // exclude them from `RollbackPlugin::prepare_rollback` and leave their prediction history
        // out of sync with the rest of the world, so the snapshot ends the protection window of
        // every one.
        if ends_protection {
            for (_, entity) in check_state.local_skip_despawn.drain(..) {
                commands.entity(entity).try_remove::<DisableRollback>();
            }
        } else {
            let split_idx = check_state
                .local_skip_despawn
                .partition_point(|(t, _)| *t <= rollback_tick);
            for (_, entity) in check_state.local_skip_despawn.drain(..split_idx) {
                commands.entity(entity).try_remove::<DisableRollback>();
            }
            for &(_, entity) in &check_state.local_skip_despawn {
                commands.entity(entity).try_insert(DisableRollback);
            }
        }
    }

    /// A locally predicted entity that spawned before the oldest tick a rollback may restore can no
    /// longer be despawned by one, and leaves the list; one whose protection ends before that tick
    /// leaves its list too, rolled back again as the next rollback would leave it, as every
    /// rollback from then on is past its protection.
    fn prune_local_despawn(
        setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        timeline: Res<'_, LocalTimeline>,
        mut check_state: ResMut<'_, RollbackCheckState>,
        mut commands: Commands<'_, '_>,
    ) {
        let oldest = setup.oldest_rollback_tick(timeline.tick(), &input_setup);
        let stale = check_state
            .replay_despawn
            .partition_point(|(spawn_tick, _)| *spawn_tick < oldest);
        if stale > 0 {
            check_state.replay_despawn.drain(..stale);
        }
        let ended = check_state
            .local_skip_despawn
            .partition_point(|(protection_tick, _)| *protection_tick < oldest);
        for (_, entity) in check_state.local_skip_despawn.drain(..ended) {
            // One that despawned since it spawned is no more to roll back.
            if let Ok(mut entity) = commands.get_entity(entity) {
                entity.try_remove::<DisableRollback>();
            }
        }
    }
}

#[cfg(test)]
mod tests;
