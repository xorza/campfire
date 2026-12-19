use std::collections::BTreeMap;

use campfire_client_files::{ModelScale, SwayFrame};

use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::creation_list_ini::{CreationListIni, IniAttack};
use crate::zero_hour::format::ini::object_ini::die_end::DieEnd;
use crate::zero_hour::format::ini::object_ini::draw_module::{DrawKind, DrawModule};
use crate::zero_hour::format::ini::object_ini::fight_data::{BodyKind, FightData, IniBody};
use crate::zero_hour::format::ini::object_ini::geometry::Geometry;
use crate::zero_hour::format::ini::object_ini::ini_assist::IniAssist;
use crate::zero_hour::format::ini::object_ini::ini_auto_heal::IniAutoHeal;
use crate::zero_hour::format::ini::object_ini::ini_battle_plan::IniBattlePlan;
use crate::zero_hour::format::ini::object_ini::ini_beacon_pulse::IniBeaconPulse;
use crate::zero_hour::format::ini::object_ini::ini_build::IniBuild;
use crate::zero_hour::format::ini::object_ini::ini_cleanup::IniCleanup;
use crate::zero_hour::format::ini::object_ini::ini_collapse::IniCollapse;
use crate::zero_hour::format::ini::object_ini::ini_contain::{ContainClass, IniContain};
use crate::zero_hour::format::ini::object_ini::ini_convert::{ConvertKind, IniConvert};
use crate::zero_hour::format::ini::object_ini::ini_crate_collide::IniCrateCollide;
use crate::zero_hour::format::ini::object_ini::ini_crate_die::IniCrateDie;
use crate::zero_hour::format::ini::object_ini::ini_create_die::IniCreateDie;
use crate::zero_hour::format::ini::object_ini::ini_crush::IniCrush;
use crate::zero_hour::format::ini::object_ini::ini_damage_fx::IniDamageFx;
use crate::zero_hour::format::ini::object_ini::ini_death::IniDeath;
use crate::zero_hour::format::ini::object_ini::ini_death_weapon::IniDeathWeapon;
use crate::zero_hour::format::ini::object_ini::ini_demo_trap::IniDemoTrap;
use crate::zero_hour::format::ini::object_ini::ini_detector::IniDetector;
use crate::zero_hour::format::ini::object_ini::ini_die::{DieLeft, IniDie};
use crate::zero_hour::format::ini::object_ini::ini_die_mux::IniDieMux;
use crate::zero_hour::format::ini::object_ini::ini_eject_pilot::IniEjectPilot;
use crate::zero_hour::format::ini::object_ini::ini_emp::IniEmp;
use crate::zero_hour::format::ini::object_ini::ini_experience::IniExperience;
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
use crate::zero_hour::format::ini::object_ini::ini_minefield_maker::IniMinefieldMaker;
use crate::zero_hour::format::ini::object_ini::ini_neutron_blast::IniNeutronBlast;
use crate::zero_hour::format::ini::object_ini::ini_overcharge::IniOvercharge;
use crate::zero_hour::format::ini::object_ini::ini_point_defense::IniPointDefense;
use crate::zero_hour::format::ini::object_ini::ini_poisoned::IniPoisoned;
use crate::zero_hour::format::ini::object_ini::ini_power::IniPowers;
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
use crate::zero_hour::format::ini::object_ini::ini_status_test::ObjectStatus;
use crate::zero_hour::format::ini::object_ini::ini_stealth::IniStealth;
use crate::zero_hour::format::ini::object_ini::ini_steering::IniSteering;
use crate::zero_hour::format::ini::object_ini::ini_sticky_bomb::IniStickyBomb;
use crate::zero_hour::format::ini::object_ini::ini_stream_draw::IniStreamDraw;
use crate::zero_hour::format::ini::object_ini::ini_supply::IniSupply;
use crate::zero_hour::format::ini::object_ini::ini_topple::IniTopple;
use crate::zero_hour::format::ini::object_ini::ini_unit_sounds::IniUnitSounds;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_die::IniUpgradeDie;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::format::ini::object_ini::ini_uplink_cannon::IniUplinkCannon;
use crate::zero_hour::format::ini::object_ini::ini_voices::IniVoices;
use crate::zero_hour::format::ini::object_ini::ini_way::IniWay;
use crate::zero_hour::format::ini::object_ini::ini_weapon_bonus::IniWeaponBonus;
use crate::zero_hour::format::ini::object_ini::object_kinds::{ObjectKind, ObjectKinds};
use crate::zero_hour::format::ini::object_ini::set_condition::SetCondition;
use crate::zero_hour::format::ini::object_ini::{IniFile, ObjectId};
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// An object as the game holds it once read, a reskin a copy of its base with its own fields
/// over it (`ThingTemplate::copyFrom`): its name as the INI writes it, its draw modules, and the
/// fields that say how the game draws, places and moves it: its kinds, its fence's width, its
/// asset scale, whether it is a landmark bridge, its geometry and its normal locomotors by name,
/// each the game's default when absent; and its upgrade modules, in the order it gives them.
#[derive(Debug, Clone)]
pub(crate) struct IniObject {
    pub(crate) id: ObjectId,
    pub(crate) name: String,
    /// The file that defines it, a reskin's own.
    pub(super) file: IniFile,
    pub(super) draws: Vec<DrawModule>,
    /// Whether it has an `AnimatedParticleSysBoneClientUpdate`, which moves the systems of its
    /// first model draw's states to their bones each frame.
    pub(super) bone_update: bool,
    /// Whether it has a `SwayClientUpdate`, which sways its drawing in the breeze.
    pub(super) sway_update: bool,
    pub(super) kinds: ObjectKinds,
    pub(super) fence_width: f32,
    pub(super) fence_x_offset: f32,
    pub(super) scale: ModelScale,
    pub(super) is_bridge: bool,
    pub(super) geometry: Geometry,
    /// The locomotors of each set its lines fill, in the order a line names them.
    pub(super) locomotor_sets: BTreeMap<IniLocomotorSet, Vec<String>>,
    pub(super) build: IniBuild,
    pub(super) supply: IniSupply,
    pub(super) fight: FightData,
    pub(super) upgrades: Vec<IniUpgradeModule>,
    pub(super) deaths: Vec<IniDeath>,
    /// Its `PhysicsBehavior`'s `Mass`, 1 when it has none, as `DEFAULT_MASS`.
    pub(super) mass: f32,
    /// Its `PhysicsBehavior`'s `LateralFriction`, a share a second, none when it has none.
    pub(super) lateral_friction: Option<f32>,
    /// Its `PhysicsBehavior`'s `AerodynamicFriction`, a share a second, none when it has none.
    pub(super) aerodynamic_friction: Option<f32>,
    /// Its last `HeightDieUpdate`, none when it has none.
    pub(super) height_die: Option<IniHeightDie>,
    /// Whether it holds a `SmartBombTargetHomingUpdate`, which steers it toward its target as it
    /// falls.
    pub(super) homes: bool,
    /// Its `LifetimeUpdate`'s `MinLifetime` and `MaxLifetime`, in milliseconds.
    pub(super) lifetime_ms: Option<[f32; 2]>,
    /// Its `DeletionUpdate`'s `MinLifetime` and `MaxLifetime`, in milliseconds, which destroy it
    /// with no death.
    pub(super) deletion_ms: Option<[f32; 2]>,
    /// Its crate collide modules, and its `CreateCrateDie`s, each in the order it gives them.
    pub(super) crate_collides: Vec<IniCrateCollide>,
    pub(super) crate_dies: Vec<IniCrateDie>,
    /// Its `PropagandaTowerBehavior`, none when it has none.
    pub(super) propaganda: Option<IniPropaganda>,
    /// Its last `HordeUpdate`, none when it has none.
    pub(super) horde: Option<IniHorde>,
    /// Its last `BeaconClientUpdate`, none when it has none.
    pub(super) beacon_pulse: Option<IniBeaconPulse>,
    /// Its last `SlavedUpdate`, none when it has none.
    pub(super) slaved: Option<IniSlaved>,
    /// Whether it has a `WanderAIUpdate`.
    pub(super) wanders: bool,
    /// Whether it has a `RadiusDecalUpdate`.
    pub(super) radius_decal: bool,
    /// Its `UpgradeDie`s, in the order it gives them.
    pub(super) upgrade_dies: Vec<IniUpgradeDie>,
    /// The special power each of its `SpecialPowerCompletionDie`s completes as it dies, in the
    /// order it gives them (`SpecialPowerCompletionDie::onDie`).
    pub(super) completes: Vec<String>,
    /// Its `CreateObjectDie`s, in the order it gives them.
    pub(super) create_dies: Vec<IniCreateDie>,
    /// Its `InstantDeathBehavior`s, in the order it gives them.
    pub(super) instant_deaths: Vec<IniInstantDeath>,
    /// Its `OverchargeBehavior`, none when it has none.
    pub(super) overcharge: Option<IniOvercharge>,
    /// Its `MissileLauncherBuildingUpdate`, none when it has none.
    pub(super) launcher_door: Option<IniLauncherDoor>,
    /// Its last `NeutronBlastBehavior`, none when it has none.
    pub(super) neutron_blast: Option<IniNeutronBlast>,
    /// Its `ParticleUplinkCannonUpdate`, none when it has none.
    pub(super) uplink_cannon: Option<IniUplinkCannon>,
    /// Its last `SpectreGunshipUpdate`, none when it has none.
    pub(super) gunship: Option<IniGunship>,
    /// Its `SpectreGunshipDeploymentUpdate`s, in their order.
    pub(super) deployments: Vec<IniGunshipDeployment>,
    /// Of the object the import makes of a cannon's beam, the cannon it is the beam of; none for
    /// an object the game defines (09-zero-hour.md, The Particle Cannon's beam is a unit its
    /// building drives).
    pub(crate) beam_of: Option<IniUplinkCannon>,
    /// Its `RepairDockUpdate`, none when it has none.
    pub(super) repair_dock: Option<IniRepairDock>,
    /// Its last `StealthUpdate` and its last `StealthDetectorUpdate`, none when it has none, as
    /// `Object` keeps its last stealth.
    pub(super) stealth: Option<IniStealth>,
    pub(super) detector: Option<IniDetector>,
    /// Its last `DynamicShroudClearingRangeUpdate`, none when it has none.
    pub(super) shroud_change: Option<IniShroudChange>,
    /// Its last `WeaponBonusUpdate`, none when it has none.
    pub(super) weapon_bonus: Option<IniWeaponBonus>,
    /// Its last `GrantStealthBehavior`, none when it has none.
    pub(super) grant_stealth: Option<IniGrantStealth>,
    /// Its last `LeafletDropBehavior` and its last `EMPUpdate`, none when it has none.
    pub(super) leaflet_drop: Option<IniLeafletDrop>,
    pub(super) emp: Option<IniEmp>,
    /// Its `DozerAIUpdate`'s or `WorkerAIUpdate`'s repair, none when it has neither.
    pub(super) repair: Option<IniRepair>,
    pub(super) voices: IniVoices,
    pub(super) sounds: IniUnitSounds,
    /// Its `VisionRange`, 0 when absent, and its `ShroudClearingRange`, -1 when absent, as
    /// `ThingTemplate` starts them.
    pub(super) vision_range: f32,
    pub(super) shroud_clearing_range: f32,
    /// Its `ShroudRevealToAllRange`, -1 when absent, as `ThingTemplate` starts it.
    pub(super) reveal_to_all_range: f32,
    /// The slot its `LockWeaponCreate` locks it to as it is made, `PRIMARY` by default; none
    /// for an object of none.
    pub(super) locked_slot: Option<WeaponSlot>,
    /// The upgrade each of its `GrantUpgradeCreate`s grants it as it is made.
    pub(super) granted: Vec<String>,
    /// Its `RadarPriority`.
    pub(super) radar_priority: RadarPriority,
    /// Its contain module, its last when it gives several, as `Object` keeps the last, and the
    /// room it takes of a transport, its `TransportSlotCount`.
    pub(super) contain: Option<IniContain>,
    pub(super) transport_slots: i32,
    /// Its `EnergyProduction`, the power it gives above 0 and takes below, and its `EnergyBonus`,
    /// what its upgrade or its overcharge adds to what it gives, each 0 when absent.
    pub(super) energy: i32,
    pub(super) energy_bonus: i32,
    /// The mapped image a button that stands for it shows, its `ButtonImage`, none of none.
    pub(super) button_image: Option<String>,
    pub(super) experience: IniExperience,
    pub(super) powers: IniPowers,
    /// Whether it has a `BaseRegenerateUpdate`.
    pub(super) regenerates: bool,
    /// Its last `PowerPlantUpdate`'s `RodsExtendTime`, in milliseconds; none when it has none.
    pub(super) rods_ms: Option<u32>,
    /// Its `StickyBombUpdate`, which holds it to its target: a charge's or a trap's.
    pub(super) sticky: Option<IniStickyBomb>,
    /// Its last `DemoTrapUpdate`, which detonates it as an enemy comes near or at a switch.
    pub(super) demo_trap: Option<IniDemoTrap>,
    /// Its last `MinefieldBehavior`, which makes it a field of mines its touchers set off.
    pub(super) minefield: Option<IniMinefield>,
    pub(super) crush: IniCrush,
    pub(super) topple: Option<IniTopple>,
    /// Its `RailroadBehavior`, which runs it on rails.
    pub(super) railroad: Option<IniRailroad>,
    /// Its last `FloatUpdate`, which rocks its drawing.
    pub(super) float: Option<IniFloat>,
    pub(super) collapse: Option<IniCollapse>,
    /// What its die modules leave of it.
    pub(super) die_end: DieEnd,
    pub(super) poisoned: Option<IniPoisoned>,
    pub(super) steering: Option<IniSteering>,
    pub(super) flammable: Option<IniFlammable>,
    pub(super) fire_spread: Option<IniFireSpread>,
    /// Its `FireWeaponCollide`s, in the order it gives them.
    pub(super) fire_collides: Vec<IniFireCollide>,
    pub(super) damage_fx: Vec<IniDamageFx>,
    /// Its `FireWeaponUpdate`s, in the order it gives them.
    pub(super) fire_weapons: Vec<IniFireWeapon>,
    pub(super) death_weapons: Vec<IniDeathWeapon>,
    /// Its `EjectPilotDie`s, in the order it gives them.
    pub(super) eject_pilots: Vec<IniEjectPilot>,
    /// Its last `RebuildHoleExposeDie` and its last `RebuildHoleBehavior`, none when it has none.
    pub(super) hole_expose: Option<IniHoleExpose>,
    pub(super) rebuild_hole: Option<IniRebuildHole>,
    /// Its last `BattlePlanUpdate`, none when it has none.
    pub(super) battle_plan: Option<IniBattlePlan>,
    /// Its `PointDefenseLaserUpdate`s, in the order it gives them.
    pub(super) point_defenses: Vec<IniPointDefense>,
    /// Its `SpecialAbilityUpdate`s, in the order it gives them.
    pub(super) special_abilities: Vec<IniSpecialAbility>,
    /// Its power modules but its `OCLSpecialPower`s, in the order it gives them.
    pub(super) power_modules: Vec<IniPowerModule>,
    /// Its `Sabotage*CrateCollide`s, in the order it gives them, the order the original tests
    /// them in.
    pub(super) sabotages: Vec<IniSabotage>,
    /// Its `ConvertToHijackedVehicleCrateCollide` and `ConvertToCarBombCrateCollide`, in its
    /// order.
    pub(super) converts: Vec<IniConvert>,
    /// Its `AssistedTargetingUpdate`, if it has one.
    pub(super) assist: Option<IniAssist>,
    /// Its `CleanupHazardUpdate`, if it has one.
    pub(super) cleanup: Option<IniCleanup>,
}

/// A fence's line, as `classifyFence` marks it: its `FenceWidth` long, from its `FenceXOffset`
/// behind its position along its facing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniFence {
    pub(crate) width: f32,
    pub(crate) x_offset: f32,
}

impl IniFence {
    /// How far its line's middle lies ahead of its position along its facing, in the game's
    /// `f32`.
    pub(crate) fn ahead(self) -> f32 {
        self.width / 2.0 - self.x_offset
    }
}

/// How an object falls once felled, as a crusher topples it: its `ToppleUpdate` and the slow
/// death of `TOPPLED` that keeps it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IniFelled<'a> {
    pub(crate) topple: &'a IniTopple,
    pub(crate) death: &'a IniDeath,
}

/// An object's `RadarPriority` (`RadarPriorityNames`): none set, `INVALID`; one the radar draws
/// for no one; one it draws for its controller alone; or one it draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum RadarPriority {
    #[default]
    Unset,
    NotOnRadar,
    LocalUnitOnly,
    Shown,
}

/// Who draws an object a map places, as a multiplayer game spawns it (09-zero-hour.md, The
/// multiplayer rule for client objects): a unit of the sim placed before every other, as the game
/// spawns bridge-like objects in a pass of their own; the client's tree buffer; its prop buffer; or
/// the sim, as a unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlacedAs {
    Bridge,
    Tree,
    Prop,
    Unit,
}

impl IniObject {
    /// The object `name` of the id `id`, of `file`, as an `Object` line opens it: each field the
    /// game's default, none named yet.
    pub(super) fn new(id: ObjectId, name: String, file: IniFile) -> Self {
        Self {
            id,
            name,
            file,
            draws: Vec::new(),
            bone_update: false,
            sway_update: false,
            kinds: ObjectKinds::default(),
            fence_width: 0.0,
            fence_x_offset: 0.0,
            scale: ModelScale::ONE,
            is_bridge: false,
            geometry: Geometry::DEFAULT,
            locomotor_sets: BTreeMap::new(),
            build: IniBuild::default(),
            supply: IniSupply::default(),
            fight: FightData::default(),
            upgrades: Vec::new(),
            deaths: Vec::new(),
            mass: 1.0,
            lateral_friction: None,
            aerodynamic_friction: None,
            height_die: None,
            homes: false,
            lifetime_ms: None,
            deletion_ms: None,
            crate_collides: Vec::new(),
            crate_dies: Vec::new(),
            propaganda: None,
            horde: None,
            beacon_pulse: None,
            slaved: None,
            wanders: false,
            radius_decal: false,
            upgrade_dies: Vec::new(),
            completes: Vec::new(),
            create_dies: Vec::new(),
            instant_deaths: Vec::new(),
            overcharge: None,
            launcher_door: None,
            neutron_blast: None,
            uplink_cannon: None,
            gunship: None,
            deployments: Vec::new(),
            beam_of: None,
            repair_dock: None,
            stealth: None,
            detector: None,
            shroud_change: None,
            weapon_bonus: None,
            grant_stealth: None,
            leaflet_drop: None,
            emp: None,
            repair: None,
            voices: IniVoices::default(),
            sounds: IniUnitSounds::default(),
            vision_range: 0.0,
            shroud_clearing_range: -1.0,
            reveal_to_all_range: -1.0,
            granted: Vec::new(),
            locked_slot: None,
            radar_priority: RadarPriority::Unset,
            contain: None,
            transport_slots: 0,
            energy: 0,
            energy_bonus: 0,
            button_image: None,
            experience: IniExperience::default(),
            powers: IniPowers::default(),
            regenerates: false,
            rods_ms: None,
            sticky: None,
            demo_trap: None,
            minefield: None,
            crush: IniCrush::default(),
            topple: None,
            railroad: None,
            float: None,
            collapse: None,
            die_end: DieEnd::default(),
            poisoned: None,
            steering: None,
            flammable: None,
            fire_spread: None,
            fire_collides: Vec::new(),
            damage_fx: Vec::new(),
            fire_weapons: Vec::new(),
            death_weapons: Vec::new(),
            eject_pilots: Vec::new(),
            hole_expose: None,
            rebuild_hole: None,
            battle_plan: None,
            point_defenses: Vec::new(),
            special_abilities: Vec::new(),
            power_modules: Vec::new(),
            sabotages: Vec::new(),
            converts: Vec::new(),
            assist: None,
            cleanup: None,
        }
    }
    pub(crate) fn draws(&self) -> &[DrawModule] {
        &self.draws
    }

    /// Its first `W3DProjectileStreamDraw`, if it has one.
    pub(crate) fn stream_draw(&self) -> Option<&IniStreamDraw> {
        self.draws.iter().find_map(|draw| draw.stream.as_ref())
    }

    /// Its first `W3DLaserDraw`, if it has one.
    pub(crate) fn laser_draw(&self) -> Option<&IniLaserDraw> {
        self.draws.iter().find_map(|draw| draw.laser.as_ref())
    }

    pub(crate) const fn file(&self) -> IniFile {
        self.file
    }

    /// Whether `other` differs from it in its body and its look alone: its geometry, its draw
    /// modules and its scale (09-zero-hour.md, A variation varies the body and the look alone).
    pub(crate) fn varies_alone(&self, other: &Self) -> bool {
        self.kinds == other.kinds
            && self.fence_width == other.fence_width
            && self.fence_x_offset == other.fence_x_offset
            && self.is_bridge == other.is_bridge
            && self.locomotor_sets == other.locomotor_sets
            && self.build == other.build
            && self.supply == other.supply
            && self.fight == other.fight
    }

    /// Who draws an object of it a map or a landmark bridge places: a bridge-like object, a
    /// landmark bridge or a wall a unit walks on, the sim before every other; an optimized tree
    /// the tree buffer; a prop, fluff, an object a build clears whose fence is 0 wide, the prop
    /// buffer, as a multiplayer game forces fluff onto it, or a bridge's tower, which no damage
    /// reaches (09-zero-hour.md, A landmark bridge holds a deck and stands on its towers); any
    /// other the sim.
    pub(crate) const fn placed_as(&self) -> PlacedAs {
        let kinds = self.kinds;
        if self.is_bridge || kinds.holds(ObjectKind::WalkOnTopOfWall) {
            PlacedAs::Bridge
        } else if kinds.holds(ObjectKind::OptimizedTree) {
            PlacedAs::Tree
        } else if kinds.holds(ObjectKind::Prop)
            || kinds.holds(ObjectKind::BridgeTower)
            || (kinds.holds(ObjectKind::ClearedByBuild) && self.fence_width == 0.0)
        {
            PlacedAs::Prop
        } else {
            PlacedAs::Unit
        }
    }

    /// Whether it is a landmark bridge, `IsBridge`, whose box is a deck.
    pub(crate) const fn is_bridge(&self) -> bool {
        self.is_bridge
    }

    /// The geometry of its `Geometry` fields.
    pub(crate) const fn geometry(&self) -> Geometry {
        self.geometry
    }

    /// The names of the locomotors of its `set`, none for a set its lines leave empty.
    pub(crate) fn locomotor_set(&self, set: IniLocomotorSet) -> &[String] {
        self.locomotor_sets.get(&set).map_or(&[], Vec::as_slice)
    }

    /// The names of the locomotors it moves by, its `SET_NORMAL`'s.
    pub(crate) fn locomotors(&self) -> &[String] {
        self.locomotor_set(IniLocomotorSet::Normal)
    }

    /// What it gives production: its cost, time, command set, prerequisites and modules.
    pub(crate) const fn build(&self) -> &IniBuild {
        &self.build
    }

    /// What it gives supply: its dock, its center, its gatherer and its spawns.
    pub(crate) const fn supply(&self) -> &IniSupply {
        &self.supply
    }

    /// What it gives combat: its body, its weapon sets, its armor sets, its shell and its turret.
    pub(crate) const fn fight(&self) -> &FightData {
        &self.fight
    }

    /// Its `StickyBombUpdate`, which holds it to its target: a charge's or a trap's.
    pub(crate) const fn sticky(&self) -> Option<&IniStickyBomb> {
        self.sticky.as_ref()
    }

    /// Its last `DemoTrapUpdate`, none when it has none.
    pub(crate) const fn demo_trap(&self) -> Option<&IniDemoTrap> {
        self.demo_trap.as_ref()
    }

    /// Its last `MinefieldBehavior`, none when it has none.
    pub(crate) const fn minefield(&self) -> Option<&IniMinefield> {
        self.minefield.as_ref()
    }

    /// Its body of life, its fight's, but an immortal body of an `UNATTACKABLE` object, which
    /// the original's code calls no game object, its life there for its lifetime and its vision
    /// alone (09-zero-hour.md, Life is the original's).
    pub(crate) fn living_body(&self) -> Option<&IniBody> {
        let body = self.fight.living_body()?;
        let marker = body.kind == BodyKind::Immortal && self.kinds.holds(ObjectKind::Unattackable);
        (!marker).then_some(body)
    }

    /// The voices it answers with.
    pub(crate) const fn voices(&self) -> &IniVoices {
        &self.voices
    }

    /// The sounds it plays by what it does.
    pub(crate) const fn sounds(&self) -> &IniUnitSounds {
        &self.sounds
    }

    /// The slow death a normal death of it most likely takes, as `SlowDeathBehavior::onDie` draws
    /// one by weight among those that apply: of the most weight, the first of a tie; none when
    /// none applies, as it is then destroyed at once.
    pub(crate) fn slow_death(&self) -> Option<&IniDeath> {
        let applies = self
            .deaths
            .iter()
            .filter(|death| death.effect.is_none() && death.fall.is_none() && death.applies());
        applies.rev().max_by_key(|death| death.weight)
    }

    /// The names of the weapons it fires as it dies: each `FireWeaponWhenDeadBehavior`'s, then
    /// each of its slow deaths' phases'.
    pub(crate) fn fired_at_death(&self) -> impl Iterator<Item = &str> {
        let modules = self.death_weapons.iter();
        let modules = modules.filter_map(|module| module.weapon.as_deref());
        let phases = self.slow_deaths().flat_map(|death| &death.phases);
        modules.chain(phases.flat_map(|phase| phase.weapons.iter().map(String::as_str)))
    }

    /// Its slow deaths, an aircraft's falls among them, in the order it gives them.
    pub(crate) fn slow_deaths(&self) -> impl Iterator<Item = &IniDeath> + Clone {
        self.deaths.iter().filter(|death| death.effect.is_none())
    }

    /// Its `PoisonedBehavior`, of an object a poison hurts over time.
    pub(crate) const fn poisoned(&self) -> Option<IniPoisoned> {
        self.poisoned
    }

    /// Its last `AnimationSteeringUpdate`, of an object whose look steers.
    pub(crate) const fn steering(&self) -> Option<IniSteering> {
        self.steering
    }

    /// Its `FlammableUpdate`, of an object flame sets aflame.
    pub(crate) const fn flammable(&self) -> Option<IniFlammable> {
        self.flammable
    }

    /// Its `FireSpreadUpdate`, of an object whose burning spreads.
    pub(crate) const fn fire_spread(&self) -> Option<IniFireSpread> {
        self.fire_spread
    }

    /// Its `FireWeaponCollide`s, in the order it gives them.
    pub(crate) fn fire_collides(&self) -> &[IniFireCollide] {
        &self.fire_collides
    }

    /// Its `TransitionDamageFX` and `BoneFXUpdate` modules, in its order.
    pub(crate) fn damage_fx(&self) -> &[IniDamageFx] {
        &self.damage_fx
    }

    /// How it runs on rails, of a train's engine or car; none of another object.
    pub(crate) const fn railroad(&self) -> Option<&IniRailroad> {
        self.railroad.as_ref()
    }

    /// How it falls once felled, of an object of a `ToppleUpdate`, whatever its life, with the
    /// slow death its death by toppling most likely takes, as `slow_death` chooses one of a normal
    /// death; none of no slow death of `TOPPLED` (09-zero-hour.md, `ToppleUpdate` fells for a
    /// crusher above 1).
    pub(crate) fn felled(&self) -> Option<IniFelled<'_>> {
        let topple = self.topple.as_ref()?;
        let applies = self.deaths.iter().filter(|death| {
            death.effect.is_none() && death.fall.is_none() && death.applies_toppled()
        });
        let death = applies.rev().max_by_key(|death| death.weight)?;
        Some(IniFelled { topple, death })
    }

    /// What its die modules leave of it.
    pub(crate) const fn die_end(&self) -> DieEnd {
        self.die_end
    }

    /// Its `StructureCollapseUpdate`, none of none.
    pub(crate) const fn collapse(&self) -> Option<&IniCollapse> {
        self.collapse.as_ref()
    }

    /// Its die modules whose look plays as its death starts, in the order of their kinds,
    /// `FXListDie`s, `InstantDeathBehavior`s and `CreateObjectDie`s, each in its order, or why
    /// its look leaves one; an `FXListDie` of no list and a `CreateObjectDie` of none play
    /// nothing, and are left out.
    pub(crate) fn dies(&self) -> impl Iterator<Item = Result<IniDie<'_>, DieLeft>> {
        let effects = self.deaths.iter().filter(|death| {
            death
                .effect
                .as_deref()
                .is_some_and(|effect| !effect.is_empty() && !effect.eq_ignore_ascii_case("none"))
        });
        let instants = self.instant_deaths.iter().enumerate().map(|(at, death)| {
            let earlier = self.instant_deaths[..at].iter();
            let taken = earlier.filter(|earlier| self.takes_die(&earlier.mux).is_ok());
            if taken
                .into_iter()
                .any(|earlier| earlier.mux.deaths.overlaps(death.mux.deaths))
            {
                return Err(DieLeft::Overlap);
            }
            Ok(IniDie::Instant(death))
        });
        let creates = self.create_dies.iter().filter(|die| die.list.is_some());
        let dies = effects.map(|death| Ok(IniDie::Effect(death)));
        let dies = dies
            .chain(instants)
            .chain(creates.map(|die| Ok(IniDie::Create(die))));
        dies.map(|die| {
            let die = die?;
            self.takes_die(die.mux())?;
            Ok(die)
        })
    }

    /// Whether its look takes a die module of the test `mux`: one of every level, each of whose
    /// required statuses a tag says.
    fn takes_die(&self, mux: &IniDieMux) -> Result<(), DieLeft> {
        if !mux.every_level() {
            return Err(DieLeft::Level);
        }
        if !self.says_each(&mux.status.required) {
            return Err(DieLeft::Status);
        }
        Ok(())
    }

    /// The ways of its type's death, in its order: each slow death it takes a way of, or, of a
    /// building of none that collapses, its collapse.
    pub(crate) fn death_ways(&self) -> impl Iterator<Item = IniWay<'_>> {
        let slow = self
            .slow_deaths()
            .filter(|death| self.takes_way(death).is_ok());
        let collapse =
            (self.collapse.is_some() && slow.clone().next().is_none()).then_some(IniWay::Collapse);
        slow.map(IniWay::Slow).chain(collapse)
    }

    /// Whether its slow death `death` is a way of its type's death, or why it is not: one of
    /// every level, as no retail slow death tests a level, each of whose required statuses a tag
    /// says, as one no tag says is never held.
    pub(crate) fn takes_way(&self, death: &IniDeath) -> Result<(), DieLeft> {
        self.takes_die(&death.mux)
    }

    /// Whether a tag says `status` of it: a site's, a flame's, and a rider's its rider change
    /// gives a weapon set condition for.
    pub(crate) fn says(&self, status: ObjectStatus) -> bool {
        match status {
            ObjectStatus::UnderConstruction | ObjectStatus::Aflame => true,
            ObjectStatus::Rider(_) => self.rider_condition(status).is_some(),
            ObjectStatus::Unread => false,
        }
    }

    /// Whether a tag says each of `statuses` of it.
    fn says_each(&self, statuses: &[ObjectStatus]) -> bool {
        statuses.iter().all(|&status| self.says(status))
    }

    /// The weapon set condition its rider change gives its container as a rider of the status
    /// `status` rides, none of none.
    pub(crate) fn rider_condition(&self, status: ObjectStatus) -> Option<SetCondition> {
        let changes = (self.contain.as_ref())
            .filter(|contain| contain.class == ContainClass::RiderChange)
            .map_or(&[][..], |contain| &contain.changes);
        changes
            .iter()
            .find(|change| change.status == Some(status))?
            .weapon
    }

    /// Its upgrade modules, in the order it gives them.
    /// Whether a `GrantUpgradeCreate` of its own grants each trigger of `module`, one of its own,
    /// as the USA's command center and the GLA's radar van grant their radars'
    /// (02-engine-core.md, A minimap by a radar tag).
    pub(crate) fn grants_itself(&self, module: &IniUpgradeModule) -> bool {
        !module.triggers.is_empty()
            && module
                .triggers
                .iter()
                .all(|trigger| self.granted.contains(trigger))
    }

    /// Its priority on the radar: its `RadarPriority`, or of none set, a structure's for one a
    /// garrison holds or that is captured, as `Object::getRadarPriority` decides, else none the
    /// radar draws.
    pub(crate) const fn radar_priority(&self) -> RadarPriority {
        match self.radar_priority {
            RadarPriority::Unset
                if self.garrisons() || self.kinds.holds(ObjectKind::Capturable) =>
            {
                RadarPriority::Shown
            }
            priority => priority,
        }
    }

    pub(crate) fn upgrades(&self) -> &[IniUpgradeModule] {
        &self.upgrades
    }

    /// Its contain module, if it has one.
    pub(crate) const fn contain(&self) -> Option<&IniContain> {
        self.contain.as_ref()
    }

    /// Whether a `GarrisonContain` holds its garrison.
    pub(crate) const fn garrisons(&self) -> bool {
        matches!(
            &self.contain,
            Some(IniContain {
                class: ContainClass::Garrison,
                ..
            })
        )
    }

    /// Whether a missile's garrison kill clears its garrison: a `GarrisonContain` not
    /// `ImmuneToClearBuildingAttacks`, as `isGarrisonable` and `isImmuneToClearBuildingAttacks`
    /// test it.
    pub(crate) const fn clearable(&self) -> bool {
        matches!(
            &self.contain,
            Some(IniContain {
                class: ContainClass::Garrison,
                clear_immune: false,
                ..
            })
        )
    }

    /// Whether it is a tunnel of its player's network, a structure of a `TunnelContain`, as
    /// `TunnelTracker` counts one.
    pub(crate) const fn is_tunnel(&self) -> bool {
        let contains = matches!(
            &self.contain,
            Some(IniContain {
                class: ContainClass::Tunnel,
                ..
            })
        );
        contains && self.kinds().holds(ObjectKind::Structure)
    }

    /// The power it gives above 0 and takes below, its `EnergyProduction`
    /// (`Energy::objectEnteringInfluence`).
    pub(crate) const fn energy(&self) -> i32 {
        self.energy
    }

    /// What its `PowerPlantUpgrade` adds to the power it gives, its `EnergyBonus`
    /// (`Energy::addPowerBonus`).
    pub(crate) const fn energy_bonus(&self) -> i32 {
        self.energy_bonus
    }

    /// The room it takes of a transport, its `TransportSlotCount`: 0 for one no transport takes.
    pub(crate) const fn transport_slots(&self) -> i32 {
        self.transport_slots
    }

    /// The mapped image a button that stands for it shows, its `ButtonImage`, as a transport's
    /// exit shows its rider (`ControlBar::populateButtonProc`).
    pub(crate) fn button_image(&self) -> Option<&str> {
        self.button_image.as_deref()
    }

    /// Its kinds of `KindOf` that the import reads.
    pub(crate) const fn kinds(&self) -> ObjectKinds {
        self.kinds
    }

    /// Whether it counts for a multiplayer victory: a structure of the kind
    /// `MP_COUNT_FOR_VICTORY`, as `Team::hasAnyBuildings` counts it.
    pub(crate) const fn counts_for_victory(&self) -> bool {
        self.kinds.holds(ObjectKind::Structure) && self.kinds.holds(ObjectKind::MpCountForVictory)
    }

    /// Its fence, as the pathfinder's `classifyFence` marks it: of a `FenceWidth` above 0 and no
    /// `DEFENSIVE_WALL`, whose footprint is its geometry's (09-zero-hour.md, A fence is a line).
    pub(crate) fn fence(&self) -> Option<IniFence> {
        (self.fence_width > 0.0 && !self.kinds.holds(ObjectKind::DefensiveWall)).then_some(
            IniFence {
                width: self.fence_width,
                x_offset: self.fence_x_offset,
            },
        )
    }

    /// Whether it is a structure, of `KindOf`.
    pub(crate) const fn is_structure(&self) -> bool {
        self.kinds.holds(ObjectKind::Structure)
    }

    /// Whether it collides with what it meets, of no `NO_COLLIDE`, as
    /// `PartitionData::collidesWith` tests it.
    pub(crate) const fn collides(&self) -> bool {
        !self.kinds.holds(ObjectKind::NoCollide)
    }

    /// Its last `FloatUpdate`, none when it has none.
    pub(crate) const fn float(&self) -> Option<IniFloat> {
        self.float
    }

    /// The frame its drawing sways in the breeze in, none of one that does not sway: the world's
    /// of an `OPTIMIZED_TREE`, as the tree buffer sways every tree it draws by offsets in the
    /// world, else its own of a `SwayClientUpdate`, which turns its instance matrix.
    pub(crate) fn sway(&self) -> Option<SwayFrame> {
        if self.placed_as() == PlacedAs::Tree {
            Some(SwayFrame::World)
        } else {
            self.sway_update.then_some(SwayFrame::Own)
        }
    }

    /// Whether it wanders, of a `WanderAIUpdate`.
    pub(crate) const fn wanders(&self) -> bool {
        self.wanders
    }

    /// The decal its power's attack shows about its point while it attacks, of a
    /// `RadiusDecalUpdate` and a power whose list of `lists` orders it the attack, as
    /// `AttackNugget::create` hands its `RadiusDecalUpdate` the decal (02-engine-core.md, A radius
    /// is a decal on the ground); none of no texture or of no radius past 0, which
    /// `createRadiusDecal` draws none of.
    pub(crate) fn attack_decal<'l>(&self, lists: &'l CreationListIni) -> Option<&'l IniAttack> {
        if !self.radius_decal {
            return None;
        }
        let attack = self
            .powers
            .ocl
            .iter()
            .find_map(|power| power.attack(lists))?;
        (!attack.decal.texture.is_empty() && attack.decal_radius > 0.0).then_some(attack)
    }

    /// Whether it is a dozer, of `KindOf`.
    pub(crate) const fn is_dozer(&self) -> bool {
        self.kinds.holds(ObjectKind::Dozer)
    }

    /// Whether it is a vehicle, of `KindOf`.
    pub(crate) const fn is_vehicle(&self) -> bool {
        self.kinds.holds(ObjectKind::Vehicle)
    }

    /// Whether it may answer an ally's call to retaliate: neither `IMMOBILE`, a `DRONE` nor
    /// `CANNOT_RETALIATE`, as `AIUpdateInterface::shouldRetaliate` refuses them.
    pub(crate) const fn may_retaliate(&self) -> bool {
        !(self.kinds.holds(ObjectKind::Immobile)
            || self.kinds.holds(ObjectKind::Drone)
            || self.kinds.holds(ObjectKind::CannotRetaliate))
    }

    /// Whether its weapons need a clear line to their targets: `ATTACK_NEEDS_LINE_OF_SIGHT`, and
    /// not `IMMOBILE`, which `Pathfinder::isAttackViewBlockedByObstacle` tests no terrain for.
    pub(crate) const fn needs_clear_line(&self) -> bool {
        self.kinds.holds(ObjectKind::AttackNeedsLineOfSight)
            && !self.kinds.holds(ObjectKind::Immobile)
    }

    /// Whether it is a hulk, of `KindOf`: a wreck of a death, which no rule reads.
    pub(crate) const fn is_hulk(&self) -> bool {
        self.kinds.holds(ObjectKind::Hulk)
    }

    /// Its mass, its `PhysicsBehavior`'s, which a force pushes it by.
    pub(crate) const fn mass(&self) -> f32 {
        self.mass
    }

    /// The share of its lateral velocity it loses a frame, its `PhysicsBehavior`'s
    /// `LateralFriction` a second times the `f32` of a frame's seconds, as `parseFrictionPerSec`
    /// reads it, or `DEFAULT_LATERAL_FRICTION`, 0.15, with none.
    pub(crate) fn lateral_friction(&self) -> f32 {
        self.lateral_friction
            .map_or(0.15, |per_second| per_second * game_frames::SECONDS)
    }

    /// Its crush levels and its squish.
    pub(crate) const fn crush(&self) -> IniCrush {
        self.crush
    }

    /// Its `VisionRange`, 0 when absent.
    pub(crate) const fn vision_range(&self) -> f32 {
        self.vision_range
    }

    /// How far it clears the shroud for its player: its `ShroudClearingRange`, or its
    /// `VisionRange` when it gives none, as `Object`'s constructor takes it.
    pub(crate) fn sight_range(&self) -> f32 {
        if self.shroud_clearing_range == -1.0 {
            self.vision_range
        } else {
            self.shroud_clearing_range
        }
    }

    /// Whether it clears the shroud for its player, of a sight range above 0, as `Object::look`
    /// skips one of none.
    pub(crate) fn sees(&self) -> bool {
        self.sight_range() > 0.0
    }

    /// How far it clears the shroud for its enemies and the neutrals besides: its
    /// `ShroudRevealToAllRange`, -1 when absent.
    pub(crate) const fn reveal_to_all_range(&self) -> f32 {
        self.reveal_to_all_range
    }

    /// Its special powers.
    pub(crate) const fn powers(&self) -> &IniPowers {
        &self.powers
    }

    /// How long its rods take to extend as its `PowerPlantUpgrade` comes, in milliseconds, its
    /// `PowerPlantUpdate`'s `RodsExtendTime`; none for an object of no `PowerPlantUpdate`, whose
    /// rods do not extend (`PowerPlantUpgrade::upgradeImplementation`).
    pub(crate) const fn rods_ms(&self) -> Option<u32> {
        self.rods_ms
    }

    /// Whether it regenerates as a base's building does, by a `BaseRegenerateUpdate`.
    pub(crate) const fn regenerates(&self) -> bool {
        self.regenerates
    }

    /// Its `AutoHealBehavior`s, in their order.
    pub(crate) fn auto_heals(&self) -> impl Iterator<Item = (&IniUpgradeModule, &IniAutoHeal)> {
        self.upgrades
            .iter()
            .filter_map(|module| match &module.effect {
                UpgradeEffect::AutoHeal(heal) => Some((module, heal)),
                _ => None,
            })
    }

    /// Its `GenerateMinefieldBehavior`s, in their order.
    pub(crate) fn minefield_makers(
        &self,
    ) -> impl Iterator<Item = (&IniUpgradeModule, &IniMinefieldMaker)> {
        self.upgrades
            .iter()
            .filter_map(|module| match &module.effect {
                UpgradeEffect::Minefield(field) => Some((module, field)),
                _ => None,
            })
    }

    /// Its veterancy: what its death gives, what each level needs, whether it gains any, and the
    /// levels it is made at.
    pub(crate) const fn experience(&self) -> &IniExperience {
        &self.experience
    }

    /// The slot its `LockWeaponCreate` locks it to as it is made; none for an object of none.
    pub(crate) const fn locked_slot(&self) -> Option<WeaponSlot> {
        self.locked_slot
    }

    /// Its last `StealthUpdate`, none when it has none.
    pub(crate) const fn stealth(&self) -> Option<&IniStealth> {
        self.stealth.as_ref()
    }

    /// Its last `StealthDetectorUpdate`, none when it has none.
    pub(crate) const fn detector(&self) -> Option<&IniDetector> {
        self.detector.as_ref()
    }

    /// Its `PropagandaTowerBehavior`, none when it has none.
    pub(crate) const fn propaganda(&self) -> Option<&IniPropaganda> {
        self.propaganda.as_ref()
    }

    /// Its last `HordeUpdate`, none when it has none.
    pub(crate) const fn horde(&self) -> Option<&IniHorde> {
        self.horde.as_ref()
    }

    /// Its last `BeaconClientUpdate`, its radar's pulse, none when it has none.
    pub(crate) const fn beacon_pulse(&self) -> Option<IniBeaconPulse> {
        self.beacon_pulse
    }

    /// Its last `SlavedUpdate`, none when it has none.
    pub(crate) const fn slaved(&self) -> Option<&IniSlaved> {
        self.slaved.as_ref()
    }

    /// Its `UpgradeDie`s, in the order it gives them.
    pub(crate) fn upgrade_dies(&self) -> &[IniUpgradeDie] {
        &self.upgrade_dies
    }

    /// The special power each of its `SpecialPowerCompletionDie`s completes as it dies.
    pub(crate) fn completes(&self) -> &[String] {
        &self.completes
    }

    /// Its `CreateObjectDie`s, in the order it gives them.
    pub(crate) fn create_dies(&self) -> &[IniCreateDie] {
        &self.create_dies
    }

    /// Its `OverchargeBehavior`, none when it has none.
    pub(crate) const fn overcharge(&self) -> Option<&IniOvercharge> {
        self.overcharge.as_ref()
    }

    /// Its `MissileLauncherBuildingUpdate`, none for an object of none.
    pub(crate) const fn launcher_door(&self) -> Option<&IniLauncherDoor> {
        self.launcher_door.as_ref()
    }

    /// Its last `NeutronBlastBehavior`, none for an object of none.
    pub(crate) const fn neutron_blast(&self) -> Option<IniNeutronBlast> {
        self.neutron_blast
    }

    /// Its `ParticleUplinkCannonUpdate`, none for an object of none.
    pub(crate) const fn uplink_cannon(&self) -> Option<&IniUplinkCannon> {
        self.uplink_cannon.as_ref()
    }

    /// Its last `SpectreGunshipUpdate`, none for an object of none.
    pub(crate) const fn gunship(&self) -> Option<&IniGunship> {
        self.gunship.as_ref()
    }

    /// Its `SpectreGunshipDeploymentUpdate`s, in their order.
    pub(crate) fn deployments(&self) -> &[IniGunshipDeployment] {
        &self.deployments
    }

    /// Its `RepairDockUpdate`, none when it has none.
    pub(crate) const fn repair_dock(&self) -> Option<&IniRepairDock> {
        self.repair_dock.as_ref()
    }

    /// Its `DozerAIUpdate`'s or `WorkerAIUpdate`'s repair, none when it has neither.
    pub(crate) const fn repair(&self) -> Option<&IniRepair> {
        self.repair.as_ref()
    }

    /// Whether it constructs, of a `DozerAIUpdate` or a `WorkerAIUpdate`, as only a
    /// `DozerAIInterface` takes `construct`.
    pub(crate) const fn constructs(&self) -> bool {
        self.repair.is_some()
    }

    /// The least and the most of its lifetime in milliseconds, its `LifetimeUpdate`'s; none for
    /// an object of none.
    pub(crate) const fn lifetime_ms(&self) -> Option<[f32; 2]> {
        self.lifetime_ms
    }

    /// The least and the most of the time it stands before it is destroyed with no death, in
    /// milliseconds, its `DeletionUpdate`'s; none for an object of none.
    pub(crate) const fn deletion_ms(&self) -> Option<[f32; 2]> {
        self.deletion_ms
    }

    /// The share of its velocity a second the air takes from it, its `PhysicsBehavior`'s
    /// `AerodynamicFriction`, or 0, `DEFAULT_AERO_FRICTION`, with none.
    pub(crate) fn aerodynamic_friction(&self) -> f32 {
        self.aerodynamic_friction.unwrap_or(0.0)
    }

    /// Its last `HeightDieUpdate`, none when it has none.
    pub(crate) const fn height_die(&self) -> Option<IniHeightDie> {
        self.height_die
    }

    /// Whether it holds a `SmartBombTargetHomingUpdate`, which steers it toward its target as it
    /// falls.
    pub(crate) const fn homes(&self) -> bool {
        self.homes
    }

    /// Its last `WeaponBonusUpdate`, none when it has none.
    pub(crate) const fn weapon_bonus(&self) -> Option<&IniWeaponBonus> {
        self.weapon_bonus.as_ref()
    }

    /// Its last `GrantStealthBehavior`, none when it has none.
    pub(crate) const fn grant_stealth(&self) -> Option<&IniGrantStealth> {
        self.grant_stealth.as_ref()
    }

    /// Its last `LeafletDropBehavior`, none when it has none.
    pub(crate) const fn leaflet_drop(&self) -> Option<IniLeafletDrop> {
        self.leaflet_drop
    }

    /// Its last `EMPUpdate`, none when it has none.
    pub(crate) const fn emp(&self) -> Option<IniEmp> {
        self.emp
    }

    /// Its last `DynamicShroudClearingRangeUpdate`, none when it has none.
    pub(crate) const fn shroud_change(&self) -> Option<&IniShroudChange> {
        self.shroud_change.as_ref()
    }

    /// Its crate collide modules, in the order it gives them.
    pub(crate) fn crate_collides(&self) -> &[IniCrateCollide] {
        &self.crate_collides
    }

    /// Its `FireWeaponUpdate`s, in the order it gives them.
    pub(crate) fn fire_weapons(&self) -> &[IniFireWeapon] {
        &self.fire_weapons
    }

    /// Its `FireWeaponWhenDeadBehavior`s, in the order it gives them.
    pub(crate) fn death_weapons(&self) -> &[IniDeathWeapon] {
        &self.death_weapons
    }

    /// Its `EjectPilotDie`s, in the order it gives them.
    pub(crate) fn eject_pilots(&self) -> &[IniEjectPilot] {
        &self.eject_pilots
    }

    /// Its last `RebuildHoleExposeDie`, none when it has none.
    pub(crate) const fn hole_expose(&self) -> Option<&IniHoleExpose> {
        self.hole_expose.as_ref()
    }

    /// Its last `RebuildHoleBehavior`, none when it has none.
    pub(crate) const fn rebuild_hole(&self) -> Option<&IniRebuildHole> {
        self.rebuild_hole.as_ref()
    }

    /// The hole `building` leaves, of the name `name`, made of it, a `HoleName`'s object: its
    /// look, its kinds and its modules, the building's geometry, as `setGeometryInfo` takes it,
    /// and its body's most and first life `life`, as `setMaxHealth` sets both and clamps the
    /// hole's life to the most (09-zero-hour.md, A hole is its building's death).
    pub(super) fn hole_for(&self, building: &Self, name: String, life: f32) -> Self {
        let mut fight = self.fight.clone();
        if let Some(body) = fight.body.as_mut() {
            body.max = life;
            body.initial = life;
        }
        Self {
            name,
            geometry: building.geometry,
            fight,
            ..self.clone()
        }
    }

    /// Its last `BattlePlanUpdate`, none when it has none.
    pub(crate) const fn battle_plan(&self) -> Option<&IniBattlePlan> {
        self.battle_plan.as_ref()
    }

    /// Its `PointDefenseLaserUpdate`s, in the order it gives them.
    pub(crate) fn point_defenses(&self) -> &[IniPointDefense] {
        &self.point_defenses
    }

    /// Its power modules but its `OCLSpecialPower`s, in the order it gives them.
    pub(crate) fn power_modules(&self) -> &[IniPowerModule] {
        &self.power_modules
    }

    /// Its first `SpecialAbilityUpdate` of the power `power`, of its case; none for no such
    /// module.
    pub(crate) fn special_ability(&self, power: &str) -> Option<&IniSpecialAbility> {
        let mut abilities = self.special_abilities.iter();
        abilities.find(|ability| ability.power.as_deref() == Some(power))
    }

    /// Whether a power module of its of the power `power`, of its case, starts paused, which an
    /// unpause then starts (`SpecialPowerModule::pauseCountdown`).
    pub(crate) fn starts_paused(&self, power: &str) -> bool {
        let ocl = (self.powers.ocl.iter()).map(|module| (module.power.as_deref(), module.paused));
        let others =
            (self.power_modules.iter()).map(|module| (module.power.as_deref(), module.paused));
        ocl.chain(others)
            .any(|(held, paused)| paused && held == Some(power))
    }

    /// Its `Sabotage*CrateCollide`s, in the order it gives them.
    pub(crate) fn sabotages(&self) -> &[IniSabotage] {
        &self.sabotages
    }

    /// Its last convert of `kind`, if it has one, as a module read again replaces the one before.
    pub(crate) fn convert(&self, kind: ConvertKind) -> Option<IniConvert> {
        self.converts
            .iter()
            .rev()
            .find(|convert| convert.kind == kind)
            .copied()
    }

    /// Whether a set of its weapons is of `CARBOMB`, which a Terrorist's car bomb gives it
    /// (`ConvertToCarBombCrateCollide::isValidToExecute`).
    pub(crate) fn car_bombable(&self) -> bool {
        let sets = self.fight().weapon_sets.iter();
        sets.map(|set| set.conditions)
            .any(|conditions| conditions.holds(SetCondition::CarBomb))
    }

    /// Whether a set of its weapons is of `MINE_CLEARING_DETAIL`, the set a dozer and a worker
    /// clear mines with, which they hold whenever they are idle or ordered to clear
    /// (`DozerAIUpdate`, `AIGroup::setMineClearingDetail`).
    pub(crate) fn clears_mines(&self) -> bool {
        let sets = self.fight().weapon_sets.iter();
        sets.map(|set| set.conditions)
            .any(|conditions| conditions.holds(SetCondition::MineClearingDetail))
    }

    /// Its `AssistedTargetingUpdate`, if it has one.
    pub(crate) const fn assist(&self) -> Option<IniAssist> {
        self.assist
    }

    /// Its `CleanupHazardUpdate`, if it has one.
    pub(crate) const fn cleanup(&self) -> Option<IniCleanup> {
        self.cleanup
    }

    /// Its `CreateCrateDie`s, in the order it gives them.
    pub(crate) fn crate_dies(&self) -> &[IniCrateDie] {
        &self.crate_dies
    }

    /// Whether it is a wall, which a projectile of `WALLS` detonates on: a fence, of a
    /// `FenceWidth` above 0 (`shouldProjectileCollideWith`).
    pub(crate) const fn is_wall(&self) -> bool {
        self.fence_width > 0.0
    }

    /// The asset scale every drawable of it takes: its `Scale`.
    pub(crate) const fn scale(&self) -> ModelScale {
        self.scale
    }

    /// Whether the systems of the states of its draw at `at` follow their bones each frame: of a
    /// draw of `ParticlesAttachedToAnimatedBones`, or of its first model draw under an
    /// `AnimatedParticleSysBoneClientUpdate`, which moves the first draw module's alone
    /// (`AnimatedParticleSysBoneClientUpdate::clientUpdate`).
    pub(crate) fn follows_bones(&self, at: usize) -> bool {
        let draw = &self.draws[at];
        let first = self
            .draws
            .iter()
            .position(|draw| draw.kind == DrawKind::Family);
        draw.animated_bones || (self.bone_update && first == Some(at))
    }
}
