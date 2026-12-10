use bevy_app::App;
use bevy_ecs::world::World;
use bevy_state::app::StatesPlugin;
use campfire_math::TickRate;
use campfire_net_connection::Client;
use campfire_net_link::LinkOf;
use campfire_net_messages::internals::MessagesStack;
use campfire_net_stepper::StackLayer;

use crate::client_replication_plugins::ClientReplicationPlugins;
use crate::control_plugin::ControlPlugin;
use crate::fixtures::protocol::ReplicationProtocolPlugin;
use crate::interpolation_target_plugin::InterpolationTargetPlugin;
use crate::network_visibility_plugin::NetworkVisibilityPlugin;
use crate::replication_plugins::ReplicationPlugins;
use crate::replication_receiver::ReplicationReceiver;
use crate::replication_sender::ReplicationSender;
use crate::room_plugin::RoomPlugin;
use crate::server_replication_plugins::ServerReplicationPlugins;

/// The replication layer: a client's link receives what its server's sends, and the test
/// components.
#[derive(Debug, Clone, Copy, Default)]
pub struct ReplicationLayer;

/// The messages' stack with the replication layer.
pub type ReplicationStack = (MessagesStack, ReplicationLayer);

impl StackLayer for ReplicationLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins((StatesPlugin, ReplicationPlugins));
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(ClientReplicationPlugins);
        app.register_required_components::<Client, ReplicationReceiver>();
    }

    fn server(&self, app: &mut App) {
        app.add_plugins((
            ServerReplicationPlugins,
            RoomPlugin,
            ControlPlugin,
            NetworkVisibilityPlugin,
            InterpolationTargetPlugin,
        ));
        app.register_required_components::<LinkOf, ReplicationSender>();
    }

    fn protocol(&self, app: &mut App) {
        app.add_plugins(ReplicationProtocolPlugin);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::protocol::CompA;
    use crate::replication_target::Replicate;
    use bevy_ecs::query::With;
    use bevy_replicon::prelude::Remote;
    use campfire_net_connection::NetworkTarget;
    use campfire_net_stepper::Stepper;
    use campfire_net_stepper::StepperSetup;

    /// A replicated entity reaches the client with its component.
    #[test]
    fn an_entity_replicates_to_the_client() {
        let mut stepper = Stepper::new(ReplicationStack::default(), StepperSetup::single());
        stepper
            .server_world_mut()
            .spawn((CompA(1.0), Replicate::to_clients(NetworkTarget::All)));
        stepper.frame_step(4);
        let world = stepper.client_world_mut(0);
        let replicated = world
            .query_filtered::<&CompA, With<Remote>>()
            .iter(world)
            .cloned()
            .collect::<Vec<_>>();
        assert_eq!(replicated, [CompA(1.0)]);
    }
}
