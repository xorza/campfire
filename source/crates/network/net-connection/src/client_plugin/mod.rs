use bevy_app::{App, Plugin};
use bevy_ecs::prelude::*;
use campfire_net_link::LinkStart;

use crate::client::Client;
use crate::connect::Connect;
use crate::connection_state::Connected;
use crate::connection_state::Connecting;
use crate::connection_state::Disconnected;
use crate::connection_state::Disconnecting;

/// What a client alone has of a connection's lifecycle: its first state, and its connect.
#[derive(Debug)]
pub struct ClientPlugin;

impl ClientPlugin {
    /// A client starts disconnected unless it comes with a connection state. An observer and not
    /// a required `Disconnected`: a required state joins the state a spawn carries, and each
    /// state's hook then removes the other, which leaves none.
    fn disconnected_on_add(
        trigger: On<'_, '_, Add<Client>>,
        fresh: Query<
            '_,
            '_,
            (),
            (
                Without<Connecting>,
                Without<Connected>,
                Without<Disconnecting>,
                Without<Disconnected>,
            ),
        >,
        mut commands: Commands<'_, '_>,
    ) {
        if fresh.contains(trigger.entity) {
            commands
                .entity(trigger.entity)
                .try_insert(Disconnected::default());
        }
    }

    /// Connecting a client starts its link.
    fn link_start_on_connect(connect: On<'_, '_, Connect>, mut commands: Commands<'_, '_>) {
        commands.trigger(LinkStart {
            entity: connect.entity,
        });
    }
}

impl Plugin for ClientPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(Self::disconnected_on_add);
        app.add_observer(Self::link_start_on_connect);
    }
}

#[cfg(test)]
mod tests;
