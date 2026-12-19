use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_actions::{ActionKeys, ActionRange, RangeField, Targeting};
use campfire_combat::{
    AssistData, AttackData, BonusData, ClipData, ClipRefill, FallData, OuterData, PatternData,
    PitchData, PreAttackData, PreAttackEach, ScatterData, SplashData, StageData, StreakData,
    WeaponValue,
};
use campfire_common::DeclaredName;
use campfire_math::{Distance, Num, Rounding};
use campfire_projectiles::ProjectileData;
use campfire_values::{
    FilterData, FilterTag, Number, Ranked, RelationSet, Scalar, Speed, Stat, TagFilterData,
};

use crate::zero_hour::format::game_float;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::game_data_ini::{PlanBonus, SoloBonuses};
use crate::zero_hour::format::ini::object_ini::fight_data::IniGarrisonKill;
use crate::zero_hour::format::ini::object_ini::ini_neutron_blast::IniNeutronBlast;
use crate::zero_hour::format::ini::object_ini::ini_object::IniObject;
use crate::zero_hour::format::ini::radius_affects::RadiusAffects;
use crate::zero_hour::format::ini::weapon_ini::{
    AntiProjectiles, IniWeapon, PrefireType, ShotDelay,
};
use crate::zero_hour::looks::object_flight::ObjectFlight;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::rules::game_time;
use crate::zero_hour::rules::import_name::ImportName;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::zero_hour_rules::ZeroHourRules;
use crate::zero_hour::stages::combat_import::imported_weapon::{
    GarrisonClear, ImportedWeapon, NeutronHit,
};
use crate::zero_hour::stages::combat_import::weapon_designation::WeaponDesignation;
use crate::zero_hour::stages::combat_import::weapon_end::WeaponEnd;
use crate::zero_hour::stages::combat_import::weapon_key::WeaponKey;
use crate::zero_hour::stages::combat_import::weapon_poison::WeaponPoison;
use crate::zero_hour::types::damage_effect::DamageEffect;
use crate::zero_hour::types::import_team::ImportTeam;

/// A weapon the import converts, as one action: the action's id, which its key gives, the
/// projectile it fires, if it fires one, and the neutron blast its projectile's end sets off, the
/// modifiers of its stages of continuous fire, by their names, its poison, its designation, and
/// its upgrade's damage bonus.
#[derive(Debug, Clone)]
pub(super) struct ConvertedWeapon<'a> {
    pub(super) id: DeclaredName,
    pub(super) weapon: ImportedWeapon,
    pub(super) fired: Option<FiredProjectile<'a>>,
    pub(super) blast: Option<Box<Self>>,
    pub(super) modifiers: Vec<(DeclaredName, ImportedModifier)>,
    pub(super) poison: Option<WeaponPoison>,
    pub(super) designation: Option<WeaponDesignation>,
    pub(super) bonus: Option<DamageBonus>,
}

/// The stat a weapon's damage bonus of `PLAYER_UPGRADE` names, `upgrade_damage_<percent>`, one for
/// each percent of the install's, and what a `WeaponBonusUpgrade` adds to it: the bonus less 1, as
/// `WeaponBonus::appendBonuses` adds it, in the game's `f32` (09-zero-hour.md, Zero Hour's upgrade
/// flags are tags and stats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DamageBonus {
    pub(super) stat: Stat,
    pub(super) added: Number,
}

/// The object a weapon fires, its projectile as that weapon fires it, and what the weapon has it
/// play.
#[derive(Debug, Clone)]
pub(super) struct FiredProjectile<'a> {
    pub(super) object: &'a IniObject,
    pub(super) projectile: ProjectileData,
    pub(super) fx: ProjectileFx<'a>,
}

/// A weapon's `ProjectileDetonationFX`, `ProjectileExhaust` and `ProjectileStreamName`, which its
/// projectile's type plays where it ends, as it flies and with its fellow shots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ProjectileFx<'a> {
    pub(super) hit: Option<&'a str>,
    pub(super) trail: Option<&'a str>,
    pub(super) stream: Option<&'a str>,
}

/// A weapon's streak of continuous fire, and the modifiers of its stages, by their names.
#[derive(Debug, Clone)]
struct Stages {
    streak: StreakData,
    modifiers: Vec<(DeclaredName, ImportedModifier)>,
}

/// The names of a weapon's stages of continuous fire, after `CONTINUOUS_FIRE_MEAN` and
/// `CONTINUOUS_FIRE_FAST`.
const STAGES: [&str; 2] = ["mean", "fast"];

/// The name of a weapon's fall from a stage, after `CONTINUOUS_FIRE_SLOW`.
const FALL: &str = "slow";

/// The frames a fall past the coast holds, `LOGICFRAMES_PER_SECOND`, as `FiringTracker::update`
/// sets its next cool-down a second on.
const FALL_FRAMES: u64 = 30;

/// A quarter turn, the steepest pitch, in degrees.
const QUARTER_DEG: f32 = 90.0;

impl FiredProjectile<'_> {
    /// Whether it and `other` are one object fired as one projectile that plays the same, so one
    /// unit type is both.
    pub(super) fn alike(&self, other: &Self) -> bool {
        self.object.id == other.object.id
            && self.projectile == other.projectile
            && self.fx == other.fx
    }
}

impl<'a> ConvertedWeapon<'a> {
    /// The attack of `weapon` that `key` decides, by `rules` (09-zero-hour.md, A weapon action's
    /// id holds all that decides it), the projectile it fires and the modifiers of its stages of
    /// continuous fire; why the import drops it, when it hits no target by the engine's rules,
    /// holds a number the engine does not, or takes a name past the bytes a name holds.
    pub(super) fn of(
        key: &WeaponKey<'_>,
        weapon: &'a IniWeapon,
        rules: &'a ZeroHourRules,
    ) -> Result<Self, WeaponDropCause> {
        let base = key.base()?;
        let object = match &weapon.projectile {
            Some(name) => Some(
                rules
                    .objects
                    .named(name)
                    .and_then(|object| Some((object, ObjectFlight::of(object, &rules.locomotors)?)))
                    .ok_or(WeaponDropCause::NoFlight)?,
            ),
            None => None,
        };
        // A `FireOCL` creates its objects at its attacker as it fires, which only a weapon fired
        // as its holder dies converts, as its death action's spawns.
        if weapon.fire_list.is_some() && !key.fires_at_death() {
            return Err(WeaponDropCause::FireObjects);
        }
        let spawns = WeaponEnd::spawns(weapon, rules)?;
        // A projectile whose detonation kills it sets off its neutron blast where it ends, as its
        // death does, which a destroyed projectile does not (`DumbProjectileBehavior::detonate`;
        // 09-zero-hour.md, The neutron blast is a detonation of cases).
        let blast = match object {
            Some((object, _)) if object.fight().detonation_kills() => object
                .neutron_blast()
                .map(|blast| Self::neutron_blast(object, blast, rules))
                .transpose()?,
            _ => None,
        };
        let splashes = weapon.radius > 0.0 || weapon.secondary_radius > 0.0;
        // A radius of no projectile goes off about its target, its attacker its source, which
        // `NOT_SIMILAR` spares the allies of the attacker's own type of (`dealDamageInternal`;
        // 04-capabilities/combat.md, A splash may spare its kin); one a projectile sets off is
        // the projectile's, whose kin, projectiles, no splash selects.
        let by_projectile = object.is_some() || key.set_off_by_projectile();
        let spares_kin = weapon.affects.not_similar && weapon.affects.allies && !by_projectile;
        if !weapon.pattern.is_empty() && object.is_none() {
            return Err(WeaponDropCause::Scatter);
        }
        // A hit of no projectile scatters a laser's alone, which strikes where it falls past its
        // radius: Zero Hour deals another's at its victim, wherever its scatter falls
        // (`fireWeaponTemplate`; 04-capabilities/combat.md, An attack may scatter).
        let scatters = (weapon.scatter > 0.0 || weapon.infantry_scatter > 0.0)
            && (object.is_some() || weapon.laser.is_some());
        // `SUICIDE` deals the blast's source `HUGE_DAMAGE_AMOUNT` of its kind and its death
        // type: of a projectile, the projectile, which detonates as it goes off, so it changes
        // nothing; of no projectile, its attacker (`dealDamageInternal`), but for one fired as it
        // dies, dead already (04-capabilities/combat.md, An attack may spend its unit).
        let suicide = (weapon.affects.suicide && !by_projectile && !key.fires_at_death())
            .then(|| Num::int(DamageEffect::HUGE));
        // A radius dealt at its attacker's place goes off about it, which a pulse's or a death's
        // does already (04-capabilities/combat.md, A splash may go off at its source).
        let at_source = weapon.at_self && object.is_none() && !key.fires_at_place();
        let about_attacker = weapon.at_self || key.fires_at_place();
        // A suicide's radius about its target reaches its attacker only as it stands within it.
        if suicide.is_some() && splashes && !about_attacker {
            return Err(WeaponDropCause::Suicide);
        }
        // A suicide stands for its radius's damage to its attacker, so a radius that affects no
        // other unit is no splash.
        let relations = weapon.affects.allies || weapon.affects.enemies || weapon.affects.neutrals;
        let affects = match Self::affects(weapon.affects, &rules.names) {
            _ if !splashes || (suicide.is_some() && !relations) => None,
            Some(affects) => Some(affects),
            None => return Err(WeaponDropCause::Affects),
        };
        // A weapon's anti flags pick its targets: on the ground, the units that are no air
        // target, in the air, those that are (09-zero-hour.md, A weapon's anti flags are its
        // targets), and the projectiles it is anti- (09-zero-hour.md, A projectile's kind is a
        // tag).
        // Off the ground, an anti-mine weapon reaches the mines alone, and a disarm reaches no
        // other unit, which it would take out (09-zero-hour.md, An anti-mine weapon
        // reaches mines).
        let disarms = weapon.damage_type == DamageType::Disarm;
        let others = weapon.anti_ground
            || weapon.anti_air
            || weapon.anti_projectiles != AntiProjectiles::NONE;
        if disarms && (others || splashes) {
            return Err(WeaponDropCause::Disarm);
        }
        let names = &rules.names;
        let units = match (weapon.anti_ground, weapon.anti_air) {
            (true, true) => Some(&names.enemies),
            (true, false) => Some(&names.enemies_on_ground),
            (false, true) => Some(&names.enemies_in_air),
            (false, false) => None,
        };
        let mut targets: Vec<FilterData> = units.into_iter().cloned().collect();
        if weapon.anti_mine && !weapon.anti_ground {
            targets.extend(names.enemy_mines.iter().cloned());
        }
        targets.extend(Self::projectiles(weapon.anti_projectiles, names));
        // A cleanup's weapon fires at the hazards alone, which its scan finds, as no other source
        // chooses it (09-zero-hour.md, An ambulance cleans what its scan finds).
        if key.cleans() {
            targets = vec![names.hazards.clone()];
        }
        if targets.is_empty() {
            return Err(WeaponDropCause::NoTarget);
        }
        let stages = Self::stages(weapon, &base, &rules.names)?;
        if weapon.upgrade.changes_other_fields() {
            return Err(WeaponDropCause::UpgradeBonus);
        }
        let bonus = Self::damage_bonus(weapon.upgrade.damage())?;
        // Each shot of a clip of one empties it, so no shot waits for its delay, and its period is
        // its reload (09-zero-hour.md, A clip of one shot is a clip); a weapon fired as its holder
        // dies or a mine of it goes off, or one that spends it, fires once, so its period is a
        // frame, the least.
        // A range of delays is the least and the most of the frames each shot draws from, both
        // inclusive, as `getDelayBetweenShots` draws its `GameLogicRandomValue` (09-zero-hour.md,
        // The Scud Storm is an attack its power orders).
        let (period, most) = match weapon.delay {
            _ if key.fires_once() || suicide.is_some() => (1, None),
            _ if weapon.clip_size == 1 => (weapon.clip_reload_ms, None),
            ShotDelay::Fixed(delay) => (delay, None),
            ShotDelay::Random { min, max } => (min, Some(max)),
        };
        let period_ms = match game_time::of_ms(period)? {
            0 => return Err(WeaponDropCause::NoDelay),
            ms => ms,
        };
        let period_ms_max = match most.map(game_time::of_ms).transpose()? {
            Some(most) if most < period_ms => return Err(WeaponDropCause::DelayRange),
            Some(most) if most > period_ms => Some(most),
            _ => None,
        };
        let damage_kind = weapon.damage_type;
        // A `STATUS` of `FAERIE_FIRE` marks its target for its damage in milliseconds, which no
        // armor shares (09-zero-hour.md, A designator marks its target).
        let designation = match damage_kind {
            DamageType::Status if weapon.faerie_fire => {
                Some(WeaponDesignation::of(Self::whole_ms(weapon.damage)?))
            }
            _ if !damage_kind.takes_life() => return Err(WeaponDropCause::NoLife),
            _ => None,
        };
        if damage_kind == DamageType::Healing {
            return Err(WeaponDropCause::Healing);
        }
        let number = |value: f32| {
            let value = game_float::to_num(value).map_err(|_| WeaponDropCause::BadNumber)?;
            if value < Num::ZERO {
                return Err(WeaponDropCause::BadNumber);
            }
            Ok(value)
        };
        let ms = |ms: u64| {
            i64::try_from(ms)
                .map(Self::own)
                .map_err(|_| WeaponDropCause::BadNumber)
        };
        // A pre-attack of 0 ms waits for nothing, as `Weapon::preFireWeapon` sets none
        // (04-capabilities/combat.md, A pre-attack).
        let pre_attack = match game_time::of_ms(weapon.pre_attack_ms)? {
            0 => None,
            pre_ms => Some(PreAttackData {
                ms: ms(pre_ms)?,
                each: match weapon.pre_attack_type {
                    PrefireType::Shot => PreAttackEach::Shot,
                    PrefireType::Attack => PreAttackEach::Target,
                    PrefireType::Clip => PreAttackEach::Clip,
                },
            }),
        };
        let clip = match weapon.clip_size {
            ..0 => return Err(WeaponDropCause::BadNumber),
            0 => None,
            size => Some(ClipData {
                shots: Self::own(i64::from(size)),
                reload_ms: ms(game_time::of_ms(weapon.clip_reload_ms)?)?,
                refill: if weapon.reloads_at_home {
                    ClipRefill::Home
                } else {
                    ClipRefill::Time
                },
            }),
        };
        // Damage within a secondary radius past the primary is an outer ring; one no farther
        // than the primary deals nothing beyond it, as each unit within the primary takes the
        // primary damage alone (`dealDamageInternal`).
        let splash = match affects {
            Some(affects) => {
                let radius = number(weapon.radius)?;
                let spares_source = !weapon.affects.source || suicide.is_some();
                let splash = SplashData::new(radius, affects, spares_source)
                    .ok_or(WeaponDropCause::BadNumber)?;
                let splash = if at_source {
                    splash.at_source()
                } else {
                    splash
                };
                let splash = if spares_kin {
                    splash.sparing_kin()
                } else {
                    splash
                };
                if weapon.secondary_radius > weapon.radius {
                    let amount = Number::Value(Scalar::Decimal(number(weapon.secondary_damage)?));
                    let mut outer =
                        OuterData::new(number(weapon.secondary_radius)?, Ranked::One(amount));
                    // A blast's percent falls by `outer − inner + 0.01`, so it reaches 0 a hundredth
                    // past its outer radius (04-capabilities/combat.md, A ring may fall off).
                    if weapon.falls_off {
                        outer = outer.falling(number(weapon.secondary_radius + 0.01)?);
                    }
                    Some(splash.with_outer(outer).ok_or(WeaponDropCause::BadNumber)?)
                } else {
                    Some(splash)
                }
            }
            None => None,
        };
        let scatter = if scatters {
            let mut tags = BTreeMap::new();
            if weapon.infantry_scatter > 0.0 {
                let infantry = rules.names.infantry.clone();
                tags.insert(infantry, number(weapon.infantry_scatter)?);
            }
            let scatter = ScatterData::new(number(weapon.scatter)?, tags);
            Some(scatter.ok_or(WeaponDropCause::BadNumber)?)
        } else {
            None
        };
        // The original's `x` east and `y` north are the engine's `x` and `−z` (09-zero-hour.md,
        // Axes stay right-handed); a clip's reload renews them, as `rebuildScatterTargets`.
        let pattern = match weapon.pattern.as_slice() {
            [] => None,
            _ if clip.is_none() => return Err(WeaponDropCause::Pattern),
            points => {
                let signed =
                    |value: f32| game_float::to_num(value).map_err(|_| WeaponDropCause::BadNumber);
                let points = points.iter().map(|&[x, y]| Ok([signed(x)?, -signed(y)?]));
                let points = points.collect::<Result<Vec<_>, WeaponDropCause>>()?;
                if points.len() > PatternData::MOST_POINTS {
                    return Err(WeaponDropCause::Pattern);
                }
                let pattern = PatternData::new(points, number(weapon.pattern_scale)?);
                Some(pattern.ok_or(WeaponDropCause::BadNumber)?)
            }
        };
        // The original takes a bound of its defaults, a turn either way, as none.
        let [low, high] = weapon.pitch;
        if !(low.is_finite() && high.is_finite()) {
            return Err(WeaponDropCause::BadNumber);
        }
        let pitch_deg = if low > -180.0 || high < 180.0 {
            let [low, high] = [low.max(-QUARTER_DEG), high.min(QUARTER_DEG)];
            let pitch =
                |value: f32| game_float::to_num(value).map_err(|_| WeaponDropCause::BadNumber);
            Some(PitchData::new(pitch(low)?, pitch(high)?).ok_or(WeaponDropCause::BadNumber)?)
        } else {
            None
        };
        // A laser's damage lands at once, and a projectile's when it ends.
        let speed =
            if object.is_none() && weapon.laser.is_none() && weapon.speed < IniWeapon::INSTANT {
                Some(Speed::new(number(weapon.speed)?).ok_or(WeaponDropCause::BadNumber)?)
            } else {
                None
            };
        let clear = match object {
            Some((_, flight)) => Self::clear(flight.garrison_kill(), &rules.names)?,
            None => None,
        };
        let fired = match object {
            Some((object, flight)) => Some(FiredProjectile {
                object,
                projectile: flight.projectile(
                    weapon,
                    object,
                    &rules.names,
                    rules.game_data.gravity,
                )?,
                fx: ProjectileFx {
                    hit: weapon.detonation_fx.as_deref(),
                    trail: weapon.exhaust.as_deref(),
                    stream: weapon.stream.as_deref(),
                },
            }),
            None => None,
        };
        // A disarm deals no damage, as `dealDamageInternal` disarms in its place
        // (04-capabilities/combat.md, A disarm is an effect).
        let amount = match designation {
            Some(_) => Num::ZERO,
            None if disarms => Num::ZERO,
            None => number(weapon.damage)?,
        };
        let poison = (rules.poison)
            .and_then(|profile| WeaponPoison::of(damage_kind, amount, weapon.death_type, profile));
        let damage = Ranked::One(Number::Value(Scalar::Decimal(amount)));
        let meters = number(weapon.range)?;
        let range = RangeField::Range(ActionRange::meters(meters));
        // A shot at an object calls its object's kind about it for help
        // (04-capabilities/combat.md, An attack may ask for help).
        let assist = if weapon.assist_range > 0.0 {
            let range = number(weapon.assist_range)?;
            let range = Distance::new(range).ok_or(WeaponDropCause::BadNumber)?;
            Some(AssistData { range })
        } else {
            None
        };
        let min_range = if weapon.min_range > 0.0 {
            let min = number(weapon.min_range)?;
            if min >= meters {
                return Err(WeaponDropCause::MinRange);
            }
            Some(Ranked::One(Number::Value(Scalar::Decimal(min))))
        } else {
            None
        };
        // Its attacker turns toward its target until it lies within its acceptable delta, of at
        // least 0.035 radians, as `AIAttackAimAtTargetState::update` aims; a delta of a half turn
        // needs no turn.
        let aim_deg = if weapon.aim_delta < 180.0 {
            let delta = number(weapon.aim_delta)?;
            Some(delta.max(Self::least_aim()))
        } else {
            None
        };
        Ok(Self {
            id: key.id()?,
            weapon: ImportedWeapon {
                keys: ActionKeys {
                    range: Some(Ranked::One(range)),
                    min_range,
                    clear_line: key
                        .needs_clear_line()
                        .then(|| Ranked::One(Number::Value(Scalar::Decimal(Self::line_slack())))),
                    when: key.when(&rules.names),
                    ..ActionKeys::new(Targeting::Unit(targets))
                },
                attack: AttackData {
                    rate: WeaponValue::Own(ms(period_ms)?),
                    period_max: period_ms_max.map(ms).transpose()?,
                    rate_bonus: Some(Self::rate_bonus(rules, stages.is_some())),
                    damage: WeaponValue::Own(damage),
                    damage_bonus: Some(Self::damage_bonus_stats(rules, bonus.as_ref())),
                    range_bonus: Some(Self::range_bonus(rules)),
                    damage_kind: damage_kind.kind(),
                    // A kill of its first death type, `NORMAL`, names none
                    // (04-capabilities/combat.md, A death has a kind).
                    death_kind: (weapon.death_type != DeathType::Normal)
                        .then(|| weapon.death_type.kind()),
                    prefers: key.prefers(&rules.names),
                    clip,
                    splash,
                    scatter,
                    pattern,
                    pitch_deg,
                    speed,
                    streak: stages.as_ref().map(|stages| stages.streak.clone()),
                    pre_attack,
                    aim_deg,
                    assist,
                    suicide,
                },
                delivery: None,
                clear,
                mark: (poison.map(|poison| poison.hit(&rules.names)))
                    .or_else(|| designation.map(WeaponDesignation::hit)),
                disarms,
                neutron: None,
                spawns,
                detonates: blast.as_ref().map(|blast| blast.id.clone()),
            },
            poison,
            designation,
            fired,
            blast: blast.map(Box::new),
            modifiers: stages.map_or_else(Vec::new, |stages| stages.modifiers),
            bonus,
        })
    }

    /// The attack of a demo trap's proximity mode, a defense's, `id` (09-zero-hour.md, A
    /// demo trap is a defense that spends its unit): at an enemy on the ground within `range`,
    /// while its unit's tags meet `when`, it deals no damage and kills its unit by
    /// `HUGE_DAMAGE_AMOUNT` of `UNRESISTABLE`, as `DemoTrapUpdate::detonate` kills it, so its death
    /// weapons detonate; once, so of a frame's period. Its targets are `names`'.
    pub(super) fn trap_trigger(
        id: DeclaredName,
        range: Num,
        when: Option<TagFilterData>,
        names: &RulesNames,
    ) -> Result<Self, WeaponDropCause> {
        let range = RangeField::Range(ActionRange::meters(range));
        let ms = |ms: u64| {
            i64::try_from(ms)
                .map(Self::own)
                .map_err(|_| WeaponDropCause::BadNumber)
        };
        Ok(Self {
            id,
            weapon: ImportedWeapon {
                keys: ActionKeys {
                    range: Some(Ranked::One(range)),
                    when,
                    ..ActionKeys::new(Targeting::Unit(vec![names.enemies_on_ground.clone()]))
                },
                attack: AttackData {
                    rate: WeaponValue::Own(ms(game_time::of_ms(1)?)?),
                    period_max: None,
                    rate_bonus: None,
                    damage: WeaponValue::Own(Self::own(0)),
                    damage_bonus: None,
                    range_bonus: None,
                    damage_kind: DamageType::Unresistable.kind(),
                    death_kind: None,
                    prefers: None,
                    clip: None,
                    splash: None,
                    scatter: None,
                    pattern: None,
                    pitch_deg: None,
                    speed: None,
                    streak: None,
                    pre_attack: None,
                    aim_deg: None,
                    assist: None,
                    suicide: Some(Num::int(DamageEffect::HUGE)),
                },
                delivery: None,
                clear: None,
                mark: None,
                disarms: false,
                neutron: None,
                spawns: Vec::new(),
                detonates: None,
            },
            fired: None,
            blast: None,
            modifiers: Vec::new(),
            poison: None,
            designation: None,
            bonus: None,
        })
    }

    /// The attack of the neutron blast `weapon` sets off by `rules`, when it fires a projectile of
    /// no flight, which stands where it is fired, that dies there at once by its height, below
    /// a height above 0 it may die at as it stands and with no delay, and sets off a neutron
    /// blast as it dies, all the weapon does (`Weapon::privateFireWeapon`; 09-zero-hour.md, The
    /// neutron blast is a detonation of cases); none for another weapon. Why it drops, when the
    /// blast's attack does not convert.
    pub(super) fn placed_blast(
        weapon: &IniWeapon,
        rules: &'a ZeroHourRules,
    ) -> Result<Option<Self>, WeaponDropCause> {
        let object = weapon
            .projectile
            .as_deref()
            .and_then(|name| rules.objects.named(name));
        let Some(object) = object.filter(|&object| {
            ObjectFlight::of(object, &rules.locomotors).is_none()
                && object.height_die().is_some_and(|die| {
                    die.target_height > 0.0 && !die.falling_only && die.delay_ms <= 0.0
                })
        }) else {
            return Ok(None);
        };
        object
            .neutron_blast()
            .map(|blast| Self::neutron_blast(object, blast, rules))
            .transpose()
    }

    /// The attack of `object`'s neutron blast `blast`, `<object>_blast`, which its death sets off
    /// where it stands (09-zero-hour.md, The neutron blast is a detonation of cases): of no damage,
    /// its hit the blast, splashing over its radius about its source too, which the original's
    /// blast skips only as it is the object itself, and about the units of every relation, or of
    /// all but its allies of no `AffectAllies`, and with no `AffectAirborne` those on the ground
    /// but aircraft, as `onDie` skips `KINDOF_AIRCRAFT` and the airborne alike; once, so of a
    /// frame's period, at any unit, its reach its point alone. `BadNumber` for a radius of no
    /// number the engine holds or of none above 0, and `LongName` for an id past a name's bytes.
    pub(super) fn neutron_blast(
        object: &IniObject,
        blast: IniNeutronBlast,
        rules: &ZeroHourRules,
    ) -> Result<Self, WeaponDropCause> {
        let names = &rules.names;
        let id = ImportName::object(object).suffixed("blast");
        let id = id.map_err(|_| WeaponDropCause::LongName)?;
        let radius = game_float::to_num(blast.radius).map_err(|_| WeaponDropCause::BadNumber)?;
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let affects = FilterData {
            relations: if blast.allies {
                RelationSet::All
            } else {
                RelationSet::Enemies
            },
            tags: if blast.airborne {
                Vec::new()
            } else {
                vec![tag(&names.aircraft, true), tag(&names.air_target, true)]
            },
        };
        let splash = SplashData::new(radius, affects, false).ok_or(WeaponDropCause::BadNumber)?;
        let vehicle = tag(&names.vehicle, false);
        let drone = tag(&names.drone, true);
        let hit = NeutronHit {
            killed: [
                TagFilterData::new([tag(&names.infantry, false)]),
                TagFilterData::new([
                    vehicle.clone(),
                    drone.clone(),
                    tag(&names.cliff_jumper, false),
                ]),
            ],
            manned: TagFilterData::new([vehicle, drone, tag(&names.unmanned, true)]),
            team: ImportTeam::Neutral.name(),
            unmanned: names.unmanned.clone(),
        };
        let once = i64::try_from(game_time::of_ms(1)?).map_err(|_| WeaponDropCause::BadNumber)?;
        Ok(Self {
            id,
            weapon: ImportedWeapon {
                keys: ActionKeys {
                    range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                        Num::ZERO,
                    )))),
                    ..ActionKeys::new(Targeting::Unit(vec![FilterData {
                        relations: RelationSet::All,
                        tags: Vec::new(),
                    }]))
                },
                attack: AttackData {
                    rate: WeaponValue::Own(Self::own(once)),
                    period_max: None,
                    rate_bonus: None,
                    damage: WeaponValue::Own(Self::own(0)),
                    damage_bonus: None,
                    range_bonus: None,
                    damage_kind: DamageType::Unresistable.kind(),
                    death_kind: None,
                    prefers: None,
                    clip: None,
                    splash: Some(splash),
                    scatter: None,
                    pattern: None,
                    pitch_deg: None,
                    speed: None,
                    streak: None,
                    pre_attack: None,
                    aim_deg: None,
                    assist: None,
                    suicide: None,
                },
                delivery: None,
                clear: None,
                mark: None,
                disarms: false,
                neutron: Some(hit),
                spawns: Vec::new(),
                detonates: None,
            },
            fired: None,
            blast: None,
            modifiers: Vec::new(),
            poison: None,
            designation: None,
            bonus: None,
        })
    }

    /// The clear of a projectile's garrison kill `kill`, by the tags of `names`, of a garrison
    /// the kill clears; none for a kill of no rider. `GarrisonKill` for a kind of its masks the
    /// import does not read or that no tag says.
    fn clear(
        kill: IniGarrisonKill,
        names: &RulesNames,
    ) -> Result<Option<GarrisonClear>, WeaponDropCause> {
        let Some(count) = u32::try_from(kill.count).ok().and_then(NonZeroU32::new) else {
            return Ok(None);
        };
        let terms = |mask, negated| {
            names
                .mask_tags(mask, negated)
                .ok_or(WeaponDropCause::GarrisonKill)
        };
        let required = terms(kill.required, false)?;
        let forbidden = terms(kill.forbidden, true)?;
        let garrison = FilterTag {
            name: names.clearable.clone(),
            negated: false,
        };
        Ok(Some(GarrisonClear {
            garrison: TagFilterData::new([garrison]),
            count,
            riders: TagFilterData::new(required.into_iter().chain(forbidden)),
        }))
    }

    /// The meters the ground may rise above a weapon's line, `isClearLineOfSight`'s `LOS_FUDGE`.
    fn line_slack() -> Num {
        Num::ONE / 2
    }

    /// The least aim of a weapon, `AIAttackAimAtTargetState`'s 0.035 radians, in degrees.
    pub(super) fn least_aim() -> Num {
        let radians: Num = "0.035".parse().expect("a decimal");
        radians
            .checked_mul_div(Num::int(180), Num::PI, Rounding::NearestEven)
            .expect("a small angle in degrees fits")
    }

    /// The stats a weapon's rate of fire takes: the veterancy's, the propaganda towers', the
    /// horde's, a designated target's, the stages' of a weapon of continuous fire, and the battle
    /// plans' and the difficulties' when one changes it, as `Weapon::computeBonus` sums each condition's bonus
    /// (04-capabilities/combat.md, A weapon's bonus is a sum of stats).
    fn rate_bonus(rules: &ZeroHourRules, staged: bool) -> BonusData {
        let names = &rules.names;
        let stage = staged.then(|| names.rate_of_fire.clone());
        let plan =
            Self::planned(rules, |bonus| bonus.rate_of_fire).then(|| names.plan_rate.clone());
        let SoloBonuses { person, ai } = rules.game_data.solo;
        let mut solo = person.into_iter().chain(ai);
        let solo = solo
            .any(|bonus| bonus.rate_of_fire != 1.0)
            .then(|| names.solo_rate.clone());
        let every = [
            names.veterancy_rate.clone(),
            names.propaganda_rate.clone(),
            names.horde_rate.clone(),
            names.designated_rate.clone(),
        ];
        let stats = every.into_iter().chain(stage).chain(plan).chain(solo);
        BonusData::of(stats).expect("the veterancy's stat at least")
    }

    /// Whether a battle plan's weapon bonus of `rules` changes the field `field` reads, of which
    /// alone a weapon names the plan's stat (09-zero-hour.md, A plan's bonuses are its
    /// player's modifier).
    fn planned(rules: &ZeroHourRules, field: impl Fn(&PlanBonus) -> f32) -> bool {
        let bonuses = rules.game_data.plan_bonuses.iter();
        bonuses.map(field).any(|factor| factor != 1.0)
    }

    /// The whole milliseconds above 0 of `ms`; a bad number for one of a fraction, not above 0 or
    /// past a `u32`.
    fn whole_ms(ms: f32) -> Result<u32, WeaponDropCause> {
        let ms = game_float::to_num(ms).map_err(|_| WeaponDropCause::BadNumber)?;
        ms.to_int()
            .and_then(|ms| u32::try_from(ms).ok())
            .filter(|&ms| ms > 0)
            .ok_or(WeaponDropCause::BadNumber)
    }

    /// The stats a weapon's range takes: the garrison's, and the battle plans' when one changes it.
    fn range_bonus(rules: &ZeroHourRules) -> BonusData {
        let names = &rules.names;
        let plan = Self::planned(rules, |bonus| bonus.range).then(|| names.plan_range.clone());
        let stats = [names.garrison_range.clone()].into_iter().chain(plan);
        BonusData::of(stats).expect("the garrison's stat")
    }

    /// The stats a weapon's damage takes: the veterancy's, the garrison's, the battle plans' and
    /// Frenzy's when one changes it, and its upgrade's `bonus`.
    fn damage_bonus_stats(rules: &ZeroHourRules, bonus: Option<&DamageBonus>) -> BonusData {
        let names = &rules.names;
        let plan = Self::planned(rules, |bonus| bonus.damage).then(|| names.plan_damage.clone());
        let frenzied = rules
            .game_data
            .frenzy_damage
            .iter()
            .any(|&factor| factor != 1.0);
        let frenzy = frenzied.then(|| names.frenzy_damage.clone());
        let upgrade = bonus.map(|bonus| bonus.stat.clone());
        let fixed = [
            names.veterancy_damage.clone(),
            names.garrison_damage.clone(),
        ];
        let stats = fixed.into_iter().chain(plan).chain(frenzy).chain(upgrade);
        BonusData::of(stats).expect("the veterancy's stat at least")
    }

    /// The damage bonus of `factor`, a weapon's of `PLAYER_UPGRADE`: none for a factor of 1, which
    /// changes nothing; a bad number for a percent below 0, past a `u32` or not finite.
    fn damage_bonus(factor: f32) -> Result<Option<DamageBonus>, WeaponDropCause> {
        if factor == 1.0 {
            return Ok(None);
        }
        let percent = (factor * 100.0).round();
        if !(0.0..4_294_967_296.0).contains(&f64::from(percent)) {
            return Err(WeaponDropCause::BadNumber);
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole percent within a u32"
        )]
        let percent = percent as u32;
        let stat = Stat::named(&format!("upgrade_damage_{percent}")).expect("a stat's name");
        let added = game_float::to_num(factor - 1.0).map_err(|_| WeaponDropCause::BadNumber)?;
        Ok(Some(DamageBonus {
            stat,
            added: Number::Value(Scalar::Decimal(added)),
        }))
    }

    /// The streak of `weapon`'s continuous fire, and the modifiers of its two stages, named after
    /// `base`, its weapon's name of every action of it, above `ContinuousFireOne` and
    /// `ContinuousFireTwo` shots, each of its stage's rate of fire, which adds 0 for a stage of no
    /// bonus; none for a weapon whose stages change no rate, as they change nothing. Dropped for a
    /// stage's bonus to another field, or a coast of no time, which the engine does not hold, and
    /// for shots below 0 or not growing (09-zero-hour.md, Continuous fire converts).
    fn stages(
        weapon: &IniWeapon,
        base: &DeclaredName,
        names: &RulesNames,
    ) -> Result<Option<Stages>, WeaponDropCause> {
        let fire = weapon.continuous_fire;
        if fire.changes_other_fields() {
            return Err(WeaponDropCause::ContinuousFire);
        }
        let rates = fire.rates();
        if rates == [1.0; 2] {
            return Ok(None);
        }
        let [one, two] = fire
            .shots
            .map(|shots| u32::try_from(shots).map_err(|_| WeaponDropCause::BadNumber));
        let shots = [one?, two?];
        if shots[0] >= shots[1] {
            return Err(WeaponDropCause::BadNumber);
        }
        let coast_ms = match game_time::of_ms(fire.coast_ms)? {
            0 => return Err(WeaponDropCause::ContinuousFire),
            ms => ms,
        };
        let named = |suffix| {
            ImportName::of(base.as_str().as_bytes())
                .suffixed(suffix)
                .map_err(|_| WeaponDropCause::LongName)
        };
        let mut modifiers = Vec::with_capacity(STAGES.len() + 1);
        let mut stages = Vec::with_capacity(STAGES.len());
        let staged = STAGES.into_iter().zip(&names.continuous_fire);
        for (((stage, tag), shots), rate) in staged.zip(shots).zip(rates) {
            let name = named(stage)?;
            // `WeaponBonus::appendBonuses` adds a bonus less 1, in the game's `f32`.
            let added = game_float::to_num(rate - 1.0).map_err(|_| WeaponDropCause::BadNumber)?;
            let change = Number::Value(Scalar::Decimal(added));
            modifiers.push((
                name.clone(),
                ImportedModifier {
                    tags: vec![tag.clone()],
                    ..ImportedModifier::adding([(names.rate_of_fire.clone(), change)])
                },
            ));
            stages.push(StageData {
                shots,
                modifier: name,
            });
        }
        let fall = named(FALL)?;
        modifiers.push((
            fall.clone(),
            ImportedModifier::tagged(&names.continuous_fire_slow),
        ));
        let fall = FallData {
            modifier: fall,
            ms: game_time::frames_ms(FALL_FRAMES),
        };
        Ok(Some(Stages {
            streak: StreakData {
                coast_ms,
                stages,
                fall: Some(fall),
            },
            modifiers,
        }))
    }

    /// `value` at every rank.
    pub(super) fn own(value: i64) -> Ranked<Number> {
        Ranked::One(Number::from(value))
    }

    /// The filters of the enemy projectiles of `anti`, by `names`' tags: each names `projectile`,
    /// and a missile's kind, or spares the kinds it is not anti-, in as few filters as they say.
    pub(super) fn projectiles(anti: AntiProjectiles, names: &RulesNames) -> Vec<FilterData> {
        let AntiProjectiles {
            small_missile,
            ballistic_missile,
            other,
        } = anti;
        let tag = |name: &DeclaredName, negated| FilterTag {
            name: name.clone(),
            negated,
        };
        let projectiles = |tags: &[FilterTag]| FilterData {
            relations: RelationSet::Enemies,
            tags: [tag(&names.projectile, false)]
                .into_iter()
                .chain(tags.iter().cloned())
                .collect(),
        };
        let (small, ballistic) = (&names.small_missile, &names.ballistic_missile);
        match (small_missile, ballistic_missile, other) {
            (false, false, false) => Vec::new(),
            (true, true, true) => vec![projectiles(&[])],
            (true, false, false) => vec![projectiles(&[tag(small, false)])],
            (false, true, false) => vec![projectiles(&[tag(ballistic, false)])],
            (false, false, true) => vec![projectiles(&[tag(small, true), tag(ballistic, true)])],
            (true, false, true) => vec![projectiles(&[tag(ballistic, true)])],
            (false, true, true) => vec![projectiles(&[tag(small, true)])],
            (true, true, false) => vec![
                projectiles(&[tag(small, false)]),
                projectiles(&[tag(ballistic, false)]),
            ],
        }
    }

    /// The filter of `affects`, a splash's, by the tags of `names`, each player a team of its own:
    /// of `ALLIES`, `ENEMIES` and `NEUTRALS` all, enemies and neutrals, or one alone, and of no
    /// air target when it spares the airborne, `NOT_AIRBORNE`, as `dealDamageInternal` skips an
    /// `isAirborneTarget` (04-capabilities/combat.md, A splash may spare by its tags); none for
    /// another set. `NOT_SIMILAR` of a projectile's changes nothing: a projectile is its blast's
    /// source, so it spares only allied projectiles of its type, which take no damage
    /// (09-zero-hour.md, `NOT_SIMILAR` of a projectile's blast converts to nothing).
    pub(super) fn affects(affects: RadiusAffects, names: &RulesNames) -> Option<FilterData> {
        let relations = Self::relations(affects.allies, affects.enemies, affects.neutrals)?;
        let grounded = affects.not_airborne.then(|| FilterTag {
            name: names.air_target.clone(),
            negated: true,
        });
        Some(FilterData {
            relations,
            tags: grounded.into_iter().collect(),
        })
    }

    /// The set of the engine's of `allies`, `enemies` and `neutrals`, each player a team of its
    /// own: all three, enemies and neutrals, or one alone; none for another.
    pub(super) const fn relations(
        allies: bool,
        enemies: bool,
        neutrals: bool,
    ) -> Option<RelationSet> {
        match (allies, enemies, neutrals) {
            (true, true, true) => Some(RelationSet::All),
            (false, true, true) => Some(RelationSet::Enemies),
            (false, true, false) => Some(RelationSet::Hostiles),
            (false, false, true) => Some(RelationSet::Neutrals),
            (true, false, false) => Some(RelationSet::Allies),
            _ => None,
        }
    }
}
