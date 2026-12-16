use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

use crate::zero_hour::error::TimeError;

/// Why the import drops a weapon (09-zero-hour.md, A weapon converts when it hits one target at
/// once; 09-zero-hour.md, The import converts shells, splash, scatter, pitch, turrets
/// and slow weapons; 09-zero-hour.md, Missiles the steer cannot hold stay dropped).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum WeaponDropCause {
    /// No file defines it.
    NoWeapon,
    /// It fires a `ProjectileObject` of neither a `DumbProjectileBehavior` nor a
    /// `MissileAIUpdate` of a `THRUST` locomotor, or one no file defines.
    NoFlight,
    /// Its missile's fuel lasts a frame at most, so it bursts where it leaves, as the toxin
    /// truck's contamination.
    Sprayer,
    /// Its projectile kills units garrisoned in what it strikes, a `GarrisonHitKillCount`, of a
    /// kind the import does not read or no tag says.
    GarrisonKill,
    /// Its projectile creates objects where it detonates, a `ProjectileDetonationOCL`, that no
    /// spawn makes: of a list no file defines, of a nugget past one object made on the ground or
    /// where the projectile stands, or of an object of no unit type or of an `EMPUpdate`, whose
    /// disable no spawn holds.
    DetonationObjects,
    /// It creates objects at its attacker as it fires, a `FireOCL`, as a death weapon's field.
    FireObjects,
    /// It aims at its `ScatterTarget`s with no projectile, which alone flies to a pattern's
    /// point.
    Scatter,
    /// Its `ScatterTarget`s number past 64, or go with no clip, whose reload renews them.
    Pattern,
    /// Its radius damages a set of relations no filter names.
    Affects,
    /// Its shell detonates on projectiles or missiles, which are no units of the engine's.
    Collides,
    /// It may hit neither the ground nor a vehicle in the air, `AntiGround = No` and no
    /// `AntiAirborneVehicle`.
    NoTarget,
    /// It kills its own unit as its unit stands within its radius about its target, `SUICIDE`
    /// of a radius of no projectile not dealt at its unit's place.
    Suicide,
    /// Its continuous fire's stages change a field other than its rate of fire, or coast for no
    /// time.
    ContinuousFire,
    /// Its bonus of `PLAYER_UPGRADE` changes a field other than its damage.
    UpgradeBonus,
    /// It keeps a `MinimumAttackRange` not within its `AttackRange`.
    MinRange,
    /// Its `DelayBetweenShots` is a range whose `Max` is below its `Min`.
    DelayRange,
    /// Its period is no frame, which the engine refuses: its `DelayBetweenShots`, or the
    /// `ClipReloadTime` of a clip of one shot.
    NoDelay,
    /// Its `DamageType` takes no life: a status, a subdual, or the kill of a pilot or a garrison.
    NoLife,
    /// Its `DamageType` is `HEALING`, which gives its target life.
    Healing,
    /// A number of it is below 0, not finite, or past what the engine holds, or its pitches
    /// reach no target.
    BadNumber,
    /// A name of its action or of a stage of it passes the bytes a declared name holds.
    LongName,
    /// Its weapon set's `AutoChooseSources` names no source for its slot, so it fires only at a
    /// target a lock gives it, as the Patriot battery's assist weapon at one another battery
    /// designates.
    Locked,
    /// It is a portable structure's, whose slots would pass the 256 a carrier's weapon slots
    /// number, as a carrier of 85 such upgrades or more gives.
    Slots,
    /// Its holder fires it by itself, a `PointDefenseLaserUpdate`, a `DemoTrapUpdate` or a
    /// `MinefieldBehavior`, and has no life, which a type of combat of more than pulses has.
    PulseHolder,
    /// Its holder fires it at its own place, and it has no radius, fires a projectile, or refills
    /// its clip at home, so as a pulse it strikes no unit.
    PulseStrike,
    /// Its holder fires it at what touches it, a `FireWeaponCollide`'s, under a status test other
    /// than `AFLAME` alone, or once ever, or the holder never burns, so no burning holds it.
    TouchStatus,
    /// Its holder fires it at what touches it, and is a box, whose touch no circle about its
    /// center says.
    TouchShape,
    /// Its holder fires it at what touches it, and it has no radius, fires a projectile, goes off
    /// at its holder's place, refills its clip at home, or takes an upgrade's bonus, so its shot
    /// is no detonation about the unit it touches.
    TouchStrike,
    /// Its holder fires it as it dies, and has no life to die of.
    DeathHolder,
    /// Its holder fires it at its own place as it dies, and it has no radius, fires a projectile,
    /// or refills its clip at home, so it strikes no unit.
    DeathStrike,
    /// Its holder fires it as it dies at a level, of `VeterancyLevels` without `REGULAR`, or under
    /// a status of its `RequiredStatus` or `ExemptStatus` that no tag of the engine says.
    DeathCondition,
    /// Its holder fires it as it dies once any one of several upgrades makes its module active,
    /// which a test of tags, all of which hold, does not say.
    DeathTriggers,
    /// Its holder, a projectile, which holds no upgrade, fires it as it dies under an upgrade's
    /// test: one an upgrade makes active fires never, and one an upgrade ends fires always, as
    /// Black Napalm's bomb is the plain napalm's.
    DeathUpgrade,
    /// A phase of its holder's slow death draws one of its weapons, where the import fires the
    /// first.
    DeathDraw,
    /// Its holder's slow death is one of several a death of one type draws from by their weights,
    /// so it fires only when drawn.
    DeathChoice,
    /// Its holder fires it at what a `PointDefenseLaserUpdate` tracks, and it fires a projectile,
    /// has a speed or refills its clip at home, so as a defense it strikes no unit at once.
    DefenseStrike,
    /// Its holder fires it at what a `PointDefenseLaserUpdate` tracks, whose target kinds hold none
    /// first, or one the import does not read or no tag says, or whose weapon hits no ground, so
    /// its scan takes only what is airborne, which no tag says.
    DefenseTargets,
    /// Its holder is a `DemoTrapUpdate`'s, which fires a `DetonationWeapon` as it detonates, lets
    /// a unit not its enemy in range keep an enemy from setting it off, or ignores kinds but
    /// projectiles and unattackables, which no object of the game does
    /// (09-zero-hour.md, A demo trap is a defense that spends its unit).
    DemoTrap,
    /// Its damage is `DISARM` and it reaches more than the mines and the demo traps, by its anti
    /// flags or its radius, where the original's disarm leaves any other victim whole, which no
    /// weapon of the game does (09-zero-hour.md, An anti-mine weapon reaches mines).
    Disarm,
    /// Its holder is a `MinefieldBehavior`'s, whose weapon fires a projectile or has a speed, so
    /// strikes no unit at once, which creates objects as a mine goes off, holds no mine, or whose
    /// `DetonatedBy` names relations no set of the engine's says
    /// (04-capabilities/combat.md, A mine is a unit its toucher sets off).
    Minefield,
}

/// A time the import writes none of is a number of no worth to the engine.
impl From<TimeError> for WeaponDropCause {
    fn from(_: TimeError) -> Self {
        Self::BadNumber
    }
}
