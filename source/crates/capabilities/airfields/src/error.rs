use campfire_common::DeclaredName;
use thiserror::Error;

/// Why an `airfield` breaks a rule of airfields. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AirfieldDataError {
    /// Its places are not as many as its type's production names.
    #[error("its airfield's places are not its production's")]
    Places,
    /// A place names a runway it does not have.
    #[error("a place of its airfield names a runway it does not have")]
    Runway,
    /// A type of a sortie has no flight, so nothing flies it.
    #[error("its sortie's type does not fly")]
    SortieFlight,
    /// Its approach's height lies below 0 or past the world's bound, its share past a runway's
    /// end lies below 0, or a runway's approach lies past the bound of its frame.
    #[error("its airfield's approach lies below 0 or past the world's bound")]
    Approach,
    /// Its sortie's roll gains no step a tick, or one past twice the world's bound.
    #[error("its sortie's acceleration gains no step a tick, or one past twice the world's bound")]
    Acceleration,
    /// Its sortie's taxi goes no step a tick, or one past twice the world's bound.
    #[error("its sortie's taxi speed goes no step a tick, or one past twice the world's bound")]
    TaxiSpeed,
    /// It heals no life a second.
    #[error("its airfield heals no life")]
    Heal,
    /// Its sortie's stranded loss is no share of a life above 0 to 1 a second.
    #[error("its sortie's stranded loss lies above 0 to its whole life a second")]
    StrandedShare,
    /// Its airfield docks units it heals no life.
    #[error("its airfield docks units but heals no life")]
    Docks,
    /// Its sortie's aim offset lies past the world's bound.
    #[error("its sortie's aim offset lies past the world's bound")]
    AimOffset,
}

/// Why a `run` breaks a rule of airfields. Packages are untrusted, so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RunError {
    /// Its type does not fly on wings.
    #[error("the run's type `{0}` does not fly on wings")]
    Wings(DeclaredName),
    /// Its lead, its formation's spacing or scatter, its drops' reach or early reach, or its
    /// dive's start, end or strafe's length lies below 0 or past the world's bound.
    #[error(
        "the run's lead, spacing, scatter, reach or dive lies below 0 or past the world's bound"
    )]
    Reach,
    /// Its formation's convergence, or its orbit's lead, lies outside 0 to 1.
    #[error("the run's convergence or orbit's lead lies outside 0 to 1")]
    Converge,
    /// Its drops or its strafe name an action of another kind.
    #[error("the run drops {0}, an action not of the kind `drop`")]
    NotDrop(DeclaredName),
    /// Its dive's end does not lie below its start.
    #[error("the run's dive does not end within its start")]
    Dive,
    /// It orbits and drops or dives.
    #[error("the run orbits and drops or dives")]
    Orbit,
    /// Its `open` reaches 0 or less, or past the world's bound.
    #[error("the run's open reach lies at or below 0 or past the world's bound")]
    Open,
}
