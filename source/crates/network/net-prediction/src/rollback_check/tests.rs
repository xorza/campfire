use bevy_ecs::system::RunSystemOnce;
use campfire_log::internals::LogCheck;
use campfire_net_timeline::Rollback;

use super::*;
use crate::rollback_check_state::ForcedRollback;

const WINDOW: RollbackWindow = RollbackWindow {
    now: NetTick::new(20),
    max_ticks: 16,
};

/// The inputs of a frame at local tick 20 whose policy checks the candidate tick 18.
const INPUTS: CheckInputs = CheckInputs {
    window: WINDOW,
    mode: RollbackMode::Check,
    last_processed: None,
    received_state: false,
    forced: None,
    candidate: Some(NetTick::new(18)),
    server_held_despawn_tick_min: None,
};

/// A world at the decide stage of a frame whose inputs are `inputs`, with no completed tick
/// recorded and nothing surveyed.
fn deciding_world(inputs: CheckInputs) -> World {
    let mut world = World::new();
    world.init_resource::<ConfirmedTickMap>();
    world.init_resource::<ServerMutateTicks>();
    let mut state = RollbackCheckState::default();
    state.last_processed = inputs.last_processed;
    world.insert_resource(state);
    world.insert_resource(RollbackCheck::Survey {
        inputs,
        report: SurveyReport::default(),
    });
    world
}

/// The decide stage hands the scan its tick and records the tick consumed, and a rollback it
/// asks for starts as the check ends.
#[test]
fn the_stages_carry_the_decision_to_the_rollback() {
    let mut world = deciding_world(INPUTS);
    world.run_system_once(RollbackCheck::decide).unwrap();
    assert_eq!(
        *world.resource::<RollbackCheck>(),
        RollbackCheck::Scan {
            window: WINDOW,
            at: NetTick::new(18),
            mismatch: None,
        }
    );
    assert_eq!(
        world
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(NetTick::new(18))
    );

    // A scan that found nothing ends the check with no rollback.
    world.run_system_once(RollbackCheck::end).unwrap();
    assert_eq!(*world.resource::<RollbackCheck>(), RollbackCheck::Idle);
    assert!(!world.contains_resource::<Rollback>());

    // One that found a mismatch rolls back to its tick, for the policy.
    let mismatch = world.spawn_empty().id();
    world.insert_resource(RollbackCheck::Scan {
        window: WINDOW,
        at: NetTick::new(18),
        mismatch: Some(mismatch),
    });
    world.run_system_once(RollbackCheck::end).unwrap();
    let request = WINDOW
        .request(NetTick::new(18), RollbackKind::Policy)
        .unwrap();
    assert_eq!(
        *world.resource::<RollbackCheck>(),
        RollbackCheck::Rollback(request)
    );
    assert_eq!(world.resource::<Rollback>().tick(), NetTick::new(18));
    assert_eq!(
        world.resource::<RollbackCheck>().kind(),
        RollbackKind::Policy
    );
}

/// A rollback asked for outside the window runs none, at either stage that asks, and logs why:
/// at local tick 20 with a window of 16, a forced one to tick 3, 17 back, and a scan's mismatch
/// at tick 3.
#[test]
fn a_refused_rollback_runs_none_and_is_logged() {
    let scoped = LogCheck::scoped(|| {
        let mut world = deciding_world(CheckInputs {
            forced: Some(ForcedRollback {
                tick: NetTick::new(3),
                kind: RollbackKind::Snapshot,
            }),
            ..INPUTS
        });
        world.run_system_once(RollbackCheck::decide).unwrap();
        let decided = *world.resource::<RollbackCheck>();

        let mismatch = world.spawn_empty().id();
        world.insert_resource(RollbackCheck::Scan {
            window: WINDOW,
            at: NetTick::new(3),
            mismatch: Some(mismatch),
        });
        world.run_system_once(RollbackCheck::end).unwrap();
        let ended = *world.resource::<RollbackCheck>();
        assert!(!world.contains_resource::<Rollback>());
        [decided, ended]
    });
    assert_eq!(scoped.value, [RollbackCheck::Idle; 2]);
    let refused = RollbackRefused {
        rollback_tick: 3,
        tick: 20,
        max_rollback_ticks: 16,
    };
    assert_eq!(scoped.check.take::<RollbackRefused>(), [refused; 2]);
}

/// A frame before the timeline syncs gathers no inputs, and leaves a forced rollback for the
/// frame that can run it.
#[test]
fn an_unsynced_timeline_checks_nothing_and_keeps_a_forced_rollback() {
    let mut world = World::new();
    world.init_resource::<PredictionSetup>();
    world.init_resource::<InputTimelineSetup>();
    world.init_resource::<ConfirmedTickMap>();
    world.init_resource::<ServerMutateTicks>();
    let mut state = RollbackCheckState::default();
    state.request_forced_rollback(NetTick::new(10));
    world.insert_resource(state);
    world.insert_resource(RollbackCheck::Received);

    world.run_system_once(RollbackCheck::begin).unwrap();

    assert_eq!(*world.resource::<RollbackCheck>(), RollbackCheck::Idle);
    assert_eq!(
        world
            .resource::<RollbackCheckState>()
            .forced_rollback_tick(),
        Some(NetTick::new(10))
    );
}
