use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::Share;
use serde::{Deserialize, Serialize};

/// A unit type's `follow` section, which makes each of its units tethered to a maker follow it
/// (04-capabilities/production.md, A tied unit may follow its maker): every `period_ms` it goes
/// over its maker's attack target by `attack`, toward its maker's goal by `scout`, or round its
/// maker by `guard`, and mends its maker by `mend` with its type's `repair`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowData {
    pub period_ms: u32,
    pub guard: FollowGuardData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<FollowReachData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scout: Option<FollowReachData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mend: Option<FollowMendData>,
}

/// A follower's guard: the distance of its point from its maker, and how near it settles there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowGuardData {
    pub range: Distance,
    pub settle: Distance,
}

/// How far from its maker a follower goes toward a place, and how far about it it wanders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowReachData {
    pub range: Distance,
    pub wander: Distance,
}

/// A follower's mend: it repairs its maker first while the maker's life is below `below` of its
/// most (04-capabilities/production.md, A follower mends its maker).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowMendData {
    pub below: Share,
}

impl DataSection for FollowData {
    const TABLE: DataTable = DataTable::new("A unit type's `follow`");
}

impl Section for FollowData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "follow";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
