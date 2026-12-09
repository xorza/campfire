//! Manages the prediction history buffer, which stores past local predicted component states.
//!
//! The prediction history is used to:
//! 1. Compare local predicted values with confirmed values from the server to detect mismatches
//! 2. Rollback to a past local state and replay the simulation
use core::fmt::{self, Debug, Display};
use core::iter::FilterMap;

use bevy_ecs::component::{ComponentIdFor, Mutable};
use bevy_ecs::prelude::*;
use bevy_ecs::resource::IsResource;
use bevy_ecs::world::DeferredWorld;
use bevy_reflect::Reflect;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::shared::replication::diff::Diffable;
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use bevy_utils::prelude::DebugName;
use campfire_net_core::Iter as EntryIter;
use campfire_net_core::NetTick;
use campfire_net_core::TickBuffer;
use campfire_net_core::Ticked;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::DeferredEntityCommands;
use campfire_net_replication::HistoryComponent;
use campfire_net_replication::HistoryDiffReceiver;
use campfire_net_replication::HistoryState;
use campfire_net_replication::Interpolated;
use campfire_net_replication::PreSpawned;
use campfire_net_replication::Predicted;
use campfire_net_replication::{LiveValue, Seed};
use campfire_net_sync::{InputTimelineSetup, SyncedLocalTimeline};
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::LocalTimelineShift;
use campfire_net_timeline::Rollback;
use tracing::{debug, trace};

use crate::disable_rollback::DisableRollback;
use crate::locally_predicted::LocallyPredicted;
use crate::prediction_registry::PredictionRegistry;
use crate::prediction_setup::PredictionSetup;
use crate::previous_visual::PreviousVisual;
use crate::unseeded_histories::UnseededHistories;

/// Holds the history of locally predicted component states, to allow for rollback.
///
/// This stores only local prediction samples. Authoritative samples from the
/// remote are stored separately in [`ConfirmedHistory`].
///
/// The values stay ordered from oldest (front) to most recent (back), and only the ticks where the
/// value changed hold an entry: a lookup takes the newest entry at or before the tick.
#[derive(Component, Debug, Reflect)]
pub struct PredictionHistory<C> {
    buffer: TickBuffer<HistoryState<C>>,
}

impl<C> Default for PredictionHistory<C> {
    fn default() -> Self {
        Self {
            buffer: TickBuffer::default(),
        }
    }
}

impl<C> PredictionHistory<C> {
    /// Iterates the present values from oldest to most recent.
    pub fn iter(&self) -> Iter<'_, C> {
        self.buffer.iter().filter_map(|entry| match entry.value {
            HistoryState::Updated(value) => Some(Ticked::new(entry.tick, value)),
            HistoryState::Removed => None,
        })
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// The value at the specified tick.
    pub fn get(&self, tick: NetTick) -> Option<&C> {
        self.get_state_at_or_before(tick)?.value()
    }

    /// The full state at the specified tick.
    pub fn get_state_at_or_before(&self, tick: NetTick) -> Option<&HistoryState<C>> {
        let index = self.buffer.index_at_or_before(tick)?;
        self.buffer.get(index).map(|entry| entry.value)
    }

    /// Reset the history for this value
    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Clear states older than the specified tick while keeping the effective
    /// state at `tick` as the new oldest anchor.
    pub fn clear_until_tick(&mut self, tick: NetTick) {
        let Some(anchor) = self.buffer.index_at_or_before(tick) else {
            return;
        };
        // The state at or before `tick` stays, as it resolves the gap until the next entry.
        self.buffer.drain_front(anchor);
        self.buffer.retick_front(tick);
    }

    /// Add a state to the history, replacing one at the same tick.
    /// The tick must not be older than the most recent update in the history: the lookups rely
    /// on the order.
    pub fn add_state(&mut self, tick: NetTick, state: HistoryState<C>) {
        self.buffer.push(tick, state);
    }

    /// Add a value to the history, or the component's absence, as [`Self::add_state`] does.
    pub fn add(&mut self, tick: NetTick, value: Option<C>) {
        self.add_state(
            tick,
            match value {
                Some(value) => HistoryState::Updated(value),
                None => HistoryState::Removed,
            },
        );
    }

    /// Shift every tick by `delta`, as the local timeline does. Entries that would saturate at
    /// tick 0 together keep only the newest.
    pub fn shift(&mut self, delta: i32) {
        self.buffer.shift(delta, |_, _| {});
    }

    /// Every entry, present or removed, from oldest to most recent.
    pub fn states(&self) -> EntryIter<'_, HistoryState<C>> {
        self.buffer.iter()
    }

    /// Clear all states strictly newer than the specified tick.
    pub fn clear_after_tick(&mut self, tick: NetTick) {
        self.buffer.truncate_after(tick);
    }
}

/// The iterator contains the elements that are actually present in the history
/// from the oldest to the most recent
impl<'a, C> IntoIterator for &'a PredictionHistory<C> {
    type Item = Ticked<&'a C>;
    type IntoIter = Iter<'a, C>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Iterator over the present values of a [`PredictionHistory`], from oldest to most recent.
pub type Iter<'a, C> = FilterMap<
    EntryIter<'a, HistoryState<C>>,
    fn(Ticked<&'a HistoryState<C>>) -> Option<Ticked<&'a C>>,
>;

impl<C: Debug> Display for PredictionHistory<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PredictionHistory[")?;
        for (i, Ticked { tick, value: state }) in self.states().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            let state_char = match state {
                HistoryState::Updated(_) => "P",
                HistoryState::Removed => "R",
            };
            write!(f, "{tick:?}:{state_char}")?;
        }
        write!(f, "]")
    }
}

impl<T: Component + Clone> PredictionHistory<T> {
    /// Store every update on the predicted entity in the [`PredictionHistory`], of the entities
    /// whose component changed alone, as change detection tells in a rollback's replay too.
    ///
    /// [`SyncedLocalTimeline`] skips this system until timeline synchronization has completed, so
    /// pre-sync component values are never recorded under invalid local tick labels. This system
    /// only handles changes; removals are handled by [`PredictionHistory::record_removal`], and
    /// the cut to the rollback horizon by [`PredictionHistory::prune_predicted`].
    pub(crate) fn update(
        mut query: Query<'_, '_, (Entity, &T, &mut Self), Changed<T>>,
        timeline: SyncedLocalTimeline<'_, '_>,
    ) {
        // tick for which we will record the history (either the current client tick or the current
        // rollback tick)
        let tick = timeline.tick();
        for (entity, component, mut history) in query.iter_mut() {
            history.add(tick, Some(component.clone()));
            // Structured per-entity snapshot — `entity` is included so queries
            // against the JSONL can segment history growth/reset by entity
            // (e.g. to tell a locally predicted entity's history apart from a
            // just-arrived replicated player's history).
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "prediction_history_predicted",
                entity = ?entity,
                component = ?DebugName::type_name::<T>(),
                local_tick = tick.0,
                history_len = history.len(),
                "recorded predicted component history"
            );
        }
    }

    /// Prunes the predicted history of every entity to the rollback horizon, once a frame in
    /// `PostUpdate`, after the fixed loop recorded it: a cut at a later tick drains what the cuts
    /// of each tick before it would have. A cut is no update, so it marks no history changed.
    pub(crate) fn prune_predicted(
        setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        mut query: Query<'_, '_, &mut Self>,
        timeline: SyncedLocalTimeline<'_, '_>,
    ) {
        let oldest_rollback_tick = setup.oldest_rollback_tick(timeline.tick(), &input_setup);
        for mut history in query.iter_mut() {
            history
                .bypass_change_detection()
                .clear_until_tick(oldest_rollback_tick);
        }
    }

    /// Prune authoritative history on predicted entities to the rollback horizon.
    ///
    /// Runs once per frame in `PostUpdate`: after the fixed loop has recorded history
    /// and after the rollback check for the current frame, so snapshots received in
    /// `PreUpdate` remain visible to the rollback decision, including forced
    /// rollbacks.
    ///
    /// The cut never passes the latest completed confirmed tick: `clear_until_tick` stores
    /// the state at the cut as authoritative there, which past that confirmed tick would be a
    /// stale value at a tick the server has not reached.
    pub(crate) fn prune_confirmed(
        setup: Res<'_, PredictionSetup>,
        input_setup: Res<'_, InputTimelineSetup>,
        confirmed_ticks: Res<'_, ConfirmedTickMap>,
        mut query: Query<'_, '_, &mut ConfirmedHistory<T>, With<Self>>,
        timeline: SyncedLocalTimeline<'_, '_>,
    ) {
        let Some(confirmed_tick) = confirmed_ticks.last_confirmed_tick() else {
            return;
        };
        let oldest_rollback_tick = setup.oldest_rollback_tick(timeline.tick(), &input_setup);
        let cut = oldest_rollback_tick.min(confirmed_tick);

        // A cut is not an authoritative update, which is what `Changed` means for the history.
        for mut history in query.iter_mut() {
            history.bypass_change_detection().clear_until_tick(cut);
        }
    }
}

impl<C: Component> PredictionHistory<C> {
    /// Shift locally indexed prediction history when the local simulation clock jumps.
    pub(crate) fn shift_with_local_timeline(
        trigger: On<'_, '_, LocalTimelineShift>,
        mut query: Query<'_, '_, &mut Self>,
    ) {
        for mut history in query.iter_mut() {
            history.shift(trigger.delta);
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "prediction_history_tick_delta",
                component = ?DebugName::type_name::<C>(),
                tick_span = trigger.delta,
                history_len = history.len(),
                "shifted prediction history ticks"
            );
        }
    }

    /// If a predicted component is removed on the [`Predicted`] entity, add the removal to the
    /// history. [`SyncedLocalTimeline`] skips this observer before timeline synchronization has
    /// completed.
    pub(crate) fn record_removal(
        trigger: On<'_, '_, Remove<C>>,
        mut predicted_query: Query<'_, '_, &mut Self>,
        timeline: SyncedLocalTimeline<'_, '_>,
    ) {
        let tick = timeline.tick();
        if let Ok(mut history) = predicted_query.get_mut(trigger.entity) {
            history.add(tick, None);
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "prediction_history_removed",
                entity = ?trigger.entity,
                component = ?DebugName::type_name::<C>(),
                local_tick = tick.0,
                history_len = history.len(),
                "recorded predicted component removal"
            );
        }
    }
}

impl<C: Component + Clone> PredictionHistory<C> {
    /// When `C` or one of [`Predicted`], [`PreSpawned`] or [`LocallyPredicted`] is added to an
    /// entity, ensure [`PredictionHistory<C>`] is present for predicted entities and resource
    /// entities. [`IsResource`] is an eligibility check rather than a trigger: `Add<C>` already
    /// fires when a resource is inserted, and triggering on every `IsResource` addition would wake
    /// this observer for unrelated resource types.
    pub(crate) fn add_on_prediction(
        trigger: On<'_, '_, Add<(C, Predicted, PreSpawned, LocallyPredicted)>>,
        mut world: DeferredWorld<'_>,
    ) {
        let entity = trigger.entity;
        let Ok(found) = world.get_entity(entity) else {
            return;
        };
        if !(found.contains::<C>() && (is_predicted(found) || found.contains::<IsResource>())) {
            return;
        }
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "prediction_history_insert",
            ?entity,
            component = ?DebugName::type_name::<C>(),
            "inserted prediction history component"
        );
        world.commands().queue(move |world: &mut World| {
            if let Ok(mut entity_mut) = world.get_entity_mut(entity) {
                entity_mut.insert_if_new(Self::default());
            }
        });
    }
}

impl<C: Component<Mutability = Mutable> + Clone> PredictionHistory<C> {
    /// Restores `C` to its state at the rollback's tick, on each entity that keeps its history
    /// and is not kept out of rollbacks: the confirmed state at or before the tick where the
    /// server replicates the component, else the predicted one. The predicted entries after the
    /// tick go, as the replay writes them again, and the confirmed ones stay, as the replay
    /// snaps to them. Neither history is marked changed, as their types define.
    pub(crate) fn restore(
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
                &mut Self,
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
                // The policy's rollback is to a completed confirmed tick, whose completion proves
                // that a component with no update there is unchanged since its confirmed state
                // before, even where the check wrote no anchor as it stopped at the first
                // mismatch. A forced rollback's caller seeded the confirmed history at its tick.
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
}

impl<C: HistoryComponent> PredictionHistory<C> {
    /// Records the absence of `C` before the prediction adds it to an entity the server holds and
    /// sent no `C` for, in both histories, so the check compares the insert once a completed tick
    /// reaches it and a rollback removes one the server did not make
    /// (11-net-stack/replication.md, Absence is seeded in both histories when a component is
    /// predicted on a server-held entity).
    ///
    /// The predicted absence holds through the tick before the one whose history records the
    /// insert. The confirmed one holds at the tick of the entity's latest confirmation: each `C`
    /// the server sends for a predicted entity goes into its confirmed history, so one with none
    /// held no `C` there, and an insert the server makes later lands after it.
    pub(crate) fn seed_absence(trigger: On<'_, '_, Add<C>>, mut world: DeferredWorld<'_>) {
        let entity = trigger.entity;
        let found = world.entity(entity);
        let Some(confirm_history) = found.get::<ConfirmHistory>() else {
            return;
        };
        if !found.contains::<Predicted>()
            || found.contains::<Self>()
            || found.contains::<ConfirmedHistory<C>>()
        {
            return;
        }
        let Some(confirmed_tick) = world
            .get_resource::<ConfirmedTickMap>()
            .and_then(|ticks| ticks.confirmed_state_tick(confirm_history))
        else {
            debug!(
                ?entity,
                component = ?DebugName::type_name::<C>(),
                "no confirmation of the entity resolves to a tick; its absence is not seeded"
            );
            return;
        };
        let timeline = world.resource::<LocalTimeline>();
        // In `FixedMain` the history records the insert at the simulated tick, and outside it
        // at the next one.
        let before = timeline
            .simulated_tick()
            .map_or_else(|| timeline.tick(), |simulated| simulated - 1);
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "seed_absence_for_predicted_insert",
            ?entity,
            component = ?DebugName::type_name::<C>(),
            predicted_tick = before.0,
            confirmed_tick = confirmed_tick.0,
            "seeding both histories with absence for a predicted insert on a server-held entity"
        );
        let mut predicted = Self::default();
        predicted.add_state(before, HistoryState::Removed);
        let mut confirmed = ConfirmedHistory::<C>::default();
        confirmed.insert_removed(confirmed_tick);
        world
            .commands()
            .entity(entity)
            .insert((predicted, confirmed));
    }

    /// Seeds the last replicated value when [`Predicted`] is added manually to an
    /// already-replicated entity on the receiver.
    ///
    /// Initial replication through `PredictedSend` also adds the receiver-side [`Predicted`]
    /// marker, but its marker writer adds [`ConfirmedHistory<C>`] in the same replication command.
    /// The [`Without<ConfirmedHistory<C>>`] query filter therefore makes that path a no-op here.
    ///
    /// Without this baseline an unchanged authoritative component might never
    /// receive another update, leaving state-based prediction unable to compare it
    /// at later completed server ticks.
    pub(crate) fn backfill_confirmed(
        trigger: On<'_, '_, Add<Predicted>>,
        component_id: ComponentIdFor<'_, C>,
        mut world: DeferredWorld<'_>,
    ) {
        // A component added together with Predicted is a new local value, not a
        // previously replicated authoritative baseline.
        if trigger.trigger().components.contains(&component_id.get()) {
            return;
        }
        let entity = trigger.entity;
        let replicated = world
            .get_entity(entity)
            .is_ok_and(|found| found.contains::<ConfirmHistory>());
        if replicated {
            world.commands().queue(move |world: &mut World| {
                Self::seed_or_wait(world, entity);
            });
        }
    }

    /// Seeds `entity`'s confirmed history of `C` from its live value, which stays predicted, or
    /// lists it to seed again while no confirmation of it resolves to a tick.
    fn seed_or_wait(world: &mut World, entity: Entity) {
        match ConfirmedHistory::<C>::seed_from_live(world, entity, LiveValue::Stays) {
            Seed::Seeded(tick) => trace!(
                ?entity,
                ?tick,
                component = ?DebugName::type_name::<C>(),
                "backfilled confirmed history for late prediction opt-in"
            ),
            Seed::Unresolved => {
                let mut unseeded = world.resource_mut::<UnseededHistories<C>>();
                if !unseeded.entities.contains(&entity) {
                    unseeded.entities.push(entity);
                }
            }
            Seed::Skipped => {}
        }
    }

    /// Seeds again each entity whose confirmed history of `C` waited for its confirmation's tick,
    /// before the rollback check surveys `C`.
    pub(crate) fn seed_unseeded(
        mut unseeded: ResMut<'_, UnseededHistories<C>>,
        mut commands: Commands<'_, '_>,
    ) {
        if unseeded.entities.is_empty() {
            return;
        }
        let entities = core::mem::take(&mut unseeded.entities);
        commands.queue(move |world: &mut World| {
            for entity in entities {
                Self::seed_or_wait(world, entity);
            }
        });
    }

    /// During a replay, sets the component to its confirmed state at the end of the previous
    /// tick, where the confirmed history holds one, in place of the predicted value.
    ///
    /// [`PredictionSystems::SnapToConfirmed`](crate::prediction_systems::PredictionSystems::SnapToConfirmed)
    /// gates this system with [`Rollback::is_active`](campfire_net_timeline::Rollback::is_active),
    /// so the global [`Rollback`](campfire_net_timeline::Rollback) resource does not need to be
    /// fetched by every monomorphized component system.
    pub(crate) fn snap_to_confirmed(
        timeline: Option<Res<'_, LocalTimeline>>,
        mut query: Query<'_, '_, (Entity, Option<&mut C>, &ConfirmedHistory<C>), With<Predicted>>,
        mut deferred: Deferred<'_, DeferredEntityCommands>,
    ) {
        let Some(timeline) = timeline else {
            return;
        };
        let tick = timeline.tick();
        for (entity_id, mut live, history) in &mut query {
            // The confirmed value at the end of the previous tick is the state this tick starts
            // from: snapping to this tick's own value would simulate its change twice.
            if let Some(confirmed_state) = history.get_state_at(tick - 1) {
                match confirmed_state {
                    HistoryState::Updated(confirmed_value) => {
                        if let Some(current) = &mut live {
                            if **current != *confirmed_value {
                                trace!(
                                    target: "campfire_net_debug::prediction",
                                    kind = "PredictionHistory::snap_to_confirmed",
                                    entity = ?entity_id,
                                    component = ?DebugName::type_name::<C>(),
                                    local_tick = tick.0,
                                    confirmed_tick = (tick - 1).0,
                                    value = ?confirmed_value,
                                    "snapped predicted component to confirmed value during rollback"
                                );
                                **current = confirmed_value.clone();
                            }
                        } else {
                            trace!(
                                target: "campfire_net_debug::prediction",
                                kind = "snap_to_confirmed_insert",
                                entity = ?entity_id,
                                component = ?DebugName::type_name::<C>(),
                                local_tick = tick.0,
                                confirmed_tick = (tick - 1).0,
                                value = ?confirmed_value,
                                "inserted confirmed component during rollback"
                            );
                            deferred.insert(entity_id, confirmed_value.clone());
                        }
                    }
                    HistoryState::Removed => {
                        if live.is_some() {
                            trace!(
                                target: "campfire_net_debug::prediction",
                                kind = "snap_to_confirmed_remove",
                                entity = ?entity_id,
                                component = ?DebugName::type_name::<C>(),
                                local_tick = tick.0,
                                confirmed_tick = (tick - 1).0,
                                "removed component for confirmed removal during rollback"
                            );
                            deferred.remove::<C>(entity_id);
                        }
                    }
                }
            }
        }
    }
}

impl<C: HistoryComponent + Diffable> PredictionHistory<C> {
    pub(crate) fn add_diff_receiver(
        trigger: On<'_, '_, Add<(C, Predicted, PreSpawned, LocallyPredicted)>>,
        mut world: DeferredWorld<'_>,
    ) {
        let entity = trigger.entity;
        let Ok(found) = world.get_entity(entity) else {
            return;
        };
        if !(found.contains::<C>() && is_predicted(found)) {
            return;
        }
        world.commands().queue(move |world: &mut World| {
            let Some(tick) = world
                .get::<ConfirmHistory>(entity)
                .and_then(|confirm_history| {
                    world
                        .resource::<ConfirmedTickMap>()
                        .confirmed_state_tick(confirm_history)
                })
            else {
                return;
            };
            if let Some(mut storage) = world.get_resource_mut::<ReplicationStorage>() {
                HistoryDiffReceiver::<C>::seed(&mut storage, entity, tick);
            }
        });
    }
}

/// Whether `entity` is predicted, pre-spawned or locally predicted. An observer reads the entity
/// itself, which no app's disabling component hides, where a query would miss an entity an app
/// hides until its prediction starts.
fn is_predicted(entity: EntityRef<'_>) -> bool {
    entity.contains::<Predicted>()
        || entity.contains::<PreSpawned>()
        || entity.contains::<LocallyPredicted>()
}

#[cfg(test)]
mod tests;
