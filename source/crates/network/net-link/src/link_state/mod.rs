use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use campfire_net_payload::UnlinkReason;

use crate::link::Link;

/// The `on_insert` hook of a state of a set: removes each other state of the set, `S`, so an
/// entity holds one state of it (11-net-stack/connection.md, One hook keeps a set's markers
/// exclusive, and one observer gives a side its first).
pub fn exclusive<S: Bundle>(mut world: DeferredWorld<'_>, context: HookContext) {
    world.commands().entity(context.entity).try_remove::<S>();
}

/// An established link.
#[derive(Component, Default, Debug)]
#[component(on_insert = exclusive::<(Linking, Unlinked)>)]
pub struct Linked;

/// A link being established. On a link that is already [`Linked`], as when an IO links in the
/// same flush that started the link, the insert is undone instead: a completed link does not
/// regress to the in-progress state.
#[derive(Component, Default, Debug)]
#[component(on_insert = Linking::on_insert)]
pub struct Linking;

impl Linking {
    fn on_insert(mut world: DeferredWorld<'_>, context: HookContext) {
        if world.get::<Linked>(context.entity).is_some() {
            world.commands().entity(context.entity).try_remove::<Self>();
            return;
        }
        exclusive::<Unlinked>(world, context);
    }
}

/// A link that is not connected, which empties the link's packet session queues: what they hold is
/// the last packet session's, and the next packet session would read it as its own, as the fate of
/// a payload it never sent. The [`reason`](Self::reason) is intended for diagnostics and for
/// transports that need to surface disconnect causes to application code
/// (11-net-stack/connection.md, An unlinked link holds nothing of its last connection).
#[derive(Component, Debug)]
#[component(on_insert = Unlinked::on_insert)]
pub struct Unlinked {
    /// Structured disconnect reason.
    pub reason: UnlinkReason,
}

impl Unlinked {
    fn on_insert(mut world: DeferredWorld<'_>, context: HookContext) {
        if let Some(mut link) = world.get_mut::<Link>(context.entity) {
            link.packet_session.clear();
        }
        exclusive::<(Linked, Linking)>(world, context);
    }
}

#[cfg(test)]
mod tests;
