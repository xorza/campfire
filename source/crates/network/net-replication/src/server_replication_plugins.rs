use bevy_app::{PluginGroup, PluginGroupBuilder};
use bevy_replicon::server::ServerPlugin;

use crate::hierarchy_send_plugin::HierarchySendPlugin;
use crate::inheritance_plugin::InheritancePlugin;
use crate::server_replicon_plugin::ServerRepliconPlugin;
use crate::server_send_plugin::ServerSendPlugin;

/// A server's replication, on [`ReplicationPlugins`](crate::ReplicationPlugins): Replicon's
/// server, and the stack's send, hierarchy and inheritance. A server adds besides the plugin of
/// each feature it uses, each with its own of Replicon's scopes: [`RoomPlugin`](crate::RoomPlugin),
/// [`ControlPlugin`](crate::ControlPlugin),
/// [`NetworkVisibilityPlugin`](crate::NetworkVisibilityPlugin) and
/// [`InterpolationTargetPlugin`](crate::InterpolationTargetPlugin).
#[derive(Debug)]
pub struct ServerReplicationPlugins;

impl PluginGroup for ServerReplicationPlugins {
    fn build(self) -> PluginGroupBuilder {
        // Replicon sends mutations every tick, even with none, so a client that mispredicted gets
        // its correction although nothing changed; and its receiver keeps `ServerMutateTicks`,
        // the ticks it received messages at.
        PluginGroupBuilder::start::<Self>()
            .add(ServerPlugin {
                tick_schedule: None,
                track_mutate_messages: true,
                ..Default::default()
            })
            .add(ServerRepliconPlugin)
            .add(ServerSendPlugin)
            .add(HierarchySendPlugin)
            .add(InheritancePlugin)
    }
}
