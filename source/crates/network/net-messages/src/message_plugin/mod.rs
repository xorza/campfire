use bevy_app::App;
use bevy_app::Last;
use bevy_app::Plugin;
use bevy_app::PreUpdate;
use bevy_ecs::entity::Entity;
use bevy_ecs::prelude::Add;
use bevy_ecs::prelude::Commands;
use bevy_ecs::prelude::On;
use bevy_ecs::prelude::Res;
use bevy_ecs::query::With;
use bevy_ecs::query::{Has, QueryBuilder, QueryData, QueryFilter};
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::ParamBuilder;
use bevy_ecs::system::Query;
use bevy_ecs::system::QueryParamBuilder;
use bevy_ecs::system::SystemParamBuilder;
use bevy_ecs::world::FilteredEntityMut;
use bytes::Bytes;
use campfire_net_bytes::Reader;
use campfire_net_bytes::ToBytes;
use campfire_net_channels::ChannelMessage;
use campfire_net_channels::ChannelReader;
use campfire_net_channels::ChannelReceiver;
use campfire_net_channels::ChannelTypeId;
use campfire_net_channels::MessageId;
use campfire_net_connection::Client;
use campfire_net_connection::ClientOf;
use campfire_net_connection::Connected;
use campfire_net_connection::Disconnected;
use campfire_net_connection::RemoteId;
use campfire_net_core::LinkDirection;
use campfire_net_core::NetId;
use campfire_net_core::NetTick;
use campfire_net_core::PeerId;
use campfire_net_link::Unlink;
use campfire_net_payload::UnlinkReason;
use campfire_net_transport::ProtocolHashes;
use campfire_net_transport::Transport;
use campfire_net_transport::TransportSystems;
use tracing::debug;
use tracing::trace;

use crate::link_entities::LinkEntities;
use crate::message_error::MessageError;
use crate::message_receive_cx::MessageReceiveCx;
use crate::message_receive_cx::ReceivedMessageHeader;
use crate::message_registry::MessageDelivery;
use crate::message_registry::MessageRegistry;
use crate::message_systems::MessageSystems;
use crate::receive_map_view::ReceiveMapView;
use crate::replicon_map_param::RepliconMapParam;

/// Receives each link's registered messages and events over its transport; a send is a call of
/// `MessageSender`, which stages it in the link's transport at once.
#[derive(Debug)]
pub struct MessagePlugin;

impl Plugin for MessagePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MessageRegistry>();
        app.init_resource::<ProtocolHashes>();
        app.add_observer(Self::handle_disconnection);
        app.register_required_components::<Client, LinkEntities>();
        app.register_required_components::<ClientOf, LinkEntities>();
    }

    // Once every message is registered, as the registered receivers are what the two systems
    // may reach of a link.
    fn finish(&self, app: &mut App) {
        let mut registry = app
            .world_mut()
            .remove_resource::<MessageRegistry>()
            .unwrap();
        registry.seal();
        let hash = registry.hash().expect("the registry is sealed");
        app.world_mut()
            .resource_mut::<ProtocolHashes>()
            .add(MessageRegistry::NAME, hash);

        let receive = (
            Self::receivers(&registry),
            ParamBuilder,
            ParamBuilder,
            // RepliconMapParam: replicon's shared map, and the server's entity check
            ParamBuilder,
        )
            .build_state(app.world_mut())
            .build_system(Self::receive)
            .with_name("MessagePlugin::receive");
        let clear = (Self::receivers(&registry), ParamBuilder)
            .build_state(app.world_mut())
            .build_system(Self::clear)
            .with_name("MessagePlugin::clear");

        app.configure_sets(
            PreUpdate,
            MessageSystems::Receive.after(TransportSystems::Receive),
        );
        app.add_systems(PreUpdate, receive.in_set(MessageSystems::Receive));
        app.add_systems(Last, clear.in_set(MessageSystems::Clear));

        app.world_mut().insert_resource(registry);
    }
}

/// The link a pass of [`MessagePlugin::receive`] reads, and what every message on it shares.
struct ReceiveLink<'a, 'q> {
    entity: Entity,
    peer: PeerId,
    /// The direction every message on this link travels: toward a client or toward a server.
    arriving: LinkDirection,
    registry: &'a MessageRegistry,
    entity_map: &'a ReceiveMapView<'a, 'q, 'q>,
}

impl core::fmt::Debug for ReceiveLink<'_, '_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ReceiveLink")
            .field("entity", &self.entity)
            .field("peer", &self.peer)
            .field("arriving", &self.arriving)
            .finish_non_exhaustive()
    }
}

/// One message's bytes, as a channel delivered them.
#[derive(Debug)]
struct ArrivedMessage {
    bytes: Bytes,
    channel_type_id: ChannelTypeId,
    channel_name: &'static str,
    tick: NetTick,
    message_id: Option<MessageId>,
}

impl MessagePlugin {
    /// The builder of a query of links that may reach the receiver of each registered message,
    /// which a link holds or not by its side.
    fn receivers<D: QueryData, F: QueryFilter>(
        registry: &MessageRegistry,
    ) -> QueryParamBuilder<Box<dyn FnOnce(&mut QueryBuilder<'_, D, F>)>> {
        let receivers: Vec<_> = registry.receivers().collect();
        QueryParamBuilder::new_box(move |builder| {
            builder.optional(|link| {
                for &receiver in &receivers {
                    link.mut_id(receiver);
                }
            });
        })
    }

    /// Forgets the pairs of a link whose connection ended, which its next names again; what its
    /// receivers hold goes as the frame ends, as every frame's does.
    fn handle_disconnection(
        trigger: On<'_, '_, Add<Disconnected>>,
        mut links: Query<'_, '_, &mut LinkEntities>,
    ) {
        if let Ok(mut entities) = links.get_mut(trigger.entity) {
            entities.clear();
        }
    }

    /// Delivers one message; an `Err` is the peer's protocol violation: bytes that do not
    /// decode, an unknown message, or a message against its registered direction.
    fn receive_message_bytes(
        link: &ReceiveLink<'_, '_>,
        commands: &mut Commands<'_, '_>,
        receivers: &mut FilteredEntityMut<'_, '_>,
        message: ArrivedMessage,
    ) -> Result<(), MessageError> {
        let ReceiveLink {
            entity,
            peer,
            arriving,
            registry,
            entity_map,
        } = *link;
        let ArrivedMessage {
            bytes,
            channel_type_id,
            channel_name,
            tick,
            message_id,
        } = message;
        let mut reader = Reader::from(bytes);
        let net_id = NetId::from_bytes(&mut reader)?;
        let registered = registry
            .get(net_id)
            .ok_or(MessageError::UnrecognizedNetId(net_id))?;
        trace!(
            target: "campfire_net_debug::message",
            kind = "message_receive_bytes",
            entity = ?entity,
            message_name = registry.name(net_id),
            message_net_id = net_id.get(),
            channel = channel_name,
            remote_tick = tick.get(),
            message_id = ?message_id,
            remote_peer = ?peer,
            "received message bytes"
        );
        if !registered.travels(arriving) {
            return Err(MessageError::WrongDirection(net_id));
        }
        let cx = MessageReceiveCx {
            commands,
            link: entity,
            peer,
            reader: &mut reader,
            header: ReceivedMessageHeader {
                remote_tick: tick,
                channel_type_id,
                message_id,
            },
            channel_name,
            codec: &registered.codec,
            entity_map,
        };
        match registered.delivery {
            MessageDelivery::Buffered { receive, .. } => receive(receivers, cx),
            MessageDelivery::Triggered { receive } => receive(cx),
        }
    }

    /// Deserializes the messages each channel of the [`Transport`] received. A registered event
    /// triggers a [`RemoteEvent`](crate::remote_event::RemoteEvent) through `Commands`; any other
    /// message is buffered in its `MessageReceiver<M>`.
    pub(crate) fn receive(
        mut links: Query<
            '_,
            '_,
            (
                Entity,
                &LinkEntities,
                &mut Transport,
                &RemoteId,
                Has<Client>,
                // The link's receivers of every registered message.
                FilteredEntityMut<'_, '_>,
            ),
            With<Connected>,
        >,
        registry: Res<'_, MessageRegistry>,
        mut commands: Commands<'_, '_>,
        replicon: RepliconMapParam<'_, '_>,
    ) {
        let replicon = &replicon;
        links.iter_mut().for_each(
            |(entity, entities, mut transport, peer, is_client, mut receivers)| {
                let view = if is_client {
                    replicon.receive_view(entities.receiving())
                } else {
                    replicon.checked_view(entity)
                };
                let link = ReceiveLink {
                    entity,
                    peer: peer.0,
                    arriving: if is_client {
                        LinkDirection::ServerToClient
                    } else {
                        LinkDirection::ClientToServer
                    },
                    registry: &registry,
                    entity_map: &view,
                };
                // A channel its own layer reads holds no message of the registry's
                // (11-net-stack/transport.md, A channel has one reader).
                let read =
                    |receiver: &&mut ChannelReceiver| receiver.reader() == ChannelReader::Messages;
                for channel_receiver in transport.receivers_mut().filter(read) {
                    let channel_type_id = channel_receiver.channel_type_id();
                    let channel_name = channel_receiver.name();
                    while let Some(ChannelMessage {
                        tick,
                        bytes,
                        message_id,
                    }) = channel_receiver.read_message()
                    {
                        let message = ArrivedMessage {
                            bytes,
                            channel_type_id,
                            channel_name,
                            tick,
                            message_id,
                        };
                        let received = Self::receive_message_bytes(
                            &link,
                            &mut commands,
                            &mut receivers,
                            message,
                        );
                        if let Err(error) = received {
                            debug!(?entity, ?error, "unlinking a peer that broke the protocol");
                            commands.trigger(Unlink {
                                entity,
                                reason: UnlinkReason::ProtocolViolation,
                            });
                            return;
                        }
                    }
                }
            },
        );
    }

    /// Clears each link's message receivers, so no message outlives the frame it came in, nor
    /// the connection it came by.
    pub(crate) fn clear(
        // The link's receivers of every registered message.
        mut links: Query<'_, '_, FilteredEntityMut<'_, '_>, With<LinkEntities>>,
        registry: Res<'_, MessageRegistry>,
    ) {
        for mut receivers in &mut links {
            for message in registry.messages() {
                if let MessageDelivery::Buffered { clear, .. } = message.delivery {
                    clear(&mut receivers);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
