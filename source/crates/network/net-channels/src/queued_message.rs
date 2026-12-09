use crate::fragmented_message::{FragmentedMessage, PartState};
use crate::message_id::MessageId;
use crate::message_ref::MessageRef;
use crate::single_body::SingleBody;

/// A message a channel holds until it is sent, or on a reliable channel acknowledged, as a run of
/// parts: one that fits a packet is one part, a fragmented one a part for each fragment, and each
/// part is due, in flight or acknowledged. A key names a part, so no key names a shape the
/// message lacks (11-net-stack/api.md, A state the code cannot reach is a type).
#[derive(Debug)]
pub(crate) enum QueuedMessage {
    Whole { data: SingleBody, state: PartState },
    Fragmented(FragmentedMessage),
}

impl QueuedMessage {
    /// What a queue's entry takes past its message's bytes: the message, and the priorities,
    /// the flag and the due id its queue keeps beside it, which two words hold.
    pub(crate) const ENTRY: usize = size_of::<Self>() + 2 * size_of::<usize>();

    /// What a message of `len` bytes costs the send budget, staged or in its channel's queue: its
    /// bytes and its entry, so that messages of no bytes fill the budget too. A fragmented one's
    /// byte of state for each fragment, which its bytes bound, is not counted, so a message
    /// costs the same before the flush that splits it and after
    /// (11-net-stack/transport.md, A link's queued bytes have a budget).
    pub(crate) const fn cost_of(len: usize) -> usize {
        len + Self::ENTRY
    }

    /// What the message costs the send budget.
    pub(crate) const fn cost(&self) -> usize {
        Self::cost_of(match self {
            Self::Whole { data, .. } => data.bytes.len(),
            Self::Fragmented(message) => message.len(),
        })
    }

    pub(crate) const fn whole(data: SingleBody) -> Self {
        Self::Whole {
            data,
            state: PartState::Unsent,
        }
    }

    pub(crate) const fn set_id(&mut self, id: MessageId) {
        match self {
            Self::Whole { data, .. } => data.id = Some(id),
            Self::Fragmented(message) => message.set_message_id(id),
        }
    }

    pub(crate) const fn is_whole(&self) -> bool {
        matches!(self, Self::Whole { .. })
    }

    /// Part `part`, as a packet writes it: the whole message or one fragment.
    pub(crate) fn part(&self, part: u16) -> MessageRef<'_> {
        match self {
            Self::Whole { data, .. } => {
                debug_assert_eq!(part, 0, "a whole message is its part 0");
                MessageRef::Single(data)
            }
            Self::Fragmented(message) => MessageRef::Fragment(message.fragment(part)),
        }
    }

    /// The first due part, which moves the start of the next search to it.
    pub(crate) fn first_due(&mut self) -> Option<u16> {
        match self {
            Self::Whole { state, .. } => state.is_due().then_some(0),
            Self::Fragmented(message) => message.first_due(),
        }
    }

    /// The first due part at or after `from`.
    pub(crate) fn next_due(&self, from: u16) -> Option<u16> {
        match self {
            Self::Whole { state, .. } => (from == 0 && state.is_due()).then_some(0),
            Self::Fragmented(message) => message.next_due(from),
        }
    }

    /// Records that a packet carries part `part`, and returns whether one carried it before and
    /// was lost.
    pub(crate) fn commit(&mut self, part: u16) -> bool {
        match self {
            Self::Whole { state, .. } => {
                core::mem::replace(state, PartState::InFlight) == PartState::Lost
            }
            Self::Fragmented(message) => message.commit(part),
        }
    }

    /// Applies the loss of the packet that carried part `part`, which is due again unless it was
    /// acknowledged since.
    pub(crate) fn lose(&mut self, part: u16) {
        match self {
            Self::Whole { state, .. } => {
                if *state == PartState::InFlight {
                    *state = PartState::Lost;
                }
            }
            Self::Fragmented(message) => message.lose(part),
        }
    }

    /// Applies the acknowledgement of part `part`, and returns whether it completed the message.
    pub(crate) fn ack(&mut self, part: u16) -> bool {
        match self {
            Self::Whole { state, .. } => {
                core::mem::replace(state, PartState::Acked) != PartState::Acked
            }
            Self::Fragmented(message) => message.ack(part),
        }
    }

    /// Whether it is a fragmented message a packet carried a fragment of, which a newer message
    /// of a sequenced channel does not drop: its receiver holds its partial, and a channel whose
    /// every message a newer one dropped before its last fragment went would deliver none.
    pub(crate) const fn has_fragments_sent(&self) -> bool {
        match self {
            Self::Whole { .. } => false,
            Self::Fragmented(message) => message.is_started(),
        }
    }

    /// Whether a packet carried one of its parts.
    pub(crate) const fn is_started(&self) -> bool {
        match self {
            Self::Whole { state, .. } => !matches!(state, PartState::Unsent),
            Self::Fragmented(message) => message.is_started(),
        }
    }

    /// Whether a packet carried each of its parts.
    pub(crate) fn is_sent(&self) -> bool {
        match self {
            Self::Whole { state, .. } => *state != PartState::Unsent,
            Self::Fragmented(message) => message.is_sent(),
        }
    }
}
