use std::str::FromStr;

/// Where a listed session stands: waiting for its players, playing its match, or ended, which the
/// lobby lists not, so the listing that says so takes the last one's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListingPhase {
    Waiting,
    Playing,
    Ended,
}

impl ListingPhase {
    /// Its name, as its tag writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Playing => "playing",
            Self::Ended => "ended",
        }
    }
}

/// A phase by its name; none for another text.
impl FromStr for ListingPhase {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        [Self::Waiting, Self::Playing, Self::Ended]
            .into_iter()
            .find(|phase| phase.name() == text)
            .ok_or(())
    }
}
