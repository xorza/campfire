use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{AnyOf, Speed, TagFilterData};
use serde::{Deserialize, Serialize};

/// A unit type's `stealth` section, which hides its units from their enemies while none of
/// `breaks` has held for `delay_ms`, counted from the unit's spawn too, and only while its tags
/// pass any filter of `requires`, all of them when absent (04-capabilities/vision.md, A type may
/// hide; 04-capabilities/vision.md, A stealth may need any of its tags); of
/// `rider`, while one rides it, by its first rider's delay, breaks and tags instead
/// (04-capabilities/vision.md, A container may hide as its rider does).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StealthData {
    pub delay_ms: u64,
    #[serde(default)]
    pub breaks: Vec<StealthBreak>,
    /// The speed a step of the `move` break passes, in meters a second; with none, any step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed_max: Option<Speed>,
    #[serde(default)]
    pub requires: AnyOf<TagFilterData>,
    #[serde(default)]
    pub rider: bool,
}

/// What shows a unit of a stealth (04-capabilities/vision.md, The breaks).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StealthBreak {
    /// A target its attacks aim at.
    Attack,
    /// A shot of its weapons, in its tick and the next.
    Fire,
    /// A cast under way.
    Cast,
    /// A strike on it, in its tick and the next.
    Damage,
    /// A step past its `speed_max`.
    Move,
    /// A rider that fires from it aiming at a target.
    Riders,
}

impl DataSection for StealthData {
    const TABLE: DataTable = DataTable::new("A unit type's `stealth`");
}

impl Section for StealthData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "stealth";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
