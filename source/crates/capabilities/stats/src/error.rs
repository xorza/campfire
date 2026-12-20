use std::fmt;

use campfire_common::{DeclaredName, EnumAll};
use campfire_declarations::BookPlace;
use campfire_script::{CapabilityRefusal, ParamProblem};
use campfire_sim::Capability;
use campfire_values::{Stat, UnknownName};
use thiserror::Error;

/// Why a modifier does not load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ModifierProblem {
    /// A value is past what a number holds.
    #[error("a value past what a number holds")]
    Overflow,
    /// A time is negative, or too large to count in ticks.
    #[error("a time negative or too large to count in ticks")]
    Time,
    /// An aura's radius or a shield is negative, as a value or at a rank of a param.
    #[error("an aura radius or a shield below zero")]
    Negative,
    /// A param a call gives is also one of its own.
    #[error("a param both its own and given by a call")]
    GivenOwn,
    /// A param a call gives is read by a time, a shield or an aura's radius, not a stat change.
    #[error("a param given by a call read by other than a stat change")]
    GivenNotStat,
    /// A param a call gives that no stat change reads.
    #[error("a param given by a call that no stat change reads")]
    GivenUnread,
    /// More params a call gives than a call holds.
    #[error("more params given by a call than a call holds")]
    GivenTooMany,
}

/// Why a modifier's spec does not build: a problem of its values, or a name the match does not
/// have.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SpecError {
    #[error(transparent)]
    Problem(#[from] ModifierProblem),
    #[error(transparent)]
    Unknown(#[from] UnknownName),
}

/// Why an edge does not join a stat graph: the stat a change reads, or the stat it changes, is
/// not one of the graph's.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EdgeError {
    #[error("the read stat: {0}")]
    Read(UnknownName),
    #[error("the changed stat: {0}")]
    Changed(UnknownName),
}

impl EdgeError {
    /// The stat the graph does not hold.
    pub fn name(self) -> UnknownName {
        match self {
            Self::Read(name) | Self::Changed(name) => name,
        }
    }
}

/// Why a package's modifier breaks a rule of stats. Packages are untrusted, so each is an
/// expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModifierDataError {
    /// It grants a tag only the engine gives.
    #[error("the tag {0}, which only the engine gives")]
    EngineTag(DeclaredName),
}

/// Why a modifier's interval or start action breaks a rule of stats (04-capabilities/stats.md, A
/// modifier's interval may cast an action; 04-capabilities/stats.md, A modifier's start may cast
/// an action).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModifierActionError {
    /// A modifier's `interval_action` names an action of another kind.
    #[error("its interval action {0} is not of the `interval` kind")]
    NotInterval(DeclaredName),
    /// A modifier's `start_action` or `expire_action` names an action of another kind.
    #[error("its start or expire action {0} is not of the `start` kind")]
    NotStart(DeclaredName),
    /// A modifier of no interval names an interval action.
    #[error("it names an interval action and has no interval")]
    NoInterval,
}

/// Why a mode's stats have no order the stats refresh computes them in.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum StatGraphError {
    /// Live stat changes across the mode's modifiers read each other in a loop, through these
    /// stats.
    #[error("live stat changes read each other in a loop through {}", joined(.0))]
    Loop(Vec<Stat>),
}

/// The names of `stats`, in their order.
fn joined(stats: &[Stat]) -> String {
    let names: Vec<String> = stats.iter().map(Stat::to_string).collect();
    names.join(", ")
}

/// The modifier `modifier` of a package does not load, for `error`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierError {
    pub modifier: DeclaredName,
    pub error: SpecError,
}

/// Why the stats capability refused a script call: a script gave it a value it does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum StatsRefusal {
    /// A modifier's param that the way it applies gives none of: an action that does not
    /// declare it, or no action at all.
    ParamMissing,
    /// A modifier's per-rank param with no value at the rank the way applies it at.
    ParamShort,
    /// A modifier's param whose value, at a rank, is past what a number holds.
    ParamOverflow,
    /// A modifier's time that reads a scaling param, whose value only its source knows as it
    /// applies.
    ParamScalingTime,
    /// A modifier's time that is, at a rank, negative or too large to count in ticks.
    ParamTime,
    /// A param a modifier takes from its call that the call does not give.
    GivenMissing,
    /// A param a call gives that the modifier does not take from its call.
    GivenUnread,
    /// A param a call gives whose value is no number.
    GivenNotNumber,
    /// A negative count of a modifier's stacks.
    NegativeStacks,
    /// A count of a modifier's stacks above its `max_stacks`, or past what an instance holds.
    StacksAboveMax,
    /// A pool the unit does not have.
    NoPool,
    /// A negative amount to restore.
    NegativeRestore,
    /// A negative amount to set a pool to.
    NegativePool,
    /// A stat or level field of a unit that has no stats.
    NoStats,
}

impl CapabilityRefusal for StatsRefusal {
    const CAPABILITY: Capability = Capability::Stats;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::ParamMissing => "a param of the modifier, as the call applies it, is not given",
            Self::ParamShort => {
                "a param of the modifier has no value at the rank the call applies it at"
            }
            Self::ParamOverflow => "a param of the modifier is past what a number holds",
            Self::ParamScalingTime => "a time of the modifier reads a scaling param",
            Self::ParamTime => "a time of the modifier is negative or too large to count in ticks",
            Self::GivenMissing => "a param the modifier takes from its call is not given",
            Self::GivenUnread => "a param the call gives is not one the modifier takes",
            Self::GivenNotNumber => "a param the call gives is not a number",
            Self::NegativeStacks => "a count of a modifier's stacks is negative",
            Self::StacksAboveMax => "a count of a modifier's stacks is above its limit",
            Self::NoPool => "unit has no such pool",
            Self::NegativeRestore => "amount to restore is negative",
            Self::NegativePool => "amount to set a pool to is negative",
            Self::NoStats => "unit has no stats",
        }
    }
}

impl StatsRefusal {
    /// The refusal of a modifier's param that does not hold for `problem`.
    pub const fn param(problem: ParamProblem) -> Self {
        match problem {
            ParamProblem::Missing => Self::ParamMissing,
            ParamProblem::Short => Self::ParamShort,
            ParamProblem::Overflow => Self::ParamOverflow,
            ParamProblem::ScalingTime => Self::ParamScalingTime,
            ParamProblem::Time => Self::ParamTime,
        }
    }
}

/// Why a unit type's values do not make a unit. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UnitStartError {
    /// A stat its pools need is not one it gives a value.
    #[error("stat {0} is not declared")]
    MissingStat(Stat),
    /// A pool's maximum is not positive at level 1.
    #[error("stat {0} is not positive")]
    NotPositive(Stat),
    /// It has a `combat` section of more than pulses but not the life pool.
    #[error("a unit type with combat of more than pulses lacks the life pool")]
    NoLifePool,
    /// It has the life pool but no `combat` section.
    #[error("a unit type with the life pool lacks combat")]
    NoCombat,
}

/// A way a modifier is applied, by the ways stats give (04-capabilities/stats.md, An application
/// never fails after its call): with an action of its package, at each of the action's ranks, or
/// with no action, at rank 1.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Action(DeclaredName),
    NoAction,
}

impl fmt::Display for Way {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Action(action) => write!(f, "action {action}"),
            Self::NoAction => f.write_str("no action"),
        }
    }
}

/// Why a package's modifier breaks a rule of the ways that apply it. Packages are untrusted, so
/// each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AppliedError {
    /// A param it reads does not hold as it reads it, as the way `way` applies it; its own param
    /// whatever applies it, when `way` is none.
    #[error("{}", param_of(.param, .way.as_ref()))]
    Param {
        param: DeclaredName,
        way: Option<Way>,
        #[source]
        problem: ParamProblem,
    },
    /// An aura radius or a shield is below zero, as its own param or one an action gives it.
    #[error(transparent)]
    Sign(#[from] ModifierProblem),
    /// It reads params a call gives, and data applies it, which gives none.
    #[error("a call gives its params, and data applies it")]
    GivenByData,
    /// It is the passive of two owners of its package, unit types or actions, each by its
    /// `passive`, which would share its hold: of the place of the error and `first`.
    #[error("modifier {modifier} is also the passive of {first}")]
    SharedPassive {
        modifier: DeclaredName,
        first: BookPlace,
    },
}

/// A modifier's param `param`, as the way `way` applies the modifier, or its own when none does.
fn param_of(param: &DeclaredName, way: Option<&Way>) -> String {
    match way {
        Some(way) => format!("param {param}, by {way}"),
        None => format!("its own param {param}"),
    }
}
