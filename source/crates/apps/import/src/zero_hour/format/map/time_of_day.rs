/// A map's time of day, as its `GlobalLighting` gives it (`TimeOfDay`), which picks its lights
/// and its water's set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TimeOfDay {
    Morning,
    Afternoon,
    Evening,
    Night,
}

impl TimeOfDay {
    /// The four, in the game's order.
    pub(crate) const ALL: [Self; 4] = [Self::Morning, Self::Afternoon, Self::Evening, Self::Night];

    /// The time of the game's number `time`, from 1; none past the four.
    pub(crate) fn of(time: i32) -> Option<Self> {
        let at = usize::try_from(time).ok()?.checked_sub(1)?;
        Self::ALL.get(at).copied()
    }

    /// Its name in the game's INI files (`TimeOfDayNames`).
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Morning => "MORNING",
            Self::Afternoon => "AFTERNOON",
            Self::Evening => "EVENING",
            Self::Night => "NIGHT",
        }
    }

    /// Its place among the four, from 0.
    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}
