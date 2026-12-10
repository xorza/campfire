use bevy_app::App;
use bevy_ecs::world::World;
use bevy_time::TimePlugin;
use campfire_app_threads::OneThreadPlugins;
use campfire_math::TickRate;
use campfire_net_connection::{ClientPlugin, ConnectionPlugins, ServerPlugin};
use campfire_net_endpoint::{EndpointPlugin, PacketSessionLinkPlugin};
use campfire_net_link::{LinkPlugin, ServerLinkPlugin};
use campfire_net_packets::EmulatedWires;
use campfire_net_timeline::TimelinePlugins;

use crate::stack_layer::StackLayer;

/// The connection layer, the first of every stack: Bevy's time and the one-thread task pools,
/// which the stepper's clocks and its repeatable runs take, then clients and a server, connected
/// once linked.
#[derive(Debug, Clone, Copy, Default)]
pub struct ConnectionLayer;

impl StackLayer for ConnectionLayer {
    fn shared(&self, app: &mut App, tick_rate: TickRate) {
        app.add_plugins((
            OneThreadPlugins,
            TimePlugin,
            TimelinePlugins { tick_rate },
            LinkPlugin,
            PacketSessionLinkPlugin,
            EndpointPlugin::<EmulatedWires>::default(),
            ConnectionPlugins,
        ));
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(ClientPlugin);
    }

    fn server(&self, app: &mut App) {
        app.add_plugins((ServerLinkPlugin, ServerPlugin));
    }

    fn protocol(&self, _: &mut App) {}

    fn is_ready(&self, _: &World) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
