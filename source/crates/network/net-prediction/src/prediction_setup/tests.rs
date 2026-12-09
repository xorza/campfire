use bevy_app::App;
use bevy_ecs::system::RunSystemOnce;
use campfire_net_connection::NetworkTopology;
use campfire_net_sync::InputDelaySetup;

use super::*;

#[test]
fn the_rollback_depth_keeps_to_the_prediction_limit() {
    let mut policy = RollbackSetup::default();
    assert_eq!(policy.max_rollback_ticks, 20);

    let balanced = InputTimelineSetup::default().with_input_delay(InputDelaySetup::balanced());
    assert_eq!(policy.effective_max_rollback_ticks(&balanced), 7);

    policy.max_rollback_ticks = 5;
    assert_eq!(policy.effective_max_rollback_ticks(&balanced), 5);

    let three_predicted =
        InputTimelineSetup::default().with_input_delay(InputDelaySetup::new(0, 3, 3));
    assert_eq!(policy.effective_max_rollback_ticks(&three_predicted), 3);
}

#[test]
fn an_authoritative_topology_runs_no_prediction() {
    let mut app = App::new();
    app.init_resource::<NetworkingState>();
    app.insert_resource(PredictionSetup::default());
    let client = app.world_mut().spawn_empty().id();
    let server = app.world_mut().spawn_empty().id();

    app.world_mut().resource_mut::<NetworkingState>().topology = NetworkTopology::Client(client);
    assert!(
        app.world_mut()
            .run_system_once(PredictionSetup::should_run)
            .unwrap()
    );

    app.world_mut().resource_mut::<NetworkingState>().topology = NetworkTopology::Undefined;
    assert!(
        !app.world_mut()
            .run_system_once(PredictionSetup::should_run)
            .unwrap()
    );

    app.world_mut().resource_mut::<NetworkingState>().topology = NetworkTopology::Server(server);
    assert!(
        !app.world_mut()
            .run_system_once(PredictionSetup::should_run)
            .unwrap()
    );
}
