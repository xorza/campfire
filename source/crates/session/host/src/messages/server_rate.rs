use std::num::NonZeroU32;

use campfire_math::TickRate;
use serde::{Deserialize, Serialize};

/// The rate a server's ticks run at from now on, `ticks` every `seconds`: the session's, times a
/// local match's speed, at most what the server sustains. Each client's timelines follow it, as
/// the server tells each link as it is seated and again as the rate moves (08-sessions.md, A
/// server plays at the rate it sustains, and its clients at its rate).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRate {
    ticks: NonZeroU32,
    seconds: NonZeroU32,
}

impl ServerRate {
    pub const fn of(rate: TickRate) -> Self {
        Self {
            ticks: rate.ticks(),
            seconds: rate.seconds(),
        }
    }

    pub const fn rate(self) -> TickRate {
        TickRate::new(self.ticks, self.seconds)
    }
}
