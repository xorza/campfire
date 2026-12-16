use campfire_common::Tick;
use campfire_log::LogEvent;
use serde::Deserialize;
use tracing::debug;

/// The server ran the ticks from `first` to `last`, more than one, in one frame, as it caught up
/// with its clock after a stall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct TicksCaughtUp {
    pub first: Tick,
    pub last: Tick,
}

impl TicksCaughtUp {
    /// The ticks of a frame that started with `next` the next tick and ended with `after`; none
    /// for a frame that ran one tick or none.
    pub const fn of(next: Tick, after: Tick) -> Option<Self> {
        if after.get() <= next.get() + 1 {
            return None;
        }
        Some(Self {
            first: next,
            last: Tick::new(after.get() - 1),
        })
    }
}

impl LogEvent for TicksCaughtUp {
    const MESSAGE: &'static str = "ran several ticks in one frame";

    fn log(&self) {
        debug!(
            first = self.first.get(),
            last = self.last.get(),
            "{}",
            Self::MESSAGE
        );
    }
}

#[cfg(test)]
mod tests;
