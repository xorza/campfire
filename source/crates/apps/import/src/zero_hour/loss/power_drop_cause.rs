use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops a special power's button, which converts to no cast (09-zero-hour.md, A
/// power is a cast of its building).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum PowerDropCause {
    /// No file defines its power, or its building holds no `OCLSpecialPower` of it.
    NoPower,
    /// Its power is of another module than an `OCLSpecialPower`'s list made where its player
    /// aims, as a delivery by a transport, a unit's or a bounty.
    NotAtLocation,
    /// A list of its power makes other than one object of a single-burst `AutoHealBehavior`, or,
    /// alone, of a `DynamicShroudClearingRangeUpdate` and a clearing range above 0.
    NoMarker,
    /// Its marker's clearing range does not grow whole before it shrinks, shrinks to above 0, or
    /// its object is deleted before it shrinks, which no scan's area holds.
    Scan,
    /// Its burst heals objects of another `KindOf` than `VEHICLE`, which no tag of the mode marks.
    Kind,
    /// Its power heals and needs no science, whose perk gives its building its tag.
    NoScience,
    /// Its name, as the package names it, passes the bytes a name holds.
    LongName,
    /// Its building's module of the power holds other lists than the module the power was made
    /// of, its first producer's, whose one action and shared cooldown it would cast.
    OtherLists,
    /// Its producer runs its power by a `SpecialAbilityUpdate` whose effect, of the power's
    /// `Enum`, the import does not convert.
    Ability,
    /// Its producer's `SpecialAbilityUpdate` of it starts below 0 meters off, or takes a time
    /// below 0 or past what the game counts.
    AbilityNumber,
    /// Its unit packs after its ability triggers once, a wait its cast does not hold
    /// (09-zero-hour.md, The pack is the channel's wind-down).
    AbilityPack,
    /// Its `SABOTAGE_BUILDING` producer holds no `Sabotage*CrateCollide`, or one that takes a
    /// time below 0 or past what the game counts, or cash below 0.
    Sabotage,
    /// Its unit sabotages a supply drop zone, whose drop's timer it does not restart, or an
    /// internet center, whose hackers inside it does not disable
    /// (09-zero-hour.md, A sabotage's leftovers).
    SabotageLeftover,
    /// Its `HIJACK_VEHICLE` producer holds no `ConvertToHijackedVehicleCrateCollide`, or one of a
    /// kind the import does not read or of no tag.
    Hijack,
    /// Its `CONVERT_TO_CARBOMB` producer holds no `ConvertToCarBombCrateCollide`, or one of a
    /// kind the import does not read or of no tag.
    CarBomb,
    /// Its charge's `SpecialAbilityUpdate` names no `SpecialObject` a file defines, or one of no
    /// unit type, or its button targets no object for a power that only places its charges.
    Charge,
    /// Its `FIRE_WEAPON` producer's weapon of its slot is not one weapon in every set that fills
    /// the slot, one a source chooses, or one that does not kill a vehicle's pilot in a clip of one
    /// shot from no least range: the weapon an order fires once, which only a pilot's shot
    /// converts (09-zero-hour.md, A pilot's death leaves its vehicle to any infantry).
    FireWeapon,
    /// Its laser lock's producer has a switch or an assist, or no weapon set of its own fills the
    /// slot its lock holds (09-zero-hour.md, A laser lock is an assist of the unit's
    /// own).
    LaserLock,
    /// Its disguise's producer holds no `StealthUpdate` that `DisguisesAsTeam`, which the game
    /// disguises by, or one that reveals below 0 meters from its target.
    Disguise,
}
