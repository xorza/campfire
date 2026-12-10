use bevy_app::App;
use bevy_ecs::world::World;
use campfire_math::TickRate;
use campfire_net_stepper::StackLayer;
use campfire_net_transport::internals::TransportStack;

use crate::fixtures::protocol::MessagesProtocolPlugin;
use crate::message_plugin::MessagePlugin;

/// The messages layer: messages and events on each link, and the test messages.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessagesLayer;

/// The transport's stack with the messages layer.
pub type MessagesStack = (TransportStack, MessagesLayer);

impl StackLayer for MessagesLayer {
    fn shared(&self, app: &mut App, _: TickRate) {
        app.add_plugins(MessagePlugin);
    }

    fn client(&self, _: &mut App, _: usize) {}

    fn server(&self, _: &mut App) {}

    fn protocol(&self, app: &mut App) {
        app.add_plugins(MessagesProtocolPlugin);
    }

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
