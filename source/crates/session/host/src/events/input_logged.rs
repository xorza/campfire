use campfire_common::{PlayerSlot, Tick};
use campfire_log::LogEvent;
use campfire_protocol::InputSeq;
use serde::Deserialize;
use tracing::debug;

/// The server logged the input of `player_slot` at chain seq `seq`, stamped `stamp`, which takes
/// effect in `tick`, as it read it when its next tick was `next_tick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct InputLogged {
    pub player_slot: PlayerSlot,
    pub seq: InputSeq,
    pub stamp: Tick,
    pub tick: Tick,
    pub next_tick: Tick,
}

impl LogEvent for InputLogged {
    const MESSAGE: &'static str = "logged an input";

    fn log(&self) {
        debug!(
            player_slot = self.player_slot.get(),
            seq = self.seq.get(),
            stamp = self.stamp.get(),
            tick = self.tick.get(),
            next_tick = self.next_tick.get(),
            "{}",
            Self::MESSAGE
        );
    }
}

#[cfg(test)]
mod tests {
    use campfire_log::internals::round_trip;

    use super::*;

    #[test]
    fn the_event_reads_back_what_it_logs() {
        round_trip(&InputLogged {
            player_slot: PlayerSlot::new(1),
            seq: InputSeq::new(7),
            stamp: Tick::new(20),
            tick: Tick::new(21),
            next_tick: Tick::new(21),
        });
    }
}
