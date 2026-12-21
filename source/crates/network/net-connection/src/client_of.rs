use bevy_ecs::component::Component;

/// A server's link to one client, from the frame it is first
/// [`Connected`](crate::connection_state::Connected) until the connection layer despawns it: it
/// stays while the link disconnects.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClientOf;
