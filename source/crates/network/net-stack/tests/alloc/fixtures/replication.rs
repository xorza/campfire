use bevy::prelude::Entity;
use campfire_net_connection::NetworkTarget;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_replication::Replicate;
use campfire_net_stack::internals::FullStack;
use campfire_net_stepper::ClientKind;
use campfire_net_stepper::StepOrder;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use crate::fixtures;
use crate::fixtures::AUDIT;
use crate::fixtures::CHANGED;
use crate::fixtures::TWO_CHANGED;

/// Each frame changes one replicated component on the server, which reaches the client in the
/// same frame. bevy_replicon grows its mutation message for the change (1).
#[test]
fn a_replicated_update_each_frame_stays_in_its_budget() {
    audit_replication(ClientKind::Plain);
}

/// The same in a sealed packet session of the UDP protocol.
#[test]
fn a_sealed_replicated_update_each_frame_stays_in_its_budget() {
    audit_replication(ClientKind::Udp);
}

#[track_caller]
fn audit_replication(kind: ClientKind) {
    let mut stepper = Stepper::new(FullStack, StepperSetup::with_clients(kind, 1));
    let server_entity = stepper
        .server_world_mut()
        .spawn((CompFull(0.0), Replicate::to_clients(NetworkTarget::All)))
        .id();
    let client_entity = fixtures::replicate_to(&mut stepper, 0, server_entity);
    AUDIT.budget(&CHANGED).run(|| {
        let sent = change(&mut stepper, server_entity);
        stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
        let received = stepper.client_world(0).get::<CompFull>(client_entity);
        assert_eq!(received, Some(&CompFull(sent)));
    });
}

/// Changes the server's component of `entity`, and returns its new value.
fn change(stepper: &mut Stepper<FullStack>, entity: Entity) -> f32 {
    let world = stepper.server_world_mut();
    let mut component = world.get_mut::<CompFull>(entity).unwrap();
    component.0 += 1.0;
    component.0
}

/// Two clients take each frame's change, each in the frame it is made: each link allocates what
/// one does, and the server nothing more for the second.
#[test]
fn a_replicated_update_to_two_clients_stays_in_its_budget() {
    let mut stepper = Stepper::new(FullStack, StepperSetup::with_plain_clients(2));
    let server_entity = stepper
        .server_world_mut()
        .spawn((CompFull(0.0), Replicate::to_clients(NetworkTarget::All)))
        .id();
    let copies = [0, 1].map(|client| fixtures::replicate_to(&mut stepper, client, server_entity));
    AUDIT.budget(&TWO_CHANGED).run(|| {
        let sent = change(&mut stepper, server_entity);
        stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
        for (client, copy) in copies.into_iter().enumerate() {
            let received = stepper.client_world(client).get::<CompFull>(copy);
            assert_eq!(received, Some(&CompFull(sent)), "client {client}");
        }
    });
}
