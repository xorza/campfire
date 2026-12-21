use serde::{Deserialize, Serialize};

/// How a shake of the view carries (12-client.md, A shake is an effect's): it reaches `range`
/// world units from its epicenter, the view's strength reaches at most `most`, each step keeps
/// the share `keep` of it, and a strength at or below `still` stills.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShakeCarry {
    pub range: f32,
    pub most: f32,
    pub keep: f32,
    pub still: f32,
}

impl ShakeCarry {
    /// Whether it holds: a range and a most above 0, a share kept above 0 and below 1, and a
    /// still not below 0 and below the most, each finite.
    pub fn holds(&self) -> bool {
        let above = |value: f32| value > 0.0 && value.is_finite();
        above(self.range)
            && above(self.most)
            && self.keep > 0.0
            && self.keep < 1.0
            && self.still >= 0.0
            && self.still < self.most
    }
}
