use bevy_platform::time::Instant as OsInstant;
use campfire_net_core::{Instant, TimeSource};

/// An emulated network's wire time: the OS's since the network was made, or the instant its
/// harness last set.
#[derive(Debug, Clone, Copy)]
pub(crate) enum WireClock {
    Os(OsInstant),
    Driven(Instant),
}

impl WireClock {
    pub(crate) fn new(source: TimeSource) -> Self {
        match source {
            TimeSource::Os => Self::Os(OsInstant::now()),
            TimeSource::Driven => Self::Driven(Instant::ZERO),
        }
    }

    pub(crate) fn now(&self) -> Instant {
        match self {
            Self::Os(origin) => Instant::from_elapsed(origin.elapsed()),
            Self::Driven(now) => *now,
        }
    }

    /// Moves a driven clock to `now`, which is no earlier than its time.
    pub(crate) fn set(&mut self, now: Instant) {
        let Self::Driven(time) = self else {
            panic!("only a driven wire clock is set");
        };
        debug_assert!(now >= *time, "the wire time does not go back");
        *time = now;
    }
}

#[cfg(test)]
mod tests;
