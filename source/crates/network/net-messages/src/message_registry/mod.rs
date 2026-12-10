use bevy_app::App;
use bevy_ecs::world::FilteredEntityMut;
use bevy_ecs::{component::ComponentId, resource::Resource};
use campfire_common::HashDomain;
use campfire_net_bytes::ToBytes;
use campfire_net_bytes::Writer;
use campfire_net_core::LinkDirection;
use campfire_net_core::LinkDirections;
use campfire_net_core::NetId;
use campfire_net_core::RegistrySeal;
use campfire_net_core::TypeMapper;
use campfire_net_core::{RegistryHash, RegistryHasher};
use tracing::trace;

use crate::message::Message;
use crate::message_codec::ErasedCodec;
use crate::message_error::MessageError;
use crate::message_receive_cx::MessageReceiveCx;
use crate::message_type_id::MessageTypeId;
use crate::send_map_view::SendMapView;

/// The tag of the message registry's hash.
const HASH_DOMAIN: HashDomain<RegistryHash> = HashDomain::new("campfire/message-registry/v1");

/// Delivers one message into its receiver among `receivers`.
pub(crate) type ReceiveMessageFn = fn(
    receivers: &mut FilteredEntityMut<'_, '_>,
    cx: MessageReceiveCx<'_, '_, '_, '_>,
) -> Result<(), MessageError>;

/// Clears the messages of the receiver among `receivers`, where the link's side holds one.
pub(crate) type ClearMessageFn = fn(receivers: &mut FilteredEntityMut<'_, '_>);

/// Triggers one event as it arrives.
pub(crate) type ReceiveEventFn =
    fn(cx: MessageReceiveCx<'_, '_, '_, '_>) -> Result<(), MessageError>;

/// How a registered type is delivered, a property of the type: a message is buffered in its
/// receiver, a component of each link of the side that receives it, until a system reads it or
/// the frame ends; an event is triggered as it arrives.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MessageDelivery {
    Buffered {
        /// The `MessageReceiver<M>` component.
        receiver: ComponentId,
        receive: ReceiveMessageFn,
        clear: ClearMessageFn,
    },
    Triggered {
        receive: ReceiveEventFn,
    },
}

#[derive(Debug)]
pub(crate) struct RegisteredMessage {
    pub(crate) delivery: MessageDelivery,
    pub(crate) codec: ErasedCodec,
    /// The directions declared with `add_direction`, at least one by the seal.
    pub(crate) directions: LinkDirections,
}

impl RegisteredMessage {
    /// Whether the message travels in `direction`, one it declared: a peer's message the other
    /// way breaks the protocol (11-net-stack/transport.md, A received packet ends one of three
    /// ways).
    pub(crate) const fn travels(&self, direction: LinkDirection) -> bool {
        self.directions.contains(direction)
    }
}

/// Every message and event the network carries, each by its net id, registered through
/// `AppMessageExt::register_message` and `AppEventExt::register_event`.
///
/// Each declares the directions it travels in, a [`LinkDirection`] or [`LinkDirections::BOTH`],
/// which the seal requires one of. A direction makes a message's receiver a required component of
/// each link of the side that receives it (11-net-stack/api.md, A receiver is a required
/// component of its side). A type that names entities maps them from the remote world to the
/// local one through `MessageRegistration::add_map_entities`.
#[derive(Debug, Default, Resource)]
pub struct MessageRegistry {
    messages: TypeMapper<MessageTypeId, RegisteredMessage>,
    seal: RegistrySeal,
}

impl MessageRegistry {
    /// Its name, in its seal's messages and in the protocol check, where it names its hash.
    pub(crate) const NAME: &'static str = "message registry";

    pub(crate) fn register<M: Message>(&mut self, delivery: MessageDelivery, codec: ErasedCodec) {
        self.open();
        trace!("Registering message: {}", core::any::type_name::<M>());
        assert!(
            self.messages.id::<M>().is_none(),
            "message type {} is already registered",
            core::any::type_name::<M>()
        );
        self.messages.add::<M>(RegisteredMessage {
            delivery,
            codec,
            directions: LinkDirections::default(),
        });
    }

    /// The registered message `net_id`, if one is: a received net id is the peer's to choose.
    pub(crate) fn get(&self, net_id: NetId) -> Option<&RegisteredMessage> {
        self.messages.find(net_id).map(|message| &message.value)
    }

    /// The type name of the message `net_id`, one of the registry's.
    pub(crate) fn name(&self, net_id: NetId) -> &'static str {
        self.messages.get(net_id).name
    }

    /// Each registered message, in the order of its net id.
    pub(crate) fn messages(&self) -> impl ExactSizeIterator<Item = &RegisteredMessage> {
        self.messages.iter().map(|(_, message)| &message.value)
    }

    /// The message `M`, registered before it is sent or configured, and its net id.
    pub(crate) fn of<M: 'static>(&self) -> (NetId, &RegisteredMessage) {
        let net_id = self
            .messages
            .id::<M>()
            .expect("a message is registered before it is sent");
        (net_id, &self.messages.get(net_id).value)
    }

    fn message_mut<M: 'static>(&mut self) -> &mut RegisteredMessage {
        let net_id = self
            .messages
            .id::<M>()
            .expect("a message is registered before it is configured");
        &mut self.messages.get_mut(net_id).value
    }

    /// Widens the directions `M` may travel in.
    pub(crate) fn add_direction<M: 'static>(&mut self, directions: LinkDirections) {
        self.open();
        let message = self.message_mut::<M>();
        message.directions = message.directions.union(directions);
    }

    /// Widens the directions `M` may travel in, in the registry of `app`.
    pub(crate) fn add_directions<M: 'static>(app: &mut App, directions: LinkDirections) {
        let mut registry = app.world_mut().resource_mut::<Self>();
        registry.add_direction::<M>(directions);
    }

    /// Makes `codec`, which maps entities, the codec of `M`.
    pub(crate) fn map_entities<M: 'static>(&mut self, codec: ErasedCodec) {
        self.open();
        debug_assert!(codec.maps_entities, "a codec that maps entities");
        self.message_mut::<M>().codec = codec;
    }

    /// Writes `message`'s net id, then `message`, into `writer`.
    pub(crate) fn serialize<M: Message>(
        &self,
        message: &M,
        writer: &mut Writer,
        entity_map: &SendMapView<'_>,
    ) {
        let (net_id, registered) = self.of::<M>();
        net_id.to_bytes(writer);
        registered.codec.write::<M>(message, writer, entity_map);
    }

    fn open(&self) {
        self.seal.assert_open(Self::NAME);
    }

    /// Seals the registry, as `MessagePlugin::finish` builds the message systems from it. Its
    /// hash holds each message's type, the directions it travels in and whether it maps entities,
    /// in the order of its id.
    ///
    /// # Panics
    ///
    /// When a message declared no direction, which no peer may then send.
    pub(crate) fn seal(&mut self) {
        let mut hasher = RegistryHasher::new(HASH_DOMAIN);
        for (_, message) in self.messages.iter() {
            let (name, message) = (message.name, &message.value);
            assert!(
                !message.directions.is_empty(),
                "message {name} declares no direction it travels in"
            );
            hasher.name(name);
            hasher.write(&[
                u8::from(message.directions),
                u8::from(message.codec.maps_entities),
            ]);
        }
        self.seal.seal(Self::NAME, hasher.finish());
    }

    /// The component of each typed receiver, in the order of its message's net id.
    pub(crate) fn receivers(&self) -> impl Iterator<Item = ComponentId> {
        self.messages()
            .filter_map(|message| match message.delivery {
                MessageDelivery::Buffered { receiver, .. } => Some(receiver),
                MessageDelivery::Triggered { .. } => None,
            })
    }

    /// The hash peers compare, once the registry is sealed.
    pub const fn hash(&self) -> Option<RegistryHash> {
        self.seal.hash()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use bytes::Bytes;
    use campfire_net_bytes::{Reader, ToBytes};
    use campfire_net_core::NetId;
    use campfire_net_transport::Transport;

    use crate::message::Message;
    use crate::message_registry::MessageRegistry;

    impl MessageRegistry {
        /// How many messages `M` wait in `transport` for its flush, for a test of what sends
        /// them.
        pub fn staged<M: Message>(&self, transport: &Transport) -> usize {
            let (sent, _) = self.of::<M>();
            let staged = transport.channels().staged();
            staged
                .filter(|bytes| {
                    NetId::from_bytes(&mut Reader::from(Bytes::clone(bytes))) == Ok(sent)
                })
                .count()
        }
    }
}

#[cfg(test)]
mod tests;
