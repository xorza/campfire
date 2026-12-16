use campfire_common::DeclaredName;
use campfire_values::UnknownName;
use thiserror::Error;

use crate::list_hook::ListHook;
use crate::planned_effect::PlannedEffect;

/// A rule a listed effect breaks: a rule of its numbers, or the release's.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EffectRule {
    /// An effect the release does not run yet.
    #[error("`{}` is an effect the release does not run yet", .0.name())]
    Planned(PlannedEffect),
    /// A value, at some rank, past what a sim number holds.
    #[error("a number past what a sim number holds")]
    Overflow,
    /// A value, at some rank, below 0.
    #[error("a number below 0")]
    Negative,
    /// A duration that is no whole number of milliseconds within a `u32` at every rank, or that
    /// reads a scaling param.
    #[error("a duration of no whole milliseconds")]
    Duration,
    /// A count, as a resource's amount, that is no whole number within a `u32` at every rank, or
    /// that reads a scaling param.
    #[error("a count of no whole number")]
    Count,
    /// A list of a delivery's hit or end on an action that delivers nothing, which never runs.
    #[error("the action delivers nothing to hit or end")]
    NoDelivery,
    /// A list of a channel's tick on an action that channels nothing, which never runs.
    #[error("the action channels nothing to tick")]
    NoChannel,
    /// An effect to the unit reached in a list that reaches none: `on_end`, or `on_resolve` of an
    /// action that aims at no unit.
    #[error("an effect to the unit reached, where the list reaches none")]
    NoUnit,
    /// A spawn of a unit type with a box body, which only a placement places, as an effect has no
    /// placement's checks, but one in its acting unit's stead.
    #[error(
        "spawns a unit type with a box body, which only a placement or a spawn in its stead places"
    )]
    SpawnBox,
    /// A `nearest`'s reach at or below 0, or past the world's bound.
    #[error("a `nearest`'s reach at or below 0 or past the world's bound")]
    NearestReach,
    /// A spawn's or a modifier's most time with no least, from which its draw starts.
    #[error("a `duration_ms_max` with no `duration_ms`")]
    MaxAlone,
    /// A spawn's death at its life's end with no life to end.
    #[error("a spawn's `dies` with no `duration_ms`")]
    SpawnDiesAlone,
    /// A count or a scatter of units stuck to a host, laid as a border, or each inside a
    /// container, which stand where those place them.
    #[error("a spawn's `count` or `scatter` of units stuck, bordered or inside")]
    SpawnCountTied,
    /// A count past `most`, the most a spawn makes.
    #[error("a spawn's `count` past {most}")]
    SpawnCount { most: usize },
    /// A scatter of a gap of 0 or less, of a `near` below 0 or out of order, or past `far`.
    #[error("a spawn's `scatter` of a gap of 0 or less, or a `near` out of 0 to `far` or of order")]
    SpawnScatter,
    /// A border of units stuck to a host, which stand at its place, not about it.
    #[error("a spawn's `border` of units it sticks")]
    SpawnBorderStuck,
    /// A border's spacing of 0 or less, whose rings never part.
    #[error("a spawn's `border` of a spacing of 0 or less")]
    SpawnSpacing,
    /// A clearance of a radius below 0.
    #[error("a spawn's `clear` of a radius below 0")]
    SpawnClearRadius,
    /// A reach to open ground of 0 or less, or of units stuck to a host or inside a container,
    /// which stand where those place them.
    #[error("a spawn's `open_within` of 0 or less, or of units stuck or inside")]
    SpawnOpen,
    /// A spawn inside a container that ties its unit, gives it a life, a level or a border, which
    /// its container's riding holds no place for.
    #[error(
        "a spawn `inside` a container takes no `stick`, `tethered`, `border`, `duration_ms` or `inherits`"
    )]
    SpawnInsideTied,
    /// A purge of a tag only the engine gives.
    #[error("purges {0}, a tag only the engine gives")]
    EngineTag(DeclaredName),
}

/// Why a listed effect does not resolve: a rule an effect of the list `list` breaks, the
/// effect's own list or one it holds, or a name the match does not have.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EffectError {
    #[error("its {list:?} list: {rule}")]
    Rule { list: ListHook, rule: EffectRule },
    #[error(transparent)]
    Unknown(#[from] UnknownName),
}
