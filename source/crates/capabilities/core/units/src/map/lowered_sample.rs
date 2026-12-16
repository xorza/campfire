use serde::{Deserialize, Serialize};

/// A sample of the height grid lowered: its index, row after row, and its height, in the grid's
/// steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoweredSample {
    pub index: u32,
    pub height: u8,
}
