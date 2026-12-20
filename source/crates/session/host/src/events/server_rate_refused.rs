use std::num::NonZeroU32;

use campfire_log::LogEvent;
use serde::Deserialize;
use tracing::warn;

/// The server said its ticks run `ticks` every `seconds`, faster than its session's rate at the
/// fastest speed, which no server runs at: the client keeps its rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct ServerRateRefused {
    pub ticks: NonZeroU32,
    pub seconds: NonZeroU32,
}

impl LogEvent for ServerRateRefused {
    const MESSAGE: &'static str =
        "the server's rate passes its session's at the fastest speed; the client keeps its own";

    fn log(&self) {
        warn!(
            ticks = self.ticks.get(),
            seconds = self.seconds.get(),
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
        round_trip(&ServerRateRefused {
            ticks: NonZeroU32::new(481).unwrap(),
            seconds: NonZeroU32::MIN,
        });
    }
}
