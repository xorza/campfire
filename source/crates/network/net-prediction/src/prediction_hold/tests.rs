use core::time::Duration;

use campfire_net_connection::NetworkTarget;
use campfire_net_emulator::LinkModel;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_replication::{PredictionTarget, Replicate};
use campfire_net_stepper::{AppId, Stepper, StepperSetup};
use campfire_net_timeline::LocalTimeline;

use super::*;
use crate::fixtures::prediction_layer::PredictionStack;

/// How far the client's tick runs past the newest tick of its server's packets.
fn ahead(stepper: &Stepper<PredictionStack>) -> i32 {
    let world = stepper.client_world(0);
    let link = world.entity(stepper.client_entity(0));
    let newest: NetTick = link
        .get::<RemoteTimeline>()
        .unwrap()
        .last_received_tick()
        .unwrap();
    world.resource::<LocalTimeline>().tick() - newest
}

fn held(stepper: &Stepper<PredictionStack>) -> u64 {
    stepper
        .client_world(0)
        .resource::<PredictionVitals>()
        .held_frames()
}

/// A predicted entity whose value the server changes each frame, so each confirmed state
/// asks the client's check for a rollback to its tick.
fn changing(stepper: &mut Stepper<PredictionStack>) -> Entity {
    stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
            CompFull(0.0),
        ))
        .id()
}

fn step(stepper: &mut Stepper<PredictionStack>, entity: Entity, frames: usize) {
    for _ in 0..frames {
        stepper
            .server_world_mut()
            .get_mut::<CompFull>(entity)
            .unwrap()
            .0 += 1.0;
        stepper.frame_step(1);
    }
}

/// A server that stalls 600 ms, past the window of 20 ticks, sends nothing: the client holds
/// at 20 ticks past its newest packet, refusing no rollback as the server's states come
/// back, and runs on with them.
#[test]
fn a_client_holds_at_its_window_while_its_server_stalls() {
    let mut stepper = Stepper::new(PredictionStack::default(), StepperSetup::single());
    let entity = changing(&mut stepper);
    step(&mut stepper, entity, 60);
    assert_eq!(held(&stepper), 0);
    let window = stepper
        .client_world(0)
        .resource::<InputTimelineSetup>()
        .max_predicted_ticks();
    assert_eq!(window, 20);

    stepper.stall(AppId::Server, Duration::from_millis(600));
    let mut most = 0;
    for _ in 0..60 {
        step(&mut stepper, entity, 1);
        most = most.max(ahead(&stepper));
    }
    assert_eq!(most, i32::from(window));
    assert!(held(&stepper) > 0);
    let tick = stepper.client_world(0).resource::<LocalTimeline>().tick();
    step(&mut stepper, entity, 30);
    assert!(stepper.client_world(0).resource::<LocalTimeline>().tick() - tick > 20);
}

/// A one-way latency of 144 ms each way takes an input delay that keeps the client's
/// prediction, a heartbeat's ticks included, in the window: it holds no frame and refuses no
/// rollback.
#[test]
fn a_slow_link_takes_an_input_delay_and_holds_no_tick() {
    let mut setup = StepperSetup::single();
    let slow = LinkModel::perfect().with_latency(Duration::from_millis(144));
    setup.link.server_to_client = slow.clone();
    setup.link.client_to_server = slow;
    let mut stepper = Stepper::new(PredictionStack::default(), setup);
    let entity = changing(&mut stepper);
    step(&mut stepper, entity, 240);
    assert_eq!(held(&stepper), 0);
    assert!(ahead(&stepper) <= 20, "{}", ahead(&stepper));
}
