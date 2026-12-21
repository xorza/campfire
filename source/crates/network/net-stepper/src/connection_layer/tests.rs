use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use campfire_net_connection::RemoteId;
use campfire_net_connection::{ClientOf, Connected, Disconnect, Disconnected, DisconnectedReason};
use campfire_net_core::LinkDirection;
use campfire_net_core::PeerId;
use campfire_net_link::{Link, LinkOf, Linked, RemoteAddress};
use campfire_net_payload::{AppCode, OutgoingPayload, PayloadKind, PayloadToken, UnlinkReason};

use crate::connection_layer::ConnectionLayer;
use crate::stepper::Stepper;
use crate::stepper_setup::StepperSetup;

/// A client observes its server's close, as the server's endpoint goes, through the regular
/// Link -> Connection lifecycle and becomes Disconnected with the endpoint's code.
#[test]
fn a_peer_disconnect_disconnects_the_client() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
    let client = stepper.client(0);
    assert!(client.contains::<Linked>());
    assert!(client.contains::<Connected>());
    assert!(!client.contains::<Disconnected>());

    stepper.stop_server();
    stepper.frame_step(2);

    let client = stepper.client(0);
    assert!(!client.contains::<Linked>());
    assert!(!client.contains::<Connected>());
    assert_eq!(
        client
            .get::<Disconnected>()
            .map(|disconnected| &disconnected.reason),
        Some(&DisconnectedReason::LinkFailed(UnlinkReason::ClosedByPeer(
            AppCode::DROPPED
        )))
    );
}

/// The server's endpoint spawns a link for each client at its first packet. Each reaches
/// `Linked + Connected + ClientOf`, and each names its peer by its own entity, whatever address
/// it came from.
#[test]
fn each_server_link_reaches_connected_with_a_peer_of_its_own() {
    let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::with_plain_clients(2));
    let world = stepper.server_world_mut();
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
/// the pass of the next, so the count takes both frames; a frame on, the client is
/// disconnected: as it requested, or as its peer closed.
#[test]
fn a_disconnect_lets_the_frames_payload_leave_first() {
    let directions = [LinkDirection::ClientToServer, LinkDirection::ServerToClient];
    for direction in directions {
        for (payloads, datagrams) in [(1, 2), (0, 1)] {
            let mut stepper = Stepper::new(ConnectionLayer, StepperSetup::single());
            // Past each end's delayed acknowledgement, so the frame of the disconnect sends
            // nothing else.
            stepper.frame_step(10);
            let mut sender = match direction {
                LinkDirection::ClientToServer => stepper.client_mut(0),
                LinkDirection::ServerToClient => stepper.client_of_mut(0),
            };
            for token in 0..payloads {
                sender.get_mut::<Link>().unwrap().packet_session.send(
                    PayloadToken(token),
                    PayloadKind::new(1),
                    OutgoingPayload::buffer(b"last"),
                );
            }
            let sender = sender.id();
            let world = match direction {
                LinkDirection::ClientToServer => stepper.client_world_mut(0),
                LinkDirection::ServerToClient => stepper.server_world_mut(),
            };
            world.trigger(Disconnect::from(sender));
            let wire = stepper.client_link(0);
            let before = stepper.network().counts(wire, direction).sent;
            // What the peer's link read, taken frame by frame while the link stands: the
            // payload reaches it before its end, though one pass read both.
            let receiver = match direction {
                LinkDirection::ClientToServer => stepper.client_of(0).id(),
                LinkDirection::ServerToClient => stepper.client(0).id(),
            };
            let mut read = Vec::new();
            let mut frame = |stepper: &mut Stepper<ConnectionLayer>| {
                stepper.frame_step(1);
                let world = match direction {
                    LinkDirection::ClientToServer => stepper.server_world_mut(),
                    LinkDirection::ServerToClient => stepper.client_world_mut(0),
                };
                if let Some(mut link) = world.get_mut::<Link>(receiver) {
                    let queues = &mut link.packet_session;
                    let opened = core::iter::from_fn(|| queues.pop_opened());
                    read.extend(opened.map(|opened| opened.payload.to_vec()));
                }
            };
            frame(&mut stepper);
            frame(&mut stepper);
            assert_eq!(
                stepper.network().counts(wire, direction).sent - before,
                datagrams,
                "{direction:?} with {payloads} payloads"
            );
            frame(&mut stepper);
            let sent: Vec<Vec<u8>> = (0..payloads).map(|_| b"last".to_vec()).collect();
            assert_eq!(read, sent, "{direction:?}");
            assert_eq!(
                stepper
                    .client(0)
                    .get::<Disconnected>()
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
