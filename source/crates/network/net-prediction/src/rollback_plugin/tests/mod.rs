use core::fmt::Debug;
use core::time::Duration;

use bevy_ecs::system::RunSystemOnce;
use bevy_replicon::prelude::RepliconTick;
use bevy_replicon::shared::replication::diff::diff_index::DiffIndex;
use bevy_replicon::shared::replication::storage::ReplicationStorage;
use bevy_time::Virtual;
use campfire_math::TickRate;
use campfire_net_connection::NetworkTarget;
use campfire_net_core::Ticked;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_replication::AppComponentExt;
use campfire_net_replication::ComponentRegistry;
use campfire_net_replication::internals::ClientCopies;
use campfire_net_replication::internals::CompRepliconDiff;
use campfire_net_replication::internals::PROPAGATION_FRAMES;
use campfire_net_replication::{HistoryDiffReceiver, PredictionTarget, Replicate};
use campfire_net_stepper::StepperSetup;
use campfire_net_stepper::{AppId, StackLayer, Stepper};
use campfire_net_timeline::LocalTimelineShift;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use bevy_replicon::client::confirm_history::ConfirmHistory;
use bevy_replicon::client::server_mutate_ticks::ServerMutateTicks;
use bevy_time::{Fixed, Time};
use campfire_net_core::NetTick;
use campfire_net_replication::ConfirmedHistory;
use campfire_net_replication::ConfirmedTickMap;
use campfire_net_replication::HistoryState;
use campfire_net_replication::Predicted;
use campfire_net_timeline::LocalTimeline;
use campfire_net_timeline::Rollback;

use crate::disable_rollback::DisableRollback;
use crate::fixtures::prediction_layer::PredictionStack;
use crate::fixtures::protocol::CompPredictionOnly;
use crate::fixtures::steps::{
    RollbackObserved, record_completed_mutate_tick, record_rollback,
    request_forced_rollback_at_completed_tick, rollback_at, trigger_state_rollback,
};
use crate::locally_predicted::LocallyPredicted;
use crate::prediction_despawn_commands_ext::PredictionDespawnCommandsExt;
use crate::prediction_despawned::PredictionDespawned;
use crate::prediction_history::PredictionHistory;
use crate::prediction_registration_ext::PredictionRegistrationExt;
use crate::prediction_registry::PredictionRegistry;
use crate::prediction_setup::PredictionSetup;
use crate::prediction_vitals::PredictionVitals;
use crate::replay_spawns::ReplaySpawns;
use crate::rollback_check_state::RollbackCheckState;
use crate::rollback_mode::RollbackMode;
use crate::rollback_systems::RollbackSystems;

mod pre_spawned;

#[derive(Component, Clone, PartialEq, Debug)]
struct TestComponent(f32);

fn register_test_rollback(world: &mut World) {
    world.init_resource::<ComponentRegistry>();
    world.init_resource::<PredictionRegistry>();
    world.register_component::<TestComponent>();
    let prediction_history_id = world.register_component::<PredictionHistory<TestComponent>>();
    world
        .resource_mut::<PredictionRegistry>()
        .register_rollback::<TestComponent>(prediction_history_id);
}

/// A world that rolls back to `rollback_tick`, with `TestComponent`'s rollback registered.
fn rollback_world(rollback_tick: NetTick) -> World {
    let mut world = World::new();
    world.init_resource::<LocalTimeline>();
    register_test_rollback(&mut world);
    world.insert_resource(PredictionSetup::default());
    world.insert_resource(rollback_at(rollback_tick));
    world
}

/// What a restore to tick 10 leaves of one entity, by its live value, its predicted history and
/// its confirmed one, where the server replicates the component: the live value and the
/// predicted history after it, each state a tick and its value, `None` a removal.
#[test]
fn a_restore_takes_the_state_at_its_tick() {
    type States = &'static [(u32, Option<f32>)];
    struct Case {
        name: &'static str,
        live: Option<f32>,
        predicted: States,
        confirmed: Option<States>,
        kept_out: bool,
        live_after: Option<f32>,
        predicted_after: States,
    }
    let cases = [
        Case {
            name: "the server's insert is added, and is the history's state at the tick",
            live: None,
            predicted: &[],
            confirmed: Some(&[(10, Some(5.0))]),
            kept_out: false,
            live_after: Some(5.0),
            predicted_after: &[(10, Some(5.0))],
        },
        Case {
            name: "the server's removal removes the live value",
            live: Some(1.0),
            predicted: &[(8, Some(1.0))],
            confirmed: Some(&[(10, None)]),
            kept_out: false,
            live_after: None,
            predicted_after: &[(8, Some(1.0)), (10, None)],
        },
        Case {
            name: "the confirmed state before the tick replaces a predicted change, and the \
                   predicted entries after the tick go",
            live: Some(4.0),
            predicted: &[(8, Some(2.0)), (9, Some(3.0)), (11, Some(4.0))],
            confirmed: Some(&[(9, Some(10.0)), (12, Some(20.0))]),
            kept_out: false,
            live_after: Some(10.0),
            predicted_after: &[(8, Some(2.0)), (9, Some(3.0)), (10, Some(10.0))],
        },
        Case {
            name: "with no confirmed history, the predicted state at or before the tick is \
                   restored, and held once",
            live: Some(12.0),
            predicted: &[(8, Some(8.0)), (12, Some(12.0))],
            confirmed: None,
            kept_out: false,
            live_after: Some(8.0),
            predicted_after: &[(8, Some(8.0))],
        },
        Case {
            name: "with no confirmed history, a predicted removal before the tick is restored",
            live: Some(3.0),
            predicted: &[(9, None), (11, Some(3.0))],
            confirmed: None,
            kept_out: false,
            live_after: None,
            predicted_after: &[(9, None)],
        },
        Case {
            name: "before both histories, the live value stays and seeds the predicted one",
            live: Some(99.0),
            predicted: &[(15, Some(99.0))],
            confirmed: None,
            kept_out: false,
            live_after: Some(99.0),
            predicted_after: &[(10, Some(99.0))],
        },
        Case {
            name: "before both histories, the oldest confirmed value, the nearest known, seeds \
                   the predicted one",
            live: Some(99.0),
            predicted: &[(15, Some(99.0))],
            confirmed: Some(&[(12, Some(12.0)), (14, Some(14.0))]),
            kept_out: false,
            live_after: Some(99.0),
            predicted_after: &[(10, Some(12.0))],
        },
        Case {
            name: "an entity kept out of rollbacks is left as it is",
            live: Some(4.0),
            predicted: &[(8, Some(2.0)), (11, Some(4.0))],
            confirmed: Some(&[(9, Some(10.0))]),
            kept_out: true,
            live_after: Some(4.0),
            predicted_after: &[(8, Some(2.0)), (11, Some(4.0))],
        },
    ];
    let state = |value: Option<f32>| match value {
        Some(value) => HistoryState::Updated(TestComponent(value)),
        None => HistoryState::Removed,
    };
    for case in cases {
        let mut world = rollback_world(NetTick::new(10));
        let mut predicted = PredictionHistory::<TestComponent>::default();
        for &(tick, value) in case.predicted {
            predicted.add(NetTick::new(tick), value.map(TestComponent));
        }
        let mut entity = world.spawn((Predicted, predicted));
        if let Some(live) = case.live {
            entity.insert(TestComponent(live));
        }
        if let Some(states) = case.confirmed {
            let mut confirmed = ConfirmedHistory::<TestComponent>::default();
            for &(tick, value) in states {
                confirmed.insert(NetTick::new(tick), RepliconTick::new(tick), state(value));
            }
            entity.insert(confirmed);
        }
        if case.kept_out {
            entity.insert(DisableRollback);
        }
        let entity = entity.id();

        world
            .run_system_once(PredictionHistory::<TestComponent>::restore)
            .unwrap();

        assert_eq!(
            world.get::<TestComponent>(entity).map(|live| live.0),
            case.live_after,
            "{}",
            case.name
        );
        let history = world
            .get::<PredictionHistory<TestComponent>>(entity)
            .unwrap();
        let expected = (case.predicted_after.iter()).map(|&(tick, value)| (tick, state(value)));
        assert!(
            (history.states())
                .map(|entry| (entry.tick.get(), entry.value.clone()))
                .eq(expected),
            "{}: {:?}",
            case.name,
            history.states().collect::<Vec<_>>()
        );
    }
}

/// Rollback churn (two rollbacks in one window, the second deeper than
/// the first): the first rollback must discard only the entries it
/// invalidates, so the deeper rollback still finds an exact per-tick
/// floor sample instead of falling through to seeding the history with
/// the current-tick live value — which would inject a future value into
/// the past and permanently diverge the replay.
#[test]
fn a_rollback_keeps_the_history_before_its_tick_for_a_deeper_one() {
    let mut world = rollback_world(NetTick::new(13));

    let mut history = PredictionHistory::<TestComponent>::default();
    for tick in [8, 10, 12, 15] {
        history.add(NetTick::new(tick), Some(TestComponent(tick as f32)));
    }
    let predicted = world.spawn((Predicted, TestComponent(15.0), history)).id();
    let states = |world: &World| -> Vec<(u32, f32)> {
        let history = world
            .get::<PredictionHistory<TestComponent>>(predicted)
            .unwrap();
        (history.iter())
            .map(|state| (state.tick.get(), state.value.0))
            .collect()
    };

    // First rollback to tick 13: entries at-or-before 13 are preserved,
    // strictly newer entries are discarded, and the component restores
    // to the floor sample of the target, the one at 12, which the history
    // of a component with no confirmed history holds once.
    world
        .run_system_once(PredictionHistory::<TestComponent>::restore)
        .unwrap();

    let history = world
        .get::<PredictionHistory<TestComponent>>(predicted)
        .unwrap();
    assert_eq!(
        history.get_state_at_or_before(NetTick::new(8)),
        Some(&HistoryState::Updated(TestComponent(8.0))),
        "an entry before the rollback target must be preserved"
    );
    assert_eq!(
        history.get_state_at_or_before(NetTick::new(15)),
        Some(&HistoryState::Updated(TestComponent(12.0))),
        "entries newer than the rollback target are discarded (the floor \
         sample at a later tick is the restored target value)"
    );
    assert_eq!(
        world.get::<TestComponent>(predicted),
        Some(&TestComponent(12.0)),
        "the component restores to the floor sample at the rollback target"
    );
    assert_eq!(states(&world), [(8, 8.0), (10, 10.0), (12, 12.0)]);

    // Second, DEEPER rollback to tick 8: restores from the preserved
    // per-tick sample, not from the live post-first-rollback value.
    world.insert_resource(rollback_at(NetTick::new(8)));
    world
        .run_system_once(PredictionHistory::<TestComponent>::restore)
        .unwrap();
    assert_eq!(
        world.get::<TestComponent>(predicted),
        Some(&TestComponent(8.0)),
        "the deeper rollback restores the preserved per-tick sample"
    );
    assert_eq!(states(&world), [(8, 8.0)]);
}

/// https://github.com/cBournhonesque/lightyear/issues/1692
/// A Full-mode component the server inserts MID-GAME on an already-predicted
/// entity — one the client never predicts itself (think a server-authoritative
/// `Dead` marker) — must still reach the Predicted entity, even when the
/// client's prediction never mispredicts.
///
/// Without the fix, the confirmed insert is parked in `ConfirmedHistory<C>`:
/// the completed-confirmed tick scan returns early without a retained predicted
/// sample, and `PredictionHistory::restore` skips the component entirely because the
/// entity has no `PredictionHistory<C>` — so the component only ever arrives
/// as a side effect of a rollback caused by something else.
#[test]
fn a_late_server_insert_of_an_unpredicted_component_reaches_the_predicted_entity() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());

    // Spawn a predicted entity WITHOUT CompFull.
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    let predicted = stepper
        .client_copy(0, server_entity)
        .expect("entity was not replicated to client");
    assert!(stepper.client_world(0).get::<CompFull>(predicted).is_none());

    // Settle well past the spawn so this is a true mid-game insert, not part
    // of the initial sync.
    stepper.frame_step(10);

    // The server inserts the component mid-game. The client has no system
    // predicting CompFull and nothing else mispredicts, so no rollback fires
    // for any other reason.
    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .insert(CompFull(42.0));

    // Replication + the completed-mutate-tick scan get time to deliver.
    stepper.frame_step(20);

    assert_eq!(
        stepper.client_world(0).get::<CompFull>(predicted),
        Some(&CompFull(42.0)),
        "server-inserted Full-mode component never reached the Predicted entity (#1692)"
    );
}

fn setup() -> (Stepper<PredictionStack>, Entity) {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());

    // add predicted/confirmed entities
    let predicted = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompFull(1.0)))
        .id();
    // run one frame to initialize prediction history for the entity
    stepper.frame_step(1);
    (stepper, predicted)
}

fn insert_confirmed<C: Component + PartialEq>(
    world: &mut World,
    entity: Entity,
    tick: NetTick,
    value: Option<C>,
) {
    let state = match value {
        Some(value) => HistoryState::Updated(value),
        None => HistoryState::Removed,
    };
    let message = RepliconTick::new(tick.get());
    let mut entity_mut = world.entity_mut(entity);
    if let Some(mut history) = entity_mut.get_mut::<ConfirmedHistory<C>>() {
        history.insert(tick, message, state);
    } else {
        let mut history = ConfirmedHistory::<C>::default();
        history.insert(tick, message, state);
        entity_mut.insert(history);
    }
}

/// The newest tick whose mutations the client received. A fake completion at or before it meets
/// no server message still on its way, which would complete the tick a second time.
fn last_received_tick(stepper: &Stepper<PredictionStack>) -> NetTick {
    NetTick::new(
        stepper
            .client_world(0)
            .resource::<ServerMutateTicks>()
            .last_tick()
            .get(),
    )
}

/// The ticks a rollback to `rollback_tick` and the next frame's tick run, from `current_tick`:
/// the replay of each tick after the rollback tick, then the next tick.
fn replayed_ticks(current_tick: NetTick, rollback_tick: NetTick) -> f32 {
    f32::from(i16::try_from(current_tick + 1 - rollback_tick).unwrap())
}

fn reset_confirmed_tick_state(world: &mut World) {
    world.insert_resource(ServerMutateTicks::default());
    world.insert_resource(ConfirmedTickMap::default());
    world.insert_resource(RollbackCheckState::default());
}

#[derive(Debug, Resource, Default)]
struct ObservedRollbackStart(Option<NetTick>);

fn record_rollback_start(
    rollback: Option<Res<'_, Rollback>>,
    mut observed: ResMut<'_, ObservedRollbackStart>,
) {
    if observed.0.is_none() {
        observed.0 = rollback.map(|rollback| rollback.tick());
    }
}

fn observe_rollback_start(app: &mut App) {
    app.insert_resource(ObservedRollbackStart::default());
    app.add_systems(
        PreUpdate,
        record_rollback_start
            .after(RollbackSystems::Check)
            .before(RollbackSystems::Prepare),
    );
}

fn increment_and_remove(
    mut commands: Commands<'_, '_>,
    mut query: Query<'_, '_, (Entity, &mut CompFull), With<Predicted>>,
) {
    for (entity, mut comp) in query.iter_mut() {
        comp.0 += 1.0;
        if comp.0 == 5.0 {
            commands.entity(entity).remove::<CompFull>();
        }
    }
}

/// Client prediction removes a component, but server still has it.
/// On rollback, the component should be restored.
#[test]
fn a_rollback_restores_a_predicted_removal() {
    let (mut stepper, predicted) = setup();

    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_and_remove);

    // Run until CompFull is removed (1.0 → 2.0 → 3.0 → 4.0 → 5.0 → removed)
    stepper.frame_step(5);
    assert!(
        stepper.client_world(0).get::<CompFull>(predicted).is_none(),
        "CompFull should have been removed by prediction"
    );

    let tick = stepper.client_tick(0);
    let rollback_tick = last_received_tick(&stepper);
    // The server confirms CompFull = -10.0 at the rollback tick: it still exists.
    insert_confirmed(
        stepper.client_world_mut(0),
        predicted,
        rollback_tick,
        Some(CompFull(-10.0)),
    );

    request_forced_rollback_at_completed_tick(&mut stepper, rollback_tick);
    stepper.frame_step(1);

    // CompFull is re-added and re-simulated: -10 plus one increment for each tick run.
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted)
            .unwrap()
            .0,
        -10.0 + replayed_ticks(tick, rollback_tick),
        "Predicted-removed component should be restored and re-simulated on rollback"
    );
}

/// Client uses `prediction_despawn` on an entity.
/// On rollback (to before the despawn), the entity should be re-enabled.
#[test]
fn a_rollback_restores_a_predicted_despawn() {
    let (mut stepper, predicted) = setup();

    stepper.frame_step(1);
    let rollback_tick = stepper.client_tick(0);
    stepper.frame_step(1);

    // Predicted-despawn the entity (adds PredictionDespawned, doesn't actually despawn)
    stepper
        .client_world_mut(0)
        .commands()
        .entity(predicted)
        .prediction_despawn();
    stepper.frame_step(1);

    assert!(
        stepper.client_world(0).get_entity(predicted).is_ok(),
        "Entity should still exist after prediction_despawn"
    );
    assert!(
        stepper
            .client_world(0)
            .get::<PredictionDespawned>(predicted)
            .is_some(),
        "Entity should have PredictionDespawned marker"
    );

    // Trigger rollback to before the despawn
    request_forced_rollback_at_completed_tick(&mut stepper, rollback_tick);
    stepper.frame_step(1);

    // PredictionDespawned should be removed, entity re-enabled
    assert!(
        stepper.client_world(0).get_entity(predicted).is_ok(),
        "Entity should still exist after rollback"
    );
    assert!(
        stepper
            .client_world(0)
            .get::<PredictionDespawned>(predicted)
            .is_none(),
        "PredictionDespawned should be removed after rollback"
    );
    assert_eq!(
        stepper.client_world(0).get::<CompFull>(predicted).unwrap(),
        &CompFull(1.0),
        "Component should be restored to value at rollback tick"
    );
}

/// A replayed entity, spawned in the simulation of a tick, is despawned by a rollback to before
/// that tick, as the replay spawns it again.
#[test]
fn a_rollback_despawns_a_predicted_spawn() {
    let (mut stepper, _) = setup();
    stepper.frame_step(1);

    let replayed = stepper.client_fixed_update(0, |world| {
        world
            .spawn((Predicted, LocallyPredicted::Replayed, CompFull(1.0)))
            .id()
    });
    let tick = stepper.client_tick(0);
    assert_eq!(
        stepper.client_world(0).resource::<ReplaySpawns>().despawn(),
        [(tick, replayed)]
    );

    trigger_state_rollback(stepper.client_world_mut(0), tick - 1);
    stepper.frame_step(1);

    assert!(stepper.client_world(0).get_entity(replayed).is_err());
}

fn increment_component(mut query: Query<'_, '_, &mut CompFull, With<Predicted>>) {
    for mut comp in query.iter_mut() {
        comp.0 += 1.0;
    }
}

/// A one-off spawn at 3 outside `FixedMain`, after tick T, with a system that adds 1 each tick,
/// is at 4 a tick later. A rollback to T - 1, before its spawn, replays T and T + 1 without it,
/// so the frame's own tick alone takes it to 5: restored to no history and replayed with the
/// rest, it would end at 4 + 2 + 1 = 7.
#[test]
fn a_rollback_to_before_a_protected_spawn_leaves_it_out_of_the_replay() {
    let (mut stepper, _) = setup();
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);
    stepper.frame_step(1);
    let tick = stepper.client_tick(0);
    let one_off = stepper
        .client_world_mut(0)
        .spawn((
            Predicted,
            LocallyPredicted::Protected { ticks: 0 },
            CompFull(3.0),
        ))
        .id();
    let value = |stepper: &Stepper<PredictionStack>| {
        stepper.client_world(0).get::<CompFull>(one_off).unwrap().0
    };
    stepper.frame_step(1);
    assert_eq!(value(&stepper), 4.0);
    let rollback_ticks_before = stepper
        .client_world(0)
        .resource::<PredictionVitals>()
        .rollback_ticks();

    trigger_state_rollback(stepper.client_world_mut(0), tick - 1);
    stepper.frame_step(1);

    assert_eq!(value(&stepper), 5.0);
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<PredictionVitals>()
            .rollback_ticks()
            - rollback_ticks_before,
        2
    );
}

/// The prediction adds `CompPredictionOnly`, which the server never gives the entity, in the
/// simulation of tick T. Both histories take its absence, the predicted one through T - 1 and
/// the confirmed one at the entity's confirmation, so the check finds the insert once a
/// completed tick reaches T, and its one rollback removes the component.
#[test]
fn a_predicted_insert_the_server_never_makes_is_rolled_back() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            CompFull(1.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);
    let predicted = stepper.client_copy(0, server_entity).unwrap();
    let confirmation = {
        let world = stepper.client_world(0);
        world
            .resource::<ConfirmedTickMap>()
            .confirmed_state_tick(world.get::<ConfirmHistory>(predicted).unwrap())
            .unwrap()
    };

    stepper.client_fixed_update(0, move |world| {
        world.entity_mut(predicted).insert(CompPredictionOnly(1.0));
    });
    let tick = stepper.client_tick(0);

    let world = stepper.client_world(0);
    let history = world
        .get::<PredictionHistory<CompPredictionOnly>>(predicted)
        .unwrap();
    assert!(history.states().eq([
        Ticked::new(tick - 1, &HistoryState::Removed),
        Ticked::new(tick, &HistoryState::Updated(CompPredictionOnly(1.0))),
    ]));
    let confirmed = world
        .get::<ConfirmedHistory<CompPredictionOnly>>(predicted)
        .unwrap();
    assert_eq!(confirmed.len(), 1);
    assert_eq!(
        confirmed.get_state_at(confirmation),
        Some(&HistoryState::Removed)
    );
    let rollbacks_before = world.resource::<PredictionVitals>().rollbacks();

    stepper.frame_step(12);

    let world = stepper.client_world(0);
    assert_eq!(world.get::<CompPredictionOnly>(predicted), None);
    assert_eq!(
        world.resource::<PredictionVitals>().rollbacks() - rollbacks_before,
        1
    );
}

/// Client prediction modifies a component value differently than the server.
/// On rollback, the component should snap to the confirmed value and re-simulate.
#[test]
fn a_rollback_corrects_a_predicted_change() {
    let (mut stepper, predicted) = setup();

    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);

    // Run 3 frames: CompFull goes 1.0 → 2.0 → 3.0 → 4.0
    stepper.frame_step(3);
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted)
            .unwrap()
            .0,
        4.0
    );

    let tick = stepper.client_tick(0);
    // Server says CompFull was actually 10.0 at tick-2 (different from predicted 2.0)
    insert_confirmed(
        stepper.client_world_mut(0),
        predicted,
        tick - 2,
        Some(CompFull(10.0)),
    );

    request_forced_rollback_at_completed_tick(&mut stepper, tick - 2);
    stepper.frame_step(1);

    // Snap to 10.0 at tick-2, re-simulate 3 ticks: 10.0 + 3 = 13.0
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted)
            .unwrap()
            .0,
        13.0,
        "Modified component should be corrected to confirmed value and re-simulated"
    );
}

/// If one predicted entity triggers a rollback from an older tick while another
/// predicted entity already has a newer confirmed tick, the newer confirmed
/// value must be preserved during replay.
#[test]
fn a_rollback_keeps_the_later_confirmed_values_of_other_entities() {
    let (mut stepper, predicted_a) = setup();
    let predicted_b = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompFull(10.0)))
        .id();

    // Initialize prediction history for the second entity.
    stepper.frame_step(1);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);

    // Build enough history so rollback and later confirmed ticks are distinct.
    stepper.frame_step(4);
    let current_tick = stepper.client_tick(0);
    let rollback_tick = current_tick - 3;
    let later_confirmed_tick = current_tick - 1;

    let rollback_replicon_tick = RepliconTick::new(rollback_tick.get());
    let later_replicon_tick = RepliconTick::new(later_confirmed_tick.get());

    let world = stepper.client_world_mut(0);
    world
        .resource_mut::<ConfirmedTickMap>()
        .bridge_record(RepliconTick::default(), rollback_tick);
    world
        .resource_mut::<ConfirmedTickMap>()
        .bridge_record(rollback_replicon_tick, rollback_tick);
    world
        .resource_mut::<ConfirmedTickMap>()
        .bridge_record(later_replicon_tick, later_confirmed_tick);
    insert_confirmed(world, predicted_a, rollback_tick, Some(CompFull(100.0)));
    world
        .entity_mut(predicted_a)
        .insert(ConfirmHistory::new(rollback_replicon_tick));

    insert_confirmed(
        world,
        predicted_b,
        later_confirmed_tick,
        Some(CompFull(200.0)),
    );
    world
        .entity_mut(predicted_b)
        .insert(ConfirmHistory::new(later_replicon_tick));

    trigger_state_rollback(stepper.client_world_mut(0), rollback_tick);
    stepper.frame_step(1);

    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_a)
            .unwrap()
            .0,
        104.0,
        "Rollback initiator should replay from the older confirmed tick through the current frame tick"
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_b)
            .unwrap()
            .0,
        // 200 is the state at the end of tick N - 1; ticks N and N + 1 add 1 each.
        202.0,
        "Later confirmed value on another entity should be preserved and replayed across the remaining rollback ticks and the current frame tick"
    );
}

/// Multiple explicit confirmed samples for the same component should survive an
/// older rollback. The rollback starts at the older mismatch, then replay still
/// snaps to the later confirmed sample.
#[test]
fn a_batch_of_confirmed_values_survives_an_older_rollback() {
    let (mut stepper, predicted) = setup();
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);

    stepper.frame_step(4);
    let current_tick = stepper.client_tick(0);
    let rollback_tick = last_received_tick(&stepper);
    let later_confirmed_tick = current_tick - 1;
    assert!(rollback_tick < later_confirmed_tick);

    let world = stepper.client_world_mut(0);
    insert_confirmed(world, predicted, rollback_tick, Some(CompFull(100.0)));
    insert_confirmed(
        world,
        predicted,
        later_confirmed_tick,
        Some(CompFull(200.0)),
    );

    request_forced_rollback_at_completed_tick(&mut stepper, rollback_tick);
    stepper.frame_step(1);

    let confirmed_history = stepper
        .client_world(0)
        .get::<ConfirmedHistory<CompFull>>(predicted)
        .unwrap();
    assert!(
        confirmed_history
            .get_state_at(later_confirmed_tick)
            .is_some(),
        "later confirmed sample should survive rollback preparation"
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted)
            .unwrap()
            .0,
        // The confirmed 200 is a tick's end state; the two ticks after it add 1 each.
        202.0,
        "rollback replay should still snap to the later confirmed sample"
    );
}

#[test]
fn a_shift_of_the_local_timeline_leaves_the_confirmed_history() {
    let (mut stepper, predicted) = setup();

    let confirmed_tick = NetTick::new(10);
    insert_confirmed(
        stepper.client_world_mut(0),
        predicted,
        confirmed_tick,
        Some(CompFull(10.0)),
    );

    let predicted_tick = NetTick::new(5);
    let mut prediction_history = PredictionHistory::<CompFull>::default();
    prediction_history.add(predicted_tick, Some(CompFull(5.0)));
    stepper
        .client_world_mut(0)
        .entity_mut(predicted)
        .insert(prediction_history);

    // A replayed spawn's tick and a prediction despawn's are the local timeline's too, and move
    // with it.
    let despawned = stepper
        .client_world_mut(0)
        .spawn(PredictionDespawned {
            tick: NetTick::new(5),
        })
        .id();
    let replayed =
        stepper.client_fixed_update(0, |world| world.spawn(LocallyPredicted::Replayed).id());
    let spawn_tick = stepper.client_tick(0);

    stepper
        .client_world_mut(0)
        .trigger(LocalTimelineShift { delta: 100 });

    let world = stepper.client_world(0);
    assert_eq!(
        world.resource::<ReplaySpawns>().despawn(),
        [(spawn_tick + 100, replayed)]
    );
    let despawned = world
        .entity(despawned)
        .get::<PredictionDespawned>()
        .unwrap();
    assert_eq!(despawned.tick, NetTick::new(105));
    let confirmed_history = world
        .get::<ConfirmedHistory<CompFull>>(predicted)
        .expect("confirmed history should still be present");
    assert!(
        confirmed_history.get_state_at(confirmed_tick).is_some(),
        "confirmed history is already in authoritative server tick space and must not shift"
    );
    assert!(
        confirmed_history
            .get_state_at(confirmed_tick + 100)
            .is_none(),
        "timeline sync must not move authoritative confirmed samples into the future"
    );

    let prediction_history = world
        .get::<PredictionHistory<CompFull>>(predicted)
        .expect("prediction history should still be present");
    assert!(
        prediction_history
            .get_state_at_or_before(predicted_tick)
            .is_none(),
        "local prediction samples from before sync should be shifted"
    );
    assert!(
        prediction_history
            .get_state_at_or_before(predicted_tick + 100)
            .is_some(),
        "prediction history should follow the local timeline sync"
    );
}

/// A completed mutate tick is a global confirmation point. If one entity receives an
/// explicit update at that tick and another entity does not, the unchanged entity should
/// still be checked against its last confirmed value at the completed tick.
#[test]
fn a_completed_mutate_tick_checks_each_unchanged_entity() {
    let (mut stepper, updated) = setup();
    let unchanged = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompFull(10.0)))
        .id();

    stepper.frame_step(1);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);
    observe_rollback_start(stepper.client_app_mut(0));

    // Build a few ticks of prediction history after initializing the second entity.
    stepper.frame_step(4);
    let completed_tick = stepper.client_tick(0) - 2;
    let previous_confirmed_tick = completed_tick - 1;

    let updated_replicon_tick = RepliconTick::new(700);
    let previous_replicon_tick = RepliconTick::new(699);

    let world = stepper.client_world_mut(0);
    record_completed_mutate_tick(world, updated_replicon_tick, completed_tick);
    world
        .resource_mut::<ConfirmedTickMap>()
        .bridge_record(previous_replicon_tick, previous_confirmed_tick);

    insert_confirmed(world, updated, completed_tick, Some(CompFull(1.0)));
    world
        .entity_mut(updated)
        .insert(ConfirmHistory::new(updated_replicon_tick));

    insert_confirmed(
        world,
        unchanged,
        previous_confirmed_tick,
        Some(CompFull(20.0)),
    );
    world
        .entity_mut(unchanged)
        .insert(ConfirmHistory::new(previous_replicon_tick));

    stepper.frame_step(1);

    assert_eq!(
        stepper
            .client_world(0)
            .resource::<ObservedRollbackStart>()
            .0,
        Some(completed_tick),
        "Unchanged entity mismatch should roll back from the completed mutate tick"
    );
}

/// An entity-level confirmation at C can come from a different replicated component. It must not
/// suppress the check for a predicted component that was unchanged at C.
#[test]
fn a_completed_mutate_tick_checks_an_unchanged_component_of_a_confirmed_entity() {
    let (mut stepper, predicted) = setup();
    observe_rollback_start(stepper.client_app_mut(0));

    // This component will receive an explicit, matching authoritative update at C. Its presence
    // makes this a real mixed entity: one predicted component is updated while `CompFull` is
    // unchanged at C.
    stepper
        .client_world_mut(0)
        .entity_mut(predicted)
        .insert(CompPredictionOnly(7.0));

    stepper.frame_step(4);
    let completed_tick = stepper.client_tick(0) - 2;
    let previous_confirmed_tick = completed_tick - 1;
    let completed_replicon_tick = RepliconTick::new(710);

    let world = stepper.client_world_mut(0);
    record_completed_mutate_tick(world, completed_replicon_tick, completed_tick);

    insert_confirmed(
        world,
        predicted,
        completed_tick,
        Some(CompPredictionOnly(7.0)),
    );
    // `CompFull` itself has no sample at C, so its effective authoritative value remains the
    // mismatching earlier value even though the same entity was explicitly updated at C.
    insert_confirmed(
        world,
        predicted,
        previous_confirmed_tick,
        Some(CompFull(20.0)),
    );
    assert_ne!(
        world
            .get::<PredictionHistory<CompFull>>(predicted)
            .and_then(|history| history.get_at_or_before(completed_tick)),
        Some(&CompFull(20.0)),
        "the unchanged CompFull must be mismatched in prediction history at C"
    );
    world
        .entity_mut(predicted)
        .insert(ConfirmHistory::new(completed_replicon_tick));

    stepper.frame_step(1);

    assert_eq!(
        stepper
            .client_world(0)
            .resource::<ObservedRollbackStart>()
            .0,
        Some(completed_tick),
        "An entity confirmation at C must not hide an unchanged component mismatch"
    );
}

/// A diff component does not need an explicit sample at every completed confirmed tick. Once all
/// mutate messages for C are received and no diff at or before C is pending, its last materialized
/// value is known to carry forward to C.
#[test]
fn the_confirmed_tick_advances_past_the_last_diff_update() {
    let (mut stepper, predicted) = setup();
    stepper
        .client_world_mut(0)
        .entity_mut(predicted)
        .insert(CompRepliconDiff(1));
    stepper.frame_step(3);

    let completed_tick = stepper.client_tick(0) - 1;
    let last_diff_update_tick = completed_tick - 1;
    let completed_replicon_tick = RepliconTick::new(711);
    {
        let world = stepper.client_world_mut(0);
        reset_confirmed_tick_state(world);
        insert_confirmed(
            world,
            predicted,
            last_diff_update_tick,
            Some(CompRepliconDiff(1)),
        );
        assert_eq!(
            world
                .get::<ConfirmedHistory<CompRepliconDiff>>(predicted)
                .unwrap()
                .len(),
            1,
            "the setup should contain only the explicit diff update"
        );
        world
            .entity_mut(predicted)
            .insert(ConfirmHistory::new(completed_replicon_tick));
        record_completed_mutate_tick(world, completed_replicon_tick, completed_tick);
    }

    stepper.client_app_mut(0).update();

    let world = stepper.client_world(0);
    assert_eq!(
        world
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(completed_tick),
        "C must not be capped at the diff component's last explicit update"
    );
    assert_eq!(
        world
            .get::<ConfirmedHistory<CompRepliconDiff>>(predicted)
            .and_then(|history| history.get_state_at(completed_tick)),
        Some(&HistoryState::Updated(CompRepliconDiff(1))),
        "the confirmed tick should carry the last materialized diff value forward to C"
    );
    let history = world
        .get::<ConfirmedHistory<CompRepliconDiff>>(predicted)
        .unwrap();
    assert_eq!(history.len(), 2, "C should add one unchanged anchor");
    assert_eq!(
        history.get_nth_tick(1),
        Some(completed_tick),
        "the unchanged anchor should be stored exactly at C"
    );
}

/// With multiple predicted diff entities, C is the latest globally completed confirmed tick
/// strictly before the earliest unresolved P. Resolving pending ranges advances C through completed
/// ticks; ticks that were never completed must never become rollback targets.
#[test]
fn the_diff_confirmed_tick_follows_the_earliest_pending_diff_of_all_entities() {
    let (mut stepper, predicted_a) = setup();
    stepper
        .client_world_mut(0)
        .entity_mut(predicted_a)
        .insert(CompRepliconDiff(1));
    let predicted_b = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompRepliconDiff(1)))
        .id();
    stepper.frame_step(6);

    let candidate_tick = stepper.client_tick(0) - 1;
    // A is pending exactly at C0. This exercises the strict boundary: C0 itself is unusable even
    // though ServerMutateTicks reports it as globally completed.
    let pending_a_tick = candidate_tick;
    let middle_completed_tick = candidate_tick - 2;
    let pending_b_tick = candidate_tick - 3;
    let oldest_completed_tick = candidate_tick - 4;
    let oldest_replicon_tick = RepliconTick::new(712);
    let middle_replicon_tick = RepliconTick::new(713);
    let candidate_replicon_tick = RepliconTick::new(714);
    {
        let world = stepper.client_world_mut(0);
        reset_confirmed_tick_state(world);
        for predicted in [predicted_a, predicted_b] {
            insert_confirmed(
                world,
                predicted,
                oldest_completed_tick,
                Some(CompRepliconDiff(1)),
            );
            world
                .entity_mut(predicted)
                .insert(ConfirmHistory::new(candidate_replicon_tick));
        }

        let mut receiver_a = HistoryDiffReceiver::<CompRepliconDiff>::default();
        receiver_a.bridge_record_cursor(oldest_completed_tick, Some(DiffIndex::new(0)));
        receiver_a
            .bridge_queue_diff(pending_a_tick, DiffIndex::new(2), vec![2])
            .unwrap();
        world
            .resource_mut::<ReplicationStorage>()
            .insert(predicted_a, receiver_a);

        let mut receiver_b = HistoryDiffReceiver::<CompRepliconDiff>::default();
        receiver_b.bridge_record_cursor(oldest_completed_tick, Some(DiffIndex::new(0)));
        receiver_b
            .bridge_queue_diff(pending_b_tick, DiffIndex::new(2), vec![2])
            .unwrap();
        world
            .resource_mut::<ReplicationStorage>()
            .insert(predicted_b, receiver_b);

        // B's pending tick is not globally completed. A's pending tick is the completed C0 itself.
        // In both cases, only these three explicitly completed ticks are eligible for C.
        record_completed_mutate_tick(world, oldest_replicon_tick, oldest_completed_tick);
        record_completed_mutate_tick(world, middle_replicon_tick, middle_completed_tick);
        record_completed_mutate_tick(world, candidate_replicon_tick, candidate_tick);
    }

    stepper.client_app_mut(0).update();
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(oldest_completed_tick),
        "B's earlier pending tick should bound C to the latest completed tick before it"
    );
    for predicted in [predicted_a, predicted_b] {
        assert!(
            stepper
                .client_world(0)
                .get::<ConfirmedHistory<CompRepliconDiff>>(predicted)
                .unwrap()
                .get_state_at(candidate_tick)
                .is_none(),
            "C0 must not receive an unchanged anchor while an earlier diff is pending"
        );
    }

    // Materializing B's pending range leaves A pending exactly at C0. C can advance to the
    // completed middle tick, but the strict bound must still exclude C0 itself.
    {
        let world = stepper.client_world_mut(0);
        insert_confirmed(
            world,
            predicted_b,
            pending_b_tick,
            Some(CompRepliconDiff(1)),
        );
        world
            .resource_mut::<ReplicationStorage>()
            .get_mut::<HistoryDiffReceiver<CompRepliconDiff>>(predicted_b)
            .unwrap()
            .bridge_record_cursor(pending_b_tick, Some(DiffIndex::new(2)));
    }
    stepper.client_app_mut(0).update();
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(middle_completed_tick)
    );

    // Once A also materializes, there is no pending diff at or before C0. The full confirmed tick
    // scan can use A's exact value at C0 and add a proven SameAsPrecedent anchor for unchanged B.
    {
        let world = stepper.client_world_mut(0);
        insert_confirmed(
            world,
            predicted_a,
            pending_a_tick,
            Some(CompRepliconDiff(1)),
        );
        world
            .resource_mut::<ReplicationStorage>()
            .get_mut::<HistoryDiffReceiver<CompRepliconDiff>>(predicted_a)
            .unwrap()
            .bridge_record_cursor(pending_a_tick, Some(DiffIndex::new(2)));
    }
    stepper.client_app_mut(0).update();
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(candidate_tick)
    );
    for predicted in [predicted_a, predicted_b] {
        assert_eq!(
            stepper
                .client_world(0)
                .get::<ConfirmedHistory<CompRepliconDiff>>(predicted)
                .and_then(|history| history.get_state_at(candidate_tick)),
            Some(&HistoryState::Updated(CompRepliconDiff(1))),
            "the final safe C should use the known authoritative value"
        );
    }

    // A pending diff newer than C0 does not affect the authoritative state at C0.
    {
        let world = stepper.client_world_mut(0);
        world
            .resource_mut::<ReplicationStorage>()
            .get_mut::<HistoryDiffReceiver<CompRepliconDiff>>(predicted_b)
            .unwrap()
            .bridge_queue_diff(candidate_tick + 1, DiffIndex::new(4), vec![4])
            .unwrap();
        world.insert_resource(RollbackCheckState::default());
    }
    stepper.client_app_mut(0).update();
    assert_eq!(
        stepper
            .client_world(0)
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(candidate_tick),
        "a future pending diff must not constrain the current confirmed tick"
    );
}

fn increment_authoritative(mut query: Query<'_, '_, &mut CompFull, With<Replicate>>) {
    for mut component in &mut query {
        component.0 += 1.0;
    }
}

/// A server and a client that step a value alike mispredict nothing once the first correction
/// is in, so the policy that checks rolls back no more, while the policy that rolls back on
/// each new state does once for each frame that brings the tick's mutation, every frame here.
#[test]
fn each_new_state_rolls_back_under_the_always_policy_and_none_matches_under_the_check() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    stepper
        .server_app_mut()
        .add_systems(FixedUpdate, increment_authoritative);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);
    stepper.server_world_mut().spawn((
        CompFull(1.0),
        Replicate::to_clients(NetworkTarget::All),
        PredictionTarget::to_clients(NetworkTarget::All),
    ));
    stepper.frame_step(PROPAGATION_FRAMES + 10);
    let rollbacks = |stepper: &Stepper<PredictionStack>| {
        stepper
            .client_world(0)
            .resource::<PredictionVitals>()
            .rollbacks()
    };
    let settled = rollbacks(&stepper);

    stepper.frame_step(10);
    assert_eq!(rollbacks(&stepper), settled);

    stepper
        .client_world_mut(0)
        .resource_mut::<PredictionSetup>()
        .rollback_setup
        .mode = RollbackMode::Always;
    stepper.frame_step(10);
    assert_eq!(rollbacks(&stepper), settled + 10);
}

/// The server's value goes 1 → 2 → 1 over two sends, which the client, stalled, takes in one
/// frame, and Replicon applies the newer first: the second 1 is kept as the server sent it, so
/// the check finds the client's unchanged prediction of 1 right at the newest tick and rolls
/// back no more than before, where an anchor at that tick would take the late 2 and roll back.
#[test]
fn a_value_sent_again_after_another_in_one_frame_is_confirmed_as_sent() {
    let setup = StepperSetup::single();
    let interval = setup.frame_interval;
    let mut stepper = Stepper::new(PredictionStack::default(), setup);
    let server = stepper
        .server_world_mut()
        .spawn((
            CompFull(1.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES + 10);
    let rollbacks = |stepper: &Stepper<PredictionStack>| {
        stepper
            .client_world(0)
            .resource::<PredictionVitals>()
            .rollbacks()
    };
    let settled = rollbacks(&stepper);
    stepper.stall(AppId::Client(0), interval * 3);
    for value in [2.0, 1.0] {
        stepper.server_fixed_update(move |world| {
            world.get_mut::<CompFull>(server).unwrap().0 = value;
        });
        stepper.frame_step(1);
    }
    stepper.frame_step(PROPAGATION_FRAMES + 10);
    assert_eq!(rollbacks(&stepper), settled);
}

/// A paused server runs no fixed step, so its two sends of one tick map to one `NetTick`: a value
/// changed between them, 1 → 2 → 3, reaches a client that takes both in one frame, where
/// Replicon applies the newer first, as the second, the newest the server holds.
#[test]
fn the_second_of_two_sends_of_a_paused_tick_is_the_confirmed_value() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    let server = stepper
        .server_world_mut()
        .spawn((
            CompFull(1.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES + 10);
    stepper
        .server_world_mut()
        .resource_mut::<Time<Virtual>>()
        .pause();
    stepper.frame(AppId::Server);
    for value in [2.0, 3.0] {
        stepper
            .server_world_mut()
            .get_mut::<CompFull>(server)
            .unwrap()
            .0 = value;
        stepper.frame(AppId::Server);
    }
    stepper.frame(AppId::Client(0));
    let world = stepper.client_world_mut(0);
    let mut predicted = world.query_filtered::<&ConfirmedHistory<CompFull>, With<Predicted>>();
    let history = predicted.single(world).unwrap();
    let newest = history.newest_present().unwrap();
    let count = history.len();
    let previous = history
        .get_nth_present(count - 2)
        .map(|value| value.value.0);
    assert_eq!((previous, newest.value.0), (Some(1.0), 3.0));
}

/// When the globally latest completed confirmed tick S is in the local future, rollback checking
/// must select the newest completed confirmed tick C at or before the local tick T.
#[test]
fn the_check_takes_the_latest_confirmed_tick_at_or_before_the_local_tick() {
    let (mut stepper, predicted) = setup();
    stepper.frame_step(3);
    stepper.client_app_mut(0).update();

    let local_tick = stepper.client_tick(0);
    let completed_tick = local_tick - 1;
    let future_tick = local_tick + 1;
    let completed_replicon_tick = RepliconTick::new(921);
    let future_replicon_tick = RepliconTick::new(922);
    {
        let world = stepper.client_world_mut(0);
        reset_confirmed_tick_state(world);
        insert_confirmed(world, predicted, completed_tick, Some(CompFull(42.0)));
        world
            .entity_mut(predicted)
            .insert(ConfirmHistory::new(completed_replicon_tick));
        record_completed_mutate_tick(world, completed_replicon_tick, completed_tick);
        record_completed_mutate_tick(world, future_replicon_tick, future_tick);
    }
    observe_rollback_start(stepper.client_app_mut(0));

    stepper.client_app_mut(0).update();

    assert_eq!(stepper.client_tick(0), local_tick);
    let world = stepper.client_world(0);
    assert_eq!(
        world.resource::<ConfirmedTickMap>().last_confirmed_tick(),
        Some(future_tick),
        "S should remain the globally latest confirmed tick"
    );
    assert_eq!(
        world
            .resource::<RollbackCheckState>()
            .last_processed_confirmed_tick(),
        Some(completed_tick),
        "C should be the latest confirmed tick at or before T"
    );
    assert_eq!(
        world.resource::<ObservedRollbackStart>().0,
        Some(completed_tick),
        "the mismatch should roll back from C, not future S"
    );
}

/// An update for the client's current tick is locally checkable because that fixed tick has
/// already completed and `FixedPostUpdate` has recorded its prediction history.
#[test]
fn a_confirmation_of_the_current_tick_starts_a_rollback() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            CompFull(1.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();

    // Replicate the predicted entity and run real fixed ticks on the client so its history is
    // populated through the normal FixedPostUpdate system.
    stepper.frame_step(PROPAGATION_FRAMES);
    let predicted_entity = stepper
        .client_copy(0, server_entity)
        .expect("entity was not replicated to the client");
    let current_tick = stepper.client_tick(0);
    assert!(
        stepper
            .client_world(0)
            .get::<PredictionHistory<CompFull>>(predicted_entity)
            .and_then(|history| history.get_state_at_or_before(current_tick))
            .is_some(),
        "the current tick should have prediction history after its fixed schedule completed"
    );
    assert!(
        stepper.server_tick() < current_tick,
        "the synced client should be predicting ahead of the server"
    );

    observe_rollback_start(stepper.client_app_mut(0));
    stepper
        .client_world_mut(0)
        .resource_mut::<Time<Virtual>>()
        .pause();

    // Keep the client parked at its genuinely completed tick while the server catches up. On the
    // final server fixed tick, mutate the authoritative value and send it with exactly the client's
    // current tick. The client receives it in PreUpdate before running any further fixed ticks.
    while stepper.server_tick() + 1 < current_tick {
        stepper.advance_time(stepper.frame_interval());
        stepper.server_app_mut().update();
        // Receive each completed Replicon confirmed tick while the paused client remains at T.
        stepper.client_app_mut(0).update();
        assert_eq!(stepper.client_tick(0), current_tick);
    }
    assert_eq!(stepper.server_tick() + 1, current_tick);
    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .insert(CompFull(42.0));
    stepper.advance_time(stepper.frame_interval());
    stepper.server_app_mut().update();
    assert_eq!(stepper.server_tick(), current_tick);

    // Virtual time is paused, so this direct update receives the confirmation and performs the
    // rollback in PreUpdate without running another client fixed tick or changing current_tick.
    stepper.client_app_mut(0).update();
    assert_eq!(stepper.client_tick(0), current_tick);
    let world = stepper.client_world(0);
    assert_eq!(
        world.resource::<ConfirmedTickMap>().last_confirmed_tick(),
        Some(current_tick),
        "the server-complete frontier should reach the confirmation tick during Receive"
    );
    assert_eq!(
        world
            .get::<ConfirmedHistory<CompFull>>(predicted_entity)
            .and_then(ConfirmedHistory::newest_present),
        Some(Ticked::new(current_tick, &CompFull(42.0))),
        "the authoritative update should be received at the client's current tick"
    );
    assert!(
        world
            .get::<PredictionHistory<CompFull>>(predicted_entity)
            .and_then(|history| history.get_state_at_or_before(current_tick))
            .is_some(),
        "prediction history should already resolve the current tick when the update arrives"
    );
    assert_eq!(
        world.resource::<ObservedRollbackStart>().0,
        Some(current_tick),
        "a mismatch at the current completed tick should trigger rollback in the receiving update"
    );
    assert_eq!(
        world.get::<CompFull>(predicted_entity),
        Some(&CompFull(42.0)),
        "rollback should apply the current-tick authoritative value"
    );
}

/// A component inserted at a server tick ahead of the client seeds absence at the client's
/// current tick, then rolls back once that authoritative tick becomes locally checkable.
#[test]
fn a_future_diff_insert_starts_the_history_and_rolls_back_once_checkable() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();

    stepper.frame_step(PROPAGATION_FRAMES);
    let predicted_entity = stepper
        .client_copy(0, server_entity)
        .expect("entity was not replicated to the client");
    let current_tick = stepper.client_tick(0);
    let future_tick = current_tick + 3;

    observe_rollback_start(stepper.client_app_mut(0));
    stepper
        .client_world_mut(0)
        .resource_mut::<Time<Virtual>>()
        .pause();

    // Keep the client at its completed local tick while the server moves into its future. Let the
    // client receive each confirmed tick so Replicon's completed frontier advances normally.
    while stepper.server_tick() + 1 < future_tick {
        stepper.advance_time(stepper.frame_interval());
        stepper.server_app_mut().update();
        stepper.client_app_mut(0).update();
        assert_eq!(stepper.client_tick(0), current_tick);
    }
    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .insert(CompRepliconDiff(42));
    stepper.advance_time(stepper.frame_interval());
    stepper.server_app_mut().update();
    assert_eq!(stepper.server_tick(), future_tick);
    stepper.client_app_mut(0).update();

    let world = stepper.client_world(0);
    assert_eq!(
        world
            .get::<PredictionHistory<CompRepliconDiff>>(predicted_entity)
            .and_then(|history| history.get_state_at_or_before(current_tick)),
        Some(&HistoryState::Removed),
        "the future insert should seed absence at the client's current tick"
    );
    assert_eq!(
        world
            .get::<ConfirmedHistory<CompRepliconDiff>>(predicted_entity)
            .and_then(|history| history.get_state_at(future_tick)),
        Some(&HistoryState::Updated(CompRepliconDiff(42)))
    );
    assert_eq!(world.resource::<ObservedRollbackStart>().0, None);

    // Exercise the old ordering regression directly, then remove the probe so the remainder of
    // the test observes the real absent-component history produced by the client schedule.
    let later_prediction_tick = current_tick + 1;
    let mut history = stepper
        .client_world_mut(0)
        .get_mut::<PredictionHistory<CompRepliconDiff>>(predicted_entity)
        .unwrap();
    history.add(
        later_prediction_tick,
        Some(CompRepliconDiff(later_prediction_tick.get())),
    );
    assert_eq!(
        history.states().map(|entry| entry.tick).collect::<Vec<_>>(),
        [current_tick, later_prediction_tick],
        "later local predictions should remain chronologically ordered"
    );
    history.clear_after_tick(current_tick);
    assert_eq!(
        history.states().map(|entry| entry.tick).collect::<Vec<_>>(),
        [current_tick]
    );

    // Run genuine client fixed ticks until the future confirmation becomes the completed current
    // tick. The following no-time update performs the completed-confirmed tick scan before another
    // fixed tick.
    stepper
        .client_world_mut(0)
        .resource_mut::<Time<Virtual>>()
        .unpause();
    while stepper.client_tick(0) < future_tick {
        stepper.advance_time(stepper.frame_interval());
        stepper.client_app_mut(0).update();
    }

    let world = stepper.client_world(0);
    assert_eq!(world.resource::<ObservedRollbackStart>().0, None);
    let history = world
        .get::<PredictionHistory<CompRepliconDiff>>(predicted_entity)
        .expect("the predicted component should retain its absence history");
    assert_eq!(
        history.get_state_at_or_before(future_tick),
        Some(&HistoryState::Removed),
        "real client fixed ticks should record absence through the authoritative tick"
    );

    stepper
        .client_world_mut(0)
        .resource_mut::<Time<Virtual>>()
        .pause();
    stepper.client_app_mut(0).update();

    let world = stepper.client_world(0);
    assert_eq!(
        world.resource::<ObservedRollbackStart>().0,
        Some(future_tick)
    );
    assert_eq!(
        world.get::<CompRepliconDiff>(predicted_entity),
        Some(&CompRepliconDiff(42))
    );
}

/// When a completed mutate tick triggers rollback through an unchanged entity, later explicit
/// confirmed values on other entities must be preserved for replay.
#[test]
fn a_rollback_of_a_completed_mutate_tick_keeps_the_later_confirmed_values() {
    let (mut stepper, predicted_a) = setup();
    let predicted_b = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompFull(10.0)))
        .id();
    let predicted_c = stepper
        .client_world_mut(0)
        .spawn((Predicted, CompFull(20.0)))
        .id();

    // Initialize prediction history for the second entity.
    stepper.frame_step(1);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_component);
    observe_rollback_start(stepper.client_app_mut(0));

    stepper.frame_step(4);
    let current_tick = stepper.client_tick(0);
    // The server completes the next tick during the next frame, which the rollback check then
    // takes as its newest completed confirmed tick.
    let rollback_tick = last_received_tick(&stepper) + 1;
    let previous_confirmed_tick = rollback_tick - 1;
    let later_confirmed_tick = current_tick - 1;
    assert!(rollback_tick < later_confirmed_tick);

    let previous_replicon_tick = RepliconTick::new(previous_confirmed_tick.get());
    let later_replicon_tick = RepliconTick::new(later_confirmed_tick.get());
    let same_replicon_tick = RepliconTick::new(rollback_tick.get());

    let world = stepper.client_world_mut(0);
    {
        let mut confirmed_ticks = world.resource_mut::<ConfirmedTickMap>();
        confirmed_ticks.bridge_record(same_replicon_tick, rollback_tick);
        confirmed_ticks.bridge_record(previous_replicon_tick, previous_confirmed_tick);
        confirmed_ticks.bridge_record(later_replicon_tick, later_confirmed_tick);
    }

    insert_confirmed(
        world,
        predicted_a,
        previous_confirmed_tick,
        Some(CompFull(100.0)),
    );
    world
        .entity_mut(predicted_a)
        .insert(ConfirmHistory::new(previous_replicon_tick));

    insert_confirmed(
        world,
        predicted_b,
        later_confirmed_tick,
        Some(CompFull(200.0)),
    );
    world
        .entity_mut(predicted_b)
        .insert(ConfirmHistory::new(later_replicon_tick));

    insert_confirmed(world, predicted_c, rollback_tick, Some(CompFull(300.0)));
    world
        .entity_mut(predicted_c)
        .insert(ConfirmHistory::new(same_replicon_tick));

    stepper.frame_step(1);

    assert_eq!(
        stepper
            .client_world(0)
            .resource::<ObservedRollbackStart>()
            .0,
        Some(rollback_tick),
        "Unchanged entity mismatch should roll back from the completed mutate tick"
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_a)
            .unwrap()
            .0,
        100.0 + replayed_ticks(current_tick, rollback_tick),
        "Unchanged entity should replay from the completed mutate tick"
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_b)
            .unwrap()
            .0,
        // The confirmed 200 is a tick's end state; the two ticks after it add 1 each.
        202.0,
        "Later confirmed value on another entity should be preserved across rollback"
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_c)
            .unwrap()
            .0,
        300.0 + replayed_ticks(current_tick, rollback_tick),
        "Entity already confirmed at the completed mutate tick should replay from that confirmed value"
    );
}

/// A `ConfirmHistory` whose tick maps to no confirmed tick asks for no rollback, as an evicted
/// one does: on a replicated helper entity, which has no prediction history, and on a predicted
/// one.
#[test]
fn a_confirm_history_tick_with_no_mapping_asks_for_no_rollback() {
    for on_helper in [true, false] {
        let (mut stepper, predicted) = setup();
        stepper.frame_step(5);

        let server_confirmed_tick = stepper.client_tick(0) - 1;
        let current_replicon_tick = RepliconTick::new(500);
        let stale = ConfirmHistory::new(RepliconTick::new(1));

        stepper
            .client_app_mut(0)
            .insert_resource(RollbackObserved::default());
        stepper.client_app_mut(0).add_systems(
            PreUpdate,
            record_rollback
                .after(RollbackSystems::Check)
                .before(RollbackSystems::Prepare),
        );

        let world = stepper.client_world_mut(0);
        if on_helper {
            world.spawn((Predicted, stale));
        } else {
            world.entity_mut(predicted).insert(stale);
        }
        record_completed_mutate_tick(world, current_replicon_tick, server_confirmed_tick);

        stepper.frame_step(1);

        assert!(
            !stepper.client_world(0).resource::<RollbackObserved>().0,
            "on a helper entity: {on_helper}"
        );
    }
}

/// If we have disable_rollback (LocallyPredicted):
/// 1) the entity alone doesn't trigger rollback
/// 2) if a rollback happens (from another entity), we reset to the predicted history value
#[test]
fn a_locally_predicted_entity_triggers_no_rollback_and_resets_to_its_history() {
    let (mut stepper, predicted_b) = setup();

    // add a LocallyPredicted entity (disable state rollback for it)
    let predicted_a = stepper
        .client_world_mut(0)
        .spawn((
            Predicted,
            LocallyPredicted::Protected { ticks: 0 },
            CompFull(1.0),
        ))
        .id();

    // value gets synced and added to PredictionHistory
    stepper.frame_step(1);

    // 2. If a rollback happens (triggered by predicted_b), LocallyPredicted entity
    //    gets reset to its historical value
    let tick = stepper.client_tick(0);

    // Set up history for predicted_a with a known confirmed value
    insert_confirmed(
        stepper.client_world_mut(0),
        predicted_a,
        tick,
        Some(CompFull(10.0)),
    );

    // Simulate confirmed update for predicted_b with a different value to trigger mismatch
    insert_confirmed(
        stepper.client_world_mut(0),
        predicted_b,
        tick,
        Some(CompFull(3.0)),
    );
    stepper
        .client_world_mut(0)
        .entity_mut(predicted_b)
        .get_mut::<CompFull>()
        .unwrap()
        .0 = 3.0;

    // step once to avoid a 0-tick rollback
    stepper.frame_step(1);

    request_forced_rollback_at_completed_tick(&mut stepper, tick);
    stepper.frame_step(1);

    // the LocallyPredicted entity was rolled back to the past PredictionHistory value
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_a)
            .unwrap()
            .0,
        10.0
    );
    assert_eq!(
        stepper
            .client_world(0)
            .get::<CompFull>(predicted_b)
            .unwrap()
            .0,
        3.0
    );
}

#[derive(Debug, PartialEq)]
struct TimeSnapshot {
    is_rollback: bool,
    delta: Duration,
    elapsed: Duration,
}

#[derive(Resource, Default, Debug)]
struct TimeTracker {
    snapshots: Vec<TimeSnapshot>,
}

// Record the time resource's values for each tick.
fn track_time(
    time: Res<'_, Time>,
    mut time_tracker: ResMut<'_, TimeTracker>,
    rollback: Option<Res<'_, Rollback>>,
) {
    time_tracker.snapshots.push(TimeSnapshot {
        is_rollback: rollback.is_some(),
        delta: time.delta(),
        elapsed: time.elapsed(),
    });
}

/// Test that:
/// - the `Time` resource's elapsed is rollbacked to the first tick of the rollback
/// - the `Time` resource's elapsed time is advanced correctly during the rollback
/// - the `Time` resource's delta during a rollback is the `Time<Fixed>`'s delta
#[test]
fn rollback_rewinds_and_advances_the_time_resource() {
    let (mut stepper, predicted) = setup();
    // Build up enough prediction history so rollback tick is within range
    stepper.frame_step(PROPAGATION_FRAMES);

    // Add time tracking AFTER building history to only capture the rollback frame
    stepper
        .client_app_mut(0)
        .insert_resource(TimeTracker::default());
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, track_time);
    let time_before_next_tick = *stepper.client_world(0).resource::<Time<Fixed>>();

    // Trigger 2 rollback ticks
    let tick = stepper.client_tick(0);
    request_forced_rollback_at_completed_tick(&mut stepper, tick - 2);
    stepper.frame_step(1);

    // Check that the component got synced.
    assert_eq!(
        stepper.client_world(0).get::<CompFull>(predicted).unwrap(),
        &CompFull(1.0)
    );

    // Verify that the 2 rollback ticks and regular tick occurred with the
    // correct delta times and elapsed times.
    let tick_rate = stepper.tick_rate().period();
    let time_tracker = stepper.client_world(0).resource::<TimeTracker>();
    assert_eq!(
        time_tracker.snapshots,
        vec![
            TimeSnapshot {
                is_rollback: true,
                delta: tick_rate,
                elapsed: time_before_next_tick.elapsed() - tick_rate
            },
            TimeSnapshot {
                is_rollback: true,
                delta: tick_rate,
                elapsed: time_before_next_tick.elapsed()
            },
            TimeSnapshot {
                is_rollback: false,
                delta: tick_rate,
                elapsed: time_before_next_tick.elapsed() + tick_rate
            }
        ]
    );
}

/// A protected entity is kept out of the rollbacks to before the tick its protection ends at,
/// its spawn tick and the ticks it asks for, and joins those from there on.
#[test]
fn a_protected_entity_joins_rollback_after_its_protection() {
    let (mut stepper, _) = setup();

    // add predicted/confirmed entities
    let tick = stepper.client_tick(0);
    let predicted_a = stepper
        .client_world_mut(0)
        .spawn((
            Predicted,
            LocallyPredicted::Protected { ticks: 2 },
            CompFull(1.0),
        ))
        .id();

    // A rollback to before tick + 2 keeps the entity out.
    trigger_state_rollback(stepper.client_world_mut(0), tick);
    stepper.frame_step(1);
    assert!(
        stepper
            .client_world(0)
            .get::<DisableRollback>(predicted_a)
            .is_some()
    );

    // A rollback to tick + 2, the spawn tick and the 2 of the protection, enables rollbacks of
    // the entity again. The first frame ran tick + 1, and the next runs tick + 2, which a
    // rollback can then restore.
    stepper.frame_step(1);
    assert_eq!(stepper.client_tick(0), tick + 2);
    trigger_state_rollback(stepper.client_world_mut(0), tick + 2);
    stepper.frame_step(1);
    assert!(
        stepper
            .client_world(0)
            .get::<DisableRollback>(predicted_a)
            .is_none()
    );
}

#[derive(Debug, Default, Clone)]
struct TestClock;

/// A clock another crate advances in `FixedMain`, as a physics engine's own.
fn advance_test_clock(time: Res<'_, Time>, mut clock: ResMut<'_, Time<TestClock>>) {
    clock.advance_by(time.delta());
}

/// A foreign clock on the prediction stack, registered for local rollback or not.
#[derive(Debug, Clone, Copy)]
struct ForeignClock {
    registered: bool,
}

impl StackLayer for ForeignClock {
    fn shared(&self, _: &mut App, _: TickRate) {}

    fn client(&self, _: &mut App, _: usize) {}

    fn server(&self, _: &mut App) {}

    fn protocol(&self, app: &mut App) {
        app.insert_resource(Time::<TestClock>::default());
        if self.registered {
            app.register_component::<Time<TestClock>>().local_rollback();
        }
        app.add_systems(FixedUpdate, advance_test_clock);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

/// A rollback rewinds a foreign clock only through its `local_rollback` registration. A frame
/// that rolls back 3 ticks and then simulates one more advances a registered clock by one tick,
/// T, and an unregistered one by the 3 replayed ticks too, 4 T.
#[test]
fn a_foreign_clock_rolls_back_through_its_local_rollback() {
    for (registered, ticks) in [(true, 1), (false, 4)] {
        let stack = (PredictionStack::default(), ForeignClock { registered });
        let mut stepper = Stepper::new(stack, StepperSetup::single());
        stepper.frame_step(10);
        let elapsed = |stepper: &Stepper<(PredictionStack, ForeignClock)>| {
            stepper
                .client_world(0)
                .resource::<Time<TestClock>>()
                .elapsed()
        };
        let before = elapsed(&stepper);
        let tick = stepper.client_tick(0);
        trigger_state_rollback(stepper.client_world_mut(0), tick - 3);
        stepper.frame_step(1);

        assert_eq!(
            elapsed(&stepper) - before,
            ticks * stepper.tick_rate().period(),
            "registered: {registered}"
        );
    }
}
