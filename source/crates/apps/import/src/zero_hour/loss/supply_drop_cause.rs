use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a supply module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum SupplyDropCause {
    /// A dock that holds no box.
    NoBoxes,
    /// A number past what the engine holds.
    BadNumber,
    /// A gatherer, or a unit a building spawns, that does not move.
    NoWalker,
    /// A unit a building of no production spawns, which has no exit to leave.
    NoExit,
    /// A spawned unit that no file defines.
    NoObject,
    /// A kept spawn of no life, which never dies to come back.
    Unliving,
    /// A gatherer whose gather's name, of its kind and its type's, passes the bytes a declared
    /// name holds.
    LongName,
    /// An `OCLUpdate` the import does not convert to a drop zone: one that makes its list at its
    /// own place, or of no list (09-zero-hour.md, A drop zone's run is an interval).
    ObjectsOverTime,
    /// An `OCLUpdate` whose `MaxDelay` is not its `MinDelay`, as a modifier's interval is one
    /// time.
    OverTimeSpread,
    /// An `OCLUpdate`'s wait pushed back while its object is disabled, as
    /// `OCLUpdate::update` does each frame it is: the interval runs on.
    OverTimeDisabled,
    /// An `OCLUpdate` that waits for a player to take it, whose wait runs on through a capture by
    /// a player of the same faction, where `OCLUpdate::update` starts it again for each new
    /// player's color (09-zero-hour.md, A pad delivers by its owner's faction).
    OverTimeCapture,
    /// A hack's cash at a veterancy past regular that is not its regular cash, as the import
    /// gives no unit a veterancy.
    HackVeterancy,
    /// A hack's `XpPerCashUpdate`, as the import gives no unit a veterancy.
    HackExperience,
    /// A hack's `CashUpdateDelayFast`, its delay in a building, as no stat scales a channel's
    /// ticks (09-zero-hour.md, A hack inside is no faster).
    HackInBuilding,
    /// A hack's pack spread by its `PackUnpackVariationFactor`, as a channel's wind-down does not
    /// spread (04-capabilities/actions.md, A channel with no end).
    PackSpread,
    /// A leader's spawns, which take its orders in place of their own `MobMemberSlavedUpdate`:
    /// its catch-up, its crisis bail and its self-tasking go, and no spawn of a hurt leader goes
    /// prone (09-zero-hour.md, The import converts a mob).
    LedSpawns,
    /// A spawn whose object gives no unit type, as one of a locomotor no file defines, which the
    /// import refuses as it refuses the type.
    NoType,
}
