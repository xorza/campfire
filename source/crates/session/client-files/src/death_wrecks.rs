use serde::{Deserialize, Serialize};

use crate::wreck::WreckList;

/// The wrecks each phase of a death throws, of each a list drawn at random.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathWrecks {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<WreckList>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub middle: Vec<WreckList>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub end: Vec<WreckList>,
}

impl DeathWrecks {
    /// No wreck.
    pub const NONE: Self = Self {
        start: Vec::new(),
        middle: Vec::new(),
        end: Vec::new(),
    };

    pub const fn is_empty(&self) -> bool {
        self.start.is_empty() && self.middle.is_empty() && self.end.is_empty()
    }
}
