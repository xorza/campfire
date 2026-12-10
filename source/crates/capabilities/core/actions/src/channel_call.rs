use campfire_values::{ActionId, Rank};
use serde::{Deserialize, Serialize};

use crate::action_call::ActionCall;

/// What a tick of a channel did: the channels an order, a stop or an interrupt cut since the last
/// one, in the order they were cut, whose `on_interrupt` runs now, and the channel that ticked,
/// whose `on_channel_tick` runs now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelStep {
    pub interrupted: CutChannels,
    pub ticked: Option<ChannelCall>,
}

/// The channels of one unit cut since its channels last stepped, in the order they were cut: two
/// at most, as one channel runs at a time and a step comes between two that resolve, so one is
/// cut before the tick's casts, by an order, a death or damage, and one more by its own slot
/// emptied as it resolves, as its item's last use goes.
pub type CutChannels = [Option<ChannelCall>; 2];

/// A call of a channel: the call, and the action and rank its slot held as the channel ran, which
/// a cut channel keeps once an item leaves its slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelCall {
    pub call: ActionCall,
    pub action: ActionId,
    pub rank: Rank,
}
