use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `EjectPilotDie` (pilots-and-deploy.md, An ejection is a death
/// action).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum EjectDropCause {
    /// It names a status it requires or exempts past `HIJACKED`, or its levels hold the regular
    /// level beside others, which no tag states.
    Filtered,
    /// Its ground list is of no file, or makes other than one object where it runs.
    List,
    /// Its pilot's object gives no unit type, or one of no track of veterancy.
    NoPilot,
    /// It dies of no death.
    NoDeath,
}
