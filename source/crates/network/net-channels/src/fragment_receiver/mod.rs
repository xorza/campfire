//! Fragment validation and reassembly for channel receives.
use core::time::Duration;
use std::collections::BTreeMap;

use bytes::Bytes;
use campfire_net_core::Instant;
use campfire_net_core::NetTick;
use tracing::trace;

use crate::error::ReceiveError;
use crate::fragment_body::FragmentBody;
use crate::message_id::MessageId;
use crate::packet::MAX_FRAGMENTS;
use crate::receive_budget::{Charge, ReceiveBudget, Reservation};

type Result<T> = core::result::Result<T, ReceiveError>;

/// The fragmented messages of a channel being built again, each taking its fragments' length from
/// its fragments, as its sender derives it from its own link (11-net-stack/transport.md, A
/// receiver learns each message's fragment size from its fragments).
#[derive(Debug)]
pub(crate) struct FragmentReceiver {
    /// By the raw id, in a tree: the peer picks the ids, and a tree keeps a search a logarithm
    /// of them for any keys, as `Admission`'s does, which a hashed map with a fixed seed does not.
    fragment_messages: BTreeMap<u16, FragmentConstructor>,
}

/// What a partial message costs the receive budget past the bytes it holds: its slot in the
/// receiver's map.
pub(crate) const PARTIAL_COST: usize = ReceiveBudget::slot::<u16, FragmentConstructor>();

/// How long an expiring partial waits for a fragment before its other fragments count as lost.
const DISCARD_AFTER: Duration = Duration::from_millis(3000);

/// The most a partial of a channel whose largest message is `max_message_len` is charged: its
/// slot, its buffer, which holds no more than the message, and a bit of receipt for each
/// fragment, of which every one holds a byte.
pub(crate) const fn partial_max(max_message_len: usize) -> usize {
    let fragments = if max_message_len < MAX_FRAGMENTS {
        max_message_len
    } else {
        MAX_FRAGMENTS
    };
    // Saturating, for the largest message of a setup its registry is yet to refuse.
    (PARTIAL_COST + fragments.div_ceil(64) * size_of::<u64>()).saturating_add(max_message_len)
}

/// What a received fragment is checked and stored against.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FragmentCx {
    pub(crate) expiry: PartialExpiry,
    /// The channel's largest message.
    pub(crate) max_message_len: usize,
    pub(crate) reservation: Reservation,
}

/// When a partial message expires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PartialExpiry {
    /// The partial waits for its fragments forever: its channel resends or supersedes them.
    Never,
    /// The partial ages from this arrival of one of its fragments, and goes once it is
    /// [`DISCARD_AFTER`] old.
    Since(Instant),
}

/// What became of a received fragment.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FragmentOutcome {
    /// The fragment is stored, or was received before; the message is not complete yet.
    Pending,
    /// The fragment completed the message, which carries the tick of its first fragment and
    /// what its partial was charged.
    Complete {
        tick: NetTick,
        bytes: Bytes,
        charge: Charge,
    },
    /// The fragment would have opened a partial message the receive budget has no room for.
    OverBudget,
}

impl FragmentReceiver {
    pub(crate) const fn new() -> Self {
        Self {
            fragment_messages: BTreeMap::new(),
        }
    }

    /// Discards each expiring partial message whose latest fragment arrived [`DISCARD_AFTER`]
    /// or longer before `now`: its other fragments were most likely lost.
    pub(crate) fn cleanup(&mut self, now: Instant, budget: &mut ReceiveBudget) {
        self.fragment_messages.retain(|_, constructor| {
            let keep = match constructor.expiry {
                PartialExpiry::Never => true,
                PartialExpiry::Since(received) => {
                    now.saturating_duration_since(received) < DISCARD_AFTER
                }
            };
            if !keep {
                budget.release(constructor.charge.take());
            }
            keep
        });
    }

    /// Drops the partial messages older than `newest`, which a sequenced channel never delivers:
    /// the half of the id space before it, as the wrapping distance orders them, which is one or
    /// two ranges of the raw ids.
    pub(crate) fn discard_older_than(&mut self, newest: MessageId, budget: &mut ReceiveBudget) {
        const HALF: u16 = 1 << 15;
        let newest = newest.0;
        let mut kept = self.fragment_messages.split_off(&newest);
        // The ids from `newest` up to the half past it are newer; past the half, older.
        if let Some(past_half) = newest.checked_add(HALF) {
            let older = kept.split_off(&past_half);
            self.fragment_messages.extend(older);
        } else {
            // The newer half wraps past `u16::MAX`: its rest is the low ids below the half's end.
            let wrapped = newest.wrapping_add(HALF);
            let mut low = core::mem::take(&mut self.fragment_messages);
            let older = low.split_off(&wrapped);
            kept.extend(low);
            self.fragment_messages = older;
        }
        for constructor in self.fragment_messages.values_mut() {
            budget.release(constructor.charge.take());
        }
        self.fragment_messages = kept;
    }

    /// Drops the partial of `message_id`, if one is held.
    pub(crate) fn remove(&mut self, message_id: MessageId, budget: &mut ReceiveBudget) {
        if let Some(constructor) = self.fragment_messages.remove(&message_id.0) {
            budget.release(constructor.charge);
        }
    }

    /// Stores a fragment of a fragmented message, and returns the message once its last one
    /// came, with the tick of the first fragment received.
    ///
    /// A fragment whose message could not fit `max_message_len` is refused before anything is
    /// allocated for it: its count alone when it comes first, and `(count - 1) * fragment_len + 1`
    /// once a non-final fragment gives the size. A count under 2 is one no sender writes, as a
    /// message that fits one fragment goes whole.
    pub(crate) fn receive_fragment(
        &mut self,
        fragment: FragmentBody,
        remote_sent_tick: NetTick,
        cx: &FragmentCx,
        budget: &mut ReceiveBudget,
    ) -> Result<FragmentOutcome> {
        let fragments = fragment.fragments.0.get();
        let fragment_index = fragment.fragment_index.0.get();
        if fragments < 2 {
            return Err(ReceiveError::InvalidFragmentCount { fragments });
        }
        if fragment_index >= fragments {
            return Err(ReceiveError::InvalidFragmentIndex {
                fragment_index,
                fragments,
            });
        }
        // Every fragment holds at least one byte, so a message of more fragments than bytes
        // allowed can not fit; no sender splits a message into more than `MAX_FRAGMENTS`.
        let fragments = usize::try_from(fragments)
            .ok()
            .filter(|&count| count <= cx.max_message_len.min(MAX_FRAGMENTS))
            .ok_or(ReceiveError::FragmentCountTooLarge {
                fragments,
                max_message_len: cx.max_message_len,
            })?;
        let fragment_index = usize::try_from(fragment_index).unwrap();
        if fragment.bytes.is_empty() {
            return Err(ReceiveError::EmptyFragment);
        }

        let message_id = fragment.message_id;
        let constructor = self
            .fragment_messages
            .entry(message_id.0)
            .or_insert_with(|| FragmentConstructor::new(remote_sent_tick, fragments));
        if constructor.fragments != fragments {
            return Err(ReceiveError::FragmentCountMismatch {
                expected: constructor.fragments,
                actual: fragments,
            });
        }

        match constructor.receive_fragment(fragment_index, fragment.bytes, cx, budget) {
            Ok(Stored::Pending) => Ok(FragmentOutcome::Pending),
            Ok(Stored::Complete(bytes)) => {
                let constructor = self
                    .fragment_messages
                    .remove(&message_id.0)
                    .expect("the partial that completed is held");
                Ok(FragmentOutcome::Complete {
                    tick: constructor.tick,
                    bytes,
                    charge: constructor.charge,
                })
            }
            Ok(Stored::OverBudget) => {
                if constructor.received_fragments == 0 {
                    self.remove(message_id, budget);
                }
                Ok(FragmentOutcome::OverBudget)
            }
            Err(error) => {
                self.remove(message_id, budget);
                Err(error)
            }
        }
    }
}

/// What a constructor did with one fragment.
#[derive(Debug)]
enum Stored {
    Pending,
    Complete(Bytes),
    OverBudget,
}

/// A fragmented message being built again from its fragments.
#[derive(Debug)]
pub(super) struct FragmentConstructor {
    fragments: usize,
    received_fragments: usize,
    layout: FragmentLayout,

    tick: NetTick,
    expiry: PartialExpiry,
    /// What the receive budget was charged for this partial.
    charge: Charge,
}

/// Where each fragment of a message goes in the reassembled message.
#[derive(Debug, Clone)]
enum FragmentLayout {
    /// No non-final fragment was received, so the sender's fragment size is not known yet. The
    /// final fragment waits here when it arrives first, because its offset depends on that size;
    /// it is the only fragment that can have arrived, so nothing else records receipts.
    Unknown {
        final_fragment: Option<Bytes>,
    },
    Known(ReassemblyBuffer),
}

/// The message bytes, with the fragment size of the first non-final fragment received. The sender
/// splits a message into fragments of one size, so every other non-final fragment must have it too.
#[derive(Debug, Clone)]
struct ReassemblyBuffer {
    fragment_len: usize,
    bytes: Vec<u8>,
    /// Bit `i % 64` of word `i / 64` is set once fragment `i` is written.
    received: Vec<u64>,
}

impl FragmentConstructor {
    pub(super) const fn new(tick: NetTick, fragments: usize) -> Self {
        Self {
            fragments,
            received_fragments: 0,
            layout: FragmentLayout::Unknown {
                final_fragment: None,
            },
            tick,
            expiry: PartialExpiry::Never,
            charge: Charge::NONE,
        }
    }

    fn receive_fragment(
        &mut self,
        fragment_index: usize,
        bytes: Bytes,
        cx: &FragmentCx,
        budget: &mut ReceiveBudget,
    ) -> Result<Stored> {
        self.expiry = cx.expiry;
        let max_message_len = cx.max_message_len;
        let is_last_fragment = fragment_index == self.fragments - 1;
        if !is_last_fragment {
            if !self.learn_fragment_len(bytes.len(), cx, budget)? {
                return Ok(Stored::OverBudget);
            }
        } else if let FragmentLayout::Known(buffer) = &self.layout {
            if bytes.len() > buffer.fragment_len {
                return Err(ReceiveError::InvalidFinalFragmentLen {
                    actual: bytes.len(),
                    max: buffer.fragment_len,
                });
            }
            // Within the bound, as the whole fragments and a byte were when they gave the size.
            let len = (self.fragments - 1) * buffer.fragment_len + bytes.len();
            if len > max_message_len {
                return Err(ReceiveError::MessageTooLarge {
                    min_len: len,
                    max_message_len,
                });
            }
        }

        match &mut self.layout {
            FragmentLayout::Known(buffer) => {
                if !buffer.mark_received(fragment_index) {
                    return Ok(Stored::Pending);
                }
                buffer.write(fragment_index, is_last_fragment, &bytes);
                self.received_fragments += 1;
                if self.received_fragments == self.fragments {
                    trace!("Received all fragments!");
                    // To its length: the buffer had room for a whole final fragment, and a
                    // message that waits past a gap is charged its bytes, not that room.
                    let mut bytes = core::mem::take(&mut buffer.bytes);
                    bytes.shrink_to_fit();
                    return Ok(Stored::Complete(bytes.into()));
                }
            }
            FragmentLayout::Unknown { final_fragment } => {
                if final_fragment.is_some() {
                    return Ok(Stored::Pending);
                }
                // The other fragments hold at least a byte each before it.
                let min_len = self.fragments - 1 + bytes.len();
                if min_len > max_message_len {
                    return Err(ReceiveError::MessageTooLarge {
                        min_len,
                        max_message_len,
                    });
                }
                if !charge_to(&mut self.charge, PARTIAL_COST + bytes.len(), cx, budget) {
                    return Ok(Stored::OverBudget);
                }
                // A copy, as the partial outlives its packet.
                *final_fragment = Some(Bytes::copy_from_slice(&bytes));
                // The final fragment alone of several completes nothing: the layout is known
                // once a non-final one arrives.
                self.received_fragments += 1;
            }
        }
        Ok(Stored::Pending)
    }

    /// Checks a non-final fragment's length against the message's fragment size, or makes it the
    /// message's fragment size if it is the first non-final fragment, and returns false when the
    /// budget has no room for the buffer that size needs.
    fn learn_fragment_len(
        &mut self,
        fragment_len: usize,
        cx: &FragmentCx,
        budget: &mut ReceiveBudget,
    ) -> Result<bool> {
        let max_message_len = cx.max_message_len;
        let final_fragment = match &mut self.layout {
            FragmentLayout::Known(buffer) => {
                return if fragment_len == buffer.fragment_len {
                    Ok(true)
                } else {
                    Err(ReceiveError::InvalidNonFinalFragmentLen {
                        actual: fragment_len,
                        expected: buffer.fragment_len,
                    })
                };
            }
            FragmentLayout::Unknown { final_fragment } => final_fragment,
        };
        if let Some(final_fragment) = final_fragment
            && final_fragment.len() > fragment_len
        {
            return Err(ReceiveError::InvalidFinalFragmentLen {
                actual: final_fragment.len(),
                max: fragment_len,
            });
        }
        // The smallest message these fragments describe: every non-final fragment full, and a
        // final fragment of one byte, or of its own length once it arrived.
        let final_len = final_fragment.as_ref().map_or(1, Bytes::len);
        let min_len = (self.fragments - 1)
            .checked_mul(fragment_len)
            .and_then(|len| len.checked_add(final_len))
            .filter(|&len| len <= max_message_len)
            .ok_or_else(|| ReceiveError::MessageTooLarge {
                min_len: (self.fragments - 1)
                    .saturating_mul(fragment_len)
                    .saturating_add(final_len),
                max_message_len,
            })?;
        // Every fragment whole, and no more than the channel's largest message, which a final
        // fragment that long would pass.
        let capacity = (min_len - final_len + fragment_len).min(max_message_len);
        let words = self.fragments.div_ceil(64);
        // A final fragment already charged its own length, which the buffer takes over.
        if !charge_to(
            &mut self.charge,
            PARTIAL_COST + capacity + words * size_of::<u64>(),
            cx,
            budget,
        ) {
            return Ok(false);
        }

        let mut buffer = ReassemblyBuffer {
            fragment_len,
            bytes: vec![0; capacity],
            received: vec![0; words],
        };
        if let Some(final_fragment) = final_fragment.take() {
            buffer.mark_received(self.fragments - 1);
            buffer.write(self.fragments - 1, true, &final_fragment);
        }
        self.layout = FragmentLayout::Known(buffer);
        Ok(true)
    }
}

/// Charges a partial up to `total` bytes, as `cx` reserves them, and returns false when the
/// budget has no room for them.
const fn charge_to(
    charge: &mut Charge,
    total: usize,
    cx: &FragmentCx,
    budget: &mut ReceiveBudget,
) -> bool {
    let more = total.saturating_sub(charge.bytes());
    let Some(more) = budget.reserve(cx.reservation, more) else {
        return false;
    };
    charge.add(more);
    true
}

impl ReassemblyBuffer {
    /// Records fragment `index` as received, and returns false when it was received before.
    fn mark_received(&mut self, index: usize) -> bool {
        let (word, bit) = (index / 64, 1 << (index % 64));
        let new = self.received[word] & bit == 0;
        self.received[word] |= bit;
        new
    }

    /// `fragment` must hold `fragment_len` bytes, or at most that many if it is the final one.
    fn write(&mut self, fragment_index: usize, is_last_fragment: bool, fragment: &[u8]) {
        // Within the buffer: it holds every whole fragment, and a final one to the channel's
        // largest message, until the final fragment shortens it.
        let start = fragment_index * self.fragment_len;
        let end = start + fragment.len();
        if is_last_fragment {
            self.bytes.truncate(end);
        }
        self.bytes[start..end].copy_from_slice(fragment);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::fragment_receiver::FragmentReceiver;

    impl FragmentReceiver {
        pub(crate) fn partial_len(&self) -> usize {
            self.fragment_messages.len()
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod bench;
#[cfg(test)]
mod tests;
