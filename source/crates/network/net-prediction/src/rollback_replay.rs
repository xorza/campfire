//! The replay of a rollback. It rewinds `Time<Fixed>` and `Time<()>`, which the stack holds. Any
//! other clock that `FixedMain` advances, as a physics engine's, rolls back as other state does:
//! `register_component::<Time<C>>().local_rollback()` keeps its history, and its writer runs before
//! [`PredictionSystems::UpdateHistory`](crate::prediction_systems::PredictionSystems), so the
//! history holds the value of each tick.
use bevy_app::FixedMain;
use bevy_ecs::prelude::*;
use bevy_time::{Fixed, Time};
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::Rollback;
use campfire_net_timeline::TimelineRate;
use tracing::{debug, debug_span, trace};

use crate::disable_rollback::DisableRollback;
use crate::disabled_during_rollback::DisabledDuringRollback;
use crate::prediction_counts::PredictionCounts;
use crate::rollback_check::RollbackCheck;
use crate::tick_period_history::TickPeriodHistory;

/// The systems that replay a rollback's ticks and end it.
#[derive(Debug)]
pub(crate) struct RollbackReplay;

impl RollbackReplay {
    /// Replays the ticks after the rollback's through the present one.
    pub(crate) fn run(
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
            local_tick = current_tick.get(),
            rollback_tick = rollback_start_tick.get(),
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
            let rollback_tick = rollback_start_tick.offset(i) + 1;
            let _span = debug_span!("rollback", tick = ?rollback_tick).entered();
            debug!(?rollback_tick, "rollback");
            trace!(
                target: "campfire_net_debug::prediction",
                kind = "rollback_tick",
                local_tick = rollback_tick.get(),
                rollback_tick = rollback_tick.get(),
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
            local_tick = current_tick.get(),
            rollback_tick = rollback_start_tick.get(),
            rollback_ticks,
            "finished rollback"
        );

        let mut counts = world.resource_mut::<PredictionCounts>();
        counts.rollbacks = counts.rollbacks.saturating_add(1);
        counts.rollback_ticks = counts
            .rollback_ticks
            .saturating_add(rollback_ticks.unsigned_abs());
    }

    /// Ends the rollback, and the frame's check that asked for it.
    pub(crate) fn end(
        rollback: Res<'_, Rollback>,
        mut check: ResMut<'_, RollbackCheck>,
        mut commands: Commands<'_, '_>,
    ) {
        *check = RollbackCheck::Idle;
        trace!(
            target: "campfire_net_debug::prediction",
            kind = "rollback_end",
            rollback_tick = rollback.tick().get(),
            "ending rollback"
        );
        commands.remove_resource::<Rollback>();
    }
}
