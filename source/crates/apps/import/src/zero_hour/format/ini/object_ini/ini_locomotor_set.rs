use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A locomotor set of `TheLocomotorSetNames`, which an object's `Locomotor` line fills and a jet's
/// AI picks: the one it moves by, the one it moves by upgraded, a falling one's, a wandering
/// one's, a panicked one's, the one a jet taxis by, and a jet's supersonic and sluggish ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum IniLocomotorSet {
    #[default]
    Normal,
    NormalUpgraded,
    Freefall,
    Wander,
    Panic,
    Taxiing,
    Supersonic,
    Sluggish,
}

impl IniLocomotorSet {
    /// The set the value of `at` names, as `parseIndexList` reads it; `NotListed` for a name
    /// `TheLocomotorSetNames` does not list.
    pub(crate) fn read(at: &IniLine<'_>) -> Result<Self, IniError> {
        Self::of(at.value()?).ok_or(IniError::NotListed { line: at.number })
    }

    /// The set `name` names, of either case, as `scanIndexList` finds it; none for a name it does
    /// not list.
    fn of(name: &str) -> Option<Self> {
        let set = match name.to_ascii_uppercase().as_str() {
            "SET_NORMAL" => Self::Normal,
            "SET_NORMAL_UPGRADED" => Self::NormalUpgraded,
            "SET_FREEFALL" => Self::Freefall,
            "SET_WANDER" => Self::Wander,
            "SET_PANIC" => Self::Panic,
            "SET_TAXIING" => Self::Taxiing,
            "SET_SUPERSONIC" => Self::Supersonic,
            "SET_SLUGGISH" => Self::Sluggish,
            _ => return None,
        };
        Some(set)
    }
}
