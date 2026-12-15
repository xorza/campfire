use std::time::Duration;

use campfire_vitals::SharedCounter;

/// The reads of the package source, counted on Bevy's IO tasks as each runs: those begun and
/// ended, those that failed, and the models' reads that waited for a permit and the time they
/// waited (02-engine-core.md, Loads in flight).
#[derive(Debug, Default)]
pub(crate) struct PackageLoads {
    begun: SharedCounter,
    ended: SharedCounter,
    failed: SharedCounter,
    waited: SharedCounter,
    waited_ns: SharedCounter,
}

/// The totals of a source's reads since its start.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct LoadTotals {
    pub(crate) begun: u64,
    pub(crate) ended: u64,
    pub(crate) failed: u64,
    pub(crate) waited: u64,
    pub(crate) waited_ns: u64,
}

impl PackageLoads {
    pub(crate) fn begin(&self) {
        self.begun.add(1);
    }

    /// A read ended, failed or not.
    pub(crate) fn end(&self, failed: bool) {
        self.ended.add(1);
        if failed {
            self.failed.add(1);
        }
    }

    /// A model's read waited `waited` for its permit.
    pub(crate) fn waited(&self, waited: Duration) {
        self.waited.add(1);
        (self.waited_ns).add(u64::try_from(waited.as_nanos()).unwrap_or(u64::MAX));
    }

    /// Its totals, the ended read before the begun, so a read that ends meanwhile counts as
    /// begun.
    pub(crate) fn totals(&self) -> LoadTotals {
        let ended = self.ended.total();
        LoadTotals {
            begun: self.begun.total(),
            ended,
            failed: self.failed.total(),
            waited: self.waited.total(),
            waited_ns: self.waited_ns.total(),
        }
    }
}
