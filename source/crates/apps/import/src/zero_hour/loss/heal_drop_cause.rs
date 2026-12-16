use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `AutoHealBehavior`, its `SupplyWarehouseCripplingBehavior`'s
/// heal, or its dozer's or worker's repair (09-zero-hour.md, The import converts every heal of a
/// unit), or what it loses of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum HealDropCause {
    /// A heal of no radius whose `StartHealingDelay` is other than an earlier heal's of its object,
    /// which the one struck modifier of its type cannot hold; no object of the game holds one.
    StartDelays,
    /// It names no trigger and does not start active, so it never heals.
    Inactive,
    /// A trigger no file defines.
    NoUpgrade,
    /// Its units are of a kind of no tag, or of more than one kind, which no filter of the
    /// engine's tags takes alike.
    Kinds,
    /// Its amount, its delay or its radius is no number above 0 the engine holds, or a
    /// crippling's amount no whole number; or a repair's
    /// share is no share from 0 to 1, or its idle time or range no number from 0 the engine
    /// holds; or a repair dock's time is no number from 0 the engine holds.
    BadNumber,
    /// The name of a trigger's or a conflict's modifier, or of the heal's, passes the bytes a
    /// declared name holds.
    LongName,
    /// A crippling's heal, which `SupplyWarehouseCripplingBehavior` starts at its object's first
    /// damage and the import at its spawn, so a warehouse a map places hurt heals before it is
    /// struck (09-zero-hour.md, A warehouse heals itself).
    SelfHealStart,
}
