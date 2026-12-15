/// The two windows a sample takes of an instrument: the second the ring keeps, and the log's
/// period of whole seconds, which each second's take folds into, so the period's take follows the
/// second's of the same sample (02-engine-core.md, A sample is a window).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleWindow {
    Second,
    Period,
}

impl SampleWindow {
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Second => 0,
            Self::Period => 1,
        }
    }
}
