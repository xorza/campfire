use campfire_log::{JsonText, LogEvent, LogLine};
use campfire_vitals::PeakSummary;
use serde::{Deserialize, Serialize};
use tracing::info;

/// A bound whose peak passed three quarters of it in a second: the queue nears the end its owner
/// handles, before a player meets it (02-engine-core.md, A bound near its end is an event).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct BoundNear {
    #[serde(deserialize_with = "LogLine::json")]
    pub bound: Bound,
    pub peak: u64,
    pub limit: u64,
}

/// A bound a peak watches, by its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bound {
    /// The send budget of the link at `link` in its app's sample.
    LinkSend { link: u32 },
    /// The receive budget of the link at `link` in its app's sample.
    LinkReceive { link: u32 },
    /// The bytes of a server's journal its worker has not taken.
    JournalBehind,
}

impl BoundNear {
    /// The event of `bound`'s `peak`, when it passed three quarters of its bound.
    pub fn of(bound: Bound, peak: PeakSummary) -> Option<Self> {
        peak.is_near_bound().then_some(Self {
            bound,
            peak: peak.peak,
            limit: peak.bound,
        })
    }
}

impl LogEvent for BoundNear {
    const MESSAGE: &'static str = "a bound's peak passed three quarters of it";

    fn log(&self) {
        info!(
            bound = %JsonText(&self.bound),
            peak = self.peak,
            limit = self.limit,
            "{}",
            Self::MESSAGE
        );
    }
}

#[cfg(test)]
mod tests;
