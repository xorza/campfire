//! Rollback steps that the prediction tests share.

use bevy_ecs::prelude::{Res, ResMut, Resource};
use bevy_ecs::world::World;
use bevy_replicon::client::server_mutate_ticks::ServerMutateTicks;
use bevy_replicon::prelude::RepliconTick;
use campfire_net_core::NetTick;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_stepper::Stepper;
use campfire_net_sync::InputTimelineSetup;
use campfire_net_timeline::{LocalTimeline, Rollback};

use crate::fixtures::prediction_layer::PredictionStack;
use crate::prediction_setup::PredictionSetup;
use crate::rollback_check_state::RollbackCheckState;

/// Completes the server's mutate tick `replicon_tick`, which confirms `tick`, as the rollback
/// check reads it.
pub(crate) fn record_completed_mutate_tick(
    world: &mut World,
    replicon_tick: RepliconTick,
    tick: NetTick,
) {
    // The server may have completed the tick already: a second confirmation of it is more
    // messages than the tick had.
    let mut mutate_ticks = world.resource_mut::<ServerMutateTicks>();
    if !mutate_ticks.contains(replicon_tick) {
        mutate_ticks.confirm(replicon_tick, 1);
    }
    let mut confirmed_ticks = world.resource_mut::<ConfirmedTickMap>();
    confirmed_ticks.bridge_complete(replicon_tick, tick);
}

/// Completes the server's mutate tick of `tick`'s number, which confirms `tick`.
pub(crate) fn record_completed_mutate_tick_for_rollback_check(world: &mut World, tick: NetTick) {
    record_completed_mutate_tick(world, RepliconTick::new(tick.get()), tick);
}

/// Records a completed confirmed tick and requests the one-shot rollback, for tests of rollback
/// restoration and replay rather than of mismatch detection.
pub(crate) fn request_forced_rollback_at_completed_tick(
    stepper: &mut Stepper<PredictionStack>,
    tick: NetTick,
) {
    let world = stepper.client_app_mut(0).world_mut();
    record_completed_mutate_tick_for_rollback_check(world, tick);
    world
        .resource_mut::<RollbackCheckState>()
        .request_forced_rollback(tick);
}

/// Starts a rollback of a client's `world` to `tick`, which is in its window, with no check of a
/// mismatch.
pub(crate) fn trigger_state_rollback(world: &mut World, tick: NetTick) {
    let now = world.resource::<LocalTimeline>().tick();
    let max_ticks = world
        .resource::<PredictionSetup>()
        .max_rollback_ticks(world.resource::<InputTimelineSetup>());
    let rollback = Rollback::within(tick, now, max_ticks)
        .unwrap_or_else(|| panic!("{tick:?} is within {max_ticks} ticks before {now:?}"));
    world.insert_resource(rollback);
}

/// A rollback to `tick` under way, for a test of one system of it that reads no present tick.
pub(crate) fn rollback_at(tick: NetTick) -> Rollback {
    Rollback::within(tick, tick, 0).expect("a tick is within its own window")
}

/// Whether a frame ran a rollback, as `record_rollback` sees it.
#[derive(Debug, Resource, Default)]
pub(crate) struct RollbackObserved(pub(crate) bool);

/// Records whether a rollback is under way.
pub(crate) fn record_rollback(
    rollback: Option<Res<'_, Rollback>>,
    mut observed: ResMut<'_, RollbackObserved>,
) {
    observed.0 |= rollback.is_some();
}
