use serde::{Deserialize, Serialize};

/// A way of a type's death, by its place in the type's `on_death` ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DeathWayId(u8);

impl DeathWayId {
    /// The way at `at` of a type's ways, which `OnDeath::MOST_WAYS` bounds.
    pub fn new(at: usize) -> Self {
        Self(u8::try_from(at).expect("a type lists at most 256 ways"))
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
