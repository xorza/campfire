use campfire_capabilities::{Order, OrderPayloads, ThinkInput, ThinkOrder};
use campfire_sim::StableId;

use crate::bot_script::BotOrder;
use crate::order_script::ScriptedInput;

/// The buffers of a bot's step, kept so that no input allocates: a mode input's payload and the
/// body of the command in it, what an order's send writes, what a think reads of its units, and
/// what it gives, as the script gave it and then resolved.
#[derive(Debug, Default)]
pub struct BotBuffers {
    pub(crate) payload: Vec<u8>,
    pub(crate) body: Vec<u8>,
    pub(crate) sending: OrderBuffers,
    /// The units the thinking bot's player slot owns, which its facts read.
    pub(crate) owned: Vec<StableId>,
    /// The orders a think gave.
    pub(crate) given: Vec<ThinkOrder>,
    /// The mode inputs a think sent.
    pub(crate) sent: Vec<ThinkInput>,
    /// The orders a think gave, each resolved by the match's names.
    pub(crate) thought: Vec<BotOrder>,
    /// The mode inputs a think sent, each checked against the mode's.
    pub(crate) inputs: Vec<ScriptedInput>,
}

/// The buffers of a due order's send: its payloads, the orders it gives, and its scratch.
#[derive(Debug, Default)]
pub(crate) struct OrderBuffers {
    pub(crate) order_payloads: OrderPayloads,
    pub(crate) orders: Vec<Order>,
    pub(crate) scratch: OrderScratch,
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
