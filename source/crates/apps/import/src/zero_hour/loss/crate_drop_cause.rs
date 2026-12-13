use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops an object's crate, or a crate template of its `CreateCrateDie`, or a part
/// of either (09-zero-hour.md, A crate object is a pickup).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum CrateDropCause {
    /// A `CreateCrateDie` names a death, a level or a status it dies by, which the import does not
    /// read.
    Filtered,
    /// A template no file defines.
    NoTemplate,
    /// A template draws: its chance is below 1, or it names other than one crate, or its crate's
    /// chance is below 1.
    Drawn,
    /// A template's crate is no object of a crate the import converts.
    NoCrate,
    /// Its kinds, a template's `KilledByType` or a crate's `RequiredKindOf` and
    /// `ForbiddenKindOf`, name a kind of no tag.
    Kinds,
    /// A crate refuses its owner's units, takes a human player's alone, or goes to several takers
    /// at once, which no pickup does.
    Takers,
    /// An object holds more than one crate collide module.
    Collides,
    /// A level crate reaches the units round its taker, `EffectRange`, which no filter of teams
    /// states.
    Range,
    /// A level crate adds its owner's levels and is no pilot's.
    Owner,
    /// A pilot's crate reaches past the vehicle it enters, gives it other than the pilot's own
    /// levels, or tests a science, or the vehicles it enters are not the first pilot's.
    Pilot,
    /// A money crate's `UpgradedBoost`, which it pays without.
    Boost,
    /// A unit crate names no unit, or a unit of no unit type.
    NoUnit,
    /// A number is none the engine holds: a radius, a life, a chance, an amount of money or a
    /// count of units.
    BadNumber,
    /// A crate's object gives no unit type.
    NoType,
    /// A salvage or level crate gives a level where the import has no track of veterancy: the
    /// level crate is dropped, and the salvage crate's case of a level.
    NoTrack,
}
