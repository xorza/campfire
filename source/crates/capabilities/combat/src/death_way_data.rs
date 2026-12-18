use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_math::Num;
use campfire_values::TagFilterData;
use serde::{Deserialize, Serialize};

/// A way a unit's death may take, as its type's `on_death` lists it: the death kinds it takes,
/// `deaths`, every kind when empty; the test its unit's tags pass as it dies, `when`; its weight
/// among the ways that take a death, and the weight it adds, in hundredths, for each whole of its
/// unit's most life the killing damage passed its life by, `overkill_percent`, the sum truncated
/// toward 0 and its weight at least 1;
/// and the time it keeps its unit, `keep_ms`, and the most a draw adds to it, `spread_ms`, as
/// Zero Hour's `SlowDeathBehavior` takes its `DeathTypes`, `ProbabilityModifier`,
/// `ModifierBonusPerOverkillPercent`, `DestructionDelay` and `DestructionDelayVariance`
/// (04-capabilities/combat.md, A death takes a way of its type).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeathWayData {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deaths: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
    #[serde(
        default = "DeathWayData::one",
        skip_serializing_if = "DeathWayData::is_one"
    )]
    pub weight: NonZeroU32,
    #[serde(default, skip_serializing_if = "DeathWayData::is_zero")]
    pub overkill_percent: Num,
    pub keep_ms: u32,
    #[serde(default, skip_serializing_if = "DeathWayData::is_none")]
    pub spread_ms: u32,
}

impl DeathWayData {
    const fn one() -> NonZeroU32 {
        NonZeroU32::MIN
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes its field by reference"
    )]
    const fn is_one(weight: &NonZeroU32) -> bool {
        weight.get() == 1
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes its field by reference"
    )]
    fn is_zero(overkill: &Num) -> bool {
        *overkill == Num::ZERO
    }

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde's `skip_serializing_if` passes its field by reference"
    )]
    const fn is_none(spread_ms: &u32) -> bool {
        *spread_ms == 0
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use std::num::NonZeroU32;

    use campfire_math::Num;

    use crate::death_way_data::DeathWayData;

    impl DeathWayData {
        /// The way of every death and every unit, of weight 1, that keeps its unit `keep_ms`.
        pub const fn kept(keep_ms: u32) -> Self {
            Self {
                deaths: Vec::new(),
                when: None,
                weight: NonZeroU32::MIN,
                overkill_percent: Num::ZERO,
                keep_ms,
                spread_ms: 0,
            }
        }
    }
}
