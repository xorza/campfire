use std::io;

use campfire_common::ErrorReport;
use campfire_log::LogEvent;
use serde::Deserialize;
use tracing::warn;

/// The OS refused a read of the process's counts: the app samples the process no more, and its
/// other vitals go on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ProcessVitalsLost {
    pub error: String,
}

impl ProcessVitalsLost {
    /// The value of `read`, a read of the process's counts, or none once its refusal is logged.
    pub fn report<T>(read: io::Result<T>) -> Option<T> {
        read.inspect_err(|error| {
            Self {
                error: ErrorReport::of(error).to_string(),
            }
            .log();
        })
        .ok()
    }
}

impl LogEvent for ProcessVitalsLost {
    const MESSAGE: &'static str = "the OS refused the process's counts; its vitals stop";

    fn log(&self) {
        warn!(error = %self.error, "{}", Self::MESSAGE);
    }
}

#[cfg(test)]
mod tests {
    use campfire_log::internals::round_trip;

    use super::*;

    #[test]
    fn the_event_reads_back_what_it_logs() {
        round_trip(&ProcessVitalsLost {
            error: "permission denied".to_owned(),
        });
    }
}
