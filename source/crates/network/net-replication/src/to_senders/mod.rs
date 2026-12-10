use bevy_ecs::prelude::*;
use bevy_replicon::prelude::*;

use crate::replication_sender::ReplicationSender;

/// On every replicated entity, as `Replicated` requires it: the entity shows on a link exactly
/// while the link holds its [`ReplicationSender`] (11-net-stack/replication.md, Each gate of a
/// link and an entity is a Replicon filter, and each query over replicated entities reads the
/// disabled ones).
///
/// Its lifetime is `WhileVisible`, so a link's client despawns what it held as the sender goes,
/// and Replicon spawns each entity anew once the sender comes back. Replicon has no pause: it
/// resends no update, so a link that skipped some would diverge.
#[derive(Component, Debug, Default, Clone, Copy)]
#[component(immutable)]
pub(crate) struct ToSenders;

impl VisibilityFilter for ToSenders {
    type ClientComponent = ReplicationSender;
    type Scope = Entity;
    const LIFETIME: ScopeLifetime = ScopeLifetime::WhileVisible;

    fn is_visible(&self, _link: Entity, sender: Option<&ReplicationSender>) -> bool {
        sender.is_some()
    }
}

#[cfg(test)]
mod tests;
