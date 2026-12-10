use bevy::prelude::{Entity, FixedUpdate, Query};
use campfire_net_connection::NetworkTarget;
use campfire_net_interpolation::internals::CompFull;
use campfire_net_replication::InterpolationTarget;
use campfire_net_replication::Replicate;
use campfire_net_stack::internals::FullStack;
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

fn value(stepper: &Stepper<FullStack>, client_entity: Entity) -> f32 {
    stepper
        .client_world(0)
        .get::<CompFull>(client_entity)
        .unwrap()
        .0
}

/// Frames for the client's interpolation to hold two of the server's values, between which it
/// shows the component from then on.
const SETTLE: usize = 16;

/// Each tick the server changes one component a client interpolates, by one, and each frame the
/// client shows it one further on, between the two values its history holds: the interpolation
/// allocates nothing over a replicated update's.
#[test]
fn an_interpolated_update_each_tick_stays_in_its_budget() {
    let mut stepper = Stepper::new(FullStack, StepperSetup::single());
    stepper.server_app_mut().add_systems(FixedUpdate, increment);
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            CompFull(0.0),
            Replicate::to_clients(NetworkTarget::All),
            InterpolationTarget::to_clients(NetworkTarget::All),
        ))
        .id();
    let client_entity = fixtures::replicate_to(&mut stepper, 0, server_entity);
    stepper.frame_step(SETTLE);
    AUDIT.budget(&CHANGED).run(|| {
        let shown = value(&stepper, client_entity);
        stepper.frame_step(1);
        assert_eq!(value(&stepper, client_entity), shown + 1.0);
    });
}
