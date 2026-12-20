//! Channel receive state and delivery policies.
use core::num::NonZeroU16;
use std::collections::VecDeque;

use bytes::Bytes;
use campfire_net_core::Instant;
use campfire_net_core::NetTick;
use campfire_vitals::{Counter, SampleWindow};

use crate::channel_message::ChannelMessage;
use crate::channel_mode::ChannelMode;
use crate::channel_reader::ChannelReader;
use crate::channel_setup::ChannelSetup;
use crate::channel_type_id::ChannelTypeId;
use crate::channels_section::ChannelReceived;
use crate::error::ReceiveError;
use crate::fragment_body::FragmentBody;
use crate::fragment_receiver::{
    FragmentCx, FragmentOutcome, FragmentReceiver, PARTIAL_COST, PartialExpiry,
};
use crate::gap_store::GapStore;
use crate::message_id::MessageId;
use crate::message_id_tag::MessageIdTag;
use crate::receive_budget::{Charge, ReceiveBudget, Reservation};
use crate::single_body::SingleBody;

// A reassembled message that waits past a gap keeps a part of its partial's charge, which
// covers its bytes by its buffer and its slot by the partial's.
const _: () = assert!(GapStore::<ChannelMessage>::SLOT <= PARTIAL_COST);

/// The receiving half of one registered transport channel.
///
/// Fragment reassembly and time bookkeeping are shared by every delivery mode. Only the policy
/// for accepting and exposing completed messages varies through the private state enum.
#[derive(Debug)]
pub struct ChannelReceiver {
    channel_type_id: ChannelTypeId,
    /// The channel's type name, for the traces of what it receives.
    name: &'static str,
    setup: ChannelSetup,
    /// The layer that reads its messages.
    reader: ChannelReader,
    fragments: FragmentReceiver,
    current_time: Instant,
    state: ReceiveState,
    /// This channel's messages and fragments parsed from received packets.
    received_messages: Counter,
    /// Their bytes.
    pub(crate) received_bytes: Counter,
    /// The unreliable messages dropped as its ready list held its count.
    dropped: Counter,
}

#[derive(Debug)]
enum ReceiveState {
    UnreliableUnordered {
        ready: VecDeque<ChannelMessage>,
    },
    /// Both sequenced modes: only the newest message is delivered, so an older one, or another
    /// copy of the newest completed one, is dropped on arrival.
    Sequenced {
        ready: Option<ChannelMessage>,
        newest_seen: Option<MessageId>,
        /// Outlives `ready`: taking a message for delivery must not make a later copy of it,
        /// a retransmission or a duplicated packet, eligible again.
        newest_completed: Option<MessageId>,
    },
    ReliableUnordered {
        /// The oldest id not received: every id before it was.
        pending: MessageId,
        /// Completed messages in completion order, as required by unordered delivery.
        ready: VecDeque<ChannelMessage>,
        /// The ids past `pending` received, which suppress a copy.
        received: GapStore<MessageId>,
    },
    ReliableOrdered {
        /// The next id to deliver: every id before it is in `ready` or was read.
        pending: MessageId,
        /// The messages before `pending` that were not read, in order.
        ready: VecDeque<ChannelMessage>,
        /// The completed messages past `pending`, none of which holds a packet's bytes.
        waiting: GapStore<ChannelMessage>,
    },
}

/// Whether a received message was stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BufferOutcome {
    /// Stored, or refused as a copy or as older than the channel delivers, or an unreliable one
    /// dropped as its channel held its count: either way the packet may be accepted.
    Stored,
    /// The receive budget, or a reliable channel's list of messages ready to be read, had no
    /// room for it; its packet is not accepted, so it gets no ACK, and its sender sends it again.
    OverBudget,
}

/// What became of a completed message the channel admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Completed {
    Stored,
    /// An unreliable message its channel's full ready list had no room for.
    Dropped,
    OverBudget,
}

/// Where a completed message's bytes come from.
#[derive(Debug)]
enum Origin {
    /// A slice of its packet, which a store past the packet copies, as the slice pins the
    /// packet's chunk, and charges.
    Packet,
    /// A reassembly buffer the message owns alone, with what its partial was charged.
    Partial(Charge),
}

impl Origin {
    /// Gives back what the message was charged, as it is delivered.
    const fn release(self, budget: &mut ReceiveBudget) {
        if let Self::Partial(charge) = self {
            budget.release(charge);
        }
    }

    /// The charge of the `bytes` a store past a gap costs: a part of a partial's, which holds
    /// them, or a limited reservation, none when the budget has no room for it.
    const fn charge(self, bytes: usize, budget: &mut ReceiveBudget) -> Option<Charge> {
        match self {
            Self::Packet => budget.reserve(Reservation::Limited, bytes),
            Self::Partial(charge) => Some(budget.shrink(charge, bytes)),
        }
    }
}

/// Whether a received message enters the channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MessageAdmission {
    Refuse,
    Admit,
    /// An id past the window an honest sender keeps ahead of the id this end waits for.
    Violation,
    /// Admitted as the newest message of a sequenced channel, which supersedes every older one.
    AdmitNewest(MessageId),
}

impl ChannelReceiver {
    pub(crate) fn new(
        channel_type_id: ChannelTypeId,
        name: &'static str,
        setup: &ChannelSetup,
        reader: ChannelReader,
    ) -> Self {
        // Each list of messages ready to be read is reserved at the channel's count: its reader
        // takes them each frame, and a reliable channel's ids in a frame lie within the count
        // past the one it waited for (11-net-stack/transport.md, A channel holds a count of
        // messages).
        let slots = setup.max_messages_len();
        let state = match setup.mode {
            ChannelMode::UnorderedUnreliable => ReceiveState::UnreliableUnordered {
                ready: VecDeque::with_capacity(slots),
            },
            ChannelMode::SequencedUnreliable | ChannelMode::SequencedReliable => {
                ReceiveState::Sequenced {
                    ready: None,
                    newest_seen: None,
                    newest_completed: None,
                }
            }
            ChannelMode::UnorderedReliable => ReceiveState::ReliableUnordered {
                pending: MessageId::default(),
                ready: VecDeque::with_capacity(slots),
                received: GapStore::default(),
            },
            ChannelMode::OrderedReliable => ReceiveState::ReliableOrdered {
                pending: MessageId::default(),
                ready: VecDeque::with_capacity(slots),
                waiting: GapStore::default(),
            },
        };
        Self {
            channel_type_id,
            name,
            setup: *setup,
            reader,
            fragments: FragmentReceiver::new(),
            current_time: Instant::ZERO,
            state,
            received_messages: Counter::default(),
            received_bytes: Counter::default(),
            dropped: Counter::default(),
        }
    }

    /// Drops every partial and completed message, as a new receiver with the same setup
    /// starts; its counts go on.
    pub(crate) fn reset(&mut self) {
        let fresh = Self::new(self.channel_type_id, self.name, &self.setup, self.reader);
        let old = core::mem::replace(self, fresh);
        self.received_messages = old.received_messages;
        self.received_bytes = old.received_bytes;
        self.dropped = old.dropped;
    }

    /// Counts a message or fragment of `len` bytes that a packet carried.
    pub(crate) fn count(&mut self, len: usize) {
        self.received_messages.add(1);
        self.received_bytes
            .add(u64::try_from(len).expect("a message's length fits 64 bits"));
    }

    /// What the channel read in `window`.
    pub(crate) fn take_vitals(&mut self, window: SampleWindow) -> ChannelReceived {
        ChannelReceived {
            name: self.name.into(),
            messages: self.received_messages.take(window),
            bytes: self.received_bytes.take(window),
            dropped: self.dropped.take(window),
        }
    }

    /// The layer that reads its messages (11-net-stack/transport.md, A channel has one reader).
    pub const fn reader(&self) -> ChannelReader {
        self.reader
    }

    /// The type-level channel key associated with this channel.
    pub const fn channel_type_id(&self) -> ChannelTypeId {
        self.channel_type_id
    }

    /// The channel's type name.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Starts a frame at `now`, at which a partial that expires and got no fragment for too
    /// long goes, and an ordered channel delivers what waited for room in its ready list.
    pub(crate) fn update(&mut self, now: Instant, budget: &mut ReceiveBudget) {
        self.current_time = now;
        if self.state.expires_fragments() {
            self.fragments.cleanup(now, budget);
        }
        self.state.fill(self.setup.max_messages_len(), budget);
    }

    /// What a completed message's push gives a packet's read, counting a drop.
    const fn settle(&mut self, completed: Completed) -> BufferOutcome {
        match completed {
            Completed::Stored => BufferOutcome::Stored,
            Completed::Dropped => {
                self.dropped.add(1);
                BufferOutcome::Stored
            }
            Completed::OverBudget => BufferOutcome::OverBudget,
        }
    }

    /// Whether each single message of this channel carries its id.
    pub(crate) const fn single_tag(&self) -> MessageIdTag {
        self.setup.mode.single_tag()
    }

    /// Whether the channel tells a message from its copy, which every mode's ids do but an
    /// unordered unreliable channel's whole messages, which carry none.
    pub(crate) const fn marks_copies(&self) -> bool {
        !matches!(self.state, ReceiveState::UnreliableUnordered { .. })
    }

    /// The bytes a peer can make this channel hold past the receive budget
    /// ([`ChannelSetup::held_past_budget`]).
    pub(crate) const fn held_past_budget(&self) -> usize {
        self.setup.held_past_budget()
    }

    /// Stores a received whole message, of an id when [`Self::single_tag`] tags it, charging what it
    /// leaves undelivered to `budget`; a message the budget has no room for is not stored, and its
    /// packet must not be acked. A message no honest peer sends breaks the protocol.
    pub(crate) fn receive_single(
        &mut self,
        single: SingleBody,
        tick: NetTick,
        budget: &mut ReceiveBudget,
    ) -> Result<BufferOutcome, ReceiveError> {
        let message_id = single.id;
        match self.state.admit(message_id, self.setup.max_messages) {
            MessageAdmission::Refuse => return Ok(BufferOutcome::Stored),
            MessageAdmission::Violation => return Err(ReceiveError::PastWindow),
            MessageAdmission::Admit => {}
            MessageAdmission::AdmitNewest(newest) => {
                self.fragments.discard_older_than(newest, budget);
            }
        }
        let slots = self.setup.max_messages_len();
        if self.state.is_full(slots) {
            return Ok(BufferOutcome::OverBudget);
        }
        let message = ChannelMessage {
            tick,
            bytes: single.bytes,
            message_id,
        };
        let completed = self
            .state
            .push_completed(message, Origin::Packet, slots, budget);
        let outcome = self.settle(completed);
        // A partial of its id would never complete: its fragments are copies from now on.
        if outcome == BufferOutcome::Stored
            && let Some(id) = message_id
        {
            self.fragments.remove(id, budget);
        }
        Ok(outcome)
    }

    /// Stores a received fragment, as [`Self::receive_single`] stores a whole message; a
    /// fragment no honest peer sends breaks the protocol.
    pub(crate) fn receive_fragment(
        &mut self,
        fragment: FragmentBody,
        tick: NetTick,
        budget: &mut ReceiveBudget,
    ) -> Result<BufferOutcome, ReceiveError> {
        let message_id = Some(fragment.message_id);
        match self.state.admit(message_id, self.setup.max_messages) {
            MessageAdmission::Refuse => return Ok(BufferOutcome::Stored),
            MessageAdmission::Violation => return Err(ReceiveError::PastWindow),
            MessageAdmission::Admit => {}
            MessageAdmission::AdmitNewest(newest) => {
                self.fragments.discard_older_than(newest, budget);
            }
        }
        let slots = self.setup.max_messages_len();
        if self.state.is_full(slots) {
            return Ok(BufferOutcome::OverBudget);
        }
        let cx = FragmentCx {
            expiry: if self.state.expires_fragments() {
                PartialExpiry::Since(self.current_time)
            } else {
                PartialExpiry::Never
            },
            max_message_len: self.setup.max_message_len,
            reservation: if self.state.is_head(message_id) {
                Reservation::Head
            } else {
                Reservation::Limited
            },
        };
        match self
            .fragments
            .receive_fragment(fragment, tick, &cx, budget)?
        {
            FragmentOutcome::Pending => Ok(BufferOutcome::Stored),
            FragmentOutcome::OverBudget => Ok(BufferOutcome::OverBudget),
            // Its partial's charge holds it: the message is kept whatever room is left.
            FragmentOutcome::Complete {
                tick,
                bytes,
                charge,
            } => {
                let message = ChannelMessage {
                    tick,
                    bytes,
                    message_id,
                };
                let completed =
                    self.state
                        .push_completed(message, Origin::Partial(charge), slots, budget);
                Ok(self.settle(completed))
            }
        }
    }

    /// Removes and returns the next message accepted by the channel's delivery policy.
    pub fn read_message(&mut self) -> Option<ChannelMessage> {
        self.state.read_message()
    }
}

impl ReceiveState {
    /// Only an unreliable unordered channel expires partial messages by time. A reliable
    /// channel's acked fragments are never resent, so expiring its partial would lose the
    /// message; a sequenced channel drops a partial once a newer message supersedes it.
    const fn expires_fragments(&self) -> bool {
        matches!(self, Self::UnreliableUnordered { .. })
    }

    /// Whether a reliable channel's list of messages ready to be read holds its `slots`, so it
    /// takes no message, whole or in part, until its reader reads one: a message it took would
    /// either pass the count or, a fragment's, be lost with its acknowledged fragments.
    fn is_full(&self, slots: usize) -> bool {
        match self {
            Self::ReliableUnordered { ready, .. } | Self::ReliableOrdered { ready, .. } => {
                ready.len() >= slots
            }
            Self::UnreliableUnordered { .. } | Self::Sequenced { .. } => false,
        }
    }

    /// Moves to an ordered channel's ready list, up to its `slots`, the messages that waited
    /// past a full one.
    fn fill(&mut self, slots: usize, budget: &mut ReceiveBudget) {
        if let Self::ReliableOrdered {
            pending,
            ready,
            waiting,
        } = self
        {
            while ready.len() < slots
                && let Some(next) = waiting.pop(*pending, budget)
            {
                ready.push_back(next);
                *pending += 1;
            }
        }
    }

    /// Whether `message_id` is the message an ordered channel delivers next.
    fn is_head(&self, message_id: Option<MessageId>) -> bool {
        matches!(self, Self::ReliableOrdered { pending, .. } if Some(*pending) == message_id)
    }

    /// Whether a reliable message of `message_id` enters a channel of `window` messages that
    /// waits for `pending`: one before it, or `held`, came already; one at a distance of the
    /// window or more is a claim no honest sender makes, as its window of unacked ids starts at
    /// or before `pending`.
    fn reliable(
        window: NonZeroU16,
        pending: MessageId,
        message_id: MessageId,
        held: impl FnOnce(MessageId) -> bool,
    ) -> MessageAdmission {
        let distance = message_id - pending;
        if distance < 0 || held(message_id) {
            MessageAdmission::Refuse
        } else if distance.unsigned_abs() >= window.get() {
            MessageAdmission::Violation
        } else {
            MessageAdmission::Admit
        }
    }

    /// Whether a message of `message_id` enters a channel of `window` messages, which a channel
    /// of ids always has.
    fn admit(&mut self, message_id: Option<MessageId>, window: NonZeroU16) -> MessageAdmission {
        match self {
            Self::UnreliableUnordered { .. } => MessageAdmission::Admit,
            Self::ReliableUnordered {
                pending, received, ..
            } => {
                let message_id = message_id.expect("a reliable message has an id");
                Self::reliable(window, *pending, message_id, |id| received.contains(id))
            }
            Self::ReliableOrdered {
                pending, waiting, ..
            } => {
                let message_id = message_id.expect("a reliable message has an id");
                Self::reliable(window, *pending, message_id, |id| waiting.contains(id))
            }
            Self::Sequenced {
                newest_seen,
                newest_completed,
                ..
            } => {
                let message_id = message_id.expect("a sequenced message has an id");
                if *newest_completed == Some(message_id) {
                    return MessageAdmission::Refuse;
                }
                match *newest_seen {
                    Some(newest) if message_id - newest < 0 => MessageAdmission::Refuse,
                    Some(newest) if message_id == newest => MessageAdmission::Admit,
                    // The message that waits to be read stays until this one completes, which
                    // a fragment of it lost for good never does.
                    _ => {
                        *newest_seen = Some(message_id);
                        MessageAdmission::AdmitNewest(message_id)
                    }
                }
            }
        }
    }

    /// Stores a completed `message` that its admission let in, into a reliable channel's ready
    /// list that is not full. A message past a gap holds a charge, its partial's or a limited
    /// one, and is not stored when the budget refuses that one; a delivered message holds none.
    /// An unreliable message past the `slots` of its ready list is dropped.
    fn push_completed(
        &mut self,
        message: ChannelMessage,
        origin: Origin,
        slots: usize,
        budget: &mut ReceiveBudget,
    ) -> Completed {
        debug_assert!(!self.is_full(slots), "a full channel takes no message");
        match self {
            Self::UnreliableUnordered { ready } => {
                origin.release(budget);
                if ready.len() >= slots {
                    return Completed::Dropped;
                }
                ready.push_back(ChannelMessage {
                    message_id: None,
                    ..message
                });
            }
            Self::Sequenced {
                ready,
                newest_seen,
                newest_completed,
            } => {
                origin.release(budget);
                let message_id = message.message_id.expect("sequenced messages have ids");
                if *newest_completed == Some(message_id)
                    || newest_seen.is_some_and(|newest| message_id - newest < 0)
                {
                    return Completed::Stored;
                }
                *newest_completed = Some(message_id);
                *ready = Some(message);
            }
            Self::ReliableUnordered {
                pending,
                ready,
                received,
            } => {
                let message_id = message.message_id.expect("reliable messages have ids");
                if message_id == *pending {
                    origin.release(budget);
                    *pending += 1;
                    while received.pop(*pending, budget).is_some() {
                        *pending += 1;
                    }
                } else {
                    let Some(charge) = origin.charge(GapStore::cost(&message_id), budget) else {
                        return Completed::OverBudget;
                    };
                    received.insert(message_id, charge);
                }
                ready.push_back(message);
            }
            Self::ReliableOrdered {
                pending,
                ready,
                waiting,
            } => {
                let message_id = message.message_id.expect("reliable messages have ids");
                if message_id != *pending {
                    let pins_packet = matches!(origin, Origin::Packet);
                    let Some(charge) = origin.charge(GapStore::cost(&message), budget) else {
                        return Completed::OverBudget;
                    };
                    let held = if pins_packet {
                        ChannelMessage {
                            bytes: Bytes::copy_from_slice(&message.bytes),
                            ..message
                        }
                    } else {
                        message
                    };
                    waiting.insert(held, charge);
                    return Completed::Stored;
                }
                origin.release(budget);
                ready.push_back(message);
                *pending += 1;
                self.fill(slots, budget);
            }
        }
        Completed::Stored
    }

    fn read_message(&mut self) -> Option<ChannelMessage> {
        match self {
            Self::UnreliableUnordered { ready } => ready.pop_front(),
            Self::Sequenced { ready, .. } => ready.take(),
            Self::ReliableUnordered { ready, .. } | Self::ReliableOrdered { ready, .. } => {
                ready.pop_front()
            }
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::channel_receiver::ChannelReceiver;

    impl ChannelReceiver {
        /// Fragmented messages with some fragments still missing.
        pub(crate) fn partial_fragments(&self) -> usize {
            self.fragments.partial_len()
        }
    }
}

#[cfg(test)]
mod tests;
