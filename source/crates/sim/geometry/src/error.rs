use campfire_math::Num;
use thiserror::Error;

/// Why a grid search's reach is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GridReachError {
    /// Its gap is not above 0.
    #[error("a search's gap of {0:?} is not above 0")]
    Gap(Num),
    /// It reaches past the most steps a search takes.
    #[error("a search of {0} steps reaches past the most a search takes")]
    Steps(u32),
}

/// Why a ring search's rings are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RingsError {
    /// Its gap is not above 0.
    #[error("a ring search's gap of {0:?} is not above 0")]
    Gap(Num),
    /// Its inner ring is below 0 or past its outer.
    #[error("a ring search's inner ring of {inner:?} is below 0 or past its outer of {outer:?}")]
    Radii { inner: Num, outer: Num },
    /// Its outer ring takes more samples than a search takes on a ring.
    #[error("a ring search's outer ring takes more samples than the most a search takes")]
    Samples,
}
