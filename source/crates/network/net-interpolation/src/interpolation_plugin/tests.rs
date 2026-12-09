use bevy_replicon::prelude::{Remote, RepliconTick};
use campfire_net_connection::NetworkTarget;
use campfire_net_core::NetTick;
use campfire_net_core::TickInstant;
use campfire_net_replication::internals::{ClientCopies, PROPAGATION_FRAMES};
use campfire_net_replication::{ConfirmedHistory, InterpolationTarget, Replicate, VisibilityExt};
use campfire_net_stepper::{StepOrder, Stepper, StepperSetup};

use super::*;
use crate::fixtures::interpolation_stack::InterpolationStack;
use crate::fixtures::protocol::CompCustomInterp;

fn setup_app(interpolation_tick: NetTick) -> App {
    let mut app = App::new();
    let mut timeline = InterpolationTimeline::default();
    timeline.set_now(TickInstant::from(interpolation_tick));
    app.insert_resource(timeline);
    app.add_systems(Update, InterpolationPlugin::despawn_interpolated_entities);
    app
}

/// An entity the server despawned at tick 10, in its message of confirmed tick 5, stays while
/// the interpolation timeline shows tick 9, and goes at tick 10 as a replicated despawn: its
/// `Remote` child stays and loses its `ChildOf`, and its local child goes with it. So does one
/// whose last message is the despawn's own, of tick 5; one that took a message of tick 6, as the
/// server showed it again, loses its delayed despawn at once and lives past tick 10.
#[test]
fn a_delayed_despawn_waits_for_the_interpolation_tick_unless_a_later_message_revokes_it() {
    let mut app = setup_app(NetTick(9));
    let despawn = DelayedDespawn::at(NetTick(10), RepliconTick::new(5));
    let confirmed = |tick| ConfirmHistory::new(RepliconTick::new(tick));
    let entity = app.world_mut().spawn(despawn).id();
    let remote_child = app.world_mut().spawn((Remote, ChildOf(entity))).id();
    let local_child = app.world_mut().spawn(ChildOf(entity)).id();
    let gone = app.world_mut().spawn((despawn, confirmed(5))).id();
    let shown = app.world_mut().spawn((despawn, confirmed(6))).id();

    app.update();
    assert!(app.world().get_entity(entity).is_ok());
    assert!(app.world().entity(gone).contains::<DelayedDespawn>());
    assert!(!app.world().entity(shown).contains::<DelayedDespawn>());

    app.world_mut()
        .resource_mut::<InterpolationTimeline>()
        .set_now(TickInstant::from(NetTick(10)));
    app.update();
    assert!(app.world().get_entity(entity).is_err());
    assert!(app.world().get_entity(local_child).is_err());
    let remote_child = app.world().entity(remote_child);
    assert!(!remote_child.contains::<ChildOf>());
    assert!(app.world().get_entity(gone).is_err());
    assert!(app.world().get_entity(shown).is_ok());
}

/// A hide and a show inside the interpolation delay: Replicon sends the hide as a despawn, which
/// waits for the interpolation timeline, and the show writes into the copy the client still
/// holds, which lives on as the server's entity and takes its later value.
#[test]
fn an_entity_hidden_and_shown_within_the_delay_lives_and_takes_its_later_values() {
    let mut stepper = Stepper::new(InterpolationStack, StepperSetup::single());
    let server_entity = stepper
        .server_world_mut()
        .spawn((
            Replicate::to_clients(NetworkTarget::All),
            InterpolationTarget::to_clients(NetworkTarget::All),
            CompCustomInterp(1.0),
        ))
        .id();
    stepper.frame_step(PROPAGATION_FRAMES);
    let client_entity = stepper.client_copy(0, server_entity).unwrap();
    let link = stepper.client_of_entity(0);

    stepper
        .server_world_mut()
        .lose_visibility(server_entity, link);
    stepper.step(1, stepper.frame_interval(), StepOrder::ServerFirst);
    let copy = stepper.client_world(0).entity(client_entity);
    assert!(copy.contains::<DelayedDespawn>());

    stepper
        .server_world_mut()
        .gain_visibility(server_entity, link);
    stepper
        .server_world_mut()
        .entity_mut(server_entity)
        .insert(CompCustomInterp(2.0));
    stepper.frame_step(PROPAGATION_FRAMES);
    assert_eq!(stepper.client_copy(0, server_entity), Some(client_entity));
    let copy = stepper.client_world(0).entity(client_entity);
    assert!(!copy.contains::<DelayedDespawn>());
    let history = copy.get::<ConfirmedHistory<CompCustomInterp>>().unwrap();
    assert_eq!(
        history.newest_present().map(|entry| entry.value),
        Some(&CompCustomInterp(2.0))
    );
}
