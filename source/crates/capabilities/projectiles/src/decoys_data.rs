use std::num::{NonZeroU8, NonZeroU32};

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::TagFilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `decoys`: while its unit's tags pass `when`, each projectile whose type's tags
/// `fools` selects, launched tracking it, draws below `chance` to turn, `delay_ms` after it
/// launched, toward the decoy of its last volley nearest it, harmless from then on; the first
/// that draws while none of its decoys lives and none is due has it throw, `latency_ms` after,
/// a volley of `volley` units of `unit`, each living `life_ms`, then one each `every_ms`, while
/// its tags pass `throw_when`, `volleys` in all until its home refills them, or `reload_ms` after
/// its last, as Zero Hour's `CountermeasuresBehavior` (projectiles-that-can-be-shot.md, A type
/// may throw decoys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecoysData {
    pub unit: DeclaredName,
    pub life_ms: u32,
    pub volley: NonZeroU8,
    pub volleys: NonZeroU8,
    pub every_ms: u32,
    #[serde(default, skip_serializing_if = "DecoysData::is_now")]
    pub latency_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reload_ms: Option<NonZeroU32>,
    pub chance: Num,
    pub delay_ms: u32,
    pub fools: TagFilterData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub throw_when: Option<TagFilterData>,
}

impl DecoysData {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    const fn is_now(ms: &u32) -> bool {
        *ms == 0
    }
}

impl DataSection for DecoysData {
    const TABLE: DataTable = DataTable::new("A unit type's `decoys`");
}

impl Section for DecoysData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "decoys";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
