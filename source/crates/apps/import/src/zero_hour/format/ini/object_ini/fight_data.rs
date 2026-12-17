use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagSet, IniLine};
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::module_class::AiClass;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;
use crate::zero_hour::format::ini::object_ini::set_condition::{
    SetConditions, SetConditionsReader, SetKind,
};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// What an object gives combat, as `ThingTemplate` and its modules read it: its body, none with
/// none, its weapon sets and armor sets in the order it gives them, each appended as
/// `parseWeaponTemplateSet` and `parseArmorTemplateSet` append them, its shell's flight, of a
/// `DumbProjectileBehavior`, its missile's, of a `MissileAIUpdate` or a `NeutronMissileUpdate`,
/// whether it has an AI module,
/// the first turret and the idle scan of its AI module, and its `JetAIUpdate`'s sortie, none for
/// another AI. A reskin keeps
/// its base's, as its table sets none of them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct FightData {
    pub(crate) body: Option<IniBody>,
    pub(crate) weapon_sets: Vec<WeaponSet>,
    pub(crate) armor_sets: Vec<ArmorSet>,
    pub(crate) shell: Option<IniShell>,
    pub(crate) missile: Option<IniMissile>,
    pub(crate) neutron: Option<IniNeutronMissile>,
    pub(crate) turret: Option<IniTurret>,
    pub(crate) ai: bool,
    pub(crate) scan: IniScan,
    pub(crate) jet: Option<IniJet>,
    /// A `DeliverPayloadAIUpdate`'s `DoorDelay`, in milliseconds, 0 by default; none of no such
    /// module.
    pub(crate) delivery: Option<f32>,
    /// A `DeployStyleAIUpdate`'s `UnpackTime` and `PackTime`, in milliseconds, 0 by default;
    /// none of no such module.
    pub(crate) deploy: Option<IniDeploy>,
    /// An `AssaultTransportAIUpdate`'s `MembersGetHealedAtLifeRatio`, the share of its riders'
    /// life above which they leave to fight, 0 by default; none of no such module.
    pub(crate) assault: Option<f32>,
}

/// A `JetAIUpdate`'s sortie: its `TakeoffPause` and its `ReturnToBaseIdleTime`, each in
/// milliseconds, its `OutOfAmmoDamagePerSecond`, a percent as a fraction of 1, the set it attacks
/// by, its `AttackLocomotorType`, and the milliseconds it keeps it after, its
/// `AttackLocomotorPersistTime`, and the set it flies home empty by, its
/// `ReturnForAmmoLocomotorType`, and the meters along its facing a shot at it aims as it attacks,
/// its `SneakyOffsetWhenAttacking`, and the milliseconds that holds after, its
/// `AttackersMissPersistTime`, each 0 or `SET_NORMAL` by default, as the module's data starts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct IniJet {
    pub(crate) takeoff_pause_ms: i32,
    pub(crate) idle_ms: i32,
    pub(crate) out_of_ammo_damage: f32,
    pub(crate) attack_set: IniLocomotorSet,
    pub(crate) attack_persist_ms: i32,
    pub(crate) home_set: IniLocomotorSet,
    pub(crate) sneaky_offset: f32,
    pub(crate) attackers_miss_ms: i32,
}

/// A `DeployStyleAIUpdate`'s times, as `DeployStyleAIUpdateModuleData` reads them: its
/// `UnpackTime` and its `PackTime`, in milliseconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IniDeploy {
    pub(crate) unpack_ms: i32,
    pub(crate) pack_ms: i32,
}

/// An AI module's idle scan, as `AIUpdateModuleData` reads it: whether `AutoAcquireEnemiesWhenIdle`
/// holds `YES`, `ATTACK_BUILDINGS` and `Stealthed`, which lets it scan while stealthed, none by
/// default, and its `MoodAttackCheckRate` in milliseconds, 2,000 by default, the 60 frames of
/// `LOGICFRAMES_PER_SECOND * 2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniScan {
    pub(crate) idle: bool,
    pub(crate) attack_buildings: bool,
    pub(crate) stealthed: bool,
    pub(crate) check_rate_ms: i32,
}

/// A projectile object's `DumbProjectileBehavior`, as `DumbProjectileBehaviorModuleData` reads it,
/// each its default when absent: its curve's inner points, their heights above the way's highest
/// and their fractions of the way, how far its end follows its victim a second, its life in
/// milliseconds, 10 seconds by default, whether its detonation kills it, `DetonateCallsKill`, no
/// by default, which else destroys it with no death, and the riders it kills in a garrison it
/// strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniShell {
    pub(crate) first_height: f32,
    pub(crate) second_height: f32,
    pub(crate) first_indent: f32,
    pub(crate) second_indent: f32,
    pub(crate) follow: f32,
    pub(crate) lifespan_ms: i32,
    pub(crate) detonation_kills: bool,
    pub(crate) garrison_kill: IniGarrisonKill,
}

/// A projectile object's `MissileAIUpdate`, as `MissileAIUpdateModuleData` reads it, each its
/// default when absent: whether it follows its victim, `TryToFollowTarget`, yes by default; its
/// `IgnitionDelay` in milliseconds, 0 by default; its `FuelLifetime` in milliseconds, 0 by
/// default, a fuel of 0 lasting for ever; whether it detonates as its fuel runs out,
/// `DetonateOnNoFuel`, no by default; its `InitialVelocity` in units a second; its
/// `DistanceToTravelBeforeTurning`, its `DistanceToTargetBeforeDiving` and its
/// `DistanceToTargetForLock`, 75 by default; whether it flies at its weapon's `WeaponSpeed`,
/// `UseWeaponSpeed`; whether its detonation kills it, `DetonateCallsKill`, no by default, which
/// else destroys it with no death; and the riders it kills in a garrison it strikes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniMissile {
    pub(crate) follow: bool,
    pub(crate) ignition_ms: i32,
    pub(crate) fuel_ms: i32,
    pub(crate) detonates_on_no_fuel: bool,
    pub(crate) initial_velocity: f32,
    pub(crate) straight: f32,
    pub(crate) dive: f32,
    pub(crate) lock: f32,
    pub(crate) use_weapon_speed: bool,
    pub(crate) detonation_kills: bool,
    pub(crate) garrison_kill: IniGarrisonKill,
}

/// A projectile object's `NeutronMissileUpdate`, as `NeutronMissileUpdateModuleData` reads it,
/// each its default when absent: its `DistanceToTravelBeforeTurning`, 0 by default; its
/// `MaxTurnRate` in degrees a second, 999 radians a frame by default; its `ForwardDamping`, 0 by
/// default, the share of its velocity it loses each frame, and its `RelativeSpeed`, 1 by default,
/// what it gains each frame along its heading, in world units a frame; and its
/// `TargetFromDirectlyAbove`, 0 by default, the height over its target it flies to before it falls
/// (`NeutronMissileUpdate::doAttack`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniNeutronMissile {
    pub(crate) straight: f32,
    pub(crate) turn_rate: f32,
    pub(crate) damping: f32,
    pub(crate) relative_speed: f32,
    pub(crate) above: f32,
}

/// The riders a missile kills in a garrison it strikes: `GarrisonHitKillCount` of them, none by
/// default, of every kind of `GarrisonHitKillRequiredKindOf` and none of
/// `GarrisonHitKillForbiddenKindOf`, as `isKindOfMulti` tests them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IniGarrisonKill {
    pub(crate) count: i32,
    pub(crate) required: KindMask,
    pub(crate) forbidden: KindMask,
}

/// An AI module's `Turret`, as `TurretAIData` reads it: its `TurretTurnRate` in degrees a second,
/// 0.01 radians a frame by default, the weapon slots it carries, `ControlledWeaponSlots`, none by
/// default, its pitch, when it `AllowsPitch`, and its sweep of each weapon slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniTurret {
    pub(crate) turn_rate: f32,
    pub(crate) slots: [bool; WeaponSlot::ALL.len()],
    pub(crate) allows_pitch: bool,
    pub(crate) pitch: IniTurretPitch,
    pub(crate) sweeps: [IniTurretSweep; WeaponSlot::ALL.len()],
}

/// A turret's sweep of a weapon slot, as `TurretAIData` reads it: its `TurretFireAngleSweep` in
/// degrees, 0 by default, which sweeps nothing, and its `TurretSweepSpeedModifier`, 1 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniTurretSweep {
    pub(crate) deg: f32,
    pub(crate) speed: f32,
}

/// A turret's pitch, as `TurretAIData` reads it: its `TurretPitchRate` in degrees a second, 0.01
/// radians a frame by default; and in degrees, its `FirePitch`, which it fires at when above 0,
/// its `MinPhysicalPitch` and its `NaturalTurretPitch`, each 0 by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniTurretPitch {
    pub(crate) rate: f32,
    pub(crate) fire: f32,
    pub(crate) least: f32,
    pub(crate) rest: f32,
}

/// An object's `Body` module: its kind, its `MaxHealth`, its `InitialHealth` and its
/// `SecondLifeMaxHealth`, 0 when absent, as `ActiveBodyModuleData` starts, but an undead body's
/// second life, 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniBody {
    pub(crate) kind: BodyKind,
    pub(crate) max: f32,
    pub(crate) initial: f32,
    pub(crate) second_life: f32,
}

/// A body module, of those the import reads as life: `ActiveBody`, `StructureBody` and
/// `HiveStructureBody`, a structure body whose damage to its spawns is a loss
/// (09-zero-hour.md, A hive is a structure), `UndeadBody`, which lives twice
/// (04-capabilities/combat.md, A type may live twice), `HighlanderBody`, which no damage but an
/// unresistable one kills, and `ImmortalBody`, which none kills (04-capabilities/combat.md, A type
/// may be undying); the other, `InactiveBody`, has no health at all (09-zero-hour.md, Life is the
/// original's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BodyKind {
    Active,
    Structure,
    Undead,
    Highlander,
    Immortal,
    Other,
}

/// A `WeaponSet`: the conditions it is for, and by slot, `PRIMARY`, `SECONDARY` then `TERTIARY`,
/// its weapons, none for a slot it leaves empty or names `NONE`; the kinds of its
/// `PreferredAgainst`, none for none; and whether its `AutoChooseSources` names no source, so the
/// game's choice never takes the slot's weapon, which fires only at a target a lock gives it
/// (`WeaponSet::chooseBestWeaponForTarget`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct WeaponSet {
    pub(crate) conditions: SetConditions,
    pub(crate) weapons: [Option<String>; WeaponSlot::ALL.len()],
    pub(crate) preferred: [Option<PreferredKinds>; WeaponSlot::ALL.len()],
    pub(crate) locked: [bool; WeaponSlot::ALL.len()],
}

/// The kinds of a weapon set's `PreferredAgainst`, a target of all of which the slot's weapon is
/// preferred against, as `isKindOfMulti` tests the mask: those the import has a tag of, and
/// whether it names another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct PreferredKinds {
    pub(crate) infantry: bool,
    pub(crate) vehicle: bool,
    pub(crate) structure: bool,
    pub(crate) aircraft: bool,
    pub(crate) other: bool,
}

/// An `ArmorSet`: the conditions it is for, and its armor, none for `NONE` or none named.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ArmorSet {
    pub(crate) conditions: SetConditions,
    pub(crate) armor: Option<String>,
}

/// A block of combat an object's reader is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FightBlock {
    Body,
    WeaponSet,
    ArmorSet,
    Shell,
    Missile,
    NeutronMissile,
    /// An AI module, which may hold a turret.
    Ai,
    /// An AI module's first `Turret`.
    Turret,
}

impl Default for IniScan {
    fn default() -> Self {
        Self {
            idle: false,
            attack_buildings: false,
            stealthed: false,
            check_rate_ms: 2000,
        }
    }
}

/// The names of `TheAutoAcquireEnemiesNames`, of either case, as `parseBitString32` reads them:
/// a name it does not list fails the read.
impl FlagSet for IniScan {
    fn clear(&mut self) {
        self.idle = false;
        self.attack_buildings = false;
        self.stealthed = false;
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        match name.to_ascii_lowercase().as_str() {
            "yes" => self.idle = on,
            "attack_buildings" => self.attack_buildings = on,
            "stealthed" => self.stealthed = on,
            "no" | "notwhileattacking" => {}
            _ => return false,
        }
        true
    }
}

/// A `KindOfMaskType`'s names, as `BitFlags::parse` reads them: any name is a kind.
impl FlagSet for PreferredKinds {
    fn clear(&mut self) {
        *self = Self::default();
    }

    fn set(&mut self, name: &str, on: bool) -> bool {
        let kind = match name.to_ascii_lowercase().as_str() {
            "infantry" => &mut self.infantry,
            "vehicle" => &mut self.vehicle,
            "structure" => &mut self.structure,
            "aircraft" => &mut self.aircraft,
            _ => &mut self.other,
        };
        *kind = on;
        true
    }
}

impl IniShell {
    /// `DEFAULT_MAX_LIFESPAN`, 10 seconds.
    const LIFESPAN_MS: i32 = 10_000;

    pub(super) const DEFAULT: Self = Self {
        first_height: 0.0,
        second_height: 0.0,
        first_indent: 0.0,
        second_indent: 0.0,
        follow: 0.0,
        lifespan_ms: Self::LIFESPAN_MS,
        detonation_kills: false,
        garrison_kill: IniGarrisonKill::NONE,
    };
}

impl IniGarrisonKill {
    pub(crate) const NONE: Self = Self {
        count: 0,
        required: KindMask::NONE,
        forbidden: KindMask::NONE,
    };

    /// Takes the projectile module's line of `word`, a field it reads or another.
    fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "garrisonhitkillcount" => self.count = at.int()?,
            "garrisonhitkillrequiredkindof" => self.required.set_by(at)?,
            "garrisonhitkillforbiddenkindof" => self.forbidden.set_by(at)?,
            _ => {}
        }
        Ok(())
    }
}

impl IniMissile {
    pub(super) const DEFAULT: Self = Self {
        follow: true,
        ignition_ms: 0,
        fuel_ms: 0,
        detonates_on_no_fuel: false,
        initial_velocity: 0.0,
        straight: 0.0,
        dive: 0.0,
        lock: 75.0,
        use_weapon_speed: false,
        detonation_kills: false,
        garrison_kill: IniGarrisonKill::NONE,
    };
}

impl IniNeutronMissile {
    pub(super) const DEFAULT: Self = Self {
        straight: 0.0,
        turn_rate: 999.0 * game_frames::PER_SECOND / (std::f32::consts::PI / 180.0),
        damping: 0.0,
        relative_speed: 1.0,
        above: 0.0,
    };
}

impl IniTurret {
    /// `DEFAULT_TURN_RATE`, 0.01 radians a frame at 30 frames a second, in degrees a second, each
    /// step in the game's `f32`; `DEFAULT_PITCH_RATE` is the same.
    fn default_turn_rate() -> f32 {
        0.01 * game_frames::PER_SECOND / (std::f32::consts::PI / 180.0)
    }
}

impl FightData {
    /// Whether its projectile's detonation kills it, its shell's or its missile's
    /// `DetonateCallsKill`, so its death modules run where it ends.
    pub(crate) fn detonation_kills(&self) -> bool {
        self.shell.is_some_and(|shell| shell.detonation_kills)
            || self.missile.is_some_and(|missile| missile.detonation_kills)
    }

    /// Its body of life: an active, a structure, an undead or a highlander one of more than 0
    /// health; none of another kind, which keeps its object alive by rules of its own
    /// (09-zero-hour.md, Life is the original's).
    pub(super) fn living_body(&self) -> Option<&IniBody> {
        let body = self.body.as_ref()?;
        let kind = !matches!(body.kind, BodyKind::Other);
        (kind && body.max > 0.0).then_some(body)
    }

    /// The block a line of an object's own block of `word` and `tokens` opens, of those combat
    /// reads that are no behavior module's, once it began it; none for another line. `Body` opens
    /// with its module's name, `WeaponSet` and `ArmorSet` alone on their line.
    pub(crate) fn open(&mut self, word: &str, tokens: &[&str]) -> Option<FightBlock> {
        match word {
            "body" => {
                let kind = match tokens
                    .get(1)
                    .map(|kind| kind.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("activebody") => BodyKind::Active,
                    Some("structurebody" | "hivestructurebody") => BodyKind::Structure,
                    Some("undeadbody") => BodyKind::Undead,
                    Some("highlanderbody") => BodyKind::Highlander,
                    Some("immortalbody") => BodyKind::Immortal,
                    _ => BodyKind::Other,
                };
                // `UndeadBodyModuleData` starts its second life's most at 1.
                self.body = Some(IniBody {
                    kind,
                    max: 0.0,
                    initial: 0.0,
                    second_life: if kind == BodyKind::Undead { 1.0 } else { 0.0 },
                });
                Some(FightBlock::Body)
            }
            "weaponset" if tokens.len() == 1 => {
                self.weapon_sets.push(WeaponSet::default());
                Some(FightBlock::WeaponSet)
            }
            "armorset" if tokens.len() == 1 => {
                self.armor_sets.push(ArmorSet::default());
                Some(FightBlock::ArmorSet)
            }
            _ => None,
        }
    }

    /// Starts its AI module of `class`, as the game starts it: an object of one answers by
    /// itself, a jet's holds its sortie, a delivery's its doors' delay, and an assault
    /// transport's its riders' share of life.
    pub(crate) fn open_ai(&mut self, class: AiClass) {
        self.ai = true;
        match class {
            AiClass::Jet => self.jet = Some(IniJet::default()),
            AiClass::Delivery => self.delivery = Some(0.0),
            AiClass::AssaultTransport => self.assault = Some(0.0),
            AiClass::Deploy => self.deploy = Some(IniDeploy::default()),
            AiClass::SupplyTruck
            | AiClass::Worker
            | AiClass::Dozer
            | AiClass::Chinook
            | AiClass::HackInternet
            | AiClass::Other => {}
        }
    }

    /// Takes the line of `word` inside the block `block`, the last it opened; the block it opens
    /// inside it, of those combat reads: an AI module's first `Turret`, alone on its line.
    pub(crate) fn field(
        &mut self,
        block: FightBlock,
        word: &str,
        at: &IniLine<'_>,
    ) -> Result<Option<FightBlock>, IniError> {
        let named = |value: &str| (!value.eq_ignore_ascii_case("none")).then(|| value.to_owned());
        match (block, word) {
            (FightBlock::Body, "maxhealth") => self.body_mut().max = at.real()?,
            (FightBlock::Body, "initialhealth") => self.body_mut().initial = at.real()?,
            (FightBlock::Body, "secondlifemaxhealth") => {
                self.body_mut().second_life = at.real()?;
            }
            (FightBlock::WeaponSet, "conditions") => at.set_flags(&mut SetConditionsReader {
                kind: SetKind::Weapon,
                conditions: &mut self.last_weapons().conditions,
            })?,
            (FightBlock::WeaponSet, "weapon") => {
                let slot = Self::slot(at)?;
                let name = at
                    .tokens
                    .get(2)
                    .ok_or(IniError::NoValue { line: at.number })?;
                self.last_weapons().weapons[slot.index()] = named(name);
            }
            (FightBlock::WeaponSet, "preferredagainst") => {
                let slot = Self::slot(at)?;
                let mut kinds = PreferredKinds::default();
                for kind in &at.tokens[2..] {
                    if !kind.eq_ignore_ascii_case("none") {
                        kinds.set(kind, true);
                    }
                }
                let any = kinds != PreferredKinds::default();
                self.last_weapons().preferred[slot.index()] = any.then_some(kinds);
            }
            (FightBlock::WeaponSet, "autochoosesources") => {
                let slot = Self::slot(at)?;
                let sources = &at.tokens[2..];
                let none = sources
                    .iter()
                    .all(|source| source.eq_ignore_ascii_case("none"));
                self.last_weapons().locked[slot.index()] = none;
            }
            (FightBlock::ArmorSet, "conditions") => at.set_flags(&mut SetConditionsReader {
                kind: SetKind::Armor,
                conditions: &mut self.last_armor().conditions,
            })?,
            (FightBlock::ArmorSet, "armor") => self.last_armor().armor = named(at.value()?),
            (FightBlock::Shell, field) => {
                let shell = self.shell.as_mut().expect("a shell block opened its shell");
                match field {
                    "firstheight" => shell.first_height = at.real()?,
                    "secondheight" => shell.second_height = at.real()?,
                    "firstpercentindent" => shell.first_indent = at.percent()?,
                    "secondpercentindent" => shell.second_indent = at.percent()?,
                    "flightpathadjustdistpersecond" => shell.follow = at.real()?,
                    "maxlifespan" => shell.lifespan_ms = at.int()?,
                    "detonatecallskill" => shell.detonation_kills = at.yes()?,
                    field => shell.garrison_kill.field(field, at)?,
                }
            }
            (FightBlock::Missile, field) => {
                let missile = self
                    .missile
                    .as_mut()
                    .expect("a missile block opened its missile");
                match field {
                    "trytofollowtarget" => missile.follow = at.yes()?,
                    "ignitiondelay" => missile.ignition_ms = at.int()?,
                    "fuellifetime" => missile.fuel_ms = at.int()?,
                    "detonateonnofuel" => missile.detonates_on_no_fuel = at.yes()?,
                    "initialvelocity" => missile.initial_velocity = at.real()?,
                    "distancetotravelbeforeturning" => missile.straight = at.real()?,
                    "distancetotargetbeforediving" => missile.dive = at.real()?,
                    "distancetotargetforlock" => missile.lock = at.real()?,
                    "useweaponspeed" => missile.use_weapon_speed = at.yes()?,
                    "detonatecallskill" => missile.detonation_kills = at.yes()?,
                    field => missile.garrison_kill.field(field, at)?,
                }
            }
            (FightBlock::NeutronMissile, field) => {
                let neutron = self
                    .neutron
                    .as_mut()
                    .expect("a neutron missile's block opened its missile");
                match field {
                    "distancetotravelbeforeturning" => neutron.straight = at.real()?,
                    "maxturnrate" => neutron.turn_rate = at.real()?,
                    "forwarddamping" => neutron.damping = at.real()?,
                    "relativespeed" => neutron.relative_speed = at.real()?,
                    "targetfromdirectlyabove" => neutron.above = at.real()?,
                    _ => {}
                }
            }
            (FightBlock::Ai, "autoacquireenemieswhenidle") => at.set_flags(&mut self.scan)?,
            (FightBlock::Ai, "membersgethealedatliferatio") if self.assault.is_some() => {
                self.assault = Some(at.real()?);
            }
            (FightBlock::Ai, "moodattackcheckrate") => self.scan.check_rate_ms = at.int()?,
            (FightBlock::Ai, "takeoffpause") if self.jet.is_some() => {
                self.jet_mut().takeoff_pause_ms = at.int()?;
            }
            (FightBlock::Ai, "returntobaseidletime") if self.jet.is_some() => {
                self.jet_mut().idle_ms = at.int()?;
            }
            (FightBlock::Ai, "doordelay") if self.delivery.is_some() => {
                self.delivery = Some(at.real()?);
            }
            (FightBlock::Ai, "unpacktime") if self.deploy.is_some() => {
                self.deploy_mut().unpack_ms = at.int()?;
            }
            (FightBlock::Ai, "packtime") if self.deploy.is_some() => {
                self.deploy_mut().pack_ms = at.int()?;
            }
            (FightBlock::Ai, "outofammodamagepersecond") if self.jet.is_some() => {
                self.jet_mut().out_of_ammo_damage = at.percent()?;
            }
            (FightBlock::Ai, "attacklocomotortype") if self.jet.is_some() => {
                self.jet_mut().attack_set = IniLocomotorSet::read(at)?;
            }
            (FightBlock::Ai, "attacklocomotorpersisttime") if self.jet.is_some() => {
                self.jet_mut().attack_persist_ms = at.int()?;
            }
            (FightBlock::Ai, "returnforammolocomotortype") if self.jet.is_some() => {
                self.jet_mut().home_set = IniLocomotorSet::read(at)?;
            }
            (FightBlock::Ai, "sneakyoffsetwhenattacking") if self.jet.is_some() => {
                self.jet_mut().sneaky_offset = at.real()?;
            }
            (FightBlock::Ai, "attackersmisspersisttime") if self.jet.is_some() => {
                self.jet_mut().attackers_miss_ms = at.int()?;
            }
            // `parseTurret` reads the first turret; an `AltTurret` is a second, which the import
            // leaves.
            (FightBlock::Ai, "turret") if at.tokens.len() == 1 && self.turret.is_none() => {
                self.turret = Some(IniTurret {
                    turn_rate: IniTurret::default_turn_rate(),
                    slots: [false; WeaponSlot::ALL.len()],
                    allows_pitch: false,
                    pitch: IniTurretPitch {
                        rate: IniTurret::default_turn_rate(),
                        fire: 0.0,
                        least: 0.0,
                        rest: 0.0,
                    },
                    sweeps: [IniTurretSweep {
                        deg: 0.0,
                        speed: 1.0,
                    }; WeaponSlot::ALL.len()],
                });
                return Ok(Some(FightBlock::Turret));
            }
            (FightBlock::Turret, "turretturnrate") => self.turret_mut().turn_rate = at.real()?,
            (FightBlock::Turret, "allowspitch") => self.turret_mut().allows_pitch = at.yes()?,
            (FightBlock::Turret, "turretpitchrate") => self.turret_mut().pitch.rate = at.real()?,
            (FightBlock::Turret, "firepitch") => self.turret_mut().pitch.fire = at.real()?,
            (FightBlock::Turret, "minphysicalpitch") => {
                self.turret_mut().pitch.least = at.real()?;
            }
            (FightBlock::Turret, "naturalturretpitch") => {
                self.turret_mut().pitch.rest = at.real()?;
            }
            // `parseTurretSweep` and `parseTurretSweepSpeed` read a slot, then its value.
            (FightBlock::Turret, "turretfireanglesweep") => {
                let slot = Self::slot(at)?;
                self.turret_mut().sweeps[slot.index()].deg = at.real_at(2)?;
            }
            (FightBlock::Turret, "turretsweepspeedmodifier") => {
                let slot = Self::slot(at)?;
                self.turret_mut().sweeps[slot.index()].speed = at.real_at(2)?;
            }
            (FightBlock::Turret, "controlledweaponslots") => {
                let mut slots = [false; WeaponSlot::ALL.len()];
                for slot in &at.tokens[1..] {
                    let slot = WeaponSlot::of(slot);
                    let slot = slot.ok_or(IniError::WeaponSlot { line: at.number })?;
                    slots[slot.index()] = true;
                }
                self.turret_mut().slots = slots;
            }
            _ => {}
        }
        Ok(None)
    }

    /// The slot a weapon set's line `at` names first, of `TheWeaponSlotTypeNames`.
    fn slot(at: &IniLine<'_>) -> Result<WeaponSlot, IniError> {
        WeaponSlot::of(at.value()?).ok_or(IniError::WeaponSlot { line: at.number })
    }

    /// Its `JetAIUpdate`'s sortie, which the module's line opened.
    const fn jet_mut(&mut self) -> &mut IniJet {
        self.jet.as_mut().expect("a jet's field follows its module")
    }

    const fn deploy_mut(&mut self) -> &mut IniDeploy {
        self.deploy
            .as_mut()
            .expect("a deploy's field follows its module")
    }

    const fn turret_mut(&mut self) -> &mut IniTurret {
        self.turret
            .as_mut()
            .expect("a turret block opened its turret")
    }

    /// The conditions of each of its weapon sets, in their order.
    pub(crate) fn weapon_conditions(&self) -> Vec<SetConditions> {
        self.weapon_sets.iter().map(|set| set.conditions).collect()
    }

    /// The conditions of each of its armor sets, in their order.
    pub(crate) fn armor_conditions(&self) -> Vec<SetConditions> {
        self.armor_sets.iter().map(|set| set.conditions).collect()
    }

    const fn body_mut(&mut self) -> &mut IniBody {
        self.body.as_mut().expect("a body block opened its body")
    }

    fn last_weapons(&mut self) -> &mut WeaponSet {
        self.weapon_sets
            .last_mut()
            .expect("a weapon set block opened its set")
    }

    fn last_armor(&mut self) -> &mut ArmorSet {
        self.armor_sets
            .last_mut()
            .expect("an armor set block opened its set")
    }
}
