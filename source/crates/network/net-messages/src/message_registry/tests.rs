use std::sync::atomic::{AtomicU32, Ordering};

use bevy_app::App;
use bevy_ecs::entity::{Entity, EntityMapper, MapEntities};
use bevy_ecs::event::Event;
use bevy_ecs::query::With;
use bevy_ecs::world::World;
use bevy_reflect::Reflect;
use bevy_replicon::shared::replication::Replicated;
use campfire_net_bytes::{Reader, ToBytes, Writer};
use campfire_net_connection::ClientOf;
use campfire_net_core::{LinkDirection, LinkDirections, NetId, RegistryHash};
use serde::{Deserialize, Serialize};

use crate::app_event_ext::AppEventExt;
use crate::app_message_ext::AppMessageExt;
use crate::message::Message;
use crate::message_codec::MessageCodec;
use crate::message_error::MessageError;
use crate::message_plugin::MessagePlugin;
use crate::message_registry::MessageRegistry;
use crate::receive_entity_map::ReceiveEntityMap;
use crate::receive_map_view::ReceiveMapView;
use crate::remote_entity_map::RemoteEntityMap;
use crate::send_entity_map::SendEntityMap;
use crate::send_map_view::SendMapView;

impl MessageRegistry {
    pub(crate) fn deserialize<M: Message>(
        &self,
        reader: &mut Reader,
        entity_map: &ReceiveMapView<'_, '_, '_>,
    ) -> Result<M, MessageError> {
        let net_id = NetId::from_bytes(reader)?;
        let registered = self
            .get(net_id)
            .ok_or(MessageError::UnrecognizedNetId(net_id))?;
        registered.codec.read::<M>(reader, entity_map)
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Reflect)]
pub(super) struct Message1(pub f32);

/// Message where we provide our own serialization/deserialization functions
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq, Clone, Reflect)]
pub(super) struct Message3(pub Entity);

#[derive(Debug, Event, Serialize, Deserialize)]
struct EventMessage;

impl MapEntities for Message3 {
    fn map_entities<M: EntityMapper>(&mut self, entity_map: &mut M) {
        self.0 = entity_map.get_mapped(self.0);
    }
}

#[test]
#[should_panic(expected = "is already registered")]
fn a_type_registers_as_a_message_or_as_an_event_and_not_both() {
    let mut app = App::new();
    app.register_message::<EventMessage>();
    app.register_event::<EventMessage>();
}

/// A view of the pairs of `empty`, none, for a message that names no entity.
const fn unmapped(empty: &ReceiveEntityMap) -> ReceiveMapView<'_, '_, '_> {
    ReceiveMapView::Lookup {
        shared: None,
        local: empty,
    }
}

#[test]
fn a_message_round_trips() {
    let mut app = App::new();
    app.register_message::<Message1>();
    let registry = app.world().resource::<MessageRegistry>();

    let message = Message1(1.0);
    let mut writer = Writer::default();
    registry.serialize(&message, &mut writer, &SendMapView::AsIs);
    let data = writer.take_written();

    let mut reader = Reader::from(data);
    let read = registry
        .deserialize(&mut reader, &unmapped(&ReceiveEntityMap::default()))
        .unwrap();
    assert_eq!(message, read);
}

/// A client writes its entity as the server's link, which the server reads as its own, as it is
/// the link's; the server writes it as is, which the client reads back as its own.
#[test]
fn a_message_maps_its_entities_on_the_client() {
    let mut app = App::new();
    app.register_message::<Message3>().add_map_entities();
    let registry = app.world().resource::<MessageRegistry>();
    let mut server_world = World::new();
    let server = server_world.spawn_empty().id();
    let client = Entity::from_bits(77);
    let mut client_map = RemoteEntityMap::default();
    client_map.insert(server, client);

    let mut writer = Writer::default();
    let client_send = SendMapView::Lookup {
        shared: None,
        local: client_map.local_to_remote(),
    };
    registry.serialize(&Message3(client), &mut writer, &client_send);
    let mut state = server_world.query_filtered::<(), With<Replicated>>();
    let held = state.query(&server_world);
    let server_receive = ReceiveMapView::Checked {
        link: server,
        replicated: &held,
    };
    let mut reader = Reader::from(writer.take_written());
    let read = registry
        .deserialize::<Message3>(&mut reader, &server_receive)
        .unwrap();
    assert_eq!(read.0, server);

    registry.serialize(&Message3(server), &mut writer, &SendMapView::AsIs);
    let mut reader = Reader::from(writer.take_written());
    let client_receive = ReceiveMapView::Lookup {
        shared: None,
        local: client_map.remote_to_local(),
    };
    let read = registry
        .deserialize::<Message3>(&mut reader, &client_receive)
        .unwrap();
    assert_eq!(read.0, client);
}

fn sealed_hash(build: impl FnOnce(&mut App)) -> RegistryHash {
    let mut app = App::new();
    build(&mut app);
    let mut registry = app.world_mut().resource_mut::<MessageRegistry>();
    registry.seal();
    registry.hash().unwrap()
}

/// The hash holds each message's directions and whether it maps entities, and not the order of
/// the calls that set them: one direction and then the other equals both at once.
#[test]
fn directions_and_entity_mapping_enter_the_hash() {
    let to_server = sealed_hash(|app| {
        app.register_message::<Message3>()
            .add_direction(LinkDirection::ClientToServer);
    });
    let to_client = sealed_hash(|app| {
        app.register_message::<Message3>()
            .add_direction(LinkDirection::ServerToClient);
    });
    let both = sealed_hash(|app| {
        app.register_message::<Message3>()
            .add_direction(LinkDirections::BOTH);
    });
    let both_in_two = sealed_hash(|app| {
        app.register_message::<Message3>()
            .add_direction(LinkDirection::ServerToClient)
            .add_direction(LinkDirection::ClientToServer);
    });
    let mapped = sealed_hash(|app| {
        app.register_message::<Message3>()
            .add_direction(LinkDirections::BOTH)
            .add_map_entities();
    });
    let hashes = [to_server, to_client, both, mapped];
    for (i, hash) in hashes.iter().enumerate() {
        for other in &hashes[i + 1..] {
            assert_ne!(hash, other);
        }
    }
    assert_eq!(both, both_in_two);
}

/// `MessagePlugin::finish` seals the registry as it builds the message systems from it, so a
/// registration after it, or a direction added after it, panics.
#[test]
#[should_panic(expected = "the message registry takes a registration after its plugin finished")]
fn a_registration_after_the_message_plugin_finished_panics() {
    let mut app = App::new();
    app.add_plugins(MessagePlugin);
    app.finish();
    app.register_message::<Message1>();
}

#[test]
#[should_panic(expected = "the message registry takes a registration after its plugin finished")]
fn a_direction_after_the_message_plugin_finished_panics() {
    let mut app = App::new();
    app.add_plugins(MessagePlugin);
    app.register_message::<Message1>()
        .add_direction(LinkDirection::ServerToClient);
    app.finish();
    app.world_mut()
        .resource_mut::<MessageRegistry>()
        .add_direction::<Message1>(LinkDirections::BOTH);
}

/// A direction declared twice changes nothing; one declared once a link of the side it arrives at
/// exists would leave that link with no receiver, so it panics.
#[test]
#[should_panic(
    expected = "tests::Message3> declares its direction before a link of its side exists"
)]
fn a_direction_after_a_link_of_its_side_panics() {
    let mut app = App::new();
    app.register_message::<Message1>()
        .add_direction(LinkDirection::ServerToClient)
        .add_direction(LinkDirection::ServerToClient);
    app.world_mut().spawn(ClientOf);
    app.register_message::<Message3>()
        .add_direction(LinkDirection::ClientToServer);
}

/// A message that declares no direction travels nowhere, so the seal refuses it.
#[test]
#[should_panic(expected = "declares no direction it travels in")]
fn a_message_of_no_direction_fails_the_seal() {
    let mut app = App::new();
    app.add_plugins(MessagePlugin);
    app.register_message::<Message1>();
    app.finish();
}

/// A view that writes entities as they are maps nothing, so the message is not cloned; a lookup
/// view maps a clone of it.
#[test]
fn only_a_mapping_view_clones_the_message() {
    /// How many times a `Counted` was cloned.
    static CLONES: AtomicU32 = AtomicU32::new(0);

    /// A message whose clones `CLONES` counts.
    #[derive(Debug, Serialize, Deserialize)]
    struct Counted;

    impl Clone for Counted {
        fn clone(&self) -> Self {
            CLONES.fetch_add(1, Ordering::Relaxed);
            Self
        }
    }

    impl MapEntities for Counted {
        fn map_entities<E: EntityMapper>(&mut self, _: &mut E) {}
    }

    let codec = MessageCodec::<Counted>::MAPPED;
    let mut writer = Writer::default();
    (codec.write)(&Counted, &mut writer, &SendMapView::AsIs);
    assert_eq!(CLONES.load(Ordering::Relaxed), 0);
    let local = SendEntityMap::default();
    let lookup = SendMapView::Lookup {
        shared: None,
        local: &local,
    };
    (codec.write)(&Counted, &mut writer, &lookup);
    assert_eq!(CLONES.load(Ordering::Relaxed), 1);
}
