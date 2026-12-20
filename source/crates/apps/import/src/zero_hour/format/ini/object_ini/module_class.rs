use crate::zero_hour::format::ini::object_ini::ini_contain::ContainClass;
use crate::zero_hour::format::ini::object_ini::ini_convert::ConvertKind;
use crate::zero_hour::format::ini::object_ini::ini_damage_fx::DamageFxKind;
use crate::zero_hour::format::ini::object_ini::ini_sabotage::SabotageKind;

/// The class a `Behavior` line of an object names, of those the import reads: the one reader of
/// the line's token, so a class has one meaning whatever module reads its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModuleClass {
    SupplyWarehouseDock,
    /// A `SupplyWarehouseCripplingBehavior`, which cripples its object's dock and heals it.
    SupplyWarehouseCrippling,
    SupplyCenterDock,
    OclUpdate,
    Spawn,
    AutoDeposit,
    OclSpecialPower,
    BaseRegenerate,
    StickyBomb,
    DemoTrap,
    /// A `MinefieldBehavior`, whose object is a field of mines its touchers set off.
    Minefield,
    SquishCollide,
    Topple,
    /// A `RailroadBehavior`, whose object is a train's engine or car.
    Railroad,
    /// A `FloatUpdate`, whose object's drawing rocks as it floats.
    Float,
    Poisoned,
    /// An `AnimationSteeringUpdate`, whose object's look steers through its turns.
    Steering,
    Flammable,
    /// A `FireSpreadUpdate`, whose object's burning sets the closest flammable object aflame.
    FireSpread,
    /// A `FireWeaponCollide`, whose weapon its object fires at what touches it.
    FireCollide,
    /// A `TransitionDamageFX` or a `BoneFXUpdate`, whose effects its object plays by its body
    /// state.
    DamageFx(DamageFxKind),
    FireWeapon,
    /// A `FireWeaponWhenDeadBehavior`, whose weapon its object fires as it dies.
    DeathWeapon,
    /// An `EjectPilotDie`, whose object ejects its pilot as it dies.
    EjectPilot,
    /// A `RebuildHoleExposeDie`, whose object leaves a hole as it dies.
    HoleExpose,
    /// A `RebuildHoleBehavior`, whose hole rebuilds its building.
    RebuildHole,
    /// A `BattlePlanUpdate`, whose object chooses its player's battle plan.
    BattlePlan,
    PointDefense,
    SpecialAbility,
    /// A module of a class that derives `SpecialPowerModule` but `OCLSpecialPower`, whose power
    /// may start paused.
    PowerModule(PowerClass),
    Assist,
    Cleanup,
    Collapse,
    Upgrade(UpgradeClass),
    Physics,
    Lifetime,
    PropagandaTower,
    Horde,
    /// A `SlavedUpdate`, whose object follows its master.
    Slaved,
    /// A `WanderAIUpdate`, whose object walks about while idle.
    Wander,
    /// A `RadiusDecalUpdate`, whose object shows the decal of an attack its power orders.
    RadiusDecal,
    /// An `UpgradeDie`, whose object frees an upgrade of its producer as it dies.
    UpgradeDie,
    /// A `SpecialPowerCompletionDie`, whose object completes its special power as it dies.
    CompletionDie,
    /// A `CreateObjectDie`, whose object makes a creation list as it dies.
    CreateDie,
    /// An `InstantDeathBehavior`, whose object plays an effect list, makes a creation list and
    /// fires a weapon as it dies.
    InstantDeath,
    Overcharge,
    /// A `MissileLauncherBuildingUpdate`, whose door its power's ready frame drives.
    LauncherDoor,
    /// A `NeutronBlastBehavior`, whose object's death sets off a neutron blast.
    NeutronBlast,
    /// A `ParticleUplinkCannonUpdate`, whose object fires its power's beam.
    UplinkCannon,
    /// A `SpectreGunshipUpdate`, whose object circles its power's aim.
    Gunship,
    /// A `SpectreGunshipDeploymentUpdate`, whose object makes its power's gunship.
    GunshipDeployment,
    /// A `PowerPlantUpdate`, whose plant's rods its upgrade extends.
    PowerPlant,
    RepairDock,
    GrantUpgradeCreate,
    LockWeaponCreate,
    VeterancyGainCreate,
    Contain(ContainClass),
    Death(DeathClass),
    /// A crate collide module, whose class says what the crate gives its taker.
    CrateCollide(CrateClass),
    /// A `Sabotage*CrateCollide`, whose class says what building it sabotages.
    Sabotage(SabotageKind),
    /// A `ConvertToHijackedVehicleCrateCollide` or a `ConvertToCarBombCrateCollide`, whose kind
    /// says what it does to the vehicle its object walks into.
    Convert(ConvertKind),
    CreateCrateDie,
    DeletionUpdate,
    DumbProjectile,
    /// A `MissileAIUpdate`, which is no AI module of an object that fights.
    Missile,
    NeutronMissile,
    Ai(AiClass),
    Production,
    ProductionExit(ExitClass),
    ParkingPlace,
    Stealth,
    StealthDetector,
    ShroudChange,
    /// A `WeaponBonusUpdate`, which gives a weapon bonus to the allies about its object.
    WeaponBonus,
    /// A `GrantStealthBehavior`, which grants a stealth to its player's units about its object.
    GrantStealth,
    /// A `LeafletDropBehavior`, which disables its object's enemies about it as it dies.
    LeafletDrop,
    /// An `EMPUpdate`, which strikes the vehicles and structures about its object.
    Emp,
    HeightDie,
    /// A `SmartBombTargetHomingUpdate`, which steers its bomb toward its target.
    SmartBombHoming,
}

/// An AI module's class: those whose own fields the import reads, and `Other` for every other
/// class whose name ends in `AIUpdate` or `AIUpdateInterface`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AiClass {
    SupplyTruck,
    Worker,
    Dozer,
    Chinook,
    HackInternet,
    Jet,
    Delivery,
    AssaultTransport,
    Deploy,
    Other,
}

/// An upgrade module's class: those whose effect the import reads, `AutoHealBehavior`,
/// `CountermeasuresBehavior` and `GenerateMinefieldBehavior` among them, and `Other` for every
/// other class whose name ends in `Upgrade`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UpgradeClass {
    Armor,
    WeaponSet,
    WeaponBonus,
    MaxHealth,
    PowerPlant,
    Radar,
    ModelCondition,
    SubObjects,
    ObjectCreation,
    PassengersFire,
    Stealth,
    CommandSet,
    LocomotorSet,
    ExperienceScalar,
    UnpausePower,
    GrantScience,
    CostModifier,
    ReplaceObject,
    SpyVision,
    AutoHeal,
    Countermeasures,
    Minefield,
    Other,
}

/// A death module's class: a slow death, an aircraft's, a neutron missile's, or an `FXListDie`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeathClass {
    SlowDeath,
    JetSlowDeath,
    HelicopterSlowDeath,
    NeutronSlowDeath,
    FxListDie,
}

/// A crate collide module's class, of those the import reads: a salvage crate's, a money
/// crate's, a level crate's and a free unit crate's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CrateClass {
    Salvage,
    Money,
    Veterancy,
    Unit,
}

/// A class that derives `SpecialPowerModule`, but `OCLSpecialPower`, which the import reads
/// whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerClass {
    SpecialPowerModule,
    SpecialAbility,
    BaikonurLaunch,
    CashBounty,
    CashHack,
    CleanupArea,
    Defector,
    Demoralize,
    FireWeapon,
    SpyVision,
}

/// A production exit module's class, of those that name their points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitClass {
    Default,
    Queue,
    SupplyCenter,
}

impl ModuleClass {
    /// Each class of a fixed name, by that name in lowercase, each once.
    const NAMED: &[(&str, Self)] = &[
        ("supplywarehousedockupdate", Self::SupplyWarehouseDock),
        (
            "supplywarehousecripplingbehavior",
            Self::SupplyWarehouseCrippling,
        ),
        ("supplycenterdockupdate", Self::SupplyCenterDock),
        ("oclupdate", Self::OclUpdate),
        ("spawnbehavior", Self::Spawn),
        ("autodepositupdate", Self::AutoDeposit),
        ("oclspecialpower", Self::OclSpecialPower),
        ("autohealbehavior", Self::Upgrade(UpgradeClass::AutoHeal)),
        (
            "countermeasuresbehavior",
            Self::Upgrade(UpgradeClass::Countermeasures),
        ),
        (
            "generateminefieldbehavior",
            Self::Upgrade(UpgradeClass::Minefield),
        ),
        ("baseregenerateupdate", Self::BaseRegenerate),
        ("stickybombupdate", Self::StickyBomb),
        ("demotrapupdate", Self::DemoTrap),
        ("minefieldbehavior", Self::Minefield),
        ("squishcollide", Self::SquishCollide),
        ("toppleupdate", Self::Topple),
        ("railroadbehavior", Self::Railroad),
        ("floatupdate", Self::Float),
        ("poisonedbehavior", Self::Poisoned),
        ("animationsteeringupdate", Self::Steering),
        ("flammableupdate", Self::Flammable),
        ("firespreadupdate", Self::FireSpread),
        ("fireweaponcollide", Self::FireCollide),
        (
            "transitiondamagefx",
            Self::DamageFx(DamageFxKind::Transition),
        ),
        ("bonefxupdate", Self::DamageFx(DamageFxKind::Bones)),
        ("fireweaponupdate", Self::FireWeapon),
        ("fireweaponwhendeadbehavior", Self::DeathWeapon),
        ("ejectpilotdie", Self::EjectPilot),
        ("rebuildholeexposedie", Self::HoleExpose),
        ("rebuildholebehavior", Self::RebuildHole),
        ("battleplanupdate", Self::BattlePlan),
        ("pointdefenselaserupdate", Self::PointDefense),
        ("specialabilityupdate", Self::SpecialAbility),
        (
            "specialpowermodule",
            Self::PowerModule(PowerClass::SpecialPowerModule),
        ),
        (
            "specialability",
            Self::PowerModule(PowerClass::SpecialAbility),
        ),
        (
            "baikonurlaunchpower",
            Self::PowerModule(PowerClass::BaikonurLaunch),
        ),
        ("cashbountypower", Self::PowerModule(PowerClass::CashBounty)),
        (
            "cashhackspecialpower",
            Self::PowerModule(PowerClass::CashHack),
        ),
        (
            "cleanupareapower",
            Self::PowerModule(PowerClass::CleanupArea),
        ),
        (
            "defectorspecialpower",
            Self::PowerModule(PowerClass::Defector),
        ),
        (
            "demoralizespecialpower",
            Self::PowerModule(PowerClass::Demoralize),
        ),
        ("fireweaponpower", Self::PowerModule(PowerClass::FireWeapon)),
        (
            "spyvisionspecialpower",
            Self::PowerModule(PowerClass::SpyVision),
        ),
        ("assistedtargetingupdate", Self::Assist),
        ("cleanuphazardupdate", Self::Cleanup),
        ("structurecollapseupdate", Self::Collapse),
        ("armorupgrade", Self::Upgrade(UpgradeClass::Armor)),
        ("weaponsetupgrade", Self::Upgrade(UpgradeClass::WeaponSet)),
        (
            "weaponbonusupgrade",
            Self::Upgrade(UpgradeClass::WeaponBonus),
        ),
        ("maxhealthupgrade", Self::Upgrade(UpgradeClass::MaxHealth)),
        ("powerplantupgrade", Self::Upgrade(UpgradeClass::PowerPlant)),
        ("radarupgrade", Self::Upgrade(UpgradeClass::Radar)),
        (
            "modelconditionupgrade",
            Self::Upgrade(UpgradeClass::ModelCondition),
        ),
        ("subobjectsupgrade", Self::Upgrade(UpgradeClass::SubObjects)),
        (
            "objectcreationupgrade",
            Self::Upgrade(UpgradeClass::ObjectCreation),
        ),
        (
            "passengersfireupgrade",
            Self::Upgrade(UpgradeClass::PassengersFire),
        ),
        ("commandsetupgrade", Self::Upgrade(UpgradeClass::CommandSet)),
        (
            "locomotorsetupgrade",
            Self::Upgrade(UpgradeClass::LocomotorSet),
        ),
        (
            "experiencescalarupgrade",
            Self::Upgrade(UpgradeClass::ExperienceScalar),
        ),
        (
            "grantscienceupgrade",
            Self::Upgrade(UpgradeClass::GrantScience),
        ),
        (
            "unpausespecialpowerupgrade",
            Self::Upgrade(UpgradeClass::UnpausePower),
        ),
        (
            "costmodifierupgrade",
            Self::Upgrade(UpgradeClass::CostModifier),
        ),
        (
            "replaceobjectupgrade",
            Self::Upgrade(UpgradeClass::ReplaceObject),
        ),
        ("stealthupgrade", Self::Upgrade(UpgradeClass::Stealth)),
        ("spyvisionupdate", Self::Upgrade(UpgradeClass::SpyVision)),
        ("stealthupdate", Self::Stealth),
        ("stealthdetectorupdate", Self::StealthDetector),
        ("dynamicshroudclearingrangeupdate", Self::ShroudChange),
        ("weaponbonusupdate", Self::WeaponBonus),
        ("grantstealthbehavior", Self::GrantStealth),
        ("leafletdropbehavior", Self::LeafletDrop),
        ("empupdate", Self::Emp),
        ("heightdieupdate", Self::HeightDie),
        ("smartbombtargethomingupdate", Self::SmartBombHoming),
        ("physicsbehavior", Self::Physics),
        ("lifetimeupdate", Self::Lifetime),
        ("propagandatowerbehavior", Self::PropagandaTower),
        ("hordeupdate", Self::Horde),
        ("slavedupdate", Self::Slaved),
        ("wanderaiupdate", Self::Wander),
        ("radiusdecalupdate", Self::RadiusDecal),
        ("upgradedie", Self::UpgradeDie),
        ("specialpowercompletiondie", Self::CompletionDie),
        ("createobjectdie", Self::CreateDie),
        ("instantdeathbehavior", Self::InstantDeath),
        ("overchargebehavior", Self::Overcharge),
        ("missilelauncherbuildingupdate", Self::LauncherDoor),
        ("neutronblastbehavior", Self::NeutronBlast),
        ("particleuplinkcannonupdate", Self::UplinkCannon),
        ("spectregunshipupdate", Self::Gunship),
        ("spectregunshipdeploymentupdate", Self::GunshipDeployment),
        ("powerplantupdate", Self::PowerPlant),
        ("repairdockupdate", Self::RepairDock),
        ("grantupgradecreate", Self::GrantUpgradeCreate),
        ("lockweaponcreate", Self::LockWeaponCreate),
        ("veterancygaincreate", Self::VeterancyGainCreate),
        ("transportcontain", Self::Contain(ContainClass::Transport)),
        ("garrisoncontain", Self::Contain(ContainClass::Garrison)),
        ("opencontain", Self::Contain(ContainClass::Open)),
        ("cavecontain", Self::Contain(ContainClass::Cave)),
        ("healcontain", Self::Contain(ContainClass::Heal)),
        (
            "internethackcontain",
            Self::Contain(ContainClass::InternetHack),
        ),
        (
            "railedtransportcontain",
            Self::Contain(ContainClass::RailedTransport),
        ),
        (
            "riderchangecontain",
            Self::Contain(ContainClass::RiderChange),
        ),
        ("mobnexuscontain", Self::Contain(ContainClass::MobNexus)),
        ("tunnelcontain", Self::Contain(ContainClass::Tunnel)),
        ("overlordcontain", Self::Contain(ContainClass::Overlord)),
        ("helixcontain", Self::Contain(ContainClass::Helix)),
        ("parachutecontain", Self::Contain(ContainClass::Parachute)),
        ("slowdeathbehavior", Self::Death(DeathClass::SlowDeath)),
        (
            "jetslowdeathbehavior",
            Self::Death(DeathClass::JetSlowDeath),
        ),
        (
            "helicopterslowdeathbehavior",
            Self::Death(DeathClass::HelicopterSlowDeath),
        ),
        (
            "neutronmissileslowdeathbehavior",
            Self::Death(DeathClass::NeutronSlowDeath),
        ),
        ("fxlistdie", Self::Death(DeathClass::FxListDie)),
        ("dumbprojectilebehavior", Self::DumbProjectile),
        ("missileaiupdate", Self::Missile),
        ("neutronmissileupdate", Self::NeutronMissile),
        ("supplytruckaiupdate", Self::Ai(AiClass::SupplyTruck)),
        ("workeraiupdate", Self::Ai(AiClass::Worker)),
        ("dozeraiupdate", Self::Ai(AiClass::Dozer)),
        ("chinookaiupdate", Self::Ai(AiClass::Chinook)),
        ("hackinternetaiupdate", Self::Ai(AiClass::HackInternet)),
        ("jetaiupdate", Self::Ai(AiClass::Jet)),
        ("deliverpayloadaiupdate", Self::Ai(AiClass::Delivery)),
        ("deploystyleaiupdate", Self::Ai(AiClass::Deploy)),
        (
            "assaulttransportaiupdate",
            Self::Ai(AiClass::AssaultTransport),
        ),
        ("productionupdate", Self::Production),
        (
            "defaultproductionexitupdate",
            Self::ProductionExit(ExitClass::Default),
        ),
        (
            "queueproductionexitupdate",
            Self::ProductionExit(ExitClass::Queue),
        ),
        (
            "supplycenterproductionexitupdate",
            Self::ProductionExit(ExitClass::SupplyCenter),
        ),
        ("parkingplacebehavior", Self::ParkingPlace),
        (
            "salvagecratecollide",
            Self::CrateCollide(CrateClass::Salvage),
        ),
        ("moneycratecollide", Self::CrateCollide(CrateClass::Money)),
        (
            "veterancycratecollide",
            Self::CrateCollide(CrateClass::Veterancy),
        ),
        ("unitcratecollide", Self::CrateCollide(CrateClass::Unit)),
        (
            "converttohijackedvehiclecratecollide",
            Self::Convert(ConvertKind::Hijack),
        ),
        (
            "converttocarbombcratecollide",
            Self::Convert(ConvertKind::CarBomb),
        ),
        (
            "sabotagepowerplantcratecollide",
            Self::Sabotage(SabotageKind::PowerPlant),
        ),
        (
            "sabotagemilitaryfactorycratecollide",
            Self::Sabotage(SabotageKind::MilitaryFactory),
        ),
        (
            "sabotagecommandcentercratecollide",
            Self::Sabotage(SabotageKind::CommandCenter),
        ),
        (
            "sabotagesuperweaponcratecollide",
            Self::Sabotage(SabotageKind::Superweapon),
        ),
        (
            "sabotagesupplycentercratecollide",
            Self::Sabotage(SabotageKind::SupplyCenter),
        ),
        (
            "sabotagesupplydropzonecratecollide",
            Self::Sabotage(SabotageKind::SupplyDropzone),
        ),
        (
            "sabotageinternetcentercratecollide",
            Self::Sabotage(SabotageKind::InternetCenter),
        ),
        (
            "sabotagefakebuildingcratecollide",
            Self::Sabotage(SabotageKind::FakeBuilding),
        ),
        ("createcratedie", Self::CreateCrateDie),
        ("deletionupdate", Self::DeletionUpdate),
    ];

    /// The class `token` names, of either case: the one of its name, else an AI module of no
    /// fields of its own for a name that ends in `AIUpdate` or `AIUpdateInterface`, else an
    /// upgrade module of no effect the import reads for one that ends in `Upgrade`; none for a
    /// class the import does not read.
    pub(crate) fn of(token: &str) -> Option<Self> {
        let name = token.to_ascii_lowercase();
        let named = Self::NAMED.iter().find(|(named, _)| *named == name);
        if let Some(&(_, class)) = named {
            Some(class)
        } else if name.ends_with("aiupdate") || name.ends_with("aiupdateinterface") {
            Some(Self::Ai(AiClass::Other))
        } else if name.ends_with("upgrade") {
            Some(Self::Upgrade(UpgradeClass::Other))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_token_of_either_case_names_one_class() {
        // Each fixed name is lowercase, names one class, and reads back to it in upper case.
        for (at, &(name, class)) in ModuleClass::NAMED.iter().enumerate() {
            assert_eq!(name, name.to_ascii_lowercase());
            let again = ModuleClass::NAMED
                .iter()
                .position(|&(other, _)| other == name);
            assert_eq!(again, Some(at), "{name}");
            let classes = ModuleClass::NAMED
                .iter()
                .filter(|&&(_, other)| other == class);
            assert_eq!(classes.count(), 1, "{name}");
            assert_eq!(ModuleClass::of(&name.to_ascii_uppercase()), Some(class));
        }
        // A name of no class ends as an AI module's, as an upgrade module's, or as neither; a
        // missile's module ends as an AI module's and is none.
        let read =
            ["FooAIUpdate", "AIUpdateInterface", "FooUpgrade", "Foo", ""].map(ModuleClass::of);
        let ai = Some(ModuleClass::Ai(AiClass::Other));
        let upgrade = Some(ModuleClass::Upgrade(UpgradeClass::Other));
        assert_eq!(read, [ai, ai, upgrade, None, None]);
        assert_eq!(
            ModuleClass::of("MissileAIUpdate"),
            Some(ModuleClass::Missile)
        );
    }
}
