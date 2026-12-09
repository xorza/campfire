use crate::channel_setup::DEFAULT_MAX_MESSAGE_LEN;
use crate::fragment_receiver::PARTIAL_COST;
use crate::queued_message::QueuedMessage;
use crate::receive_budget::DEFAULT_RECEIVE_BUDGET;

/// What a link's channels queue at most, each message at its cost: its staged messages, and what
/// its senders hold until they send them, or on a reliable channel until they are acknowledged.
/// Two messages of the default `max_message_len`, as the receive budget is twice it
/// (11-net-stack/transport.md, A link's queued bytes have a budget).
pub(crate) const SEND_BUDGET: usize = 2 * QueuedMessage::cost_of(DEFAULT_MAX_MESSAGE_LEN);

// A message whose partial the receive budget holds, as each channel's must be, an empty link
// queues: its entry costs no more than its partial's slot.
const _: () = assert!(DEFAULT_RECEIVE_BUDGET <= SEND_BUDGET);
const _: () = assert!(QueuedMessage::ENTRY <= PARTIAL_COST);
