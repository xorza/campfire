use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use super::*;
use crate::fixtures::replication_layer::ReplicationStack;
use crate::fixtures::steps::ClientCopies;
use crate::fixtures::steps::PROPAGATION_FRAMES;
use crate::interpolated::Interpolated;
use crate::predicted::Predicted;
use crate::replication_target::Replicate;

/// A client that both targets name receives `Predicted` alone, and `Interpolated` in its place
/// once the server removes the prediction target. The spawn logs the overlap once for each
/// target it inserts, as each target's observer checks the other.
#[test]
fn a_client_in_both_targets_is_predicted_alone() {
    let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
    let source = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            PredictionTarget::to_clients(NetworkTarget::All),
            InterpolationTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    let overlap = TargetsOverlap {
        entity: source.to_bits(),
        link: stepper.client_of_entity(0).to_bits(),
    };
    assert_eq!(
        stepper.log_check().take::<TargetsOverlap>(),
        [overlap, overlap]
    );
    stepper.frame_step(PROPAGATION_FRAMES);
    let markers = |stepper: &Stepper<ReplicationStack>| {
        let copy = stepper
            .client_copy(0, source)
            .expect("the entity reaches the client");
        let copy = stepper.client_world(0).entity(copy);
        [
            copy.contains::<Predicted>(),
            copy.contains::<Interpolated>(),
        ]
    };
    assert_eq!(markers(&stepper), [true, false]);

    {
        let world = stepper.server_world_mut();
        world.entity_mut(source).remove::<PredictionTarget>();
    };
    stepper.frame_step(PROPAGATION_FRAMES);
    assert_eq!(markers(&stepper), [false, true]);

    // A prediction target written while the server holds the entity disabled, as a rider,
    // yields as one written on an enabled entity.
    {
        let world = stepper.server_world_mut();
        world
            .entity_mut(source)
            .insert((Disabled, PredictionTarget::to_clients(NetworkTarget::All)));
    };
    assert_eq!(stepper.log_check().take::<TargetsOverlap>(), [overlap]);
    stepper.frame_step(PROPAGATION_FRAMES);
    assert_eq!(markers(&stepper), [true, false]);
}
