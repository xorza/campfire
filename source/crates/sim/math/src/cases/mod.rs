use proptest::test_runner::{Config, RngSeed};

/// The seed of every property test's inputs.
const SEED: u64 = 0x00C0_FFEE;

/// The settings of each property test: 10,000 cases drawn from one seed, so a failure repeats on
/// every run and every platform, and no file written beside the crate, as a case that failed
/// once is written as a test of its own (07-determinism-core.md, Property tests run a fixed
/// seed).
pub(crate) fn config() -> Config {
    Config {
        cases: 10_000,
        rng_seed: RngSeed::Fixed(SEED),
        failure_persistence: None,
        ..Config::default()
    }
}

mod tests;
