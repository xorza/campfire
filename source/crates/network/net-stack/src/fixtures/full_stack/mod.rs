use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimePlugin;
use bevy_app::PluginGroupBuilder;
use campfire_app_threads::OneThreadPlugins;
use campfire_math::TickRate;
use campfire_net_connection::Client;
use campfire_net_endpoint::EndpointPlugin;
use campfire_net_link::LinkOf;
use campfire_net_packets::EmulatedWires;
use campfire_net_prediction::PredictionSetup;
use campfire_net_prediction::internals::PredictionStack;
use campfire_net_replication::{
    ControlPlugin, InterpolationTargetPlugin, NetworkVisibilityPlugin, ReplicationReceiver,
    ReplicationSender, RoomPlugin,
};
use campfire_net_stepper::StackLayer;

use crate::client_plugins::ClientPlugins;
use crate::layers;
use crate::server_plugins::ServerPlugins;

/// Every layer as the stack's plugin groups list them, at production's pace, with every layer's
/// test protocol, linked over the emulated wires (11-net-stack/testing.md, The full stack's home
/// is `net-stack`).
#[derive(Debug, Clone, Copy, Default)]
pub struct FullStack;

impl StackLayer for FullStack {
    /// Bevy's base and the layers both sides run. The transforms go without the marks of
    /// changed trees: with `multi_threaded`, which the workspace's Bevy has, the mark spawns its
    /// tasks in every frame, Bevy's allocations and not the stack's, which the allocation audits
    /// would count; a full propagation gives the same transforms.
    fn shared(&self, app: &mut App, tick_rate: TickRate) {
        app.add_plugins((OneThreadPlugins, TimePlugin, TransformPlugin, StatesPlugin))
            .insert_resource(StaticTransformOptimizations::Disabled);
        let group = PluginGroupBuilder::start::<ClientPlugins>();
        app.add_plugins(layers::shared(group, tick_rate));
        app.add_plugins(EndpointPlugin::<EmulatedWires>::default());
    }

    fn client(&self, app: &mut App, _: usize) {
        app.add_plugins(layers::client(PluginGroupBuilder::start::<ClientPlugins>()));
        app.register_required_components::<Client, ReplicationReceiver>();
        app.insert_resource(PredictionSetup::default());
    }

    fn server(&self, app: &mut App) {
        app.add_plugins(layers::server(PluginGroupBuilder::start::<ServerPlugins>()));
        app.add_plugins((
            RoomPlugin,
            ControlPlugin,
            NetworkVisibilityPlugin,
            InterpolationTargetPlugin,
        ));
        app.register_required_components::<LinkOf, ReplicationSender>();
    }

    fn protocol(&self, app: &mut App) {
        PredictionStack::default().protocol(app);
    }

    fn is_ready(&self, world: &World) -> bool {
        PredictionStack::default().is_ready(world)
    }
}

#[cfg(test)]
mod tests;
