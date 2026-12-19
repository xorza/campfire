use campfire_client_files::ModelScale;

use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ObjectFiles;
use crate::zero_hour::format::ini::object_ini::draw_module::{
    ConditionSet, DrawKind, DrawModule, DrawState, DrawTransition, StateLook, state_field,
};
use crate::zero_hour::format::ini::object_ini::fight_data::{
    FightBlock, IniMissile, IniNeutronMissile, IniShell,
};
use crate::zero_hour::format::ini::object_ini::ini_animation::IniAnimation;
use crate::zero_hour::format::ini::object_ini::ini_assist::IniAssist;
use crate::zero_hour::format::ini::object_ini::ini_battle_plan::IniBattlePlan;
use crate::zero_hour::format::ini::object_ini::ini_beacon_pulse::IniBeaconPulse;
use crate::zero_hour::format::ini::object_ini::ini_build::ProductionModule;
use crate::zero_hour::format::ini::object_ini::ini_cleanup::IniCleanup;
use crate::zero_hour::format::ini::object_ini::ini_collapse::IniCollapse;
use crate::zero_hour::format::ini::object_ini::ini_contain::IniContain;
use crate::zero_hour::format::ini::object_ini::ini_convert::IniConvert;
use crate::zero_hour::format::ini::object_ini::ini_crate_collide::IniCrateCollide;
use crate::zero_hour::format::ini::object_ini::ini_crate_die::IniCrateDie;
use crate::zero_hour::format::ini::object_ini::ini_create_die::IniCreateDie;
use crate::zero_hour::format::ini::object_ini::ini_damage_fx::IniDamageFx;
use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;
use crate::zero_hour::format::ini::object_ini::ini_death_weapon::IniDeathWeapon;
use crate::zero_hour::format::ini::object_ini::ini_demo_trap::IniDemoTrap;
use crate::zero_hour::format::ini::object_ini::ini_detector::IniDetector;
use crate::zero_hour::format::ini::object_ini::ini_eject_pilot::IniEjectPilot;
use crate::zero_hour::format::ini::object_ini::ini_emp::IniEmp;
use crate::zero_hour::format::ini::object_ini::ini_experience::IniStart;
use crate::zero_hour::format::ini::object_ini::ini_fire_collide::IniFireCollide;
use crate::zero_hour::format::ini::object_ini::ini_fire_spread::IniFireSpread;
use crate::zero_hour::format::ini::object_ini::ini_fire_weapon::IniFireWeapon;
use crate::zero_hour::format::ini::object_ini::ini_flammable::IniFlammable;
use crate::zero_hour::format::ini::object_ini::ini_float::IniFloat;
use crate::zero_hour::format::ini::object_ini::ini_grant_stealth::IniGrantStealth;
use crate::zero_hour::format::ini::object_ini::ini_gunship::IniGunship;
use crate::zero_hour::format::ini::object_ini::ini_gunship_deployment::IniGunshipDeployment;
use crate::zero_hour::format::ini::object_ini::ini_height_die::IniHeightDie;
use crate::zero_hour::format::ini::object_ini::ini_hole_expose::IniHoleExpose;
use crate::zero_hour::format::ini::object_ini::ini_horde::IniHorde;
use crate::zero_hour::format::ini::object_ini::ini_instant_death::IniInstantDeath;
use crate::zero_hour::format::ini::object_ini::ini_laser_draw::IniLaserDraw;
use crate::zero_hour::format::ini::object_ini::ini_launcher_door::IniLauncherDoor;
use crate::zero_hour::format::ini::object_ini::ini_leaflet_drop::IniLeafletDrop;
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::ini_minefield::IniMinefield;
use crate::zero_hour::format::ini::object_ini::ini_neutron_blast::IniNeutronBlast;
use crate::zero_hour::format::ini::object_ini::ini_object::{IniObject, RadarPriority};
use crate::zero_hour::format::ini::object_ini::ini_overcharge::IniOvercharge;
use crate::zero_hour::format::ini::object_ini::ini_point_defense::IniPointDefense;
use crate::zero_hour::format::ini::object_ini::ini_poisoned::IniPoisoned;
use crate::zero_hour::format::ini::object_ini::ini_power_module::IniPowerModule;
use crate::zero_hour::format::ini::object_ini::ini_propaganda::IniPropaganda;
use crate::zero_hour::format::ini::object_ini::ini_railroad::IniRailroad;
use crate::zero_hour::format::ini::object_ini::ini_rebuild_hole::IniRebuildHole;
use crate::zero_hour::format::ini::object_ini::ini_repair::IniRepair;
use crate::zero_hour::format::ini::object_ini::ini_repair_dock::IniRepairDock;
use crate::zero_hour::format::ini::object_ini::ini_sabotage::IniSabotage;
use crate::zero_hour::format::ini::object_ini::ini_shroud_change::IniShroudChange;
use crate::zero_hour::format::ini::object_ini::ini_slaved::IniSlaved;
use crate::zero_hour::format::ini::object_ini::ini_special_ability::IniSpecialAbility;
use crate::zero_hour::format::ini::object_ini::ini_stealth::IniStealth;
use crate::zero_hour::format::ini::object_ini::ini_steering::IniSteering;
use crate::zero_hour::format::ini::object_ini::ini_sticky_bomb::IniStickyBomb;
use crate::zero_hour::format::ini::object_ini::ini_stream_draw::IniStreamDraw;
use crate::zero_hour::format::ini::object_ini::ini_supply::{GathererClass, SupplyModule};
use crate::zero_hour::format::ini::object_ini::ini_topple::IniTopple;
use crate::zero_hour::format::ini::object_ini::ini_truck::{IniTruck, TruckDraw};
use crate::zero_hour::format::ini::object_ini::ini_upgrade_die::IniUpgradeDie;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::IniUpgradeModule;
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;
use crate::zero_hour::format::ini::object_ini::ini_weapon_bonus::IniWeaponBonus;
use crate::zero_hour::format::ini::object_ini::module_class::{AiClass, ModuleClass};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// The draw modules of the `W3DModelDraw` family, whose default state names the model.
const MODEL_DRAWS: [&str; 11] = [
    "w3dmodeldraw",
    "w3ddependencymodeldraw",
    "w3doverlordaircraftdraw",
    "w3doverlordtankdraw",
    "w3doverlordtruckdraw",
    "w3dpolicecardraw",
    "w3dsciencemodeldraw",
    "w3dsupplydraw",
    "w3dtankdraw",
    "w3dtanktruckdraw",
    "w3dtruckdraw",
];

/// The keywords that open a block wherever they start a line.
pub(super) const OPEN_WITH_VALUE: [&str; 8] = [
    "draw",
    "behavior",
    "body",
    "clientupdate",
    "conditionstate",
    "transitionstate",
    "addmodule",
    "replacemodule",
];

/// The keywords that open a block only alone on their line: with a value, each is a field, as
/// a draw state's `Turret = Turret` is.
pub(super) const OPEN_ALONE: [&str; 14] = [
    "defaultconditionstate",
    "armorset",
    "weaponset",
    "unitspecificsounds",
    "unitspecificfx",
    "prerequisites",
    "turret",
    "altturret",
    "attackareadecal",
    "targetingreticledecal",
    "griddecaltemplate",
    "deliverydecal",
    "inheritablemodule",
    "overrideablebylikekind",
];

/// A block the reader is inside.
#[derive(Debug)]
pub(super) enum ReadBlock {
    Object,
    /// A draw module, with the count of its states begun, and whether its first was a
    /// `DefaultConditionState`, which every later state starts as a copy of.
    Draw {
        kind: DrawKind,
        states: u32,
        copied: bool,
    },
    /// The first state of such a module, its default, and whether it named its model.
    DefaultState {
        named: bool,
    },
    /// A later state of such a module, and whether it holds a model, its own or its copy's.
    State {
        named: bool,
    },
    /// A `TransitionState` of such a module, and whether it holds a model, its own or its copy's.
    Transition {
        named: bool,
    },
    /// An object's `Prerequisites`.
    Prerequisites,
    /// A block combat reads: a body, a weapon set or an armor set.
    Fight(FightBlock),
    /// A behavior module whose fields production reads.
    Production(ProductionModule),
    /// A behavior module whose fields supply reads.
    Supply(SupplyModule),
    /// A dozer's or a worker's AI module, whose repair the object reads, and whose gather supply
    /// reads for a worker's.
    Repairer {
        gathers: bool,
    },
    /// A special power's module.
    Power,
    /// An upgrade module, the object's last.
    Upgrade,
    /// A `PhysicsBehavior`, whose mass a wreck reads.
    Physics,
    /// A `LifetimeUpdate`, whose lifetime a wreck reads.
    Lifetime,
    /// A `DeletionUpdate`, whose lifetime a crate reads.
    Deletion,
    /// A crate collide module, the object's last.
    CrateCollide,
    /// A `CreateCrateDie`, the object's last.
    CrateDie,
    /// A `PropagandaTowerBehavior`, whose aura heals.
    Propaganda,
    /// A `HordeUpdate`, whose objects fire faster together.
    Horde,
    /// A `BeaconClientUpdate`, whose radar pulse the minimap draws.
    BeaconPulse,
    /// A `SlavedUpdate`, whose object follows its master.
    Slaved,
    /// An `UpgradeDie`, whose object frees an upgrade of its producer as it dies.
    UpgradeDie,
    /// A `SpecialPowerCompletionDie`, whose object completes its special power as it dies.
    CompletionDie,
    /// A `CreateObjectDie`, whose object makes a creation list as it dies.
    CreateDie,
    /// An `InstantDeathBehavior`, whose object plays its lists as it dies.
    InstantDeath,
    /// An `OverchargeBehavior`, which its plant toggles.
    Overcharge,
    /// A `MissileLauncherBuildingUpdate`, whose door its power drives.
    LauncherDoor,
    /// A `NeutronBlastBehavior`, whose object's death sets off a neutron blast.
    NeutronBlast,
    /// A `ParticleUplinkCannonUpdate`, whose object fires its power's beam.
    UplinkCannon,
    /// A `SpectreGunshipUpdate`, whose object circles its power's aim.
    Gunship,
    /// A `SpectreGunshipDeploymentUpdate`, whose object makes its power's gunship.
    GunshipDeployment,
    /// A `PowerPlantUpdate`, whose rods' time its upgrade reads.
    PowerPlant,
    /// A `RepairDockUpdate`, whose dock mends.
    RepairDock,
    /// A `StealthUpdate`, whose object hides.
    Stealth,
    /// A `StealthDetectorUpdate`, whose object detects.
    Detector,
    /// A `ToppleUpdate`, whose object a crusher fells.
    Topple,
    /// A `RailroadBehavior`, whose object runs on rails.
    Railroad,
    /// A `FloatUpdate`, whose object's drawing rocks.
    Float,
    /// A `PoisonedBehavior`, whose object a poison hurts over time.
    Poisoned,
    /// An `AnimationSteeringUpdate`, whose object's look steers.
    Steering,
    /// A `FlammableUpdate`, whose object flame sets aflame.
    Flammable,
    /// A `FireSpreadUpdate`, whose object's burning spreads.
    FireSpread,
    /// A `FireWeaponCollide`, whose object fires at what touches it.
    FireCollide,
    /// A `TransitionDamageFX` or a `BoneFXUpdate`, the object's last.
    DamageFx,
    /// A `FireWeaponUpdate`, the object's last, whose weapon it fires at its place.
    FireWeapon,
    /// A `FireWeaponWhenDeadBehavior`, the object's last, whose weapon it fires as it dies.
    DeathWeapon,
    /// An `EjectPilotDie`, whose pilot its object ejects as it dies.
    EjectPilot,
    /// A `RebuildHoleExposeDie`, whose hole its object leaves as it dies.
    HoleExpose,
    /// A `RebuildHoleBehavior`, whose hole rebuilds its building.
    RebuildHole,
    /// A `BattlePlanUpdate`, whose object chooses its player's battle plan.
    BattlePlan,
    /// A `PointDefenseLaserUpdate`, the object's last, whose weapon it fires at what it tracks.
    PointDefense,
    /// A `SpecialAbilityUpdate`, whose power its object runs at a target.
    SpecialAbility,
    /// A power module but an `OCLSpecialPower`, whose power may start paused.
    PowerModule,
    /// A `Sabotage*CrateCollide`, what its object does to a building it walks into.
    Sabotage,
    /// A `ConvertToHijackedVehicleCrateCollide` or a `ConvertToCarBombCrateCollide`, what
    /// vehicles its object converts.
    Convert,
    /// An `AssistedTargetingUpdate`, whose object answers its allies' calls for help.
    Assist,
    /// A `CleanupHazardUpdate`, whose object fires at the hazards it scans for.
    Cleanup,
    /// A `StickyBombUpdate`, which holds its object to its target.
    StickyBomb,
    /// A `DemoTrapUpdate`, which detonates its object as an enemy comes near or at a switch.
    DemoTrap,
    /// A `MinefieldBehavior`, whose object is a field of mines its touchers set off.
    Minefield,
    /// A `StructureCollapseUpdate`, whose object collapses as it dies.
    Collapse,
    /// A `DynamicShroudClearingRangeUpdate`, whose object's clearing range changes.
    ShroudChange,
    /// A `WeaponBonusUpdate`, whose object gives its allies a weapon bonus.
    WeaponBonus,
    /// A `GrantStealthBehavior`, whose object grants its player's units a stealth.
    GrantStealth,
    /// A `LeafletDropBehavior`, whose object disables its enemies as it dies.
    LeafletDrop,
    /// An `EMPUpdate`, whose object strikes the vehicles and structures about it.
    Emp,
    /// A `HeightDieUpdate`, whose object dies below a height.
    HeightDie,
    /// A `GrantUpgradeCreate`, whose upgrade the object is made with.
    GrantUpgrade,
    /// A `LockWeaponCreate`, whose slot the object is made locked to.
    LockWeapon,
    /// A `VeterancyGainCreate`, whose level the object is made at.
    VeterancyGain,
    /// A slow death module, the object's last.
    Death,
    /// A contain module, the object's last.
    Contain,
    /// An object's `UnitSpecificSounds`.
    UnitSounds,
    Other,
}

/// A file as it is read: the blocks the reader is inside, the object and the draw module open.
#[derive(Debug, Default)]
pub(super) struct Reading {
    pub(super) stack: Vec<ReadBlock>,
    object: Option<OpenObject>,
    draw: Option<DrawModule>,
}

/// An object being read: whether it reskins another, whose fields its table cannot set, and
/// whether its draw modules are still its base's, which its first own one drops.
#[derive(Debug)]
pub(super) struct OpenObject {
    pub(super) object: IniObject,
    pub(super) reskin: bool,
    pub(super) copied_draws: bool,
}

impl OpenObject {
    /// Starts the module of `class` that a `Behavior` line of its own block names by `token`, as
    /// the game starts it; the block its fields are read in, none for a class that opens none
    /// of its own, whose line reads as any other of the object's.
    fn behavior(&mut self, class: ModuleClass, token: &str) -> Option<ReadBlock> {
        Some(match class {
            ModuleClass::SupplyWarehouseDock => self.supply(SupplyModule::Dock),
            ModuleClass::SupplyWarehouseCrippling => self.supply(SupplyModule::Crippling),
            ModuleClass::SupplyCenterDock => self.supply(SupplyModule::Center),
            ModuleClass::OclUpdate => self.supply(SupplyModule::OverTime),
            ModuleClass::Spawn => self.supply(SupplyModule::Spawn),
            ModuleClass::AutoDeposit => self.supply(SupplyModule::Deposit),
            ModuleClass::OclSpecialPower => {
                self.object.powers.open();
                ReadBlock::Power
            }
            ModuleClass::BaseRegenerate => {
                self.object.regenerates = true;
                return None;
            }
            ModuleClass::StickyBomb => {
                self.object.sticky = Some(IniStickyBomb::default());
                ReadBlock::StickyBomb
            }
            ModuleClass::DemoTrap => {
                self.object.demo_trap = Some(IniDemoTrap::default());
                ReadBlock::DemoTrap
            }
            ModuleClass::Minefield => {
                self.object.minefield = Some(IniMinefield::default());
                ReadBlock::Minefield
            }
            ModuleClass::SquishCollide => {
                self.object.crush.squishes = true;
                return None;
            }
            ModuleClass::Wander => {
                self.object.wanders = true;
                return None;
            }
            ModuleClass::RadiusDecal => {
                self.object.radius_decal = true;
                return None;
            }
            ModuleClass::Topple => {
                self.object.topple = Some(IniTopple::default());
                ReadBlock::Topple
            }
            ModuleClass::Railroad => {
                self.object.railroad = Some(IniRailroad::default());
                ReadBlock::Railroad
            }
            ModuleClass::Float => {
                self.object.float = Some(IniFloat::default());
                ReadBlock::Float
            }
            ModuleClass::Poisoned => {
                self.object.poisoned = Some(IniPoisoned::default());
                ReadBlock::Poisoned
            }
            ModuleClass::Steering => {
                self.object.steering = Some(IniSteering::default());
                ReadBlock::Steering
            }
            ModuleClass::Flammable => {
                self.object.flammable = Some(IniFlammable::default());
                ReadBlock::Flammable
            }
            ModuleClass::FireSpread => {
                self.object.fire_spread = Some(IniFireSpread::default());
                ReadBlock::FireSpread
            }
            ModuleClass::FireCollide => {
                self.object.fire_collides.push(IniFireCollide::default());
                ReadBlock::FireCollide
            }
            ModuleClass::DamageFx(kind) => {
                self.object.damage_fx.push(IniDamageFx::new(kind));
                ReadBlock::DamageFx
            }
            ModuleClass::FireWeapon => {
                self.object.fire_weapons.push(IniFireWeapon::default());
                ReadBlock::FireWeapon
            }
            ModuleClass::DeathWeapon => {
                self.object.death_weapons.push(IniDeathWeapon::default());
                ReadBlock::DeathWeapon
            }
            ModuleClass::EjectPilot => {
                self.object.eject_pilots.push(IniEjectPilot::default());
                ReadBlock::EjectPilot
            }
            ModuleClass::HoleExpose => {
                self.object.hole_expose = Some(IniHoleExpose::default());
                ReadBlock::HoleExpose
            }
            ModuleClass::RebuildHole => {
                self.object.rebuild_hole = Some(IniRebuildHole::default());
                ReadBlock::RebuildHole
            }
            ModuleClass::BattlePlan => {
                self.object.battle_plan = Some(IniBattlePlan::default());
                ReadBlock::BattlePlan
            }
            ModuleClass::PointDefense => {
                self.object.point_defenses.push(IniPointDefense::default());
                ReadBlock::PointDefense
            }
            ModuleClass::SpecialAbility => {
                (self.object.special_abilities).push(IniSpecialAbility::default());
                ReadBlock::SpecialAbility
            }
            ModuleClass::PowerModule(class) => {
                (self.object.power_modules).push(IniPowerModule::new(class));
                ReadBlock::PowerModule
            }
            ModuleClass::Sabotage(kind) => {
                self.object.sabotages.push(IniSabotage::new(kind));
                ReadBlock::Sabotage
            }
            ModuleClass::Convert(kind) => {
                self.object.converts.push(IniConvert::new(kind));
                ReadBlock::Convert
            }
            ModuleClass::Assist => {
                self.object.assist = Some(IniAssist::default());
                ReadBlock::Assist
            }
            ModuleClass::Cleanup => {
                self.object.cleanup = Some(IniCleanup::default());
                ReadBlock::Cleanup
            }
            ModuleClass::Collapse => {
                self.object.collapse = Some(IniCollapse::default());
                ReadBlock::Collapse
            }
            ModuleClass::Upgrade(class) => {
                self.object
                    .upgrades
                    .push(IniUpgradeModule::new(class, token));
                ReadBlock::Upgrade
            }
            ModuleClass::Physics => ReadBlock::Physics,
            ModuleClass::Lifetime => ReadBlock::Lifetime,
            ModuleClass::DeletionUpdate => ReadBlock::Deletion,
            ModuleClass::CrateCollide(class) => {
                (self.object.crate_collides).push(IniCrateCollide::new(class));
                ReadBlock::CrateCollide
            }
            ModuleClass::CreateCrateDie => {
                self.object.crate_dies.push(IniCrateDie::default());
                ReadBlock::CrateDie
            }
            ModuleClass::PropagandaTower => {
                self.object.propaganda = Some(IniPropaganda::default());
                ReadBlock::Propaganda
            }
            ModuleClass::Horde => {
                self.object.horde = Some(IniHorde::default());
                ReadBlock::Horde
            }
            ModuleClass::Slaved => {
                self.object.slaved = Some(IniSlaved::default());
                ReadBlock::Slaved
            }
            ModuleClass::UpgradeDie => {
                self.object.upgrade_dies.push(IniUpgradeDie::default());
                ReadBlock::UpgradeDie
            }
            ModuleClass::CompletionDie => ReadBlock::CompletionDie,
            ModuleClass::CreateDie => {
                self.object.create_dies.push(IniCreateDie::default());
                ReadBlock::CreateDie
            }
            ModuleClass::InstantDeath => {
                self.object.instant_deaths.push(IniInstantDeath::default());
                ReadBlock::InstantDeath
            }
            ModuleClass::Overcharge => {
                self.object.overcharge = Some(IniOvercharge::default());
                ReadBlock::Overcharge
            }
            ModuleClass::LauncherDoor => {
                self.object.launcher_door = Some(IniLauncherDoor::default());
                ReadBlock::LauncherDoor
            }
            ModuleClass::NeutronBlast => {
                self.object.neutron_blast = Some(IniNeutronBlast::default());
                ReadBlock::NeutronBlast
            }
            ModuleClass::UplinkCannon => {
                self.object.uplink_cannon = Some(IniUplinkCannon::default());
                ReadBlock::UplinkCannon
            }
            ModuleClass::Gunship => {
                self.object.gunship = Some(IniGunship::default());
                ReadBlock::Gunship
            }
            ModuleClass::GunshipDeployment => {
                (self.object.deployments).push(IniGunshipDeployment::default());
                ReadBlock::GunshipDeployment
            }
            // `PowerPlantUpdateModuleData` starts its `RodsExtendTime` at 0.
            ModuleClass::PowerPlant => {
                self.object.rods_ms = Some(0);
                ReadBlock::PowerPlant
            }
            ModuleClass::RepairDock => {
                self.object.repair_dock = Some(IniRepairDock::default());
                ReadBlock::RepairDock
            }
            ModuleClass::Stealth => {
                self.object.stealth = Some(IniStealth::default());
                ReadBlock::Stealth
            }
            ModuleClass::StealthDetector => {
                self.object.detector = Some(IniDetector::default());
                ReadBlock::Detector
            }
            ModuleClass::ShroudChange => {
                self.object.shroud_change = Some(IniShroudChange::default());
                ReadBlock::ShroudChange
            }
            ModuleClass::WeaponBonus => {
                self.object.weapon_bonus = Some(IniWeaponBonus::default());
                ReadBlock::WeaponBonus
            }
            ModuleClass::GrantStealth => {
                self.object.grant_stealth = Some(IniGrantStealth::default());
                ReadBlock::GrantStealth
            }
            ModuleClass::LeafletDrop => {
                self.object.leaflet_drop = Some(IniLeafletDrop::default());
                ReadBlock::LeafletDrop
            }
            ModuleClass::Emp => {
                self.object.emp = Some(IniEmp::default());
                ReadBlock::Emp
            }
            ModuleClass::HeightDie => {
                self.object.height_die = Some(IniHeightDie::default());
                ReadBlock::HeightDie
            }
            ModuleClass::SmartBombHoming => {
                self.object.homes = true;
                ReadBlock::Other
            }
            ModuleClass::GrantUpgradeCreate => ReadBlock::GrantUpgrade,
            ModuleClass::LockWeaponCreate => {
                self.object.locked_slot = Some(WeaponSlot::Primary);
                ReadBlock::LockWeapon
            }
            ModuleClass::VeterancyGainCreate => {
                self.object.experience.starts.push(IniStart::default());
                ReadBlock::VeterancyGain
            }
            ModuleClass::Contain(class) => {
                self.object.contain = Some(IniContain::new(class));
                ReadBlock::Contain
            }
            ModuleClass::Death(class) => {
                self.object.deaths.push(IniDeath::new(class));
                ReadBlock::Death
            }
            ModuleClass::DumbProjectile => {
                self.object.fight.shell = Some(IniShell::DEFAULT);
                ReadBlock::Fight(FightBlock::Shell)
            }
            ModuleClass::Missile => {
                self.object.fight.missile = Some(IniMissile::DEFAULT);
                ReadBlock::Fight(FightBlock::Missile)
            }
            ModuleClass::NeutronMissile => {
                self.object.fight.neutron = Some(IniNeutronMissile::DEFAULT);
                ReadBlock::Fight(FightBlock::NeutronMissile)
            }
            ModuleClass::Ai(class) => {
                self.object.fight.open_ai(class);
                // A gatherer's or a hacker's module is an AI module, whose own fields supply
                // reads beside the turret combat reads, as a repairer's are the repair's.
                match class {
                    AiClass::Worker | AiClass::Dozer => {
                        let gathers = class == AiClass::Worker;
                        if gathers {
                            let worker = SupplyModule::Gatherer(GathererClass::Worker);
                            self.object.supply.open(worker);
                        }
                        self.object.repair = Some(IniRepair::default());
                        ReadBlock::Repairer { gathers }
                    }
                    AiClass::SupplyTruck => {
                        self.supply(SupplyModule::Gatherer(GathererClass::SupplyTruck))
                    }
                    AiClass::Chinook => self.supply(SupplyModule::Gatherer(GathererClass::Chinook)),
                    AiClass::HackInternet => self.supply(SupplyModule::Hacker),
                    AiClass::Jet
                    | AiClass::Delivery
                    | AiClass::AssaultTransport
                    | AiClass::Deploy
                    | AiClass::Other => ReadBlock::Fight(FightBlock::Ai),
                }
            }
            ModuleClass::Production => self.production(ProductionModule::Queue),
            ModuleClass::ProductionExit(class) => self.production(ProductionModule::Exit(class)),
            ModuleClass::ParkingPlace => self.production(ProductionModule::Parking),
        })
    }

    fn supply(&mut self, module: SupplyModule) -> ReadBlock {
        self.object.supply.open(module);
        ReadBlock::Supply(module)
    }

    fn production(&mut self, module: ProductionModule) -> ReadBlock {
        self.object.build.open(module);
        ReadBlock::Production(module)
    }
}

impl Reading {
    pub(super) fn open(&mut self, object: OpenObject) {
        self.object = Some(object);
        self.stack.push(ReadBlock::Object);
    }

    /// Closes the innermost block; the object it closes, if it is one.
    pub(super) fn end(&mut self, line: usize) -> Result<Option<IniObject>, IniError> {
        match self.stack.pop().ok_or(IniError::StrayEnd { line })? {
            ReadBlock::Object => Ok(Some(
                self.object
                    .take()
                    .expect("an object block holds an object")
                    .object,
            )),
            ReadBlock::Draw { .. } => {
                let done = self.draw.take().expect("a draw block holds a module");
                let open = self.object.as_mut().expect("a draw is in an object");
                if open.copied_draws {
                    open.object.draws.clear();
                    open.copied_draws = false;
                }
                open.object.draws.push(done);
                Ok(None)
            }
            // `parseConditionState` requires each state to name its model, `NONE` or one.
            ReadBlock::DefaultState { named: false }
            | ReadBlock::State { named: false }
            | ReadBlock::Transition { named: false } => Err(IniError::NoModel { line }),
            ReadBlock::DefaultState { named: true } => {
                let module = self.draw.as_ref().expect("a state is in a draw");
                module.animation.check_state(line)?;
                Ok(None)
            }
            ReadBlock::State { named: true } => {
                let module = self.draw.as_ref().expect("a state is in a draw");
                let state = module
                    .states
                    .last()
                    .expect("a state's block is in its module");
                state.animation.check_state(line)?;
                Ok(None)
            }
            ReadBlock::Transition { named: true } => {
                let module = self.draw.as_ref().expect("a transition is in a draw");
                let transition = module
                    .transitions
                    .last()
                    .expect("a transition's block is its own");
                transition.animation.check_transition(line)?;
                Ok(None)
            }
            ReadBlock::Prerequisites
            | ReadBlock::Fight(_)
            | ReadBlock::Production(_)
            | ReadBlock::Supply(_)
            | ReadBlock::Repairer { .. }
            | ReadBlock::Upgrade
            | ReadBlock::Physics
            | ReadBlock::Lifetime
            | ReadBlock::Deletion
            | ReadBlock::CrateCollide
            | ReadBlock::CrateDie
            | ReadBlock::Propaganda
            | ReadBlock::Horde
            | ReadBlock::BeaconPulse
            | ReadBlock::Slaved
            | ReadBlock::UpgradeDie
            | ReadBlock::CompletionDie
            | ReadBlock::CreateDie
            | ReadBlock::InstantDeath
            | ReadBlock::Overcharge
            | ReadBlock::LauncherDoor
            | ReadBlock::NeutronBlast
            | ReadBlock::UplinkCannon
            | ReadBlock::Gunship
            | ReadBlock::GunshipDeployment
            | ReadBlock::PowerPlant
            | ReadBlock::RepairDock
            | ReadBlock::Stealth
            | ReadBlock::Detector
            | ReadBlock::Topple
            | ReadBlock::Railroad
            | ReadBlock::Float
            | ReadBlock::Poisoned
            | ReadBlock::Steering
            | ReadBlock::Flammable
            | ReadBlock::FireSpread
            | ReadBlock::FireCollide
            | ReadBlock::DamageFx
            | ReadBlock::FireWeapon
            | ReadBlock::DeathWeapon
            | ReadBlock::EjectPilot
            | ReadBlock::HoleExpose
            | ReadBlock::RebuildHole
            | ReadBlock::BattlePlan
            | ReadBlock::PointDefense
            | ReadBlock::SpecialAbility
            | ReadBlock::PowerModule
            | ReadBlock::Sabotage
            | ReadBlock::Convert
            | ReadBlock::Assist
            | ReadBlock::Cleanup
            | ReadBlock::StickyBomb
            | ReadBlock::DemoTrap
            | ReadBlock::Minefield
            | ReadBlock::Collapse
            | ReadBlock::ShroudChange
            | ReadBlock::WeaponBonus
            | ReadBlock::GrantStealth
            | ReadBlock::LeafletDrop
            | ReadBlock::Emp
            | ReadBlock::HeightDie
            | ReadBlock::GrantUpgrade
            | ReadBlock::LockWeapon
            | ReadBlock::VeterancyGain
            | ReadBlock::Power
            | ReadBlock::Death
            | ReadBlock::Contain
            | ReadBlock::UnitSounds
            | ReadBlock::Other => Ok(None),
        }
    }

    /// A line other than `End`, of its first word in lowercase, `word`.
    pub(super) fn line(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let (tokens, line) = (at.tokens, at.number);
        let top = self
            .stack
            .last_mut()
            .expect("a line below the top level is in a block");
        match top {
            ReadBlock::Draw {
                kind,
                states,
                copied,
            } => {
                let module = self.draw.as_mut().expect("a draw block holds a module");
                match word {
                    "defaultconditionstate" | "conditionstate" if *kind == DrawKind::Family => {
                        *states += 1;
                        let default = *states == 1;
                        if word == "defaultconditionstate" && !default {
                            return Err(IniError::LateDefaultState { line });
                        }
                        // Without `DefaultConditionState`, the game requires the first state to
                        // set no condition, as `NONE` or no flag says, which is then the default.
                        let no_condition = tokens[1..]
                            .iter()
                            .all(|flag| flag.eq_ignore_ascii_case("none"));
                        if default && word == "conditionstate" && !no_condition {
                            return Err(IniError::NoDefaultState { line });
                        }
                        if default {
                            *copied = word == "defaultconditionstate";
                            self.stack.push(ReadBlock::DefaultState { named: false });
                        } else {
                            // A later state starts as the default's copy, of its own flags.
                            let mut state = DrawState {
                                sets: vec![ConditionSet::of(at)?],
                                model: None,
                                look: StateLook::default(),
                                animation: IniAnimation::default(),
                            };
                            if *copied {
                                state.model.clone_from(&module.model);
                                state.look.clone_from(&module.look);
                                state.animation = module.animation.copied();
                            }
                            let named = state.model.is_some();
                            module.states.push(state);
                            self.stack.push(ReadBlock::State { named });
                        }
                    }
                    "aliasconditionstate" if *kind == DrawKind::Family => {
                        // An alias draws the state before it for one more set of flags.
                        let set = ConditionSet::of(at)?;
                        match (module.states.last_mut(), *states) {
                            (Some(state), _) => state.sets.push(set),
                            (None, 1..) => module.sets.push(set),
                            (None, 0) => return Err(IniError::FirstAlias { line }),
                        }
                    }
                    "transitionstate" if *kind == DrawKind::Family => {
                        // A transition starts as the default's copy, of no key of its own.
                        let (Some(from), Some(to)) = (tokens.get(1), tokens.get(2)) else {
                            return Err(IniError::Transition { line });
                        };
                        let [from, to] = [from, to].map(|key| key.to_ascii_lowercase());
                        if from == to {
                            return Err(IniError::Transition { line });
                        }
                        let mut transition = DrawTransition {
                            from,
                            to,
                            model: None,
                            look: StateLook::default(),
                            animation: IniAnimation::default(),
                        };
                        if *copied {
                            transition.model.clone_from(&module.model);
                            transition.look.clone_from(&module.look);
                            transition.animation = module.animation.copied();
                            transition.animation.key = None;
                            transition.animation.waits_for = None;
                        }
                        let named = transition.model.is_some();
                        // A pair's later transition replaces its earlier, as `m_transitionMap`
                        // takes it.
                        module.transitions.retain(|known| {
                            [&known.from, &known.to] != [&transition.from, &transition.to]
                        });
                        module.transitions.push(transition);
                        self.stack.push(ReadBlock::Transition { named });
                    }
                    _ if *kind == DrawKind::Family && module.recoil.field(word, at)? => {}
                    _ if module.truck.is_some()
                        && (module.truck.as_mut())
                            .expect("a truck draw's")
                            .field(word, at)? => {}
                    "ignoreconditionstates" if *kind == DrawKind::Family => {
                        module.ignored = ConditionSet::of(at)?;
                    }
                    "projectilebonefeedbackenabledslots" if *kind == DrawKind::Family => {
                        let mut shown = [false; WeaponSlot::ALL.len()];
                        for slot in &tokens[1..] {
                            let slot = WeaponSlot::of(slot).ok_or(IniError::WeaponSlot { line })?;
                            shown[slot.index()] = true;
                        }
                        module.rounds_shown = shown;
                    }
                    "animationsrequirepower" if *kind == DrawKind::Family => {
                        module.animations_require_power = at.yes()?;
                    }
                    "particlesattachedtoanimatedbones" if *kind == DrawKind::Family => {
                        module.animated_bones = at.yes()?;
                    }
                    "supplyboneprefix" if *kind == DrawKind::Family => {
                        module.stock = Some(at.value()?.to_owned());
                    }
                    "attachtoboneincontainer" if *kind == DrawKind::Family => {
                        module.container_bone = Some(at.value()?.to_ascii_lowercase());
                    }
                    "trackmarks" if *kind == DrawKind::Family => {
                        let texture = at.value()?;
                        module.track_marks =
                            (!texture.eq_ignore_ascii_case("none")).then(|| texture.to_owned());
                    }
                    "treaddebrisleft" | "treaddebrisright" if module.tread_dust.is_some() => {
                        let side = usize::from(word == "treaddebrisright");
                        let systems = module.tread_dust.as_mut().expect("a tank draw's");
                        at.value()?.clone_into(&mut systems[side]);
                    }
                    "modelname" if matches!(*kind, DrawKind::Tree | DrawKind::Prop) => {
                        module.model = ObjectFiles::model(tokens);
                    }
                    _ if module.stream.is_some() => {
                        let stream = module.stream.as_mut().expect("a stream draw's");
                        stream.field(word, at)?;
                    }
                    _ if module.laser.is_some() => {
                        let laser = module.laser.as_mut().expect("a laser draw's");
                        laser.field(word, at)?;
                    }
                    _ if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    _ => {}
                }
            }
            ReadBlock::State { named } => {
                let module = self.draw.as_mut().expect("a state is in a draw");
                *named |= word == "model";
                let state = module.last_state();
                if !state.animation.field(word, at)? {
                    state_field(&mut state.model, &mut state.look, word, tokens, line)?;
                }
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::DefaultState { named } => {
                let module = self.draw.as_mut().expect("a state is in a draw");
                *named |= word == "model";
                if !module.animation.field(word, at)? {
                    module.default_field(word, tokens, line)?;
                }
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Transition { named } => {
                let module = self.draw.as_mut().expect("a transition is in a draw");
                *named |= word == "model";
                let transition = module
                    .transitions
                    .last_mut()
                    .expect("a transition's block is its own");
                if !transition.animation.field(word, at)? {
                    let (model, look) = (&mut transition.model, &mut transition.look);
                    state_field(model, look, word, tokens, line)?;
                }
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Object if word == "draw" => {
                let module = tokens
                    .get(1)
                    .map_or_default(|kind| kind.to_ascii_lowercase());
                let kind = match module.as_str() {
                    family if MODEL_DRAWS.contains(&family) => DrawKind::Family,
                    "w3dtreedraw" => DrawKind::Tree,
                    "w3dpropdraw" => DrawKind::Prop,
                    _ => DrawKind::Other,
                };
                let mut draw = DrawModule::new(kind);
                let tank = matches!(
                    module.as_str(),
                    "w3dtankdraw" | "w3doverlordtankdraw" | "w3dtanktruckdraw"
                );
                draw.tread_dust = tank
                    .then(|| ["TrackDebrisDirtLeft", "TrackDebrisDirtRight"].map(str::to_owned));
                draw.truck = match module.as_str() {
                    "w3dtruckdraw" | "w3doverlordtruckdraw" => {
                        Some(IniTruck::new(TruckDraw::Truck))
                    }
                    "w3dtanktruckdraw" => Some(IniTruck::new(TruckDraw::TankTruck)),
                    _ => None,
                };
                draw.stream = (module == "w3dprojectilestreamdraw").then(IniStreamDraw::default);
                draw.laser = (module == "w3dlaserdraw").then(IniLaserDraw::default);
                self.draw = Some(draw);
                self.stack.push(ReadBlock::Draw {
                    kind,
                    states: 0,
                    copied: false,
                });
            }
            ReadBlock::Prerequisites => {
                let open = self.object.as_mut().expect("prerequisites are an object's");
                open.object.build.prerequisite(word, at)?;
            }
            ReadBlock::Fight(block) => {
                let block = *block;
                let open = self.object.as_mut().expect("a combat block is an object's");
                match open.object.fight.field(block, word, at)? {
                    Some(inner) => self.stack.push(ReadBlock::Fight(inner)),
                    None if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    None => {}
                }
            }
            ReadBlock::Production(module) => {
                let module = *module;
                let open = self.object.as_mut().expect("a module is an object's");
                open.object.build.module_field(module, word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Upgrade => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.upgrades.last_mut();
                module
                    .expect("an upgrade block opened its module")
                    .field(word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Power => {
                let open = self.object.as_mut().expect("a module is an object's");
                open.object.powers.module_field(word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::VeterancyGain => {
                let open = self.object.as_mut().expect("a module is an object's");
                open.object.experience.start_field(word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::LockWeapon => {
                let open = self.object.as_mut().expect("a module is an object's");
                if word == "slottolock" {
                    let slot = WeaponSlot::of(at.value()?);
                    let slot = slot.ok_or(IniError::NotListed { line: at.number })?;
                    open.object.locked_slot = Some(slot);
                } else if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::GrantUpgrade => {
                let open = self.object.as_mut().expect("a module is an object's");
                if word == "upgradetogrant" {
                    open.object.granted.push(at.value()?.to_owned());
                }
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Propaganda => {
                let open = self.object.as_mut().expect("a module is an object's");
                let propaganda = open.object.propaganda.as_mut();
                let propaganda = propaganda.expect("a propaganda block opened its module");
                if !propaganda.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Horde => {
                let open = self.object.as_mut().expect("a module is an object's");
                let horde = open.object.horde.as_mut();
                let horde = horde.expect("a horde block opened its module");
                if !horde.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::BeaconPulse => {
                let open = self.object.as_mut().expect("a module is an object's");
                let pulse = open.object.beacon_pulse.as_mut();
                let pulse = pulse.expect("a beacon's block opened its module");
                if !pulse.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Slaved => {
                let open = self.object.as_mut().expect("a module is an object's");
                let slaved = open.object.slaved.as_mut();
                let slaved = slaved.expect("a slave's block opened its module");
                if !slaved.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::CompletionDie => {
                let open = self.object.as_mut().expect("a module is an object's");
                if word == "specialpowertemplate" {
                    (open.object.completes).push(at.value()?.to_owned());
                } else if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::UpgradeDie => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.upgrade_dies.last_mut();
                let module = module.expect("an upgrade death's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::CreateDie => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.create_dies.last_mut();
                let module = module.expect("a creation death's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::InstantDeath => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.instant_deaths.last_mut();
                let module = module.expect("an instant death's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Overcharge => {
                let open = self.object.as_mut().expect("a module is an object's");
                let overcharge = open.object.overcharge.as_mut();
                let overcharge = overcharge.expect("an overcharge block opened its module");
                if !overcharge.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::LauncherDoor => {
                let open = self.object.as_mut().expect("a module is an object's");
                let door = open.object.launcher_door.as_mut();
                let door = door.expect("a launcher's door block opened its module");
                if !door.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::NeutronBlast => {
                let open = self.object.as_mut().expect("a module is an object's");
                let blast = open.object.neutron_blast.as_mut();
                let blast = blast.expect("a neutron blast's block opened its module");
                if !blast.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::UplinkCannon => {
                let open = self.object.as_mut().expect("a module is an object's");
                let cannon = open.object.uplink_cannon.as_mut();
                let cannon = cannon.expect("a cannon's block opened its module");
                if !cannon.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Gunship => {
                let open = self.object.as_mut().expect("a module is an object's");
                let gunship = open.object.gunship.as_mut();
                let gunship = gunship.expect("a gunship's block opened its module");
                if !gunship.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::GunshipDeployment => {
                let open = self.object.as_mut().expect("a module is an object's");
                let deployment = open.object.deployments.last_mut();
                let deployment = deployment.expect("a deployment's block opened its module");
                if !deployment.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::PowerPlant => {
                let open = self.object.as_mut().expect("a module is an object's");
                match word {
                    // `parseDurationUnsignedInt` reads whole milliseconds.
                    "rodsextendtime" => {
                        let ms = u32::try_from(at.int()?).map_err(|_| IniError::Range { line })?;
                        open.object.rods_ms = Some(ms);
                    }
                    _ if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    _ => {}
                }
            }
            ReadBlock::RepairDock => {
                let open = self.object.as_mut().expect("a module is an object's");
                let dock = open.object.repair_dock.as_mut();
                let dock = dock.expect("a repair dock's block opened its module");
                if !dock.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Stealth => {
                let open = self.object.as_mut().expect("a module is an object's");
                let stealth = open.object.stealth.as_mut();
                let stealth = stealth.expect("a stealth's block opened its module");
                if !stealth.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Topple => {
                let open = self.object.as_mut().expect("a module is an object's");
                let topple = open.object.topple.as_mut();
                let topple = topple.expect("a topple's block opened its module");
                if !topple.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Railroad => {
                let open = self.object.as_mut().expect("a module is an object's");
                let railroad = open.object.railroad.as_mut();
                let railroad = railroad.expect("a railroad's block opened its module");
                if !railroad.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Float => {
                let open = self.object.as_mut().expect("a module is an object's");
                let float = open.object.float.as_mut();
                let float = float.expect("a float's block opened its module");
                if !float.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Poisoned => {
                let open = self.object.as_mut().expect("a module is an object's");
                let poisoned = open.object.poisoned.as_mut();
                let poisoned = poisoned.expect("a poisoned behavior's block opened its module");
                if !poisoned.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Steering => {
                let open = self.object.as_mut().expect("a module is an object's");
                let steering = open.object.steering.as_mut();
                let steering = steering.expect("a steering update's block opened its module");
                if !steering.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Flammable => {
                let open = self.object.as_mut().expect("a module is an object's");
                let flammable = open.object.flammable.as_mut();
                let flammable = flammable.expect("a flammable update's block opened its module");
                if !flammable.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::FireSpread => {
                let open = self.object.as_mut().expect("a module is an object's");
                let spread = open.object.fire_spread.as_mut();
                let spread = spread.expect("a fire spread's block opened its module");
                if !spread.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::DamageFx => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.damage_fx.last_mut();
                let module = module.expect("a damage effects' block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::FireCollide => {
                let open = self.object.as_mut().expect("a module is an object's");
                let collide = open.object.fire_collides.last_mut();
                let collide = collide.expect("a fire collide's block opened its module");
                if !collide.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::FireWeapon => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.fire_weapons.last_mut();
                let module = module.expect("a fire weapon block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::DeathWeapon => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.death_weapons.last_mut();
                let module = module.expect("a death weapon block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::EjectPilot => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.eject_pilots.last_mut();
                let module = module.expect("an ejection block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::HoleExpose => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.hole_expose.as_mut();
                let module = module.expect("a hole's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::RebuildHole => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.rebuild_hole.as_mut();
                let module = module.expect("a rebuild's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::BattlePlan => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.battle_plan.as_mut();
                let module = module.expect("a battle plan's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::PointDefense => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.point_defenses.last_mut();
                let module = module.expect("a point defense block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::SpecialAbility => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.special_abilities.last_mut();
                let module = module.expect("a special ability's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::PowerModule => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.power_modules.last_mut();
                let module = module.expect("a power's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Sabotage => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.sabotages.last_mut();
                let module = module.expect("a sabotage's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Convert => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.converts.last_mut();
                let module = module.expect("a convert's block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::StickyBomb => {
                let open = self.object.as_mut().expect("a module is an object's");
                let sticky = open.object.sticky.as_mut();
                let sticky = sticky.expect("a sticky bomb's block opened its module");
                if !sticky.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::DemoTrap => {
                let open = self.object.as_mut().expect("a module is an object's");
                let trap = open.object.demo_trap.as_mut();
                let trap = trap.expect("a demo trap's block opened its module");
                if !trap.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Minefield => {
                let open = self.object.as_mut().expect("a module is an object's");
                let field = open.object.minefield.as_mut();
                let field = field.expect("a minefield's block opened its module");
                if !field.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Assist => {
                let open = self.object.as_mut().expect("a module is an object's");
                let assist = open.object.assist.as_mut();
                let assist = assist.expect("an assist's block opened its module");
                if !assist.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Cleanup => {
                let open = self.object.as_mut().expect("a module is an object's");
                let cleanup = open.object.cleanup.as_mut();
                let cleanup = cleanup.expect("a cleanup's block opened its module");
                if !cleanup.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Collapse => {
                let open = self.object.as_mut().expect("a module is an object's");
                let collapse = open.object.collapse.as_mut();
                let collapse = collapse.expect("a collapse's block opened its module");
                if !collapse.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Detector => {
                let open = self.object.as_mut().expect("a module is an object's");
                let detector = open.object.detector.as_mut();
                let detector = detector.expect("a detector's block opened its module");
                if !detector.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::ShroudChange => {
                let open = self.object.as_mut().expect("a module is an object's");
                let change = open.object.shroud_change.as_mut();
                let change = change.expect("a shroud change's block opened its module");
                if !change.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::WeaponBonus => {
                let open = self.object.as_mut().expect("a module is an object's");
                let bonus = open.object.weapon_bonus.as_mut();
                let bonus = bonus.expect("a weapon bonus's block opened its module");
                if !bonus.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::GrantStealth => {
                let open = self.object.as_mut().expect("a module is an object's");
                let grant = open.object.grant_stealth.as_mut();
                let grant = grant.expect("a stealth's grant's block opened its module");
                if !grant.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::LeafletDrop => {
                let open = self.object.as_mut().expect("a module is an object's");
                let leaflets = open.object.leaflet_drop.as_mut();
                let leaflets = leaflets.expect("a leaflet drop's block opened its module");
                if !leaflets.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Emp => {
                let open = self.object.as_mut().expect("a module is an object's");
                let emp = open.object.emp.as_mut();
                let emp = emp.expect("an EMP's block opened its module");
                if !emp.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::HeightDie => {
                let open = self.object.as_mut().expect("a module is an object's");
                let die = open.object.height_die.as_mut();
                let die = die.expect("a height death's block opened its module");
                if !die.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Physics | ReadBlock::Lifetime | ReadBlock::Deletion => {
                let block = self.stack.last();
                let lifetime = matches!(block, Some(ReadBlock::Lifetime));
                let deletion = matches!(block, Some(ReadBlock::Deletion));
                let physics = !lifetime && !deletion;
                let open = self.object.as_mut().expect("a module is an object's");
                let object = &mut open.object;
                match word {
                    "mass" if physics => object.mass = at.real()?,
                    "lateralfriction" if physics => object.lateral_friction = Some(at.real()?),
                    "aerodynamicfriction" if physics => {
                        object.aerodynamic_friction = Some(at.real()?);
                    }
                    "minlifetime" | "maxlifetime" if !physics => {
                        let ms = if lifetime {
                            &mut object.lifetime_ms
                        } else {
                            &mut object.deletion_ms
                        };
                        let ms = ms.get_or_insert([0.0; 2]);
                        ms[usize::from(word == "maxlifetime")] = at.real()?;
                    }
                    _ if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    _ => {}
                }
            }
            ReadBlock::CrateCollide => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.crate_collides.last_mut();
                let module = module.expect("a crate collide block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::CrateDie => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.crate_dies.last_mut();
                let module = module.expect("a crate die block opened its module");
                if !module.field(word, at)? && ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Death => {
                let open = self.object.as_mut().expect("a module is an object's");
                let module = open.object.deaths.last_mut();
                module
                    .expect("a death block opened its module")
                    .field(word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::Supply(module) => {
                let module = *module;
                let open = self.object.as_mut().expect("a module is an object's");
                open.object.supply.module_field(module, word, at)?;
                // A gatherer's or a hacker's module is an AI module, whose turret combat reads.
                let inner = match module {
                    SupplyModule::Gatherer(_) | SupplyModule::Hacker => {
                        open.object.fight.field(FightBlock::Ai, word, at)?
                    }
                    SupplyModule::Dock
                    | SupplyModule::Center
                    | SupplyModule::Crippling
                    | SupplyModule::Spawn
                    | SupplyModule::Deposit
                    | SupplyModule::OverTime => None,
                };
                match inner {
                    Some(inner) => self.stack.push(ReadBlock::Fight(inner)),
                    None if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    None => {}
                }
            }
            ReadBlock::Repairer { gathers } => {
                let gathers = *gathers;
                let open = self.object.as_mut().expect("a module is an object's");
                let repair = open.object.repair.as_mut();
                let repair = repair.expect("a repairer's block opened its repair");
                if !repair.field(word, at)? && gathers {
                    let worker = SupplyModule::Gatherer(GathererClass::Worker);
                    (open.object.supply).module_field(worker, word, at)?;
                }
                // A repairer's module is an AI module, whose turret combat reads.
                match open.object.fight.field(FightBlock::Ai, word, at)? {
                    Some(inner) => self.stack.push(ReadBlock::Fight(inner)),
                    None if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
                    None => {}
                }
            }
            ReadBlock::Object if !self.object.as_ref().is_some_and(|open| open.reskin) => {
                let open = self
                    .object
                    .as_mut()
                    .expect("an object block holds an object");
                // A reskin's table sets none of these, so it keeps its base's.
                if open.object.build.field(word, at)? {
                    return Ok(());
                }
                if word == "behavior"
                    && let Some(&token) = tokens.get(1)
                {
                    open.object.die_end.take(token);
                    if let Some(class) = ModuleClass::of(token)
                        && let Some(block) = open.behavior(class, token)
                    {
                        self.stack.push(block);
                        return Ok(());
                    }
                }
                if let Some(block) = open.object.fight.open(word, tokens) {
                    self.stack.push(ReadBlock::Fight(block));
                    return Ok(());
                }
                if word == "clientupdate"
                    && tokens.get(1).is_some_and(|class| {
                        class.eq_ignore_ascii_case("AnimatedParticleSysBoneClientUpdate")
                    })
                {
                    open.object.bone_update = true;
                    self.stack.push(ReadBlock::Other);
                    return Ok(());
                }
                if word == "clientupdate"
                    && tokens
                        .get(1)
                        .is_some_and(|class| class.eq_ignore_ascii_case("SwayClientUpdate"))
                {
                    open.object.sway_update = true;
                    self.stack.push(ReadBlock::Other);
                    return Ok(());
                }
                if word == "clientupdate"
                    && tokens
                        .get(1)
                        .is_some_and(|class| class.eq_ignore_ascii_case("BeaconClientUpdate"))
                {
                    open.object.beacon_pulse = Some(IniBeaconPulse::default());
                    self.stack.push(ReadBlock::BeaconPulse);
                    return Ok(());
                }
                if open.object.voices.field(word, at)? || open.object.sounds.field(word, at)? {
                    return Ok(());
                }
                if word == "unitspecificsounds" && tokens.len() == 1 {
                    // `parsePerUnitSounds` starts the block's sounds again.
                    open.object.voices.create = None;
                    open.object.sounds.open_unit_specific();
                    self.stack.push(ReadBlock::UnitSounds);
                    return Ok(());
                }
                if word == "prerequisites" && tokens.len() == 1 {
                    // `parsePrerequisites` starts the list again.
                    open.object.build.prerequisites.clear();
                    self.stack.push(ReadBlock::Prerequisites);
                    return Ok(());
                }
                self.object_field(word, at)?;
            }
            ReadBlock::Contain => {
                let open = self.object.as_mut().expect("a module is an object's");
                let contain = open.object.contain.as_mut();
                contain
                    .expect("a contain block opened its module")
                    .field(word, at)?;
                if ObjectFiles::opens(word, tokens) {
                    self.stack.push(ReadBlock::Other);
                }
            }
            ReadBlock::UnitSounds => {
                let open = self.object.as_mut().expect("a block is an object's");
                open.object.voices.unit_specific(word, at)?;
                open.object.sounds.unit_specific(word, at)?;
            }
            ReadBlock::Object => self.object_field(word, at)?,
            ReadBlock::Other if ObjectFiles::opens(word, tokens) => {
                self.stack.push(ReadBlock::Other);
            }
            ReadBlock::Other => {}
        }
        Ok(())
    }

    /// A line of an object's own block: a field of its kinds, fence, scale, bridge, locomotors,
    /// sight or geometry, or a line that opens a block.
    fn object_field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let (tokens, line) = (at.tokens, at.number);
        match word {
            _ if matches!(
                word,
                "kindof"
                    | "fencewidth"
                    | "fencexoffset"
                    | "scale"
                    | "isbridge"
                    | "locomotor"
                    | "visionrange"
                    | "shroudclearingrange"
                    | "shroudrevealtoallrange"
                    | "radarpriority"
                    | "experiencevalue"
                    | "experiencerequired"
                    | "istrainable"
                    | "transportslotcount"
                    | "energyproduction"
                    | "energybonus"
                    | "buttonimage"
                    | "crusherlevel"
                    | "crushablelevel"
            ) || word.starts_with("geometry") =>
            {
                let open = self
                    .object
                    .as_mut()
                    .expect("an object block holds an object");
                let object = &mut open.object;
                // A reskin's table sets its fence's width and offset and its geometry; the game's
                // release build skips a field the table lacks, as its kinds, its scale, whether it
                // is a bridge and its locomotors.
                if object.geometry.field(word, at)? {
                    return Ok(());
                }
                match word {
                    "fencewidth" => object.fence_width = at.real()?,
                    "fencexoffset" => object.fence_x_offset = at.real()?,
                    _ if open.reskin => {}
                    "kindof" => object.kinds.set_by(at)?,
                    "isbridge" => object.is_bridge = at.yes()?,
                    "transportslotcount" => object.transport_slots = at.int()?,
                    "energyproduction" => object.energy = at.int()?,
                    "energybonus" => object.energy_bonus = at.int()?,
                    "buttonimage" => object.button_image = Some(at.value()?.to_owned()),
                    "visionrange" => object.vision_range = at.real()?,
                    "crusherlevel" | "crushablelevel" => {
                        object.crush.field(word, at)?;
                    }
                    "experiencevalue" | "experiencerequired" | "istrainable" => {
                        object.experience.field(word, at)?;
                    }
                    "shroudclearingrange" => object.shroud_clearing_range = at.real()?,
                    "shroudrevealtoallrange" => object.reveal_to_all_range = at.real()?,
                    "radarpriority" => {
                        object.radar_priority = match at.value()?.to_ascii_uppercase().as_str() {
                            "INVALID" => RadarPriority::Unset,
                            "NOT_ON_RADAR" => RadarPriority::NotOnRadar,
                            "LOCAL_UNIT_ONLY" => RadarPriority::LocalUnitOnly,
                            "STRUCTURE" | "UNIT" => RadarPriority::Shown,
                            // As `RadarPriorityNames` lists no other.
                            _ => return Err(IniError::NotListed { line: at.number }),
                        };
                    }
                    "locomotor" => {
                        let set = IniLocomotorSet::read(at)?;
                        let names = tokens[2..]
                            .iter()
                            .filter(|name| !name.eq_ignore_ascii_case("none"))
                            .map(|&name| name.to_owned());
                        object.locomotor_sets.insert(set, names.collect());
                    }
                    "scale" => {
                        let scale = ModelScale::new(at.real()?);
                        object.scale = scale.ok_or(IniError::Scale { line })?;
                    }
                    _ => {}
                }
            }
            _ if ObjectFiles::opens(word, tokens) => self.stack.push(ReadBlock::Other),
            _ => {}
        }
        Ok(())
    }
}
