use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `SlavedUpdate` or `UpgradeDie` (drones-and-slaves.md, A
/// `SlavedUpdate` is a follow; drones-and-slaves.md, A drone's death frees its upgrade).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum SlaveDropCause {
    /// A `SlavedUpdate` of no `GuardMaxRange` that attacks, scouts or repairs, which a follow
    /// guards round its maker for.
    NoGuard,
    /// A `SlavedUpdate` of a range or a wander below 0, or of a repair rate no `Num` holds.
    BadNumber,
    /// A `SlavedUpdate` that repairs, of an object that repairs as a dozer already, whose one
    /// repair the follow's mend would take.
    Repairs,
    /// An `UpgradeDie` that names a level or a status it dies by, which no death action tests.
    Filtered,
    /// An `UpgradeDie` of no `UpgradeToRemove`, or of one no file defines.
    NoUpgrade,
    /// An `UpgradeDie` of no death.
    NoDeath,
}
