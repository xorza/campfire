use core::num::NonZeroU16;
use core::time::Duration;

use campfire_net_channels::ChannelMode;

use super::*;

#[derive(Debug)]
struct Chat;
impl Channel for Chat {}

fn hash_with(setup: ChannelSetup) -> RegistryHash {
    let mut registry = ChannelRegistry::default();
    registry.register_channel::<Chat>(setup);
    registry.seal();
    registry.hash().unwrap()
}

/// What the wire depends on of a channel's setup enters the hash, its mode, its largest message
/// and its count of messages, so peers that differ in them fail the protocol check; what its
/// sender alone reads, its send interval, its priority and its retry, does not, and peers that
/// differ in them link.
#[test]
fn what_the_wire_depends_on_enters_the_hash() {
    let base = ChannelSetup::default();
    let on_the_wire = [
        ChannelSetup {
            mode: ChannelMode::SequencedUnreliable,
            ..base
        },
        ChannelSetup {
            mode: ChannelMode::UnorderedReliable,
            ..base
        },
        ChannelSetup {
            mode: ChannelMode::OrderedReliable,
            ..base
        },
        ChannelSetup {
            mode: ChannelMode::SequencedReliable,
            ..base
        },
        ChannelSetup {
            max_message_len: base.max_message_len - 1,
            ..base
        },
        ChannelSetup {
            max_messages: NonZeroU16::new(base.max_messages.get() - 1).unwrap(),
            ..base
        },
    ];
    let hashes = core::iter::once(base)
        .chain(on_the_wire)
        .map(hash_with)
        .collect::<Vec<_>>();
    for (i, hash) in hashes.iter().enumerate() {
        for other in &hashes[i + 1..] {
            assert_ne!(hash, other);
        }
    }
    let the_senders = ChannelSetup {
        send_frequency: Duration::from_millis(50),
        priority: 2.0,
        retry_unsent_messages: false,
        ..base
    };
    assert_eq!(hashes[0], hash_with(the_senders));
}

/// A channel's directions enter the hash, and not the order of the calls that set them.
#[test]
fn directions_enter_the_hash() {
    let hash = |directions: &[LinkDirections]| {
        let mut registry = ChannelRegistry::default();
        registry.register_channel::<Chat>(ChannelSetup::default());
        for &direction in directions {
            registry.add_direction::<Chat>(direction, ChannelGate::Open);
        }
        registry.seal();
        registry.hash().unwrap()
    };
    let to_client = LinkDirections::from(LinkDirection::ServerToClient);
    let to_server = LinkDirections::from(LinkDirection::ClientToServer);
    assert_ne!(hash(&[]), hash(&[to_client]));
    assert_ne!(hash(&[to_client]), hash(&[LinkDirections::BOTH]));
    assert_eq!(hash(&[to_client, to_server]), hash(&[LinkDirections::BOTH]));
}

/// Whether a gate holds a channel's receiver back enters the hash, as a peer that sends at once
/// on a channel its peer has not opened breaks the protocol.
#[test]
fn a_gate_enters_the_hash() {
    let hash = |gate| {
        let mut registry = ChannelRegistry::default();
        registry.register_channel::<Chat>(ChannelSetup::default());
        registry.add_direction::<Chat>(LinkDirection::ClientToServer.into(), gate);
        registry.seal();
        registry.hash().unwrap()
    };
    let gated = hash(ChannelGate::After(TypeId::of::<Chat>()));
    assert_ne!(hash(ChannelGate::Open), gated);
    assert_eq!(hash(ChannelGate::After(TypeId::of::<u8>())), gated);
}

/// An ordered channel of the default setup, one of each `N`.
#[derive(Debug)]
struct Ordered<const N: u8>;
impl<const N: u8> Channel for Ordered<N> {}

const ORDERED: ChannelSetup = ChannelSetup {
    mode: ChannelMode::OrderedReliable,
    send_frequency: Duration::ZERO,
    priority: 1.0,
    retry_unsent_messages: true,
    max_message_len: 512 * 1024,
    max_messages: NonZeroU16::new(1024).unwrap(),
};

/// What a peer can make a link hold is the budget and a partial for each ordered channel the
/// link receives on, on the side that receives the more: a server's link, which receives the
/// check's channel and an ordered channel of 512 KiB, against a client's, which receives the
/// check's and one of 100 bytes; an unordered channel adds nothing. It is what the server
/// link's `Channels` gives.
#[test]
fn a_link_holds_its_budget_and_the_partials_of_the_side_that_receives_more() {
    let to_server = LinkDirection::ClientToServer;
    let to_client = LinkDirection::ServerToClient;
    let small = ChannelSetup {
        max_message_len: 100,
        ..ORDERED
    };
    let mut registry = ChannelRegistry::default();
    registry.register_channel::<Ordered<0>>(ORDERED);
    registry.add_direction::<Ordered<0>>(to_server.into(), ChannelGate::Open);
    registry.register_channel::<Ordered<1>>(small);
    registry.add_direction::<Ordered<1>>(to_client.into(), ChannelGate::Open);
    registry.register_channel::<Chat>(ChannelSetup::default());
    registry.add_direction::<Chat>(LinkDirections::BOTH, ChannelGate::Open);

    let held_max = |direction| {
        let mut channels = Channels::default();
        for channel in registry.channels() {
            if channel.directions.contains(direction) {
                channels.open_receive(
                    channel.type_id,
                    channel.name,
                    channel.setup,
                    channel.id,
                    channel.reader,
                );
            }
        }
        channels.held_max()
    };
    let [server, client] = [held_max(to_server), held_max(to_client)];
    assert_eq!(server - client, 512 * 1024 + 256 * 8 - (100 + 2 * 8));
    assert_eq!(registry.held_max(), server);
    registry.seal();
}

/// A registry whose links could hold more than 4 MiB fails the seal: five ordered channels of
/// 512 KiB one way seal, and a sixth does not.
#[test]
#[should_panic(expected = "past 4194304")]
fn a_registry_whose_links_could_hold_too_much_fails_the_seal() {
    fn add<const N: u8>(registry: &mut ChannelRegistry) {
        registry.register_channel::<Ordered<N>>(ORDERED);
        registry
            .add_direction::<Ordered<N>>(LinkDirection::ClientToServer.into(), ChannelGate::Open);
    }
    let five = || {
        let mut registry = ChannelRegistry::default();
        add::<0>(&mut registry);
        add::<1>(&mut registry);
        add::<2>(&mut registry);
        add::<3>(&mut registry);
        add::<4>(&mut registry);
        registry
    };
    five().seal();
    let mut registry = five();
    add::<5>(&mut registry);
    registry.seal();
}

/// A channel is the message layer's to read until its own layer takes it; the reader stays out
/// of the hash, as it changes no byte between peers.
#[test]
fn a_channel_is_read_by_messages_until_its_owner_takes_it() {
    let mut registry = ChannelRegistry::default();
    let chat = ChannelTypeId::of::<Chat>();
    assert_eq!(registry.reader(chat), None);
    registry.register_channel::<Chat>(ChannelSetup::default());
    assert_eq!(registry.reader(chat), Some(ChannelReader::Messages));
    let mut owned = ChannelRegistry::default();
    owned.register_channel::<Chat>(ChannelSetup::default());
    owned.read_by_owner::<Chat>();
    assert_eq!(owned.reader(chat), Some(ChannelReader::Owner));
    registry.seal();
    owned.seal();
    assert_eq!(registry.hash(), owned.hash());
}

#[test]
#[should_panic(expected = "the channel registry takes a registration after its plugin finished")]
fn a_sealed_registry_refuses_a_channel() {
    let mut registry = ChannelRegistry::default();
    registry.seal();
    registry.register_channel::<Chat>(ChannelSetup::default());
}

/// A channel whose largest message the receive budget does not hold fails the seal.
#[test]
#[should_panic(expected = "passes the receive budget")]
fn a_channel_past_the_receive_budget_fails_the_seal() {
    hash_with(ChannelSetup {
        max_message_len: usize::MAX,
        ..ChannelSetup::default()
    });
}

impl ChannelRegistry {
    /// The layer that reads the channel `type_id`, if it is registered.
    fn reader(&self, type_id: ChannelTypeId) -> Option<ChannelReader> {
        let net_id = self.net_id(type_id)?;
        Some(self.channels.get(net_id).value.reader)
    }
}
