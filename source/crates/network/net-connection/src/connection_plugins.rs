use bevy_app::{PluginGroup, PluginGroupBuilder};

use crate::connection_plugin::ConnectionPlugin;
use crate::network_topology_plugin::NetworkTopologyPlugin;

/// What both sides of a link connect with: the app's network topology and the lifecycle of each
/// connection. A client adds `ClientPlugin` to them and a server `ServerPlugin`.
#[derive(Debug)]
pub struct ConnectionPlugins;

impl PluginGroup for ConnectionPlugins {
    fn build(self) -> PluginGroupBuilder {
        PluginGroupBuilder::start::<Self>()
            .add(NetworkTopologyPlugin)
            .add(ConnectionPlugin)
    }
}
