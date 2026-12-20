/// The mood of a computer's unit, the original's `AttitudeType`, which a placed object, its team
/// and a script give it (campaign.md, A unit's mood is a stance).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mood {
    Sleep,
    Passive,
    Normal,
    Alert,
    Aggressive,
}

impl Mood {
    /// The mood of the original's value `value`, from −2, `Sleep`, to 2, `Aggressive`; normal for
    /// any other, as `AIUpdateInterface::getMoodMatrixValue` takes one.
    pub(crate) const fn of(value: i32) -> Self {
        match value {
            -2 => Self::Sleep,
            -1 => Self::Passive,
            1 => Self::Alert,
            2 => Self::Aggressive,
            _ => Self::Normal,
        }
    }
}
