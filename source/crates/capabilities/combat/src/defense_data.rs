use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A defense of a unit type's `combat.defenses`: the attack its unit fires whenever the weapon is
/// ready at the unit it tracks, which a scan chooses every `scan_ms` within `scan_range` by
/// `targets`, a list of ranks, each the filters any of which selects a unit of that rank
/// (projectiles-that-can-be-shot.md, A type may defend with a weapon of its own).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefenseData {
    pub weapon: DeclaredName,
    pub targets: Vec<Vec<FilterData>>,
    #[serde(default, skip_serializing_if = "DefenseData::is_zero")]
    pub scan_ms: u64,
    pub scan_range: Num,
}

impl DefenseData {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's skip_serializing_if passes the field by reference"
    )]
    const fn is_zero(ms: &u64) -> bool {
        *ms == 0
    }
}
