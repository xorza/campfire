use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `RebuildHoleExposeDie`, or a part of it (09-zero-hour.md, A
/// hole is its building's death; 04-capabilities/production.md, A hole rebuilds its building).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum HoleDropCause {
    /// Its levels or statuses narrow the deaths it leaves its hole on, which no test of its death
    /// action states.
    Narrowed,
    /// Its `HoleName` names no object, or the hole gives no unit type.
    NoHole,
    /// It turns the attacks on its building to its hole, and its hole's to the hole's site, where
    /// an attack ends with its target.
    Attackers,
    /// Its hole has no `RebuildHoleBehavior`, names no worker's object, or waits no whole frame
    /// for its worker, which `RebuildHoleBehavior::update` then never makes: the hole rebuilds
    /// nothing.
    NoWorker,
    /// No worker's command set builds its building, its hole's or another: the hole rebuilds
    /// nothing.
    NoBuilder,
}
