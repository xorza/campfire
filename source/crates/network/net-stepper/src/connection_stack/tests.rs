use core::time::Duration;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use bevy_time::TimeUpdateStrategy;
use campfire_net_connection::RemoteId;
use campfire_net_connection::{
    Client, ClientOf, Connect, Connected, Disconnect, Disconnected, DisconnectedReason, Start,
};
use campfire_net_core::Instant;
use campfire_net_core::LinkDirection;
use campfire_net_core::PeerId;
use campfire_net_core::TimeSource;
use campfire_net_emulator::{DuplexModel, EmulatedLinkId, EmulatedNetwork, StreamSeed};
use campfire_net_endpoint::Endpoint;
use campfire_net_link::{Link, LinkOf, Linked, RemoteAddress, Server};
use campfire_net_packets::{EndpointPieces, EndpointSetup};
use campfire_net_payload::{AppCode, OutgoingPayload, PayloadKind, PayloadToken, UnlinkReason};
use campfire_net_timeline::{Clock, ClockSource};

use super::*;

/// One app with a server's plain endpoint and its clients', stepped by hand on the
/// network's wire time.
struct Harness {
    app: App,
    network: EmulatedNetwork,
    server: Entity,
    /// The wire of each client, in the order they connected.
    wires: Vec<EmulatedLinkId>,
    now: Duration,
}

impl Harness {
    const FRAME: Duration = Duration::from_millis(10);

    fn new() -> Self {
        let mut app = App::new();
        app.insert_resource(Clock::new(ClockSource::Frame));
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Self::FRAME));
        app.add_plugins((
            TimePlugin,
            ClockPlugin,
            LinkPlugin,
            PacketSessionLinkPlugin,
            EndpointPlugin::<EmulatedWires>::default(),
            ConnectionPlugins,
            ClientPlugin,
            ServerPlugin,
        ));
        let server = app
            .world_mut()
            .spawn((
                Server,
                Endpoint::from(EndpointPieces::plain_server(EndpointSetup::default())),
            ))
            .id();
        app.world_mut().trigger(Start { entity: server });
        Self {
            app,
            network: EmulatedNetwork::new(TimeSource::Driven),
            server,
            wires: Vec::new(),
            now: Duration::ZERO,
        }
    }

    /// A client on a wire of its own to the server, which connects.
    fn connect_client(&mut self) -> Entity {
        let pair = self
            .network
            .pair(DuplexModel::default(), StreamSeed::new(0));
        self.wires.push(pair.client.link());
        self.app
            .world()
            .get::<Endpoint<EmulatedWires>>(self.server)
            .unwrap()
            .handle()
            .add(pair.server);
        let client = self
            .app
            .world_mut()
            .spawn((
                Client,
                Link::default(),
                Endpoint::from(EndpointPieces::plain_client(
                    pair.client,
                    EndpointSetup::default(),
                )),
            ))
            .id();
        self.app.world_mut().trigger(Connect { entity: client });
        client
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.network.set_time(Instant::from_elapsed(self.now));
            self.app.update();
            self.now += Self::FRAME;
        }
    }
}

/// A client observes its server's close, as the server's endpoint goes, through the regular
/// Link -> Connection lifecycle and becomes Disconnected with the endpoint's code.
#[test]
fn a_peer_disconnect_disconnects_the_client() {
    let mut harness = Harness::new();
    let client = harness.connect_client();
    harness.frames(3);

    let world = harness.app.world();
    assert!(world.get::<Linked>(client).is_some());
    assert!(world.get::<Connected>(client).is_some());
    assert!(world.get::<Disconnected>(client).is_none());

    harness.app.world_mut().despawn(harness.server);
    harness.frames(2);

    let world = harness.app.world();
    assert!(world.get::<Linked>(client).is_none());
    assert!(world.get::<Connected>(client).is_none());
    assert_eq!(
        world
            .get::<Disconnected>(client)
            .map(|disconnected| &disconnected.reason),
        Some(&DisconnectedReason::LinkFailed(UnlinkReason::ClosedByPeer(
            AppCode::DROPPED
        )))
    );
}

/// The server's endpoint spawns a link for each client at its first packet. Each reaches
/// `Linked + Connected + ClientOf`, so downstream `On<Insert<(Transport, ClientOf)>>` channel
/// observers fire, and each names its peer by its own entity, whatever address it came from.
#[test]
fn each_server_link_reaches_connected_with_a_peer_of_its_own() {
    let mut harness = Harness::new();
    harness.connect_client();
    harness.connect_client();
    harness.frames(3);

    let world = harness.app.world_mut();
    let mut links = world.query_filtered::<Entity, With<LinkOf>>();
    let links: Vec<_> = links.iter(world).collect();
    let [first, second] = links[..] else {
        panic!("the server holds two links: {links:?}");
    };
    let addresses = [first, second].map(|link| {
        assert!(world.get::<Linked>(link).is_some(), "Linked");
        assert!(world.get::<Connected>(link).is_some(), "Connected");
        assert!(world.get::<ClientOf>(link).is_some(), "ClientOf");
        assert_eq!(
            world.get::<RemoteId>(link),
            Some(&RemoteId(PeerId::Entity(link.to_bits())))
        );
        world.get::<RemoteAddress>(link).unwrap().0
    });
    assert_ne!(addresses[0], addresses[1]);
}

/// A `Disconnect` takes a connection down after its frame's send, from either side: a payload
/// its link queued in the frame of the disconnect leaves in a datagram of its own before the one
/// that closes the link, so the end puts two datagrams on the wire, and with no payload the
/// close alone. A client's close leaves in the frame of the disconnect and a server's link's in
/// the pass of the next, so the count takes both frames, by whose end the client is
/// disconnected: as it requested, or as its peer closed.
#[test]
fn a_disconnect_lets_the_frames_payload_leave_first() {
    let directions = [LinkDirection::ClientToServer, LinkDirection::ServerToClient];
    for direction in directions {
        for (payloads, datagrams) in [(1, 2), (0, 1)] {
            let mut harness = Harness::new();
            let client = harness.connect_client();
            // Past each end's delayed acknowledgement, so the frame of the disconnect sends
            // nothing else.
            harness.frames(10);
            let world = harness.app.world_mut();
            let link = world
                .query_filtered::<Entity, With<LinkOf>>()
                .single(world)
                .unwrap();
            let sender = match direction {
                LinkDirection::ClientToServer => client,
                LinkDirection::ServerToClient => link,
            };
            for token in 0..payloads {
                world.get_mut::<Link>(sender).unwrap().packet_session.send(
                    PayloadToken(token),
                    PayloadKind::new(1),
                    OutgoingPayload::buffer(b"last"),
                );
            }
            world.trigger(Disconnect::from(sender));
            let wire = harness.wires[0];
            let before = harness.network.counts(wire, direction).sent;
            harness.frames(2);
            assert_eq!(
                harness.network.counts(wire, direction).sent - before,
                datagrams,
                "{direction:?} with {payloads} payloads"
            );
            assert_eq!(
                harness
                    .app
                    .world()
                    .get::<Disconnected>(client)
                    .map(|disconnected| disconnected.reason),
                Some(match direction {
                    LinkDirection::ClientToServer => {
                        DisconnectedReason::UserRequested(AppCode::ENDED)
                    }
                    LinkDirection::ServerToClient =>
                        DisconnectedReason::LinkFailed(UnlinkReason::ClosedByPeer(AppCode::ENDED)),
                }),
                "{direction:?}"
            );
        }
    }
}
