//! What a running process measures of itself, its vitals: the instruments an owner keeps as plain
//! fields and records into as it works, the windows a sample takes of them, and the process's own,
//! its heap and the OS's counts of it (02-engine-core.md, A vital lives on its owner). Of the
//! engine's crates it depends on `platform` alone.

// A float's rounding and its NaNs differ by target and by a thread's flags, so the sim computes
// in none (07-determinism-core.md, One step: an `i128`, rounded once).
#![warn(clippy::float_arithmetic)]

mod counter;
mod counting_allocator;
mod histogram;
mod log_counts;
mod peak;
mod process_vitals;
mod sample_window;
mod shared_counter;

pub use crate::counter::Counter;
pub use crate::counting_allocator::{AllocatorCounts, CountingAllocator};
pub use crate::histogram::{Histogram, HistogramSummary};
pub use crate::log_counts::LogCounts;
pub use crate::peak::{Peak, PeakSummary};
pub use crate::process_vitals::{ProcessSection, ProcessVitals};
pub use crate::sample_window::SampleWindow;
pub use crate::shared_counter::SharedCounter;
