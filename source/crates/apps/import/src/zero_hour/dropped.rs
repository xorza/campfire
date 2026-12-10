use std::fmt::{self, Debug, Display, Formatter};

use serde::{Deserialize, Serialize};

/// A part of the install the import drops, by its name in the install, and why: a command
/// button, by its own; a supply module, by its object's; a weapon, by its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Dropped<C> {
    pub name: String,
    pub cause: C,
}

/// The part's name, then its cause.
impl<C: Debug> Display for Dropped<C> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({:?})", self.name, self.cause)
    }
}

impl<C> Dropped<C> {
    /// The part `name`, dropped for `cause`.
    pub(crate) fn of(name: &str, cause: C) -> Self {
        Self {
            name: name.to_owned(),
            cause,
        }
    }
}
