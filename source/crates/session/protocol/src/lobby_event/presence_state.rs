use std::str::FromStr;

/// Whether a player is in a mode's lobby, or left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceState {
    Here,
    Gone,
}

impl PresenceState {
    /// The state's name, as the event writes it.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::Gone => "gone",
        }
    }
}

impl FromStr for PresenceState {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        [Self::Here, Self::Gone]
            .into_iter()
            .find(|state| state.name() == text)
            .ok_or(())
    }
}
