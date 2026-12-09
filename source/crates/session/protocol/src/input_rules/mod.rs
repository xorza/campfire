use campfire_common::{Tick, Ticks};
use serde::{Deserialize, Serialize};

/// The limits of a session's terms on its inputs. They encode field by field, in the terms. An
/// input that lands after its stamp applies at the next tick, as an order is an event a player
/// gave (05-protocol-spec.md, A late input applies at the next tick).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputRules {
    /// The most ticks an input's stamp may be ahead of the next tick; a further one is logged as
    /// early. The server holds each input until its tick, so this bounds what a client can make
    /// it hold.
    pub max_lead: Ticks,
    /// The most bytes an input's payload may hold.
    pub max_payload_len: u32,
    /// The most inputs of one stamp, and of one packet, a player may send, and the most of its
    /// inputs that apply in one tick, the rest waiting for the next. With the max payload length
    /// and the max lead, it bounds how fast a player can grow the log.
    pub max_per_tick: u32,
}

impl InputRules {
    /// The limits the reference server runs a session on a LAN by.
    pub const LAN: Self = Self {
        max_lead: Ticks::new(30),
        max_payload_len: 1024,
        max_per_tick: 4,
    };

    /// The most inputs a player has sent once the server's next tick is `next`: the max per tick
    /// for each tick from the first to the max lead past `next`, as a packet's `AheadOfTime`
    /// bounds them. Terms whose product passes a `u64` give its most, and then bound nothing.
    pub const fn most_inputs_by(self, next: Tick) -> u64 {
        next.get()
            .saturating_add(self.max_lead.get())
            .saturating_add(1)
            .saturating_mul(self.max_per_tick as u64)
    }

    /// The most inputs of a player the server holds still to apply: the max per tick for the
    /// next tick and each to the max lead past it.
    pub const fn window(self) -> u64 {
        self.most_inputs_by(Tick::ZERO)
    }
}

#[cfg(test)]
mod tests;
