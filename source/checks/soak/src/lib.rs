//! The soak: the MOBA 3v3 played headless for an hour of match time, a match after another as
//! each ends, which fails when the peak of its live heap, its entities or its archetypes over its
//! second half passes their peak over its first (02-engine-core.md, A soak finds a leak).

use std::process::ExitCode;
use std::time::Instant;

use campfire_common::ExitStatus;
use campfire_harness::Moba3v3;
use campfire_logging::Logging;
use campfire_mode::ModeWorld;
use campfire_vitals::CountingAllocator;
use tracing::{error, info};

use crate::soak_peaks::{SoakFailure, SoakPeaks};

mod soak_peaks;

/// An hour of the 3v3's 30 ticks a second.
const TICKS: u64 = 108_000;

/// Plays the soak, its heap counted by `allocator`, the process's global allocator, and logs
/// its halves' peaks and each failure.
pub fn run(allocator: &CountingAllocator) -> ExitCode {
    let _log = Logging {
        terminal: "info",
        file: "info",
    }
    .start();
    let started = Instant::now();
    let moba = Moba3v3::load();
    let mut fixed = moba.start();
    let mut matches = 1;
    let mut halves = [SoakPeaks::default(); 2];
    for tick in 0..TICKS {
        if fixed.game().match_end().is_some() {
            fixed.end();
            drop(fixed);
            fixed = moba.start();
            matches += 1;
        }
        moba.play_tick(&mut fixed);
        let world = fixed.game();
        let half = usize::from(tick >= TICKS / 2);
        halves[half].record(SoakPeaks {
            heap_bytes: allocator.counts().live_bytes(),
            entities: world.entity_count(),
            archetypes: world.archetypes().len(),
        });
    }
    // The match checks the log's warnings as it drops, so it drops before the soak's own.
    drop(fixed);
    let [first, second] = halves;
    let seconds = started.elapsed().as_secs();
    info!(%first, %second, matches, seconds, "the soak's halves");
    let failures = SoakFailure::of(first, second);
    for failure in &failures {
        error!(%failure, "a failure of the soak");
    }
    if failures.is_empty() {
        info!("the soak passed");
        ExitCode::from(ExitStatus::Success)
    } else {
        ExitCode::from(ExitStatus::Failure)
    }
}
