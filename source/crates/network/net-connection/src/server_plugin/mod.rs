use bevy_app::{App, Last, Plugin};
use bevy_ecs::prelude::*;
use campfire_net_link::{LinkOf, LinkStart, Linked, Linking, Server, Unlink, Unlinked};
use campfire_net_payload::UnlinkReason;

use crate::connection_plugin::ConnectionPlugin;
use crate::connection_state::Disconnected;
use crate::server_state::Started;
use crate::server_state::Starting;
use crate::server_state::Stopped;
use crate::server_state::Stopping;
use crate::start::Start;
use crate::stop::Stop;

/// What a server alone has of a connection's lifecycle: its own states, which its link's give,
/// its start and its stop, and the end of each of its links, which is despawned once it is
/// `Disconnected`, for any cause, so a reconnect is a new entity.
#[derive(Debug)]
pub struct ServerPlugin;

impl ServerPlugin {
    /// A server starts stopped unless it comes with a server state. An observer and not a
    /// required `Stopped`: a required state joins the state a spawn carries, and each state's hook
    /// then removes the other, which leaves none.
    fn stopped_on_add(
        trigger: On<'_, '_, Add<Server>>,
        fresh: Query<
            '_,
            '_,
            (),
            (
                Without<Starting>,
                Without<Started>,
                Without<Stopping>,
                Without<Stopped>,
            ),
        >,
        mut commands: Commands<'_, '_>,
    ) {
        if fresh.contains(trigger.entity) {
            commands
                .entity(trigger.entity)
                .try_insert(Stopped::default());
        }
    }

    /// Starting a server starts its link.
    fn link_start_on_start(trigger: On<'_, '_, Start>, mut commands: Commands<'_, '_>) {
        commands.trigger(LinkStart {
            entity: trigger.entity,
        });
    }

    fn starting_on_linking(
        trigger: On<'_, '_, Add<Linking>>,
        servers: Query<'_, '_, (), (With<Server>, Without<Linked>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if servers.contains(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Starting);
        }
    }

    fn started_on_linked(
        trigger: On<'_, '_, Add<Linked>>,
        servers: Query<'_, '_, (), With<Server>>,
        mut commands: Commands<'_, '_>,
    ) {
        if servers.contains(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Started);
        }
    }

    /// A server whose link unlinks is stopped, for the reason its link gives; one already stopped
    /// keeps the reason it has.
    fn stopped_on_unlinked(
        trigger: On<'_, '_, Add<Unlinked>>,
        servers: Query<'_, '_, &Unlinked, (With<Server>, Without<Stopped>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if let Ok(unlinked) = servers.get(trigger.entity) {
            commands.entity(trigger.entity).try_insert(Stopped {
                reason: unlinked.reason.into(),
            });
        }
    }

    /// A `Stop` unlinks, which reports the stop's code. The server's link unlinks each of its
    /// links, which this plugin then ends.
    fn unlink_on_stop(
        trigger: On<'_, '_, Stop>,
        servers: Query<'_, '_, (), (With<Server>, Without<Stopped>)>,
        mut commands: Commands<'_, '_>,
    ) {
        if servers.contains(trigger.entity) {
            // Stopping goes first: an IO layer that unlinks at once inserts Stopped, which a later
            // Stopping would remove.
            commands.entity(trigger.entity).try_insert(Stopping);
            commands.trigger(Unlink {
                entity: trigger.entity,
                reason: UnlinkReason::Closed(trigger.reason),
            });
        }
    }

    /// Despawns each `Disconnected` link of a server, those the frame's end just disconnected
    /// among them (11-net-stack/connection.md, The connection layer ends every server-side link).
    fn despawn_disconnected(
        disconnected: Query<'_, '_, Entity, (With<LinkOf>, With<Disconnected>)>,
        mut commands: Commands<'_, '_>,
    ) {
        for entity in &disconnected {
            commands.entity(entity).try_despawn();
        }
    }
}

impl Plugin for ServerPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(Self::stopped_on_add);
        app.add_observer(Self::link_start_on_start);
        app.add_observer(Self::starting_on_linking);
        app.add_observer(Self::started_on_linked);
        app.add_observer(Self::stopped_on_unlinked);
        app.add_observer(Self::unlink_on_stop);
        app.add_systems(
            Last,
            Self::despawn_disconnected.after(ConnectionPlugin::end_disconnecting),
        );
    }
}

#[cfg(test)]
mod tests;
