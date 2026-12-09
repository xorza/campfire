//! A server and its links.
//!
//! A server entity can hold many per-client link entities, by Bevy's relationship API: each link
//! carries a [`LinkOf`] that names its server, whose [`Links`] collects them. So a server's
//! endpoint stays apart from the links of its peers.
use bevy_ecs::prelude::*;
use bevy_reflect::Reflect;
use campfire_net_payload::UnlinkReason;

use crate::link_state::Unlinked;
use crate::unlink::Unlink;

/// A server endpoint: the entity that listens, which each of its links names by a [`LinkOf`]. It
/// stays while no link exists (11-net-stack/connection.md, `Server` is a marker and `Links` the
/// relationship target).
#[derive(Component, Default, Debug, Reflect)]
pub struct Server;

impl Server {
    /// An unlinked server unlinks each of its links: they end with it. The connection layer
    /// despawns them, so that each goes through its own disconnect first.
    pub(crate) fn unlinked(
        trigger: On<'_, '_, Add<Unlinked>>,
        servers: Query<'_, '_, &Links, With<Self>>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Ok(links) = servers.get(trigger.entity) {
            for entity in links.iter() {
                commands.trigger(Unlink {
                    entity,
                    reason: UnlinkReason::ServerStopped,
                });
            }
        }
    }
}

/// The links of a [`Server`], which Bevy keeps from each link's [`LinkOf`] and removes with the
/// last of them; a server that goes takes its links with it.
#[derive(Component, Debug, Reflect)]
#[relationship_target(relationship = LinkOf, linked_spawn)]
pub struct Links(Vec<Entity>);

/// A link of a [`Server`]: one per client, which names its server's entity.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Reflect)]
#[relationship(relationship_target = Links)]
pub struct LinkOf {
    /// The server's entity.
    #[relationship]
    pub server: Entity,
}

#[cfg(test)]
mod tests;
