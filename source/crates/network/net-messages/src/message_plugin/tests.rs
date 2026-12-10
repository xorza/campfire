use bevy_app::{App, Update};
use bevy_ecs::entity::{Entity, EntityIndexSet};
use bevy_ecs::observer::On;
use bevy_ecs::query::With;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Query, Res, ResMut};
use bevy_replicon::shared::replication::Replicated;
use campfire_net_bytes::{ToBytes, Writer};
use campfire_net_channels::{ChannelTypeId, MessageId, fragment_len};
use campfire_net_connection::{Connected, Disconnect, NetworkingState};
use campfire_net_core::NetId;
use campfire_net_link::{Link, Unlink};
use campfire_net_payload::UnlinkReason;
use campfire_net_stepper::{ClientKind, Stepper, StepperSetup};
use campfire_net_transport::internals::{Channel1, ChannelOrderedReliable};
use campfire_net_transport::{ChannelRegistry, Transport};

use crate::fixtures::messages_layer::MessagesStack;
use crate::fixtures::protocol::{
    ClientMessage, EntityMessage, SeqMessage, StringEvent, StringMessage,
};
use crate::fixtures::received_messages::ReceivedMessages;
use crate::link_entities::LinkEntities;
use crate::message_receiver::MessageReceiver;
use crate::message_registry::MessageRegistry;
use crate::message_sender::MessageSender;
use crate::messages_unread::MessagesUnread;
use crate::remote_event::RemoteEvent;
use crate::send_map_view::SendMapView;

/// The reasons an app's links were unlinked for, in order.
#[derive(Debug, Resource, Default)]
struct Unlinks(Vec<UnlinkReason>);

/// A peer's message that breaks the protocol unlinks it as `ProtocolViolation`, and delivers
/// nothing: one against its registered direction, here a message only a client sends that a
/// server's link staged past its sender; one of a net id the registry lacks; and one whose bytes
/// end before its data does.
#[test]
fn a_message_that_breaks_the_protocol_unlinks_its_peer() {
    type Case = (&'static str, fn(&MessageRegistry, &mut Writer), usize);
    // Each case writes a message, and cuts some of its last bytes.
    let cases: [Case; 3] = [
        (
            "against its direction",
            |registry, writer| {
                let message = ClientMessage("up".to_string());
                registry.serialize(&message, writer, &SendMapView::AsIs);
            },
            0,
        ),
        (
            "an unknown net id",
            |registry, writer| {
                let count = u16::try_from(registry.messages().count()).unwrap();
                NetId::new(count).to_bytes(writer);
            },
            0,
        ),
        (
            "cut short",
            |registry, writer| {
                let message = StringMessage("whole".to_string());
                registry.serialize(&message, writer, &SendMapView::AsIs);
            },
            1,
        ),
    ];
    for (case, write, cut) in cases {
        let mut stepper = Stepper::new(MessagesStack::default(), StepperSetup::single());
        ReceivedMessages::<StringMessage>::collect_in(stepper.client_app_mut(0));
        let client = stepper.client_app_mut(0);
        client.init_resource::<Unlinks>();
        client.add_observer(
            |unlink: On<'_, '_, Unlink>, mut unlinks: ResMut<'_, Unlinks>| {
                unlinks.0.push(unlink.reason);
            },
        );
        let server = stepper.server_world();
        let mut writer = Writer::default();
        write(server.resource::<MessageRegistry>(), &mut writer);
        let bytes = writer.take_written();
        let bytes = bytes.slice(..bytes.len() - cut);
        let channel = server
            .resource::<ChannelRegistry>()
            .net_id(ChannelTypeId::of::<Channel1>())
            .unwrap();
        let mut link = stepper.client_of_mut(0);
        let mut transport = link.get_mut::<Transport>().unwrap();
        transport.send(channel, bytes, 1.0);
        stepper.frame_step(2);

        let world = stepper.client_world(0);
        assert_eq!(
            world.resource::<Unlinks>().0,
            [UnlinkReason::ProtocolViolation],
            "{case}"
        );
        let received = &world.resource::<ReceivedMessages<StringMessage>>().0;
        assert_eq!(received, &[], "{case}");
    }
}

/// A message no system reads is dropped at its frame's end, and the drop logs its type.
#[test]
fn an_unread_message_is_dropped_at_the_frame_end() {
    let mut stepper = Stepper::new(MessagesStack::default(), StepperSetup::single());
    let link = stepper.client_of_entity(0);
    let unread = StringMessage("unread".to_string());
    MessageSender::send_in::<_, Channel1>(stepper.server_world_mut(), link, unread);
    stepper.frame_step(2);

    let receiver = stepper.client(0).get::<MessageReceiver<StringMessage>>();
    assert_eq!(receiver.unwrap().len(), 0);
    let message_type = core::any::type_name::<StringMessage>().to_string();
    assert_eq!(
        stepper.log_check().take::<MessagesUnread>(),
        [MessagesUnread { message_type }]
    );
}

/// What a client read of the messages of two types, in the order its systems read them: each
/// one's text or number, the tick it was sent at, and the id its channel gave it.
#[derive(Debug, Resource, Default)]
struct Arrived(Vec<(String, u32, Option<MessageId>)>);

impl Arrived {
    fn collect_in(app: &mut App) {
        app.init_resource::<Self>()
            .add_systems(Update, Self::collect);
    }

    fn collect(
        mut strings: Query<'_, '_, &mut MessageReceiver<StringMessage>>,
        mut numbered: Query<'_, '_, &mut MessageReceiver<SeqMessage>>,
        mut arrived: ResMut<'_, Self>,
    ) {
        for mut receiver in &mut strings {
            arrived
                .0
                .extend(receiver.receive_with_tick().map(|message| {
                    let header = message.header;
                    (message.data.0, header.remote_tick.get(), header.message_id)
                }));
        }
        for mut receiver in &mut numbered {
            arrived
                .0
                .extend(receiver.receive_with_tick().map(|message| {
                    let header = message.header;
                    let number = message.data.seq.to_string();
                    (number, header.remote_tick.get(), header.message_id)
                }));
        }
    }
}

/// A message carries the tick its sender flushed it at, the server's as its first frame after
/// the send ends.
#[test]
fn a_message_carries_the_tick_its_sender_sent_it_at() {
    let mut stepper = Stepper::new(MessagesStack::default(), StepperSetup::single());
    Arrived::collect_in(stepper.client_app_mut(0));
    let link = stepper.client_of_entity(0);
    let hello = StringMessage("hello".to_string());
    MessageSender::send_in::<_, Channel1>(stepper.server_world_mut(), link, hello);
    stepper.frame_step(1);
    let sent_at = stepper.server_tick();
    stepper.frame_step(1);
    let arrived = &stepper.client_world(0).resource::<Arrived>().0;
    assert_eq!(arrived, &[("hello".to_string(), sent_at.get(), None)]);
}

/// What one ordered channel carries in one frame arrives in the order of the calls
/// (11-net-stack/transport.md, One send route, at the call): messages of two types and an event,
/// sent to one link and to several, which were two routes once, take the channel's ids in call
/// order, and the events trigger in it.
#[test]
fn one_ordered_channel_carries_a_frames_sends_in_call_order() {
    /// The events a client took, in order.
    #[derive(Debug, Resource, Default)]
    struct Events(Vec<String>);

    let mut stepper = Stepper::new(
        MessagesStack::default(),
        StepperSetup::with_plain_clients(2),
    );
    for client in 0..2 {
        let app = stepper.client_app_mut(client);
        Arrived::collect_in(app);
        app.init_resource::<Events>();
        app.add_observer(
            |event: On<'_, '_, RemoteEvent<StringEvent>>, mut events: ResMut<'_, Events>| {
                events.0.push(event.event.0.clone());
            },
        );
    }
    let first = stepper.client_of_entity(0);
    let both = EntityIndexSet::from_iter([first, stepper.client_of_entity(1)]);
    let system =
        stepper
            .server_app_mut()
            .register_system(move |mut sender: MessageSender<'_, '_>| {
                let text = |text: &str| StringMessage(text.to_string());
                let numbered = SeqMessage {
                    channel: 4,
                    seq: 7,
                    padding: Vec::new(),
                };
                sender.send::<_, ChannelOrderedReliable>(&text("first"), [first]);
                sender.send::<_, ChannelOrderedReliable>(&StringEvent("second".to_string()), &both);
                sender.send::<_, ChannelOrderedReliable>(&numbered, [first]);
                sender.send::<_, ChannelOrderedReliable>(&StringEvent("fourth".to_string()), &both);
                sender.send::<_, ChannelOrderedReliable>(&text("fifth"), &both);
            });
    stepper.server_world_mut().run_system(system).unwrap();
    stepper.frame_step(1);
    let sent_at = stepper.server_tick().get();
    stepper.frame_step(1);

    // Client 0 took all five, so its ids run from the channel's first: the strings read before
    // the numbered one, each with the id of its place among the calls.
    let world = stepper.client_world(0);
    let start = MessageId::default();
    let id = |place: i16| Some(start + place);
    assert_eq!(
        world.resource::<Arrived>().0,
        [
            ("first".to_string(), sent_at, id(0)),
            ("fifth".to_string(), sent_at, id(4)),
            ("7".to_string(), sent_at, id(2)),
        ]
    );
    assert_eq!(world.resource::<Events>().0, ["second", "fourth"]);
    // Client 1 took the three sent to both.
    let world = stepper.client_world(1);
    assert_eq!(
        world.resource::<Arrived>().0,
        [("fifth".to_string(), sent_at, id(2))]
    );
    assert_eq!(world.resource::<Events>().0, ["second", "fourth"]);
}

/// A message sent to a link in the frame of its `Disconnect` leaves before the close, as the
/// call staged it in the link's transport, which the frame's send takes first: from a server's
/// link and from a client alike.
#[test]
fn a_message_sent_in_the_frame_of_its_links_disconnect_arrives() {
    let last = StringMessage("last".to_string());
    for from_server in [true, false] {
        let mut stepper = Stepper::new(
            MessagesStack::default(),
            StepperSetup::with_plain_clients(1),
        );
        let (client, link) = (stepper.client_entity(0), stepper.client_of_entity(0));
        ReceivedMessages::<StringMessage>::collect_in(stepper.server_app_mut());
        ReceivedMessages::<StringMessage>::collect_in(stepper.client_app_mut(0));
        let (world, from) = if from_server {
            (stepper.server_world_mut(), link)
        } else {
            (stepper.client_world_mut(0), client)
        };
        MessageSender::send_in::<_, ChannelOrderedReliable>(world, from, last.clone());
        let transport = world.get::<Transport>(from).unwrap();
        let staged = world
            .resource::<MessageRegistry>()
            .staged::<StringMessage>(transport);
        assert_eq!(staged, 1, "from the server: {from_server}");
        world.trigger(Disconnect::from(from));
        stepper.frame_step(3);
        let (world, to) = if from_server {
            (stepper.client_world(0), client)
        } else {
            (stepper.server_world(), link)
        };
        let received = &world.resource::<ReceivedMessages<StringMessage>>().0;
        assert_eq!(
            received,
            &[(to, last.clone())],
            "from the server: {from_server}"
        );
    }
}

/// A direction gives each link of the side it arrives at the receiver of its message, with the
/// link, and the other side none; an event has no receiver.
#[test]
fn a_direction_adds_the_receivers() {
    let stepper = Stepper::new(MessagesStack::default(), StepperSetup::single());
    let (client, link) = (stepper.client(0), stepper.client_of(0));
    assert!(client.contains::<MessageReceiver<StringMessage>>());
    assert!(link.contains::<MessageReceiver<StringMessage>>());
    assert!(!client.contains::<MessageReceiver<ClientMessage>>());
    assert!(link.contains::<MessageReceiver<ClientMessage>>());
    assert!(!client.contains::<MessageReceiver<StringEvent>>());
    assert!(!link.contains::<MessageReceiver<StringEvent>>());
}

/// A link whose connection ended forgets the pairs of its entities, which its next names again.
#[test]
fn a_disconnect_forgets_the_links_pairs() {
    let mut stepper = Stepper::new(
        MessagesStack::default(),
        StepperSetup::with_plain_clients(1),
    );
    let (client, server) = (stepper.client_entity(0), stepper.client_of_entity(0));
    let mut link = stepper.client_mut(0);
    link.get_mut::<LinkEntities>()
        .unwrap()
        .insert(server, client);
    let pairs = |stepper: &Stepper<MessagesStack>| {
        let link = stepper.client(0);
        link.get::<LinkEntities>().unwrap().local_of(server)
    };
    assert_eq!(pairs(&stepper), Some(client));
    stepper.disconnect(0);
    assert_eq!(pairs(&stepper), None);
}

/// The two kinds of remote client a stepper's server takes.
const KINDS: [ClientKind; 2] = [ClientKind::Plain, ClientKind::Udp];

/// A message crosses from the client to the server, and from the server to the client, for each
/// kind of remote client.
#[test]
fn messages_cross_both_ways_for_each_client_kind() {
    for kind in KINDS {
        let mut stepper = Stepper::new(
            MessagesStack::default(),
            StepperSetup::with_clients(kind, 1),
        );
        let (client, server) = (stepper.client_entity(0), stepper.client_of_entity(0));
        ReceivedMessages::<StringMessage>::collect_in(stepper.server_app_mut());
        ReceivedMessages::<StringMessage>::collect_in(stepper.client_app_mut(0));

        let hello = StringMessage("Hello".to_string());
        MessageSender::send_in::<_, Channel1>(stepper.client_world_mut(0), client, hello.clone());
        stepper.frame_step(2);
        let received = core::mem::take(
            &mut stepper
                .server_world_mut()
                .resource_mut::<ReceivedMessages<StringMessage>>()
                .0,
        );
        assert_eq!(received, [(server, hello)], "{kind:?}");

        // A message of one byte past two fragments of its packet session's largest payload
        // crosses whole in three fragments.
        let max_payload = stepper
            .client(0)
            .get::<Link>()
            .unwrap()
            .packet_session
            .max_payload();
        let fragment = fragment_len(max_payload);
        let long = StringMessage("ab".repeat(fragment) + "c");
        MessageSender::send_in::<_, Channel1>(stepper.client_world_mut(0), client, long.clone());
        stepper.frame_step(2);
        let received = core::mem::take(
            &mut stepper
                .server_world_mut()
                .resource_mut::<ReceivedMessages<StringMessage>>()
                .0,
        );
        assert_eq!(received, [(server, long)], "{kind:?}");

        let world = StringMessage("World".to_string());
        MessageSender::send_in::<_, Channel1>(stepper.server_world_mut(), server, world.clone());
        stepper.frame_step(2);
        let received = &stepper
            .client_world(0)
            .resource::<ReceivedMessages<StringMessage>>()
            .0;
        assert_eq!(received, &[(client, world)], "{kind:?}");
    }
}

/// A message a server sends on a reliable channel in the frame its link connects reaches the
/// client, once, for each kind of remote client: the link's send gate holds it until the
/// protocol check passed, and the client reads what arrives from the frame it is linked. So a
/// server that greets a new link, as a session offers its terms, sends its word once.
#[test]
fn a_message_sent_as_its_link_connects_arrives_once() {
    use bevy_app::Update;
    use campfire_net_connection::ClientOf;
    use campfire_net_stepper::Init;
    use campfire_net_transport::internals::ChannelOrderedReliable;

    /// The links the server greeted, in the order they connected.
    #[derive(Resource, Debug, Default)]
    struct Greeted(Vec<Entity>);

    for kind in KINDS {
        let setup = StepperSetup {
            init: Init::Deferred,
            ..StepperSetup::with_clients(kind, 1)
        };
        let mut stepper = Stepper::new(MessagesStack::default(), setup);
        ReceivedMessages::<StringMessage>::collect_in(stepper.client_app_mut(0));
        let server = stepper.server_app_mut();
        server.init_resource::<Greeted>();
        server.add_systems(
            Update,
            |links: Query<'_, '_, Entity, (With<Connected>, With<ClientOf>)>,
             mut greeted: ResMut<'_, Greeted>,
             mut sender: MessageSender<'_, '_>| {
                for link in &links {
                    if !greeted.0.contains(&link) {
                        greeted.0.push(link);
                        let hello = StringMessage("Hello".to_string());
                        sender.send::<_, ChannelOrderedReliable>(&hello, [link]);
                    }
                }
            },
        );
        stepper.init();
        stepper.frame_step(10);
        let link = stepper.client_of_entity(0);
        let client = stepper.client_entity(0);
        assert_eq!(
            stepper.server_world().resource::<Greeted>().0,
            [link],
            "{kind:?}"
        );
        let received = &stepper
            .client_world(0)
            .resource::<ReceivedMessages<StringMessage>>()
            .0;
        let hello = StringMessage("Hello".to_string());
        assert_eq!(received, &[(client, hello)], "{kind:?}");
    }
}

/// Only a client maps the entities a message names: the client writes its entities as the
/// server's, and the server reads and writes its own, which the client reads back as its own. The
/// server accepts from the client only an entity it replicates or the link's own, so a stale or
/// forged one, here the server-only entity, is the placeholder; an entity that the client cannot
/// map goes as the placeholder each way.
#[test]
fn only_a_client_maps_the_entities_a_message_names() {
    for kind in KINDS {
        let mut stepper = Stepper::new(
            MessagesStack::default(),
            StepperSetup::with_clients(kind, 1),
        );
        let (client, server) = (stepper.client_entity(0), stepper.client_of_entity(0));
        let replicated = stepper.server_world_mut().spawn(Replicated).id();
        let server_only_systems = stepper.server_world_mut().spawn_empty().id();
        let unmapped = stepper.server_world_mut().spawn_empty().id();
        let mut spawn = || stepper.client_world_mut(0).spawn_empty().id();
        let (copy, stale, client_only) = (spawn(), spawn(), spawn());
        ReceivedMessages::<EntityMessage>::collect_in(stepper.server_app_mut());
        ReceivedMessages::<EntityMessage>::collect_in(stepper.client_app_mut(0));
        let mut link = stepper.client_mut(0);
        let mut pairs = link.get_mut::<LinkEntities>().unwrap();
        pairs.insert(server, client);
        pairs.insert(replicated, copy);
        pairs.insert(server_only_systems, stale);
        let client_sends = [client, copy, stale, client_only];
        let server_reads = vec![server, replicated, Entity::PLACEHOLDER, Entity::PLACEHOLDER];
        let server_sends = [server, replicated, server_only_systems, unmapped];
        let client_reads = vec![client, copy, stale, Entity::PLACEHOLDER];

        for entity in client_sends {
            let named = EntityMessage(entity);
            MessageSender::send_in::<_, Channel1>(stepper.client_world_mut(0), client, named);
        }
        stepper.frame_step(2);
        // `Channel1` keeps no order.
        let read = |received: &[(Entity, EntityMessage)]| {
            let mut entities: Vec<_> = received.iter().map(|(_, message)| message.0).collect();
            entities.sort();
            entities
        };
        let sorted = |mut entities: Vec<Entity>| {
            entities.sort();
            entities
        };
        let server_world = stepper.server_world();
        assert_eq!(
            read(&server_world.resource::<ReceivedMessages<EntityMessage>>().0),
            sorted(server_reads),
            "{kind:?}"
        );

        for entity in server_sends {
            let named = EntityMessage(entity);
            MessageSender::send_in::<_, Channel1>(stepper.server_world_mut(), server, named);
        }
        stepper.frame_step(2);
        let received = &stepper
            .client_world(0)
            .resource::<ReceivedMessages<EntityMessage>>()
            .0;
        assert_eq!(read(received), sorted(client_reads), "{kind:?}");
    }
}

#[derive(Debug, Resource, Default)]
struct ReceivedEvents(Vec<(Entity, StringEvent)>);

fn collect_events(
    trigger: On<'_, '_, RemoteEvent<StringEvent>>,
    networking: Res<'_, NetworkingState>,
    mut received: ResMut<'_, ReceivedEvents>,
) {
    let from = *networking.peer_map.get(&trigger.from).unwrap();
    received.0.push((from, trigger.event.clone()));
}

/// An event a client triggers reaches the server as from that client's link, for each kind.
#[test]
fn events_reach_the_server_for_each_client_kind() {
    for kind in KINDS {
        let mut stepper = Stepper::new(
            MessagesStack::default(),
            StepperSetup::with_clients(kind, 1),
        );
        let (client, server) = (stepper.client_entity(0), stepper.client_of_entity(0));
        stepper
            .server_app_mut()
            .init_resource::<ReceivedEvents>()
            .add_observer(collect_events);

        let hello = StringEvent("Hello".to_string());
        MessageSender::send_in::<_, Channel1>(stepper.client_world_mut(0), client, hello.clone());
        stepper.frame_step(2);
        let received = &stepper.server_world().resource::<ReceivedEvents>().0;
        assert_eq!(received, &[(server, hello)], "{kind:?}");
    }
}
