use campfire_log::LogEvent;
use serde::Deserialize;
use tracing::warn;

/// The client dropped the oldest of the orders that waited to be sent, as `max` waited, the most
/// its server takes in a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct OrdersDropped {
    pub max: usize,
}

impl LogEvent for OrdersDropped {
    const MESSAGE: &'static str = "dropped the oldest order that waited to be sent";

    fn log(&self) {
        warn!(max = self.max, "{}", Self::MESSAGE);
    }
}

#[cfg(test)]
mod tests {
    use campfire_log::internals::round_trip;

    use super::*;

    #[test]
    fn the_event_reads_back_what_it_logs() {
        round_trip(&OrdersDropped { max: 120 });
    }
}
