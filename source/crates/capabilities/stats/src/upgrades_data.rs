use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_values::{Share, TagFilterData};
use serde::{Deserialize, Serialize};

/// A unit type's `upgrades`: the modifiers of its package its units hold while their player's
/// modifiers and their own meet each entry (04-capabilities/stats.md, A unit type takes modifiers
/// by upgrades).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UpgradesData(pub Vec<UpgradeData>);

/// One entry of `upgrades`: its `triggers`, any one of which, or with `all` every one, must be
/// held, each from `sources` sources at the least, 1 by default, none for an entry always met,
/// its `conflicts`, none of which may be, the tags its unit must pass, `when`, the share of its
/// unit's most life its life must be at most, `below`, and the `modifier` it then holds, while it
/// is met, or for good once met under `stays` (04-capabilities/stats.md, An upgrade may stay;
/// 04-capabilities/stats.md, A hurt is an upgrade entry).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeData {
    pub triggers: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
    #[serde(
        default = "UpgradeData::one_source",
        skip_serializing_if = "UpgradeData::is_one_source"
    )]
    pub sources: NonZeroU32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<Share>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stays: bool,
    pub modifier: DeclaredName,
}

impl UpgradeData {
    /// One source, which a trigger needs by default.
    const fn one_source() -> NonZeroU32 {
        NonZeroU32::MIN
    }

    /// Whether `sources` is the one a trigger needs by default.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes the field by reference"
    )]
    fn is_one_source(sources: &NonZeroU32) -> bool {
        *sources == NonZeroU32::MIN
    }
}

impl Section for UpgradesData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "upgrades";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
