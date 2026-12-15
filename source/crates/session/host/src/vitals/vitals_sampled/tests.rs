use campfire_log::internals::round_trip;
use serde::Serialize;

use super::*;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Sample {
    frames: u64,
    bytes: Option<u64>,
}

impl VitalsSample for Sample {
    const MESSAGE: &'static str = "a test's vitals";
}

#[test]
fn the_event_reads_back_what_it_logs() {
    round_trip(&VitalsSampled {
        sample: Sample {
            frames: 600,
            bytes: None,
        },
    });
}
