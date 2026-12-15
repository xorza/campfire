use std::sync::Arc;

use campfire_package_format::{PackageReader, PackageReads};
use campfire_vitals::{Counter, SampleWindow};
use serde::{Deserialize, Serialize};

use crate::view::package_source::package_loads::PackageLoads;

/// The loads of the window's assets, which its package source counts on Bevy's IO tasks, and the
/// reads of its mode's packages, which their readers count, each a window's take of their totals
/// (02-engine-core.md, Loads in flight; 02-engine-core.md, A package reader counts its reads, and a
/// read again).
#[derive(Debug)]
pub(crate) struct LoadVitals {
    loads: Arc<PackageLoads>,
    readers: Vec<Arc<PackageReader>>,
    begun: Counter,
    failed: Counter,
    waited: Counter,
    waited_ns: Counter,
    read_files: Counter,
    read_bytes: Counter,
    read_again: Counter,
}

/// The window's loads in a window: those begun, those under way at its end, those that failed,
/// the models' that waited for a permit and their time waiting; and its packages' files read,
/// their bytes, and the reads of a file read before.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoadSection {
    pub begun: u64,
    pub in_flight: u64,
    pub failed: u64,
    pub waited: u64,
    pub waited_ns: u64,
    pub read_files: u64,
    pub read_bytes: u64,
    pub read_again: u64,
}

impl LoadVitals {
    pub(crate) fn new(loads: Arc<PackageLoads>, readers: Vec<Arc<PackageReader>>) -> Self {
        Self {
            loads,
            readers,
            begun: Counter::default(),
            failed: Counter::default(),
            waited: Counter::default(),
            waited_ns: Counter::default(),
            read_files: Counter::default(),
            read_bytes: Counter::default(),
            read_again: Counter::default(),
        }
    }

    pub(crate) fn take(&mut self, window: SampleWindow) -> LoadSection {
        let loads = self.loads.totals();
        let reads = (self.readers.iter()).map(|reader| reader.reads()).fold(
            PackageReads::default(),
            |sum, reads| PackageReads {
                files: sum.files + reads.files,
                bytes: sum.bytes + reads.bytes,
                again: sum.again + reads.again,
            },
        );
        let take = |counter: &mut Counter, total| {
            counter.advance_to(total);
            counter.take(window)
        };
        LoadSection {
            begun: take(&mut self.begun, loads.begun),
            // Relaxed counts may show a read's end before its begin: no read is under way then.
            in_flight: loads.begun.saturating_sub(loads.ended),
            failed: take(&mut self.failed, loads.failed),
            waited: take(&mut self.waited, loads.waited),
            waited_ns: take(&mut self.waited_ns, loads.waited_ns),
            read_files: take(&mut self.read_files, reads.files),
            read_bytes: take(&mut self.read_bytes, reads.bytes),
            read_again: take(&mut self.read_again, reads.again),
        }
    }
}
