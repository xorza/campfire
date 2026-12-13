use serde::{Deserialize, Serialize};

/// How a grid's sight looks: from a seer's place, every cell whose center lies within its range,
/// or from the cell it stands in, Bresenham's disc of its range in whole cells
/// (04-capabilities/vision.md, A grid may look by cells).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridLooks {
    #[default]
    Exact,
    Cells,
}

impl GridLooks {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's test of a field to skip takes it by reference"
    )]
    pub(crate) const fn is_exact(&self) -> bool {
        matches!(self, Self::Exact)
    }
}
