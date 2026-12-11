use core::num::{NonZeroU16, NonZeroUsize};
use core::time::Duration;

use campfire_net_core::RegistryHasher;

use crate::channel_mode::ChannelMode;
use crate::fragment_receiver;
use crate::packet::{FRAGMENT_LEN, MAX_FRAGMENTS};
use crate::receive_budget::DEFAULT_RECEIVE_BUDGET;
use crate::wire::SEND_WINDOW;

/// How a channel delivers: its mode, direction and send interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelSetup {
    /// The ordering and reliability guarantees of the channel.
    pub mode: ChannelMode,
    /// How often should we try to send messages on this channel.
    /// Set to `Duration::default()` to send messages every frame if possible.
    pub send_frequency: Duration,
    /// The channel's weight when the packet session's budget cannot send every message: the
    /// messages go from the highest message priority times channel priority down.
    pub priority: f32,
    /// Whether unreliable messages that the packet session's budget left unsent should remain
    /// queued for a later send flush.
    ///
    /// This only controls what the budget holds back. Once a message goes to the packet session,
    /// its retransmission is determined by [`ChannelMode`]. Reliable channels always retain locally
    /// unsent messages regardless of this setting. If any fragment of an unreliable message has
    /// already been admitted, its remaining fragments are also retained to avoid guaranteeing an
    /// incomplete local send.
    pub retry_unsent_messages: bool,
    /// The largest message this channel carries.
    ///
    /// A larger send is refused with [`SendRefusal::MessageTooLarge`]; a peer whose fragments
    /// claim a larger message breaks the protocol. It bounds what one partial message makes the
    /// receiver allocate.
    ///
    /// [`SendRefusal::MessageTooLarge`]: crate::error::SendRefusal::MessageTooLarge
    pub max_message_len: usize,
    /// The most messages the channel holds at each end: a sender's staged and queued ones, on a
    /// reliable channel until each is acknowledged, and a receiver's ready to be read and the
    /// ids a reliable one takes ahead of the one it waits for. Each list is reserved at it as the
    /// link opens, so no frame grows one, and a send past it is refused with
    /// [`SendRefusal::ChannelFull`] (11-net-stack/transport.md, A channel holds a count
    /// of messages). At most [`SEND_WINDOW`], the ids a reliable channel's wire keeps apart.
    ///
    /// [`SendRefusal::ChannelFull`]: crate::error::SendRefusal::ChannelFull
    pub max_messages: NonZeroU16,
}

/// The default [`ChannelSetup::max_message_len`], 512 KiB, which GameNetworkingSockets'
/// `RecvMaxMessageSize` also uses.
pub(crate) const DEFAULT_MAX_MESSAGE_LEN: usize = 512 * 1024;

/// The default [`ChannelSetup::max_messages`], 1024, which yojimbo's channels' send and receive
/// queues also hold.
pub(crate) const DEFAULT_MAX_MESSAGES: NonZeroU16 = NonZeroU16::new(1024).unwrap();

// A message the receive budget holds goes in `MAX_FRAGMENTS` fragments of a link of the default
// payload, so the budget bounds a channel's message alone.
const _: () = assert!(DEFAULT_RECEIVE_BUDGET <= MAX_FRAGMENTS * FRAGMENT_LEN);

impl ChannelSetup {
    /// Asserts that the receive budget holds a partial of this channel's largest message, which
    /// no link could receive otherwise, as a registry's seal checks each channel
    /// (11-net-stack/transport.md, Each link's `Channels` has one receive budget).
    pub fn assert_bounds(&self) {
        assert!(
            self.max_messages.get() <= SEND_WINDOW,
            "a channel's {} messages pass the {SEND_WINDOW} ids its wire keeps apart",
            self.max_messages
        );
        let partial = fragment_receiver::partial_max(self.max_message_len);
        assert!(
            partial <= DEFAULT_RECEIVE_BUDGET,
            "a partial of a channel's {}-byte message, {partial} bytes, passes the receive \
             budget of {DEFAULT_RECEIVE_BUDGET} bytes",
            self.max_message_len
        );
    }

    /// The bytes a peer can make a link hold for this channel past its receive budget: the
    /// partial of the message an ordered channel delivers next, which the budget never refuses,
    /// as nothing behind it is delivered before it (11-net-stack/transport.md, A link holds its
    /// budget and one partial for each ordered channel at most).
    pub const fn held_past_budget(&self) -> usize {
        match self.mode {
            ChannelMode::OrderedReliable => fragment_receiver::partial_max(self.max_message_len),
            ChannelMode::UnorderedUnreliable
            | ChannelMode::SequencedUnreliable
            | ChannelMode::UnorderedReliable
            | ChannelMode::SequencedReliable => 0,
        }
    }

    /// Adds what the wire depends on of this setup to a registry's hash, its mode, its largest
    /// message and its count of messages, so peers that differ in them fail the protocol check instead of every
    /// packet after it. Its send interval, its priority and its retry are the sender's alone
    /// (11-net-stack/api.md, A registry's hash holds its final entries, in the order of their
    /// ids).
    pub fn hash_into(&self, hasher: &mut RegistryHasher) {
        let mode: u8 = match self.mode {
            ChannelMode::UnorderedUnreliable => 0,
            ChannelMode::SequencedUnreliable => 1,
            ChannelMode::UnorderedReliable => 2,
            ChannelMode::SequencedReliable => 3,
            ChannelMode::OrderedReliable => 4,
        };
        hasher.write(&[mode]);
        hasher.write(&u64::try_from(self.max_message_len).unwrap().to_le_bytes());
        hasher.write(&self.max_messages.get().to_le_bytes());
    }

    /// [`Self::max_messages`] as a length.
    pub(crate) fn max_messages_len(&self) -> usize {
        NonZeroUsize::from(self.max_messages).get()
    }
}

impl Default for ChannelSetup {
    fn default() -> Self {
        Self {
            mode: ChannelMode::UnorderedUnreliable,
            send_frequency: Duration::default(),
            priority: 1.0,
            retry_unsent_messages: true,
            max_message_len: DEFAULT_MAX_MESSAGE_LEN,
            max_messages: DEFAULT_MAX_MESSAGES,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fragment_receiver::PARTIAL_COST;

    fn setup(mode: ChannelMode, max_message_len: usize) -> ChannelSetup {
        ChannelSetup {
            mode,
            max_message_len,
            ..ChannelSetup::default()
        }
    }

    /// The most a partial of a message of `MAX_FRAGMENTS` bytes or more holds past its bytes:
    /// its slot and 256 words of receipts, a bit for each of 16,383 fragments.
    const PARTIAL_OVERHEAD: usize = PARTIAL_COST + 256 * 8;

    /// A partial of the default 512 KiB message fits the 1 MiB budget, as does one of the
    /// largest message that leaves room for its slot and its receipts.
    #[test]
    fn a_partial_within_the_budget_holds() {
        ChannelSetup::default().assert_bounds();
        let largest = DEFAULT_RECEIVE_BUDGET - PARTIAL_OVERHEAD;
        setup(ChannelMode::UnorderedUnreliable, largest).assert_bounds();
    }

    /// A byte more than the budget less a partial's slot and receipts fails the bounds.
    #[test]
    #[should_panic(expected = "passes the receive budget")]
    fn a_partial_past_the_budget_fails() {
        let largest = DEFAULT_RECEIVE_BUDGET - PARTIAL_OVERHEAD;
        setup(ChannelMode::UnorderedUnreliable, largest + 1).assert_bounds();
    }

    /// Only an ordered channel holds bytes past the budget, the partial of its head: of a
    /// 100-byte message, its slot, 100 bytes and 2 words of receipts for 100 fragments; of one
    /// byte, a word; of 1 MiB, the most receipts.
    #[test]
    fn only_an_ordered_channel_holds_a_partial_past_the_budget() {
        for mode in [
            ChannelMode::UnorderedUnreliable,
            ChannelMode::SequencedUnreliable,
            ChannelMode::UnorderedReliable,
            ChannelMode::SequencedReliable,
        ] {
            assert_eq!(setup(mode, 100).held_past_budget(), 0, "{mode:?}");
        }
        let ordered = |max_message_len| {
            setup(ChannelMode::OrderedReliable, max_message_len).held_past_budget()
        };
        assert_eq!(ordered(100), PARTIAL_COST + 100 + 2 * 8);
        assert_eq!(ordered(1), PARTIAL_COST + 1 + 8);
        assert_eq!(ordered(1 << 20), PARTIAL_OVERHEAD + (1 << 20));
    }
}
