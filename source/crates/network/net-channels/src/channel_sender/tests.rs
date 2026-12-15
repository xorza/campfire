use core::num::NonZeroU32;

use super::*;
use crate::fixtures::LoneChannel;
use crate::packet::FRAGMENT_LEN;

impl ChannelSender {
    /// Stages `message`, and buffers it for a link of the default fragment size.
    fn buffer(&mut self, message: Bytes, priority: f32) -> Option<MessageId> {
        self.stage().unwrap();
        self.buffer_send(message, priority, FRAGMENT_LEN)
    }
}

fn channel(mode: ChannelMode, retry_unsent_messages: bool) -> ChannelSender {
    ChannelSender::new(
        ChannelTypeId::of::<LoneChannel>(),
        NetId::new(0),
        core::any::type_name::<LoneChannel>(),
        &ChannelSetup {
            mode,
            retry_unsent_messages,
            ..ChannelSetup::default()
        },
    )
}

fn fragment_ack(fragment_index: u16) -> SendMessageKey {
    SendMessageKey::of_id(MessageId(0), fragment_index)
}

#[test]
fn every_channel_mode_constructs_one_channel_send() {
    for (mode, watches_acks) in [
        (ChannelMode::UnorderedUnreliable, false),
        (ChannelMode::SequencedUnreliable, false),
        (ChannelMode::UnorderedReliable, true),
        (ChannelMode::OrderedReliable, true),
        (ChannelMode::SequencedReliable, true),
    ] {
        assert_eq!(channel(mode, true).watches_acks(), watches_acks);
    }
}

#[test]
fn an_unreliable_candidate_stays_pending_until_its_commit() {
    let mut channel = channel(ChannelMode::UnorderedUnreliable, true);
    channel.buffer(Bytes::from_static(b"pending"), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
    channel.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
    channel.commit_send(candidates[0].key, 0);
    channel.end_send(SendFlushOutcome::Complete);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());
}

/// A candidate names its message by key and carries the length and rank its order needs. The
/// single `pending` of an unordered unreliable channel is 8 bytes on the wire: 1 for its length
/// and 7 of payload, and no id. A message one byte past the fragment size splits into two
/// fragments, which are one candidate: it names fragment 0, and fragment 1 follows it.
#[test]
fn candidates_name_their_message_and_carry_its_length_and_rank() {
    let mut channel = channel(ChannelMode::UnorderedUnreliable, true);
    channel.buffer(Bytes::from_static(b"pending"), 2.0);
    channel.buffer(Bytes::from(vec![1; FRAGMENT_LEN + 1]), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);

    let summary = candidates
        .iter()
        .map(|candidate| {
            (
                candidate.key,
                candidate.single_len.map_or(0, NonZeroU32::get),
                candidate.rank.send_order,
                candidate.rank.priority,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        summary,
        [
            (SendMessageKey::new(0, 0), 8, 0, 0.0),
            (SendMessageKey::new(1, 0), 0, 0, 0.0),
        ]
    );
    let MessageRef::Single(single) = channel.message(candidates[0].key) else {
        panic!("a single key names a single");
    };
    assert_eq!(single.bytes, Bytes::from_static(b"pending"));
    let next = channel.next_due(candidates[1].key);
    assert_eq!(next, Some(SendMessageKey::new(1, 1)));
    let MessageRef::Fragment(fragment) = channel.message(next.unwrap()) else {
        panic!("a fragment key names a fragment");
    };
    assert_eq!(fragment.payload(), [1]);
    assert!(fragment.is_last());
    assert_eq!(channel.next_due(next.unwrap()), None);
}

#[test]
fn a_reliable_channel_keeps_a_message_the_budget_held_back() {
    let mut channel = channel(ChannelMode::UnorderedReliable, false);
    channel.buffer(Bytes::from_static(b"reliable"), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
    channel.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
}

#[test]
fn an_unreliable_channel_can_drop_a_message_the_budget_held_back() {
    let mut channel = channel(ChannelMode::UnorderedUnreliable, false);
    channel.buffer(Bytes::from_static(b"stale"), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
    channel.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());
}

#[test]
fn discard_policy_only_applies_after_a_budget_limit() {
    let mut channel = channel(ChannelMode::UnorderedUnreliable, false);
    channel.buffer(Bytes::from_static(b"stale"), 1.0);

    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    channel.end_send(SendFlushOutcome::Complete);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);

    channel.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());
}

/// A budget limit drops a fragmented message no packet started, and keeps one it started, whose
/// fragments the receiver waits for: of 3 fragments, after fragment 0 goes, the message's
/// candidate names fragment 1, and 2 follows it.
#[test]
fn a_drop_policy_finishes_a_fragmented_message_a_packet_started() {
    let message_len = FRAGMENT_LEN * 2 + 1;

    let mut wholly_unsent = channel(ChannelMode::UnorderedUnreliable, false);
    wholly_unsent.buffer(Bytes::from(vec![0; message_len]), 1.0);
    let mut candidates = Vec::new();
    wholly_unsent.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
    wholly_unsent.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    wholly_unsent.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());

    let mut partially_sent = channel(ChannelMode::UnorderedUnreliable, false);
    partially_sent.buffer(Bytes::from(vec![0; message_len]), 1.0);
    partially_sent.collect_send_candidates(&mut candidates);
    partially_sent.commit_send(candidates[0].key, 0);
    partially_sent.end_send(SendFlushOutcome::BudgetLimited);
    candidates.clear();
    partially_sent.collect_send_candidates(&mut candidates);
    let keys = candidates
        .iter()
        .map(|candidate| candidate.key)
        .collect::<Vec<_>>();
    assert_eq!(keys, [SendMessageKey::new(0, 1)]);
    assert_eq!(
        partially_sent.next_due(keys[0]),
        Some(SendMessageKey::new(0, 2))
    );
}

#[test]
fn a_budget_limit_does_not_discard_before_send_frequency() {
    let mut channel = ChannelSender::new(
        ChannelTypeId::of::<LoneChannel>(),
        NetId::new(0),
        core::any::type_name::<LoneChannel>(),
        &ChannelSetup {
            mode: ChannelMode::UnorderedUnreliable,
            send_frequency: Duration::from_secs(1),
            retry_unsent_messages: false,
            ..ChannelSetup::default()
        },
    );
    channel.buffer(Bytes::from_static(b"not-yet-eligible"), 1.0);

    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());
    channel.end_send(SendFlushOutcome::BudgetLimited);

    channel.update(Duration::from_secs(1));
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates.len(), 1);
}

#[test]
fn the_ack_of_a_reliable_fragment_reports_its_end_once_and_clears_its_resends() {
    let mut channel = channel(ChannelMode::UnorderedReliable, true);
    assert_eq!(
        channel.buffer(Bytes::from(vec![0; FRAGMENT_LEN + 1]), 1.0),
        Some(MessageId(0))
    );

    assert!(!channel.receive_ack(fragment_ack(0)));
    assert!(!channel.receive_ack(fragment_ack(0)));
    assert!(channel.receive_ack(fragment_ack(1)));
    assert!(!channel.receive_ack(fragment_ack(1)));

    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert!(candidates.is_empty());
}

#[test]
fn a_channel_mode_sets_whether_a_message_carries_an_id() {
    let mut unordered = channel(ChannelMode::UnorderedUnreliable, true);
    assert_eq!(unordered.buffer(Bytes::from_static(b"single"), 1.0), None);
    assert_eq!(
        unordered.buffer(Bytes::from(vec![0; FRAGMENT_LEN + 1]), 1.0),
        Some(MessageId(0))
    );

    let mut sequenced = channel(ChannelMode::SequencedUnreliable, true);
    assert_eq!(
        sequenced.buffer(Bytes::from_static(b"single"), 1.0),
        Some(MessageId(0))
    );
}

/// A reliable message waits while its packet is in flight; the packet's loss sends it again,
/// which is its second send and its only resend, and its ack ends it.
#[test]
fn every_reliable_mode_sends_again_at_a_loss_and_stops_after_ack() {
    let ack = SendMessageKey::of_id(MessageId(0), 0);
    for mode in [
        ChannelMode::UnorderedReliable,
        ChannelMode::SequencedReliable,
        ChannelMode::OrderedReliable,
    ] {
        let mut channel = channel(mode, true);
        channel.buffer(Bytes::from_static(b"reliable"), 1.0);
        let mut candidates = Vec::new();
        channel.collect_send_candidates(&mut candidates);
        assert_eq!(candidates.len(), 1);
        channel.commit_send(candidates[0].key, 8);
        assert_eq!(channel.resent.total(), 0, "{mode:?}");

        candidates.clear();
        channel.collect_send_candidates(&mut candidates);
        assert!(candidates.is_empty(), "{mode:?}: a message in flight waits");

        channel.receive_loss(ack);
        channel.collect_send_candidates(&mut candidates);
        assert_eq!(candidates.len(), 1);
        channel.commit_send(candidates[0].key, 8);
        // Twice the 8 bytes of `reliable`, the second a resend.
        assert_eq!(channel.sent_messages.total(), 2, "{mode:?}");
        assert_eq!(channel.sent_bytes.total(), 16, "{mode:?}");
        assert_eq!(channel.resent.total(), 1, "{mode:?}");
        assert!(channel.receive_ack(ack));
        candidates.clear();
        channel.collect_send_candidates(&mut candidates);
        assert!(candidates.is_empty());
    }
}

/// A sequenced reliable channel's receiver discards older messages, so message 1 drops message
/// 0 from the sender: only message 1 is sent again, and message 0's late ack completes nothing.
#[test]
fn a_newer_sequenced_reliable_message_drops_the_older() {
    let mut channel = channel(ChannelMode::SequencedReliable, true);
    channel.buffer(Bytes::from_static(b"zero"), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    channel.commit_send(candidates[0].key, 0);
    channel.buffer(Bytes::from_static(b"one"), 1.0);

    assert_eq!(channel.pending_reliable(), [MessageId(1)]);
    assert!(!channel.receive_ack(SendMessageKey::of_id(MessageId(0), 0)));
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    let keys = candidates
        .iter()
        .map(|candidate| candidate.key)
        .collect::<Vec<_>>();
    assert_eq!(keys, [SendMessageKey::of_id(MessageId(1), 0)]);
}

/// A sequenced unreliable channel's receiver takes only the newest message, so a message drops
/// each one before it that no packet carried: of three of 3 bytes, the newest alone, id 2, is a
/// candidate, and the channel queues its cost. A fragmented message with a fragment sent keeps
/// its other fragment past a newer message, and the channel queues both, of FRAGMENT_LEN + 1
/// and of 3 bytes.
#[test]
fn a_newer_sequenced_unreliable_message_drops_the_ones_not_started() {
    let ids = |channel: &mut ChannelSender| {
        let mut candidates = Vec::new();
        channel.collect_send_candidates(&mut candidates);
        candidates
            .iter()
            .map(|candidate| match channel.message(candidate.key) {
                MessageRef::Single(single) => single.id,
                MessageRef::Fragment(_) => None,
            })
            .collect::<Vec<_>>()
    };
    let mut channel = channel(ChannelMode::SequencedUnreliable, true);
    for bytes in [b"one", b"two", b"new"] {
        channel.buffer(Bytes::from_static(bytes), 1.0);
    }
    assert_eq!(channel.queued(), QueuedMessage::cost_of(3));
    assert_eq!(ids(&mut channel), [Some(MessageId(2))]);

    let mut channel = self::channel(ChannelMode::SequencedUnreliable, true);
    channel.buffer(Bytes::from(vec![1; FRAGMENT_LEN + 1]), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    channel.commit_send(candidates[0].key, 0);
    channel.end_send(SendFlushOutcome::Complete);
    channel.buffer(Bytes::from_static(b"new"), 1.0);
    assert_eq!(
        channel.queued(),
        QueuedMessage::cost_of(FRAGMENT_LEN + 1) + QueuedMessage::cost_of(3)
    );
    assert_eq!(ids(&mut channel), [None, Some(MessageId(1))]);
}

/// A sequenced reliable channel keeps a fragmented message a packet carried a fragment of, as
/// the unreliable one does, or a stream of messages each newer than the last would complete
/// none: message 0 of two fragments, one sent, stays pending beside message 1, and each
/// acknowledges; message 2, which drops the whole message 1 that waits its fate, leaves 0 its
/// other fragment. A fragmented message no packet started is dropped as a whole one is.
#[test]
fn a_newer_sequenced_reliable_message_keeps_a_fragmented_one_that_started() {
    let long = || Bytes::from(vec![1; FRAGMENT_LEN + 1]);
    let mut channel = channel(ChannelMode::SequencedReliable, true);
    channel.buffer(long(), 1.0);
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    channel.commit_send(candidates[0].key, 0);
    channel.buffer(Bytes::from_static(b"one"), 1.0);
    assert_eq!(channel.pending_reliable(), [MessageId(0), MessageId(1)]);
    assert_eq!(
        channel.queued(),
        QueuedMessage::cost_of(FRAGMENT_LEN + 1) + QueuedMessage::cost_of(3)
    );

    channel.buffer(Bytes::from_static(b"two"), 1.0);
    assert_eq!(channel.pending_reliable(), [MessageId(0), MessageId(2)]);
    assert!(!channel.receive_ack(SendMessageKey::of_id(MessageId(1), 0)));
    candidates.clear();
    channel.collect_send_candidates(&mut candidates);
    let keys = candidates
        .iter()
        .map(|candidate| candidate.key)
        .collect::<Vec<_>>();
    assert_eq!(
        keys,
        [
            SendMessageKey::of_id(MessageId(0), 1),
            SendMessageKey::of_id(MessageId(2), 0)
        ]
    );
    for key in [fragment_ack(0), fragment_ack(1)] {
        channel.commit_send(key, 0);
    }
    assert!(!channel.receive_ack(fragment_ack(0)));
    assert!(channel.receive_ack(fragment_ack(1)));
    assert_eq!(channel.pending_reliable(), [MessageId(2)]);

    let mut unstarted = self::channel(ChannelMode::SequencedReliable, true);
    unstarted.buffer(long(), 1.0);
    unstarted.buffer(Bytes::from_static(b"new"), 1.0);
    assert_eq!(unstarted.pending_reliable(), [MessageId(1)]);
    assert_eq!(unstarted.queued(), QueuedMessage::cost_of(3));
}

/// Priority grows by its base each second a message waits: a retained unreliable message of
/// base 2 reads 0.2 after 100 ms and 0.4 after 200 ms; a frame of zero delta adds nothing. A
/// reliable message restarts when sent and grows only while it is due: its retransmission, due
/// at its packet's loss, competes at 0.051 after the 51 ms frame it was due in, as a fresh
/// message of base 1 would, not at its age.
#[test]
fn a_priority_grows_while_its_message_waits_and_starts_again_once_sent() {
    let priorities = |channel: &mut ChannelSender| {
        let mut candidates = Vec::new();
        channel.collect_send_candidates(&mut candidates);
        candidates
            .iter()
            .map(|candidate| candidate.rank.priority)
            .collect::<Vec<_>>()
    };

    let mut unreliable = channel(ChannelMode::UnorderedUnreliable, true);
    unreliable.buffer(Bytes::from_static(b"m"), 2.0);
    unreliable.update(Duration::from_millis(100));
    assert_eq!(priorities(&mut unreliable), [0.2]);
    unreliable.update(Duration::from_millis(100));
    assert_eq!(priorities(&mut unreliable), [0.4]);
    unreliable.update(Duration::from_millis(0));
    assert_eq!(priorities(&mut unreliable), [0.4]);

    let mut channel = channel(ChannelMode::OrderedReliable, true);
    channel.buffer(Bytes::from_static(b"m"), 1.0);
    channel.update(Duration::from_millis(100));
    let mut candidates = Vec::new();
    channel.collect_send_candidates(&mut candidates);
    assert_eq!(candidates[0].rank.priority, 0.1);
    channel.commit_send(candidates[0].key, 0);
    // Waiting for its packet's fate is not waiting to be sent: priority stays at zero until the
    // loss makes it due.
    channel.update(Duration::from_millis(50));
    assert_eq!(priorities(&mut channel), Vec::<f32>::new());
    channel.receive_loss(SendMessageKey::of_id(MessageId(0), 0));
    channel.update(Duration::from_millis(51));
    assert_eq!(priorities(&mut channel), [0.051]);
}
