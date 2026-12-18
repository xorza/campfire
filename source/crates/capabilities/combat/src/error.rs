use campfire_common::{DeclaredName, EnumAll};
use campfire_script::CapabilityRefusal;
use campfire_sim::Capability;
use campfire_values::TimeTooLarge;
use thiserror::Error;

/// Why the mode's `[combat]` or an attack breaks a rule of combat. Packages are untrusted, so
/// each is an expected failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CombatDataError {
    /// No damage kinds for its damage.
    #[error("the mode declares combat, and no damage kinds")]
    NoDamageKinds,
    /// No life pool for its units to die at the end of.
    #[error("the mode declares combat, and no life pool")]
    NoLifePool,
    /// A time a strike is remembered below the assist window.
    #[error("attackers_ms is at least assist_window_ms")]
    AttackersKept,
    /// An attack that aims at something but a unit.
    #[error("an attack aims at a unit")]
    AttackAims,
    /// A weapon's own period that is not whole milliseconds above 0 at a rank.
    #[error("a weapon's own period is whole milliseconds above 0")]
    Period,
    /// A weapon's most period below its least at a rank (09-zero-hour.md, The Scud Storm is an
    /// attack its power orders).
    #[error("a weapon's `period_ms_max` is at least its `period_ms`")]
    PeriodMax,
    /// A weapon's own damage that is not a number at least 0 at a rank.
    #[error("a weapon's own damage is a number at least 0")]
    Amount,
    /// A weapon's clip that is not shots of 1 to 65,535 and a reload of whole milliseconds at a
    /// rank.
    #[error("a weapon's clip is shots of 1 to 65,535 and a reload of whole milliseconds")]
    Clip,
    /// A time of a weapon too large to count in ticks at the match's rate.
    #[error(transparent)]
    Time(#[from] TimeTooLarge),
    /// A weapon whose delivery is an area or a projectile that flies in a line, where a weapon's
    /// is a projectile launched at a unit.
    #[error("a weapon's delivery is a projectile launched at a unit")]
    Delivery,
    /// A splash's outer ring whose amount is not a number at least 0 at a rank.
    #[error("a splash's outer ring deals a number at least 0")]
    OuterAmount,
    /// A pattern, or a scatter of a delivery, and no projectile of the delivery that flies to a
    /// point for it to aim.
    #[error("a pattern, or a delivery's scatter, aims a projectile of it that flies to a point")]
    Scatter,
    /// A pattern of a weapon of no clip, which keeps the places its shots used.
    #[error("a pattern goes with a clip")]
    PatternClip,
    /// A splash at its source's place, one that spares its source's kin, or a suicide, each of
    /// a hit at once, beside a delivery, whose splash goes off where its projectile ends
    /// (04-capabilities/combat.md, An attack may spend its unit).
    #[error(
        "a splash at its source, a splash that spares its kin and a suicide fire no projectile"
    )]
    AtAttacker,
    /// A suicide's damage not above 0.
    #[error("a suicide deals its unit a damage above 0")]
    Suicide,
    /// A speed, which delays the hit of a weapon of no delivery, and a delivery.
    #[error("a speed delays the hit of a weapon of no delivery")]
    Speed,
    /// A rate bonus beside the stat `rate`, which already speeds the weapon.
    #[error("a rate bonus speeds a weapon's own period")]
    RateBonus,
    /// A pre-attack whose time is not a whole number of milliseconds at least 0 at a rank.
    #[error("a pre-attack lasts a whole number of milliseconds at least 0")]
    PreAttack,
    /// A damage bonus beside the stat `damage`, which already gives the weapon's damage.
    #[error("a damage bonus scales a weapon's own amount")]
    DamageBonus,
    /// A splash's outer ring beside the stat `damage`, whose own amount no bonus would scale as
    /// the weapon's.
    #[error("a splash's outer ring goes with a weapon's own amount")]
    OuterBesideStat,
    /// A streak of no stage, of more than 256, or of stages whose shots do not strictly grow.
    #[error("a streak has 1 to 256 stages, their shots strictly growing")]
    Stages,
    /// More target modifiers than a unit's gains hold.
    #[error("the mode lists at most 32 target modifiers")]
    TargetModifiers,
}

/// Why a unit type's death actions break a rule of combat (04-capabilities/combat.md, A death
/// action tests its unit and its killer).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DeathError {
    /// A name in `combat.deaths` of an action of another kind.
    #[error("`combat.deaths` names {0}, an action not of the kind `death`")]
    NotDeath(DeclaredName),
    /// More ways in `combat.on_death` than a way's id counts.
    #[error("`combat.on_death` lists more than 256 ways")]
    TooManyWays,
}

/// Why an action's detonation breaks a rule of combat (04-capabilities/combat.md, A detonation is
/// an effect).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DetonateError {
    /// A detonation of a name of no attack of its package.
    #[error("`detonate` names {0}, no attack")]
    NotAttack(DeclaredName),
    /// A detonation of a weapon of no splash, which strikes no unit at its place.
    #[error("`detonate` names {0}, a weapon of no splash")]
    NoSplash(DeclaredName),
    /// A detonation of a weapon that fires a projectile, where a detonation goes off at once.
    #[error("`detonate` names {0}, a weapon of a projectile")]
    Projectile(DeclaredName),
}

/// Why a unit type's pulses break a rule of combat (04-capabilities/combat.md, A type may fire at
/// its place).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PulseError {
    /// A pulse of a name of no attack.
    #[error("`combat.pulses` names {0}, no attack")]
    NotAttack(DeclaredName),
    /// A pulse of a weapon of no splash, which strikes no unit at its place.
    #[error("`combat.pulses` names {0}, a weapon of no splash")]
    NoSplash(DeclaredName),
    /// A pulse of a weapon that fires a projectile, where a pulse strikes at once.
    #[error("`combat.pulses` names {0}, a weapon of a projectile")]
    Projectile(DeclaredName),
    /// A pulse of a weapon whose clip refills at a home, which a pulse has not.
    #[error("`combat.pulses` names {0}, a weapon whose clip refills at home")]
    HomeClip(DeclaredName),
    /// A swelling pulse of another swell or delay than its type's first swelling pulse, where a
    /// unit swells once.
    #[error("`combat.pulses` swells {0} apart from its first swelling pulse")]
    Swells(DeclaredName),
    /// A pulse that spreads its shots, of a weapon of a clip, whose reload its spread does not
    /// time.
    #[error("`combat.pulses` spreads the shots of {0}, a weapon of a clip")]
    SpreadClip(DeclaredName),
    /// A pulse's delay, swell or spread too large to count in ticks at the match's rate.
    #[error(transparent)]
    Time(#[from] TimeTooLarge),
}

/// Why a unit type's defenses break a rule of combat (04-capabilities/combat.md, A type may
/// defend with a weapon of its own).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DefenseError {
    /// A defense of a name of no attack.
    #[error("`combat.defenses` names {0}, no attack")]
    NotAttack(DeclaredName),
    /// A defense of a weapon that fires a projectile, where a defense strikes at once.
    #[error("`combat.defenses` names {0}, a weapon of a projectile")]
    Projectile(DeclaredName),
    /// A defense of a weapon whose speed delays its hit, where a defense strikes at once.
    #[error("`combat.defenses` names {0}, a weapon whose speed delays its hit")]
    Slow(DeclaredName),
    /// A defense of a weapon whose clip refills at a home, which a defense has not.
    #[error("`combat.defenses` names {0}, a weapon whose clip refills at home")]
    HomeClip(DeclaredName),
    /// A defense of no rank of targets, or of a rank of no filter, which selects no unit.
    #[error("a defense's targets hold at least one rank, and each rank a filter at least")]
    NoTargets,
    /// A defense of a scan range below 0.
    #[error("a defense's scan range is at least 0")]
    NegativeRange,
    /// A defense's scan period too large to count in ticks at the match's rate.
    #[error(transparent)]
    Time(#[from] TimeTooLarge),
}

/// Why a unit type's mine breaks a rule of combat (04-capabilities/combat.md, A mine is a unit its
/// toucher sets off).
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MineError {
    /// A mine of a name of no attack.
    #[error("`combat.mine` names {0}, no attack")]
    NotAttack(DeclaredName),
    /// A mine of a weapon that fires a projectile, where a mine strikes at once.
    #[error("`combat.mine` names {0}, a weapon of a projectile")]
    Projectile(DeclaredName),
    /// A mine of a weapon whose speed delays its hit, where a mine strikes at once.
    #[error("`combat.mine` names {0}, a weapon whose speed delays its hit")]
    Slow(DeclaredName),
    /// A mine of no filter of touchers, which no unit sets off.
    #[error("a mine's touchers hold a filter at least")]
    NoTouchers,
    /// A mine whose toucher's move or least life lies below 0.
    #[error("a mine's move and its least life are at least 0")]
    Negative,
}

/// Why a unit type's deploy breaks a rule of combat (04-capabilities/combat.md, A type may deploy
/// to attack).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DeployError {
    /// An unpack's or a pack's time too large to count in ticks at the match's rate.
    #[error(transparent)]
    Time(#[from] TimeTooLarge),
}

/// Why a unit type's responses break a rule of combat (04-capabilities/combat.md, A type
/// answers the damage it takes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ResponseError {
    /// A response of a limit below 0.
    #[error("a response's limit is at least 0")]
    Negative,
}

/// Why a unit type's `undying` breaks a rule of combat (04-capabilities/combat.md, A type may be
/// undying).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum UndyingError {
    /// A floor not above 0, which would leave a unit dead.
    #[error("an `undying` floor is above 0")]
    Floor,
    /// An `undying` beside a `second_life`, whose first death the floor would never reach.
    #[error("a type of `undying` does not live twice")]
    SecondLife,
}

/// Why the combat capability refused a script call: a script gave it a value it does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub enum CombatRefusal {
    NegativeDamage,
    /// A heal of a negative amount.
    NegativeHeal,
    /// An attack field or an extra attack of a unit that has no attack.
    NoAttack,
    /// A unit to respawn that is alive.
    RespawnAlive,
    /// A unit to respawn whose type despawns when it dies.
    RespawnDespawns,
    /// A window of recent attackers past the time the mode remembers a strike.
    WindowPastKept,
}

impl CapabilityRefusal for CombatRefusal {
    const CAPABILITY: Capability = Capability::Combat;
    const CASES: &'static [Self] = &Self::ALL;

    fn message(self) -> &'static str {
        match self {
            Self::NegativeDamage => "damage is negative",
            Self::NegativeHeal => "amount to heal is negative",
            Self::NoAttack => "unit has no attack",
            Self::RespawnAlive => "unit to respawn is alive",
            Self::RespawnDespawns => "unit to respawn despawns when it dies",
            Self::WindowPastKept => "window is longer than the mode remembers a strike",
        }
    }
}
