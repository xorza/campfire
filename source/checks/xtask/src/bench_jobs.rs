use core::num::NonZeroU64;

/// The most memory one unit of a bench build took, the client's library at 19.3 GiB, of the
/// bench profile's fat LTO at one codegen unit, rounded up, as `docs/research/bench-builds.md`
/// measured it.
const UNIT_PEAK: u64 = 20 << 30;

/// The jobs of a bench build: as many of its largest units as the memory available holds at
/// once, and one at least, as the default of a job for each core ran many of them together and
/// took all of a 64 GB machine's memory (02-engine-core.md, A bench build runs as many jobs as
/// the memory holds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BenchJobs(NonZeroU64);

impl BenchJobs {
    /// The jobs `available` bytes hold.
    pub(crate) fn of(available: u64) -> Self {
        Self(NonZeroU64::new(available / UNIT_PEAK).unwrap_or(NonZeroU64::MIN))
    }

    pub(crate) const fn get(self) -> u64 {
        self.0.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jobs_are_the_largest_units_the_memory_holds_and_one_at_least() {
        let gib = |count: u64| count << 30;
        // 50 GiB hold two units of 20; 60 hold three; under 20, and none, still one.
        assert_eq!(BenchJobs::of(gib(50)).get(), 2);
        assert_eq!(BenchJobs::of(gib(60)).get(), 3);
        assert_eq!(BenchJobs::of(gib(60) - 1).get(), 2);
        assert_eq!(BenchJobs::of(gib(19)).get(), 1);
        assert_eq!(BenchJobs::of(0).get(), 1);
    }
}
