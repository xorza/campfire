use bevy_ecs::component::Component;
use bevy_ecs::world::FilteredEntityMut;
use campfire_log::LogEvent;
use tracing::trace;

use crate::link_entities::LinkEntities;
use crate::message::Message;
use crate::message_error::MessageError;
use crate::message_receive_cx::MessageReceiveCx;
use crate::messages_unread::MessagesUnread;
use crate::received_message::ReceivedMessage;

/// The messages of type `M` a link received this frame, which [`receive`](Self::receive) drains
/// and `Last` clears: a component of each link of the side that receives `M`, which comes with
/// the link (11-net-stack/api.md, A receiver is a required component of its side).
#[derive(Debug, Component)]
#[require(LinkEntities)]
pub struct MessageReceiver<M: Message> {
    ready: Vec<ReceivedMessage<M>>,
}

impl<M: Message> Default for MessageReceiver<M> {
    fn default() -> Self {
        Self { ready: Vec::new() }
    }
}

impl<M: Message> MessageReceiver<M> {
    /// Takes every message it holds, each decoded as it arrived.
    pub fn receive(&mut self) -> impl Iterator<Item = M> {
        self.ready.drain(..).map(|message| message.data)
    }

    /// Takes every message it holds, each decoded as it arrived, with the tick it was sent at.
    pub fn receive_with_tick(&mut self) -> impl Iterator<Item = ReceivedMessage<M>> {
        self.ready.drain(..)
    }

    pub const fn len(&self) -> usize {
        self.ready.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.ready.is_empty()
    }

    /// Reads one message of type `M` into its receiver among `receivers`, which a link of the
    /// side that receives `M` holds.
    pub(crate) fn receive_message_typed(
        receivers: &mut FilteredEntityMut<'_, '_>,
        cx: MessageReceiveCx<'_, '_, '_, '_>,
    ) -> Result<(), MessageError> {
        let MessageReceiveCx {
            reader,
            header,
            channel_name,
            codec,
            entity_map,
            ..
        } = cx;
        let data = codec.read::<M>(reader, entity_map)?;
        let mut receiver = receivers
            .get_mut::<Self>()
            .expect("a link holds the receiver of each message its side receives");
        receiver.ready.push(ReceivedMessage { data, header });
        trace!(
            target: "campfire_net_debug::message",
            kind = "message_receive_typed",
            message_name = core::any::type_name::<M>(),
            channel = channel_name,
            remote_tick = header.remote_tick.get(),
            message_id = ?header.message_id,
            "deserialized message into receiver"
        );
        Ok(())
    }

    /// Clears the receiver among `receivers`, where the link's side holds one, and logs what no
    /// system read.
    pub(crate) fn clear_typed(receivers: &mut FilteredEntityMut<'_, '_>) {
        let unread = receivers.get::<Self>().is_some_and(|held| !held.is_empty());
        if unread {
            let message_type = core::any::type_name::<M>().to_owned();
            MessagesUnread { message_type }.log();
            let mut receiver = receivers.get_mut::<Self>().expect("the receiver just read");
            receiver.ready.clear();
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_net_channels::{Channel, ChannelTypeId};
    use campfire_net_core::NetTick;

    use crate::message::Message;
    use crate::message_receive_cx::ReceivedMessageHeader;
    use crate::message_receiver::MessageReceiver;
    use crate::received_message::ReceivedMessage;

    impl<M: Message> MessageReceiver<M> {
        /// Holds `data` as received on the channel `C` at tick 0, for another crate's test of
        /// what reads it.
        pub fn bridge_push<C: Channel>(&mut self, data: M) {
            self.ready.push(ReceivedMessage {
                data,
                header: ReceivedMessageHeader {
                    remote_tick: NetTick::new(0),
                    channel_type_id: ChannelTypeId::of::<C>(),
                    message_id: None,
                },
            });
        }
    }
}

#[cfg(test)]
mod tests;
