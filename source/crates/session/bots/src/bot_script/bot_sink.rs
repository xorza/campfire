use campfire_capabilities::{Directive, NamedRefs};
use campfire_common::PlayerSlot;

use crate::bot_script::error::{OrderUnsent, ThinkError};

/// Where a bot's step sends what its script has due: each payload, a mode input's or an order's,
/// as its player's client writes it, and each order that goes unsent.
pub trait BotSink {
    /// Takes `payload`, an input of the bot of `player_slot`.
    fn send(&mut self, player_slot: PlayerSlot, payload: &[u8]);

    /// The most bytes an input's payload may hold, as the session's terms give it.
    fn max_payload_len(&self) -> u32;

    /// Hears that the order of `directive`, as its script names it, of the bot of `player_slot`
    /// goes unsent to all of its units or to some, as `cause` says.
    fn unsent(
        &mut self,
        player_slot: PlayerSlot,
        directive: &Directive<NamedRefs>,
        cause: OrderUnsent,
    );

    /// Hears that a think of the bot of `player_slot` gave no orders, as `error` says.
    fn failed(&mut self, player_slot: PlayerSlot, error: ThinkError);
}
