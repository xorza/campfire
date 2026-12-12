use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's `StealthUpdate` or its `StealthDetectorUpdate`
/// (09-zero-hour.md, A `StealthUpdate` is a stealth; 09-zero-hour.md, A `StealthDetectorUpdate` detects).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum StealthDropCause {
    /// It stealths only while its player holds a black market, `NO_BLACK_MARKET`.
    BlackMarket,
    /// It disguises its object as an enemy's, `DisguisesAsTeam`, as the Bomb Truck does, which
    /// waits for the slice of demolitions.
    Disguise,
    /// Its object stealths by its rider's stealth, `UseRiderStealth`, as the Combat Bike does,
    /// which waits for the slice of the containers left.
    RiderStealth,
    /// It tests its object's status, `RequiredStatus` or `ForbiddenStatus`.
    Status,
    /// A special power grants it, `GrantedBySpecialPower`, which waits for the GPS Scrambler's
    /// power.
    Granted,
    /// It detects objects of some kinds alone or none of some, `ExtraRequiredKindOf` or
    /// `ExtraForbiddenKindOf`, as a dozer detects mines, which waits for the slice of mines.
    Kinds,
    /// It starts off, `InitiallyDisabled`, as the Strategy Center's waits for its battle plan.
    StartsOff,
    /// It detects from a container that is no garrison, `CanDetectWhileContained`, as a portable
    /// structure does from its carrier.
    Contained,
    /// Its delay, its speed or its range is no number the engine holds.
    BadNumber,
}
