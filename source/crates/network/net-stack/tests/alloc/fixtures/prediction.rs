use bevy::prelude::{App, Entity, FixedUpdate, Query, With};
use campfire_net_connection::NetworkTarget;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_prediction::{PredictionHistory, PredictionVitals};
use campfire_net_replication::Predicted;
use campfire_net_replication::PredictionTarget;
use campfire_net_replication::Replicate;
use campfire_net_stack::internals::FullStack;
use campfire_net_stepper::ClientKind;
use campfire_net_stepper::StepOrder;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use crate::fixtures;
use crate::fixtures::AUDIT;
use crate::fixtures::CHANGED;

fn increment(mut components: Query<'_, '_, &mut CompFull>) {
    for mut component in &mut components {
        component.0 += 1.0;
    }
}

fn increment_predicted(mut components: Query<'_, '_, &mut CompFull, With<Predicted>>) {
    for mut component in &mut components {
        component.0 += 1.0;
    }
}

fn value(app: &App, entity: Entity) -> f32 {
    app.world().get::<CompFull>(entity).unwrap().0
}

/// Frames for the client's prediction to move from the first replicated value to its place ahead
/// of the server.
const SETTLE: usize = 16;

/// Each tick the server and the predicting client both change one predicted component, and the
/// client records it in the prediction history. bevy_replicon grows its mutation message for the
/// change (1).
#[test]
fn a_predicted_update_each_tick_stays_in_its_budget() {
    audit_prediction(ClientKind::Plain);
}

/// The same in a sealed packet session of the UDP protocol.
#[test]
fn a_sealed_predicted_update_each_tick_stays_in_its_budget() {
    audit_prediction(ClientKind::Udp);
}

/// The ticks between two faults of the misprediction audit, longer than the client's lead and
/// its link's round trip, so each fault is confirmed and rolled back before the next.
const FAULT_TICKS: usize = 16;

/// Every `FAULT_TICKS` frames the client's prediction is put one off, which the server's value
/// of that tick refutes: the client rolls back once for each fault, to the server's value, and
/// plays its ticks since again, in a frame that allocates nothing over a predicted update's.
#[test]
fn a_misprediction_every_sixteen_ticks_rolls_back_in_its_budget() {
    let mut stepper = Stepper::new(FullStack, StepperSetup::single());
    stepper.server_app_mut().add_systems(FixedUpdate, increment);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_predicted);
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            CompFull(0.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    let client_entity = fixtures::replicate_to(&mut stepper, 0, server_entity);
    stepper.step(SETTLE, stepper.frame_interval(), StepOrder::ServerFirst);
    let rollbacks = |stepper: &Stepper<FullStack>| {
        let counts = stepper.client_world(0).resource::<PredictionVitals>();
        counts.rollbacks()
    };
    let before = rollbacks(&stepper);
    let ahead = lead(&stepper, server_entity, client_entity);
    let mut frame = 0;
    AUDIT.budget(&CHANGED).run(|| {
        if frame % FAULT_TICKS == 0 {
            let world = stepper.client_world_mut(0);
            world.get_mut::<CompFull>(client_entity).unwrap().0 += 1.0;
        }
        frame += 1;
        stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
    });
    // The audit's 128 frames of warmup and 256 measured hold 384 / 16 = 24 faults, the last 16
    // frames before the end, so each was rolled back, and the client is as far ahead of the
    // server as before the first.
    assert_eq!(rollbacks(&stepper) - before, 24);
    assert_eq!(lead(&stepper, server_entity, client_entity), ahead);
}

/// How far the client's predicted value is ahead of the server's.
fn lead(stepper: &Stepper<FullStack>, server_entity: Entity, client_entity: Entity) -> f32 {
    value(stepper.client_app(0), client_entity) - value(stepper.server_app(), server_entity)
}

#[track_caller]
fn audit_prediction(kind: ClientKind) {
    let mut stepper = Stepper::new(FullStack, StepperSetup::with_clients(kind, 1));
    stepper.server_app_mut().add_systems(FixedUpdate, increment);
    stepper
        .client_app_mut(0)
        .add_systems(FixedUpdate, increment_predicted);
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            CompFull(0.0),
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    let client_entity = fixtures::replicate_to(&mut stepper, 0, server_entity);
    stepper.step(SETTLE, stepper.frame_interval(), StepOrder::ServerFirst);
    AUDIT.budget(&CHANGED).run(|| {
        let server = value(stepper.server_app_mut(), server_entity);
        let client = value(stepper.client_app_mut(0), client_entity);
        stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
        assert_eq!(value(stepper.server_app_mut(), server_entity), server + 1.0);
        assert_eq!(
            value(stepper.client_app_mut(0), client_entity),
            client + 1.0
        );
    });
    let history = stepper
        .client_world(0)
        .get::<PredictionHistory<CompFull>>(client_entity)
        .unwrap();
    assert!(!history.is_empty(), "the client records predicted values");
}
