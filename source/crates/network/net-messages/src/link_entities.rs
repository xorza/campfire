use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use campfire_net_transport::Transport;

use crate::receive_entity_map::ReceiveEntityMap;
use crate::remote_entity_map::RemoteEntityMap;
use crate::send_entity_map::SendEntityMap;

/// A link's own entity pairs, such as the two link entities from `SenderHello`, which replicon
/// never sees. Only a client's side maps through it, after replicon's
/// [`ServerEntityMap`](bevy_replicon::shared::server_entity_map::ServerEntityMap)
/// (11-net-stack/api.md, Only a client maps the entities a message names).
#[derive(Debug, Component, Default)]
#[require(Transport)]
pub struct LinkEntities(RemoteEntityMap);

impl LinkEntities {
    /// Maps `remote` and `local` to each other, and drops a pair either entity was in.
    pub fn insert(&mut self, remote: Entity, local: Entity) {
        self.0.insert(remote, local);
    }

    /// The local entity the peer names `remote`.
    pub fn local_of(&self, remote: Entity) -> Option<Entity> {
        self.0.remote_to_local().get(&remote).copied()
    }

    /// Forgets every pair, as a link whose connection ended keeps none for the next.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// The pairs a send maps by.
    pub(crate) const fn sending(&self) -> &SendEntityMap {
        self.0.local_to_remote()
    }

    /// The pairs a receive maps by.
    pub(crate) const fn receiving(&self) -> &ReceiveEntityMap {
        self.0.remote_to_local()
    }
}
