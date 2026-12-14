use campfire_common::{DeclaredName, EnumAll};
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use thiserror::Error;

/// Why a projectile type breaks a rule of the projectiles. Packages are untrusted, so each is an
/// expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProjectileError {
    /// A homing projectile no faster than the mode's move speed cap, which might never catch a
    /// unit.
    #[error("a homing projectile is faster than the mode's move speed cap")]
    NotFaster,
    /// A projectile that hits nothing, and homes, stops on a hit, hits once a cast, or is wide
    /// on a line, as only one that hits can.
    #[error("a projectile that hits nothing neither homes, stops, hits once a cast nor is wide")]
    HitsNothing,
    /// It gives `gravity`, which the script API plans and the release does not read yet.
    #[error("gravity is planned, and the release does not read it yet")]
    Gravity,
}

/// Why a projectile's data is none a unit type may give: data is untrusted, so each is an expected
/// failure, which fails the section's read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProjectileDataError {
    #[error("a projectile's speed is positive")]
    Speed,
    #[error("a projectile's width is not negative")]
    NegativeWidth,
    /// A width whose half, the radius of the circle it flies as, is past `MAX_BOUND`.
    #[error("a projectile's width is at most 4,096 m")]
    WideWidth,
    #[error("a projectile's range is not negative")]
    Range,
    /// A curve beside what only a line or a homing flight takes: a curve ends at its target and
    /// at its first hit, and falls by no gravity.
    #[error("a curve takes no `homing`, `gravity`, `range`, `stop_on_hit` or `once_per_cast`")]
    CurveOfLine,
    #[error("a curve's point is a fraction from 0 to 1 and a height up to 2,048 m either way")]
    CurvePoint,
    #[error("a curve's `follow` is not negative")]
    CurveFollow,
    #[error("a curve's `life_ms` is positive")]
    CurveLife,
    /// A steer beside what another flight takes: a steered projectile ends at its target, at its
    /// first hit and as its fuel runs out, and falls by no gravity.
    #[error(
        "a steer takes no `homing`, `curve`, `gravity`, `range`, `stop_on_hit` or `once_per_cast`"
    )]
    SteerOfLine,
    #[error("a steer leaves no faster than its projectile's speed")]
    SteerLaunch,
    #[error("a steer's `fuel_ms` is positive")]
    SteerFuel,
    #[error("a steer's `fall_gravity` goes with its `fuel_ms`")]
    SteerFall,
    #[error(
        "a steer's turn rate and acceleration are not negative, its fall's gravity is positive, and its other numbers are from 0 to 2,048"
    )]
    SteerNumber,
    /// A fall beside what another flight takes: a fall ends at its height, at its first hit or
    /// on the ground, falls by its own gravity and flies to no target.
    #[error(
        "a fall takes no `homing`, `curve`, `steer`, `gravity`, `range`, `stop_on_hit` or `once_per_cast`"
    )]
    FallOfLine,
    #[error("a fall's gravity is above 0 and at most 2,048 m/s²")]
    FallGravity,
    #[error("a fall's `end_height` is from 0 to 2,048")]
    FallEnd,
}

/// Why a unit type's decoys break a rule of the projectiles. Packages are untrusted, so each is an
/// expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DecoysError {
    /// Its decoy is a type an action delivers, which no volley spawns.
    #[error("a decoy is a unit type that stands, not one an action delivers")]
    Delivered,
    #[error("a decoy's chance is from 0 to 1")]
    Chance,
    #[error("a decoy's `life_ms` is positive")]
    Life,
    #[error("the `every_ms` between volleys of decoys is positive")]
    Every,
}

/// Why an action's projectile delivery breaks a rule of the projectiles. Packages are untrusted,
/// so each is an expected failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProjectileDeliveryError {
    /// It delivers a unit type with no `projectile` section.
    #[error("unit type {0} lacks the projectile section its delivery needs")]
    NotProjectile(DeclaredName),
    /// It aims at nothing, and a projectile but a fall, which falls under where it launches,
    /// needs an aim.
    #[error("it aims at nothing, and a projectile but a fall needs an aim")]
    NoAim,
    /// Its projectile homes, and it aims at no unit, or launches more than one.
    #[error("a homing projectile flies one at a time, at a unit target")]
    Homing,
    /// Its projectile flies a curve, and it aims along a direction, or spreads several.
    #[error("a curve flies at a unit or a point, several of no spread together")]
    Curve,
    /// Its projectile is steered, and it aims along a direction, or spreads several.
    #[error("a steered projectile flies at a unit or a point, several of no spread together")]
    Steered,
    /// Its projectile falls, and it aims along a direction, or spreads several.
    #[error(
        "a falling projectile falls aimed at a unit, a point or nothing, several of no spread together"
    )]
    Fall,
    /// It has an `on_hit` list or hook, and its projectile hits nothing.
    #[error("an `on_hit`, and its projectile hits nothing")]
    NoHit,
}

/// Why the projectiles capability refused a script call: a script gave it a value it does not
/// take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum ProjectilesRefusal {
    /// A projectile launched in another form than its type flies: a homing type at a unit, a
    /// curve, a steered or a falling type at a unit or a point, a line type along a direction.
    OtherFlight,
}

impl CapabilityRefusal for ProjectilesRefusal {
    const CAPABILITY: Capability = Capability::Projectiles;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::OtherFlight => {
                "a homing projectile flies at a unit, a curve, a steered or a falling one at a unit or a point, and a line projectile along a direction"
            }
        }
    }
}
