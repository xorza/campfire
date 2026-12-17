use serde::{Deserialize, Serialize};

/// A scorch an effect marks the ground with at its place (02-engine-core.md, A scorch is a mark of
/// the ground): `radius` world units round it, of a cell of the marks' drawn from `first` to
/// `last`, each as likely.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListScorch {
    pub radius: f32,
    pub first: u8,
    pub last: u8,
}

impl ListScorch {
    /// Whether it holds among `cells` cells: a radius above 0 and finite, and cells from the
    /// first to the last among them.
    pub(crate) fn holds(self, cells: usize) -> bool {
        self.radius > 0.0
            && self.radius.is_finite()
            && self.first <= self.last
            && usize::from(self.last) < cells
    }
}
