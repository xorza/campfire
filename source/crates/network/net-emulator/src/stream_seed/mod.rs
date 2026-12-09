use campfire_math::SplitMix64;

/// The seed of one stream of a seeded run's draws, as a link's direction, an endpoint's random
/// bytes or a scenario's faults. It is spent once: split, which moves it on, or turned into its
/// generator, which takes it, and it has no copy and no arithmetic, so one seed never feeds two
/// generators and a stream's seed is never its neighbour's plus one (11-net-stack/testing.md, A
/// stream's seed is drawn from its parent's, and a seed is spent once).
#[derive(Debug)]
pub struct StreamSeed(SplitMix64);

impl StreamSeed {
    /// The root of a run's streams, of the run's one seed.
    pub const fn new(seed: u64) -> Self {
        Self(SplitMix64::new(seed))
    }

    /// A child stream's seed, the next word of this seed's generator, which this seed moves
    /// past.
    #[must_use]
    pub const fn split(&mut self) -> Self {
        Self::new(self.0.next_u64())
    }

    /// The stream's generator.
    pub const fn into_rng(self) -> SplitMix64 {
        self.0
    }
}

#[cfg(test)]
mod tests;
