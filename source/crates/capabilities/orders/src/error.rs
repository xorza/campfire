use campfire_common::EnumAll;
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use campfire_values::TimeTooLarge;
use thiserror::Error;

/// Why a unit type's AI does not load. Packages are untrusted, so each is an expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AiError {
    /// The think period is too long to count in ticks.
    #[error("think period: {0}")]
    Time(#[from] TimeTooLarge),
    /// The script has no `on_think(ctx, unit)`.
    #[error("AI script has no on_think(ctx, unit)")]
    NoThink,
    /// An avatar's type gives `orders`, and bots play an avatar.
    #[error("an avatar takes no `orders`: bots play it")]
    AvatarOrders,
}

/// Why a wander's range does not hold: its low end lies above its high.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a wander's range runs from its low end up to its high")]
pub struct InvertedRange;

/// Why a unit type's wander does not load. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WanderError {
    /// The type does not walk, so it cannot wander.
    #[error("a type that wanders walks")]
    NoWalk,
}

/// Why a unit type's idle scan does not load. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum AcquireError {
    /// The scan's period is too long to count in ticks.
    #[error("scan period: {0}")]
    Time(#[from] TimeTooLarge),
    /// The scan names no filter, so it would take no target.
    #[error("an `acquire` names no filter of its targets")]
    NoTargets,
    /// The type has no weapon to attack what it finds.
    #[error("a type that scans has a weapon")]
    NoWeapon,
}

/// Why the orders capability refused a script call: a script gave it a value it does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum OrdersRefusal {
    /// An attack order on a unit that is not a living enemy.
    NotAnEnemy,
    /// An attack order on a target none of the unit's weapons selects.
    NoAttack,
    /// A set of target priorities past the 256 a match holds.
    NoPrioritySet,
}

impl CapabilityRefusal for OrdersRefusal {
    const CAPABILITY: Capability = Capability::Orders;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::NotAnEnemy => "target is not a living enemy",
            Self::NoAttack => "unit has no attack for the target",
            Self::NoPrioritySet => "a set of target priorities is 0 to 255",
        }
    }
}

/// Why the mode's `[guard]` does not load. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum GuardError {
    /// A time is too long to count in ticks.
    #[error("guard's time: {0}")]
    Time(#[from] TimeTooLarge),
    /// A range's ratio is below 0.
    #[error("a guard's ratio is at least 0")]
    Negative,
    /// The outer range's ratio is below the inner's.
    #[error("a guard's outer ratio is at least its inner")]
    OuterInside,
    /// A sweep's reach lies below 0 or past the world's bound.
    #[error("a sweep's reach lies from 0 to the world's bound")]
    Reach,
}

/// Why an action's `withdraw` does not load. Packages are untrusted, so each is an expected
/// failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WithdrawError {
    /// Its distance lies at 0 or below, or past the world's bound.
    #[error("a withdraw's distance lies past 0 and within the world's bound")]
    Distance,
}

/// Why the mode's `[retaliation]` or a unit type's `retaliate` does not load. Packages are
/// untrusted, so each is an expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RetaliationError {
    /// The chase is too long to count in ticks.
    #[error("retaliation's chase: {0}")]
    Time(#[from] TimeTooLarge),
    /// A ratio of the unit's watch is below 0.
    #[error("a retaliation's ratio is at least 0")]
    Negative,
    /// The type has no weapon to answer with.
    #[error("a type that retaliates has a weapon")]
    NoWeapon,
    /// The type does not walk, so it cannot chase.
    #[error("a type that retaliates walks")]
    NoWalk,
    /// The type has no watch to bound its chase by.
    #[error("a type that retaliates watches")]
    NoWatch,
}
