use bevy_ecs::entity_disabling::Disabled;
use campfire_net_connection::NetworkTarget;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use super::*;
use crate::fixtures::replication_layer::ReplicationStack;
use crate::fixtures::steps::ClientCopies;
use crate::fixtures::steps::PROPAGATION_FRAMES;
use crate::replication_target::Replicate;
use crate::visibility_ext::VisibilityExt;

#[test]
fn a_link_without_a_replication_sender_receives_no_replication() {
    let mut stepper = Stepper::new(
        ReplicationStack::default(),
        StepperSetup::with_plain_clients(2),
    );

    // Drop the marker from the second client's link: it stays connected
    // (messages still flow) but must receive no replication.
    let sender_1 = stepper.client_of_entity(1);
    stepper
        .server_world_mut()
        .entity_mut(sender_1)
        .remove::<ReplicationSender>();

    let server_entity = stepper
        .server_world_mut()
        .spawn(Replicate::to_clients(NetworkTarget::All))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);

    assert!(
        stepper.client_copy(0, server_entity).is_some(),
        "entity is not present in sending client entity map"
    );
    assert!(
        stepper.client_copy(1, server_entity).is_none(),
        "entity is present in markerless client entity map"
    );

    // Re-adding the marker admits the link; pre-existing entities replicate.
    stepper
        .server_world_mut()
        .entity_mut(sender_1)
        .insert(ReplicationSender);
    stepper.frame_step(PROPAGATION_FRAMES);

    assert!(
        stepper.client_copy(1, server_entity).is_some(),
        "entity is not present in re-admitted client entity map"
    );
}

/// A link that loses its sender after replicating is detached: its client despawns what it held
/// and receives nothing spawned meanwhile. A new sender replicates every entity anew, and the
/// manual visibility set before the detach still hides its entity. An entity the server holds
/// disabled, as a rider, follows as an enabled one: one disabled at the detach, and one disabled
/// between the detach and the new sender.
#[test]
fn a_detached_link_respawns_its_entities_and_keeps_its_manual_visibility() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
    let link = stepper.client_of_entity(0);
    let mut spawn = |disabled: bool| {
        let mut entity = stepper
            .server_world_mut()
            .spawn(Replicate::to_clients(NetworkTarget::All));
        if disabled {
            entity.insert(Disabled);
        }
        entity.id()
    };
    let [shown, hidden, rides, boards] = [false, false, true, false].map(&mut spawn);
    stepper.server_world_mut().lose_visibility(hidden, link);
    stepper.frame_step(PROPAGATION_FRAMES);
    let held = |stepper: &Stepper<ReplicationStack>, entities: [Entity; 5]| {
        entities.map(|entity| stepper.client_copy(0, entity).is_some())
    };
    assert_eq!(
        [shown, hidden, rides, boards].map(|entity| stepper.client_copy(0, entity).is_some()),
        [true, false, true, true]
    );

    {
        let world = stepper.server_world_mut();
        world.entity_mut(link).remove::<ReplicationSender>();
    };
    stepper.frame_step(PROPAGATION_FRAMES);
    let late = stepper
        .server_world_mut()
        .spawn(Replicate::to_clients(NetworkTarget::All))
        .id();
    stepper
        .server_world_mut()
        .entity_mut(boards)
        .insert(Disabled);
    stepper.frame_step(PROPAGATION_FRAMES);
    let entities = [shown, hidden, rides, boards, late];
    assert_eq!(held(&stepper, entities), [false; 5]);

    {
        let world = stepper.server_world_mut();
        world.entity_mut(link).insert(ReplicationSender);
    };
    stepper.frame_step(PROPAGATION_FRAMES);
    assert_eq!(held(&stepper, entities), [true, false, true, true, true]);
}
