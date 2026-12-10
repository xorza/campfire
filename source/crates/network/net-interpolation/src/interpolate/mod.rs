use std::borrow::Cow;

use bevy_app::{App, Update};
use bevy_ecs::entity::EntityLocation;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use bevy_utils::prelude::DebugName;
use campfire_math::TickRate;
use campfire_net_core::NetTick;
use campfire_net_core::Ticked;
use campfire_net_replication::ComponentTypeId;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::DeferredEntityCommands;
use campfire_net_replication::HistoryComponent;
use campfire_net_replication::HistoryState;
use campfire_net_replication::Interpolated;
use campfire_net_timeline::TimelineRate;
use tracing::trace;

use crate::interpolation_fn::{ComponentInterpolation, InterpolationFn};
use crate::interpolation_holders::InterpolationHolders;
use crate::interpolation_phase_systems::InterpolationPhaseSystems;
use crate::interpolation_registry::registered_rule::InterpolationRuleId;
use crate::interpolation_timeline::InterpolationTimeline;
use crate::pending_diffs::PendingDiffs;
use crate::sample_ticks;

/// Installs the system that applies the component rule `rule_id` of `C`, with `interpolation`,
/// to the live `C` of each entity whose apply the rule holds. An equal value is not written, so
/// `Changed<C>` fires only when the component changes.
pub(crate) fn install_component_interpolation<C: HistoryComponent>(
    app: &mut App,
    rule_id: InterpolationRuleId,
    interpolation: InterpolationFn<C>,
) {
    let system = move |timeline: Res<'_, InterpolationTimeline>,
                       tick_rate: Option<Res<'_, TimelineRate>>,
                       holders: Res<'_, InterpolationHolders>,
                       mut query: Query<
        '_,
        '_,
        (EntityLocation, &mut C, &ConfirmedHistory<C>),
        With<Interpolated>,
    >| {
        let interpolation_tick = timeline.now().tick();
        let interpolation_overstep = timeline.now().overstep().to_f32();
        let tick_rate = tick_rate.map(|rate| rate.0);
        let held = holders.apply(rule_id);
        let interpolation = interpolation.component();
        for (location, live, history) in &mut query {
            if !held.contains(location.archetype_id) {
                continue;
            }
            let Some(HistoryState::Updated(interpolated)) = sample_history_with_interpolation(
                interpolation,
                history,
                interpolation_tick,
                interpolation_overstep,
                tick_rate,
            ) else {
                continue;
            };
            trace!(
                target: "campfire_net_debug::interpolation",
                kind = "interpolation_apply",
                component = ?DebugName::type_name::<C>(),
                interpolation_tick = interpolation_tick.get(),
                interpolation_overstep,
                history_len = history.len(),
                "applied interpolation"
            );
            let _ = set_if_neq(live, interpolated);
        }
    };
    app.add_systems(Update, system.in_set(InterpolationPhaseSystems::Apply));
}

/// Maintains the `ConfirmedHistory<C>` of each entity where a rule that holds `C`'s history
/// keeps it, and seeds one where it is missing.
///
/// At the last completed server tick it carries the newest state forward as unchanged, unless
/// a diff waits to land there; it prunes the entries the interpolation tick passed, but for one
/// a waiting diff lands at; and it queues live `C` insertion or removal when the interpolation
/// timeline crosses a presence boundary.
///
/// Neither change marks the history changed, as [`ConfirmedHistory`] defines. It keeps the
/// history of an entity the app holds disabled too, which the receive fills all the same
/// (11-net-stack/replication.md, Each gate of a link and an entity is a Replicon filter, and each
/// query over replicated entities reads the disabled ones).
pub(crate) fn update_confirmed_history<C: HistoryComponent, P: PendingDiffs<C>>(
    timeline: Res<'_, InterpolationTimeline>,
    confirmed_ticks: Res<'_, ConfirmedTickMap>,
    holders: Res<'_, InterpolationHolders>,
    storage: Option<Res<'_, ReplicationStorage>>,
    mut histories: Query<
        '_,
        '_,
        (
            Entity,
            EntityLocation,
            Has<C>,
            Option<&mut ConfirmedHistory<C>>,
        ),
        (
            With<Interpolated>,
            Or<(With<C>, With<ConfirmedHistory<C>>)>,
            Allow<Disabled>,
        ),
    >,
    mut commands: Commands<'_, '_>,
    mut deferred_apply: Deferred<'_, DeferredEntityCommands>,
) {
    let server_complete_tick = confirmed_ticks.last_confirmed_tick();
    let interpolation_tick = timeline.now().tick();
    let storage = storage.as_deref();
    let maintained = holders.history(ComponentTypeId::of::<C>());
    for (entity, location, present, history) in &mut histories {
        if !maintained.contains(location.archetype_id) {
            continue;
        }
        let Some(mut history) = history else {
            P::seed(entity, &mut commands);
            continue;
        };
        let history = history.bypass_change_detection();
        let pending_at_or_before = P::pending(storage, entity);

        // Replicon's marker fns ran before this system, so at the completed server tick T the
        // component has one of three outcomes:
        // 1. It changed at T, and the history holds its update or removal there.
        // 2. A diff at or before T waits for its base, so its state at T is not known yet and
        //    the history takes no entry there.
        // 3. Neither, so the message's completeness proves that the newest state held through
        //    T, and the history carries it forward as unchanged.
        if let Some(server_complete_tick) = server_complete_tick
            && history.get_state_at(server_complete_tick).is_none()
            && !pending_at_or_before(server_complete_tick)
            && let Some(previous_newest_tick) = history.push_unchanged(server_complete_tick)
        {
            trace!(
                target: "campfire_net_debug::interpolation",
                kind = "confirmed_history_unchanged_advance",
                entity = ?entity,
                component = ?DebugName::type_name::<C>(),
                previous_newest_tick = previous_newest_tick.get(),
                server_complete_tick = server_complete_tick.get(),
                history_len = history.len(),
                "advanced unchanged interpolation history"
            );
        }

        drain_old_history(history, interpolation_tick, pending_at_or_before);

        let state = history.get_state_at_or_before(interpolation_tick);
        queue_history_presence::<C>(&mut deferred_apply, entity, present, state);
    }
}

/// [`DetectChangesMut::set_if_neq`] for a value that may be borrowed: it is compared in place,
/// and cloned only when it differs. It returns whether it wrote the value.
pub(crate) fn set_if_neq<C: Clone + PartialEq>(
    mut component: Mut<'_, C>,
    value: Cow<'_, C>,
) -> bool {
    if *component == *value {
        return false;
    }
    *component = value.into_owned();
    true
}

/// Drops the oldest keyframes while 3+ remain and the second-oldest, the new floor, is passed: a
/// `[behind, newest]` pair stays alive during short loss gaps instead of collapsing to one
/// keyframe. A pending diff at or before the new floor holds the floor, since its value lands
/// there.
pub(crate) fn drain_old_history<C: Component + Clone>(
    history: &mut ConfirmedHistory<C>,
    current_interpolate_tick: NetTick,
    pending_at_or_before: impl Fn(NetTick) -> bool,
) {
    let floor = (1..history.len().saturating_sub(1))
        .map_while(|n| {
            history
                .get_nth_tick(n)
                .filter(|&floor| floor <= current_interpolate_tick && !pending_at_or_before(floor))
        })
        .last();
    if let Some(floor) = floor {
        history.clear_until_tick(floor);
    }
}

pub(crate) fn queue_history_presence<C: Component + Clone>(
    deferred_apply: &mut DeferredEntityCommands,
    entity: Entity,
    present: bool,
    state: Option<&HistoryState<C>>,
) {
    // Apply the history state for the current interpolation time to the live component set:
    // insert once the add/update tick becomes visible, remove once a removal tick is reached,
    // and otherwise leave the current component value alone. A history that starts after the
    // interpolation tick, as one of an entity just switched to interpolation does, holds no state
    // there, and its live value stays until the history reaches it.
    match state {
        Some(HistoryState::Removed) if present => {
            deferred_apply.remove::<C>(entity);
        }
        Some(HistoryState::Updated(value)) if !present => {
            deferred_apply.insert(entity, value.clone());
        }
        _ => {}
    }
}

/// The history's state at the interpolation time: a value held in the history is borrowed, and a
/// blend of two is owned.
pub(crate) fn sample_history_with_interpolation<'a, C: Component + Clone>(
    interpolation: &ComponentInterpolation<C>,
    history: &'a ConfirmedHistory<C>,
    interpolation_tick: NetTick,
    interpolation_overstep: f32,
    tick_rate: Option<TickRate>,
) -> Option<HistoryState<Cow<'a, C>>> {
    let bracket = history_bracket(history, interpolation_tick)?;
    let HistoryState::Updated(start) = bracket.start.value else {
        return Some(HistoryState::Removed);
    };

    let Some(Ticked {
        tick: end_tick,
        value: HistoryState::Updated(end),
    }) = bracket.end
    else {
        return Some(HistoryState::Updated(Cow::Borrowed(start)));
    };

    // Clamp rather than extrapolate beyond the newest confirmed value. This
    // makes late packets converge to the freshest server state instead of
    // overshooting when motion changes direction.
    let cx = sample_ticks::sample_of_ticks(
        bracket.start.tick,
        end_tick,
        interpolation_tick,
        interpolation_overstep,
        tick_rate,
    );
    trace!(
        target: "campfire_net_debug::interpolation",
        kind = "confirmed_history_sample",
        component = ?DebugName::type_name::<C>(),
        interpolation_tick = interpolation_tick.get(),
        start_tick = bracket.start.tick.get(),
        end_tick = end_tick.get(),
        interpolation_overstep,
        fraction = cx.t,
        history_len = history.len(),
        "sampled confirmed history for interpolation"
    );
    Some(HistoryState::Updated(Cow::Owned(interpolation(
        start, end, cx,
    ))))
}

/// Resolved history entry at or before a tick and its successor.
#[derive(Debug)]
pub(crate) struct HistoryBracket<'a, C> {
    pub(crate) start: Ticked<&'a HistoryState<C>>,
    pub(crate) end: Option<Ticked<&'a HistoryState<C>>>,
}

/// The immediate resolved history window around `tick`.
///
/// Both component and bundle interpolation use this lookup so they agree on
/// the bracketing entries around the interpolation timeline.
pub(crate) fn history_bracket<C>(
    history: &ConfirmedHistory<C>,
    tick: NetTick,
) -> Option<HistoryBracket<'_, C>> {
    let start = history.count_at_or_before(tick).checked_sub(1)?;
    Some(HistoryBracket {
        start: history.get_nth_state(start)?,
        end: history.get_nth_state(start + 1),
    })
}

#[cfg(test)]
mod tests;
