use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, With};
use bevy_ecs::system::In;
use bevy_ecs::world::World;
use bevy_ecs::{
    entity::EntitySet,
    system::{Local, Query, Res, SystemParam},
};
use bytes::Bytes;
use campfire_net_bytes::Writer;
use campfire_net_channels::Channel;
use campfire_net_channels::ChannelTypeId;
use campfire_net_connection::Client;
use campfire_net_connection::Connected;
use campfire_net_core::LinkDirection;
use campfire_net_transport::ChannelRegistry;
use campfire_net_transport::Transport;
use tracing::trace;

use crate::link_entities::LinkEntities;
use crate::message::Message;
use crate::message_registry::MessageRegistry;
use crate::replicon_map_param::RepliconMapParam;
use crate::send_map_view::SendMapView;

/// The one sender, of messages and events, to one link or many (11-net-stack/transport.md, One
/// send route, at the call): it serializes at the call, once for each distinct view of the
/// entities, and stages the bytes in each link's [`Transport`], so what one channel carries
/// leaves in the order of the calls. A registered event arrives as a
/// [`RemoteEvent`](crate::remote_event::RemoteEvent).
///
/// Each link sends from its own side. A send against the type's registered direction misuses the
/// API, and panics. Only a connected link takes a send: one that is not takes nothing. Entities
/// map on a client only, through replicon's map, then the link's own pairs.
#[derive(SystemParam)]
pub struct MessageSender<'w, 's> {
    links: Query<
        'w,
        's,
        (&'static mut Transport, &'static LinkEntities, Has<Client>),
        With<Connected>,
    >,
    replicon: RepliconMapParam<'w, 's>,
    messages: Res<'w, MessageRegistry>,
    channels: Res<'w, ChannelRegistry>,
    writer: Local<'s, Writer>,
}

/// A query is not worth its `Debug` here: the registry says what the sender sends.
impl core::fmt::Debug for MessageSender<'_, '_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MessageSender")
            .field("messages", &self.messages)
            .finish_non_exhaustive()
    }
}

impl MessageSender<'_, '_> {
    /// Sends `message` on the channel `C` to each of `links` that is connected: `[link]` for
    /// one.
    pub fn send<M: Message, C: Channel>(&mut self, message: &M, links: impl EntitySet) {
        self.send_with_priority::<M, C>(message, links, 1.0);
    }

    /// Sends `message` on the channel `C` to each of `links` that is connected, at a bandwidth
    /// `priority`.
    pub fn send_with_priority<M: Message, C: Channel>(
        &mut self,
        message: &M,
        links: impl EntitySet,
        priority: f32,
    ) {
        let channel = self
            .channels
            .net_id(ChannelTypeId::of::<C>())
            .expect("a message is sent on a registered channel");
        let (net_id, registered) = self.messages.of::<M>();
        let maps_entities = registered.codec.maps_entities;
        // The bytes as this world names its entities, serialized once for every link of a server
        // that takes them so.
        let mut as_is: Option<Bytes> = None;
        let links = self.links.iter_many_unique_mut(links).matched();
        for (mut transport, entities, is_client) in links {
            let sends = if is_client {
                LinkDirection::ClientToServer
            } else {
                LinkDirection::ServerToClient
            };
            // A send against the registered direction misuses the public API.
            assert!(
                registered.travels(sends),
                "{} is sent {sends:?}, against its registered direction",
                core::any::type_name::<M>()
            );
            let bytes = if maps_entities && is_client {
                let view = self.replicon.send_view(entities.sending());
                self.messages
                    .serialize::<M>(message, &mut self.writer, &view);
                self.writer.take_written()
            } else if let Some(bytes) = &as_is {
                bytes.clone()
            } else {
                self.messages
                    .serialize::<M>(message, &mut self.writer, &SendMapView::AsIs);
                as_is.insert(self.writer.take_written()).clone()
            };
            trace!(
                target: "campfire_net_debug::message",
                kind = "message_send",
                message_name = core::any::type_name::<M>(),
                message_net_id = net_id.get(),
                channel = self.channels.name(channel),
                bytes = bytes.len(),
                priority,
                "serialized message for transport"
            );
            transport.send(channel, bytes, priority);
        }
    }

    /// Sends `message` on the channel `C` to `link`, for a caller that holds the world and no
    /// system: through a cached system that takes the sender, as an observer would.
    pub fn send_in<M: Message, C: Channel>(world: &mut World, link: Entity, message: M) {
        world
            .run_system_cached_with(Self::send_given::<M, C>, (link, message))
            .expect("a world that sends holds the messages' registries");
    }

    fn send_given<M: Message, C: Channel>(
        In((link, message)): In<(Entity, M)>,
        mut sender: MessageSender<'_, '_>,
    ) {
        sender.send::<M, C>(&message, [link]);
    }
}

#[cfg(test)]
mod tests;
