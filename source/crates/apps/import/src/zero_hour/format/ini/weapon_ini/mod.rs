use std::collections::BTreeMap;

use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{BlockKinds, FlagSet, IniLine, IniText};
use crate::zero_hour::format::ini::object_ini::neutron_blast::{BlastShot, NeutronBlast};
use crate::zero_hour::format::ini::object_ini::uplink_beam::{BeamPulse, UplinkBeam};
use crate::zero_hour::format::ini::object_ini::{ObjectFiles, ObjectIni};
use crate::zero_hour::format::ini::weapon_bonus::{BonusCondition, BonusField, WeaponBonusLine};

/// The weapons of Zero Hour's `Weapon.ini` files, as `WeaponStore` reads them, by their names, of
/// their case.
#[derive(Debug, Default)]
pub(crate) struct WeaponIni {
    weapons: BTreeMap<String, IniWeapon>,
}

/// What the import reads of a weapon (`WeaponTemplate`), each the template's default when absent:
/// its `PrimaryDamage`, `PrimaryDamageRadius`, `SecondaryDamageRadius`, `ScatterRadius`,
/// `ScatterRadiusVsInfantry`, `AttackRange` and `MinimumAttackRange`; its `WeaponSpeed` in units a
/// second, `INSTANT` by default; its `MinTargetPitch` and `MaxTargetPitch` in degrees, −180 and 180
/// by default; its `LaserName` and `LaserBoneName`; whether it may hit the ground, `AntiGround`,
/// yes by default, and a vehicle in the air, `AntiAirborneVehicle`, no by default, as the template
/// starts its anti mask (`WEAPON_ANTI_GROUND`), and the projectiles it may hit; its
/// `RadiusDamageAffects` and its `ProjectileCollidesWith`; whether it deals its damage at its own
/// place, `DamageDealtAtSelfPosition`; its continuous fire; its bonuses of `PLAYER_UPGRADE`, 1 by
/// default, as `WeaponBonus` starts; its `DamageType`, of the game's types, `EXPLOSION` by default;
/// its `DelayBetweenShots`, `ClipSize`, `ClipReloadTime` and `PreAttackDelay`, times in
/// milliseconds; its `PreAttackType`, `PER_SHOT` by default; and its `ProjectileObject`, none for
/// `NONE`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniWeapon {
    pub(crate) damage: f32,
    pub(crate) radius: f32,
    pub(crate) secondary_damage: f32,
    pub(crate) secondary_radius: f32,
    pub(crate) scatter: f32,
    pub(crate) infantry_scatter: f32,
    pub(crate) range: f32,
    pub(crate) speed: f32,
    pub(crate) pitch: [f32; 2],
    /// Its `AcceptableAimDelta` in degrees, 0 by default.
    pub(crate) aim_delta: f32,
    /// Its `LaserName`, the object of the beam its shot draws, and its `LaserBoneName`, the bone
    /// of its object's model the beam starts at, each none when it names none.
    pub(crate) laser: Option<String>,
    pub(crate) laser_bone: Option<String>,
    /// Whether its `DamageStatusType` is `FAERIE_FIRE`, the status a damage of `STATUS` sets on
    /// its victim for its amount in milliseconds (`ActiveBody::attemptDamage`).
    pub(crate) faerie_fire: bool,
    /// Its `RequestAssistRange`: how far about its object each shot at an object calls the
    /// object's own kind for help, none at 0 (`Weapon::processRequestAssistance`).
    pub(crate) assist_range: f32,
    pub(crate) anti_ground: bool,
    pub(crate) anti_air: bool,
    /// Its `AntiMine`: whether it reaches a mine and a demo trap, which an anti-ground weapon
    /// reaches too (`getVictimAntiMask`).
    pub(crate) anti_mine: bool,
    pub(crate) anti_projectiles: AntiProjectiles,
    pub(crate) affects: RadiusAffects,
    pub(crate) collides: CollideMask,
    pub(crate) at_self: bool,
    pub(crate) continuous_fire: ContinuousFire,
    pub(crate) upgrade: UpgradeBonus,
    pub(crate) min_range: f32,
    pub(crate) damage_type: DamageType,
    /// The death its damage kills by, its `DeathType`, `NORMAL` by default.
    pub(crate) death_type: DeathType,
    pub(crate) delay: ShotDelay,
    /// Its `ScatterTarget`s, each `X:` and `Y:`, in order.
    pub(crate) pattern: Vec<[f32; 2]>,
    /// Its `ScatterTargetScalar`, 0 by default.
    pub(crate) pattern_scale: f32,
    pub(crate) clip_size: i32,
    pub(crate) clip_reload_ms: i32,
    /// Whether its `AutoReloadsClip` is `RETURN_TO_BASE`: its clip reloads at its unit's home
    /// alone.
    pub(crate) reloads_at_home: bool,
    pub(crate) pre_attack_ms: i32,
    pub(crate) pre_attack_type: PrefireType,
    pub(crate) projectile: Option<String>,
    /// The object that draws its projectiles as a stream, its `ProjectileStreamName`, none for
    /// `NONE`.
    pub(crate) stream: Option<String>,
    /// The object creation lists it runs: its `ProjectileDetonationOCL`, where its projectile
    /// detonates, and its `FireOCL`, at its attacker as it fires (`Weapon::privateFireWeapon`);
    /// each none for `NONE`.
    pub(crate) detonation_list: Option<String>,
    pub(crate) fire_list: Option<String>,
    /// The effect list it plays as it fires, its `FireFX`; the one where its projectile
    /// detonates or its shot of no projectile strikes, its `ProjectileDetonationFX`; and the
    /// particle system its projectile carries, its `ProjectileExhaust`; each none for `NONE`.
    pub(crate) fire_fx: Option<String>,
    pub(crate) detonation_fx: Option<String>,
    pub(crate) exhaust: Option<String>,
    /// The audio event it plays as it fires, its `FireSound`, none for `NONE`; and its
    /// `FireSoundLoopTime`, in milliseconds, over which a weapon that fires again loops it, 0 for
    /// none.
    pub(crate) fire_sound: Option<String>,
    pub(crate) fire_sound_loop_ms: i32,
    /// Whether its primary damage falls to 0 past its primary radius at its secondary radius,
    /// its secondary damage the least it deals there, as a neutron missile's blast deals it,
    /// which no weapon's line writes (04-capabilities/combat.md, A ring may fall off).
    pub(crate) falls_off: bool,
}

/// How a weapon fires faster as it keeps firing, as `FiringTracker` reads its template: the shots
/// in a row past which its object reaches `CONTINUOUS_FIRE_MEAN` and `CONTINUOUS_FIRE_FAST`,
/// `ContinuousFireOne` and `ContinuousFireTwo`, 0 by default; the milliseconds its object keeps a
/// stage with no shot, `ContinuousFireCoast`; and each stage's bonus to each field of
/// `BonusField`, of its `WeaponBonus` lines, 1 by default, as `WeaponBonus` starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ContinuousFire {
    pub(crate) shots: [i32; 2],
    pub(crate) coast_ms: i32,
    bonuses: [[f32; BonusField::ALL.len()]; 2],
}

/// What a weapon's object gains with `PLAYER_UPGRADE`, as a `WeaponBonusUpgrade` sets it: its
/// bonus to each field of `BonusField`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct UpgradeBonus {
    bonuses: [f32; BonusField::ALL.len()],
}

/// A weapon's `RadiusDamageAffects`, of `TheWeaponAffectsMaskNames`: whom its radius damages, by
/// their relation to its unit, its unit itself, `SELF`, and whether it kills its own unit, spares
/// the units of its unit's own template, or spares the airborne; `ALLIES ENEMIES NEUTRALS` by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RadiusAffects {
    pub(crate) source: bool,
    pub(crate) allies: bool,
    pub(crate) enemies: bool,
    pub(crate) neutrals: bool,
    pub(crate) suicide: bool,
    pub(crate) not_similar: bool,
    pub(crate) not_airborne: bool,
}

/// A weapon's `ProjectileCollidesWith`, of `TheWeaponCollideMaskNames`: what its projectile
/// detonates on in its way, `STRUCTURES` by default (`shouldProjectileCollideWith`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CollideMask {
    pub(crate) allies: bool,
    pub(crate) enemies: bool,
    pub(crate) structures: bool,
    pub(crate) shrubbery: bool,
    pub(crate) projectiles: bool,
    pub(crate) walls: bool,
    pub(crate) small_missiles: bool,
    pub(crate) ballistic_missiles: bool,
    pub(crate) controlled_structures: bool,
}

/// The projectiles a weapon may hit, of its anti mask: a small missile, `AntiSmallMissile`, a
/// ballistic one, `AntiBallisticMissile`, and any other, `AntiProjectile`, none by default, as a
/// victim of `SMALL_MISSILE`, then of `BALLISTIC_MISSILE`, then of `PROJECTILE` asks for each
/// (`getVictimAntiMask`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AntiProjectiles {
    pub(crate) small_missile: bool,
    pub(crate) ballistic_missile: bool,
    pub(crate) other: bool,
}

impl AntiProjectiles {
    /// A weapon of no projectile its target, the template's start.
    pub(crate) const NONE: Self = Self {
        small_missile: false,
        ballistic_missile: false,
        other: false,
    };
}

/// What starts a weapon's `PreAttackDelay` again, its `PreAttackType` (`WeaponPrefireType`): each
/// shot, each target, or each clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrefireType {
    Shot,
    Attack,
    Clip,
}

impl PrefireType {
    /// Each type by its name, of `TheWeaponPrefireNames`.
    const NAMED: [(&'static str, Self); 3] = [
        ("PER_SHOT", Self::Shot),
        ("PER_ATTACK", Self::Attack),
        ("PER_CLIP", Self::Clip),
    ];
}

/// A weapon's `DelayBetweenShots`: one time in milliseconds, or a range of `Min:` and `Max:`, of
/// which the game draws one for each shot (`WeaponTemplate::parseShotDelay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShotDelay {
    Fixed(i32),
    Random { min: i32, max: i32 },
}

impl Default for IniWeapon {
    fn default() -> Self {
        Self {
            damage: 0.0,
            radius: 0.0,
            secondary_damage: 0.0,
            secondary_radius: 0.0,
            scatter: 0.0,
            infantry_scatter: 0.0,
            range: 0.0,
            speed: Self::INSTANT,
            pitch: [-180.0, 180.0],
            aim_delta: 0.0,
            laser: None,
            laser_bone: None,
            faerie_fire: false,
            assist_range: 0.0,
            anti_ground: true,
            anti_air: false,
            anti_mine: false,
            anti_projectiles: AntiProjectiles::NONE,
            affects: RadiusAffects::DEFAULT,
            collides: CollideMask::DEFAULT,
            at_self: false,
            continuous_fire: ContinuousFire::default(),
            upgrade: UpgradeBonus::default(),
            min_range: 0.0,
            damage_type: DamageType::Explosion,
            death_type: DeathType::Normal,
            delay: ShotDelay::default(),
            pattern: Vec::new(),
            pattern_scale: 0.0,
            clip_size: 0,
            clip_reload_ms: 0,
            reloads_at_home: false,
            pre_attack_ms: 0,
            pre_attack_type: PrefireType::Shot,
            projectile: None,
            stream: None,
            detonation_list: None,
            fire_list: None,
            fire_fx: None,
            detonation_fx: None,
            fire_sound: None,
            fire_sound_loop_ms: 0,
            falls_off: false,
            exhaust: None,
        }
    }
}

impl Default for ShotDelay {
    fn default() -> Self {
        Self::Fixed(0)
    }
}

impl WeaponIni {
    /// Reads one INI file, adding its weapons to those read before: one read again keeps its
    /// fields and takes the new ones.
    pub(crate) fn read(&mut self, bytes: &[u8]) -> Result<(), IniError> {
        for block in IniText::of(bytes).lines().blocks(BlockKinds::One("weapon")) {
            let block = block?;
            let weapon = self.weapons.entry(block.name()?.to_owned()).or_default();
            for line in &block.fields {
                weapon.field(line.word(), line)?;
            }
        }
        Ok(())
    }

    /// The weapon `name`; none for a name no file defines.
    pub(crate) fn get(&self, name: &str) -> Option<&IniWeapon> {
        self.weapons.get(name)
    }

    /// Adds to `objects` the blast object of each object of a neutron missile's death, and its
    /// weapons to these, unless an object or a weapon of the name is read, which no install
    /// holds.
    pub(crate) fn add_neutron_blasts(&mut self, objects: &mut ObjectFiles) {
        for blast in NeutronBlast::of_all(objects) {
            let free = objects.named(&blast.object.name).is_none()
                && (blast.weapons.iter()).all(|weapon| !self.weapons.contains_key(&weapon.name));
            if free {
                let weapons = blast.weapons.iter();
                let made =
                    weapons.map(|weapon| (weapon.name.clone(), IniWeapon::of_blast(&weapon.shot)));
                self.weapons.extend(made);
                objects.add(blast.object);
            }
        }
    }

    /// Adds to `objects` the beam object of each object of a cannon, and its weapon to these,
    /// unless an object or a weapon of the name is read, which no install holds
    /// (09-zero-hour.md, The Particle Cannon's beam is a unit its building drives).
    pub(crate) fn add_uplink_beams(&mut self, objects: &mut ObjectFiles) {
        for beam in UplinkBeam::of_all(objects) {
            let free = objects.named(&beam.object.name).is_none()
                && !self.weapons.contains_key(&beam.weapon);
            if free {
                self.weapons
                    .insert(beam.weapon, IniWeapon::of_beam(beam.pulse));
                objects.add(beam.object);
            }
        }
    }

    /// Its weapons, by their names.
    pub(crate) const fn weapons(&self) -> &BTreeMap<String, IniWeapon> {
        &self.weapons
    }

    /// Gives each weapon that deals nothing of its own, by neither damage nor a detonation's
    /// list, and fires a projectile whose object, of `objects`, fires one weapon as it dies, of
    /// every death and from its creation, that death weapon's blast as its own detonation's
    /// (09-zero-hour.md, A missile of no damage detonates its death weapon).
    pub(crate) fn take_death_weapons(&mut self, objects: &ObjectIni) {
        let mut taken = Vec::new();
        for (name, weapon) in &self.weapons {
            let own = weapon.damage != 0.0
                || weapon.secondary_damage != 0.0
                || weapon.detonation_list.is_some();
            let object = weapon
                .projectile
                .as_deref()
                .and_then(|name| objects.named(name));
            let Some(object) = object.filter(|_| !own) else {
                continue;
            };
            let mut deaths = object.death_weapons().iter().filter(|module| {
                module.starts_active
                    && module.regular
                    && !module.status
                    && module.deaths == DeathTypes::ALL
            });
            let death = deaths.next().and_then(|module| module.weapon.as_deref());
            let death = death.filter(|_| deaths.next().is_none());
            if let Some(death) = death.and_then(|death| self.get(death)) {
                taken.push((name.clone(), death.clone()));
            }
        }
        for (name, death) in taken {
            let weapon = self.weapons.get_mut(&name).expect("a weapon taken is held");
            weapon.damage = death.damage;
            weapon.radius = death.radius;
            weapon.secondary_damage = death.secondary_damage;
            weapon.secondary_radius = death.secondary_radius;
            weapon.damage_type = death.damage_type;
            weapon.death_type = death.death_type;
            weapon.faerie_fire = death.faerie_fire;
            weapon.affects = death.affects;
            weapon.detonation_list = death.fire_list;
            weapon.detonation_fx = weapon.detonation_fx.take().or(death.fire_fx);
        }
    }
}

impl IniWeapon {
    /// The weapon of a neutron blast object's `shot`: a blast deals its most within its inner
    /// radius and falls off to 0 a hundredth past its outer, at least its least, as an explosion
    /// (04-capabilities/combat.md, A ring may fall off); the midpoint makes its list.
    fn of_blast(shot: &BlastShot) -> Self {
        match shot {
            BlastShot::Blast { blast, wait_ms } => Self {
                damage: blast.max_damage,
                radius: blast.inner,
                secondary_damage: blast.min_damage,
                secondary_radius: blast.outer,
                falls_off: true,
                damage_type: DamageType::Explosion,
                death_type: DeathType::Exploded,
                delay: ShotDelay::Fixed(wait_ms.ceil() as i32),
                ..Self::default()
            },
            BlastShot::Midpoint { list } => Self {
                fire_list: Some(list.clone()),
                ..Self::default()
            },
        }
    }

    /// The weapon of a beam's `pulse`, its radius its range (09-zero-hour.md, The Particle
    /// Cannon's beam is a unit its building drives).
    fn of_beam(pulse: BeamPulse) -> Self {
        Self {
            damage: pulse.damage,
            radius: pulse.radius,
            range: pulse.radius,
            damage_type: pulse.damage_type,
            death_type: pulse.death_type,
            delay: ShotDelay::Fixed(pulse.wait_ms.ceil() as i32),
            ..Self::default()
        }
    }

    /// A template's default `WeaponSpeed`, 999,999 units a second, which the game holds
    /// "effectively instant".
    pub(crate) const INSTANT: f32 = 999_999.0;

    /// Whether a holder that needs a line of sight tests the terrain's line for it: it may strike
    /// the ground, as no line is tested to a target well above the terrain, and it is no contact
    /// weapon, which reaches less than a pathfinding cell of 10 with its range stretched by 5 %,
    /// as `WeaponTemplate::isContactWeapon` tests it (`AIAttackApproachTargetState`).
    pub(crate) fn tests_line(&self) -> bool {
        self.anti_ground && self.range * 1.05 >= 10.0
    }

    /// Takes the line of `word`, a field the import reads or another.
    fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let named = || Ok::<_, IniError>(at.named()?.map(str::to_owned));
        match word {
            "primarydamage" => self.damage = at.real()?,
            "primarydamageradius" => self.radius = at.real()?,
            "secondarydamage" => self.secondary_damage = at.real()?,
            "secondarydamageradius" => self.secondary_radius = at.real()?,
            "scatterradius" => self.scatter = at.real()?,
            "scatterradiusvsinfantry" => self.infantry_scatter = at.real()?,
            "attackrange" => self.range = at.real()?,
            "weaponspeed" => self.speed = at.real()?,
            "mintargetpitch" => self.pitch[0] = at.real()?,
            "maxtargetpitch" => self.pitch[1] = at.real()?,
            "acceptableaimdelta" => self.aim_delta = at.real()?,
            "lasername" => self.laser = at.tokens.get(1).map(|&name| name.to_owned()),
            "laserbonename" => self.laser_bone = at.tokens.get(1).map(|&name| name.to_owned()),
            "damagestatustype" => {
                self.faerie_fire = at.value()?.eq_ignore_ascii_case("FAERIE_FIRE");
            }
            "requestassistrange" => self.assist_range = at.real()?,
            "antiground" => self.anti_ground = at.yes()?,
            "antiairbornevehicle" => self.anti_air = at.yes()?,
            "antimine" => self.anti_mine = at.yes()?,
            "antismallmissile" => self.anti_projectiles.small_missile = at.yes()?,
            "antiballisticmissile" => self.anti_projectiles.ballistic_missile = at.yes()?,
            "antiprojectile" => self.anti_projectiles.other = at.yes()?,
            "radiusdamageaffects" => at.set_flags(&mut self.affects)?,
            "projectilecollideswith" => at.set_flags(&mut self.collides)?,
            "damagedealtatselfposition" => self.at_self = at.yes()?,
            "continuousfireone" => self.continuous_fire.shots[0] = at.int()?,
            "continuousfiretwo" => self.continuous_fire.shots[1] = at.int()?,
            "continuousfirecoast" => self.continuous_fire.coast_ms = at.int()?,
            "weaponbonus" => self.bonus(at)?,
            "minimumattackrange" => self.min_range = at.real()?,
            "damagetype" => {
                self.damage_type =
                    DamageType::of(at.value()?).ok_or(IniError::NotListed { line: at.number })?;
            }
            "deathtype" => self.death_type = DeathType::read(at)?,
            "delaybetweenshots" => {
                let value = at.value()?;
                self.delay = if value.to_ascii_lowercase().starts_with("min") {
                    let [min, max] = at.int_coord(["min", "max"])?;
                    ShotDelay::Random { min, max }
                } else {
                    ShotDelay::Fixed(at.int()?)
                };
            }
            "scattertarget" => self.pattern.push(at.coord(["x", "y"])?),
            "scattertargetscalar" => self.pattern_scale = at.real()?,
            "clipsize" => self.clip_size = at.int()?,
            "clipreloadtime" => self.clip_reload_ms = at.int()?,
            "autoreloadsclip" => {
                self.reloads_at_home = at.value()?.eq_ignore_ascii_case("return_to_base");
            }
            "preattackdelay" => self.pre_attack_ms = at.int()?,
            "preattacktype" => {
                self.pre_attack_type = at.listed(&PrefireType::NAMED)?;
            }
            "projectileobject" => self.projectile = named()?,
            "projectilestreamname" => self.stream = named()?,
            "projectiledetonationocl" => self.detonation_list = named()?,
            "fireocl" => self.fire_list = named()?,
            "firefx" => self.fire_fx = named()?,
            "projectiledetonationfx" => self.detonation_fx = named()?,
            "projectileexhaust" => self.exhaust = named()?,
            "firesound" => self.fire_sound = named()?,
            "firesoundlooptime" => self.fire_sound_loop_ms = at.int()?,
            _ => {}
        }
        Ok(())
    }
}

impl Default for ContinuousFire {
    fn default() -> Self {
        Self {
            shots: [0; 2],
            coast_ms: 0,
            bonuses: [[1.0; BonusField::ALL.len()]; 2],
        }
    }
}

impl Default for UpgradeBonus {
    fn default() -> Self {
        Self {
            bonuses: [1.0; BonusField::ALL.len()],
        }
    }
}

impl UpgradeBonus {
    /// Its bonus to the damage.
    pub(crate) const fn damage(&self) -> f32 {
        self.bonuses[BonusField::Damage.index()]
    }

    /// Whether it changes a field other than the damage, its bonus to it not 1.
    pub(crate) fn changes_other_fields(&self) -> bool {
        let mut fields = self.bonuses.iter().enumerate();
        fields.any(|(at, &bonus)| at != BonusField::Damage.index() && bonus != 1.0)
    }
}

impl ContinuousFire {
    /// The rate of fire each stage gives, `MEAN`'s and `FAST`'s.
    pub(crate) const fn rates(&self) -> [f32; 2] {
        let rate = BonusField::RateOfFire.index();
        [self.bonuses[0][rate], self.bonuses[1][rate]]
    }

    /// Whether a stage changes a field other than the rate of fire, its bonus to it not 1.
    pub(crate) fn changes_other_fields(&self) -> bool {
        self.bonuses.iter().any(|fields| {
            let mut fields = fields.iter().enumerate();
            fields.any(|(at, &bonus)| at != BonusField::RateOfFire.index() && bonus != 1.0)
        })
    }
}

impl IniWeapon {
    /// Takes a `WeaponBonus` line, its condition, its field and its percent, as
    /// `WeaponBonusSet::parseWeaponBonusSet` sets one field of one condition, a later line of the
    /// same over the earlier, keeping the continuous-fire stages' and `PLAYER_UPGRADE`'s; a name
    /// of no list fails the read, as `INI::scanIndexList` does.
    fn bonus(&mut self, at: &IniLine<'_>) -> Result<(), IniError> {
        let WeaponBonusLine {
            condition,
            field,
            value,
        } = WeaponBonusLine::read(at)?;
        let stages = &mut self.continuous_fire.bonuses;
        match condition {
            BonusCondition::PlayerUpgrade => self.upgrade.bonuses[field.index()] = value,
            BonusCondition::ContinuousFireMean => stages[0][field.index()] = value,
            BonusCondition::ContinuousFireFast => stages[1][field.index()] = value,
            _ => {}
        }
        Ok(())
    }
}

impl RadiusAffects {
    /// `DEFAULT_AFFECTS_MASK`.
    const DEFAULT: Self = Self {
        allies: true,
        enemies: true,
        neutrals: true,
        ..Self::NONE
    };

    pub(crate) const NONE: Self = Self {
        source: false,
        allies: false,
        enemies: false,
        neutrals: false,
        suicide: false,
        not_similar: false,
        not_airborne: false,
    };
}

impl FlagSet for RadiusAffects {
    fn clear(&mut self) {
        *self = Self::NONE;
    }

    /// One of the game's names; another is refused, as `BitFlags::parse` refuses it.
    fn set(&mut self, name: &str, on: bool) -> bool {
        let flag = match name.to_ascii_lowercase().as_str() {
            "self" => &mut self.source,
            "allies" => &mut self.allies,
            "enemies" => &mut self.enemies,
            "neutrals" => &mut self.neutrals,
            "suicide" => &mut self.suicide,
            "not_similar" => &mut self.not_similar,
            "not_airborne" => &mut self.not_airborne,
            _ => return false,
        };
        *flag = on;
        true
    }
}

impl CollideMask {
    /// `DEFAULT_COLLIDE_MASK`.
    const DEFAULT: Self = Self {
        structures: true,
        ..Self::NONE
    };

    const NONE: Self = Self {
        allies: false,
        enemies: false,
        structures: false,
        shrubbery: false,
        projectiles: false,
        walls: false,
        small_missiles: false,
        ballistic_missiles: false,
        controlled_structures: false,
    };
}

impl FlagSet for CollideMask {
    fn clear(&mut self) {
        *self = Self::NONE;
    }

    /// One of the game's names; another is refused, as `BitFlags::parse` refuses it.
    fn set(&mut self, name: &str, on: bool) -> bool {
        let flag = match name.to_ascii_lowercase().as_str() {
            "allies" => &mut self.allies,
            "enemies" => &mut self.enemies,
            "structures" => &mut self.structures,
            "shrubbery" => &mut self.shrubbery,
            "projectiles" => &mut self.projectiles,
            "walls" => &mut self.walls,
            "small_missiles" => &mut self.small_missiles,
            "ballistic_missiles" => &mut self.ballistic_missiles,
            "controlled_structures" => &mut self.controlled_structures,
            _ => return false,
        };
        *flag = on;
        true
    }
}

#[cfg(test)]
pub(crate) mod samples {
    /// `Data\INI\Weapon.ini` of the fixture install: a rifle that fires a clip of 3 at once, a
    /// cannon that fires a shell of a radius, a scatter at infantry, a bound pitch and an aim of
    /// 30°, a launcher
    /// of a rocket, a phantom of a projectile no file defines, a lobber whose radius spares its own
    /// kind, a popper whose shell detonates on shrubbery, a flamer of a radius, a knife that waits
    /// before it strikes, a mortar of a minimum range, a pistol of a random delay, a marker of no
    /// delay, a shotgun of a second radius, a gatling that scatters at infantry, a bolt of a set
    /// speed, which may delay its damage, a stinger that hits no ground, a blast that kills its own
    /// unit, a pulse dealt at its own place, a minigun that fires faster as it keeps firing, a
    /// disabler of subdual damage, a mender of healing damage, and a beam of the bolt's speed, a
    /// laser, which does not delay its damage.
    pub(crate) const WEAPONS: &str = "Weapon RangerRifle\r
  PrimaryDamage = 5.0\r
  PrimaryDamageRadius = 0.0\r
  AttackRange = 100.0\r
  DamageType = SMALL_ARMS\r
  DelayBetweenShots = 100 ; ms\r
  ClipSize = 3\r
  ClipReloadTime = 700\r
  ProjectileObject = NONE\r
End\r
Weapon TankCannon\r
  PrimaryDamage = 60\r
  PrimaryDamageRadius = 5\r
  ScatterRadiusVsInfantry = 10\r
  AttackRange = 150\r
  MinTargetPitch = -15\r
  MaxTargetPitch = 15\r
  AcceptableAimDelta = 30\r
  DamageType = ARMOR_PIERCING\r
  DeathType = exploded\r
  WeaponSpeed = 400\r
  DelayBetweenShots = 2000\r
  ProjectileObject = TankShell\r
  FireFX = FX_TankFire\r
  FireSound = TankCannonFire\r
  FireSoundLoopTime = 80\r
  ProjectileDetonationFX = FX_TankHit\r
  ProjectileExhaust = NONE\r
  RadiusDamageAffects = ALLIES ENEMIES NEUTRALS\r
  ProjectileCollidesWith = STRUCTURES WALLS\r
End\r
Weapon Launcher\r
  PrimaryDamage = 40\r
  AttackRange = 200\r
  DelayBetweenShots = 1000\r
  ProjectileObject = Rocket\r
End\r
Weapon Phantom\r
  PrimaryDamage = 40\r
  AttackRange = 200\r
  DelayBetweenShots = 1000\r
  ProjectileObject = NoSuchShell\r
End\r
Weapon Lobber\r
  PrimaryDamage = 20\r
  PrimaryDamageRadius = 10\r
  AttackRange = 200\r
  DelayBetweenShots = 1000\r
  ProjectileObject = TankShell\r
  RadiusDamageAffects = ENEMIES NOT_SIMILAR\r
End\r
Weapon Popper\r
  PrimaryDamage = 20\r
  AttackRange = 200\r
  DelayBetweenShots = 1000\r
  ProjectileObject = TankShell\r
  ProjectileCollidesWith = STRUCTURES SHRUBBERY\r
End\r
Weapon Flamer\r
  PrimaryDamage = 10\r
  PrimaryDamageRadius = 5\r
  AttackRange = 60\r
  DamageType = FLAME\r
  DelayBetweenShots = 300\r
End\r
Weapon Knife\r
  PrimaryDamage = 30\r
  AttackRange = 10\r
  DamageType = MELEE\r
  DelayBetweenShots = 1000\r
  PreAttackDelay = 833\r
  PreAttackType = PER_ATTACK\r
End\r
Weapon Mortar\r
  PrimaryDamage = 40\r
  AttackRange = 300\r
  MinimumAttackRange = 50\r
  DelayBetweenShots = 3000\r
End\r
Weapon Pistol\r
  PrimaryDamage = 4\r
  AttackRange = 90\r
  DamageType = small_arms\r
  DelayBetweenShots = Min:200 Max:400\r
End\r
Weapon Marker\r
  PrimaryDamage = 0\r
  AttackRange = 50\r
End\r
Weapon Shotgun\r
  PrimaryDamage = 20\r
  SecondaryDamage = 5\r
  SecondaryDamageRadius = 4\r
  AttackRange = 40\r
  DelayBetweenShots = 1000\r
End\r
Weapon Gatling\r
  PrimaryDamage = 2\r
  ScatterRadiusVsInfantry = 3\r
  AttackRange = 120\r
  DelayBetweenShots = 100\r
End\r
Weapon Bolt\r
  PrimaryDamage = 30\r
  AttackRange = 100\r
  WeaponSpeed = 2400\r
  DelayBetweenShots = 1000\r
  WeaponBonus = PLAYER_UPGRADE DAMAGE 125%\r
End\r
Weapon Stinger\r
  PrimaryDamage = 30\r
  AttackRange = 300\r
  AntiGround = No\r
  AntiAirborneVehicle = Yes\r
  DelayBetweenShots = 1000\r
End\r
Weapon JetMissile\r
  PrimaryDamage = 100\r
  AttackRange = 320\r
  DelayBetweenShots = 150\r
  ClipSize = 4\r
  ClipReloadTime = 8000\r
  AutoReloadsClip = RETURN_TO_BASE\r
End\r
Weapon Interceptor\r
  PrimaryDamage = 10\r
  AttackRange = 200\r
  AntiGround = No\r
  AntiProjectile = Yes\r
  DelayBetweenShots = 1000\r
End\r
Weapon Dud\r
  PrimaryDamage = 10\r
  AttackRange = 200\r
  AntiGround = No\r
  DelayBetweenShots = 1000\r
End\r
Weapon Blast\r
  PrimaryDamage = 500\r
  AttackRange = 5\r
  RadiusDamageAffects = ALLIES ENEMIES SUICIDE\r
  DelayBetweenShots = 1000\r
End\r
Weapon Terrorist\r
  PrimaryDamage = 999999\r
  PrimaryDamageRadius = 1\r
  AttackRange = 1\r
  DamageDealtAtSelfPosition = Yes\r
  RadiusDamageAffects = SELF SUICIDE\r
  DelayBetweenShots = 0\r
End\r
Weapon CarBomb\r
  PrimaryDamage = 700\r
  PrimaryDamageRadius = 20\r
  AttackRange = 5\r
  DamageDealtAtSelfPosition = Yes\r
  RadiusDamageAffects = SELF SUICIDE ALLIES ENEMIES NEUTRALS NOT_SIMILAR\r
  DelayBetweenShots = 0\r
End\r
Weapon Shelled\r
  PrimaryDamage = 50\r
  PrimaryDamageRadius = 10\r
  AttackRange = 30\r
  RadiusDamageAffects = SUICIDE ENEMIES NEUTRALS\r
  DelayBetweenShots = 1000\r
End\r
Weapon Pulse\r
  PrimaryDamage = 50\r
  PrimaryDamageRadius = 10\r
  AttackRange = 30\r
  DamageDealtAtSelfPosition = Yes\r
  DelayBetweenShots = 1000\r
End\r
Weapon Minigun\r
  PrimaryDamage = 1\r
  AttackRange = 150\r
  DamageType = GATTLING\r
  DelayBetweenShots = 250\r
  ContinuousFireOne = 1\r
  ContinuousFireTwo = 5\r
  ContinuousFireCoast = 2000\r
  WeaponBonus = CONTINUOUS_FIRE_MEAN RATE_OF_FIRE 200%\r
  WeaponBonus = continuous_fire_fast rate_of_fire 300%\r
  WeaponBonus = PLAYER_UPGRADE DAMAGE 125%\r
End\r
Weapon Spinner\r
  PrimaryDamage = 1\r
  AttackRange = 150\r
  DelayBetweenShots = 250\r
  ContinuousFireOne = 2\r
  ContinuousFireTwo = 4\r
  ContinuousFireCoast = 1000\r
  WeaponBonus = CONTINUOUS_FIRE_MEAN RATE_OF_FIRE 150%\r
  WeaponBonus = CONTINUOUS_FIRE_FAST RATE_OF_FIRE 200%\r
  WeaponBonus = CONTINUOUS_FIRE_FAST DAMAGE 150%\r
End\r
Weapon Disabler\r
  PrimaryDamage = 100\r
  AttackRange = 150\r
  DamageType = SUBDUAL_VEHICLE\r
  DelayBetweenShots = 100\r
End\r
Weapon Designator\r
  PrimaryDamage = 200\r
  AttackRange = 200\r
  DamageType = STATUS\r
  DamageStatusType = faerie_fire\r
  DelayBetweenShots = 200\r
End\r
Weapon Stunner\r
  PrimaryDamage = 200\r
  AttackRange = 200\r
  DamageType = STATUS\r
  DamageStatusType = UNDER_POWERED\r
  DelayBetweenShots = 200\r
End\r
Weapon Mender\r
  PrimaryDamage = 5\r
  AttackRange = 50\r
  DamageType = HEALING\r
  DelayBetweenShots = 1000\r
End\r
Weapon Beam\r
  PrimaryDamage = 30\r
  AttackRange = 100\r
  WeaponSpeed = 2400\r
  LaserName = BeamLaser\r
  LaserBoneName = Muzzle01\r
  DelayBetweenShots = 1000\r
End\r
";
}

#[cfg(test)]
mod tests;
