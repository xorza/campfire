use campfire_common::{PlayerSlot, Tick};
use campfire_log::{JsonText, LogEvent, LogLine};
use campfire_protocol::InputError;
use serde::Deserialize;
use tracing::warn;

/// The server refused an input message of `player_slot` as it was to log `next_tick`, for
/// `error`, which ends the link unless the log is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct InputMessageRefused {
    pub player_slot: PlayerSlot,
    pub next_tick: Tick,
    #[serde(deserialize_with = "LogLine::json")]
    pub error: InputError,
}

impl LogEvent for InputMessageRefused {
    const MESSAGE: &'static str = "refused an input message";

    fn log(&self) {
        warn!(
            player_slot = self.player_slot.get(),
            next_tick = self.next_tick.get(),
            error = %JsonText(&self.error),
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
        round_trip(&InputMessageRefused {
            player_slot: PlayerSlot::new(0),
            next_tick: Tick::new(42),
            error: InputError::BadSignature,
        });
    }
}
