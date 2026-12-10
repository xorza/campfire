use bevy_app::{App, Last, Plugin};
use bevy_ecs::prelude::*;
use campfire_net_core::PeerId;
use campfire_net_link::{LinkOf, Linked, Linking, LocalAddress, Unlink, Unlinked};
use campfire_net_payload::UnlinkReason;

use crate::client::Client;
use crate::client_of::ClientOf;
use crate::connection_state::Connected;
use crate::connection_state::Connecting;
use crate::connection_state::Disconnected;
use crate::connection_state::DisconnectedReason;
use crate::connection_state::Disconnecting;
use crate::disconnect::Disconnect;
use crate::local_id::LocalId;
use crate::networking_state::NetworkingState;
use crate::remote_id::RemoteId;

/// A connection: a client, or a server's link to one. A server's own entity is none.
type IsConnection = Or<(With<Client>, With<LinkOf>)>;

/// The lifecycle of every connection, a client's and a server's link to one alike: its link is
/// its connection, so each state of the link is the connection's, and a [`Disconnect`] takes it
/// down at the end of the frame.
#[derive(Debug)]
pub(crate) struct ConnectionPlugin;

impl ConnectionPlugin {
    fn connecting_on_linking(
        trigger: On<'_, '_, Add<Linking>>,
        connections: Query<'_, '_, (), (IsConnection, Without<Linked>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if connections.contains(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Connecting);
        }
    }

    /// A linked client is connected to its server, and names itself by its link's address. One
    /// that links while it disconnects stays so: the end of the frame closes what it opened.
    fn client_connected_on_linked(
        trigger: On<'_, '_, Add<Linked>>,
        clients: Query<'_, '_, &LocalAddress, (With<Client>, Without<Disconnecting>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Ok(local_address) = clients.get(trigger.entity) {
            commands.entity(trigger.entity).try_insert((
                Connected,
                LocalId(PeerId::Address(local_address.0)),
                RemoteId(PeerId::Server),
            ));
        }
    }

    /// A server's linked link is connected to its client, which it names by the link's entity
    /// (11-net-stack/connection.md, A server names a peer by its link's entity). It takes its side
    /// before it is connected, so what follows its side, as its channels, is there for each
    /// observer of its connection (11-net-stack/transport.md, One send route, at the call).
    fn link_connected_on_linked(
        trigger: On<'_, '_, Add<Linked>>,
        links: Query<'_, '_, (), (With<LinkOf>, Without<Disconnecting>)>,
        mut commands: Commands<'_, '_>,
    ) {
        let entity = trigger.entity;
        if links.contains(entity) {
            let ids = (
                LocalId(PeerId::Server),
                RemoteId(PeerId::Entity(entity.to_bits())),
            );
            let mut link = commands.entity(entity);
            link.try_insert((ids, ClientOf)).try_insert(Connected);
        }
    }

    /// A connection whose link unlinks is disconnected, for the reason its link gives; one
    /// already disconnected keeps the reason it has.
    fn disconnected_on_unlinked(
        trigger: On<'_, '_, Add<Unlinked>>,
        connections: Query<'_, '_, &Unlinked, (IsConnection, Without<Disconnected>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Ok(unlinked) = connections.get(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Disconnected {
                reason: unlinked.reason.into(),
            });
        }
    }

    /// A [`Disconnect`] takes a connection down at the end of the frame, so that what the frame
    /// sent leaves first; the first one's code is the one the connection ends with.
    fn disconnecting_on_disconnect(
        trigger: On<'_, '_, Disconnect>,
        connections: Query<
            '_,
            '_,
            (),
            (IsConnection, Without<Disconnecting>, Without<Disconnected>),
        >,
        mut commands: Commands<'_, '_>,
    ) {
        if connections.contains(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Disconnecting {
                reason: trigger.reason,
            });
        }
    }

    /// Disconnects each `Disconnecting` connection with its code, as requested, and unlinks it,
    /// which closes its link with the code: after the frame's send, so its last packets left.
    pub(crate) fn end_disconnecting(
        disconnecting: Query<'_, '_, (Entity, &Disconnecting), IsConnection>,
        mut commands: Commands<'_, '_>,
    ) {
        for (entity, disconnecting) in &disconnecting {
            commands.entity(entity).try_insert(Disconnected {
                reason: DisconnectedReason::UserRequested(disconnecting.reason),
            });
            commands.trigger(Unlink {
                entity,
                reason: UnlinkReason::Closed(disconnecting.reason),
            });
        }
    }
}

impl Plugin for ConnectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NetworkingState>();
        app.add_observer(Self::connecting_on_linking);
        app.add_observer(Self::client_connected_on_linked);
        app.add_observer(Self::link_connected_on_linked);
        app.add_observer(Self::disconnected_on_unlinked);
        app.add_observer(Self::disconnecting_on_disconnect);
        app.add_systems(Last, Self::end_disconnecting);
    }
}

#[cfg(test)]
mod tests;
