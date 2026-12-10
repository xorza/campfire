use bevy_ecs::component::Component;
use bevy_replicon::prelude::{AuthMethod, RepliconSharedPlugin};
use bevy_state::app::StatesPlugin;
use campfire_net_connection::NetworkTarget;
use campfire_net_stepper::Stepper;
use campfire_net_stepper::StepperSetup;

use super::*;
use crate::app_component_ext::AppComponentExt;
use crate::fixtures::protocol::{CompA, CompReplicateOnce, CompRepliconDiff};
use crate::fixtures::replication_layer::ReplicationStack;
use crate::fixtures::steps::ClientCopies;
use crate::fixtures::steps::PROPAGATION_FRAMES;
use crate::replication_target::Replicate;

#[derive(Debug, Component)]
struct LocalComponent;

fn replicon_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        StatesPlugin,
        RepliconSharedPlugin {
            auth_method: AuthMethod::None,
        },
    ));
    app
}

/// A registration with no replication method adds nothing to the protocol, so a client-only
/// component leaves the protocol hash both peers compare.
#[test]
fn registration_without_replication_leaves_the_protocol() {
    let mut app = App::new();
    app.register_component::<LocalComponent>();
    assert!(app.world().get_resource::<ComponentRegistry>().is_none());
}

/// The replication method records the type_id that the later layers read.
#[test]
fn replication_records_its_kind() {
    let mut app = replicon_app();
    app.register_component::<CompA>().replicate();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff();

    let registry = app.world().resource::<ComponentRegistry>();
    assert!(registry.is_registered::<CompA>());
    assert_eq!(
        registry.replication(&ComponentTypeId::of::<CompA>()),
        Some(ReplicationKind::Full)
    );
    assert_eq!(
        registry.replication(&ComponentTypeId::of::<CompRepliconDiff>()),
        Some(ReplicationKind::Diff)
    );

    app.register_component::<CompA>().already_replicated();
    app.register_component::<CompRepliconDiff>()
        .already_replicated_diff();
}

#[test]
#[should_panic(expected = "replicates both whole and as diffs")]
fn a_component_replicates_one_way() {
    let mut app = replicon_app();
    app.register_component::<CompRepliconDiff>().replicate();
    app.register_component::<CompRepliconDiff>()
        .replicate_diff();
}

#[test]
#[should_panic(expected = "has no earlier registration that replicates it this way")]
fn already_replicated_needs_an_earlier_replication() {
    let mut app = App::new();
    app.register_component::<CompA>().already_replicated();
}

#[test]
#[should_panic(expected = "has no earlier registration that replicates it this way")]
fn already_replicated_diff_needs_an_earlier_diff_replication() {
    let mut app = replicon_app();
    app.register_component::<CompRepliconDiff>().replicate();
    app.register_component::<CompRepliconDiff>()
        .already_replicated_diff();
}

#[test]
fn a_replicate_once_component_sends_only_its_insert() {
    {
        let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());

        let source_entity = stepper
            .server_world_mut()
            .spawn((
                Replicate::to_clients(NetworkTarget::All),
                CompReplicateOnce(1.0),
            ))
            .id();
        stepper.frame_step(PROPAGATION_FRAMES);

        let mirrored_entity = stepper
            .client_copy(0, source_entity)
            .unwrap_or_else(|| panic!("entity is not present in entity map"));
        let initial_comp = {
            let world = stepper.client_world_mut(0);
            world
                .entity(mirrored_entity)
                .get::<CompReplicateOnce>()
                .cloned()
        };
        assert_eq!(
            initial_comp,
            Some(CompReplicateOnce(1.0)),
            "initial replicate_once component should replicate"
        );

        {
            let world = stepper.server_world_mut();
            world
                .entity_mut(source_entity)
                .get_mut::<CompReplicateOnce>()
                .unwrap()
                .0 = 2.0;
        };
        stepper.frame_step(PROPAGATION_FRAMES);

        let updated_comp = {
            let world = stepper.client_world_mut(0);
            world
                .entity(mirrored_entity)
                .get::<CompReplicateOnce>()
                .cloned()
        };
        assert_eq!(
            updated_comp,
            Some(CompReplicateOnce(1.0)),
            "replicate_once component updates should not replicate"
        );

        {
            let world = stepper.server_world_mut();
            world
                .entity_mut(source_entity)
                .remove::<CompReplicateOnce>();
        };
        stepper.frame_step(PROPAGATION_FRAMES);

        let removed = {
            let world = stepper.client_world_mut(0);
            world
                .entity(mirrored_entity)
                .get::<CompReplicateOnce>()
                .is_none()
        };
        assert!(removed, "replicate_once component remove should replicate");
    }
}
