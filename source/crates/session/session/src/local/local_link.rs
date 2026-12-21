//! The client's end of a local link.
use bevy_app::App;
use bevy_ecs::entity::Entity;
use campfire_net_endpoint::{Endpoint, EndpointPlugin};
use campfire_net_packets::EmulatedWires;

/// The client's end of a local link: its endpoint of the sealed link over the emulator
/// (08-sessions.md, One in-process link).
#[derive(Debug)]
pub struct LocalLink {
    endpoint: Endpoint<EmulatedWires>,
}

impl LocalLink {
    pub(crate) const fn new(endpoint: Endpoint<EmulatedWires>) -> Self {
        Self { endpoint }
    }

    /// Links `client`, the client entity of `app`, through the emulator, whose plugin it adds,
    /// before the app's plugins finish (11-net-stack/api.md, An IO is added by the crate that
    /// names it).
    pub fn link(self, app: &mut App, client: Entity) {
        app.add_plugins(EndpointPlugin::<EmulatedWires>::default());
        app.world_mut().entity_mut(client).insert(self.endpoint);
    }
}
