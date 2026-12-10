use bevy_app::{PluginGroup, PluginGroupBuilder};
use bevy_replicon::client::ClientPlugin;

use crate::client_bridge_plugin::ClientBridgePlugin;
use crate::client_receive_plugin::ClientReceivePlugin;
use crate::pre_spawned_receiver_plugin::PreSpawnedReceiverPlugin;

/// A client's replication, on [`ReplicationPlugins`](crate::ReplicationPlugins): Replicon's
/// client, the stack's receive, and what the client does with what it receives.
#[derive(Debug)]
pub struct ClientReplicationPlugins;

impl PluginGroup for ClientReplicationPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(ClientPlugin)
            .add(ClientBridgePlugin)
            .add(ClientReceivePlugin)
            .add(PreSpawnedReceiverPlugin)
    }
}
