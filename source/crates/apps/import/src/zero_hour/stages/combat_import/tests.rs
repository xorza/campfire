use std::fmt::Write as _;
use std::num::NonZeroU32;

use campfire_actions::ActionKeys;
use campfire_actions::ActionRange;
use campfire_actions::RangeField;
use campfire_actions::Targeting;
use campfire_client_files::{ClientModel, ClipRounds, LookVariation, ModelScale};
use campfire_codec::Toml;
use campfire_combat::AssistData;
use campfire_combat::AttackData;
use campfire_combat::BonusData;
use campfire_combat::ClipData;
use campfire_combat::FallData;
use campfire_combat::OuterData;
use campfire_combat::PatternData;
use campfire_combat::PitchData;
use campfire_combat::PreAttackData;
use campfire_combat::PreAttackEach;
use campfire_combat::ResponseData;
use campfire_combat::ScatterData;
use campfire_combat::SplashData;
use campfire_combat::StageData;
use campfire_combat::StreakData;
use campfire_combat::UnitOffset;
use campfire_combat::WeaponValue;
use campfire_math::Distance;
use campfire_projectiles::{
    CruiseData, FreeFallData, ProjectileData, ProjectileFlightData, ProjectileHits, SteerData,
    SteerDataBuilder, SteerTurn, ThrustData,
};
use campfire_stats::UpgradeData;
use campfire_values::AnyOf;
use campfire_values::PackagePath;
use campfire_values::Ranked;
use campfire_values::Scalar;
use campfire_values::Speed;

use super::*;
use crate::zero_hour::format::ini::armor_ini::samples::ARMORS;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::locomotor_ini::samples;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::object_ini::{ObjectFiles, ObjectIni};
use crate::zero_hour::format::ini::radius_affects::RadiusAffects;
use crate::zero_hour::format::ini::weapon_ini::AntiProjectiles;
use crate::zero_hour::format::ini::weapon_ini::WeaponIni;
use crate::zero_hour::format::ini::weapon_ini::samples::WEAPONS;
use crate::zero_hour::looks::object_flight::samples::shell_projectile;
use crate::zero_hour::modifiers::imported_modifier::ImportedAura;
use crate::zero_hour::rules::poison_profile::PoisonProfile;
use crate::zero_hour::samples::{declared, every_rate};
use crate::zero_hour::stages::combat_import::imported_weapon::{
    GarrisonClear, ModifierHit, WeaponSpawnLife,
};
use crate::zero_hour::stages::combat_import::weapon_designation::WeaponDesignation;
use crate::zero_hour::stages::combat_import::weapon_poison::WeaponPoison;
use crate::zero_hour::types::carried_look::CarriedParts;
use crate::zero_hour::types::import_names::{ImportNames, PlannedType};
use crate::zero_hour::types::model_bones::ModelBones;

/// A rocket of a `MissileAIUpdate` and no locomotor that thrusts, which the import flies not.
const ROCKET: &str = "Object Rocket\n  Behavior = MissileAIUpdate ModuleTag_01\n  End\nEnd\n";

/// The missiles of the fixture: a guided one, 2 m wide, that flies 1,250 ms, leaves at 150 u/s
/// and flies 20 u straight; a point one, as a Scud's, that flies 5 s, leaves at 50 u/s, flies
/// 200 u straight and dives within 200 u of its point; a missile that ignites late, one of no fuel
/// limit, one that flies a frame, one that bursts as its fuel ends, one that kills 3 of a
/// garrison's infantry but heroes, one that kills of a kind no tag says, one that walks, one
/// that fires a blast as it dies from its creation, and one that fires two; and the fields they
/// leave, one of a `LifetimeUpdate`, one of a `DeletionUpdate`.
const MISSILES: &str = "Object PoisonField\n  Body = ActiveBody ModuleTag_01\n    \
    MaxHealth = 100\n    InitialHealth = 100\n  End\n  Behavior = LifetimeUpdate ModuleTag_02\n    \
    MinLifetime = 1000\n    MaxLifetime = 2000\n  End\nEnd\n\
    Object FireField\n  Body = ActiveBody ModuleTag_01\n    \
    MaxHealth = 100\n    InitialHealth = 100\n  End\n  Behavior = DeletionUpdate ModuleTag_02\n    \
    MinLifetime = 2500\n    MaxLifetime = 2500\n  End\nEnd\n\
    Object Missile\n  Behavior = MissileAIUpdate ModuleTag_01\n    \
    TryToFollowTarget = Yes\n    FuelLifetime = 1250\n    InitialVelocity = 150\n    \
    DistanceToTravelBeforeTurning = 20\n  End\n  Locomotor = SET_NORMAL MissileLocomotor\n  \
    Geometry = Sphere\n  GeometryMajorRadius = 1.0\nEnd\n\
    Object Scud\n  Behavior = MissileAIUpdate ModuleTag_01\n    TryToFollowTarget = No\n    \
    FuelLifetime = 5000\n    InitialVelocity = 50\n    DistanceToTravelBeforeTurning = 200\n    \
    DistanceToTargetBeforeDiving = 200\n  End\n  Locomotor = SET_NORMAL ScudLocomotor\nEnd\n\
    Object Ignited\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1000\n    \
    IgnitionDelay = 30\n  End\n  Locomotor = SET_NORMAL MissileLocomotor\nEnd\n\
    Object Endless\n  Behavior = MissileAIUpdate ModuleTag_01\n  End\n  \
    Locomotor = SET_NORMAL StillLocomotor\nEnd\n\
    Object Puff\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1\n  End\n  \
    Locomotor = SET_NORMAL MissileLocomotor\nEnd\n\
    Object Burster\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1000\n    \
    DetonateOnNoFuel = Yes\n  End\n  Locomotor = SET_NORMAL MissileLocomotor\nEnd\n\
    Object Flasher\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1000\n    \
    GarrisonHitKillRequiredKindOf = INFANTRY\n    GarrisonHitKillForbiddenKindOf = HERO\n    \
    GarrisonHitKillCount = 3\n  End\n  Locomotor = SET_NORMAL MissileLocomotor\nEnd\n\
    Object Blinder\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1000\n    \
    GarrisonHitKillRequiredKindOf = CRATE\n    GarrisonHitKillCount = 1\n  End\n  \
    Locomotor = SET_NORMAL MissileLocomotor\nEnd\n\
    Object Walker\n  Behavior = MissileAIUpdate ModuleTag_01\n    FuelLifetime = 1000\n  End\n  \
    Locomotor = SET_NORMAL Feet\nEnd\n\
    Object Storm\n  Behavior = MissileAIUpdate ModuleTag_01\n  End\n  \
    Locomotor = SET_NORMAL MissileLocomotor\n  Behavior = FireWeaponWhenDeadBehavior ModuleTag_02\n    \
    DeathWeapon = StormBlast\n    StartsActive = Yes\n    ConflictsWith = Upgrade_Beta\n  End\n  \
    Behavior = FireWeaponWhenDeadBehavior ModuleTag_03\n    DeathWeapon = Kin\n    \
    TriggeredBy = Upgrade_Beta\n  End\nEnd\n\
    Object Twin\n  Behavior = MissileAIUpdate ModuleTag_01\n  End\n  \
    Locomotor = SET_NORMAL MissileLocomotor\n  Behavior = FireWeaponWhenDeadBehavior ModuleTag_02\n    \
    DeathWeapon = StormBlast\n    StartsActive = Yes\n  End\n  \
    Behavior = FireWeaponWhenDeadBehavior ModuleTag_03\n    DeathWeapon = Kin\n    \
    StartsActive = Yes\n  End\nEnd\n";

/// The missiles' locomotors: one of 225 u/s, 675 u/s², 100 °/s and a thrust of 30°, one of the
/// same but of no turn and a thrust of 45°, one of 200 u/s, 675 u/s² and 540 °/s that names no
/// thrust's angle and holds 120 u over the ground, each thrusting, and feet.
const LOCOMOTORS: &str = "Locomotor MissileLocomotor\n  Speed = 225\n  Acceleration = 675\n  \
    TurnRate = 100\n  MaxThrustAngle = 30\n  Appearance = THRUST\nEnd\n\
    Locomotor StillLocomotor\n  Speed = 225\n  Acceleration = 675\n  MaxThrustAngle = 45\n  \
    Appearance = THRUST\nEnd\n\
    Locomotor ScudLocomotor\n  Speed = 200\n  Acceleration = 675\n  TurnRate = 540\n  \
    PreferredHeight = 120\n  Appearance = THRUST\nEnd\n\
    Locomotor Feet\n  Speed = 20\n  Appearance = TWO_LEGS\nEnd\n";

/// The weapons of the missiles: a Tank Hunter's of a radius of 5 and a minimum range of 5; a
/// Scud's of an outer ring of 100 dealing 50 and a minimum range of 200; a torch that sprays a
/// stream; a poisoner whose missile leaves a poison field; a buggy's that scatters 10 m; one of
/// each missile that drops; one whose minimum range is its range; clips of one shot, of no delay,
/// of a random delay, and of no reload; a radius of no projectile that spares its own type; a
/// missile that leaves a pair of fields, one whose list no file defines, a weapon that leaves a
/// field as it fires, one that names a detonation's list but fires no projectile, and a missile
/// whose blast kills itself and hurts its attacker; a Scud Storm's of a pattern and a range of
/// delays, a pattern of no clip, one of no projectile, and a range whose most is below its least;
/// a missile of no damage whose death weapon blasts and leaves a field, the blast, the same
/// missile of damage of its own, and a missile of no damage that fires two weapons as it dies.
const MISSILE_WEAPONS: &str = "Weapon TankHunter\n  PrimaryDamage = 40\n  \
    PrimaryDamageRadius = 5\n  AttackRange = 175\n  MinimumAttackRange = 5\n  \
    DelayBetweenShots = 1000\n  ProjectileObject = Missile\nEnd\n\
    Weapon ScudGun\n  PrimaryDamage = 300\n  PrimaryDamageRadius = 50\n  SecondaryDamage = 50\n  \
    SecondaryDamageRadius = 100\n  AttackRange = 350\n  MinimumAttackRange = 200\n  \
    DelayBetweenShots = 100\n  ProjectileObject = Scud\nEnd\n\
    Weapon BuggyRocket\n  PrimaryDamage = 20\n  ScatterRadius = 10\n  AttackRange = 300\n  \
    DelayBetweenShots = 100\n  ProjectileObject = Missile\nEnd\n\
    Weapon Torch\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileStreamName = FlameStream\nEnd\n\
    Weapon Poisoner\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Poison\nEnd\n\
    Weapon Burner\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Fire\nEnd\n\
    Weapon Waller\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Wall\nEnd\n\
    Weapon Flinger\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Fling\nEnd\n\
    Weapon Pulser\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Pulse\nEnd\n\
    Weapon Igniter\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Ignited\nEnd\n\
    Weapon Endless\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Endless\nEnd\n\
    Weapon Puffer\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Puff\nEnd\n\
    Weapon Burster\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Burster\nEnd\n\
    Weapon Flasher\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Flasher\nEnd\n\
    Weapon Blinder\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Blinder\nEnd\n\
    Weapon Walker\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Walker\nEnd\n\
    Weapon Close\n  PrimaryDamage = 10\n  AttackRange = 50\n  MinimumAttackRange = 50\n  \
    DelayBetweenShots = 100\nEnd\n\
    Weapon ScudStorm\n  PrimaryDamage = 10\n  AttackRange = 75\n  \
    DelayBetweenShots = Min:100 Max:1000\n  ClipSize = 3\n  ClipReloadTime = 1000\n  \
    ProjectileObject = Scud\n  ScatterTargetScalar = 120\n  ScatterTarget = X: 0.5 Y:-1\n  \
    ScatterTarget = X:-0.25 Y: 0\nEnd\n\
    Weapon Unclipped\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Scud\n  ScatterTarget = X: 1 Y: 0\nEnd\n\
    Weapon Spread\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ClipSize = 3\n  ClipReloadTime = 1000\n  ScatterTarget = X: 1 Y: 0\nEnd\n\
    Weapon Backwards\n  PrimaryDamage = 10\n  AttackRange = 75\n  \
    DelayBetweenShots = Min:400 Max:200\nEnd\n\
    Weapon OneShot\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 0\n  \
    ClipSize = 1\n  ClipReloadTime = 2000\nEnd\n\
    Weapon RandomShot\n  PrimaryDamage = 10\n  AttackRange = 75\n  \
    DelayBetweenShots = Min:200 Max:400\n  ClipSize = 1\n  ClipReloadTime = 1000\nEnd\n\
    Weapon NoReload\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ClipSize = 1\nEnd\n\
    Weapon Kin\n  PrimaryDamage = 10\n  PrimaryDamageRadius = 5\n  \
    RadiusDamageAffects = ALLIES ENEMIES NEUTRALS NOT_SIMILAR\n  AttackRange = 75\n  \
    DelayBetweenShots = 100\nEnd\n\
    Weapon Scatterer\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Pair\nEnd\n\
    Weapon Lost\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Missile\n  ProjectileDetonationOCL = OCL_Lost\nEnd\n\
    Weapon Firer\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    FireOCL = OCL_Poison\nEnd\n\
    Weapon Shell\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileDetonationOCL = OCL_Poison\nEnd\n\
    Weapon Nuker\n  PrimaryDamage = 10\n  PrimaryDamageRadius = 5\n  AttackRange = 75\n  \
    DelayBetweenShots = 100\n  ProjectileObject = Missile\n  \
    RadiusDamageAffects = SUICIDE SELF ENEMIES\nEnd\n\
    Weapon Storming\n  PrimaryDamage = 0\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Storm\nEnd\n\
    Weapon StormBlast\n  PrimaryDamage = 500\n  PrimaryDamageRadius = 50\n  \
    SecondaryDamage = 150\n  SecondaryDamageRadius = 200\n  DamageType = POISON\n  \
    AttackRange = 200\n  FireOCL = OCL_Poison\nEnd\n\
    Weapon Stinger\n  PrimaryDamage = 10\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Storm\nEnd\n\
    Weapon Twinned\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Twin\nEnd\n";

/// The creation lists of the missiles' detonations: a poison field on the ground, a fire field on
/// the ground, a fire field where its missile stands, of its velocity, one flung, a pulse that
/// disables, and a pair of fields.
const MISSILE_LISTS: &str = "ObjectCreationList OCL_Poison\n  CreateObject\n    \
    ObjectNames = PoisonField\n    Disposition = ON_GROUND_ALIGNED\n  End\nEnd\n\
    ObjectCreationList OCL_Fire\n  CreateObject\n    \
    ObjectNames = FireField\n    Disposition = ON_GROUND_ALIGNED\n  End\nEnd\n\
    ObjectCreationList OCL_Wall\n  CreateObject\n    \
    ObjectNames = FireField\n    Disposition = LIKE_EXISTING INHERIT_VELOCITY\n  End\nEnd\n\
    ObjectCreationList OCL_Fling\n  CreateObject\n    \
    ObjectNames = FireField\n    Disposition = SEND_IT_FLYING\n  End\nEnd\n\
    ObjectCreationList OCL_Pulse\n  CreateObject\n    \
    ObjectNames = Spheroid\n    Disposition = LIKE_EXISTING\n  End\nEnd\n\
    ObjectCreationList OCL_Pair\n  CreateObject\n    ObjectNames = PoisonField\n    Count = 2\n  \
    End\nEnd\n";

/// The weapon `name` of `ini` as a type holds it in every set, of no preference.
fn converted<'a>(
    ini: &'a WeaponIni,
    rules: &'a ZeroHourRules,
    name: &str,
) -> Result<ConvertedWeapon<'a>, WeaponDropCause> {
    let key = WeaponKey::new(name, own_form(), None);
    ConvertedWeapon::of(&key, ini.get(name).unwrap(), rules)
}

/// A weapon a type holds in every set, of no preference.
const fn own_form() -> WeaponForm<'static> {
    let always = SetTest {
        held: SetConditions::NONE,
        lacked: SetConditions::NONE,
    };
    WeaponForm::Own {
        test: always,
        lock: None,
        armed: None,
    }
}

#[test]
fn a_weapon_converts_with_its_shell_splash_scatter_pitch_and_speed_or_drops_by_its_first_cause() {
    let mut ini = WeaponIni::default();
    ini.read(WEAPONS.as_bytes()).unwrap();
    let rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, OBJECTS, ROCKET]))
    };
    let of = |name: &str| converted(&ini, &rules, name);
    let weapon = |name: &str| of(name).map(|converted| converted.weapon);
    // The rifle's 100 ms are ⌈100 × 0.03⌉ = 3 frames, written back as ⌊3 × 100 / 3⌋ = 100;
    // its reload's 700 ms are 21 frames, 700; of no aim delta, it aims within the least, 0.035
    // radians.
    let own = ConvertedWeapon::own;
    let decimal = |value: i64| Ranked::One(Number::Value(Scalar::Decimal(Num::int(value))));
    let range = |meters: i64| Ranked::One(RangeField::Range(ActionRange::meters(Num::int(meters))));
    let enemies = Targeting::Unit(vec![FilterData::parse("enemies:!air_target").unwrap()]);
    let rifle = ImportedWeapon {
        keys: ActionKeys {
            range: Some(range(100)),
            ..ActionKeys::new(enemies)
        },
        attack: AttackData {
            rate: WeaponValue::Own(own(100)),
            period_max: None,
            rate_bonus: Some(every_rate()),
            damage: WeaponValue::Own(decimal(5)),
            damage_bonus: Some(fixed_damage()),
            range_bonus: Some(garrison_range()),
            damage_kind: DamageType::SmallArms.kind(),
            death_kind: None,
            prefers: None,
            clip: Some(ClipData {
                shots: own(3),
                reload_ms: own(700),
                refill: ClipRefill::Time,
            }),
            splash: None,
            scatter: None,
            pattern: None,
            pitch_deg: None,
            speed: None,
            streak: None,
            pre_attack: None,
            aim_deg: Some(ConvertedWeapon::least_aim()),
            assist: None,
            suicide: None,
        },
        delivery: None,
        clear: None,
        mark: None,
        disarms: false,
        neutron: None,
        spawns: Vec::new(),
        detonates: None,
    };
    assert_eq!(weapon("RangerRifle"), Ok(rifle.clone()));
    assert!(of("RangerRifle").unwrap().fired.is_none());
    // The cannon fires its shell, which deals its damage within 5 m of where it ends to
    // every relation, its own unit spared, of no `SELF`; it scatters 10 m more at infantry,
    // reaches from 15° below to 15° above, and aims within 30°. Its 2,000 ms are 60 frames,
    // 2,000.
    let cannon = of("TankCannon").unwrap();
    assert_eq!(
        cannon.weapon,
        ImportedWeapon {
            keys: ActionKeys {
                range: Some(range(150)),
                ..rifle.keys
            },
            attack: AttackData {
                rate: WeaponValue::Own(own(2000)),
                period_max: None,
                rate_bonus: Some(every_rate()),
                damage: WeaponValue::Own(decimal(60)),
                damage_bonus: Some(fixed_damage()),
                range_bonus: Some(garrison_range()),
                damage_kind: DamageType::ArmorPiercing.kind(),
                death_kind: Some(DeathType::Exploded.kind()),
                prefers: None,
                clip: None,
                splash: SplashData::new(Num::int(5), RelationSet::All.into(), true),
                scatter: ScatterData::new(
                    Num::ZERO,
                    [(RulesNames::default().infantry, Num::int(10))].into()
                ),
                pattern: None,
                pitch_deg: PitchData::new(Num::int(-15), Num::int(15)),
                speed: None,
                streak: None,
                pre_attack: None,
                aim_deg: Some(Num::int(30)),
                assist: None,
                suicide: None,
            },
            delivery: None,
            clear: None,
            mark: None,
            disarms: false,
            neutron: None,
            spawns: Vec::new(),
            detonates: None,
        }
    );
    let shell = cannon.fired.unwrap();
    assert_eq!(shell.object.name, "TankShell");
    assert_eq!(shell.projectile, shell_projectile(400));
    // A projectile of no dumb behavior and no locomotor that thrusts, and one no file defines,
    // are dropped.
    assert_eq!(weapon("Launcher"), Err(WeaponDropCause::NoFlight));
    assert_eq!(weapon("Phantom"), Err(WeaponDropCause::NoFlight));
    // A radius of no projectile splashes about its target, every relation by default; a second
    // radius alone is an outer ring past a splash of 0 m. A scatter of no projectile but a
    // laser's changes nothing, as its hit lands at its victim wherever it falls. A shell's radius that spares its own kind spares only
    // shells, which take no damage, so it splashes the enemies its mask names; a shell detonates
    // on the shrubbery its mask names, every unit of the tag.
    assert_eq!(
        weapon("Flamer").map(|flamer| flamer.attack.splash),
        Ok(SplashData::new(Num::int(5), RelationSet::All.into(), true))
    );
    let ring = OuterData::new(Num::int(4), decimal(5));
    let shotgun = SplashData::new(Num::ZERO, RelationSet::All.into(), true).unwrap();
    assert_eq!(
        weapon("Shotgun").map(|shotgun| shotgun.attack.splash),
        Ok(shotgun.clone().with_outer(ring.clone()))
    );
    // A blast's ring falls to 0 a hundredth past it, 4 + 0.01 in `f32`, 4.010000228…, the bits
    // 67,276,640 · 2⁻²⁴ (04-capabilities/combat.md, A ring may fall off).
    let blasting = IniWeapon {
        falls_off: true,
        ..ini.get("Shotgun").unwrap().clone()
    };
    let key = WeaponKey::new("Shotgun", own_form(), None);
    let fallen = ring.falling(Num::from_bits(67_276_640));
    assert_eq!(
        ConvertedWeapon::of(&key, &blasting, &rules).map(|shotgun| shotgun.weapon.attack.splash),
        Ok(shotgun.with_outer(fallen))
    );
    assert_eq!(
        weapon("Gatling").map(|gatling| gatling.attack.scatter),
        Ok(None)
    );
    assert_eq!(
        weapon("Lobber").map(|lobber| lobber.attack.splash),
        Ok(SplashData::new(
            Num::int(10),
            RelationSet::Hostiles.into(),
            true
        ))
    );
    let popper = of("Popper").unwrap().fired.unwrap().projectile;
    let structures_and_shrubs = ["enemies:structure", "all:shrubbery"]
        .map(|text| FilterData::parse(text).unwrap())
        .to_vec();
    let structures_and_shrubs = AnyOf::new(structures_and_shrubs).unwrap();
    assert_eq!(popper.hits(), &ProjectileHits::Units(structures_and_shrubs));
    // The knife's 833 ms are 25 frames, ⌈833 × 0.03⌉, so 833 ms again, once for each target as
    // its `PER_ATTACK` says.
    assert_eq!(
        weapon("Knife").map(|knife| knife.attack.pre_attack),
        Ok(Some(PreAttackData {
            ms: ConvertedWeapon::own(833),
            each: PreAttackEach::Target,
        }))
    );
    // The mortar keeps its minimum range of 50 within its 300.
    assert_eq!(
        weapon("Mortar").map(|mortar| mortar.keys.min_range),
        Ok(Some(decimal(50)))
    );
    // The pistol's shots wait from 200 ms, 6 frames, to 400, 12, each drawn.
    assert_eq!(
        weapon("Pistol").map(|pistol| (pistol.attack.rate, pistol.attack.period_max)),
        Ok((WeaponValue::Own(own(200)), Some(own(400))))
    );
    assert_eq!(weapon("Marker"), Err(WeaponDropCause::NoDelay));
    // A speed below the default lands the damage after the shot, at 2,400 m a second, but a
    // laser's lands at once, and scatters 4 m at infantry (04-capabilities/combat.md, An attack
    // may scatter).
    let bolt = weapon("Bolt").unwrap();
    assert_eq!(bolt.attack.speed.map(Speed::get), Some(Num::int(2400)));
    let infantry = RulesNames::default().infantry;
    assert_eq!(
        weapon("Beam").map(|beam| (beam.attack.damage, beam.attack.speed, beam.attack.scatter)),
        Ok((
            WeaponValue::Own(decimal(30)),
            None,
            ScatterData::new(Num::ZERO, [(infantry, Num::int(4))].into())
        ))
    );
    // A weapon's anti flags give its targets: the rifle's ground alone, the enemies no air
    // target; the Stinger's air alone, the air targets; the interceptor's projectiles but
    // missiles; a dud's nothing, which drops.
    let targets = |name| weapon(name).map(|weapon| weapon.keys.targeting);
    let names = RulesNames::default();
    assert_eq!(
        targets("RangerRifle"),
        Ok(Targeting::Unit(vec![names.enemies_on_ground.clone()]))
    );
    assert_eq!(
        targets("Stinger"),
        Ok(Targeting::Unit(vec![names.enemies_in_air.clone()]))
    );
    let filter = |text| FilterData::parse(text).unwrap();
    assert_eq!(
        targets("Interceptor"),
        Ok(Targeting::Unit(vec![filter(
            "enemies:projectile:!small_missile:!ballistic_missile"
        )]))
    );
    assert_eq!(weapon("Dud"), Err(WeaponDropCause::NoTarget));
    // Each set of the projectiles a weapon is anti- names `projectile` and the missiles' kinds it
    // takes, or spares those it does not, in as few filters as they say: small and ballistic
    // missiles alone take a filter each, as no tag says a projectile of neither.
    let projectiles = |small_missile, ballistic_missile, other| {
        let anti = AntiProjectiles {
            small_missile,
            ballistic_missile,
            other,
        };
        ConvertedWeapon::projectiles(anti, &names)
    };
    let small = "enemies:projectile:small_missile";
    let ballistic = "enemies:projectile:ballistic_missile";
    for (anti, written) in [
        ((false, false, false), vec![]),
        ((true, true, true), vec!["enemies:projectile"]),
        ((true, false, false), vec![small]),
        ((false, true, false), vec![ballistic]),
        (
            (false, false, true),
            vec!["enemies:projectile:!small_missile:!ballistic_missile"],
        ),
        (
            (true, false, true),
            vec!["enemies:projectile:!ballistic_missile"],
        ),
        (
            (false, true, true),
            vec!["enemies:projectile:!small_missile"],
        ),
        ((true, true, false), vec![small, ballistic]),
    ] {
        let (small_missile, ballistic_missile, other) = anti;
        let filters: Vec<FilterData> = written.into_iter().map(filter).collect();
        assert_eq!(
            projectiles(small_missile, ballistic_missile, other),
            filters,
            "{anti:?}"
        );
    }
    // A clip that returns to base refills at home; the rifle's refills by its time.
    let refill = |name| weapon(name).map(|weapon| weapon.attack.clip.map(|clip| clip.refill));
    assert_eq!(refill("JetMissile"), Ok(Some(ClipRefill::Home)));
    assert_eq!(refill("RangerRifle"), Ok(Some(ClipRefill::Time)));
    // A suicide of no projectile deals its attacker `HUGE_DAMAGE_AMOUNT`, 999,999, and fires
    // once, so its period is a frame, 33 ms, not its delay of 1,000; a radius dealt at its
    // attacker's place goes off about it.
    let blast = weapon("Blast").unwrap().attack;
    assert_eq!(blast.suicide, Some(Num::int(999_999)));
    assert_eq!(blast.rate, WeaponValue::Own(ConvertedWeapon::own(33)));
    assert_eq!(blast.splash, None);
    // The terrorist's radius affects only itself, which its suicide stands for, so it has no
    // splash; the car bomb's spares its attacker, whose suicide stands for its damage there, and
    // its attacker's kin; a suicide about its target drops, as it reaches its attacker only as
    // it stands within it.
    let terrorist = weapon("Terrorist").unwrap().attack;
    assert_eq!(terrorist.suicide, Some(Num::int(999_999)));
    assert_eq!(terrorist.splash, None);
    let car_bomb = weapon("CarBomb").unwrap().attack;
    assert_eq!(car_bomb.suicide, Some(Num::int(999_999)));
    assert_eq!(
        Toml::write(&car_bomb.splash.unwrap()),
        "radius = \"20\"\naffects = \"all\"\nspares_source = true\nat_source = true\n\
         spares_kin = true\n"
    );
    assert_eq!(weapon("Shelled"), Err(WeaponDropCause::Suicide));
    assert_eq!(weapon("RangerRifle").unwrap().attack.suicide, None);
    let splash = |name| Toml::write(&weapon(name).unwrap().attack.splash.unwrap());
    assert_eq!(
        splash("Pulse"),
        "radius = \"10\"\naffects = \"all\"\nspares_source = true\nat_source = true\n"
    );
    // The minigun's 250 ms are ⌈7.5⌉ = 8 frames, 266 ms; past 1 and 5 shots in a row, its
    // stages add 2 − 1 = 1 and 3 − 1 = 2 to its rate of fire, each a modifier named for it that
    // gives its stage's tag, and its coast is 2,000 ms; its fall, a modifier that gives the fall's
    // tag alone, holds 30 frames, 1,000 ms, past the coast. The spinner's fast stage changes its
    // damage, which the engine does not hold.
    let minigun = of("Minigun").unwrap();
    let stage = |shots, name: &str| StageData {
        shots,
        modifier: DeclaredName::new(name).unwrap(),
    };
    assert_eq!(minigun.weapon.attack.rate, WeaponValue::Own(own(266)));
    assert_eq!(
        minigun.weapon.attack.rate_bonus,
        BonusData::of([
            RulesNames::default().veterancy_rate,
            RulesNames::default().propaganda_rate,
            RulesNames::default().horde_rate,
            RulesNames::default().designated_rate,
            RulesNames::default().rate_of_fire
        ])
    );
    assert_eq!(
        minigun.weapon.attack.streak,
        Some(StreakData {
            coast_ms: 2000,
            stages: vec![
                stage(1, "weapon_minigun_mean"),
                stage(5, "weapon_minigun_fast")
            ],
            fall: Some(FallData {
                modifier: DeclaredName::new("weapon_minigun_slow").unwrap(),
                ms: 1000,
            }),
        })
    );
    let names = RulesNames::default();
    let added = |value: i64, tag: &DeclaredName| {
        let rate = Number::Value(Scalar::Decimal(Num::int(value)));
        ImportedModifier {
            tags: vec![tag.clone()],
            ..ImportedModifier::adding([(names.rate_of_fire.clone(), rate)])
        }
    };
    let named = declared;
    let fall = ImportedModifier::tagged(&names.continuous_fire_slow);
    assert_eq!(
        minigun.modifiers,
        [
            (
                named("weapon_minigun_mean"),
                added(1, &names.continuous_fire[0])
            ),
            (
                named("weapon_minigun_fast"),
                added(2, &names.continuous_fire[1])
            ),
            (named("weapon_minigun_slow"), fall),
        ]
    );
    assert_eq!(weapon("Spinner"), Err(WeaponDropCause::ContinuousFire));
    assert_eq!(weapon("Disabler"), Err(WeaponDropCause::NoLife));
    assert_eq!(weapon("Mender"), Err(WeaponDropCause::Healing));
    // The designator, of `STATUS` of `FAERIE_FIRE`, deals none of `status` and marks what it hits
    // for its damage, 200 ms, by `designated_200`, of the tag `designated`; a status of another
    // kind takes no life and marks nothing.
    let designator = of("Designator").unwrap();
    let zero = Ranked::One(Number::Value(Scalar::Decimal(Num::ZERO)));
    assert_eq!(designator.weapon.attack.damage, WeaponValue::Own(zero));
    assert_eq!(designator.weapon.attack.damage_kind, declared("status"));
    assert_eq!(designator.designation, Some(WeaponDesignation::of(200)));
    assert_eq!(designator.poison, None);
    assert_eq!(
        designator.weapon.mark,
        Some(ModifierHit {
            victims: TagFilterData::default(),
            modifier: declared("designated_200"),
        })
    );
    assert_eq!(
        WeaponDesignation::of(200).modifier(&RulesNames::default()),
        ImportedModifier {
            duration_ms: Some(Number::from(200)),
            tags: vec![declared("designated")],
            ..ImportedModifier::default()
        }
    );
    assert_eq!(weapon("Stunner"), Err(WeaponDropCause::NoLife));
}

/// A weapon that designates gives the mode its mark's modifier, and, of a `TARGET_FAERIE_FIRE` of
/// 150 %, the modifier that adds 0.5 to the rate of fire of whoever fires at a designated unit,
/// and the target modifier that gives it; a bonus of 100 % gives neither
/// (09-zero-hour.md, A designator marks its target).
#[test]
fn a_designator_marks_its_target_and_a_shot_at_a_marked_one_gains_the_games_bonus() {
    let combat = |rate: f32| {
        let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[SIGHTED]));
        rules.game_data.faerie_fire_rate = rate;
        let weapons = "Weapon Rifle\n  PrimaryDamage = 200\n  AttackRange = 100\n  \
            DamageType = STATUS\n  DamageStatusType = FAERIE_FIRE\n  DelayBetweenShots = 200\nEnd\n";
        rules.weapons.read(weapons.as_bytes()).unwrap();
        let mut names = ImportNames::default();
        let object = rules.objects.named("Lobber").unwrap();
        names.unit_type(object, &rules).unwrap();
        let mut names = names.into_production().into_projectiles();
        let mut stores = Stores::default();
        let import = CombatImport::of(
            &rules,
            &mut names,
            &mut stores,
            &StrikeDetonations::default(),
        )
        .unwrap();
        (import, stores.modifiers)
    };
    let (import, modifiers) = combat(1.5);
    let mark = ImportedModifier {
        duration_ms: Some(Number::from(200)),
        ..ImportedModifier::tagged(&declared("designated"))
    };
    assert_eq!(*modifiers.of("designated_200"), mark);
    let names = RulesNames::default();
    let half = Number::Value(Scalar::Decimal(Num::ONE / 2));
    assert_eq!(
        *modifiers.of("target_designated"),
        ImportedModifier::adding([(names.designated_rate, half)])
    );
    assert_eq!(
        import.target_modifiers,
        [TargetModifierData {
            when: TagFilterData::new([FilterTag {
                name: declared("designated"),
                negated: false,
            }]),
            modifier: declared("target_designated"),
        }]
    );
    let (import, modifiers) = combat(1.0);
    let held: Vec<&str> = modifiers.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(held, ["designated_200"]);
    assert_eq!(import.target_modifiers, []);
}

#[test]
fn a_missile_converts_to_a_steered_projectile_with_its_rings_and_minimum_or_drops_by_its_cause() {
    let mut ini = WeaponIni::default();
    ini.read(MISSILE_WEAPONS.as_bytes()).unwrap();
    let smoke = "Object Smoke\n  Behavior = LifetimeUpdate ModuleTag_01\n    MinLifetime = 500\n    \
                 MaxLifetime = 500\n  End\nEnd\n\
                 Object Spheroid\n  Behavior = EMPUpdate ModuleTag_01\n    Lifetime = 500\n  \
                 End\nEnd\n";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MISSILES, smoke]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.creation_lists.read(MISSILE_LISTS.as_bytes()).unwrap();
    ini.take_death_weapons(&rules.objects);
    let of = |name: &str| converted(&ini, &rules, name);
    let int = |value: i64| Num::int(value);
    let decimal = |value: i64| Ranked::One(Number::Value(Scalar::Decimal(Num::int(value))));
    // A missile of no damage detonates the one weapon its object fires as it dies from its
    // creation, its `ConflictsWith` aside and its weapon an upgrade turns on unread: 500 of
    // poison within 50 m, 150 out to 200 m, of every relation but its source, and its field
    // where it ends; one of damage of its own, or whose object fires two, keeps its own.
    let storm = of("Storming").unwrap().weapon;
    let blast = SplashData::new(int(50), RelationSet::All.into(), true)
        .unwrap()
        .with_outer(OuterData::new(int(200), decimal(150)));
    let poisonous = WeaponSpawn {
        unit_type: DeclaredName::new("poisonfield").unwrap(),
        team: DeclaredName::new("neutral").unwrap(),
        life: Some(WeaponSpawnLife {
            ms: [1000, 2000],
            dies: true,
        }),
    };
    let field = poisonous.clone();
    assert_eq!(
        (&storm.attack.damage, &storm.attack.splash, &storm.spawns),
        (&WeaponValue::Own(decimal(500)), &blast, &vec![field])
    );
    let taken = |name: &str| {
        let weapon = ini.get(name).unwrap();
        (weapon.damage, weapon.secondary_radius, weapon.damage_type)
    };
    assert_eq!(taken("Storming"), (500.0, 200.0, DamageType::Poison));
    assert_eq!(taken("Stinger"), (10.0, 0.0, DamageType::Explosion));
    assert_eq!(taken("Twinned"), (0.0, 0.0, DamageType::Explosion));
    // The poisoner's missile leaves a field where it ends, on the neutral team, living from
    // 1,000 ms, 30 frames, to 2,000 ms, 60 frames, its `LifetimeUpdate`'s, which kills it, so it
    // dies (04-capabilities/combat.md, A weapon's end may run a list); a list of no projectile
    // runs never, so leaves nothing.
    assert_eq!(of("Poisoner").unwrap().weapon.spawns, [poisonous]);
    assert_eq!(of("Shell").unwrap().weapon.spawns, []);
    // A field of no `LifetimeUpdate` lives its `DeletionUpdate`'s 2,500 ms, 75 frames, and then
    // leaves with no death; a beam pulse's weapon of no projectile leaves its remnant where it
    // strikes, and one whose remnant no file defines drops (09-zero-hour.md, The Particle
    // Cannon's beam is a unit its building drives). A smoke of no body, whose life its
    // `LifetimeUpdate` ends, leaves with no death too, as a unit of no life keeps living through a
    // death of its time.
    let fire = WeaponSpawn {
        unit_type: DeclaredName::new("firefield").unwrap(),
        team: DeclaredName::new("neutral").unwrap(),
        life: Some(WeaponSpawnLife {
            ms: [2500, 2500],
            dies: false,
        }),
    };
    assert_eq!(
        of("Burner").unwrap().weapon.spawns,
        std::slice::from_ref(&fire)
    );
    // A field made where its missile stands, of the missile's velocity, is made alike, as the
    // fire wall's segment; one flung drops, and so does one of an `EMPUpdate`, whose disable no
    // spawn holds, as the Superweapon general's Patriot pulse (09-zero-hour.md, A fire at a point
    // is an attack its button orders).
    assert_eq!(
        of("Waller").unwrap().weapon.spawns,
        std::slice::from_ref(&fire)
    );
    for dropped in ["Flinger", "Pulser"] {
        let cause = of(dropped).map(|_| ());
        assert_eq!(cause, Err(WeaponDropCause::DetonationObjects), "{dropped}");
    }
    let pulse = |remnant: &str| IniWeapon {
        remnant: Some(remnant.to_owned()),
        ..IniWeapon::default()
    };
    assert_eq!(
        WeaponEnd::spawns(&pulse("FireField"), &rules),
        Ok(vec![fire])
    );
    assert_eq!(
        WeaponEnd::spawns(&pulse("Lost"), &rules),
        Err(WeaponDropCause::DetonationObjects)
    );
    let smoke = WeaponSpawn {
        unit_type: DeclaredName::new("smoke").unwrap(),
        team: DeclaredName::new("neutral").unwrap(),
        life: Some(WeaponSpawnLife {
            ms: [500, 500],
            dies: false,
        }),
    };
    assert_eq!(WeaponEnd::spawns(&pulse("Smoke"), &rules), Ok(vec![smoke]));
    // A missile's `SUICIDE` kills the missile, which detonates as it does, so it converts, and its
    // `SELF` reaches its attacker, the producer of its missile, which its blast spares unless it
    // names `SELF` (`dealDamageInternal`).
    let nuker = SplashData::new(int(5), RelationSet::Hostiles.into(), false);
    assert_eq!(of("Nuker").unwrap().weapon.attack.splash, nuker);
    // The Tank Hunter's missile: its locomotor's 225 u/s, 675 u/s² and thrust of 30°, its turn
    // rate of 100 °/s read by no thrust, against the game's gravity of 1 u a frame squared,
    // 900 u/s², its own launch of 150 u/s and
    // straight run of 20 u, the default lock of 75 u, half that at a point, its 1,250 ms of fuel,
    // ⌈37.5⌉ = 38 frames, 1,266 ms, after which it falls by that gravity, tracking its target,
    // 2 m wide, striking structures on its way; a splash of 5 m and a minimum range of 5 m.
    let hunter = of("TankHunter").unwrap();
    let steer = SteerData::builder(SteerTurn::Thrust(ThrustData::new(
        int(30),
        int(900),
        int(10),
    )))
    .fuel_ms(1266)
    .launch_speed(int(150))
    .acceleration(int(675))
    .straight(int(20))
    .lock(int(75))
    .point_lock(int(75) / 2)
    .fall_gravity(int(900))
    .build()
    .unwrap();
    let structures = AnyOf::from(FilterData::parse("enemies:structure").unwrap());
    let missile = {
        let hits = ProjectileHits::Units(structures.clone());
        ProjectileData::new(int(225), int(2), hits, ProjectileFlightData::Steered(steer)).unwrap()
    };
    let fired = hunter.fired.unwrap();
    assert_eq!(
        (fired.object.name.as_str(), &fired.projectile),
        ("Missile", &missile)
    );
    assert_eq!(hunter.weapon.keys.min_range, Some(decimal(5)));
    assert_eq!(
        hunter.weapon.attack.splash,
        SplashData::new(int(5), RelationSet::All.into(), true)
    );
    // The Scud's: at its point, which it locks on within half its 75 u, cruising 120 u up until
    // within 200 u, thrusting along its heading by a locomotor that names no thrust's angle,
    // 5,000 ms of fuel, 150 frames, 5,000, 2 m wide by the default geometry's radius of 1; its
    // splash of 50 m deals 50 out to 100 m; its minimum range of 200 lies within its 350.
    let scud = of("ScudGun").unwrap();
    let steer = SteerData::builder(SteerTurn::Thrust(ThrustData::new(
        int(0),
        int(900),
        int(10),
    )))
    .fuel_ms(5000)
    .launch_speed(int(50))
    .acceleration(int(675))
    .straight(int(200))
    .lock(int(75))
    .point_lock(int(75) / 2)
    .cruise(CruiseData::new(int(120), int(200)))
    .tracks(false)
    .fall_gravity(int(900))
    .build()
    .unwrap();
    let point = {
        let hits = ProjectileHits::Units(structures);
        ProjectileData::new(int(200), int(2), hits, ProjectileFlightData::Steered(steer)).unwrap()
    };
    assert_eq!(scud.fired.unwrap().projectile, point);
    let ring = OuterData::new(int(100), decimal(50));
    let splash = SplashData::new(int(50), RelationSet::All.into(), true)
        .unwrap()
        .with_outer(ring);
    assert_eq!(scud.weapon.attack.splash, splash);
    assert_eq!(scud.weapon.keys.min_range, Some(decimal(200)));
    // The buggy's missile scatters 10 m, and flies to its scattered point.
    let buggy = of("BuggyRocket").unwrap();
    let scatter = ScatterData::new(int(10), [].into());
    assert_eq!(buggy.weapon.attack.scatter, scatter);
    // A missile that ignites late coasts its 30 ms, ⌈0.9⌉ = 1 frame, 33 ms: its locomotor's, the
    // default launch of 0 u/s and lock, and its 1,000 ms of fuel, 30 frames, 1,000 ms, after
    // which it falls, striking structures on its way.
    let steer = SteerData::builder(SteerTurn::Thrust(ThrustData::new(
        int(30),
        int(900),
        int(10),
    )))
    .fuel_ms(1000)
    .launch_speed(int(0))
    .acceleration(int(675))
    .lock(int(75))
    .point_lock(int(75) / 2);
    let structures = AnyOf::from(FilterData::parse("enemies:structure").unwrap());
    let steered = |steer: SteerDataBuilder| {
        let hits = ProjectileHits::Units(structures.clone());
        let flight = ProjectileFlightData::Steered(steer.build().unwrap());
        ProjectileData::new(int(225), int(2), hits, flight).unwrap()
    };
    let ignited = steered(steer.ignition_ms(33).fall_gravity(int(900)));
    assert_eq!(of("Igniter").unwrap().fired.unwrap().projectile, ignited);
    // One that bursts as its fuel ends ignites at once and ends where it stands as its fuel
    // runs out, falling not; neither it nor a stream's missile kills a garrison's riders.
    let burster = of("Burster").unwrap();
    assert_eq!(burster.fired.unwrap().projectile, steered(steer));
    // One of no `FuelLifetime`, 0, flies on with no fuel and so no fall, as `MissileAIUpdate`
    // takes 0 as none; its locomotor's thrust of 45° holds with no turn rate, as `doAttackState`
    // sets its own.
    let endless = SteerData::builder(SteerTurn::Thrust(ThrustData::new(
        int(45),
        int(900),
        int(10),
    )))
    .launch_speed(int(0))
    .acceleration(int(675))
    .lock(int(75))
    .point_lock(int(75) / 2);
    assert_eq!(
        of("Endless").unwrap().fired.unwrap().projectile,
        steered(endless)
    );
    assert_eq!(burster.weapon.clear, None);
    assert_eq!(of("Torch").unwrap().weapon.clear, None);
    // A missile that kills a garrison's riders clears 3 of its infantry but heroes, of a garrison
    // its tag `clearable` says.
    let tags = |terms: &[(&str, bool)]| {
        TagFilterData::new(terms.iter().map(|&(name, negated)| FilterTag {
            name: DeclaredName::new(name).unwrap(),
            negated,
        }))
    };
    let clear = GarrisonClear {
        garrison: tags(&[("clearable", false)]),
        count: NonZeroU32::new(3).unwrap(),
        riders: tags(&[("infantry", false), ("hero", true)]),
    };
    assert_eq!(of("Flasher").unwrap().weapon.clear, Some(clear));
    // A radius of no projectile that spares the attacker's similar allies spares its kin.
    let kin = Toml::write(&of("Kin").unwrap().weapon.attack.splash.unwrap());
    assert_eq!(
        kin,
        "radius = \"5\"\naffects = \"all\"\nspares_source = true\nspares_kin = true\n"
    );
    // Each other drops by its own cause.
    let dropped = |name: &str| of(name).map(|converted| converted.weapon).err();
    for (name, cause) in [
        ("Scatterer", WeaponDropCause::DetonationObjects),
        ("Lost", WeaponDropCause::DetonationObjects),
        ("Firer", WeaponDropCause::FireObjects),
        ("Puffer", WeaponDropCause::Sprayer),
        ("Blinder", WeaponDropCause::GarrisonKill),
        ("Walker", WeaponDropCause::NoFlight),
        ("Close", WeaponDropCause::MinRange),
        ("NoReload", WeaponDropCause::NoDelay),
        ("Unclipped", WeaponDropCause::Pattern),
        ("Spread", WeaponDropCause::Scatter),
        ("Backwards", WeaponDropCause::DelayRange),
    ] {
        assert_eq!(dropped(name), Some(cause), "{name}");
    }
    // A clip of one shot stays a clip, of its reload, 2,000 ms, 60 frames, and 1,000 ms, 30, its
    // period the reload, as no shot of it waits for its delay, of 0 ms or drawn from a range.
    let own = ConvertedWeapon::own;
    for (name, reload) in [("OneShot", 2000), ("RandomShot", 1000)] {
        let attack = of(name).unwrap().weapon.attack;
        let clip = ClipData {
            shots: own(1),
            reload_ms: own(reload),
            refill: ClipRefill::Time,
        };
        let expected = (WeaponValue::Own(own(reload)), Some(clip));
        assert_eq!((attack.rate, attack.clip), expected, "{name}");
    }
    // The Scud Storm's shots wait from 100 ms, 3 frames, to 1,000 ms, 30, and aim at its points
    // times 120: the original's (0.5, −1) and (−0.25, 0), north its `−z`.
    let storm = of("ScudStorm").unwrap().weapon.attack;
    let pattern = PatternData::new(
        vec![[Num::HALF, Num::ONE], [-(Num::HALF * Num::HALF), Num::ZERO]],
        int(120),
    );
    assert_eq!(
        (storm.rate, storm.period_max, storm.pattern),
        (WeaponValue::Own(own(100)), Some(own(1000)), pattern)
    );
}

/// Objects a poison hurts: two whose poison hurts each 100 ms for 3,000 ms, as most of the game's,
/// and one of each 200 ms for 1,000 ms.
const POISONED: &str = "Object Rebel\n  Behavior = PoisonedBehavior ModuleTag_01\n    \
    PoisonDamageInterval = 100\n    PoisonDuration = 3000\n  End\nEnd\n\
    Object Worker\n  Behavior = PoisonedBehavior ModuleTag_01\n    \
    PoisonDamageInterval = 100\n    PoisonDuration = 3000\n  End\nEnd\n\
    Object Hacker\n  Behavior = PoisonedBehavior ModuleTag_01\n    \
    PoisonDamageInterval = 200\n    PoisonDuration = 1000\n  End\nEnd\n";

/// Weapons of `POISON`: a toxin gun of 12.5, a missile of 10 that also clears a garrison, a
/// sprayer of none; and a rifle of 5 of another kind.
const POISON_WEAPONS: &str = "Weapon ToxinGun\n  PrimaryDamage = 12.5\n  DamageType = POISON\n  \
    DeathType = POISONED\n  AttackRange = 75\n  DelayBetweenShots = 100\nEnd\n\
    Weapon ToxinFlasher\n  PrimaryDamage = 10\n  DamageType = POISON\n  \
    DeathType = POISONED_BETA\n  AttackRange = 75\n  DelayBetweenShots = 100\n  \
    ProjectileObject = Flasher\nEnd\n\
    Weapon Dry\n  PrimaryDamage = 0\n  DamageType = POISON\n  AttackRange = 75\n  \
    DelayBetweenShots = 100\nEnd\n\
    Weapon Rifle\n  PrimaryDamage = 5\n  DamageType = SMALL_ARMS\n  AttackRange = 75\n  \
    DelayBetweenShots = 100\nEnd\n";

#[test]
fn a_poison_weapons_hit_poisons_a_poisonable_unit_whose_modifier_casts_its_amount_each_interval() {
    let mut ini = WeaponIni::default();
    ini.read(POISON_WEAPONS.as_bytes()).unwrap();
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MISSILES, POISONED]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    // Two of the three poisoned objects hurt each 100 ms, ⌈3⌉ frames, for 3,000 ms, 90 frames:
    // the profile, written back as 100 and 3,000.
    let profile = rules.poison.unwrap();
    assert_eq!(
        profile,
        PoisonProfile {
            interval_ms: 100,
            duration_ms: 3000,
        }
    );
    let poison = |kind, amount, death| WeaponPoison::of(kind, amount, death, profile);
    let twelve = poison(
        DamageType::Poison,
        "12.5".parse().unwrap(),
        DeathType::Poisoned,
    )
    .unwrap();
    assert_eq!(
        twelve.modifier(),
        ImportedModifier {
            duration_ms: Some(Number::from(3000)),
            interval_ms: Some(Number::from(100)),
            interval_action: Some(declared("poison_12_5")),
            ..ImportedModifier::default()
        }
    );
    assert_eq!(twelve.modifier_id(), declared("poisoned_12_5"));
    // Its action deals its amount of `POISON` at the unit it reaches, which its armor takes as
    // it took the hit, and kills by `POISONED`.
    assert_eq!(
        Toml::write(&twelve.action()),
        "kind = \"interval\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.damage]\n\
         amount = \"12.5\"\ndeath = \"poisoned\"\nkind = \"poison\"\n"
    );
    // A poison of the hit of another death type kills by it, its names apart.
    let beta = poison(
        DamageType::Poison,
        "12.5".parse().unwrap(),
        DeathType::PoisonedBeta,
    );
    let beta = beta.unwrap();
    assert_eq!(
        [beta.modifier_id(), beta.action_id()],
        [
            declared("poisoned_12_5_poisoned_beta"),
            declared("poison_12_5_poisoned_beta")
        ]
    );
    assert_eq!(
        Toml::write(&beta.action()),
        "kind = \"interval\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n[on_resolve.damage]\n\
         amount = \"12.5\"\ndeath = \"poisoned_beta\"\nkind = \"poison\"\n"
    );
    // A poison of no damage, or a damage of another kind, poisons nothing.
    assert_eq!(
        poison(DamageType::Poison, Num::ZERO, DeathType::Poisoned),
        None
    );
    assert_eq!(
        poison(DamageType::SmallArms, Num::int(5), DeathType::Poisoned),
        None
    );
    let of = |name: &str| converted(&ini, &rules, name).unwrap();
    let tags = |name: &str| {
        TagFilterData::new([FilterTag {
            name: declared(name),
            negated: false,
        }])
    };
    let hit = |amount: &str| ModifierHit {
        victims: tags("poisonable"),
        modifier: declared(&format!("poisoned_{amount}")),
    };
    let gun = of("ToxinGun");
    assert_eq!(gun.poison, Some(twelve));
    assert_eq!(gun.weapon.mark, Some(hit("12_5")));
    // Each of a hit's cases is the first of its own, at a unit its filter selects.
    let on_hit = |weapon: &ImportedWeapon| {
        let table = Toml::write(&weapon.table());
        table[table.find("[[on_hit]]").unwrap()..].to_owned()
    };
    let poisons = |id: &str| {
        format!(
            "[[on_hit]]\n\n[[on_hit.first]]\nwhen = \"all:poisonable\"\n\n[[on_hit.first.then]]\n\n\
             [on_hit.first.then.modifier]\nid = \"{id}\"\n"
        )
    };
    assert_eq!(on_hit(&gun.weapon), poisons("poisoned_12_5"));
    // A poison missile that clears a garrison holds both, the clear first; its poison kills by its
    // `POISONED_BETA`.
    let flasher = of("ToxinFlasher").weapon;
    assert_eq!(flasher.mark, Some(hit("10_poisoned_beta")));
    let clears = "[[on_hit]]\n\n[[on_hit.first]]\nwhen = \"all:clearable\"\n\n\
                  [[on_hit.first.then]]\n\n[on_hit.first.then.clear]\ncount = 3\n\
                  riders = \"all:infantry:!hero\"\n\n";
    assert_eq!(
        on_hit(&flasher),
        format!("{clears}{}", poisons("poisoned_10_poisoned_beta"))
    );
    for name in ["Dry", "Rifle"] {
        let converted = of(name);
        assert_eq!(converted.poison, None, "{name}");
        assert_eq!(converted.weapon.mark, None, "{name}");
    }
    // A game of no poisoned object has no profile, and its poison weapons poison nothing.
    rules.set_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MISSILES]));
    assert_eq!(rules.poison, None);
    let gun = converted(&ini, &rules, "ToxinGun").unwrap();
    assert_eq!(gun.weapon.mark, None);
    // Of a tie, the least times: 100 ms before 200 ms; and a poison of no interval never hurts.
    let poisoned = |interval: u32, duration: u32| {
        format!(
            "Object P{interval}x{duration}\n  Behavior = PoisonedBehavior ModuleTag_01\n    \
             PoisonDamageInterval = {interval}\n    PoisonDuration = {duration}\n  End\nEnd\n"
        )
    };
    let profile = |objects: &[String]| {
        let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
        PoisonProfile::of(&ObjectIni::of(&objects))
    };
    let tie = [poisoned(200, 1000), poisoned(100, 3000)];
    let least = PoisonProfile {
        interval_ms: 100,
        duration_ms: 3000,
    };
    assert_eq!(profile(&tie), Some(least));
    assert_eq!(profile(&[poisoned(0, 3000)]), None);
}

#[test]
fn a_continuous_fire_converts_with_a_rate_for_each_stage_or_drops() {
    let streak = |lines: &str| {
        let mut ini = WeaponIni::default();
        let text =
            format!("Weapon W\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\n{lines}End\n");
        ini.read(text.as_bytes()).unwrap();
        converted(&ini, &ZeroHourRules::default(), "W")
            .map(|converted| converted.weapon.attack.streak.map(|streak| streak.coast_ms))
    };
    let rates = "  WeaponBonus = CONTINUOUS_FIRE_MEAN RATE_OF_FIRE 150%\n  \
                 WeaponBonus = CONTINUOUS_FIRE_FAST RATE_OF_FIRE 200%\n";
    let fire = |one: i32, two: i32, coast: i32| {
        format!(
            "  ContinuousFireOne = {one}\n  ContinuousFireTwo = {two}\n  \
             ContinuousFireCoast = {coast}\n{rates}"
        )
    };
    // Stages of no bonus change nothing, so the weapon converts with no streak; with a rate for
    // each, its coast of 1,000 ms is 30 frames, 1,000.
    assert_eq!(streak("  ContinuousFireOne = 3\n"), Ok(None));
    assert_eq!(streak(&fire(2, 6, 1000)), Ok(Some(1000)));
    // A rate for one stage alone converts too, its other stage's modifier adding 0; its coast of
    // 100 ms is 3 frames, 100. A coast of no time the engine does not hold; shots below 0, or that
    // do not grow, are no number of it.
    let mean = "  ContinuousFireOne = 1\n  ContinuousFireTwo = 2\n  ContinuousFireCoast = 100\n  \
                WeaponBonus = CONTINUOUS_FIRE_MEAN RATE_OF_FIRE 150%\n";
    assert_eq!(streak(mean), Ok(Some(100)));
    assert_eq!(streak(&fire(2, 6, 0)), Err(WeaponDropCause::ContinuousFire));
    assert_eq!(streak(&fire(-1, 6, 1000)), Err(WeaponDropCause::BadNumber));
    assert_eq!(streak(&fire(6, 6, 1000)), Err(WeaponDropCause::BadNumber));
}

#[test]
fn a_pitch_bound_reads_within_a_quarter_turn_and_a_radius_its_relations() {
    let pitch = |lines: &str| {
        let mut ini = WeaponIni::default();
        let text =
            format!("Weapon W\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\n{lines}End\n");
        ini.read(text.as_bytes()).unwrap();
        converted(&ini, &ZeroHourRules::default(), "W")
            .map(|converted| converted.weapon.attack.pitch_deg)
    };
    // A bound of the defaults, a turn either way, is none; one side's bound keeps the
    // other's default, which the engine's quarter turn holds; a bound of no target, or of no
    // number, drops.
    assert_eq!(pitch(""), Ok(None));
    assert_eq!(
        pitch("  MaxTargetPitch = 57\n"),
        Ok(PitchData::new(Num::int(-90), Num::int(57)))
    );
    assert_eq!(
        pitch("  MinTargetPitch = 45\n  MaxTargetPitch = 80\n"),
        Ok(PitchData::new(Num::int(45), Num::int(80)))
    );
    for bound in [
        "  MinTargetPitch = 90\n",
        "  MaxTargetPitch = -90\n",
        "  MinTargetPitch = 20\n  MaxTargetPitch = 10\n",
        "  MinTargetPitch = nan\n",
    ] {
        assert_eq!(pitch(bound), Err(WeaponDropCause::BadNumber), "{bound}");
    }
    // Each player a team of its own: all three relations are all, enemies and neutrals the
    // engine's enemies, and one alone its own set; two others, none; one that spares a
    // projectile's own kind, its relations; one that spares the airborne, its relations of no
    // air target.
    let affects = |allies, enemies, neutrals| RadiusAffects {
        allies,
        enemies,
        neutrals,
        ..RadiusAffects::NONE
    };
    let relations = [
        affects(true, true, true),
        affects(false, true, true),
        affects(false, true, false),
        affects(false, false, true),
        affects(true, false, false),
        affects(true, true, false),
        affects(true, false, true),
        affects(false, false, false),
        RadiusAffects {
            not_similar: true,
            ..affects(true, true, true)
        },
        RadiusAffects {
            not_airborne: true,
            ..affects(true, true, true)
        },
    ]
    .map(|affects| ConvertedWeapon::affects(affects, &RulesNames::default()));
    let filter = |text| Some(FilterData::parse(text).unwrap());
    assert_eq!(
        relations,
        [
            filter("all"),
            filter("enemies"),
            filter("hostiles"),
            filter("neutrals"),
            filter("allies"),
            None,
            None,
            None,
            filter("all"),
            filter("all:!air_target"),
        ]
    );
}

/// Two soldiers, each of a gun whose name differs from the other's only in case; the second
/// of an active body of no most life; and a mob of an immortal body and the gun, which leads its
/// spawns.
const SOLDIERS: &str = "Object Gunner
  Body = ActiveBody ModuleTag_01
    MaxHealth = 10
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Gun
  End
End
Object Sniper
  Body = ActiveBody ModuleTag_02
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY GUN
  End
End
Object Mob
  Locomotor = SET_NORMAL TankTreads
  Body = ImmortalBody ModuleTag_01
    MaxHealth = 99999
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Gun
  End
  Behavior = SpawnBehavior ModuleTag_02
    SpawnNumber = 10
    SpawnTemplateName = Gunner
    AggregateHealth = Yes
  End
End
";

#[test]
fn weapons_of_one_name_but_case_share_an_action_only_of_the_same_numbers() {
    let import = |guns: &str| {
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(ObjectIni::of(&[SOLDIERS]))
        };
        rules
            .locomotors
            .read(samples::LOCOMOTORS.as_bytes())
            .unwrap();
        rules.weapons.read(guns.as_bytes()).unwrap();
        let mut names = ImportNames::default();
        for object in ["Gunner", "Sniper", "Mob"] {
            let object = rules.objects.named(object).unwrap();
            names.unit_type(object, &rules).unwrap();
        }
        let mut stores = Stores::default();
        let mut names = names.into_production().into_projectiles();
        let import = CombatImport::of(
            &rules,
            &mut names,
            &mut stores,
            &StrikeDetonations::default(),
        )?;
        let armed: Vec<String> = (stores.additions.iter())
            .filter(|(_, added)| !added.weapons.is_empty())
            .map(|(name, _)| name.as_str().to_owned())
            .collect();
        Ok::<_, ZeroHourError>((import, armed, stores.losses.finish()))
    };
    let gun = |name: &str, damage: u8| {
        format!("Weapon {name}\n  PrimaryDamage = {damage}\n  DelayBetweenShots = 100\nEnd\n")
    };
    // Of the same numbers, both soldiers take the one action; the sniper's body, of no most
    // life, gives none. The mob, which fights and lives by its spawns, takes no weapon and is no
    // unliving body (09-zero-hour.md, The import converts a mob).
    let (same, armed, losses) = import(&(gun("Gun", 5) + gun("GUN", 5).as_str())).unwrap();
    let ids: Vec<&str> = same.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(ids, ["weapon_gun"]);
    assert_eq!(armed, ["gunner", "sniper"]);
    let [gunner, sniper] = ["Gunner", "Sniper"].map(str::to_owned);
    assert_eq!(
        losses,
        [ImportLoss::Wounded(gunner), ImportLoss::Unliving(sniper)]
    );
    // Of other numbers, the second, by the types' names, is refused.
    let other = import(&(gun("Gun", 5) + gun("GUN", 6).as_str()));
    let clash = NameClash {
        space: NameSpace::Weapon,
        first: "Gun".to_owned(),
        second: "GUN".to_owned(),
    };
    assert!(
        matches!(&other, Err(ZeroHourError::Name(NameError::Clash(refused))) if *refused == clash),
        "{other:?}"
    );
}

/// A gunship of a cannon preferred against infantry, missiles against a vehicle that is a
/// structure too, and an assist weapon no source chooses, as the Comanche's and the Patriot
/// battery's sets; a battery of flak preferred against an aircraft that is a ballistic
/// missile too; a raider of the gunship's cannon and preference, and of missiles preferred
/// against no kind; and a tank of the cannon with no preference, in its upgrade set alone.
const PREFERRING: &str = "Object Gunship
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Cannon
    Weapon = SECONDARY Missiles
    Weapon = TERTIARY Assist
    PreferredAgainst = PRIMARY INFANTRY
    PreferredAgainst = SECONDARY VEHICLE STRUCTURE
    AutoChooseSources = TERTIARY NONE
  End
End
Object Battery
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Flak
    PreferredAgainst = PRIMARY BALLISTIC_MISSILE AIRCRAFT
  End
End
Object Raider
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Cannon
    Weapon = SECONDARY Missiles
    PreferredAgainst = PRIMARY INFANTRY
    PreferredAgainst = SECONDARY NONE
  End
End
Object Tank
  WeaponSet
    Conditions = None
  End
  WeaponSet
    Conditions = PLAYER_UPGRADE
    Weapon = PRIMARY Cannon
  End
End
Object Ranger
  CommandSet = RangerSet
  Behavior = LockWeaponCreate ModuleTag_01
    SlotToLock = SECONDARY
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Cannon
    Weapon = SECONDARY Missiles
    AutoChooseSources = PRIMARY NONE
  End
End
Object Sniper
  CommandSet = RangerSet
  WeaponSet
    Conditions = None
    Weapon = SECONDARY Missiles
  End
  WeaponSet
    Conditions = PLAYER_UPGRADE
    Weapon = PRIMARY Cannon
  End
End
";

/// Holders of one rifle, one knife and one flak gun: of a line of sight, an immobile one of it,
/// and one of none.
const SIGHTED: &str = "Object Crusader
  KindOf = VEHICLE ATTACK_NEEDS_LINE_OF_SIGHT
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Rifle
    Weapon = SECONDARY Knife
    Weapon = TERTIARY Flak
  End
End
Object Patriot
  KindOf = IMMOBILE ATTACK_NEEDS_LINE_OF_SIGHT
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Rifle
  End
End
Object Lobber
  KindOf = VEHICLE
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Rifle
  End
End
";

/// A weapon of a holder of `ATTACK_NEEDS_LINE_OF_SIGHT` needs a clear line of 0.5 m, an action
/// of its own, but a contact weapon's, whose 9.5 reaches 9.975 stretched by 5 %, under 10, and
/// one that strikes no ground's; an immobile holder's and one of no line of sight need none
/// (09-zero-hour.md, `ATTACK_NEEDS_LINE_OF_SIGHT` needs a clear line).
#[test]
fn a_holder_of_a_line_of_sight_needs_a_clear_line_for_each_weapon_that_strikes_the_ground_afar() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[SIGHTED]))
    };
    let weapons = "Weapon Rifle\n  PrimaryDamage = 5\n  AttackRange = 100\n  DelayBetweenShots = 100\nEnd\n\
        Weapon Knife\n  PrimaryDamage = 5\n  AttackRange = 9.5\n  DelayBetweenShots = 100\nEnd\n\
        Weapon Flak\n  PrimaryDamage = 5\n  AttackRange = 100\n  DelayBetweenShots = 100\n  \
        AntiGround = No\n  AntiAirborneVehicle = Yes\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Crusader", "Patriot", "Lobber"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let lines: Vec<(&str, Option<Ranked<Number>>)> = import
        .actions
        .iter()
        .map(|(id, weapon)| (id.as_str(), weapon.keys.clear_line.clone()))
        .collect();
    let half = Ranked::One(Number::Value(Scalar::Decimal(Num::ONE / 2)));
    assert_eq!(
        lines,
        [
            ("weapon_flak", None),
            ("weapon_knife", None),
            ("weapon_rifle", None),
            ("weapon_rifle_clear", Some(half)),
        ]
    );
    let held = |unit: &str| {
        let held = &stores
            .additions
            .get(&TypeName::named(unit))
            .unwrap()
            .weapons;
        held.iter().map(DeclaredName::as_str).collect::<Vec<_>>()
    };
    assert_eq!(
        held("crusader"),
        ["weapon_rifle_clear", "weapon_knife", "weapon_flak"]
    );
    assert_eq!([held("patriot"), held("lobber")], [["weapon_rifle"]; 2]);
}

#[test]
fn a_slots_preference_is_its_weapons_filter_of_all_its_kinds_and_a_locked_slot_drops_unswitched() {
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[PREFERRING]))
    };
    let gun = |name: &str| {
        format!("Weapon {name}\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\nEnd\n")
    };
    let guns: String = ["Cannon", "Missiles", "Assist", "Flak"].map(gun).concat();
    rules.weapons.read(guns.as_bytes()).unwrap();
    rules
        .sets
        .read(b"CommandSet RangerSet\n 1 = Switch\nEnd\n")
        .unwrap();
    let switch = b"CommandButton Switch\n Command = SWITCH_WEAPON\n WeaponSlot = PRIMARY\nEnd\n";
    rules.buttons.read(switch).unwrap();
    let mut names = ImportNames::default();
    for object in ["Gunship", "Battery", "Raider", "Tank", "Ranger", "Sniper"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let Stores {
        additions, losses, ..
    } = stores;
    let prefers: Vec<(&str, Option<String>)> = import
        .actions
        .iter()
        .map(|(id, weapon)| {
            let prefers = weapon.attack.prefers.as_ref();
            (
                id.as_str(),
                prefers.map(|prefers| prefers.filter().to_string()),
            )
        })
        .collect();
    // A weapon is an action for each preference its holders hold it with (09-zero-hour.md, A
    // weapon action's id holds all that decides it): the cannon prefers infantry for the gunship
    // and the raider, which share that action, and nothing for the tank, in its upgrade set
    // alone; the missiles prefer a target of both kinds for the gunship, as `isKindOfMulti` tests
    // the mask, and nothing for the raider, whose line names no kind; the flak's ballistic
    // missile is a kind of no tag, and it prefers none.
    let all = |tags: &str| Some(format!("all:{tags}"));
    assert_eq!(
        prefers,
        [
            ("weapon_cannon_if_lp", None),
            ("weapon_cannon_if_u", None),
            ("weapon_cannon_if_u_nls_nlt", None),
            ("weapon_cannon_vs_i", all("infantry")),
            ("weapon_flak", None),
            ("weapon_missiles", None),
            ("weapon_missiles_if_nlp_nlt", None),
            ("weapon_missiles_if_nu_ls", None),
            ("weapon_missiles_vs_vs", all("vehicle:structure")),
        ]
    );
    let weapons = |unit: &str| {
        let held = &additions.get(&TypeName::named(unit)).unwrap().weapons;
        held.iter().map(DeclaredName::as_str).collect::<Vec<_>>()
    };
    assert_eq!(
        weapons("gunship"),
        ["weapon_cannon_vs_i", "weapon_missiles_vs_vs"]
    );
    assert_eq!(weapons("raider"), ["weapon_cannon_vs_i", "weapon_missiles"]);
    assert_eq!(weapons("tank"), ["weapon_cannon_if_u"]);
    // A switched type's weapon fires by its slot's lock (09-zero-hour.md, A lock is a tag of a
    // slot): the ranger's `SECONDARY`, its start, while it holds no other lock, and its `PRIMARY`,
    // which no source chooses but its lock, while it holds that slot's; the sniper's start is its
    // `PRIMARY`, of no lock, its missiles of its starting set without its upgrade. A type is armed
    // by a weapon of its start of no set condition alone: the ranger, and not the sniper, whose
    // missiles fire only while locked.
    assert_eq!(
        weapons("ranger"),
        ["weapon_cannon_if_lp", "weapon_missiles_if_nlp_nlt"]
    );
    assert_eq!(
        weapons("sniper"),
        ["weapon_cannon_if_u_nls_nlt", "weapon_missiles_if_nu_ls"]
    );
    let armed = |unit: &str| import.arms(&DeclaredName::new(unit).unwrap());
    assert_eq!(
        [armed("ranger"), armed("sniper"), armed("gunship")],
        [true, false, true]
    );
    // The flak's preference goes, once however many types carry it, and the assist weapon, which
    // no source chooses, is dropped.
    let flak = ImportLoss::Unpreferred("Flak".to_owned());
    let unpreferred = losses.losses().iter().filter(|&loss| *loss == flak);
    assert_eq!(unpreferred.count(), 1);
    let dropped = losses.dropped(|loss| match loss {
        ImportLoss::Weapon(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped, [("Assist", WeaponDropCause::Locked)]);
}

/// Batteries that answer calls for help: one whose assisting slot holds a weapon of no source,
/// one whose slot holds none, and one whose slot's weapon the game does not define.
const ASSISTING: &str = "Object Battery
  Body = ActiveBody ModuleTag_01
    MaxHealth = 10
    InitialHealth = 10
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Missile
    Weapon = SECONDARY Assist
    Weapon = TERTIARY Flak
    AutoChooseSources = SECONDARY NONE
  End
  Behavior = AssistedTargetingUpdate ModuleTag_02
    AssistingClipSize = 4
    AssistingWeaponSlot = SECONDARY
    LaserFromAssisted = Beam
  End
End
Object Gunless
  Body = ActiveBody ModuleTag_01
    MaxHealth = 10
    InitialHealth = 10
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Missile
  End
  Behavior = AssistedTargetingUpdate ModuleTag_02
    AssistingWeaponSlot = SECONDARY
  End
End
Object Broken
  Body = ActiveBody ModuleTag_01
    MaxHealth = 10
    InitialHealth = 10
  End
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Missile
    Weapon = SECONDARY Missing
  End
  Behavior = AssistedTargetingUpdate ModuleTag_02
    AssistingWeaponSlot = SECONDARY
  End
End
";

#[test]
fn an_assisting_type_fires_its_slot_alone_under_its_lock_and_a_weapon_of_a_range_calls_it() {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[ASSISTING]));
    let weapons = "Weapon Missile\n  PrimaryDamage = 5\n  AttackRange = 300\n  \
        RequestAssistRange = 200\n  DelayBetweenShots = 100\nEnd\n\
        Weapon Assist\n  PrimaryDamage = 5\n  AttackRange = 450\n  DelayBetweenShots = 250\nEnd\n\
        Weapon Flak\n  PrimaryDamage = 5\n  AttackRange = 300\n  DelayBetweenShots = 100\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Battery", "Gunless", "Broken"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    // The battery's assisting slot fires while it holds its lock, the others while it does not,
    // and the missile calls for help within its 200 (04-capabilities/combat.md, An attack
    // may ask for help).
    let held = |unit: &str| {
        let added = stores.additions.get(&TypeName::named(unit)).unwrap();
        let weapons = added.weapons.iter().map(DeclaredName::as_str);
        (weapons.collect::<Vec<_>>(), added.assists.clone())
    };
    let lock = declared("weapon_lock_secondary");
    assert_eq!(
        held("battery"),
        (
            vec![
                "weapon_missile_if_nls",
                "weapon_assist_if_ls",
                "weapon_flak_if_nls"
            ],
            Some(AssistsData {
                shots: NonZeroU8::new(4).unwrap(),
                modifier: Some(lock.clone()),
            })
        )
    );
    let assist = |id: &str| import.actions[&declared(id)].attack.assist;
    let range = Distance::new(Num::int(200)).unwrap();
    assert_eq!(
        [
            "weapon_missile_if_nls",
            "weapon_assist_if_ls",
            "weapon_missile"
        ]
        .map(assist),
        [Some(AssistData { range }), None, Some(AssistData { range })]
    );
    assert!(import.arms(&declared("battery")));
    assert_eq!(
        *stores.modifiers.of("weapon_lock_secondary"),
        ImportedModifier::tagged(&lock)
    );
    // The gunless battery's slot holds no weapon, so it answers none, and neither does the broken
    // one, whose slot's weapon drops, its other weapons locked to no lock it holds; no weapon drops
    // as locked.
    assert_eq!(held("gunless"), (vec!["weapon_missile"], None));
    assert_eq!(held("broken"), (vec!["weapon_missile_if_nls"], None));
    assert_eq!(
        stores.losses.losses(),
        [
            ImportLoss::Weapon(Dropped::of("Missing", WeaponDropCause::NoWeapon)),
            ImportLoss::Unassisting("Broken".to_owned()),
            ImportLoss::Unassisting("Gunless".to_owned()),
        ]
    );
}

#[test]
fn a_laser_lock_s_type_fires_its_locked_slot_alone_under_its_lock() {
    // A defender's laser lock locks its `SECONDARY` slot, whose weapon no source chooses: it keeps
    // the weapon, which fires while it holds the slot's lock, and its missile while it does not
    // (09-zero-hour.md, A laser lock is an assist of the unit's own).
    const DEFENDING: &str = "Object Defender
  Body = ActiveBody ModuleTag_01
    MaxHealth = 10
    InitialHealth = 10
  End
  CommandSet = DefenderSet
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Missile
    Weapon = SECONDARY Laser
    AutoChooseSources = SECONDARY NONE
  End
  Behavior = SpecialAbilityUpdate ModuleTag_02
    SpecialPowerTemplate = Lock
  End
End
";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[DEFENDING]));
    let weapons = "Weapon Missile\n  PrimaryDamage = 5\n  AttackRange = 300\n  \
        DelayBetweenShots = 100\nEnd\n\
        Weapon Laser\n  PrimaryDamage = 5\n  AttackRange = 300\n  DelayBetweenShots = 100\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let sets = "CommandSet DefenderSet\n 1 = Command_Lock\nEnd\n";
    rules.sets.read(sets.as_bytes()).unwrap();
    let buttons =
        "CommandButton Command_Lock\n Command = SPECIAL_POWER\n SpecialPower = Lock\nEnd\n";
    rules.buttons.read(buttons.as_bytes()).unwrap();
    let powers = "SpecialPower Lock\n Enum = SPECIAL_MISSILE_DEFENDER_LASER_GUIDED_MISSILES\nEnd\n";
    rules.powers.read(powers.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let object = rules.objects.named("Defender").unwrap();
    names.unit_type(object, &rules).unwrap();
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let added = stores.additions.get(&TypeName::named("defender")).unwrap();
    let weapons = added.weapons.iter().map(DeclaredName::as_str);
    assert_eq!(
        weapons.collect::<Vec<_>>(),
        ["weapon_missile_if_nls", "weapon_laser_if_ls"]
    );
    assert_eq!(added.assists, None);
    assert!(import.arms(&declared("defender")));
    assert_eq!(stores.losses.losses(), []);
}

#[test]
fn a_living_type_takes_its_armor_by_the_name_of_its_case() {
    let guard = |armor: &str| {
        let text = format!(
            "Object Guard\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 10\n  End\n  \
                 ArmorSet\n    Conditions = None\n    Armor = {armor}\n  End\nEnd\n"
        );
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(ObjectIni::of(&[&text]))
        };
        rules.armors.read(ARMORS.as_bytes()).unwrap();
        let mut names = ImportNames::default();
        let object = rules.objects.named("Guard").unwrap();
        names.unit_type(object, &rules).unwrap();
        let mut names = names.into_production().into_projectiles();
        CombatImport::of(
            &rules,
            &mut names,
            &mut Stores::default(),
            &StrikeDetonations::default(),
        )
        .map(|import| import.armors.len())
    };
    // The fixture's two armors are written whatever the types name; an armor of another
    // case is none the game finds.
    assert_eq!(guard("HumanArmor").unwrap(), 2);
    assert!(matches!(
        guard("humanarmor"),
        Err(ZeroHourError::NoArmor { object, armor }) if object == "Guard" && armor == "humanarmor"
    ));
    // Two armors whose names give one id are two in the game, and stop the import.
    let mut rules = ZeroHourRules::default();
    let armors = "Armor Steel
  Armor = DEFAULT 50%
End
Armor STEEL
  Armor = DEFAULT 25%
End
";
    rules.armors.read(armors.as_bytes()).unwrap();
    let mut names = ImportNames::default().into_production().into_projectiles();
    let refused = CombatImport::of(
        &rules,
        &mut names,
        &mut Stores::default(),
        &StrikeDetonations::default(),
    );
    let clash = NameClash {
        space: NameSpace::Armor,
        first: "STEEL".to_owned(),
        second: "Steel".to_owned(),
    };
    assert!(
        matches!(&refused, Err(ZeroHourError::Name(NameError::Clash(held))) if *held == clash),
        "{refused:?}"
    );
}

#[test]
fn a_shell_takes_its_objects_name_when_its_weapons_fire_it_alike_and_else_one_of_each() {
    // The raider holds the gunner's cannon, preferred against infantry: a second action of it.
    let tanks = |second: &str| {
        format!(
            "Object Gunner\n  WeaponSet\n    Weapon = PRIMARY Cannon\n  End\nEnd\n\
                 Object Tower\n  WeaponSet\n    Weapon = PRIMARY {second}\n  End\nEnd\n\
                 Object Raider\n  WeaponSet\n    Weapon = PRIMARY Cannon\n    \
                 PreferredAgainst = PRIMARY INFANTRY\n  End\nEnd\n"
        )
    };
    let gun = |name: &str, (speed, plays): (u16, &str)| {
        format!(
            "Weapon {name}\n  PrimaryDamage = 60\n  DelayBetweenShots = 100\n  \
                 WeaponSpeed = {speed}\n  ProjectileObject = TankShell\n  \
                 ProjectileCollidesWith = STRUCTURES WALLS\n{plays}End\n"
        )
    };
    let import = |second: &str, guns: [(u16, &str); 2], extra: &str| {
        let mut rules = ZeroHourRules {
            ..ZeroHourRules::of_objects(ObjectIni::of(&[
                DEFAULT_OBJECTS,
                OBJECTS,
                &(tanks(second) + extra),
            ]))
        };
        let text = gun("Cannon", guns[0]) + gun("Howitzer", guns[1]).as_str();
        rules.weapons.read(text.as_bytes()).unwrap();
        let mut names = ImportNames::default();
        for object in rules.objects.objects() {
            names.take(object).unwrap();
        }
        for object in ["Gunner", "Tower", "Raider"] {
            let object = rules.objects.named(object).unwrap();
            names.unit_type(object, &rules).unwrap();
        }
        let mut names = names.into_production().into_projectiles();
        let combat = CombatImport::of(
            &rules,
            &mut names,
            &mut Stores::default(),
            &StrikeDetonations::default(),
        )?;
        let deliveries: Vec<(String, String)> = combat
            .actions
            .iter()
            .map(|(id, weapon)| {
                let delivery = weapon.delivery.as_ref().unwrap();
                (
                    id.as_str().to_owned(),
                    delivery.projectile.as_str().to_owned(),
                )
            })
            .collect();
        let shells: Vec<(String, ProjectileData, Option<Num>)> = names
            .types()
            .filter(|typed| typed.name.as_str().starts_with("tankshell"))
            .map(|typed| {
                let ImportedType::Projectile { flight, .. } = &typed.imported else {
                    panic!("a shell's type is a projectile's");
                };
                let name = typed.name.as_str().to_owned();
                (name, flight.clone(), typed.imported.life())
            })
            .collect();
        Ok::<_, ZeroHourError>((deliveries, shells, combat.projectile_looks))
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    // Each type of the shell lives by its active body's 100.
    let shell = |name: &str, speed| {
        let life = Some(Num::int(100));
        (name.to_owned(), shell_projectile(speed), life)
    };
    // Two weapons of one speed fire one type, of the object's name, which keeps its look.
    let (deliveries, shells, looks) = import("Howitzer", [(400, ""), (400, "")], "").unwrap();
    assert_eq!(
        deliveries,
        [
            pair("weapon_cannon", "tankshell"),
            pair("weapon_cannon_vs_i", "tankshell"),
            pair("weapon_howitzer", "tankshell")
        ]
    );
    assert_eq!(shells, [shell("tankshell", 400)]);
    assert_eq!(looks, []);
    // Of two speeds, each fires a type of its own, the object's name numbered in the order of the
    // actions, which takes the object's look; both actions of the cannon fire its one type.
    let (deliveries, shells, looks) = import("Howitzer", [(400, ""), (300, "")], "").unwrap();
    let each = [
        pair("weapon_cannon", "tankshell_1"),
        pair("weapon_cannon_vs_i", "tankshell_1"),
        pair("weapon_howitzer", "tankshell_2"),
    ];
    assert_eq!(deliveries, each);
    assert_eq!(
        shells,
        [shell("tankshell_1", 400), shell("tankshell_2", 300)]
    );
    // Of one speed and two effects, a hit's or an exhaust's, each fires a type of its own too,
    // as a type plays one end and one trail; of the same effects, they fire the one.
    let hit = "  ProjectileDetonationFX = FX_Hit\n";
    let exhaust = "  ProjectileExhaust = Smoke\n";
    for plays in [[hit, ""], ["", exhaust], [hit, exhaust]] {
        let guns = plays.map(|plays| (400, plays));
        let (deliveries, shells, _) = import("Howitzer", guns, "").unwrap();
        assert_eq!(deliveries, each, "{plays:?}");
        assert_eq!(
            shells,
            [shell("tankshell_1", 400), shell("tankshell_2", 400)],
            "{plays:?}"
        );
    }
    let both = format!("{hit}{exhaust}");
    let guns = [(400, both.as_str()); 2];
    let (_, shells, _) = import("Howitzer", guns, "").unwrap();
    assert_eq!(shells, [shell("tankshell", 400)]);
    let look = |unit_type: &str| ProjectileLook {
        unit_type: TypeName::named(unit_type),
        object: TypeName::named("tankshell"),
    };
    assert_eq!(looks, [look("tankshell_1"), look("tankshell_2")]);
    let own = ClientUnit::new(Vec::new());
    let mut client = BTreeMap::from([(DeclaredName::new("tankshell").unwrap(), own)]);
    // Were the shell armed of a cannon in its secondary slot, its own look would take that group
    // at the place of the slot; its projectiles' looks, copied before, take none.
    let cannon = DeclaredName::new("weapon_cannon").unwrap();
    let slots = vec![Vec::new(), vec![cannon]];
    let mut additions = Additions::default();
    additions
        .type_mut(&TypeName::named("tankshell"))
        .weapon_slots = slots.clone();
    CombatImport {
        projectile_looks: looks,
        ..CombatImport::default()
    }
    .complete_looks(&additions, &mut client);
    let named: Vec<&str> = client.keys().map(DeclaredName::as_str).collect();
    assert_eq!(named, ["tankshell", "tankshell_1", "tankshell_2"]);
    let weapons: Vec<&Vec<Vec<DeclaredName>>> = client.values().map(|look| &look.weapons).collect();
    assert_eq!(weapons, [&slots, &Vec::new(), &Vec::new()]);
    // A name of a weapon's shell that an object took is refused.
    let clash = import(
        "Howitzer",
        [(400, ""), (300, "")],
        "Object TankShell_1\nEnd\n",
    );
    let taken = NameClash {
        space: NameSpace::UnitType,
        first: "TankShell_1".to_owned(),
        second: "TankShell".to_owned(),
    };
    assert!(
        matches!(&clash, Err(ZeroHourError::Name(NameError::Clash(refused))) if *refused == taken),
        "{clash:?}"
    );
}

#[test]
fn a_types_weapons_that_fire_a_projectile_take_their_slots_barrels() {
    // The hunter's primary slot fires the Tank Hunter's missile, then the buggy's rocket of its
    // upgraded set; its secondary a weapon of no projectile, then the Tank Hunter's again. The
    // primary's one barrel goes to both of its weapons; the secondary's to none, as its first
    // weapon fires no projectile and its second takes the primary's already. A type its model
    // gives no bones takes none. A turret each carries arms their fourth slot with a weapon that
    // fires one, which takes the barrel of the turret's own first slot, of no bones of the type
    // too (02-engine-core.md, A carried model's barrels are its carrier's).
    let mut ini = WeaponIni::default();
    ini.read(MISSILE_WEAPONS.as_bytes()).unwrap();
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MISSILES]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    let id = |name: &str| DeclaredName::new(&format!("weapon_{}", name.to_lowercase())).unwrap();
    let delivered = |name: &str, delivers: bool| {
        let mut weapon = converted(&ini, &rules, name).unwrap().weapon;
        weapon.delivery =
            delivers.then(|| ProjectileDeliveryData::one(DeclaredName::new("missile").unwrap()));
        (id(name), weapon)
    };
    let turret_shot = DeclaredName::new("weapon_oneshot_turret").unwrap();
    let slots = vec![
        vec![id("TankHunter"), id("BuggyRocket")],
        vec![id("OneShot"), id("TankHunter")],
        vec![],
        vec![turret_shot.clone()],
    ];
    let combat = CombatImport {
        actions: BTreeMap::from([
            delivered("TankHunter", true),
            delivered("BuggyRocket", true),
            delivered("OneShot", false),
            (turret_shot.clone(), delivered("OneShot", true).1),
        ]),
        ..CombatImport::default()
    };
    let mut additions = Additions::default();
    for unit in ["hunter", "bare"] {
        additions.type_mut(&TypeName::named(unit)).weapon_slots = slots.clone();
    }
    let barrel = |x: i64| {
        let at = UnitOffset::new([x, 2, 0].map(Num::int)).unwrap();
        BarrelData::new(at, [Num::ONE, Num::ZERO, Num::ZERO]).unwrap()
    };
    let bones = ModelBones {
        barrels: [vec![barrel(1)], vec![barrel(2)], vec![barrel(3)]],
        ..ModelBones::default()
    };
    additions.type_mut(&TypeName::named("hunter")).bones = Some(bones);
    let turret = DeclaredName::new("turret").unwrap();
    let parts = CarriedParts {
        launches: [vec![barrel(7)], Vec::new(), Vec::new()],
        ..CarriedParts::default()
    };
    let model = PackagePath::parse("client/models/turret.glb").unwrap();
    for unit in ["hunter", "bare"] {
        let mut carried = CarriedLook::new(turret.clone(), model.clone(), parts.clone());
        carried.arm(&turret, 3);
        additions.type_mut(&TypeName::named(unit)).carried = vec![carried];
    }
    combat.barrels(&mut additions);
    let hunter = BarrelsData(BTreeMap::from([
        (id("BuggyRocket"), vec![barrel(1)]),
        (id("TankHunter"), vec![barrel(1)]),
        (turret_shot.clone(), vec![barrel(7)]),
    ]));
    let bare = BarrelsData(BTreeMap::from([(turret_shot, vec![barrel(7)])]));
    let barrels: Vec<(&str, &BarrelsData)> = additions
        .iter()
        .filter_map(|(name, added)| Some((name.as_str(), added.barrels.as_ref()?)))
        .collect();
    assert_eq!(barrels, [("bare", &bare), ("hunter", &hunter)]);
}

/// A weapon's damage bonus of the veterancy's stat and the garrison's.
fn fixed_damage() -> BonusData {
    let names = RulesNames::default();
    BonusData::of([names.veterancy_damage, names.garrison_damage]).unwrap()
}

/// A weapon's range bonus, of the garrison's stat.
fn garrison_range() -> BonusData {
    BonusData::from(RulesNames::default().garrison_range)
}

#[test]
fn a_portable_structures_weapons_arm_its_carrier_by_its_upgrades_tag_or_as_its_payload_always() {
    // A carrier of a cannon whose upgrade makes a turret of flak and missiles inside it, as the
    // Overlord's makes its Gattling cannon (09-zero-hour.md, A portable structure is a
    // part of its carrier), and which is made with a laser of a beam inside it, as the Avenger
    // with its laser turret (09-zero-hour.md, A payload's portable structure is a part of its
    // carrier). The turret's model, drawn at a bone, holds the barrels of its own two
    // slots and the rounds of its first; a second structure's, which no weapon of the carrier's
    // is, holds one barrel (02-engine-core.md, A carried model's barrels are its carrier's).
    let objects = "Object Carrier
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Cannon
  End
  Behavior = ObjectCreationUpgrade ModuleTag_01
    UpgradeObject = OCL_Turret
    TriggeredBy = Upgrade_Turret
  End
  Behavior = OverlordContain ModuleTag_02
    Slots = 1
    PayloadTemplateName = Laser
  End
End
Object Turret
  KindOf = PORTABLE_STRUCTURE
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Flak
    Weapon = SECONDARY Missiles
  End
End
Object Laser
  KindOf = PORTABLE_STRUCTURE
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Beam
  End
End
";
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[objects]))
    };
    let list = "ObjectCreationList OCL_Turret\n  CreateObject\n    ObjectNames = Turret\n    \
                ContainInsideSourceObject = Yes\n  End\nEnd\n";
    rules.creation_lists.read(list.as_bytes()).unwrap();
    let gun = |name: &str| {
        format!("Weapon {name}\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\nEnd\n")
    };
    let guns: String = ["Cannon", "Flak", "Missiles", "Beam"].map(gun).concat();
    rules.weapons.read(guns.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let carrier = rules.objects.named("Carrier").unwrap();
    names.unit_type(carrier, &rules).unwrap();
    let declared = declared;
    let path = |name: &str| PackagePath::parse(&format!("client/models/{name}.glb")).unwrap();
    let barrel = |bone: &str| FireBarrel {
        bone: Some(bone.to_owned()),
        flash: None,
    };
    let bones = |slot: u8, model: u8, bone: &str| FireBone {
        slot,
        model,
        barrels: vec![barrel(bone)],
    };
    let rounds = |slot: u8| ClipRounds {
        slot,
        rounds: vec![vec!["round01".to_owned()]],
    };
    let mut stores = Stores::default();
    let additions = &mut stores.additions;
    additions.type_mut(&TypeName::named("carrier")).carried = vec![
        CarriedLook::new(
            declared("turret"),
            path("turret"),
            CarriedParts {
                fire_bones: vec![bones(0, 0, "flak"), bones(1, 0, "missiles")],
                rounds: vec![rounds(0)],
                ..CarriedParts::default()
            },
        ),
        CarriedLook::new(
            declared("tower"),
            path("tower"),
            CarriedParts {
                fire_bones: vec![bones(0, 0, "horn")],
                ..CarriedParts::default()
            },
        ),
    ];
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let additions = &stores.additions;
    // Its own cannon in its first slot, then the turret's two in the slots of a second set, each
    // named for the turret and armed while it holds the upgrade's tag, then the laser's beam in
    // the first of a third, armed always.
    let slots = &additions
        .get(&TypeName::named("carrier"))
        .unwrap()
        .weapon_slots;
    let named = |names: &[&str]| names.iter().map(|&name| declared(name)).collect::<Vec<_>>();
    assert_eq!(
        *slots,
        [
            named(&["weapon_cannon"]),
            vec![],
            vec![],
            named(&["weapon_flak_turret"]),
            named(&["weapon_missiles_turret"]),
            vec![],
            named(&["weapon_beam_laser"]),
        ]
    );
    let when = |weapon: &str| {
        let weapon = &import.actions[&declared(weapon)];
        weapon
            .keys
            .when
            .as_ref()
            .map(|when| when.filter().to_string())
    };
    assert_eq!(when("weapon_cannon"), None);
    assert_eq!(
        when("weapon_flak_turret"),
        Some("all:upgrade_turret_created".to_owned())
    );
    assert_eq!(
        when("weapon_missiles_turret"),
        Some("all:upgrade_turret_created".to_owned())
    );
    assert_eq!(when("weapon_beam_laser"), None);
    // A look of the carrier's own model, then the turret's and the tower's at a bone, and a
    // variation of the turret's alone: the turret's barrels and rounds go to slots 3 and 4, of the
    // turret's model's place in each, 1 and 0; the tower's, of no slot, nowhere.
    let model = |name: &str, bone: Option<&str>| ClientModel {
        model: path(name),
        scale: ModelScale::ONE,
        hide: Vec::new(),
        top: None,
        upgrades: Vec::new(),
        rounds: Vec::new(),
        stock: Vec::new(),
        bone: bone.map(str::to_owned),
    };
    let models = [
        model("carrier", None),
        model("turret", Some("firepoint01")),
        model("tower", Some("firepoint01")),
    ];
    let mut look = ClientUnit::new(vec![LookDraw::still(models.to_vec())]);
    look.variations = vec![LookVariation {
        draws: vec![LookDraw::still(vec![models[1].clone()])],
        turret: None,
        turret_pitch: None,
        tires: None,
    }];
    let mut looks = BTreeMap::from([(declared("carrier"), look)]);
    import.complete_looks(additions, &mut looks);
    let look = &looks[&declared("carrier")];
    let carried = |draw: &LookDraw, place: u8| {
        let state = &draw.states()[0];
        let shown = &state.models[usize::from(place)].rounds;
        assert_eq!(*shown, [rounds(3)]);
        assert_eq!(
            state.fire_bones,
            [bones(3, place, "flak"), bones(4, place, "missiles")]
        );
        assert_eq!(
            state
                .models
                .iter()
                .filter(|model| !model.rounds.is_empty())
                .count(),
            1
        );
    };
    carried(&look.draws[0], 1);
    carried(&look.variations[0].draws[0], 0);
}

#[test]
fn a_gunships_gattling_arms_it_in_place_of_its_own_set_and_its_howitzers_shell_detonates() {
    // A gunship's own set goes unused, as its update fires the gattling in its contain and the
    // howitzer itself, so only the gattling's gun arms it, always (09-zero-hour.md, The Spectre
    // Gunship is a run that orbits). Its howitzer's attack, which an orbit's shell sets off where
    // it ends, is the weapon's own of 80 within 25 m, its projectile left to the shell's drop.
    let objects = "Object Gunship
  KindOf = VEHICLE AIRCRAFT
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Own
  End
  Behavior = SpectreGunshipUpdate ModuleTag_01
    GattlingTemplateName = Gattling
    HowitzerWeaponTemplate = Howitzer
  End
  Behavior = TransportContain ModuleTag_02
    Slots = 1
  End
End
Object Gattling
  KindOf = PORTABLE_STRUCTURE
  WeaponSet
    Conditions = None
    Weapon = PRIMARY Gatling
  End
End
Object HowitzerShell
  KindOf = PROJECTILE
  Behavior = DumbProjectileBehavior ModuleTag_01
  End
End
";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[objects]));
    let weapons = "Weapon Own\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\nEnd\n\
                   Weapon Gatling\n  PrimaryDamage = 90\n  DelayBetweenShots = 100\nEnd\n\
                   Weapon Howitzer\n  PrimaryDamage = 80\n  PrimaryDamageRadius = 25\n  \
                   ProjectileObject = HowitzerShell\n  WeaponSpeed = 999\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let gunship = rules.objects.named("Gunship").unwrap();
    names.unit_type(gunship, &rules).unwrap();
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let detonated = StrikeDetonations {
        shells: BTreeSet::from(["Howitzer"]),
        ..StrikeDetonations::default()
    };
    let import = CombatImport::of(&rules, &mut names, &mut stores, &detonated).unwrap();
    let slots = &stores
        .additions
        .get(&TypeName::named("gunship"))
        .unwrap()
        .weapon_slots;
    assert_eq!(*slots, [vec![declared("weapon_gatling_gattling")]]);
    let gatling = &import.actions[&declared("weapon_gatling_gattling")];
    assert_eq!(gatling.keys.when, None);
    assert!(!import.actions.contains_key(&declared("weapon_own")));
    let shell = CombatImport::shell_id("Howitzer", &rules).unwrap();
    assert_eq!(shell, declared("weapon_howitzer_payload"));
    let howitzer = &import.actions[&shell];
    assert_eq!(howitzer.delivery, None);
    let eighty = Ranked::One(Number::Value(Scalar::Decimal(Num::int(80))));
    assert_eq!(howitzer.attack.damage, WeaponValue::Own(eighty));
    assert_eq!(
        Toml::write(howitzer.attack.splash.as_ref().unwrap()),
        "radius = \"25\"\naffects = \"all\"\nspares_source = true\n"
    );
}

#[test]
fn the_exhausts_are_of_every_action_a_weapon_converts_to_that_fires_a_projectile() {
    // The Tank Hunter converts only to its upgraded action, which fires a missile, so its trail
    // is listed though no `weapon_tankhunter` exists; the one shot fires none, so its exhaust is
    // not; the buggy's converts to nothing.
    let mut ini = WeaponIni::default();
    let exhausted = |name: &str, trail: &str| {
        format!(
            "Weapon {name}\n  PrimaryDamage = 10\n  DelayBetweenShots = 100\n  \
             ProjectileExhaust = {trail}\nEnd\n"
        )
    };
    let text = [
        exhausted("TankHunter", "HunterTrail"),
        exhausted("OneShot", "ShotTrail"),
        exhausted("BuggyRocket", "BuggyTrail"),
    ]
    .concat();
    ini.read(text.as_bytes()).unwrap();
    let rules = ZeroHourRules::default();
    let id = declared;
    let weapon = |name: &str| converted(&ini, &rules, name).unwrap().weapon;
    let mut hunter = weapon("TankHunter");
    hunter.delivery = Some(ProjectileDeliveryData::one(id("missile")));
    let combat = CombatImport {
        actions: BTreeMap::from([
            (id("weapon_tankhunter_if_u"), hunter),
            (id("weapon_oneshot"), weapon("OneShot")),
        ]),
        sources: BTreeMap::from([
            (id("weapon_tankhunter_if_u"), "TankHunter".to_owned()),
            (id("weapon_oneshot"), "OneShot".to_owned()),
        ]),
        ..CombatImport::default()
    };
    assert_eq!(combat.converted_shots().exhausts(&ini), ["HunterTrail"]);
}

#[test]
fn a_portable_structure_whose_slots_pass_its_carriers_drops_its_weapons() {
    // A carrier of a cannon whose 85 upgrades each make a turret of flak inside it: its own set
    // takes slots 0 to 2, and the turrets' the sets after, 3 × 84 = 252 to 254 for the 84th; the
    // 85th's would start at 255 and pass the 256 slots a `u8` numbers, so its flak drops.
    let mut objects =
        "Object Carrier\n  WeaponSet\n    Conditions = None\n    Weapon = PRIMARY Cannon\n  End\n"
            .to_owned();
    let mut turrets = String::new();
    let mut lists = String::new();
    for at in 0..85 {
        write!(
            objects,
            "  Behavior = ObjectCreationUpgrade ModuleTag_{at:02}\n    UpgradeObject = \
             OCL_Turret{at}\n    TriggeredBy = Upgrade_Turret{at}\n  End\n"
        )
        .unwrap();
        write!(
            turrets,
            "Object Turret{at}\n  KindOf = PORTABLE_STRUCTURE\n  WeaponSet\n    Conditions = \
             None\n    Weapon = PRIMARY Flak\n  End\nEnd\n"
        )
        .unwrap();
        write!(
            lists,
            "ObjectCreationList OCL_Turret{at}\n  CreateObject\n    ObjectNames = \
             Turret{at}\n    ContainInsideSourceObject = Yes\n  End\nEnd\n"
        )
        .unwrap();
    }
    objects.push_str("End\n");
    objects.push_str(&turrets);
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.creation_lists.read(lists.as_bytes()).unwrap();
    let gun = |name: &str| {
        format!("Weapon {name}\n  PrimaryDamage = 5\n  DelayBetweenShots = 100\nEnd\n")
    };
    let guns: String = ["Cannon", "Flak"].map(gun).concat();
    rules.weapons.read(guns.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    let carrier = rules.objects.named("Carrier").unwrap();
    names.unit_type(carrier, &rules).unwrap();
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let carrier = stores.additions.get(&TypeName::named("carrier"));
    assert_eq!(carrier.unwrap().weapon_slots.len(), 3 * 84 + 1);
    let dropped = stores.losses.dropped(|loss| match loss {
        ImportLoss::Weapon(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped, [("Flak", WeaponDropCause::Slots)]);
}

#[test]
fn a_types_fire_weapon_modules_are_its_pulses_or_drop_by_their_cause() {
    // A field of 100 life whose first module fires a burn of 5 within 10 from 1,010 ms on, ⌈30.3⌉
    // = 31 frames, 1,033 ms; whose second fires a gun of no radius; whose third fires an emitter
    // dealt at its own place, held after its field's own shots; and whose fourth names no weapon.
    // A ghost of no body fires the burn too, a pulse of a type of no life
    // (04-capabilities/combat.md, A type of no life may pulse). A cannon's beam pulses from its
    // travel on, 2,500 ms, swells over its grow of 2,000 ms either way and spreads its 40 pulses
    // over its firing and shrink of 12,000 ms (04-capabilities/combat.md, A pulse may swell;
    // 04-capabilities/combat.md, A pulse may spread its shots).
    let objects = "Object Field\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
        InitialHealth = 100\n  End\n  \
        Behavior = FireWeaponUpdate ModuleTag_02\n    Weapon = Burn\n    InitialDelay = 1010\n  \
        End\n  Behavior = FireWeaponUpdate ModuleTag_03\n    Weapon = Gun\n  End\n  \
        Behavior = FireWeaponUpdate ModuleTag_04\n    Weapon = Emitter\n    \
        ExclusiveWeaponDelay = 1000\n  End\n  Behavior = FireWeaponUpdate ModuleTag_05\n  End\n\
        End\nObject Ghost\n  Behavior = FireWeaponUpdate ModuleTag_01\n    Weapon = Burn\n  \
        End\nEnd\n\
        Object Cannon\n  Behavior = ParticleUplinkCannonUpdate ModuleTag_01\n    \
        TotalFiringTime = 10000\n    DamagePerSecond = 400\n    TotalDamagePulses = 40\n    \
        WidthGrowTime = 2000\n    BeamTravelTime = 2500\n    ParticleBeamLaserName = Laser\n  \
        End\nEnd\n\
        Object Laser\n  Draw = W3DLaserDraw ModuleTag_01\n    OuterBeamWidth = 26.0\n  End\nEnd\n";
    let weapons = "Weapon Burn\n  PrimaryDamage = 5\n  PrimaryDamageRadius = 10\n  \
        RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\n  AttackRange = 15\n  \
        DelayBetweenShots = 250\nEnd\n\
        Weapon Gun\n  PrimaryDamage = 5\n  AttackRange = 15\n  DelayBetweenShots = 250\nEnd\n\
        Weapon Emitter\n  PrimaryDamage = 8\n  PrimaryDamageRadius = 100\n  \
        DamageDealtAtSelfPosition = Yes\n  RadiusDamageAffects = ENEMIES\n  AttackRange = 100\n  \
        DelayBetweenShots = 250\nEnd\n";
    let mut files = ObjectFiles::default();
    files.read(objects.as_bytes()).unwrap();
    let mut ini = WeaponIni::default();
    ini.read(weapons.as_bytes()).unwrap();
    ini.add_uplink_beams(&mut files);
    let mut rules = ZeroHourRules::of_objects(files.finish());
    rules.weapons = ini;
    let mut names = ImportNames::default();
    for object in ["Field", "Ghost", "CannonBeam"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let pulses = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores
            .additions
            .get(&name)
            .map(|added| added.pulses.clone())
    };
    let pulse = |weapon: &str, delay_ms| PulseData {
        weapon: declared(weapon),
        delay_ms,
        swell: None,
        spread: None,
    };
    assert_eq!(
        pulses("Field"),
        Some(vec![
            pulse("weapon_burn_pulse", 1033),
            pulse("weapon_emitter_pulse", 0)
        ])
    );
    assert_eq!(pulses("Ghost"), Some(vec![pulse("weapon_burn_pulse", 0)]));
    let beam = PulseData {
        swell: Some(SwellData {
            grow_ms: 2000,
            shrink_ms: 2000,
        }),
        spread: Some(SpreadData {
            count: NonZeroU16::new(40).unwrap(),
            over_ms: 12000,
        }),
        ..pulse("weapon_cannonbeampulse_pulse", 2500)
    };
    assert_eq!(pulses("CannonBeam"), Some(vec![beam]));
    // Each is an attack of no slot's test, splashing about its holder, its own unit spared.
    let ids: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(
        ids,
        [
            "weapon_burn_pulse",
            "weapon_cannonbeampulse_pulse",
            "weapon_emitter_pulse"
        ]
    );
    let burn = &import.actions[&declared("weapon_burn_pulse")];
    assert_eq!(burn.keys.when, None);
    assert_eq!(
        burn.attack.splash,
        SplashData::new(Num::int(10), RelationSet::All.into(), true)
    );
    let emitter = &import.actions[&declared("weapon_emitter_pulse")];
    assert_eq!(
        emitter.attack.splash,
        SplashData::new(Num::int(100), RelationSet::Hostiles.into(), true)
    );
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::PulseStrike)),
            ImportLoss::Exclusive("Field".to_owned()),
        ]
    );
}

#[test]
fn a_types_death_weapons_are_its_death_actions_or_drop_by_their_cause() {
    // A bomber of 100 life whose death modules fire a blast: the first from its start, on each
    // death but a crush; the second once it holds both of two upgrades and not a third; the third
    // once it holds either of two; the fourth from its start, under a status, which a later
    // `NONE` keeps; the fifth never,
    // of no trigger; the sixth fires a gun of no radius; the seventh a toxin of a radius that
    // leaves a poison field as it fires, of no delay, which kills its source, dead already; the
    // eighth a seed that only leaves the field; the ninth a pair of fields, which no spawn makes;
    // the tenth the blast on no death, so never; the eleventh the gun past the first level.
    // Its first slow death, on a burn, fires the blast or the gun at its start; its second and
    // third, on an explosion, draw between them, the second firing the blast. A ghost of no body
    // fires the blast too, and so does a reactor, a structure, and a booby trap, of a highlander
    // body, whose sticky bomb deals it past its host's body.
    let module = |tag: &str, weapon: &str, lines: &str| {
        format!(
            "  Behavior = FireWeaponWhenDeadBehavior {tag}\n    DeathWeapon = {weapon}\n{lines}  \
             End\n"
        )
    };
    let objects = [
        "Object Bomber\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
         InitialHealth = 100\n  End\n",
        &module(
            "ModuleTag_02",
            "Blast",
            "    StartsActive = Yes\n    DeathTypes = ALL -CRUSHED\n",
        ),
        &module(
            "ModuleTag_03",
            "Blast",
            "    TriggeredBy = Upgrade_A Upgrade_B\n    RequiresAllTriggers = Yes\n    \
             ConflictsWith = Upgrade_C\n",
        ),
        &module(
            "ModuleTag_04",
            "Blast",
            "    TriggeredBy = Upgrade_A Upgrade_B\n",
        ),
        &module(
            "ModuleTag_05",
            "Blast",
            "    StartsActive = Yes\n    RequiredStatus = IS_CARBOMB\n    ExemptStatus = NONE\n",
        ),
        &module("ModuleTag_06", "Blast", ""),
        &module("ModuleTag_07", "Gun", "    StartsActive = Yes\n"),
        &module("ModuleTag_11", "Toxin", "    StartsActive = Yes\n"),
        &module("ModuleTag_12", "Seed", "    StartsActive = Yes\n"),
        &module("ModuleTag_13", "Pair", "    StartsActive = Yes\n"),
        &module(
            "ModuleTag_14",
            "Blast",
            "    StartsActive = Yes\n    DeathTypes = NONE\n",
        ),
        &module(
            "ModuleTag_15",
            "Gun",
            "    StartsActive = Yes\n    VeterancyLevels = ALL -REGULAR\n",
        ),
        "  Behavior = SlowDeathBehavior ModuleTag_08\n    DeathTypes = NONE +BURNED\n    \
         Weapon = INITIAL Blast\n    Weapon = INITIAL Gun\n  End\n\
           Behavior = SlowDeathBehavior ModuleTag_09\n    DeathTypes = NONE +EXPLODED\n    \
         Weapon = FINAL Blast\n  End\n\
           Behavior = SlowDeathBehavior ModuleTag_10\n    DeathTypes = NONE +EXPLODED\n  End\n\
         End\nObject Ghost\n",
        &module("ModuleTag_01", "Blast", "    StartsActive = Yes\n"),
        "End\nObject Reactor\n  KindOf = STRUCTURE\n  Body = ActiveBody ModuleTag_01\n    \
         MaxHealth = 100\n    InitialHealth = 100\n  End\n",
        &module("ModuleTag_02", "Blast", "    StartsActive = Yes\n"),
        "End\nObject Trap\n  Body = HighlanderBody ModuleTag_01\n    MaxHealth = 1\n    \
         InitialHealth = 1\n  End\n  Behavior = StickyBombUpdate ModuleTag_02\n    \
         GeometryBasedDamageWeapon = Blast\n  End\nEnd\n",
    ]
    .concat();
    let weapons = "Weapon Blast\n  PrimaryDamage = 50\n  PrimaryDamageRadius = 20\n  \
        RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\n  AttackRange = 10\n  \
        DelayBetweenShots = 250\nEnd\n\
        Weapon Gun\n  PrimaryDamage = 5\n  AttackRange = 15\n  DelayBetweenShots = 250\nEnd\n\
        Weapon Toxin\n  PrimaryDamage = 10\n  PrimaryDamageRadius = 5\n  \
        RadiusDamageAffects = ENEMIES SUICIDE\n  AttackRange = 10\n  FireOCL = OCL_Poison\nEnd\n\
        Weapon Seed\n  FireOCL = OCL_Poison\nEnd\n\
        Weapon Pair\n  PrimaryDamage = 10\n  PrimaryDamageRadius = 5\n  AttackRange = 10\n  \
        DelayBetweenShots = 250\n  FireOCL = OCL_Pair\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects, MISSILES]));
    rules.creation_lists.read(MISSILE_LISTS.as_bytes()).unwrap();
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Bomber", "Ghost", "Reactor", "Trap"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let added = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores
            .additions
            .get(&name)
            .map(|added| added.deaths.clone())
    };
    let deaths = (1..=5).map(|at| declared(&format!("bomber_death_{at}")));
    let deaths: Vec<DeclaredName> = deaths.collect();
    assert_eq!(added("Bomber"), Some(deaths));
    assert_eq!(added("Ghost"), None);
    assert_eq!(added("Trap"), Some(vec![declared("trap_death_1")]));
    // The blast is one attack of no slot's test, splashing about its holder, its own unit spared;
    // the toxin another, which fires once, so of a frame's period, 33 ms.
    let ids: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(ids, ["weapon_blast_death", "weapon_toxin_death"]);
    let toxin = &import.actions[&declared("weapon_toxin_death")];
    assert_eq!(
        toxin.attack.rate,
        WeaponValue::Own(ConvertedWeapon::own(33))
    );
    let blast = &import.actions[&declared("weapon_blast_death")];
    assert_eq!(blast.keys.when, None);
    assert_eq!(
        blast.attack.splash,
        SplashData::new(Num::int(20), RelationSet::All.into(), true)
    );
    // Each death action detonates it about its unit: the first on the 20 kinds but `crushed`,
    // the second under the upgrades' tags, the third on a burn alone.
    let table = |id: &str| Toml::write(&import.deaths[&declared(id)]);
    let detonates = "\n\n[[on_resolve]]\nto = \"source\"\n\n[on_resolve.detonate]\n\
                     weapon = \"weapon_blast_death\"\n";
    let kinds: Vec<String> = DeathType::ALL
        .into_iter()
        .filter(|&death| death != DeathType::Crushed)
        .map(|death| format!("\"{}\"", death.kind()))
        .collect();
    assert_eq!(kinds.len(), 20);
    assert_eq!(
        table("bomber_death_1"),
        format!(
            "deaths = [{}]\nkind = \"death\"\ntargeting = \"none\"{detonates}",
            kinds.join(", ")
        )
    );
    assert_eq!(
        table("bomber_death_2"),
        format!(
            "kind = \"death\"\ntargeting = \"none\"\n\
             when = \"all:upgrade_a_held:upgrade_b_held:!upgrade_c_held\"{detonates}"
        )
    );
    // The toxin's detonates it and then spawns the field at its unit, of no player, for 1 s to
    // 2 s, after which it dies; the seed's only spawns it.
    let field = "[[on_resolve]]\nto = \"source\"\n\n[on_resolve.spawn]\ndies = true\nduration_ms = 1000\n\
                 duration_ms_max = 2000\nteam = \"neutral\"\nunit_type = \"poisonfield\"\n";
    assert_eq!(
        table("bomber_death_3"),
        format!(
            "kind = \"death\"\ntargeting = \"none\"\n\n[[on_resolve]]\nto = \"source\"\n\n\
             [on_resolve.detonate]\nweapon = \"weapon_toxin_death\"\n\n{field}"
        )
    );
    assert_eq!(
        table("bomber_death_4"),
        format!("kind = \"death\"\ntargeting = \"none\"\n\n{field}")
    );
    // The reactor's fires but under construction, as `onDie` tests its status.
    assert_eq!(
        table("reactor_death_1"),
        format!("kind = \"death\"\ntargeting = \"none\"\nwhen = \"all:!constructing\"{detonates}")
    );
    assert_eq!(
        table("bomber_death_5"),
        format!("deaths = [\"burned\"]\nkind = \"death\"\ntargeting = \"none\"{detonates}")
    );
    assert_eq!(
        table("trap_death_1"),
        "kind = \"death\"\ntargeting = \"none\"\n\n[[on_resolve]]\nto = \"source\"\n\n\
         [on_resolve.detonate]\npast_host = true\nweapon = \"weapon_blast_death\"\n"
    );
    // The bomber holds each upgrade's tag while it or its player holds the upgrade.
    let bomber = TypeName::new(&ImportName::latin("Bomber")).unwrap();
    let upgrades = stores.additions.get(&bomber).unwrap().upgrades.clone();
    assert_eq!(upgrades.unwrap().0.len(), 3);
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::DeathDraw)),
            ImportLoss::Weapon(Dropped::of("Blast", WeaponDropCause::DeathTriggers)),
            ImportLoss::Weapon(Dropped::of("Blast", WeaponDropCause::DeathCondition)),
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::DeathStrike)),
            ImportLoss::Weapon(Dropped::of("Pair", WeaponDropCause::FireObjects)),
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::DeathCondition)),
            ImportLoss::Weapon(Dropped::of("Blast", WeaponDropCause::DeathChoice)),
            ImportLoss::Weapon(Dropped::of("Blast", WeaponDropCause::DeathHolder)),
        ]
    );
}

#[test]
fn a_projectiles_death_weapons_test_no_upgrade_as_it_holds_none() {
    // A falling bomb, a projectile, fires its blast as it dies though its module conflicts with
    // an upgrade, and never the blast an upgrade makes active, as no projectile holds an upgrade,
    // as Black Napalm's bomb is the plain napalm's; each is a loss, and its type holds no
    // upgrade.
    const BOMB: &str = "Object Bomb\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n  End\n  \
        Behavior = FireWeaponWhenDeadBehavior ModuleTag_02\n    DeathWeapon = Blast\n    \
        StartsActive = Yes\n    ConflictsWith = Upgrade_Black\n  End\n  \
        Behavior = FireWeaponWhenDeadBehavior ModuleTag_03\n    DeathWeapon = Blast\n    \
        TriggeredBy = Upgrade_Black\n  End\nEnd\n";
    let weapons = "Weapon Blast\n  PrimaryDamage = 50\n  PrimaryDamageRadius = 20\n  \
        RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\n  AttackRange = 10\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[BOMB]));
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let bomb = rules.objects.named("Bomb").unwrap();
    let fall = FreeFallData::new(Num::int(64), Num::ONE).unwrap();
    let flight = ProjectileData::new(
        Num::int(64),
        Num::ZERO,
        ProjectileHits::Nothing,
        ProjectileFlightData::Fall(fall),
    )
    .unwrap();
    let mut names = ImportNames::default().into_production();
    let planned = PlannedType::projectile(bomb, flight, &rules).unwrap();
    assert!(names.admit(planned).unwrap().imported.is_projectile());
    let mut names = names.into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let added = stores.additions.get(&TypeName::named("bomb")).unwrap();
    assert_eq!(added.deaths, [declared("bomb_death_1")]);
    assert_eq!(added.upgrades, None);
    let table = Toml::write(&import.deaths[&declared("bomb_death_1")]);
    assert!(!table.contains("when"), "{table}");
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Wounded("Bomb".to_owned()),
            ImportLoss::Weapon(Dropped::of("Blast", WeaponDropCause::DeathUpgrade)),
        ]
    );
}

#[test]
fn a_death_weapons_statuses_are_tests_of_the_tags_that_say_them() {
    // A cycle whose rider change gives a worker's status and weapon set and a terrorist's: its
    // bomb under the terrorist's status, the bomb under a status of no rider of its change, and
    // a mine under a car bomb's, which no tag says; its slow deaths, of every death, one exempt
    // from both riders' statuses and one of the terrorist's, which no unit takes together, each
    // firing a phase weapon; and a trap whose slow death fires the bomb but under construction.
    let body = "  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
                InitialHealth = 100\n  End\n";
    let fires = |tag: &str, weapon: &str, status: &str| {
        format!(
            "  Behavior = FireWeaponWhenDeadBehavior {tag}\n    DeathWeapon = {weapon}\n    \
             StartsActive = Yes\n    RequiredStatus = {status}\n  End\n"
        )
    };
    let objects = [
        &format!("Object Cycle\n{body}"),
        "  Behavior = RiderChangeContain ModuleTag_02\n    \
         Rider1 = Worker RIDER1 WEAPON_RIDER1 STATUS_RIDER1 CycleSet SET_NORMAL\n    \
         Rider5 = Terrorist RIDER5 WEAPON_RIDER5 STATUS_RIDER5 CycleSet SET_SLUGGISH\n  End\n",
        &fires("ModuleTag_03", "Bomb", "STATUS_RIDER5"),
        &fires("ModuleTag_04", "Bomb", "STATUS_RIDER3"),
        &fires("ModuleTag_05", "Mine", "IS_CARBOMB"),
        "  Behavior = SlowDeathBehavior ModuleTag_06\n    \
         ExemptStatus = STATUS_RIDER1 STATUS_RIDER5\n    Weapon = INITIAL Bomb\n  End\n\
           Behavior = SlowDeathBehavior ModuleTag_07\n    RequiredStatus = STATUS_RIDER5\n    \
         Weapon = FINAL Bomb\n  End\nEnd\n",
        &format!("Object Trap\n{body}"),
        "  Behavior = SlowDeathBehavior ModuleTag_02\n    ExemptStatus = UNDER_CONSTRUCTION\n    \
         Weapon = INITIAL Bomb\n  End\nEnd\n",
    ]
    .concat();
    let weapons = "Weapon Bomb\n  PrimaryDamage = 50\n  PrimaryDamageRadius = 20\n  \
        RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\n  AttackRange = 10\n  \
        DelayBetweenShots = 250\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Cycle", "Trap"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let table = |id: &str| Toml::write(&import.deaths[&declared(id)]);
    let tested = |when: &str| {
        format!(
            "kind = \"death\"\ntargeting = \"none\"\nwhen = \"{when}\"\n\n[[on_resolve]]\n\
             to = \"source\"\n\n[on_resolve.detonate]\nweapon = \"weapon_bomb_death\"\n"
        )
    };
    assert_eq!(table("cycle_death_1"), tested("all:set_rider_5"));
    assert_eq!(
        table("cycle_death_2"),
        tested("all:!set_rider_1:!set_rider_5")
    );
    assert_eq!(table("cycle_death_3"), tested("all:set_rider_5"));
    assert!(!import.deaths.contains_key(&declared("cycle_death_4")));
    assert_eq!(table("trap_death_1"), tested("all:!constructing"));
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Weapon(Dropped::of("Bomb", WeaponDropCause::DeathCondition)),
            ImportLoss::Weapon(Dropped::of("Mine", WeaponDropCause::DeathCondition)),
        ]
    );
}

#[test]
fn a_types_pilot_ejections_are_its_death_actions_by_level_or_drop_by_their_cause() {
    // A tank of 100 life ejects its pilot on each death but a crush and a fall, unhijacked and
    // past the first level: a death action for each of the three levels above it; a jeep at
    // every level and status, one of no test; a truck only under a status, which no tag states;
    // a van from a list of no file; and a bus a soldier, who gains no level.
    let body = "  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
                InitialHealth = 100\n  End\n";
    let eject = |name: &str, lines: &str| {
        format!("Object {name}\n{body}  Behavior = EjectPilotDie ModuleTag_02\n{lines}  End\nEnd\n")
    };
    let objects = [
        eject(
            "Tank",
            "    GroundCreationList = OCL_Eject\n    AirCreationList = OCL_Eject\n    \
             DeathTypes = ALL -CRUSHED -SPLATTED\n    ExemptStatus = HIJACKED\n    \
             VeterancyLevels = ALL -REGULAR\n",
        ),
        eject("Jeep", "    GroundCreationList = OCL_Eject\n"),
        eject(
            "Truck",
            "    GroundCreationList = OCL_Eject\n    RequiredStatus = IS_CARBOMB\n",
        ),
        eject("Van", "    GroundCreationList = OCL_Missing\n"),
        eject("Bus", "    GroundCreationList = OCL_Soldier\n"),
        format!("Object Pilot\n{body}  IsTrainable = Yes\nEnd\nObject Soldier\n{body}End\n"),
    ]
    .concat();
    let lists = "ObjectCreationList OCL_Eject\n  CreateObject\n    ObjectNames = Pilot\n    \
                 InheritsVeterancy = Yes\n    Disposition = RANDOM_FORCE\n  End\nEnd\n\
                 ObjectCreationList OCL_Soldier\n  CreateObject\n    ObjectNames = Soldier\n  \
                 End\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.creation_lists.read(lists.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Tank", "Jeep", "Truck", "Van", "Bus", "Pilot", "Soldier"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let added = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores
            .additions
            .get(&name)
            .map(|added| added.deaths.clone())
    };
    let levels = ["veteran", "elite", "heroic"];
    let tank = levels.map(|level| declared(&format!("tank_eject_{level}")));
    assert_eq!(added("Tank"), Some(tank.to_vec()));
    assert_eq!(added("Jeep"), Some(vec![declared("jeep_eject")]));
    for dropped in ["Truck", "Van", "Bus"] {
        assert_eq!(added(dropped), None);
    }
    // Each spawns the pilot where its unit died, at the unit's level on the track of veterancy.
    let table = |id: &str| Toml::write(&import.deaths[&declared(id)]);
    let spawn = "\n\n[[on_resolve]]\nto = \"source\"\n\n[on_resolve.spawn]\n\
                 inherits = \"veterancy\"\nunit_type = \"pilot\"\n";
    let kinds: Vec<String> = DeathType::ALL
        .into_iter()
        .filter(|&death| !matches!(death, DeathType::Crushed | DeathType::Splatted))
        .map(|death| format!("\"{}\"", death.kind()))
        .collect();
    assert_eq!(kinds.len(), 19);
    let tags = ["set_veteran", "set_elite", "set_hero"];
    for (id, tag) in tank.iter().zip(tags) {
        assert_eq!(
            table(id.as_str()),
            format!(
                "deaths = [{}]\nkind = \"death\"\ntargeting = \"none\"\n\
                 when = \"all:{tag}:!hijacked\"{spawn}",
                kinds.join(", ")
            )
        );
    }
    assert_eq!(
        table("jeep_eject"),
        format!("kind = \"death\"\ntargeting = \"none\"{spawn}")
    );
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Eject(Dropped::of("Bus", EjectDropCause::NoPilot)),
            ImportLoss::Eject(Dropped::of("Truck", EjectDropCause::Filtered)),
            ImportLoss::Eject(Dropped::of("Van", EjectDropCause::List)),
        ]
    );
}

#[test]
fn a_buildings_hole_is_its_death_action_unless_a_site_or_it_drops_by_its_cause() {
    // A barracks leaves its hole on each death but a crush, and turns its attacks to it; a shed
    // leaves its hole on every death, of no transfer; a hut's module requires a status, which no
    // tag states; a mill's hole names no object; and a pen's hole gives no unit type, as the
    // import does not make it.
    let expose = |name: &str, hole: &str, lines: &str| {
        format!(
            "Object {name}\n  Body = StructureBody B\n    MaxHealth = 100\n    \
             InitialHealth = 100\n  End\n  Behavior = RebuildHoleExposeDie E\n    \
             HoleName = {hole}\n    HoleMaxHealth = 50\n{lines}  End\nEnd\n"
        )
    };
    let objects = [
        expose("Barracks", "Hole", "    DeathTypes = ALL -CRUSHED\n"),
        expose("Shed", "Hole", "    TransferAttackers = No\n"),
        expose("Hut", "Hole", "    RequiredStatus = SOLD\n"),
        expose("Mill", "Missing", ""),
        expose("Pen", "Hole", ""),
        "Object Hole\n  Body = StructureBody B\n    MaxHealth = 10\n    InitialHealth = 10\n  \
         End\nEnd\n"
            .to_owned(),
    ]
    .concat();
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    let mut names = ImportNames::default();
    for object in [
        "Barracks",
        "Shed",
        "Hut",
        "Mill",
        "Pen",
        "Barracks_Hole",
        "Shed_Hole",
        "Hut_Hole",
    ] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let added = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores
            .additions
            .get(&name)
            .map(|added| added.deaths.clone())
    };
    assert_eq!(added("Barracks"), Some(vec![declared("barracks_hole")]));
    assert_eq!(added("Shed"), Some(vec![declared("shed_hole")]));
    for dropped in ["Hut", "Mill", "Pen"] {
        assert_eq!(added(dropped), None, "{dropped}");
    }
    // Each spawns its hole at its unit's place and facing, of no site.
    let table = |id: &str| Toml::write(&import.deaths[&declared(id)]);
    let spawn = |hole: &str| {
        format!(
            "\n\n[[on_resolve]]\nto = \"source\"\n\n[on_resolve.spawn]\n\
             turned = true\nunit_type = \"{hole}\"\n"
        )
    };
    let kinds: Vec<String> = DeathType::ALL
        .into_iter()
        .filter(|&death| death != DeathType::Crushed)
        .map(|death| format!("\"{}\"", death.kind()))
        .collect();
    assert_eq!(kinds.len(), 20);
    assert_eq!(
        table("barracks_hole"),
        format!(
            "deaths = [{}]\nkind = \"death\"\ntargeting = \"none\"\nwhen = \"all:!constructing\"{}",
            kinds.join(", "),
            spawn("barracks_hole")
        )
    );
    assert_eq!(
        table("shed_hole"),
        format!(
            "kind = \"death\"\ntargeting = \"none\"\nwhen = \"all:!constructing\"{}",
            spawn("shed_hole")
        )
    );
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Hole(Dropped::of("Barracks", HoleDropCause::Attackers)),
            ImportLoss::Hole(Dropped::of("Hut", HoleDropCause::Narrowed)),
            ImportLoss::Hole(Dropped::of("Mill", HoleDropCause::NoHole)),
            ImportLoss::Hole(Dropped::of("Pen", HoleDropCause::NoHole)),
        ]
    );
}

#[test]
fn a_types_point_defense_modules_are_its_defenses_or_drop_by_their_cause() {
    // A tank of 100 life whose first module fires a laser at a missile first, else at infantry,
    // scanning each 500 ms, 15 frames, within 120, its velocity's prediction read as nothing;
    // whose second fires a gun of a speed, whose hit waits; whose third takes a mine, a kind the
    // import does not read; whose fourth fires a laser that hits no ground; and whose fifth
    // names no weapon. A ghost of no body fires the laser too. A demo trap of 100 life, made in
    // its proximity mode, whose panel switches to its detonation, scans each frame within 40 for
    // an enemy on the ground, ignoring projectiles and unattackables, as its switch holds its
    // proximity slot; a bare one of no switch scans always; one made in its manual mode of no
    // switch never scans; one whose friends stop it drops.
    let trap = |name: &str, lines: &str| {
        format!(
            "Object {name}\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
             InitialHealth = 100\n  End\n  Behavior = DemoTrapUpdate ModuleTag_02\n    \
             DetonationWeaponSlot = PRIMARY\n    ProximityModeWeaponSlot = SECONDARY\n    \
             ManualModeWeaponSlot = TERTIARY\n    TriggerDetonationRange = 40.0\n    \
             IgnoreTargetTypes = PROJECTILE UNATTACKABLE\n{lines}  End\nEnd\n"
        )
    };
    let friends = "    AutoDetonationWithFriendsInvolved = Yes\n";
    let proximity = format!("    DefaultProximityMode = Yes\n{friends}");
    let traps = [
        trap("Trap", &proximity).replace("Object Trap\n", "Object Trap\n  CommandSet = TrapSet\n"),
        trap("Bare", &proximity),
        trap("Manual", friends),
        trap("Friendly", "    DefaultProximityMode = Yes\n"),
    ]
    .concat();
    let defense = |tag: &str, weapon: &str, kinds: &str| {
        format!(
            "  Behavior = PointDefenseLaserUpdate {tag}\n    WeaponTemplate = {weapon}\n    \
             PrimaryTargetTypes = {kinds}\n    ScanRate = 500\n    ScanRange = 120.0\n  End\n"
        )
    };
    let objects = [
        "Object Tank\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
         InitialHealth = 100\n  End\n  Behavior = PointDefenseLaserUpdate ModuleTag_02\n    \
         WeaponTemplate = Laser\n    PrimaryTargetTypes = BALLISTIC_MISSILE SMALL_MISSILE\n    \
         SecondaryTargetTypes = INFANTRY\n    ScanRate = 500\n    ScanRange = 120.0\n    \
         PredictTargetVelocityFactor = 3.0\n  End\n",
        &defense("ModuleTag_03", "Gun", "SMALL_MISSILE"),
        &defense("ModuleTag_04", "Laser", "HULK"),
        &defense("ModuleTag_05", "Skyward", "SMALL_MISSILE"),
        "  Behavior = PointDefenseLaserUpdate ModuleTag_06\n  End\nEnd\nObject Ghost\n",
        &defense("ModuleTag_01", "Laser", "SMALL_MISSILE"),
        "End\n",
        &traps,
    ]
    .concat();
    let weapons = "Weapon Laser\n  PrimaryDamage = 100\n  AttackRange = 65\n  \
        DelayBetweenShots = 1000\n  AntiSmallMissile = Yes\n  LaserName = Beam\n  \
        LaserBoneName = LazerSpot01\nEnd\n\
        Weapon Gun\n  PrimaryDamage = 5\n  AttackRange = 65\n  WeaponSpeed = 100\n  \
        DelayBetweenShots = 250\n  AntiSmallMissile = Yes\nEnd\n\
        Weapon Skyward\n  PrimaryDamage = 5\n  AttackRange = 65\n  AntiGround = No\n  \
        AntiAirborneVehicle = Yes\n  DelayBetweenShots = 250\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let sets = "CommandSet TrapSet\n 1 = Command_Blow\nEnd\n";
    rules.sets.read(sets.as_bytes()).unwrap();
    let buttons =
        "CommandButton Command_Blow\n Command = SWITCH_WEAPON\n WeaponSlot = PRIMARY\nEnd\n";
    rules.buttons.read(buttons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Tank", "Ghost", "Trap", "Bare", "Manual", "Friendly"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let defenses = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores
            .additions
            .get(&name)
            .map(|added| added.defenses.clone())
    };
    let filters = |filters: &[&str]| -> Vec<FilterData> {
        filters
            .iter()
            .map(|text| FilterData::parse(text).unwrap())
            .collect()
    };
    assert_eq!(
        defenses("Tank"),
        Some(vec![DefenseData {
            weapon: declared("weapon_laser_defense"),
            targets: vec![
                filters(&[
                    "enemies:projectile:small_missile",
                    "enemies:projectile:ballistic_missile"
                ]),
                filters(&["enemies:infantry"]),
            ],
            scan_ms: 500,
            scan_range: Num::int(120),
        }])
    );
    assert_eq!(defenses("Ghost"), None);
    let proximity = |name: &str| DefenseData {
        weapon: declared(&format!("{name}_proximity")),
        targets: vec![filters(&["enemies:!air_target"])],
        scan_ms: 0,
        scan_range: Num::int(40),
    };
    assert_eq!(defenses("Trap"), Some(vec![proximity("trap")]));
    assert_eq!(defenses("Bare"), Some(vec![proximity("bare")]));
    assert_eq!(defenses("Manual"), None);
    assert_eq!(defenses("Friendly"), None);
    // A trap's attack, within 40, deals none and spends its unit, once, so each frame; the
    // switched one's while its unit holds neither the detonation's lock nor the manual mode's.
    let trap = Toml::write(&import.actions[&declared("trap_proximity")].table());
    assert_eq!(
        trap,
        "amount = 0\ndamage_kind = \"unresistable\"\nkind = \"attack\"\nperiod_ms = 33\n\
         range = \"40\"\nsuicide = \"999999\"\ntargeting = \"enemies:!air_target\"\n\
         when = \"all:!weapon_lock_primary:!weapon_lock_tertiary\"\n"
    );
    let bare = &import.actions[&declared("bare_proximity")];
    assert_eq!(bare.keys.when, None);
    // The laser is an attack of no slot's test that hits at once.
    let ids: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(
        ids,
        ["bare_proximity", "trap_proximity", "weapon_laser_defense"]
    );
    let laser = &import.actions[&declared("weapon_laser_defense")];
    assert_eq!(laser.keys.when, None);
    assert_eq!(laser.attack.speed, None);
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Weapon(Dropped::of("Friendly", WeaponDropCause::DemoTrap)),
            ImportLoss::Weapon(Dropped::of("Laser", WeaponDropCause::PulseHolder)),
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::DefenseStrike)),
            ImportLoss::Weapon(Dropped::of("Laser", WeaponDropCause::DefenseTargets)),
            ImportLoss::Weapon(Dropped::of("Skyward", WeaponDropCause::DefenseTargets)),
        ]
    );
    // The tank's look holds its defense's group after its slots', of none, and its laser's bone,
    // in the case of a model's nodes, at the first model of each state that it draws at no bone:
    // the second of a state that draws a turret at a bone first; none of a state of no model.
    let path = |name: &str| PackagePath::parse(&format!("client/models/{name}.glb")).unwrap();
    let model = |name: &str, bone: Option<&str>| ClientModel {
        model: path(name),
        scale: ModelScale::ONE,
        hide: Vec::new(),
        top: None,
        upgrades: Vec::new(),
        rounds: Vec::new(),
        stock: Vec::new(),
        bone: bone.map(str::to_owned),
    };
    let draws = vec![
        LookDraw::still(vec![
            model("turret", Some("firepoint01")),
            model("tank", None),
        ]),
        LookDraw::still(Vec::new()),
    ];
    let mut looks = BTreeMap::from([(declared("tank"), ClientUnit::new(draws))]);
    import.complete_looks(&stores.additions, &mut looks);
    let look = &looks[&declared("tank")];
    assert_eq!(look.weapons, [vec![declared("weapon_laser_defense")]]);
    let barrel = FireBone {
        slot: 0,
        model: 1,
        barrels: vec![FireBarrel {
            bone: Some("lazerspot01".to_owned()),
            flash: None,
        }],
    };
    assert_eq!(look.draws[0].states()[0].fire_bones, [barrel]);
    assert_eq!(look.draws[1].states()[0].fire_bones, []);
}

#[test]
fn a_minefields_mines_are_its_types_mine_or_drop_by_their_cause() {
    // A minefield of 100 life and a body of radius 30 of 8 mines that its enemies and neutrals set
    // off once until they move 5, but a worker, which grows its mines back and drains 3.33 % a
    // second once orphaned: its blast's speed of 99,999 crosses its 30 within a frame, 30 · 30 /
    // 99,999 < 1, so it strikes at once. One that workers set off too, and its enemies alone, of
    // the defaults otherwise: one mine, a move of 1, and none back. One that grows them back and
    // goes on as its maker dies, which drains nothing. One whose blast's speed of 100 crosses its
    // body in 9 frames; one its allies set off with its enemies, which no set says; and a ghost of
    // no body.
    let field = |name: &str, lines: &str| {
        format!(
            "Object {name}\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
             InitialHealth = 100\n  End\n  Behavior = MinefieldBehavior ModuleTag_02\n{lines}  \
             End\n  Geometry = CYLINDER\n  GeometryMajorRadius = 30.0\nEnd\n"
        )
    };
    let objects = [
        field(
            "Mine",
            "    DetonationWeapon = Blast\n    DetonatedBy = ENEMIES NEUTRAL\n    \
             NumVirtualMines = 8\n    RepeatDetonateMoveThresh = 5.0\n    Regenerates = Yes\n    \
             DegenPercentPerSecondAfterCreatorDies = 3.33%\n",
        ),
        field(
            "Kept",
            "    DetonationWeapon = Blast\n    DetonatedBy = ENEMIES\n    Regenerates = Yes\n    \
             StopsRegenAfterCreatorDies = No\n",
        ),
        field(
            "Workers",
            "    DetonationWeapon = Blast\n    DetonatedBy = ENEMIES\n    WorkersDetonate = Yes\n",
        ),
        field("Slow", "    DetonationWeapon = Lob\n"),
        field("Allied", "    DetonationWeapon = Blast\n    DetonatedBy = ALLIES ENEMIES\n"),
        "Object Ghost\n  Behavior = MinefieldBehavior ModuleTag_01\n    DetonationWeapon = Blast\n  \
         End\nEnd\n"
            .to_owned(),
    ]
    .concat();
    let weapons = "Weapon Blast\n  PrimaryDamage = 100\n  PrimaryDamageRadius = 3\n  \
        RadiusDamageAffects = ENEMIES NEUTRALS\n  WeaponSpeed = 99999\nEnd\n\
        Weapon Lob\n  PrimaryDamage = 100\n  PrimaryDamageRadius = 3\n  WeaponSpeed = 100\nEnd\n";
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Mine", "Kept", "Workers", "Slow", "Allied", "Ghost"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let mine = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores.additions.get(&name)?.mine.clone()
    };
    let toucher = |relations, tags: &[&str]| FilterData {
        relations,
        tags: ["structure"]
            .iter()
            .chain(tags)
            .map(|tag| FilterTag {
                name: declared(tag),
                negated: true,
            })
            .collect(),
    };
    let unresistable = DamageType::Unresistable.kind();
    assert_eq!(
        mine("Mine"),
        Some(MineData {
            weapon: declared("weapon_blast_mine"),
            touchers: vec![
                toucher(RelationSet::Enemies, &["infantry"]),
                toucher(RelationSet::Enemies, &["dozer"]),
            ],
            count: NonZeroU16::new(8).unwrap(),
            moved: Num::int(5),
            spend: unresistable.clone(),
            least: Some(game_float::to_num(0.1).unwrap()),
            drain: Some(game_float::to_num(0.0333).unwrap()),
        })
    );
    assert_eq!(
        mine("Kept"),
        Some(MineData {
            weapon: declared("weapon_blast_mine"),
            touchers: vec![
                toucher(RelationSet::Hostiles, &["infantry"]),
                toucher(RelationSet::Hostiles, &["dozer"]),
            ],
            count: NonZeroU16::MIN,
            moved: Num::ONE,
            spend: unresistable.clone(),
            least: Some(game_float::to_num(0.1).unwrap()),
            drain: None,
        })
    );
    assert_eq!(
        mine("Workers"),
        Some(MineData {
            weapon: declared("weapon_blast_mine"),
            touchers: vec![toucher(RelationSet::Hostiles, &[])],
            count: NonZeroU16::MIN,
            moved: Num::ONE,
            spend: unresistable,
            least: None,
            drain: None,
        })
    );
    for dropped in ["Slow", "Allied", "Ghost"] {
        assert_eq!(mine(dropped), None, "{dropped}");
    }
    // Its blast is one attack of no speed, splashing about where it goes off.
    let ids: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(ids, ["weapon_blast_mine"]);
    let blast = &import.actions[&declared("weapon_blast_mine")];
    assert_eq!(blast.attack.speed, None);
    assert_eq!(
        blast.attack.splash,
        SplashData::new(Num::int(3), RelationSet::Enemies.into(), true)
    );
    // A disarm of `AntiGround = No` reaches the mines and the demo traps alone, deals nothing
    // and disarms what it hits; one of `AntiGround`, or of a radius, would take out what else it
    // reaches, which the original's leaves whole, and one of no anti flag reaches nothing.
    let disarms = "Weapon Disarm\n  PrimaryDamage = 1\n  AttackRange = 5\n  DamageType = DISARM\n  \
        DelayBetweenShots = 1000\n  AntiGround = No\n  AntiMine = Yes\nEnd\n\
        Weapon Sweep\n  PrimaryDamage = 1\n  AttackRange = 5\n  DamageType = DISARM\n  \
        DelayBetweenShots = 1000\n  AntiMine = Yes\nEnd\n\
        Weapon Wide\n  PrimaryDamage = 1\n  PrimaryDamageRadius = 3\n  AttackRange = 5\n  \
        DamageType = DISARM\n  DelayBetweenShots = 1000\n  AntiGround = No\n  AntiMine = Yes\nEnd\n\
        Weapon Spade\n  PrimaryDamage = 1\n  AttackRange = 5\n  DamageType = DISARM\n  \
        DelayBetweenShots = 1000\n  AntiGround = No\nEnd\n";
    let mut ini = WeaponIni::default();
    ini.read(disarms.as_bytes()).unwrap();
    let disarm = converted(&ini, &rules, "Disarm").unwrap().weapon;
    let table = Toml::write(&disarm.table());
    assert!(table.contains("amount = \"0\"\ndamage_bonus"), "{table}");
    assert_eq!(
        &table[table.find("targeting").unwrap()..],
        "targeting = [\"enemies:mine\", \"enemies:demo_trap\"]\n\n[[on_hit]]\n\n[on_hit.disarm]\n"
    );
    for wide in ["Sweep", "Wide"] {
        let dropped = converted(&ini, &rules, wide).err();
        assert_eq!(dropped, Some(WeaponDropCause::Disarm), "{wide}");
    }
    assert_eq!(
        converted(&ini, &rules, "Spade").err(),
        Some(WeaponDropCause::NoTarget)
    );
    assert_eq!(
        stores.losses.finish(),
        [
            ImportLoss::Weapon(Dropped::of("Allied", WeaponDropCause::Minefield)),
            ImportLoss::Weapon(Dropped::of("Ghost", WeaponDropCause::PulseHolder)),
            ImportLoss::Weapon(Dropped::of("Slow", WeaponDropCause::Minefield)),
        ]
    );
}

#[test]
fn a_flammable_object_answers_flame_with_its_burning_and_a_tree_burns_out() {
    const HUT: &str = "aflame_5_500_5000_0_spread_33_33_12p5";
    const TREE: &str = "aflame_0_0_3500_2500_spread_1000_2000_50";
    // A hut of the defaults, a limit of 20 that is whole again after 2,000 ms, 60 frames, burning
    // 5,000 ms and taking 5 each 500 ms, 15 frames; a tree of a limit of 2 and no window, burning
    // 3,500 ms, of no damage, burned after 2,500 ms; a shed burning and burned alike, of a damage
    // too; a rock that burns for no time; a ghost of no body; and a coal of a time no frame
    // counts. The tree's burning spreads within 50 each 1,000 to 2,000 ms, 30 to 60 frames; the
    // hut's within 12.5 each 0 to 10 ms, a frame each at the least; the shed's spreads by its
    // embers alone, of no range.
    let flammable = |name: &str, body: bool, lines: &str, spread: Option<(&str, &str, &str)>| {
        let body = if body {
            "  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    InitialHealth = 100\n  End\n"
        } else {
            ""
        };
        let spread = spread.map_or_else(String::new, |(range, least, most)| {
            format!(
                "  Behavior = FireSpreadUpdate ModuleTag_03\n    OCLEmbers = OCL_BurningEmbers\n    \
                 MinSpreadDelay = {least}\n    MaxSpreadDelay = {most}\n    \
                 SpreadTryRange = {range}\n  End\n"
            )
        });
        format!(
            "Object {name}\n{body}  Behavior = FlammableUpdate ModuleTag_02\n{lines}  End\n{spread}End\n"
        )
    };
    let objects = [
        flammable(
            "Hut",
            true,
            "    AflameDuration = 5000\n    AflameDamageAmount = 5\n    AflameDamageDelay = 500\n",
            Some(("12.5", "0", "10")),
        ),
        flammable(
            "Tree",
            true,
            "    FlameDamageLimit = 2\n    FlameDamageExpiration = 0\n    AflameDuration = 3500\n    \
             BurnedDelay = 2500\n",
            Some(("50", "1000", "2000")),
        ),
        flammable(
            "Shed",
            true,
            "    AflameDuration = 5000\n    AflameDamageAmount = 3\n    AflameDamageDelay = 500\n    \
             BurnedDelay = 2500\n",
            Some(("0", "1000", "2000")),
        ),
        flammable("Rock", true, "    FlameDamageLimit = 5\n", None),
        flammable("Ghost", false, "    AflameDuration = 5000\n", None),
        flammable("Coal", true, "    AflameDuration = -1\n", None),
    ];
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&objects));
    let mut names = ImportNames::default();
    for object in ["Hut", "Tree", "Shed", "Rock", "Ghost", "Coal"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let responses = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        (stores.additions.get(&name)).map(|added| added.responses.clone())
    };
    let response = |limit: i64, window_ms, modifiers: &[&str]| ResponseData {
        kinds: vec![declared("flame"), declared("particle_beam")],
        limit: Num::int(limit),
        window_ms,
        modifiers: modifiers.iter().map(|name| declared(name)).collect(),
        spent_by: Vec::new(),
    };
    assert_eq!(responses("Hut"), Some(vec![response(20, 2000, &[HUT])]));
    // The tree, which its burning's interval burns out, answers no more once burned.
    assert_eq!(
        responses("Tree"),
        Some(vec![ResponseData {
            spent_by: vec![declared("burned")],
            ..response(2, 0, &[TREE])
        }])
    );
    // The shed's burning casts its damage, so its burned comes at once.
    assert_eq!(
        responses("Shed"),
        Some(vec![response(
            20,
            2000,
            &["aflame_3_500_5000_2500", "burned"]
        )])
    );
    for name in ["Rock", "Ghost", "Coal"] {
        assert_eq!(responses(name), None, "{name}");
    }
    // The hut's burning gives `aflame` for 5,000 ms, its interval of 500 casting `burn_5`; the
    // tree's, of no damage, casts `burn_out` once, 2,500 ms in.
    // Each burning that spreads starts its spread's timer as it starts.
    let ms = |ms: i64| Some(Number::from(ms));
    let aflame = |interval_ms: i64, action: &str, spread: Option<&str>| ImportedModifier {
        duration_ms: ms(if action == "burn_out" { 3500 } else { 5000 }),
        interval_ms: ms(interval_ms),
        interval_action: Some(declared(action)),
        start_action: spread.map(|spread| declared(&format!("{spread}_start"))),
        tags: vec![declared("aflame")],
        ..ImportedModifier::default()
    };
    let modifiers = &stores.modifiers;
    assert_eq!(
        *modifiers.of(HUT),
        aflame(500, "burn_5", Some("spread_33_33_12p5"))
    );
    assert_eq!(
        *modifiers.of(TREE),
        aflame(2500, "burn_out", Some("spread_1000_2000_50"))
    );
    assert_eq!(
        *modifiers.of("aflame_3_500_5000_2500"),
        aflame(500, "burn_3", None)
    );
    // A spread's timer runs its try as it runs out.
    for spread in ["spread_33_33_12p5", "spread_1000_2000_50"] {
        let timer = ImportedModifier {
            expire_action: Some(declared(&format!("{spread}_try"))),
            ..ImportedModifier::default()
        };
        assert_eq!(*modifiers.of(spread), timer, "{spread}");
    }
    assert_eq!(
        *modifiers.of("burned"),
        ImportedModifier::tagged(&declared("burned"))
    );
    // `burn_5` deals 5 of `FLAME` at the burning unit, which kills by `BURNED`, and `burn_out`
    // burns it out.
    let actions: Vec<(&str, String)> = (import.modifier_actions.iter())
        .map(|(id, table)| (id.as_str(), Toml::write(table)))
        .collect();
    let at_unit = "kind = \"interval\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n";
    let burn = |amount| {
        format!(
            "{at_unit}[on_resolve.damage]\namount = {amount}\ndeath = \"burned\"\n\
             kind = \"flame\"\n"
        )
    };
    // A spread's start sets its timer of a drawn time; its try, while its unit is aflame, sets
    // off the flame response of the nearest unit of `flammable`, neither aflame nor burned, within
    // its reach, and sets its timer again.
    let at_start = "kind = \"start\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n";
    let timer = |table: &str, least: &str, most: &str, name: &str| {
        format!(
            "[{table}.modifier]\nduration_ms = {least}\nduration_ms_max = {most}\n\
             id = \"spread_{least}_{most}_{name}\"\n"
        )
    };
    let start = |least, most, name| format!("{at_start}{}", timer("on_resolve", least, most, name));
    let try_spread = |least, most, name, reach| {
        format!(
            "{at_start}[[on_resolve.first]]\nwhen = \"all:aflame\"\n\n[[on_resolve.first.then]]\n\n\
             [on_resolve.first.then.nearest]\naffects = \"all:flammable:!aflame:!burned\"\n\
             reach = \"{reach}\"\n\n[[on_resolve.first.then.nearest.then]]\n\n\
             [on_resolve.first.then.nearest.then.respond]\nkind = \"flame\"\n\n\
             [[on_resolve.first.then]]\n\n{}",
            timer("on_resolve.first.then", least, most, name)
        )
    };
    assert_eq!(
        actions,
        [
            ("burn_3", burn(3)),
            ("burn_5", burn(5)),
            (
                "burn_out",
                format!("{at_unit}[on_resolve.modifier]\nid = \"burned\"\n")
            ),
            ("spread_1000_2000_50_start", start("1000", "2000", "50")),
            (
                "spread_1000_2000_50_try",
                try_spread("1000", "2000", "50", "50")
            ),
            ("spread_33_33_12p5_start", start("33", "33", "12p5")),
            (
                "spread_33_33_12p5_try",
                try_spread("33", "33", "12p5", "12.5")
            ),
        ]
    );
    assert_eq!(
        stores.losses.finish(),
        [ImportLoss::Unflammable("Coal".to_owned())]
    );
}

#[test]
fn a_burning_object_sets_off_its_touch_weapon_about_what_its_body_reaches_or_drops_it() {
    // A tree of a cylinder of radius 6 burns and fires its scorch, a splash of 5 within 2, at
    // what touches it while it burns: its aura of 6 about its center, sparing itself and what
    // flies, gives what it reaches a modifier whose interval of one frame, 1,000 / 30 = 33.3 ms, 33 whole, sets off
    // the scorch about it. A bush of the default sphere, of radius 1, touches the same scorch
    // within 1. A crate fires once ever, a stump under no status, a rock never burns, a shed is a
    // box, and a post's gun has no splash: each drops its weapon.
    let object = |name: &str, flammable: bool, geometry: &str, collide: &str| {
        let flammable = if flammable {
            "  Behavior = FlammableUpdate ModuleTag_02
    AflameDuration = 5000
  End
"
        } else {
            ""
        };
        format!(
            "Object {name}
  Body = ActiveBody ModuleTag_01
    MaxHealth = 100
    \
             InitialHealth = 100
  End
{flammable}  Behavior = FireWeaponCollide ModuleTag_03
\
             {collide}  End
{geometry}End
"
        )
    };
    let cylinder = "  Geometry = CYLINDER\n  GeometryMajorRadius = 6.0\n  GeometryHeight = 9\n";
    let scorch = "    CollideWeapon = Scorch\n    RequiredStatus = AFLAME\n";
    let objects = [
        object("Tree", true, cylinder, scorch),
        object("Bush", true, "", scorch),
        object(
            "Crate",
            true,
            cylinder,
            &format!("{scorch}    FireOnce = Yes\n"),
        ),
        object("Stump", true, cylinder, "    CollideWeapon = Scorch\n"),
        object("Rock", false, cylinder, scorch),
        object(
            "Shed",
            true,
            "  Geometry = BOX\n  GeometryMajorRadius = 6.0\n  GeometryMinorRadius = 6.0\n",
            scorch,
        ),
        object(
            "Post",
            true,
            cylinder,
            "    CollideWeapon = Gun\n    RequiredStatus = AFLAME\n",
        ),
    ]
    .concat();
    let weapons = "Weapon Scorch\n  PrimaryDamage = 5\n  PrimaryDamageRadius = 2\n  \
        DamageType = FLAME\n  RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\n  AttackRange = 100\n  \
        ClipSize = 1\nEnd\n\
        Weapon Gun\n  PrimaryDamage = 5\n  AttackRange = 15\n  DelayBetweenShots = 250\nEnd\n";
    let mut files = ObjectFiles::default();
    files.read(objects.as_bytes()).unwrap();
    let mut ini = WeaponIni::default();
    ini.read(weapons.as_bytes()).unwrap();
    let mut rules = ZeroHourRules::of_objects(files.finish());
    rules.weapons = ini;
    let mut names = ImportNames::default();
    let typed = ["Tree", "Bush", "Crate", "Stump", "Rock", "Shed", "Post"];
    for object in typed {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let upgrades = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores.additions.get(&name)?.upgrades.clone()
    };
    let entry = |modifier: &str| UpgradeData {
        triggers: Vec::new(),
        all: false,
        sources: NonZeroU32::MIN,
        conflicts: Vec::new(),
        when: Some(TagFilterData::new([FilterTag {
            name: declared("aflame"),
            negated: false,
        }])),
        below: None,
        stays: false,
        modifier: declared(modifier),
    };
    assert_eq!(
        upgrades("Tree").map(|upgrades| upgrades.0),
        Some(vec![entry("weapon_scorch_touch_6")])
    );
    assert_eq!(
        upgrades("Bush").map(|upgrades| upgrades.0),
        Some(vec![entry("weapon_scorch_touch_1")])
    );
    for name in ["Crate", "Stump", "Rock", "Shed", "Post"] {
        assert_eq!(upgrades(name), None, "{name}");
    }
    let aura = |radius: i64| ImportedModifier {
        aura: Some(ImportedAura {
            radius: Number::from(Num::int(radius)),
            affects: FilterData::parse("all:!air_target").unwrap(),
            spares_source: true,
            modifier: declared("weapon_scorch_touch_scorched"),
        }),
        ..ImportedModifier::default()
    };
    let modifiers = &stores.modifiers;
    assert_eq!(*modifiers.of("weapon_scorch_touch_6"), aura(6));
    assert_eq!(*modifiers.of("weapon_scorch_touch_1"), aura(1));
    assert_eq!(
        *modifiers.of("weapon_scorch_touch_scorched"),
        ImportedModifier {
            interval_ms: Some(Number::from(33)),
            interval_action: Some(declared("weapon_scorch_touch_scorch")),
            ..ImportedModifier::default()
        }
    );
    let scorch = import
        .modifier_actions
        .get(&declared("weapon_scorch_touch_scorch"));
    assert_eq!(
        scorch.map(Toml::write).as_deref(),
        Some(
            "kind = \"interval\"\ntargeting = \"all\"\n\n[[on_resolve]]\n\n\
             [on_resolve.detonate]\nweapon = \"weapon_scorch_touch\"\n"
        )
    );
    // The scorch splashes within 2 about what it touches, sparing the tree, of no `SELF`.
    let attack = &import.actions[&declared("weapon_scorch_touch")].attack;
    assert_eq!(
        attack.splash,
        SplashData::new(Num::int(2), RelationSet::All.into(), true)
    );
    assert_eq!(
        stores.losses.finish(),
        // Each loss once, by its types' order: the crate's, the stump's and the rock's alike.
        [
            ImportLoss::Weapon(Dropped::of("Scorch", WeaponDropCause::TouchStatus)),
            ImportLoss::Weapon(Dropped::of("Gun", WeaponDropCause::TouchStrike)),
            ImportLoss::Weapon(Dropped::of("Scorch", WeaponDropCause::TouchShape)),
        ]
    );
}

#[test]
fn a_neutron_blast_goes_off_where_its_mine_places_it_and_where_its_shell_dies() {
    // The EMP mine's weapon places its blast object, of no flight, which dies at once 100 over
    // the ground and sets off its blast of 20 m, of no ally and nothing airborne: the mine fires
    // that blast, a splash of no damage whose hit clears every rider, kills infantry and a
    // vehicle that jumps cliffs and is no drone, and leaves every other vehicle no drone and not
    // unmanned yet to the neutral team, unmanned. The dud's object dies only as it falls, which
    // a placed one never does, so the dud's weapon flies nothing and drops. The neutron gun's
    // shell dies as it detonates, so its end sets off its blast of 70 m, of its allies too; the
    // plain gun's shell, destroyed as it detonates, sets off none (09-zero-hour.md, The neutron
    // blast is a detonation of cases).
    let field = |name: &str, weapon: &str| {
        format!(
            "Object {name}\n  Body = ActiveBody ModuleTag_01\n    MaxHealth = 100\n    \
             InitialHealth = 100\n  End\n  Behavior = MinefieldBehavior ModuleTag_02\n    \
             DetonationWeapon = {weapon}\n    DetonatedBy = ENEMIES NEUTRAL\n  End\n  \
             Geometry = CYLINDER\n  GeometryMajorRadius = 30.0\nEnd\n"
        )
    };
    let placed = |name: &str, falling: &str| {
        format!(
            "Object {name}\n  Behavior = HeightDieUpdate ModuleTag_01\n    TargetHeight = 100\n    \
             OnlyWhenMovingDown = {falling}\n  End\n  Behavior = NeutronBlastBehavior ModuleTag_02\n    \
             BlastRadius = 20\n    AffectAirborne = No\n    AffectAllies = No\n  End\nEnd\n"
        )
    };
    let shell = |name: &str, kills: &str| {
        format!(
            "Object {name}\n  Behavior = DumbProjectileBehavior ModuleTag_01\n    \
             DetonateCallsKill = {kills}\n  End\n  Behavior = NeutronBlastBehavior ModuleTag_02\n    \
             BlastRadius = 70\n    AffectAirborne = No\n  End\nEnd\n"
        )
    };
    let objects = [
        field("EmpMine", "NeutronMine"),
        field("Dud", "Fizzle"),
        placed("BlastObject", "No"),
        placed("Floater", "Yes"),
        shell("NeutronShell", "Yes"),
        shell("PlainShell", "No"),
    ]
    .concat();
    let weapon = |name: &str, object: &str| {
        format!(
            "Weapon {name}\n  PrimaryDamage = 1\n  PrimaryDamageRadius = 10\n  AttackRange = 350\n  \
             WeaponSpeed = 0.01\n  ProjectileObject = {object}\n  DelayBetweenShots = 10000\nEnd\n"
        )
    };
    let weapons = [
        weapon("NeutronMine", "BlastObject"),
        weapon("Fizzle", "Floater"),
        weapon("NeutronGun", "NeutronShell"),
        weapon("PlainGun", "PlainShell"),
    ]
    .concat();
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["EmpMine", "Dud"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut stores = Stores::default();
    let mut names = names.into_production().into_projectiles();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let mine = |name: &str| {
        let name = TypeName::new(&ImportName::latin(name)).unwrap();
        stores.additions.get(&name)?.mine.clone()
    };
    let blast = declared("blastobject_blast");
    assert_eq!(mine("EmpMine").map(|mine| mine.weapon), Some(blast.clone()));
    assert_eq!(mine("Dud"), None);
    let ids: Vec<&str> = import.actions.keys().map(DeclaredName::as_str).collect();
    assert_eq!(ids, ["blastobject_blast"]);
    let table = Toml::write(&import.actions[&blast].table());
    let expected = "amount = 0\ndamage_kind = \"unresistable\"\nkind = \"attack\"\n\
        period_ms = 33\nrange = \"0\"\ntargeting = \"all\"\n\n\
        [[on_hit]]\n\n[on_hit.clear]\n\n[[on_hit]]\n\n[[on_hit.first]]\nwhen = \"all:infantry\"\n\n\
        [[on_hit.first.then]]\n\n[on_hit.first.then.kill]\n\n\
        [[on_hit.first]]\nwhen = \"all:vehicle:!drone:cliff_jumper\"\n\n\
        [[on_hit.first.then]]\n\n[on_hit.first.then.kill]\n\n\
        [[on_hit.first]]\nwhen = \"all:vehicle:!drone:!unmanned\"\n\n\
        [[on_hit.first.then]]\n\n[on_hit.first.then.capture]\nteam = \"neutral\"\n\n\
        [[on_hit.first.then]]\n\n[on_hit.first.then.modifier]\nid = \"unmanned\"\n\n\
        [splash]\naffects = \"enemies:!aircraft:!air_target\"\nradius = \"20\"\n\
        spares_source = false\n";
    assert_eq!(table, expected);
    assert_eq!(
        stores.losses.finish(),
        [ImportLoss::Weapon(Dropped::of(
            "Dud",
            WeaponDropCause::NoFlight
        ))]
    );
    let mut ini = WeaponIni::default();
    ini.read(weapons.as_bytes()).unwrap();
    let gun = converted(&ini, &rules, "NeutronGun").unwrap();
    let shell_blast = gun.blast.unwrap();
    assert_eq!(shell_blast.id, declared("neutronshell_blast"));
    assert_eq!(gun.weapon.detonates, Some(shell_blast.id.clone()));
    let tag = |name: &str| FilterTag {
        name: declared(name),
        negated: true,
    };
    let affects = FilterData {
        relations: RelationSet::All,
        tags: vec![tag("aircraft"), tag("air_target")],
    };
    assert_eq!(
        shell_blast.weapon.attack.splash,
        SplashData::new(Num::int(70), affects, false)
    );
    let on_end = Toml::write(&gun.weapon.table());
    let on_end = &on_end[on_end.find("[[on_end]]").unwrap()..];
    assert!(
        on_end.starts_with("[[on_end]]\n\n[on_end.detonate]\nweapon = \"neutronshell_blast\"\n"),
        "{on_end}"
    );
    let plain = converted(&ini, &rules, "PlainGun").unwrap();
    assert!(plain.blast.is_none());
    assert_eq!(plain.weapon.detonates, None);
}

#[test]
fn a_cleanups_weapon_fires_at_hazards_alone_and_arms_no_fighter() {
    // The ambulance's weapon, which no source chooses but its cleanup, stays in its slot as a
    // cleanup's, at hazards alone (09-zero-hour.md, An ambulance cleans what its scan finds); the
    // medic's cleanup scans 120 m past its weapon's 100, so it scans as far as its weapon; the
    // gunner's locked weapon, of no cleanup, drops.
    let object = |name: &str, cleanup: &str| {
        format!(
            "Object {name}\n  WeaponSet\n    Conditions = None\n    Weapon = PRIMARY Clean\n    \
             AutoChooseSources = PRIMARY NONE\n  End\n{cleanup}End\n"
        )
    };
    let cleanup = |range: u32| {
        format!(
            "  Behavior = CleanupHazardUpdate ModuleTag_01\n    WeaponSlot = PRIMARY\n    \
             ScanRate = 1000\n    ScanRange = {range}\n  End\n"
        )
    };
    let objects = [
        object("Ambulance", &cleanup(100)),
        object("Medic", &cleanup(120)),
        object("Gunner", ""),
    ]
    .concat();
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    let weapons = "Weapon Clean\n  PrimaryDamage = 100\n  AttackRange = 100\n  \
                   DamageType = HAZARD_CLEANUP\n  DelayBetweenShots = 40\nEnd\n";
    rules.weapons.read(weapons.as_bytes()).unwrap();
    let mut names = ImportNames::default();
    for object in ["Ambulance", "Medic", "Gunner"] {
        let object = rules.objects.named(object).unwrap();
        names.unit_type(object, &rules).unwrap();
    }
    let mut names = names.into_production().into_projectiles();
    let mut stores = Stores::default();
    let import = CombatImport::of(
        &rules,
        &mut names,
        &mut stores,
        &StrikeDetonations::default(),
    )
    .unwrap();
    let Stores {
        additions, losses, ..
    } = stores;
    let slots = |unit: &str| &additions.get(&TypeName::named(unit)).unwrap().weapon_slots;
    let clean = declared("weapon_clean_cleanup");
    assert_eq!(*slots("ambulance"), [vec![clean.clone()]]);
    assert_eq!(*slots("medic"), [vec![clean.clone()]]);
    assert!(
        additions
            .get(&TypeName::named("gunner"))
            .is_none_or(|added| added.weapons.is_empty())
    );
    let weapon = &import.actions[&clean];
    let hazards = FilterData::parse("enemies:cleanup_hazard").unwrap();
    assert_eq!(weapon.keys.targeting, Targeting::Unit(vec![hazards]));
    assert_eq!(weapon.keys.when, None);
    let armed = |unit: &str| import.arms(&DeclaredName::new(unit).unwrap());
    assert_eq!([armed("ambulance"), armed("gunner")], [false, false]);
    let dropped = losses.dropped(|loss| match loss {
        ImportLoss::Weapon(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(dropped, [("Clean", WeaponDropCause::Locked)]);
    let reach = losses
        .losses()
        .iter()
        .filter(|loss| matches!(loss, ImportLoss::CleanupReach(_)));
    assert_eq!(
        reach.collect::<Vec<_>>(),
        [&ImportLoss::CleanupReach("Medic".to_owned())]
    );
}
