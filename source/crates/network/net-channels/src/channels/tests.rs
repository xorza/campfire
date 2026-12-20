use core::num::NonZeroU16;

use bytes::BytesMut;
use campfire_net_bytes::{SerializationError, ToBytes, VarInt};
use campfire_net_payload::{OpenedPayload, PacketNumber, PayloadFate, PayloadKind, PayloadToken};
use campfire_vitals::PeakSummary;

use super::*;
use crate::channel_message::ChannelMessage;
use crate::channel_mode::ChannelMode;
use crate::channels::receive_side::PacketOutcome;
use crate::channels_section::{ChannelReceived, ChannelSent};
use crate::fixtures;
use crate::fixtures::{LinkedChannels, LoneChannel, OrderedChannel, UnorderedChannel};
use crate::fragment_body::FragmentBody;
use crate::fragment_count::FragmentCount;
use crate::fragment_index::FragmentIndex;
use crate::fragment_receiver::PARTIAL_COST;
use crate::gap_store::GapStore;
use crate::message_id::MessageId;
use crate::packet;
use crate::packet::{DEFAULT_MAX_PAYLOAD, MAX_FRAGMENTS};
use crate::packet_kind::PacketKind;
use crate::queued_message::QueuedMessage;
use crate::receive_budget::ReceiveBudget;
use crate::send_budget::SEND_BUDGET;
use crate::single_body::SingleBody;
use crate::wire::LONG_TICK_MARK;
use crate::wire::SEND_WINDOW;

/// What an ordered channel holds for a message past a gap, past its bytes.
const SLOT: usize = GapStore::<ChannelMessage>::SLOT;

/// `bytes` as a vital counts them.
fn wide(bytes: usize) -> u64 {
    u64::try_from(bytes).unwrap()
}

impl Channels {
    /// Sets the bytes the receive side may hold for messages it can not deliver yet.
    fn with_receive_budget(mut self, bytes: usize) -> Self {
        self.receive.budget = ReceiveBudget::new(bytes);
        self
    }

    /// The channels' vitals in a second.
    fn second(&mut self) -> ChannelsSection {
        let mut section = ChannelsSection::default();
        self.take_vitals(SampleWindow::Second, &mut section);
        section
    }

    /// The due messages of the sending channel `channel_id`.
    fn pending_candidates(&mut self, channel_id: NetId) -> usize {
        let mut candidates = Vec::new();
        self.send
            .senders
            .get_mut(channel_id)
            .unwrap()
            .collect_send_candidates(&mut candidates);
        candidates.len()
    }
}

fn at(millis: u64) -> Instant {
    Instant::from_millis(millis)
}

/// A payload the frame got from its packet session, as `kind` after its headroom.
fn opened(number: u64, kind: PacketKind, data: &[u8]) -> OpenedPayload {
    OpenedPayload {
        number: PacketNumber(number),
        kind: kind.into(),
        payload: BytesMut::from(data),
    }
}

/// A data packet whose `body` follows the long tick 1, at no overstep.
fn data_payload(body: &[u8]) -> Vec<u8> {
    let mut payload = vec![LONG_TICK_MARK, 0, 0, 0, 1, 0];
    payload.extend_from_slice(body);
    payload
}

/// One batch of whole messages on `channel`, each with its id where its channel gives one.
fn batch(channel: NetId, messages: &[(Option<u16>, &[u8])]) -> Vec<u8> {
    let mut payload = Vec::new();
    channel.to_bytes(&mut payload);
    payload.push(u8::try_from(messages.len()).unwrap());
    for &(id, bytes) in messages {
        SingleBody::new(id.map(MessageId), Bytes::copy_from_slice(bytes)).write(&mut payload);
    }
    payload
}

/// What a fragment packet starts with: fragment `index` of the `count` of message `id` on
/// `channel`.
fn fragment_body(channel: NetId, id: u16, index: u64, count: u64, bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    channel.to_bytes(&mut body);
    FragmentBody {
        message_id: MessageId(id),
        fragment_index: FragmentIndex(VarInt::try_from(index).unwrap()),
        fragments: FragmentCount(VarInt::try_from(count).unwrap()),
        bytes: Bytes::copy_from_slice(bytes),
    }
    .to_bytes(&mut body);
    body
}

/// A fragment packet's payload, of that fragment alone.
fn fragment(channel: NetId, id: u16, index: u64, count: u64, bytes: &[u8]) -> Bytes {
    data_payload(&fragment_body(channel, id, index, count, bytes)).into()
}

/// A link whose fragments carry a sending channel's largest message in `MAX_FRAGMENTS` sends
/// it, and one whose fragments can not fails as the channel's first message is buffered: at a
/// 200-byte payload, a channel of 16,383 fragments, then one of a byte more.
#[test]
#[should_panic(expected = "passes 16383 fragments")]
fn a_link_whose_fragments_can_not_carry_a_channels_message_fails() {
    let most = MAX_FRAGMENTS * packet::fragment_len(200);
    for max_message_len in [most, most + 1] {
        let mut channels = Channels::default();
        let setup = ChannelSetup {
            max_message_len,
            ..ChannelSetup::default()
        };
        channels.add_channel_send::<LoneChannel>(setup, NetId::new(0));
        channels.send(NetId::new(0), Bytes::from_static(b"m"), 1.0);
        let mut queues = fixtures::queues(usize::MAX);
        queues.set_max_payload(200);
        channels.flush(
            &mut queues,
            SendGate::Open,
            TickInstant::ZERO,
            Instant::ZERO,
        );
        assert_eq!(queues.take_sends().count(), 1);
    }
}

/// A reset drops every message, in flight, staged and held past a gap, with what each was
/// charged, and each channel keeps its own setup, so a reset needs no registry: the sender
/// numbers its next message 0 again under a long tick, on a channel that still watches its acks.
#[test]
fn a_reset_drops_the_messages_and_keeps_each_channels_setup() {
    let mut linked = LinkedChannels::default();
    let ordered = linked.ordered;
    linked.send(ordered, "a");
    linked.flush(SendGate::Open);
    linked.send(ordered, "b");
    let second = linked.flush(SendGate::Open);
    linked.send(ordered, "c");
    linked.deliver(&second).unwrap();
    assert_eq!(linked.sender.pending_reliable().len(), 2);
    assert_eq!(
        (linked.sender.send.queued, linked.sender.send.staged.len()),
        (3 * QueuedMessage::cost_of(1), 1)
    );
    assert_eq!(linked.receiver.receive.held(), SLOT + 1);

    linked.sender.reset();
    linked.receiver.reset();
    assert_eq!(linked.sender.pending_reliable(), Vec::new());
    assert_eq!(
        (linked.sender.send.queued, linked.sender.send.staged.len()),
        (0, 0)
    );
    assert_eq!(linked.receiver.receive.held(), 0);
    let sender = linked
        .sender
        .sender(ChannelTypeId::of::<OrderedChannel>())
        .unwrap();
    assert!(sender.watches_acks());

    linked.send(ordered, "d");
    let first = linked.flush(SendGate::Open);
    assert_eq!(first[0].data()[0], LONG_TICK_MARK);
    linked.deliver(&first).unwrap();
    assert_eq!(linked.read(ordered), ["d"]);
}

/// A 10-byte limit admits 10 bytes and refuses 11, staging nothing: an unreliable channel drops
/// the message, and a reliable one ends the link with why.
#[test]
fn a_send_above_the_channel_limit_is_refused() {
    let too_large = SendRefusal::MessageTooLarge {
        len: 11,
        max_len: 10,
    };
    let setup = ChannelSetup {
        max_message_len: 10,
        ..ChannelSetup::default()
    };
    let mut linked = LinkedChannels::new(setup, setup);
    for (id, refused) in [(linked.unordered, None), (linked.ordered, Some(too_large))] {
        let staged = linked.sender.send.staged.len();
        linked.send(id, vec![0; 10]);
        assert_eq!(linked.sender.refused(), None);
        linked.send(id, vec![0; 11]);
        assert_eq!(linked.sender.send.staged.len(), staged + 1);
        assert_eq!(linked.sender.refused(), refused);
    }
}

#[test]
#[should_panic(expected = "a message goes on a channel its transport sends on")]
fn a_send_on_a_channel_the_transport_does_not_send_on_is_a_logic_error() {
    Channels::default().send(NetId::new(1), Bytes::from(vec![0; 1]), 1.0);
}

/// A flush that the packet session's budget stops after one packet keeps the second message of
/// a channel that retries unsent messages, and drops it on one that does not. One packet of
/// 1,000 bytes of message takes 1,010: a long tick of 5, the overstep, the channel id, the
/// count, a length of 2 and the message. A budget of 1,100 leaves 90 after it.
#[test]
fn a_limited_flush_applies_each_channels_retry_policy() {
    for (retry_unsent_messages, kept) in [(true, 1), (false, 0)] {
        let setup = ChannelSetup {
            retry_unsent_messages,
            ..ChannelSetup::default()
        };
        let mut linked = LinkedChannels::new(setup, setup);
        linked.queues.set_room(1_100, 0, usize::MAX);
        let unordered = linked.unordered;
        for value in [1, 2] {
            linked.send(unordered, vec![value; 1000]);
        }
        let sends = linked.flush(SendGate::Open);
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].data().len(), 1_010);
        assert_eq!(linked.sender.pending_candidates(unordered), kept);
        assert_eq!(
            linked.sender.send.queued,
            kept * QueuedMessage::cost_of(1000)
        );
    }
}

/// A reliable message whose packet the packet session finds lost goes again in the next flush,
/// as a resend under a new token; the delivery of that packet ends it. A delivery tells the
/// tick's encoder too, whose next packet carries the short tick.
#[test]
fn a_lost_packet_sends_its_reliable_messages_again() {
    let mut linked = LinkedChannels::default();
    linked.send(linked.ordered, "m");
    let settle = |linked: &mut LinkedChannels, fate| {
        linked.queues.push_fate(fate);
        linked
            .sender
            .receive(&mut linked.queues, Instant::ZERO)
            .unwrap();
    };

    let first = linked.flush(SendGate::Open);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].token, PayloadToken(0));
    assert_eq!(first[0].data()[0], LONG_TICK_MARK);
    assert!(
        linked.flush(SendGate::Open).is_empty(),
        "a message in flight waits"
    );

    settle(&mut linked, PayloadFate::Lost(PayloadToken(0)));
    let second = linked.flush(SendGate::Open);
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].token, PayloadToken(1));
    assert_eq!(linked.sender.counts().resent_messages, 1);
    assert_eq!(linked.sender.send.queued, QueuedMessage::cost_of(1));

    settle(&mut linked, PayloadFate::Delivered(PayloadToken(1)));
    assert!(linked.sender.pending_reliable().is_empty());
    assert_eq!(linked.sender.backlog().tracked_packet_acks, 0);
    assert_eq!(linked.sender.send.queued, 0);
    // The second's vitals: two packets, and the ordered channel's `m` twice, the second a
    // resend, while the link queued the message's cost; the next second's counts are none, and
    // its peak the empty queue.
    let sent = |name: &'static str, messages, bytes, resent| ChannelSent {
        name: name.into(),
        messages,
        bytes,
        resent,
    };
    let vitals = linked.sender.second();
    assert_eq!(
        vitals,
        ChannelsSection {
            sent_packets: 2,
            sent_bytes: wide(first[0].data().len() + second[0].data().len()),
            send_budget: PeakSummary {
                peak: wide(QueuedMessage::cost_of(1)),
                bound: wide(SEND_BUDGET),
            },
            receive_budget: PeakSummary {
                peak: 0,
                bound: wide(DEFAULT_RECEIVE_BUDGET),
            },
            senders: vec![
                sent(core::any::type_name::<OrderedChannel>(), 2, 2, 1),
                sent(core::any::type_name::<UnorderedChannel>(), 0, 0, 0),
            ],
            ..ChannelsSection::default()
        }
    );
    let next = linked.sender.second();
    assert_eq!((next.sent_packets, next.senders[0].messages), (0, 0));
    assert_eq!(next.send_budget.peak, 0);
    assert_eq!(
        linked
            .sender
            .send
            .tick_encoder
            .encode(TickInstant::ZERO)
            .as_bytes(),
        [0, 0, 0]
    );
}

/// A link queues its send budget at most, each message at its bytes and its entry: two messages
/// of half the budget less an entry fill it, and one more of no bytes is refused with what is
/// queued, which an unreliable channel drops and which ends the link of a reliable one, whose
/// flush then sends nothing. An unreliable channel's flush sends them, and the link takes a
/// byte; a reliable channel holds its messages until each of their packets is delivered.
#[test]
fn a_link_queues_its_send_budget_at_most() {
    let half = SEND_BUDGET / 2 - QueuedMessage::cost_of(0);
    let refused = SendRefusal::Backlogged {
        len: 0,
        queued: SEND_BUDGET,
    };
    for held in [false, true] {
        let filled = || {
            let mut linked = LinkedChannels::default();
            let id = if held {
                linked.ordered
            } else {
                linked.unordered
            };
            for _ in 0..2 {
                linked.send(id, vec![0; half]);
            }
            assert_eq!(linked.sender.send.queued, SEND_BUDGET);
            (linked, id)
        };
        let (mut over, id) = filled();
        // The full queue is the second's peak, near its bound.
        let peak = over.sender.second().send_budget;
        assert_eq!(peak.peak, wide(SEND_BUDGET));
        assert!(peak.is_near_bound());
        over.send(id, Bytes::new());
        assert_eq!(over.sender.send.staged.len(), 2);
        assert_eq!(over.sender.refused(), held.then_some(refused), "{held}");
        assert_eq!(over.flush(SendGate::Open).is_empty(), held, "{held}");

        let (mut linked, id) = filled();
        let sends = linked.flush(SendGate::Open);
        assert_eq!(
            linked.sender.send.queued,
            if held { SEND_BUDGET } else { 0 },
            "{held}"
        );
        for send in sends {
            linked.queues.push_fate(PayloadFate::Delivered(send.token));
        }
        linked
            .sender
            .receive(&mut linked.queues, Instant::ZERO)
            .unwrap();
        assert_eq!(linked.sender.send.queued, 0, "{held}");
        linked.send(id, "b");
        assert_eq!(
            (linked.sender.send.staged.len(), linked.sender.refused()),
            (1, None)
        );
    }
}

/// The entries count: of 1-byte messages a link queues the budget over a byte and an entry, and
/// the next ends the link, where a budget of bytes alone took a million of them. The channel
/// holds the most count its wire allows, which the budget fills first.
#[test]
fn a_link_queues_small_messages_to_the_budget_of_their_entries() {
    let cost = QueuedMessage::cost_of(1);
    let most = SEND_BUDGET / cost;
    let widest = ChannelSetup {
        max_messages: NonZeroU16::new(SEND_WINDOW).unwrap(),
        ..ChannelSetup::default()
    };
    assert!(most < usize::from(SEND_WINDOW), "{most}");
    let mut linked = LinkedChannels::new(widest, ChannelSetup::default());
    for _ in 0..most {
        linked.send(linked.ordered, "m");
    }
    assert_eq!(
        (linked.sender.send.staged.len(), linked.sender.refused()),
        (most, None)
    );
    linked.send(linked.ordered, "m");
    assert_eq!(
        (linked.sender.send.staged.len(), linked.sender.refused()),
        (
            most,
            Some(SendRefusal::Backlogged {
                len: 1,
                queued: most * cost
            })
        )
    );
}

/// An idle transport sends its tick: a flush with no message sends a packet of the instant
/// alone, a long tick of 5 bytes and the overstep, when 100 ms passed since its last packet, and
/// none before. A message sent in between counts as a packet: the instant, the channel id, the
/// count, the length and the byte, 6 + 1 + 1 + 1 + 1.
#[test]
fn an_idle_transport_sends_its_tick() {
    let mut linked = LinkedChannels::default();
    let flush_at = |linked: &mut LinkedChannels, millis| {
        linked.sender.flush(
            &mut linked.queues,
            SendGate::Open,
            TickInstant::ZERO,
            at(millis),
        );
        linked
            .queues
            .take_sends()
            .map(|send| send.data().len())
            .collect::<Vec<_>>()
    };
    assert_eq!(flush_at(&mut linked, 0), [6]);
    assert_eq!(flush_at(&mut linked, 99), Vec::<usize>::new());
    assert_eq!(flush_at(&mut linked, 100), [6]);
    linked.send(linked.unordered, "m");
    assert_eq!(flush_at(&mut linked, 150), [10]);
    assert_eq!(flush_at(&mut linked, 249), Vec::<usize>::new());
    assert_eq!(flush_at(&mut linked, 250), [6]);
}

/// A channel's send interval runs on the time between the receives: a channel that sends each
/// 100 ms holds its message through the receives at 0 and at 99 ms, whose flushes send the
/// tick alone and nothing, and sends it after the receive at 100 ms.
#[test]
fn a_channels_send_interval_runs_on_the_time_between_receives() {
    let every_100_ms = ChannelSetup {
        send_frequency: Duration::from_millis(100),
        ..ChannelSetup::default()
    };
    let mut linked = LinkedChannels::new(ChannelSetup::default(), every_100_ms);
    linked.send(linked.unordered, "m");
    let sizes = [0, 99, 100].map(|millis| {
        linked
            .sender
            .receive(&mut linked.queues, at(millis))
            .unwrap();
        linked.sender.flush(
            &mut linked.queues,
            SendGate::Open,
            TickInstant::ZERO,
            at(millis),
        );
        linked
            .queues
            .take_sends()
            .map(|send| send.data().len())
            .collect::<Vec<_>>()
    });
    assert_eq!(sizes, [vec![6], vec![], vec![10]]);
}

/// A flush sends from the channels its gate opens, and a channel it shuts keeps its messages,
/// unreliable ones too: through a gate of the ordered channel alone its message arrives and the
/// unordered one's waits, queued, for the open flush.
#[test]
fn a_shut_channel_keeps_its_messages_for_a_later_flush() {
    let mut linked = LinkedChannels::default();
    let (ordered, unordered) = (linked.ordered, linked.unordered);
    linked.send(unordered, "u");
    linked.send(ordered, "o");

    let gated = linked.flush(SendGate::Only(ordered));
    linked.deliver(&gated).unwrap();
    assert_eq!(
        (linked.read(ordered), linked.read(unordered)),
        (vec![Bytes::from_static(b"o")], vec![])
    );
    assert_eq!(linked.sender.send.queued, 2 * QueuedMessage::cost_of(1));

    let open = linked.flush(SendGate::Open);
    linked.deliver(&open).unwrap();
    assert_eq!(linked.read(unordered), ["u"]);
    assert_eq!(linked.sender.send.queued, QueuedMessage::cost_of(1));
}

/// A flush splits by the largest payload its packet session carries then, whatever the
/// receiver's own link carries: a payload of 1,166 bytes takes fragments of 1,144, so 3,000 =
/// 2 · 1,144 + 712 go in 3; one of 256, of 238, so 3,000 = 12 · 238 + 144 go in 13.
#[test]
fn fragments_follow_the_sender_payload_and_reassemble_on_any_link() {
    for (sender_payload, fragments) in [(256, 13), (DEFAULT_MAX_PAYLOAD, 3)] {
        let mut linked = LinkedChannels::default();
        linked.queues.set_max_payload(sender_payload);
        let expected = Bytes::from(vec![5; 3000]);
        linked.send(linked.unordered, expected.clone());
        let sends = linked.flush(SendGate::Open);
        assert_eq!(sends.len(), fragments, "{sender_payload}");
        assert!(sends.iter().all(|send| send.data().len() <= sender_payload));

        linked.deliver(&sends).unwrap();
        assert_eq!(linked.read(linked.unordered), [expected]);
    }
}

/// Bytes that do not decode, a channel the transport lacks, a short tick with no whole one
/// before it, the two payload kinds past the fragment's, a batch of no message, an empty final
/// fragment and a message of one fragment each break the protocol: the receive returns the
/// error, admits nothing and accepts nothing, so the packet session never acknowledges the
/// packet, and the packet queued behind it is not read. 0xff starts an 8-byte varint channel id
/// with no bytes after it; channel 5 carries one message with no id, a length of 1 and the
/// byte 7.
#[test]
fn a_protocol_violation_admits_and_accepts_nothing() {
    let kind = |bits| OpenedPayload {
        kind: PayloadKind::new(bits),
        ..opened(0, PacketKind::Data, &data_payload(&[]))
    };
    let unordered = LinkedChannels::default().unordered;
    let violations = [
        (
            opened(0, PacketKind::Data, &data_payload(&[0xff])),
            ReceiveError::Serialization(SerializationError::Truncated),
        ),
        (
            opened(0, PacketKind::Data, &data_payload(&[5, 1, 1, 7])),
            ReceiveError::UnknownChannel(NetId::new(5)),
        ),
        (
            opened(0, PacketKind::Data, &[0, 1]),
            ReceiveError::MalformedTick,
        ),
        (kind(2), ReceiveError::UnknownPacketKind(2)),
        (kind(3), ReceiveError::UnknownPacketKind(3)),
        (
            opened(0, PacketKind::Data, &data_payload(&[0, 0])),
            ReceiveError::EmptyBatch,
        ),
        (
            opened(
                0,
                PacketKind::DataFragment,
                &fragment(unordered, 0, 1, 2, &[]),
            ),
            ReceiveError::EmptyFragment,
        ),
        (
            opened(
                0,
                PacketKind::DataFragment,
                &fragment(unordered, 0, 0, 1, b"m"),
            ),
            ReceiveError::InvalidFragmentCount { fragments: 1 },
        ),
    ];
    for (violation, expected) in violations {
        let mut linked = LinkedChannels::default();
        linked.queues.push_opened(violation);
        linked
            .queues
            .push_opened(opened(1, PacketKind::Data, &data_payload(&[])));
        let received = linked.receiver.receive(&mut linked.queues, Instant::ZERO);
        assert_eq!(received, Err(expected));
        assert_eq!(linked.queues.take_accepted().count(), 0, "{expected:?}");
        assert_eq!(linked.queues.opened().count(), 0, "{expected:?}");
        assert_eq!(
            (
                linked.receiver.backlog().partial_fragments,
                linked.receiver.receive.held()
            ),
            (0, 0),
            "{expected:?}"
        );
    }
}

/// An ordered channel of 100-byte messages under a budget of two store slots and 200 bytes:
/// messages 1 and 2 fill it behind the gap of message 0, so the packet with message 3, whose
/// slot does not fit, is not accepted, and gets no ACK. Once message 0 arrives
/// and the three are read, the same packet is admitted. Of the four payloads the frame read,
/// it accepts the three it admitted.
#[test]
fn a_packet_over_the_receive_budget_is_not_accepted() {
    let setup = ChannelSetup {
        max_message_len: 100,
        ..ChannelSetup::default()
    };
    let mut linked = LinkedChannels::new(setup, setup);
    linked.receiver = linked.receiver.with_receive_budget(2 * SLOT + 200);
    let ordered = linked.ordered;
    let packet = |number, messages: &[(Option<u16>, &[u8])]| {
        opened(
            number,
            PacketKind::Data,
            &data_payload(&batch(ordered, messages)),
        )
    };
    let read = |linked: &mut LinkedChannels, payloads: &[OpenedPayload]| {
        for payload in payloads {
            linked.queues.push_opened(payload.clone());
        }
        linked
            .receiver
            .receive(&mut linked.queues, Instant::ZERO)
            .unwrap();
        linked.queues.take_accepted().collect::<Vec<_>>()
    };
    let full = packet(0, &[(Some(1), &[1; 100]), (Some(2), &[2; 100])]);
    let over = packet(1, &[(Some(3), &[3])]);
    let head = packet(2, &[(Some(0), &[0])]);
    let bytes = [&full, &over, &head].map(|payload| payload.payload.len());
    assert_eq!(read(&mut linked, &[full, over.clone()]), [PacketNumber(0)]);
    assert_eq!(linked.receiver.receive.held(), 2 * SLOT + 200);
    assert_eq!(read(&mut linked, &[head]), [PacketNumber(2)]);
    assert_eq!(linked.receiver.receive.held(), 0);
    // The second's vitals: the three packets read, the refused one among them, the ordered
    // channel's four messages of 202 bytes, and the budget full at its peak.
    let received = |name: &'static str, messages, bytes| ChannelReceived {
        name: name.into(),
        messages,
        bytes,
        dropped: 0,
    };
    let vitals = linked.receiver.second();
    assert_eq!(
        vitals,
        ChannelsSection {
            received_packets: 3,
            received_bytes: wide(bytes.iter().sum()),
            send_budget: PeakSummary {
                peak: 0,
                bound: wide(SEND_BUDGET),
            },
            receive_budget: PeakSummary {
                peak: wide(2 * SLOT + 200),
                bound: wide(2 * SLOT + 200),
            },
            receivers: vec![
                received(core::any::type_name::<OrderedChannel>(), 4, 202),
                received(core::any::type_name::<UnorderedChannel>(), 0, 0),
            ],
            ..ChannelsSection::default()
        }
    );
    assert_eq!(
        linked.read(ordered),
        [&[0][..], &[1; 100][..], &[2; 100][..]]
    );

    assert_eq!(read(&mut linked, &[over]), [PacketNumber(1)]);
    assert_eq!(linked.read(ordered), [&[3][..]]);
}

/// Reads `data` as the packet `number` of `kind`, and returns the packets the frame accepts.
fn read_opened(
    linked: &mut LinkedChannels,
    number: u64,
    kind: PacketKind,
    data: &[u8],
) -> Vec<PacketNumber> {
    linked.queues.push_opened(opened(number, kind, data));
    linked
        .receiver
        .receive(&mut linked.queues, Instant::ZERO)
        .unwrap();
    linked.queues.take_accepted().collect()
}

/// A refused packet delivers nothing its copy would deliver again. A packet carries a message of
/// the unordered channel, which has no id to tell its copy by, then message 1 of the ordered
/// channel, which a budget of nothing has no room for behind the gap of message 0: the packet is
/// refused twice and the unordered message is not delivered. Once message 0 came, the packet's
/// third copy is admitted, and the unordered message arrives once.
#[test]
fn a_refused_packet_delivers_its_unmarked_messages_once() {
    let mut linked = LinkedChannels::default();
    linked.receiver = linked.receiver.with_receive_budget(0);
    let (ordered, unordered) = (linked.ordered, linked.unordered);
    let mut body = batch(unordered, &[(None, b"u")]);
    body.extend(batch(ordered, &[(Some(1), b"r")]));
    let packet = data_payload(&body);
    let head = data_payload(&batch(ordered, &[(Some(0), b"h")]));
    let read = |linked: &mut LinkedChannels, number, data: &[u8]| {
        read_opened(linked, number, PacketKind::Data, data)
    };

    for _ in 0..2 {
        assert_eq!(read(&mut linked, 0, &packet), Vec::new());
        assert_eq!(linked.read(unordered), Vec::<Bytes>::new());
    }
    assert_eq!(read(&mut linked, 1, &head), [PacketNumber(1)]);
    assert_eq!(read(&mut linked, 0, &packet), [PacketNumber(0)]);
    assert_eq!(linked.read(unordered), ["u"]);
    assert_eq!(linked.read(ordered), ["h", "r"]);
    assert_eq!(linked.receiver.receive.held(), 0);
}

/// Nor does a refused packet complete a message of the unordered channel, which forgets a
/// message it delivered. Each of two packets carries a fragment of the message "ab", then
/// message 1 of the ordered channel, a byte longer than the budget holds behind the gap of
/// message 0, where the budget holds the partial of "ab": both are refused, twice, with nothing
/// held and nothing delivered, where a fragment stored ahead of the refusal would complete "ab"
/// at each round. Once message 0 came both are admitted, and "ab" arrives once.
#[test]
fn a_refused_packet_completes_no_unmarked_message() {
    let limit = PARTIAL_COST + 2 + 8;
    let mut linked = LinkedChannels::default();
    linked.receiver = linked.receiver.with_receive_budget(limit);
    let (ordered, unordered) = (linked.ordered, linked.unordered);
    let long = vec![b'r'; limit - SLOT + 1];
    let packets = [(0, b"a"), (1, b"b")].map(|(index, bytes)| {
        let mut body = fragment_body(unordered, 7, index, 2, bytes);
        body.extend(batch(ordered, &[(Some(1), &long)]));
        data_payload(&body)
    });
    let head = data_payload(&batch(ordered, &[(Some(0), b"h")]));
    let read = |linked: &mut LinkedChannels, number: u64| {
        let packet = &packets[usize::try_from(number).unwrap()];
        read_opened(linked, number, PacketKind::DataFragment, packet)
    };

    for _ in 0..2 {
        assert_eq!(read(&mut linked, 0), Vec::new());
        assert_eq!(read(&mut linked, 1), Vec::new());
        assert_eq!(linked.read(unordered), Vec::<Bytes>::new());
        assert_eq!(linked.receiver.receive.held(), 0);
    }
    assert_eq!(
        read_opened(&mut linked, 2, PacketKind::Data, &head),
        [PacketNumber(2)]
    );
    assert_eq!(read(&mut linked, 0), [PacketNumber(0)]);
    assert_eq!(linked.receiver.receive.held(), limit);
    assert_eq!(read(&mut linked, 1), [PacketNumber(1)]);
    assert_eq!(linked.read(unordered), ["ab"]);
    assert_eq!(linked.read(ordered), [&b"h"[..], &long]);
    assert_eq!(linked.receiver.receive.held(), 0);
}

/// What a peer can make a link hold is its budget and, past it, the partial of the message
/// each ordered channel delivers next. Two ordered channels of 100-byte messages, under a
/// budget of three stored messages and one partial, which is `P` + 100 + 8: its slot, its
/// buffer and a word of receipts.
///
/// A flood of ten two-fragment messages past the gap of message 0 stores four, as each partial
/// is charged within the budget and shrinks to a stored message, `S` + 100, when it completes:
/// the fifth partial has no room, so the 12 packets of the last six messages are refused. The
/// head's partial on each channel is charged past the budget, and what is held stays under the
/// most. The first channel's head then delivers the five messages and gives back all but the
/// other head's partial.
#[test]
fn a_peer_holds_the_budget_and_a_head_partial_for_each_ordered_channel_at_most() {
    let setup = ChannelSetup {
        mode: ChannelMode::OrderedReliable,
        max_message_len: 100,
        ..ChannelSetup::default()
    };
    let (stored, partial) = (SLOT + 100, PARTIAL_COST + 100 + 8);
    let limit = 3 * stored + partial;
    let [first, second] = [NetId::new(0), NetId::new(1)];
    let mut channels = Channels::default().with_receive_budget(limit);
    channels.add_channel_receive::<OrderedChannel>(setup, first);
    channels.add_channel_receive::<LoneChannel>(setup, second);
    // A partial's most counts two words of receipts, for the 100 fragments of a byte a
    // 100-byte message may come in.
    let held_max = limit + 2 * (PARTIAL_COST + 100 + 16);
    assert_eq!(channels.held_max(), held_max);

    let read = |channels: &mut Channels, payload: Bytes| {
        let outcome = channels
            .receive
            .read_packet(PacketKind::DataFragment.into(), payload)
            .unwrap();
        assert!(channels.receive.held() <= held_max);
        matches!(outcome, PacketOutcome::Admitted { .. })
    };
    let halves = |channel, id| {
        [0, 1].map(|index| fragment(channel, id, index, 2, &[u8::try_from(id).unwrap(); 50]))
    };

    let admitted = (1..=10)
        .flat_map(|id| halves(first, id))
        .map(|payload| read(&mut channels, payload))
        .filter(|admitted| *admitted)
        .count();
    assert_eq!((admitted, channels.receive.held()), (8, 4 * stored));

    let [first_head, first_tail] = halves(first, 0);
    let [second_head, _] = halves(second, 0);
    assert!(read(&mut channels, first_head));
    assert!(read(&mut channels, second_head));
    assert_eq!(channels.receive.held(), 4 * stored + 2 * partial);
    assert!(channels.receive.held() > limit);

    assert!(read(&mut channels, first_tail));
    assert_eq!(channels.receive.held(), partial);
    let receiver = channels.channel_receiver_mut(first).unwrap();
    let delivered = core::iter::from_fn(|| receiver.read_message())
        .map(|message| message.message_id.unwrap().0)
        .collect::<Vec<_>>();
    assert_eq!(delivered, [0, 1, 2, 3, 4]);
}

/// A seeded mutation test of the packet parser: 2,048 mutations of each packet of a flush,
/// with single messages of an unordered and an ordered channel and a message of three
/// fragments, reach a receiver of the same channels, and none panics; a mutation reads, or
/// breaks the protocol, or is refused at the receive budget, and after each the receiver holds
/// its most or less, and delivers what it holds.
#[test]
fn a_mutated_packet_is_refused_or_read() {
    use campfire_net_bytes::internals::Mutations;

    let mut linked = LinkedChannels::default();
    let (ordered, unordered) = (linked.ordered, linked.unordered);
    linked.send(unordered, vec![1; 40]);
    linked.send(ordered, vec![2; 40]);
    linked.send(ordered, vec![3; 2_500]);
    let sends: Vec<_> = linked
        .flush(SendGate::Open)
        .iter()
        .map(|send| (send.kind, send.data().to_vec()))
        .collect();
    assert_eq!(
        sends.len(),
        3,
        "three fragments, the singles in the room of the last"
    );

    let held_max = linked.receiver.held_max();
    let mut mutations = Mutations::new(0x7a_c0de);
    let mut mutated = Vec::new();
    for (kind, original) in &sends {
        for _ in 0..2_048 {
            mutations.mutate(original, &mut mutated);
            // A link ends at a packet that breaks the protocol; the receiver reads on to meet
            // more states.
            linked
                .receiver
                .receive
                .read_packet(*kind, Bytes::from(mutated.clone()))
                .ok();
            assert!(linked.receiver.receive.held() <= held_max);
            for channel in [ordered, unordered] {
                linked.read(channel);
            }
        }
    }
}
