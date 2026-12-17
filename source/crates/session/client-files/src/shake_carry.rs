use serde::{Deserialize, Serialize};

/// How a shake of the view carries (02-engine-core.md, A shake is an effect's): it reaches `range`
/// world units from its epicenter, the view's strength reaches at most `most`, each step keeps
/// the share `keep` of it, and a strength at or below `still` stills.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShakeCarry {
    pub range: f32,
    pub most: f32,
    pub keep: f32,
    pub still: f32,
}

impl ShakeCarry {
    /// No effect shakes the view.
    pub const NONE: Self = Self {
        range: 0.0,
        most: 0.0,
        keep: 0.0,
        still: 0.0,
    };

    /// Whether it holds: none, or a range and a most above 0, a share kept above 0 and below 1,
    /// and a still not below 0 and below the most, each finite.
    pub fn holds(&self) -> bool {
        let above = |value: f32| value > 0.0 && value.is_finite();
        self.is_none()
            || (above(self.range)
                && above(self.most)
                && self.keep > 0.0
                && self.keep < 1.0
                && self.still >= 0.0
                && self.still < self.most)
    }

    pub fn is_none(&self) -> bool {
        *self == Self::NONE
    }
}
