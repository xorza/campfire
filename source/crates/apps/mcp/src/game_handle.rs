use std::fmt::{self, Debug, Display, Formatter};

use schemars::JsonSchema;
use serde::Deserialize;

/// The handle `game_start` gives a game, by which a call names it; a handle of a game that
/// stopped names none.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, JsonSchema)]
#[serde(transparent)]
pub(crate) struct GameHandle(u32);

impl GameHandle {
    /// The handle of the first game a server starts.
    pub(crate) const FIRST: Self = Self(1);

    /// The handle of the game started after this one's.
    pub(crate) const fn next(self) -> Self {
        Self(
            self.0
                .checked_add(1)
                .expect("a server starts fewer games than a u32 numbers"),
        )
    }
}

impl Display for GameHandle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, formatter)
    }
}

/// As its number, so a list of handles reads as the caller writes them.
impl Debug for GameHandle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        Display::fmt(&self.0, formatter)
    }
}
