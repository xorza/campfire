use campfire_values::PackagePath;
use serde::{Deserialize, Serialize};

/// How the effects mark the ground with scorches (02-engine-core.md, A scorch is a mark of the
/// ground): the texture of the marks, the cells of it each mark may draw, at most `most` marks
/// at once, past which the oldest goes, drawn `lift` metres above the drawn ground over at most
/// `vertices` vertices in all, the newest first, so a mark past them goes undrawn while it
/// passes them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScorchMarks {
    pub texture: PackagePath,
    pub cells: Vec<ScorchCell>,
    pub most: u16,
    pub vertices: u32,
    pub lift: f32,
}

/// A cell of the marks' texture: the texture's coordinates at a mark's corner of the least `x`
/// and `z`, and at its corner of the most, between which they run linearly over the ground; past
/// its square, the texture's run goes on, as its margins draw it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScorchCell {
    pub low: [f32; 2],
    pub high: [f32; 2],
}

impl ScorchMarks {
    /// Whether it holds: a cell at least, each finite, a mark at least, a vertex at least, and a
    /// finite lift.
    pub(crate) fn holds(&self) -> bool {
        let finite = |corner: [f32; 2]| corner.iter().all(|at| at.is_finite());
        !self.cells.is_empty()
            && self
                .cells
                .iter()
                .all(|cell| finite(cell.low) && finite(cell.high))
            && self.most > 0
            && self.vertices > 0
            && self.lift.is_finite()
    }
}
