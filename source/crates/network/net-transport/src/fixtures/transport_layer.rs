use bevy_app::App;
use bevy_ecs::world::World;
use campfire_math::TickRate;
use campfire_net_connection::Client;
use campfire_net_link::LinkOf;
use campfire_net_stepper::{ConnectionLayer, StackLayer};

use crate::fixtures::protocol::TransportProtocolPlugin;
use crate::transport::Transport;
use crate::transport_plugin::TransportPlugin;

/// The transport layer: a transport on each link, and the test channels.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransportLayer;

/// The connection layer with the transport layer.
pub type TransportStack = (ConnectionLayer, TransportLayer);

impl StackLayer for TransportLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins(TransportPlugin);
    }

    fn client(&self, app: &mut App, _: usize) {
        app.register_required_components::<Client, Transport>();
    }

    fn server(&self, app: &mut App) {
        app.register_required_components::<LinkOf, Transport>();
    }

    fn protocol(&self, app: &mut App) {
        app.add_plugins(TransportProtocolPlugin);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}
