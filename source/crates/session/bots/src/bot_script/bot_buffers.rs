use campfire_capabilities::{Order, OrderPayloads, ThinkInput, ThinkOrder};
use campfire_sim::StableId;

/// The buffers of a bot's step, kept so that no input allocates: a mode input's payload and the
/// body of the command in it, an order's payloads, the orders of a due one, and what a think
/// reads of its units.
#[derive(Debug, Default)]
pub struct BotBuffers {
    pub(crate) payload: Vec<u8>,
    pub(crate) body: Vec<u8>,
    pub(crate) order_payloads: OrderPayloads,
    pub(crate) orders: Vec<Order>,
    pub(crate) scratch: OrderScratch,
    /// The units the thinking bot's player slot owns, which its facts read.
    pub(crate) owned: Vec<StableId>,
    /// The orders a think gave.
    pub(crate) given: Vec<ThinkOrder>,
    /// The mode inputs a think sent.
    pub(crate) sent: Vec<ThinkInput>,
}

/// The buffers of the orders a due one gives: its units, each with the place of its slot, and
/// those of an attack that may attack its target and those that attack-move to it.
#[derive(Debug, Default)]
pub struct OrderScratch {
    pub(crate) units: Vec<StableId>,
    pub(crate) slotted: Vec<(u8, StableId)>,
    pub(crate) attacking: Vec<StableId>,
    pub(crate) moving: Vec<StableId>,
}
