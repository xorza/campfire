use core::time::Duration;

use bevy_app::prelude::*;
use bevy_ecs::prelude::*;
use campfire_net_channels::{ChannelMode, ChannelSetup};
use campfire_net_connection::Connected;
use campfire_net_core::PositiveTickSpan;
use campfire_net_core::{LinkDirection, LinkDirections};
use campfire_net_messages::LinkEntities;
use campfire_net_messages::{AppEventExt, MessageSender, RemoteEvent};
use campfire_net_timeline::TimelineRate;
use campfire_net_transport::AppChannelExt;
use tracing::debug;

use crate::hello_channel::HelloChannel;
use crate::replication_sender::ReplicationSender;
use crate::replication_timer::ReplicationTimer;
use crate::sender_hello::SenderHello;

#[derive(Debug)]
pub(crate) struct HelloPlugin;

impl Plugin for HelloPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ReplicationTimer>();
        app.register_channel::<HelloChannel>(ChannelSetup {
            mode: ChannelMode::UnorderedReliable,
            send_frequency: Duration::default(),
            priority: 10.0,
            ..Default::default()
        })
        .add_direction(LinkDirections::from(LinkDirection::ServerToClient));
        app.register_event::<SenderHello>()
            .add_direction(LinkDirections::from(LinkDirection::ServerToClient));
        app.add_observer(Self::send_sender_hello);
        app.add_observer(Self::receive_sender_hello);
    }
}

impl HelloPlugin {
    /// Sends the server's hello once a link both is connected and replicates, whichever of the two
    /// comes last: a link that never replicates gets none. Only a server's link replicates, so the
    /// hello goes to the client alone, which maps the server's entities as only a client does
    /// (11-net-stack/api.md, Only a client maps the entities a message names).
    fn send_sender_hello(
        trigger: On<'_, '_, Add<(Connected, ReplicationSender)>>,
        replication_timer: Res<'_, ReplicationTimer>,
        tick_rate: Res<'_, TimelineRate>,
        links: Query<'_, '_, Entity, (With<Connected>, With<ReplicationSender>)>,
        mut sender: MessageSender<'_, '_>,
    ) {
        let send_interval = replication_timer.timer.duration();
        let send_interval = PositiveTickSpan::from_duration(send_interval, tick_rate.0);
        if let Ok(link) = links.get(trigger.entity) {
            let hello = SenderHello {
                send_interval,
                link,
            };
            sender.send::<_, HelloChannel>(&hello, [link]);
        }
    }

    /// Maps the link entity a remote peer's hello names to the local link entity.
    fn receive_sender_hello(
        trigger: On<'_, '_, RemoteEvent<SenderHello>>,
        mut links: Query<'_, '_, &mut LinkEntities>,
    ) {
        let remote_entity = trigger.event.link;
        let local_entity = trigger.link;
        if let Ok(mut entities) = links.get_mut(local_entity) {
            debug!(
                "Received SenderHello: mapping remote {:?} -> local {:?}",
                remote_entity, local_entity
            );
            entities.insert(remote_entity, local_entity);
        }
    }
}

#[cfg(test)]
mod tests;
