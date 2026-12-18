use campfire_client_files::SwayFrame;
use campfire_math::Num;

use super::*;
use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::creation_list_ini::CreationListIni;
use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::object_ini::die_end::DieEnd;
use crate::zero_hour::format::ini::object_ini::draw_module::{
    BoneSystem, DrawKind, DrawModule, HideShow, StateLook, WeaponBones,
};
use crate::zero_hour::format::ini::object_ini::fight_data::{
    IniGarrisonKill, IniJet, IniShell, IniTurret, IniTurretPitch, IniTurretSweep,
};
use crate::zero_hour::format::ini::object_ini::ini_animation::IniAnimation;
use crate::zero_hour::format::ini::object_ini::ini_animation::{AnimationFlag, IniClip, IniMode};
use crate::zero_hour::format::ini::object_ini::ini_build::{
    IniBuild, IniDoors, IniParking, Prerequisite, ProductionExit,
};
use crate::zero_hour::format::ini::object_ini::ini_cash_hack::{CashHackUpgrade, IniCashHack};
use crate::zero_hour::format::ini::object_ini::ini_crate_collide::{CrateGift, IniCrateCollide};
use crate::zero_hour::format::ini::object_ini::ini_crate_die::IniCrateDie;
use crate::zero_hour::format::ini::object_ini::ini_crate_template::CrateChoice;
use crate::zero_hour::format::ini::object_ini::ini_die::{DieLeft, IniDie};
use crate::zero_hour::format::ini::object_ini::ini_emp::IniEmp;
use crate::zero_hour::format::ini::object_ini::ini_experience::{IniExperience, IniStart};
use crate::zero_hour::format::ini::object_ini::ini_height_die::IniHeightDie;
use crate::zero_hour::format::ini::object_ini::ini_locomotor_set::IniLocomotorSet;
use crate::zero_hour::format::ini::object_ini::ini_neutron_blast::IniNeutronBlast;
use crate::zero_hour::format::ini::object_ini::ini_object::{IniFence, PlacedAs, RadarPriority};
use crate::zero_hour::format::ini::object_ini::ini_power_module::{IniPowerModule, PowerFields};
use crate::zero_hour::format::ini::object_ini::ini_rebuild_hole::IniRebuildHole;
use crate::zero_hour::format::ini::object_ini::ini_recoil::IniRecoil;
use crate::zero_hour::format::ini::object_ini::ini_repair::IniRepair;
use crate::zero_hour::format::ini::object_ini::ini_repair_dock::IniRepairDock;
use crate::zero_hour::format::ini::object_ini::ini_spy_vision::IniSpyVision;
use crate::zero_hour::format::ini::object_ini::ini_steering::IniSteering;
use crate::zero_hour::format::ini::object_ini::ini_supply::{
    FactionList, GathererClass, IniSpawn, OverTime, SelfHeal, SupplyBoost, SupplyCenter,
    SupplyDock, SupplyGatherer,
};
use crate::zero_hour::format::ini::object_ini::ini_unit_sounds::IniUnitSounds;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::HealthChange;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::{
    IniUpgradeModule, UpgradeEffect,
};
use crate::zero_hour::format::ini::object_ini::ini_voices::IniVoices;
use crate::zero_hour::format::ini::object_ini::ini_way::IniWay;
use crate::zero_hour::format::ini::object_ini::module_class::CrateClass;
use crate::zero_hour::format::ini::object_ini::object_kinds::ObjectKinds;
use crate::zero_hour::format::ini::object_ini::object_kinds::{KindMask, ObjectKind};
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::object_ini::set_condition::{SetCondition, SetConditions};
use crate::zero_hour::format::ini::radius_affects::RadiusAffects;
use crate::zero_hour::format::look_conditions::LookConditions;

/// Objects of each kind a placed object can be, their reskins, and lists of each form.
const PLACED: &str = "Object Oak
  KindOf = OPTIMIZED_TREE SHRUBBERY
End
Object Abutment
  KindOf = UNATTACKABLE STRUCTURE IMMOBILE BRIDGE_TOWER
End
Object Landmark
  KindOf = STRUCTURE IMMOBILE BRIDGE
  IsBridge = Yes
End
Object Bench
  KindOf = prop
  Scale = 1.5
End
ObjectReskin BenchRed Bench
  KindOf = NONE
  Scale = 3.0
End
Object Bush
  KindOf = CLEARED_BY_BUILD SHRUBBERY
End
Object Gravel
  KindOf = CLEARED_BY_BUILD
  FenceWidth = 0.0
End
Object Fence
  KindOf = CLEARED_BY_BUILD
  FenceWidth = 10.0
  FenceXOffset = 2.5
End
ObjectReskin FenceDown Fence
  FenceWidth = 0.0
End
ObjectReskin FenceRed Fence
End
ObjectReskin FenceLong Fence
  FenceWidth = 30.0
  FenceXOffset = 0.0
End
Object Rampart
  KindOf = STRUCTURE DEFENSIVE_WALL
  FenceWidth = 40.0
  FenceXOffset = 15.0
End
Object Tank
  KindOf = VEHICLE
End
Object Palm
  KindOf = SHRUBBERY
  ClientUpdate = SwayClientUpdate ModuleTag_07
  End
End
Object Cleared
  KindOf = PROP
  KindOf = VEHICLE
End
Object Added
  KindOf = VEHICLE
  KindOf = +OPTIMIZED_TREE
End
Object Removed
  KindOf = PROP OPTIMIZED_TREE
  KindOf = -OPTIMIZED_TREE -PROP
End
Object Emptied
  KindOf = PROP
  KindOf = NONE PROP
End
Object Bridge
  IsBridge = Yes
End
ObjectReskin BridgeRed Bridge
  IsBridge = No
End
Object Wall
  KindOf = WALK_ON_TOP_OF_WALL PROP
End
Object Crossing
  IsBridge = no
End
";

/// The draw modules of the object `name`, each of its default state alone.
fn draws_of(ini: &ObjectFiles, name: &str) -> Vec<DrawModule> {
    let default = |draw: &DrawModule| DrawModule {
        model: draw.model.clone(),
        look: draw.look.clone(),
        turret: draw.turret.clone(),
        turret_pitch: draw.turret_pitch.clone(),
        rounds_shown: draw.rounds_shown,
        animations_require_power: draw.animations_require_power,
        recoil: draw.recoil,
        ..DrawModule::new(draw.kind)
    };
    ini.named(name)
        .unwrap()
        .draws()
        .iter()
        .map(default)
        .collect()
}

#[test]
fn objects_give_their_default_models_and_looks_with_reskins_copied_as_read() {
    let mut ini = ObjectFiles::default();
    ini.read(DEFAULT_OBJECTS.as_bytes()).unwrap();
    ini.read(OBJECTS.as_bytes()).unwrap();
    let names: Vec<&str> = ini.objects().map(|object| object.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "AmericaBarracks",
            "AmericaCommandCenter",
            "AmericaFireBase",
            "AmericaInfantryPathfinder",
            "AmericaInfantryRanger",
            "AmericaPowerPlant",
            "AmericaTankCrusader",
            "AmericaVehicleDozer",
            "Bush",
            "FortressWall",
            "Oak",
            "Rock",
            "RockRed",
            "Rocks1",
            "Stump",
            "Tank",
            "TankCamo",
            "TankPair",
            "TankRed",
            "TankShell",
            "Tree"
        ]
    );
    // The tank's default state: its model; its hides and shows, the second of `Barrel`
    // changing the first in its place; its weapon bones, a bone `None` none, and the sub-object
    // its first slot's rounds show; the bones its turret turns and pitches, `Turret` and
    // `Barrel`; the slots whose rounds it shows, the first and the third; its recoil, of its speed
    // of a second and its damping, its most the default; and the debris draw module names no
    // model.
    let model = |model: &str, look| DrawModule {
        model: Some(model.to_owned()),
        look,
        ..DrawModule::new(DrawKind::Family)
    };
    let change = |name: &str, hide| HideShow {
        name: name.to_owned(),
        hide,
    };
    // Its smoke at `Smoke01`, of a line whose comment is no token.
    let smoke = BoneSystem {
        bone: Some("Smoke01".to_owned()),
        system: "SmokeTrail".to_owned(),
    };
    let tank_look = StateLook {
        hide_show: vec![
            change("Turret", true),
            change("Barrel", true),
            change("Hatch", true),
        ],
        weapons: [
            WeaponBones {
                muzzle_flash: Some("MuzzleFX".to_owned()),
                rounds: Some("Turret".to_owned()),
                ..WeaponBones::default()
            },
            WeaponBones {
                fire_fx: Some("Fire".to_owned()),
                ..WeaponBones::default()
            },
            WeaponBones::default(),
        ],
        systems: vec![smoke.clone()],
    };
    let tank_draw = DrawModule {
        turret: Some("Turret".to_owned()),
        turret_pitch: Some("Barrel".to_owned()),
        rounds_shown: [true, false, true],
        animations_require_power: false,
        recoil: IniRecoil {
            speed: Some(120.0),
            most: 3.0,
            damping: 0.5,
        },
        ..model("tank", tank_look)
    };
    let tank = [tank_draw, DrawModule::new(DrawKind::Other)];
    assert_eq!(draws_of(&ini, "Tank"), tank);
    // Its really damaged state runs its default's smoke and its own spark at its origin, a line of
    // no `=` and a bone `None`; its systems follow their bones, its other module's do not.
    let draws = ini.named("Tank").unwrap().draws();
    let spark = BoneSystem {
        bone: None,
        system: "Spark".to_owned(),
    };
    assert_eq!(draws[0].states[0].look.systems, [smoke, spark]);
    let animated: Vec<bool> = draws.iter().map(|draw| draw.animated_bones).collect();
    assert_eq!(animated, [true, false]);
    // A reskin of no draw module keeps its base's; one of its own keeps none of them, and its
    // `ShowSubObject = None` empties the list before `Hatch`.
    assert_eq!(draws_of(&ini, "TankCamo"), tank);
    let red = StateLook {
        hide_show: vec![change("Hatch", false)],
        ..StateLook::default()
    };
    assert_eq!(draws_of(&ini, "TankRed"), [model("tank", red)]);
    // The tree names its model by `ModelName`, `PTOak01` read in lowercase, as every model's
    // name is; the stump's `NONE` is no model; a first state of no flag is the default.
    let tree = DrawModule {
        model: Some("ptoak01".to_owned()),
        ..DrawModule::new(DrawKind::Tree)
    };
    assert_eq!(draws_of(&ini, "Tree"), [tree]);
    let stump = draws_of(&ini, "Stump");
    assert_eq!((stump[0].kind, &stump[0].model), (DrawKind::Prop, &None));
    assert_eq!(
        draws_of(&ini, "Rock"),
        [model("rock01", StateLook::default())]
    );
    // A supply draw names the prefix of its boxes' bones; any other draw names none.
    let mut supply = ObjectFiles::default();
    let dock = "Object Dock\nDraw = W3DSupplyDraw ModuleTag_01\n  SupplyBonePrefix = SUP\n\
        DefaultConditionState\n  Model = DOCK\nEnd\nEnd\nEnd\n";
    supply.read(dock.as_bytes()).unwrap();
    let stock = |ini: &ObjectFiles, name| ini.named(name).unwrap().draws()[0].stock.clone();
    assert_eq!(stock(&supply, "Dock"), Some("SUP".to_owned()));
    assert_eq!(stock(&ini, "Tank"), None);
    // A name finds its object of its case alone, as `findTemplate` does.
    assert_eq!(
        ini.named("Tank").map(|tank| tank.name.as_str()),
        Some("Tank")
    );
    assert!(ini.named("tank").is_none());
    // A name read before, in this file or an earlier one, and a reskin whose base is not yet
    // read, are refused at their line.
    let mut again = ObjectFiles::default();
    again.read(b"Object Rock\nEnd\n").unwrap();
    assert_eq!(
        again.read(b"Object Sand\nEnd\nObjectReskin Rock Sand\nEnd\n"),
        Err(IniError::Redefined { line: 3 })
    );
    assert_eq!(
        again.read(b"ObjectReskin Gravel Pebble\nEnd\nObject Pebble\nEnd\n"),
        Err(IniError::NoBase { line: 1 })
    );
}

#[test]
fn kinds_fences_and_scales_place_objects_as_a_multiplayer_game_does() {
    let mut ini = ObjectFiles::default();
    ini.read(PLACED.as_bytes()).unwrap();
    let placed = |name: &str| ini.named(name).unwrap().placed_as();
    let scale = |name: &str| ini.named(name).unwrap().scale().get();
    // A tree, a prop, and fluff: a build clears it, and its fence is 0 wide, or none; a fence
    // a build clears, and an object of neither kind, are units.
    assert_eq!(placed("Oak"), PlacedAs::Tree);
    assert_eq!(placed("Bench"), PlacedAs::Prop);
    assert_eq!(placed("Bush"), PlacedAs::Prop);
    assert_eq!(placed("Gravel"), PlacedAs::Prop);
    assert_eq!(placed("Fence"), PlacedAs::Unit);
    assert_eq!(placed("Tank"), PlacedAs::Unit);
    // A tree sways in the world's frame, a unit of a `SwayClientUpdate` in its own, and one of
    // neither not at all.
    let sway = |name: &str| ini.named(name).unwrap().sway();
    assert_eq!(sway("Oak"), Some(SwayFrame::World));
    assert_eq!(sway("Palm"), Some(SwayFrame::Own));
    assert_eq!(placed("Palm"), PlacedAs::Unit);
    assert_eq!(sway("Tank"), None);
    // A bridge's tower is a prop, a landmark bridge the sim's before every other.
    assert_eq!(placed("Abutment"), PlacedAs::Prop);
    assert_eq!(placed("Landmark"), PlacedAs::Bridge);
    // A reskin keeps its base's kinds and scale, whatever its own lines give, and its own
    // fence's width, or its base's: a fence of width 0 is fluff, a fence's reskin a fence.
    assert_eq!(placed("BenchRed"), PlacedAs::Prop);
    assert_eq!(placed("FenceDown"), PlacedAs::Prop);
    assert_eq!(placed("FenceRed"), PlacedAs::Unit);
    // A fence's line is its own width and offset, or its base's; a defensive wall's, and an
    // object's of no fence, are none.
    let fence = |name: &str| ini.named(name).unwrap().fence();
    let line = |width, x_offset| Some(IniFence { width, x_offset });
    assert_eq!(fence("Fence"), line(10.0, 2.5));
    assert_eq!(fence("FenceRed"), line(10.0, 2.5));
    assert_eq!(fence("FenceLong"), line(30.0, 0.0));
    assert_eq!(fence("FenceDown"), None);
    assert_eq!(fence("Rampart"), None);
    assert_eq!(fence("Tank"), None);
    assert_eq!((scale("Bench"), scale("BenchRed")), (1.5, 1.5));
    assert_eq!(scale("Oak"), 1.0);
    // A plain list clears the kinds before it sets its own; `+` and `-` keep the others;
    // `NONE` clears them all, and ends the list.
    assert_eq!(placed("Cleared"), PlacedAs::Unit);
    assert_eq!(placed("Added"), PlacedAs::Tree);
    assert_eq!(placed("Removed"), PlacedAs::Unit);
    assert_eq!(placed("Emptied"), PlacedAs::Unit);
    // A landmark bridge and a wall a unit walks on are bridge-like, whatever else they are;
    // a bridge's reskin is one, as its table cannot say otherwise.
    assert_eq!(placed("Bridge"), PlacedAs::Bridge);
    assert_eq!(placed("BridgeRed"), PlacedAs::Bridge);
    assert_eq!(placed("Wall"), PlacedAs::Bridge);
    assert_eq!(placed("Crossing"), PlacedAs::Unit);
    // A list mixes no forms, and `NONE` follows none; a scale is positive.
    let read = |text: &str| ObjectFiles::default().read(text.as_bytes());
    for kinds in [
        "PROP +SHRUBBERY",
        "+PROP SHRUBBERY",
        "PROP NONE",
        "+PROP NONE",
    ] {
        let text = format!("Object A\n KindOf = {kinds}\nEnd\n");
        assert_eq!(
            read(&text),
            Err(IniError::MixedFlags { line: 2 }),
            "{kinds}"
        );
    }
    for value in ["0.0", "-1.0", "inf"] {
        let text = format!("Object A\n Scale = {value}\nEnd\n");
        assert_eq!(read(&text), Err(IniError::Scale { line: 2 }), "{value}");
    }
    assert!(matches!(
        read("Object A\n FenceWidth = wide\nEnd\n"),
        Err(IniError::Real { line: 2, .. })
    ));
}

#[test]
fn a_file_the_game_cannot_read_is_refused_at_its_line() {
    let read = |text: &str| ObjectFiles::default().read(text.as_bytes());
    assert_eq!(
        read("Object A\n  Draw = W3DModelDraw M\n"),
        Err(IniError::Unclosed)
    );
    assert_eq!(
        read("Object A\nEnd\nEnd\n"),
        Err(IniError::StrayEnd { line: 3 })
    );
    assert_eq!(read("Weapon A\nEnd\n"), Err(IniError::NotBlock { line: 1 }));
    assert_eq!(read("Object\nEnd\n"), Err(IniError::NoName { line: 1 }));
    assert_eq!(
        read("ObjectReskin A\nEnd\n"),
        Err(IniError::NoName { line: 1 })
    );
    let state =
        |line: &str| format!("Object A\n Draw = W3DModelDraw M\n  {line}\n  End\n End\nEnd\n");
    assert_eq!(
        read(&state("ConditionState = DAMAGED")),
        Err(IniError::NoDefaultState { line: 3 })
    );
    // A default state of no model; one after another state.
    assert_eq!(
        read(&state("ConditionState NONE")),
        Err(IniError::NoModel { line: 4 })
    );
    let late = "Object A\n Draw = W3DModelDraw M\n  ConditionState\n   Model = X\n  End\n  DefaultConditionState\n";
    assert_eq!(read(late), Err(IniError::LateDefaultState { line: 6 }));
    let field = |line: &str| {
        format!(
            "Object A\n Draw = W3DModelDraw M\n  DefaultConditionState\n   {line}\n  End\n End\nEnd\n"
        )
    };
    assert_eq!(
        read(&field("WeaponMuzzleFlash = QUATERNARY Flash")),
        Err(IniError::WeaponSlot { line: 4 })
    );
    assert_eq!(
        read(&field("WeaponLaunchBone = PRIMARY")),
        Err(IniError::WeaponSlot { line: 4 })
    );
    // `ArmorSet` alone opens a block: after `;`, which starts a comment, it is alone and needs
    // its `End`; before `//`, which the game does not strip, it is a field.
    assert_eq!(read("Object A\n ArmorSet ; note\n End\nEnd\n"), Ok(()));
    assert_eq!(
        read("Object A\n ArmorSet ; note\nEnd\n"),
        Err(IniError::Unclosed)
    );
    assert_eq!(read("Object A\n ArmorSet // note\nEnd\n"), Ok(()));
}

#[test]
fn a_geometry_bounds_its_object_as_the_game_computes() {
    // A box of radii 12 and 9 and height 40: a circle of √(144 + 81) = 15, a sphere of
    // √(144 + 81 + 400) = 25. A cylinder of radius 3 and height 10 reaches its half height, 5;
    // one of radius 6 its radius. A sphere, and an object of no geometry, the game's sphere of
    // radius 1, reach their radius.
    let mut ini = ObjectFiles::default();
    let objects = "Object Box\n Geometry = BOX\n GeometryMajorRadius = 12\n GeometryMinorRadius = 9\n GeometryHeight = 40\nEnd\n\
        Object Tall\n Geometry = CYLINDER\n GeometryMajorRadius = 3\n GeometryHeight = 10\nEnd\n\
        Object Wide\n Geometry = CYLINDER\n GeometryMajorRadius = 6\n GeometryHeight = 10\nEnd\n\
        Object Ball\n Geometry = SPHERE\n GeometryMajorRadius = 7\nEnd\nObject Plain\nEnd\n";
    ini.read(objects.as_bytes()).unwrap();
    let ini = ini.finish();
    let bounds = |name: &str| {
        let geometry = ini.named(name).unwrap().geometry();
        [geometry.bounding_circle(), geometry.bounding_sphere()]
    };
    assert_eq!(bounds("Box"), [15.0, 25.0]);
    assert_eq!(bounds("Tall"), [3.0, 5.0]);
    assert_eq!(bounds("Wide"), [6.0, 6.0]);
    assert_eq!(bounds("Ball"), [7.0, 7.0]);
    assert_eq!(bounds("Plain"), [1.0, 1.0]);
}

#[test]
fn a_model_draws_the_state_that_best_matches_its_maps_conditions() {
    let mut ini = ObjectFiles::default();
    let objects = "Object Barracks
  Draw = W3DModelDraw ModuleTag_01
    DefaultConditionState
      Model = DAY
      HideSubObject = Flag
      Animation = Day_SKL.Day_Idle 2.5 2
      AnimationMode = LOOP
      Flags = START_FRAME_LAST MAINTAIN_FRAME_ACROSS_STATES2
      AnimationSpeedFactorRange = 0.5 1.5
      TransitionKey = TRANS_A
    End
    ConditionState = NIGHT
      Model = NIGHT
      IdleAnimation = DAY_SKL.DAY_IDLE2
      AnimationMode = ONCE
      TransitionKey = TRANS_B
      WaitForStateToFinishIfPossible = TRANS_A
    End
    TransitionState = TRANS_A TRANS_B
      Animation = Day_SKL.Day_Old
      AnimationMode = ONCE
    End
    TransitionState = TRANS_A TRANS_B
      Animation = Day_SKL.Day_Turn
      AnimationMode = ONCE
    End
    AliasConditionState = NIGHT DAMAGED
    ConditionState = SNOW
      Model = SNOW
    End
    ConditionState = NIGHT SNOW
      Model = NIGHTSNOW
    End
    ConditionState = DAMAGED
      Model = HURT
    End
  End
End
Object Lamp
  Draw = W3DModelDraw ModuleTag_01
    ConditionState = NONE
      Model = LAMP
    End
    AliasConditionState = SNOW
    ConditionState = NIGHT
      Model = LAMPLIT
    End
    IgnoreConditionStates = NIGHT
  End
End
";
    ini.read(objects.as_bytes()).unwrap();
    let at = |night, snow| LookConditions { night, snow };
    let drawn = |name: &str, conditions| {
        let draw = &ini.named(name).unwrap().draws()[0];
        let state = draw.drawn(conditions);
        (state.model.map(str::to_owned), state.look.clone())
    };
    // A day map draws the default. At night the night state, of one flag in common and none the
    // map lacks, before its alias with damage, of one and one; it starts as the default's copy,
    // so it hides the flag too. Snow the snow state; both the state of both, of two in common.
    let flag = StateLook {
        hide_show: vec![HideShow {
            name: "Flag".to_owned(),
            hide: true,
        }],
        ..StateLook::default()
    };
    let barracks = |model: &str| (Some(model.to_owned()), flag.clone());
    assert_eq!(drawn("Barracks", at(false, false)), barracks("day"));
    assert_eq!(drawn("Barracks", at(true, false)), barracks("night"));
    assert_eq!(drawn("Barracks", at(false, true)), barracks("snow"));
    assert_eq!(drawn("Barracks", at(true, true)), barracks("nightsnow"));
    // A lamp ignores the night, so it draws its default at night; its default's alias holds
    // snow, so it draws its default in snow too.
    let lamp = (Some("lamp".to_owned()), StateLook::default());
    for conditions in [at(true, false), at(false, true), at(true, true)] {
        assert_eq!(drawn("Lamp", conditions), lamp, "{conditions:?}");
    }
    // The default's animation: its clip twice, as its line repeats it, of a stride of 2.5,
    // looped from its last frame, its frame kept across the second group, at a speed of 0.5 to
    // 1.5, of its key.
    let module = &ini.named("Barracks").unwrap().draws()[0];
    let states: Vec<&IniAnimation> = module.states().map(|state| state.animation).collect();
    let clip = |name: &str, distance, idle| IniClip {
        name: name.to_owned(),
        distance,
        idle,
    };
    let idle = clip("day_skl.day_idle", 2.5, false);
    let default = states[0];
    assert_eq!(default.clips, [idle.clone(), idle]);
    assert_eq!(default.mode, IniMode::Loop);
    let flags = [
        AnimationFlag::StartFrameLast,
        AnimationFlag::MaintainFrame2,
        AnimationFlag::RandomStart,
    ];
    assert_eq!(
        flags.map(|flag| default.flags.holds(flag)),
        [true, true, false]
    );
    assert_eq!(default.speed, [0.5, 1.5]);
    assert_eq!(
        (default.key.as_deref(), default.waits_for.as_deref()),
        (Some("trans_a"), None)
    );
    // The night's: the default's copy, its clips replaced by its own idle clip at its first
    // clip line, once, of its own keys; the snow's, the default's copy untouched.
    let night = states[1];
    assert_eq!(night.clips, [clip("day_skl.day_idle2", 0.0, true)]);
    assert_eq!(
        (night.mode, night.flags, night.speed),
        (IniMode::Once, default.flags, default.speed)
    );
    assert_eq!(
        (night.key.as_deref(), night.waits_for.as_deref()),
        (Some("trans_b"), Some("trans_a"))
    );
    let snow = states[2];
    assert_eq!(
        (&snow.clips, snow.mode, &snow.key),
        (&default.clips, default.mode, &default.key)
    );
    // The transition: the later of its pair's two, the default's copy, of its model and hidden
    // flag, of its own clip once and no key; its alias after it is the night's.
    assert_eq!(module.transitions().len(), 1);
    let transition = &module.transitions()[0];
    assert_eq!(
        (transition.from.as_str(), transition.to.as_str()),
        ("trans_a", "trans_b")
    );
    assert_eq!(transition.drawn().model, Some("day"));
    assert_eq!(transition.drawn().look, &flag);
    let turn = &transition.animation;
    assert_eq!(turn.clips, [clip("day_skl.day_turn", 0.0, false)]);
    assert_eq!((turn.mode, &turn.key), (IniMode::Once, &None));
    assert_eq!(module.states[0].sets.len(), 2);

    // Idle clips of a loop, or beside other clips, an idle line of none too; a transition of a
    // loop, from a key to itself, or of no model with no default; a mode or a flag the game does
    // not name.
    let fails = |state: &str| {
        let text = format!(
            "Object A\n Draw = W3DModelDraw M\n  ConditionState = NONE\n   Model = A\n  End\n{state}\n End\nEnd\n"
        );
        ObjectFiles::default().read(text.as_bytes()).unwrap_err()
    };
    let state = |fields: &str| format!("  ConditionState = NIGHT\n   Model = A\n{fields}  End");
    assert_eq!(
        fails(&state("   IdleAnimation = A.B\n   AnimationMode = LOOP\n")),
        IniError::Animation { line: 10 }
    );
    assert_eq!(
        fails(&state(
            "   IdleAnimation = A.B\n   Animation = A.C\n   AnimationMode = ONCE\n"
        )),
        IniError::Animation { line: 11 }
    );
    assert_eq!(
        fails(&state(
            "   IdleAnimation = None\n   Animation = A.C\n   AnimationMode = ONCE\n"
        )),
        IniError::Animation { line: 11 }
    );
    let transition =
        |head: &str, fields: &str| format!("  TransitionState = {head}\n{fields}  End");
    assert_eq!(
        fails(&transition(
            "A B",
            "   Model = A\n   Animation = A.B\n   AnimationMode = LOOP\n"
        )),
        IniError::Animation { line: 10 }
    );
    assert_eq!(
        fails(&transition("A a", "   Model = A\n")),
        IniError::Transition { line: 6 }
    );
    assert_eq!(
        fails(&transition("A", "   Model = A\n")),
        IniError::Transition { line: 6 }
    );
    assert_eq!(fails(&transition("A B", "")), IniError::NoModel { line: 7 });
    assert_eq!(
        fails(&state("   AnimationMode = SIDEWAYS\n")),
        IniError::NotListed { line: 8 }
    );
    assert!(matches!(
        fails(&state("   Flags = SPIN\n")),
        IniError::NotListed { line: 8 }
    ));

    // A later state of a module with no `DefaultConditionState` copies nothing, so it must name
    // its model; an alias needs a state before it.
    let fails = |text: &str| ObjectFiles::default().read(text.as_bytes()).unwrap_err();
    let unnamed = "Object A\n Draw = W3DModelDraw M\n  ConditionState = NONE\n   Model = A\n  End\n  \
                   ConditionState = NIGHT\n  End\n End\nEnd\n";
    assert_eq!(fails(unnamed), IniError::NoModel { line: 7 });
    let first = "Object A\n Draw = W3DModelDraw M\n  AliasConditionState = NIGHT\n End\nEnd\n";
    assert_eq!(fails(first), IniError::FirstAlias { line: 3 });
}

#[test]
fn an_object_gives_supply_its_dock_center_gatherer_and_one_shot_spawns() {
    let text = "Object Center\n\
                 Behavior = SupplyCenterDockUpdate M1\n  NumberApproachPositions = -1\n\
                  AllowsPassthrough = No\n End\n\
                 Behavior = SupplyCenterProductionExitUpdate M2\n  UnitCreatePoint = X:1 Y:2 Z:0\n\
                   NaturalRallyPoint = X:3 Y:4 Z:0\n End\n\
                 Behavior = SpawnBehavior M3\n  SpawnNumber = 4\n  SpawnTemplateName = Truck\n\
                   SpawnTemplateName = Worker Other\n  OneShot = Yes\n End\n\
                 Behavior = SpawnBehavior M4\n  SpawnNumber = 2\n  SpawnTemplateName = Guard\n End\n\
                End\n\
                Object Dock\n Behavior = SupplyWarehouseDockUpdate M1\n  StartingBoxes = 400\n\
                  DeleteWhenEmpty = Yes\n End\n\
                 Behavior = SupplyWarehouseCripplingBehavior M2\n  SelfHealSupression = 3000\n\
                  SelfHealDelay = 500\n  SelfHealAmount = 5\n End\nEnd\n\
                Object Pile\n Behavior = SupplyWarehouseDockUpdate M1\n\
                  NumberApproachPositions = -1\n  AllowsPassthrough = No\n End\nEnd\n\
                Object Truck\n Behavior = SupplyTruckAIUpdate M1\n  MaxBoxes = 4\n\
                  SupplyCenterActionDelay = 400\n  SupplyWarehouseActionDelay = 1000\n\
                  SupplyWarehouseScanDistance = 700\n  UpgradedSupplyBoost = 5\n\
                  Turret\n   TurretTurnRate = 60\n  End\n\
                 End\nEnd\n\
                Object Worker\n Behavior = WorkerAIUpdate M1\n  MaxBoxes = 1\n  UpgradedSupplyBoost = 8\n\
                  RepairHealthPercentPerSecond = 2%\n  BoredTime = 5000\n  BoredRange = 150\n\
                 End\nEnd\n\
                Object Dozer\n Behavior = DozerAIUpdate M1\n  RepairHealthPercentPerSecond = 3%\n\
                  Turret\n   TurretTurnRate = 45\n  End\n End\nEnd\n\
                Object Factory\n Behavior = RepairDockUpdate M1\n  TimeForFullHeal = 5000\n\
                  NumberApproachPositions = 5\n End\nEnd\n\
                Object Pad\n Behavior = RepairDockUpdate M1\n End\nEnd\n\
                Object Zone\n Behavior = OCLUpdate M1\n  OCL = OCL_CargoPlane\n  MinDelay = 120000\n\
                  MaxDelay = 90000\n  CreateAtEdge = Yes\n End\n Behavior = OCLUpdate M2\n\
                  FactionOCL = Faction:America OCL:OCL_Pad\n  FactionTriggered = Yes\n End\nEnd\n\
                Object Mob\n Behavior = SpawnBehavior M1\n  SpawnNumber = 10\n\
                  SpawnReplaceDelay = 30000\n  SpawnTemplateName = Guard\n\
                  AggregateHealth = Yes\n End\nEnd\n\
                Object Rabble\n Behavior = SpawnBehavior M1\n  SpawnNumber = 10\n\
                  SpawnTemplateName = Guard\n  AggregateHealth = Yes\n\
                  SlavesHaveFreeWill = Yes\n End\nEnd\n";
    let mut ini = ObjectFiles::default();
    ini.read(text.as_bytes()).unwrap();
    let supply = |name: &str| ini.named(name).unwrap().supply().clone();
    // The center takes boxes, by no drive, and its exit starts its gatherers. Its one-shot spawn makes 4,
    // stepping through its three names and back to the first; its other spawn, not one-shot,
    // none as it is made.
    let center = supply("Center");
    assert_eq!(
        (center.center, center.dock, center.gatherer),
        (Some(SupplyCenter { passes: false }), None, None)
    );
    let spawned: Vec<&str> = center.one_shots().collect();
    assert_eq!(spawned, ["Truck", "Worker", "Other", "Truck"]);
    assert_eq!(
        ini.named("Center").unwrap().build().exit,
        Some(ProductionExit {
            create: [1.0, 2.0],
            rally: [3.0, 4.0],
            starts_gatherers: true,
        })
    );
    // The center's other spawn keeps 2 guards, and leads none: its health is its own, as
    // `SpawnBehaviorModuleData` sets `AggregateHealth` and `SlavesHaveFreeWill` false. The mob's
    // health is its 10 guards', and they act on its orders alone, so it leads them; the rabble's
    // guards act on their own, so it leads none (09-zero-hour.md, The import converts a mob).
    let kept = |name: &str| supply(name).kept().cloned().unwrap();
    let guards = |number, replace_ms, aggregate_health, free_will| IniSpawn {
        number,
        one_shot: false,
        replace_ms,
        templates: vec!["Guard".to_owned()],
        aggregate_health,
        free_will,
    };
    assert_eq!(kept("Center"), guards(2, 0, false, false));
    assert_eq!(kept("Mob"), guards(10, 30_000, true, false));
    assert_eq!(kept("Rabble"), guards(10, 0, true, true));
    let leads = ["Center", "Mob", "Rabble"].map(|name| kept(name).leads());
    assert_eq!(leads, [false, true, false]);
    // A dock of its boxes, which goes when empty, and of no approach count, which reads as 0,
    // passes its gatherers through by default; one of no other field holds 1 box and stays, its
    // −1 approaches read as they stand, and the pile's gatherers stop at it.
    let dock = |boxes, delete_when_empty, approaches, passes| {
        Some(SupplyDock {
            boxes,
            delete_when_empty,
            approaches,
            passes,
        })
    };
    assert_eq!(supply("Dock").dock, dock(400, true, 0, true));
    assert_eq!(supply("Pile").dock, dock(1, false, -1, false));
    assert_eq!(supply("Dock").center, None);
    // The dock's crippling heals 5 each 500 ms from 3000 ms after its last damage; the pile has
    // none.
    let heal = SelfHeal {
        amount: 5.0,
        delay_ms: 500.0,
        suppression_ms: 3000.0,
    };
    assert_eq!(supply("Dock").crippling, Some(heal));
    assert_eq!(supply("Pile").crippling, None);
    // A truck's numbers; a worker's past its boxes the game's defaults: no delay, 100 of scan,
    // and its boost; a truck's class names no upgrade, so its boost is none.
    let gatherer = |class, max_boxes, center_delay_ms, warehouse_delay_ms, scan_distance, boost| {
        Some(SupplyGatherer {
            class,
            max_boxes,
            center_delay_ms,
            warehouse_delay_ms,
            scan_distance,
            boost,
        })
    };
    let truck = gatherer(GathererClass::SupplyTruck, 4, 400, 1000, 700.0, 5);
    assert_eq!(supply("Truck").gatherer, truck);
    let worker = gatherer(GathererClass::Worker, 1, 0, 0, 100.0, 8);
    assert_eq!(supply("Worker").gatherer, worker);
    assert_eq!(truck.and_then(SupplyGatherer::boost), None);
    let shoes = SupplyBoost {
        upgrade: "Upgrade_GLAWorkerShoes",
        amount: 8,
    };
    assert_eq!(worker.and_then(SupplyGatherer::boost), Some(shoes));
    assert_eq!(supply("Truck").one_shots().count(), 0);
    // Each `OCLUpdate` reads its list, its delays and where it makes them, of a faction or not;
    // no other object has one.
    let over_time = OverTime {
        list: Some("OCL_CargoPlane".to_owned()),
        delay_ms: [120_000.0, 90_000.0],
        at_edge: true,
        ..OverTime::default()
    };
    let faction = OverTime {
        faction_lists: vec![FactionList {
            side: "America".to_owned(),
            list: "OCL_Pad".to_owned(),
        }],
        faction_triggered: true,
        ..OverTime::default()
    };
    assert_eq!(supply("Zone").over_time, [over_time, faction]);
    assert_eq!(supply("Center").over_time, []);
    // A gatherer's module is an AI module, whose turret combat reads too.
    let turret = ini.named("Truck").unwrap().fight().turret;
    assert_eq!(turret.map(|turret| turret.turn_rate), Some(60.0));
    // A worker's and a dozer's module repairs: its share a second, its idle time and range, 0
    // where absent; a dozer's gathers nothing, and its turret combat reads. A truck repairs
    // nothing.
    let repair = |name: &str| ini.named(name).unwrap().repair().cloned();
    let repairs = |share, bored_ms, bored_range| {
        Some(IniRepair {
            share,
            bored_ms,
            bored_range,
        })
    };
    assert_eq!(repair("Worker"), repairs(0.02, 5000.0, 150.0));
    assert_eq!(repair("Dozer"), repairs(0.03, 0.0, 0.0));
    assert_eq!(repair("Truck"), None);
    assert_eq!(supply("Dozer").gatherer, None);
    let turret = ini.named("Dozer").unwrap().fight().turret;
    assert_eq!(turret.map(|turret| turret.turn_rate), Some(45.0));
    // A repair dock's time to heal a docker whole, a frame's where absent, the game's `f32` of a
    // 30th of a second times 1,000, 33.333336, a step above the nearest `f32` to 100 / 3; its
    // dock's fields read past; a dozer docks nothing.
    let dock = |name: &str| ini.named(name).unwrap().repair_dock().cloned();
    let heals = |full_heal_ms| Some(IniRepairDock { full_heal_ms });
    assert_eq!(dock("Factory"), heals(5000.0));
    assert_eq!(dock("Pad"), heals(33.333_336));
    assert_eq!(dock("Dozer"), None);
}

#[test]
fn an_object_gives_production_its_cost_time_set_prerequisites_queue_and_exit() {
    fn build(ini: &ObjectFiles, name: &str) -> IniBuild {
        ini.named(name).unwrap().build().clone()
    }
    let mut ini = ObjectFiles::default();
    ini.read(DEFAULT_OBJECTS.as_bytes()).unwrap();
    ini.read(OBJECTS.as_bytes()).unwrap();
    // The command center: its fields, a `ProductionUpdate` of the default queue of 9, its exit's
    // points of `X:` and `Y:`, the height dropped, and the angle its placement shows at.
    assert_eq!(
        build(&ini, "AmericaCommandCenter"),
        IniBuild {
            cost: 2000,
            refund: 0,
            time: 45.0,
            command_set: Some("AmericaCommandCenterCommandSet".to_owned()),
            prerequisites: Vec::new(),
            queue: Some(9),
            exit: Some(ProductionExit {
                create: [-18.0, 35.0],
                rally: [60.0, 35.0],
                starts_gatherers: false,
            }),
            parking: None,
            doors: IniDoors::default(),
            placement_angle: Some(Num::int(-135)),
            variations: Vec::new(),
            limit: None,
            link_key: None,
        }
    );
    // The barracks' queue of 5, its door, and its points, of a `QueueProductionExitUpdate`, which
    // names them as the default exit does; the ranger's line of one object; the pathfinder's of
    // two; the power plant's science. An object of no fields is free, a second to build, and of no
    // module.
    assert_eq!(build(&ini, "AmericaBarracks").queue, Some(5));
    assert_eq!(
        build(&ini, "AmericaBarracks").doors,
        IniDoors {
            count: 1,
            opening_ms: 3250,
            open_ms: 3000,
            closing_ms: 4000,
        }
    );
    assert_eq!(
        build(&ini, "AmericaBarracks").exit,
        Some(ProductionExit {
            create: [0.0, 0.0],
            rally: [55.0, 0.0],
            starts_gatherers: false,
        })
    );
    let line =
        |names: &[&str]| Prerequisite::Objects(names.iter().map(|&name| name.to_owned()).collect());
    assert_eq!(
        build(&ini, "AmericaInfantryRanger").prerequisites,
        [line(&["AmericaBarracks"])]
    );
    assert_eq!(
        build(&ini, "AmericaInfantryPathfinder").prerequisites,
        [line(&["AmericaBarracks", "AmericaCommandCenter"])]
    );
    assert_eq!(
        build(&ini, "AmericaPowerPlant").prerequisites,
        [Prerequisite::Science("SCIENCE_AMERICA".to_owned())]
    );
    assert_eq!(build(&ini, "AmericaFireBase"), IniBuild::default());
    // An airfield's parking, its rows, columns, hangars, heal a second and approach height; a jet's
    // AI, its pause, its idle time and its stranded loss of 10%, a fraction of 1; a transport's
    // delivery AI and its doors' delay, 0 of none; a bomb's air friction, 0 of none, and its
    // height death, its height 0, not counting structures, dying as it rises and of no delay of
    // none; a container's leaflets, of no disable within 60 of none, and an object the import
    // makes of their area once the files finish; an EMP's, of no disable at once for a frame
    // within 200, sparing nothing, of none; a cash hack's amounts, its upgrades in their order,
    // 0 and none of none; a bounty's percent, 0 of none, as a fraction of 1; and a power module
    // of another class, which reads neither, its `StartsPaused`.
    ini.read(
        b"Object Field\n Behavior = ParkingPlaceBehavior M\n  NumRows = 2\n  NumCols = 3\n  \
          ParkInHangars = Yes\n  HealAmountPerSecond = 10\n  ApproachHeight = 50\n End\nEnd\n\
          Object Jet\n Behavior = JetAIUpdate M\n  TakeoffPause = 500\n  \
          ReturnToBaseIdleTime = 10000\n  OutOfAmmoDamagePerSecond = 10%\n  \
          AttackLocomotorType = SET_SUPERSONIC\n  AttackLocomotorPersistTime = 100\n  \
          ReturnForAmmoLocomotorType = SET_SLUGGISH\n  SneakyOffsetWhenAttacking = -20.0\n  \
          AttackersMissPersistTime = 2000\n End\nEnd\n\
          Object Bomber\n Behavior = DeliverPayloadAIUpdate M\n  DoorDelay = 500\n End\nEnd\n\
          Object Glider\n Behavior = DeliverPayloadAIUpdate M\n End\nEnd\n\
          Object Bomb\n Behavior = PhysicsBehavior P\n  AerodynamicFriction = 1\n End\n\
           Behavior = HeightDieUpdate H\n  TargetHeight = 50.0\n  \
          TargetHeightIncludesStructures = Yes\n  OnlyWhenMovingDown = Yes\n  \
          InitialDelay = 1000\n End\nEnd\n\
          Object Dud\n Behavior = HeightDieUpdate H\n End\nEnd\n\
          Object Leaflets\n Behavior = LeafletDropBehavior L\n  DisabledDuration = 20000\n  \
          Delay = 2500\n  AffectRadius = 110.0\n End\nEnd\n\
          Object Blank\n Behavior = LeafletDropBehavior L\n End\nEnd\n\
          Object Pulse\n Behavior = EMPUpdate E\n  DisabledDuration = 30000\n  Lifetime = 3000\n  \
          StartFadeTime = 300\n  EffectRadius = 10\n  DoesNotAffect = ALLIES\n  \
          DoesNotAffectMyOwnBuildings = Yes\n End\nEnd\n\
          Object Spark\n Behavior = EMPUpdate E\n End\nEnd\n\
          Object China\n Behavior = CashHackSpecialPower H\n  SpecialPowerTemplate = Hack\n  \
          UpgradeMoneyAmount = SCIENCE_Three 4000\n  UpgradeMoneyAmount = SCIENCE_Two 2000\n  \
          MoneyAmount = 1000\n End\n Behavior = CashHackSpecialPower B\n End\n\
           Behavior = CashBountyPower C\n  SpecialPowerTemplate = Bounty\n  Bounty = 5%\n End\n\
           Behavior = CashBountyPower D\n End\n\
           Behavior = SpyVisionSpecialPower S\n  SpecialPowerTemplate = Spy\n  \
          StartsPaused = Yes\n  Bounty = 5%\n  MoneyAmount = 1000\n  BaseDuration = 30000\n  \
          BonusDurationPerCaptured = 10000\n End\n\
           Behavior = SpyVisionUpdate V\n End\n\
           Behavior = SpyVisionUpdate W\n  NeedsUpgrade = Yes\n  SelfPowered = Yes\n  \
          SelfPoweredDuration = 20000\n  SelfPoweredInterval = 240000\n  \
          SpyOnKindof = COMMANDCENTER\n  TriggeredBy = Upgrade_Hack\n End\nEnd\n",
    )
    .unwrap();
    let named = |name| ini.named(name).unwrap();
    let leaflets = |disabled_ms, radius| IniLeafletDrop {
        disabled_ms,
        radius,
    };
    assert_eq!(
        [
            named("Leaflets").leaflet_drop(),
            named("Blank").leaflet_drop(),
            named("Pulse").leaflet_drop()
        ],
        [
            Some(leaflets(20000.0, 110.0)),
            Some(leaflets(0.0, 60.0)),
            None
        ]
    );
    let rejects = RadiusAffects {
        allies: true,
        ..RadiusAffects::NONE
    };
    assert_eq!(
        [
            named("Pulse").emp(),
            named("Spark").emp(),
            named("Leaflets").emp()
        ],
        [
            Some(IniEmp {
                disabled_ms: 30000.0,
                fade_ms: 300.0,
                life_ms: 3000.0,
                radius: 10.0,
                rejects,
                spares_own_buildings: true,
            }),
            Some(IniEmp::default()),
            None
        ]
    );
    let module = |power: Option<&str>, paused, class| IniPowerModule {
        power: power.map(str::to_owned),
        paused,
        class,
    };
    let upgrade = |science: &str, amount| CashHackUpgrade {
        science: science.to_owned(),
        amount,
    };
    assert_eq!(
        named("China").power_modules(),
        [
            module(
                Some("Hack"),
                false,
                PowerFields::CashHack(IniCashHack {
                    amount: 1000,
                    upgrades: vec![upgrade("SCIENCE_Three", 4000), upgrade("SCIENCE_Two", 2000)],
                })
            ),
            module(None, false, PowerFields::CashHack(IniCashHack::default())),
            module(
                Some("Bounty"),
                false,
                PowerFields::CashBounty { share: 0.05 }
            ),
            module(None, false, PowerFields::CashBounty { share: 0.0 }),
            module(
                Some("Spy"),
                true,
                PowerFields::SpyVision {
                    base_ms: 30000.0,
                    bonus_ms: 10000.0,
                    most_ms: 0.0,
                }
            ),
        ]
    );
    let spies: Vec<_> = (named("China").upgrades().iter())
        .map(|module| (&module.effect, &*module.triggers))
        .collect();
    let hack = ["Upgrade_Hack".to_owned()];
    assert_eq!(
        spies,
        [
            (&UpgradeEffect::SpyVision(IniSpyVision::default()), &[][..]),
            (
                &UpgradeEffect::SpyVision(IniSpyVision {
                    needs_upgrade: true,
                    self_powered: true,
                    duration_ms: 20000.0,
                    interval_ms: 240000.0,
                    kinds: KindMask::of(ObjectKinds::of(&[ObjectKind::CommandCenter])),
                }),
                &hack[..]
            ),
        ]
    );
    assert_eq!(
        IniSpyVision::default().kinds,
        KindMask::of(ObjectKinds::EVERY)
    );
    assert_eq!(IniEmp::default().life_ms, 1.0 / game_frames::PER_MS);
    assert_eq!(IniEmp::default().radius, 200.0);
    assert_eq!(named("Bomber").fight().delivery, Some(500.0));
    assert_eq!(named("Glider").fight().delivery, Some(0.0));
    assert_eq!(named("Jet").fight().delivery, None);
    assert_eq!(
        [
            named("Bomb").aerodynamic_friction(),
            named("Dud").aerodynamic_friction()
        ],
        [1.0, 0.0]
    );
    let dies = |target_height, counts_structures, falling_only, delay_ms| IniHeightDie {
        target_height,
        counts_structures,
        falling_only,
        delay_ms,
    };
    assert_eq!(
        [
            named("Bomb").height_die(),
            named("Dud").height_die(),
            named("Jet").height_die()
        ],
        [
            Some(dies(50.0, true, true, 1000.0)),
            Some(dies(0.0, false, false, 0.0)),
            None
        ]
    );
    assert_eq!(
        build(&ini, "Field").parking,
        Some(IniParking {
            rows: 2,
            cols: 3,
            hangars: true,
            heal: 10.0,
            approach_height: 50.0,
        })
    );
    assert_eq!(
        ini.named("Jet").unwrap().fight().jet,
        Some(IniJet {
            takeoff_pause_ms: 500,
            idle_ms: 10_000,
            out_of_ammo_damage: 10.0 / 100.0,
            attack_set: IniLocomotorSet::Supersonic,
            attack_persist_ms: 100,
            home_set: IniLocomotorSet::Sluggish,
            sneaky_offset: -20.0,
            attackers_miss_ms: 2000,
        })
    );
    // A reskin keeps its base's, as its table sets none of them; a second `Prerequisites` block
    // starts the list again. A refund gives its value.
    ini.read(
        b"ObjectReskin CenterRed AmericaCommandCenter\n BuildCost = 1\n CommandSet = Other\nEnd\n\
          Object Twice\n Prerequisites\n  Object = A\n End\n Prerequisites\n  Object = B\n End\nEnd\n\
          Object Refunded\n RefundValue = 300\nEnd\n\
          Object Voiced\n VoiceSelect = RangerVoiceSelect\n VoiceMove = NONE\n VoiceCreated = Made\n\
           SoundAmbient = Hum\n SoundAmbientRubble = Hum\n SoundAmbientRubble = NoSound\n\
           SoundMoveLoop = NONE\n UnitSpecificSounds\n  VoiceCreate = Lost\n  Afterburner = Lost\n\
           End\n UnitSpecificSounds\n  VoiceCreate = RangerVoiceCreate\n  VoiceEnter = In\n\
           TurretMoveLoop = Turn\n End\nEnd\n\
          ObjectReskin VoicedRed Voiced\n VoiceSelect = Other\nEnd\n",
    )
    .unwrap();
    assert_eq!(build(&ini, "Refunded").refund, 300);
    // An object's voices, `NONE` none, and its unit-specific `VoiceCreate`; a reskin's table
    // sets none of them, so it keeps its base's.
    let voiced = IniVoices {
        select: Some("RangerVoiceSelect".to_owned()),
        walk: None,
        attack: None,
        created: Some("Made".to_owned()),
        create: Some("RangerVoiceCreate".to_owned()),
    };
    assert_eq!(*ini.named("Voiced").unwrap().voices(), voiced);
    assert_eq!(*ini.named("VoicedRed").unwrap().voices(), voiced);
    // Its sounds: `NoSound` clears a field, `NONE` names an event, and a second
    // `UnitSpecificSounds` block starts its sounds again.
    assert_eq!(
        *ini.named("Voiced").unwrap().sounds(),
        IniUnitSounds {
            ambient: [Some("Hum".to_owned()), None, None],
            rubble: None,
            move_start: [None, None],
            move_loop: [Some("NONE".to_owned()), None],
            turret: Some("Turn".to_owned()),
            afterburner: None,
        }
    );
    assert_eq!(
        build(&ini, "CenterRed"),
        build(&ini, "AmericaCommandCenter")
    );
    assert_eq!(build(&ini, "Twice").prerequisites, [line(&["B"])]);
    // A cost, a refund or a limit past an unsigned short, a laser's color of a channel past 255, and a
    // point that lacks a label, are refused.
    let fails = |text: &str| ObjectFiles::default().read(text.as_bytes()).unwrap_err();
    assert_eq!(
        fails("Object A\n Draw = W3DLaserDraw D\n  InnerColor = R:256 G:0 B:0\n End\nEnd\n"),
        IniError::Range { line: 3 }
    );
    assert_eq!(
        fails("Object A\n PlacementViewAngle = 1e40\nEnd\n"),
        IniError::Range { line: 2 }
    );
    for field in ["BuildCost", "RefundValue", "MaxSimultaneousOfType"] {
        assert_eq!(
            fails(&format!("Object A\n {field} = 65536\nEnd\n")),
            IniError::Range { line: 2 }
        );
    }
    assert_eq!(
        fails(
            "Object A\n Behavior = DefaultProductionExitUpdate M\n  UnitCreatePoint = 1 2 3\n End\nEnd\n"
        ),
        IniError::Coord { line: 3 }
    );
    // The files finished, each leaflet drop's object has its leaflets' area beside it.
    let areas = ini.finish();
    let area = |name| areas.named(name).map(|area: &IniObject| area.name.as_str());
    assert_eq!(
        [
            area("LeafletsLeaflets"),
            area("BlankLeaflets"),
            area("PulseLeaflets")
        ],
        [Some("LeafletsLeaflets"), Some("BlankLeaflets"), None]
    );
}

/// A shell, of its curve's fields, a life of its own, a death at its detonation, a neutron blast
/// and a field the import does not read, and a
/// tank whose AI module holds a turret and a second one, its `AltTurret`, after a module of a
/// block named `Turret` that is no AI's.
const FIGHTERS: &str = "Object Shell
  Behavior = DumbProjectileBehavior ModuleTag_01
    FirstHeight = 10
    SecondHeight = 2.5
    FirstPercentIndent = 50%
    SecondPercentIndent = 90%
    FlightPathAdjustDistPerSecond = 100
    MaxLifespan = 5000
    DetonateCallsKill = Yes
    TumbleRandomly = Yes
    GarrisonHitKillRequiredKindOf = INFANTRY HERO
    GarrisonHitKillForbiddenKindOf = NONE
    GarrisonHitKillCount = 10
  End
  Behavior = NeutronBlastBehavior ModuleTag_02
    BlastRadius = 70
    AffectAirborne = No
  End
End
Object Gun
  Behavior = SlowDeathBehavior ModuleTag_01
    Turret
      TurretTurnRate = 1
    End
  End
  Behavior = AIUpdateInterface ModuleTag_02
    Turret
      TurretTurnRate = 60
      ControlledWeaponSlots = PRIMARY TERTIARY
      AllowsPitch = Yes
      TurretPitchRate = 30
      FirePitch = 70
      MinPhysicalPitch = -20
      NaturalTurretPitch = 45
      TurretFireAngleSweep = TERTIARY 60
      TurretSweepSpeedModifier = TERTIARY 2.0
      TurretSweepSpeedModifier = PRIMARY 0.5
    End
    AltTurret
      TurretTurnRate = 90
      ControlledWeaponSlots = SECONDARY
    End
  End
End
Object Plain
  Behavior = DumbProjectileBehavior ModuleTag_01
  End
  Behavior = AIUpdateInterface ModuleTag_02
    Turret
    End
  End
End
";

#[test]
fn an_object_gives_combat_its_shells_curve_and_its_first_turret() {
    let mut ini = ObjectFiles::default();
    ini.read(FIGHTERS.as_bytes()).unwrap();
    let fight = |name: &str| ini.named(name).unwrap().fight().clone();
    // A percent is a fraction of 1: 50% is 0.5, and 90% is 90 ÷ 100 in the game's `f32`. Its
    // garrison kill takes riders of both kinds it requires, and `NONE` forbids none.
    assert_eq!(
        fight("Shell").shell,
        Some(IniShell {
            first_height: 10.0,
            second_height: 2.5,
            first_indent: 0.5,
            second_indent: 90.0 / 100.0,
            follow: 100.0,
            lifespan_ms: 5000,
            detonation_kills: true,
            garrison_kill: IniGarrisonKill {
                count: 10,
                required: KindMask::of(ObjectKinds::of(&[ObjectKind::Infantry, ObjectKind::Hero])),
                forbidden: KindMask::NONE,
            },
        })
    );
    // Its blast reaches 70 m, no airborne unit, and its allies, by default; the plain shell's
    // detonation destroys it, by default, and it sets off no blast.
    assert_eq!(
        ini.named("Shell").unwrap().neutron_blast(),
        Some(IniNeutronBlast {
            radius: 70.0,
            airborne: false,
            allies: true,
        })
    );
    assert!(!fight("Plain").shell.unwrap().detonation_kills);
    assert_eq!(ini.named("Plain").unwrap().neutron_blast(), None);
    // The AI module's first turret, of its slots, its pitch and its sweeps, each line of a slot
    // and its value: the tertiary slot's of 60° at twice its turn, the primary's of none at half,
    // the secondary's of none at its turn; the death module's block and the second turret are
    // none of it.
    let sweep = |deg, speed| IniTurretSweep { deg, speed };
    assert_eq!(
        fight("Gun").turret,
        Some(IniTurret {
            turn_rate: 60.0,
            slots: [true, false, true],
            allows_pitch: true,
            pitch: IniTurretPitch {
                rate: 30.0,
                fire: 70.0,
                least: -20.0,
                rest: 45.0,
            },
            sweeps: [sweep(0.0, 0.5), sweep(0.0, 1.0), sweep(60.0, 2.0)],
        })
    );
    assert_eq!(fight("Gun").shell, None);
    // Of no field, a shell lives 10 s on a straight curve, and a turret turns and pitches 0.01
    // radians a frame, 0.01 × 30 ÷ (π ÷ 180) a second, each step in `f32`: 0.3 ÷ 0.017453292 =
    // 17.188732147216797, of the bits 0x41898286, with no weapon; it does not pitch, its pitches
    // level.
    let plain = fight("Plain");
    assert_eq!(plain.shell, Some(IniShell::DEFAULT));
    assert_eq!(plain.shell.unwrap().lifespan_ms, 10_000);
    let turret = plain.turret.unwrap();
    assert_eq!(turret.slots, [false; 3]);
    assert_eq!(turret.turn_rate.to_bits(), 0x4189_8286);
    assert_eq!(turret.pitch.rate.to_bits(), 0x4189_8286);
    assert!(!turret.allows_pitch);
    assert_eq!(
        [turret.pitch.fire, turret.pitch.least, turret.pitch.rest],
        [0.0; 3]
    );
    // A slot the game does not name is refused at its line.
    let mut bad = ObjectFiles::default();
    let text = "Object A\n Behavior = AIUpdateInterface M\n  Turret\n   ControlledWeaponSlots = \
                FOURTH\n  End\n End\nEnd\n";
    assert_eq!(
        bad.read(text.as_bytes()),
        Err(IniError::WeaponSlot { line: 4 })
    );

    // Each set's conditions, by its kind's names: the ranger's first set is of the upgrade, its
    // second of none; the crusader's weapon sets of none and the crate's first level, its armor
    // sets of none and the upgrade.
    let fixture = ObjectIni::of(&[DEFAULT_OBJECTS, OBJECTS]);
    let object = |name: &str| fixture.named(name).unwrap();
    let of = |conditions: &[SetCondition]| SetConditions::of(conditions.iter().copied());
    let ranger = object("AmericaInfantryRanger").fight();
    assert_eq!(
        ranger.weapon_conditions(),
        [of(&[SetCondition::PlayerUpgrade]), SetConditions::NONE]
    );
    let crusader = object("AmericaTankCrusader").fight();
    assert_eq!(
        crusader.weapon_conditions(),
        [SetConditions::NONE, of(&[SetCondition::CrateUpgradeOne])]
    );
    assert_eq!(
        crusader.armor_conditions(),
        [SetConditions::NONE, of(&[SetCondition::PlayerUpgrade])]
    );
    // An armor set names a crate's level `CRATE_UPGRADE_ONE`, and refuses the weapon set's name.
    let armor_sets = |conditions: &str| {
        let text = format!("Object A\n ArmorSet\n  Conditions = {conditions}\n End\nEnd\n");
        let mut ini = ObjectFiles::default();
        ini.read(text.as_bytes())
            .map(|()| ini.named("A").unwrap().fight().armor_conditions())
    };
    assert_eq!(
        armor_sets("CRATE_UPGRADE_ONE SECOND_LIFE"),
        Ok(vec![of(&[
            SetCondition::CrateUpgradeOne,
            SetCondition::SecondLife
        ])])
    );
    assert_eq!(
        armor_sets("CRATEUPGRADE_ONE"),
        Err(IniError::NotListed { line: 3 })
    );
    // A horde's `Action` is `HORDE`, of either case, the one the release game knows; another is
    // no value the module takes.
    let horde = |action: &str| {
        let text = format!(
            "Object A\n  Behavior = HordeUpdate ModuleTag_01\n    Count = 5\n    \
             Action = {action}\n  End\nEnd\n"
        );
        let mut ini = ObjectFiles::default();
        ini.read(text.as_bytes())
            .map(|()| ini.named("A").unwrap().horde().map(|horde| horde.count))
    };
    assert_eq!(horde("horde"), Ok(Some(5)));
    assert_eq!(horde("HORDE_FIXED"), Err(IniError::NotListed { line: 4 }));
    // An object of an AI module answers by itself, whatever else reads the module's fields: a
    // gatherer's, a hacker's and a Chinook's, which supply reads, a dozer's, which the repair
    // reads, a jet's, and one of no fields of its own. A missile's module is no such module, and an object may have none.
    let classes = [
        "SupplyTruckAIUpdate",
        "WorkerAIUpdate",
        "DozerAIUpdate",
        "ChinookAIUpdate",
        "HackInternetAIUpdate",
        "JetAIUpdate",
        "AIUpdateInterface",
        "MissileAIUpdate",
        "PhysicsBehavior",
    ];
    let ai = classes.map(|class| {
        let mut ini = ObjectFiles::default();
        let text = format!("Object A\n Behavior = {class} M\n End\nEnd\n");
        ini.read(text.as_bytes()).unwrap();
        let object = ini.named("A").unwrap();
        let supply = object.supply();
        (
            object.fight().ai,
            supply.gatherer.is_some(),
            supply.hacker.is_some(),
        )
    });
    assert_eq!(
        ai,
        [
            (true, true, false),
            (true, true, false),
            (true, false, false),
            (true, true, false),
            (true, false, true),
            (true, false, false),
            (true, false, false),
            (false, false, false),
            (false, false, false),
        ]
    );
    // Each upgrade module in its order, of its triggers, conflicts and effect; any other class
    // of the name's ending by its name.
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|&name| name.to_owned())
            .collect::<Vec<_>>()
    };
    let module = |effect, triggers: &[&str], all, conflicts: &[&str]| IniUpgradeModule {
        effect,
        triggers: names(triggers),
        conflicts: names(conflicts),
        removes: Vec::new(),
        all,
    };
    let armor = "Upgrade_AmericaCompositeArmor";
    let life = |add, change| UpgradeEffect::MaxHealth { add, change };
    assert_eq!(
        object("AmericaTankCrusader").upgrades(),
        [
            module(UpgradeEffect::Armor, &[armor], false, &[]),
            module(
                life(100.0, HealthChange::AddCurrentToo),
                &[armor],
                false,
                &[]
            ),
            module(
                life(50.0, HealthChange::PreserveRatio),
                &[armor],
                false,
                &[]
            ),
            module(UpgradeEffect::LocomotorSet, &[armor], false, &[]),
        ]
    );
    let flash = "Upgrade_AmericaRangerFlashBang";
    assert_eq!(
        object("AmericaInfantryRanger").upgrades(),
        [
            module(UpgradeEffect::WeaponSet, &[flash], false, &[]),
            module(
                UpgradeEffect::WeaponBonus,
                &[flash, armor],
                true,
                &["Upgrade_AmericaBarracksWalls", "Upgrade_Unknown"]
            ),
            module(UpgradeEffect::Armor, &["Upgrade_Lost"], false, &[]),
        ]
    );
    // A command set's upgrade of the set it names, and of another set it names besides, the
    // upgrades it removes as its last line gives them; a replace of the object it names.
    let mut sets = ObjectFiles::default();
    sets.read(
        b"Object A
 Behavior = CommandSetUpgrade M1
  TriggeredBy = Upgrade_B
  CommandSet = BunkerSet
  RemovesUpgrades = Upgrade_Lost
  RemovesUpgrades = Upgrade_B Upgrade_C
 End
 Behavior = CommandSetUpgrade M2
  TriggeredBy = Upgrade_C
  CommandSet = OtherSet
  CommandSetAlt = AltSet
 End
 Behavior = CommandSetUpgrade M3
 End
 Behavior = ReplaceObjectUpgrade M4
  ReplaceObject = RealA
 End
End
",
    )
    .unwrap();
    let set = |set: Option<&str>, alt: Option<&str>| UpgradeEffect::CommandSet {
        set: set.map(str::to_owned),
        alt: alt.map(str::to_owned),
    };
    assert_eq!(
        sets.named("A").unwrap().upgrades(),
        [
            IniUpgradeModule {
                removes: names(&["Upgrade_B", "Upgrade_C"]),
                ..module(set(Some("BunkerSet"), None), &["Upgrade_B"], false, &[])
            },
            module(
                set(Some("OtherSet"), Some("AltSet")),
                &["Upgrade_C"],
                false,
                &[]
            ),
            module(set(None, None), &[], false, &[]),
            module(
                UpgradeEffect::ReplaceObject {
                    object: Some("RealA".to_owned())
                },
                &[],
                false,
                &[]
            ),
        ]
    );
    let text = "Object A\n Behavior = MaxHealthUpgrade M\n  ChangeType = HALF\n End\nEnd\n";
    assert_eq!(
        ObjectFiles::default().read(text.as_bytes()),
        Err(IniError::NotListed { line: 3 })
    );
}

#[test]
fn an_object_keeps_the_slow_death_a_normal_death_most_likely_takes() {
    // A crush's death, one of a status, one of 20 kept 1500 ms and one of 20 kept 3000 ms: the
    // two of 20 apply, the first of the tie; the veteran's alone applies to no regular unit.
    let deaths = |modules: &str| {
        let text = format!("Object A\n{modules}End\n");
        let mut files = ObjectFiles::default();
        files.read(text.as_bytes()).map(|()| {
            let object = files.objects().next().unwrap();
            object
                .slow_death()
                .map(|death| (death.delay_ms, death.weight))
        })
    };
    let module = |fields: &str| format!("  Behavior = SlowDeathBehavior M\n{fields}  End\n");
    let crushed = module("    DeathTypes = NONE +CRUSHED\n    DestructionDelay = 9000\n");
    let held = module("    RequiredStatus = SOLD\n    DestructionDelay = 8000\n");
    let first = module("    ProbabilityModifier = 20\n    DestructionDelay = 1500\n");
    let second = module("    ProbabilityModifier = 20\n    DestructionDelay = 3000\n");
    let modules = [crushed, held, first, second].concat();
    assert_eq!(deaths(&modules), Ok(Some((1500.0, 20))));
    // Of the default weight, 10, every death; a later line of death types replaces the one
    // before; none of a veteran's alone.
    assert_eq!(deaths(&module("")), Ok(Some((0.0, 10))));
    let again = module("    DeathTypes = NONE\n    DeathTypes = ALL -LASERED\n");
    assert_eq!(deaths(&again), Ok(Some((0.0, 10))));
    let veteran = module("    VeterancyLevels = NONE +VETERAN\n");
    assert_eq!(deaths(&veteran), Ok(None));
    assert_eq!(deaths(""), Ok(None));
    // A death of no name, a name with no sign, or a phase of no name fails at its line, and a
    // phase's line of no list too.
    for wrong in [
        "DeathTypes = ALL -MELTED",
        "DeathTypes = NORMAL",
        "FX = MIDDLE FX_Blast",
    ] {
        let text = module(&format!("    {wrong}\n"));
        assert_eq!(
            deaths(&text),
            Err(IniError::NotListed { line: 3 }),
            "{wrong}"
        );
    }
    assert_eq!(
        deaths(&module("    OCL = FINAL\n")),
        Err(IniError::NoValue { line: 3 })
    );

    // An object's ways are its slow deaths of every level each of whose required statuses a tag
    // says, a status of a sale none; its dies its `FXListDie`s of a list, its instant deaths but
    // one of a level or of a death an earlier one takes, and its creation deaths of a list, of
    // each kind in its order.
    let read = |modules: &str| {
        let text = format!("Object A\n{modules}End\n");
        let mut files = ObjectFiles::default();
        files.read(text.as_bytes()).unwrap();
        files.finish()
    };
    let fx = |fields: &str| format!("  Behavior = FXListDie M\n{fields}  End\n");
    let instant = |fields: &str| format!("  Behavior = InstantDeathBehavior I\n{fields}  End\n");
    let create = |fields: &str| format!("  Behavior = CreateObjectDie C\n{fields}  End\n");
    let modules = [
        fx("    DeathTypes = NONE +CRUSHED\n    DeathFX = FX_Crush\n"),
        fx("    DeathFX = NONE\n"),
        create("    CreationList = OCL_A\n"),
        create(""),
        instant("    FX = FX_X\n    VeterancyLevels = NONE +ELITE\n"),
        instant("    FX = FX_A FX_B\n    FX = FX_C\n    OCL = OCL_B\n    Weapon = W\n"),
        instant("    DeathTypes = NONE +BURNED\n"),
        module("    RequiredStatus = SOLD\n"),
        module(""),
        module("    VeterancyLevels = ALL -REGULAR\n"),
        module("    ModifierBonusPerOverkillPercent = 20%\n    DestructionDelayVariance = 300\n"),
    ]
    .concat();
    let objects = read(&modules);
    let object = objects.objects().next().unwrap();
    let dies: Vec<Result<String, DieLeft>> = (object.dies())
        .map(|die| {
            die.map(|die| match die {
                IniDie::Effect(death) => death.effect.clone().unwrap(),
                IniDie::Instant(death) => {
                    let names = [&*death.effects, &death.objects, &death.weapons].concat();
                    names.join(" ")
                }
                IniDie::Create(die) => die.list.clone().unwrap(),
            })
        })
        .collect();
    let named = |text: &str| Ok(text.to_owned());
    assert_eq!(
        dies,
        [
            named("FX_Crush"),
            Err(DieLeft::Level),
            named("FX_A FX_B FX_C OCL_B W"),
            Err(DieLeft::Overlap),
            named("OCL_A"),
        ]
    );
    let taken: Vec<Result<(), DieLeft>> = object
        .slow_deaths()
        .map(|death| object.takes_way(death))
        .collect();
    assert_eq!(
        taken,
        [Err(DieLeft::Status), Ok(()), Err(DieLeft::Level), Ok(())]
    );
    let ways: Vec<[f32; 2]> = (object.death_ways())
        .map(|way| match way {
            IniWay::Slow(death) => [death.overkill_percent, death.delay_variance_ms],
            IniWay::Collapse => panic!("a slow death's way"),
        })
        .collect();
    assert_eq!(ways, [[0.0, 0.0], [20.0, 300.0]]);
    // A building that collapses of no slow death takes its collapse's way; of one, its slow
    // death's.
    let collapse = "  Behavior = StructureCollapseUpdate C\n  End\n";
    let objects = read(collapse);
    let ways: Vec<IniWay<'_>> = objects.objects().next().unwrap().death_ways().collect();
    assert_eq!(ways, [IniWay::Collapse]);
    let objects = read(&[collapse, &module("")].concat());
    let object = objects.objects().next().unwrap();
    assert!(matches!(
        object.death_ways().collect::<Vec<_>>()[..],
        [IniWay::Slow(_)]
    ));

    // What its die modules leave of an object: one of none goes by the default `DestroyDie`, as
    // one of modules of no die interface; one of any other stays, unless one drops, fells or
    // destroys it, whatever their order.
    let end = |classes: &[&str]| {
        let module = |class: &&str| format!("  Behavior = {class} M\n  End\n");
        let modules: String = classes.iter().map(module).collect();
        read(&modules).objects().next().unwrap().die_end()
    };
    assert_eq!(end(&[]), DieEnd::Unsaid);
    assert_eq!(
        end(&["PhysicsBehavior", "AutoHealBehavior"]),
        DieEnd::Unsaid
    );
    for class in [
        "BridgeBehavior",
        "FXListDie",
        "GarrisonContain",
        "keepobjectdie",
        "TechBuildingBehavior",
    ] {
        assert_eq!(end(&[class]), DieEnd::Stays, "{class}");
        assert_eq!(end(&[class, "StructureToppleUpdate"]), DieEnd::Falls);
        assert_eq!(end(&["StructureCollapseUpdate", class]), DieEnd::Falls);
        assert_eq!(end(&["DestroyDie", class]), DieEnd::Destroyed, "{class}");
    }
    for class in [
        "InstantDeathBehavior",
        "JetSlowDeathBehavior",
        "SlowDeathBehavior",
    ] {
        let classes = ["GarrisonContain", "StructureCollapseUpdate", class];
        assert_eq!(end(&classes), DieEnd::Destroyed, "{class}");
    }
}

#[test]
fn an_object_s_radar_priority_is_its_own_or_a_structure_s_for_a_garrison_or_a_capture() {
    let ini = ObjectIni::of(&["Object Tank
  RadarPriority = UNIT
End
Object Tree
  RadarPriority = NOT_ON_RADAR
End
Object Spy
  RadarPriority = LOCAL_UNIT_ONLY
End
Object House
  Behavior = GarrisonContain ModuleTag_01
  End
End
Object Derrick
  KindOf = CAPTURABLE
End
Object Rock
End
"]);
    let priority = |name: &str| ini.named(name).unwrap().radar_priority();
    assert_eq!(
        ["Tank", "Tree", "Spy", "House", "Derrick", "Rock"].map(priority),
        [
            RadarPriority::Shown,
            RadarPriority::NotOnRadar,
            RadarPriority::LocalUnitOnly,
            RadarPriority::Shown,
            RadarPriority::Shown,
            RadarPriority::Unset
        ]
    );
    // A name `RadarPriorityNames` does not list is refused, as the game refuses it.
    let text = "Object A\n  RadarPriority = BOGUS\nEnd\n";
    assert_eq!(
        ObjectFiles::default().read(text.as_bytes()),
        Err(IniError::NotListed { line: 2 })
    );
}

#[test]
fn an_object_s_veterancy_reads_four_values_a_list_and_its_reskin_keeps_its_base_s() {
    let mut ini = ObjectFiles::default();
    ini.read(
        b"Object Tank\n  ExperienceValue = 100 100 200 400 ; each level\n  \
          ExperienceRequired = 0 200 300 600\n  IsTrainable = Yes\n  \
          Behavior = VeterancyGainCreate ModuleTag_01\n    StartingLevel = VETERAN\n  End\n  \
          Behavior = VeterancyGainCreate ModuleTag_02\n    StartingLevel = elite\n    \
          ScienceRequired = SCIENCE_Training\n  End\nEnd\n\
          ObjectReskin TankRed Tank\n  ExperienceValue = 1 1 1 1\nEnd\n\
          Object Rock\nEnd\n",
    )
    .unwrap();
    let experience = |name: &str| ini.named(name).unwrap().experience().clone();
    // A start always at veteran, 1, and one at elite, 2, by its science.
    let start = |level, science: Option<&str>| IniStart {
        level,
        science: science.map(str::to_owned),
    };
    let tank = IniExperience {
        values: [100, 100, 200, 400],
        required: [0, 200, 300, 600],
        trainable: true,
        starts: vec![start(1, None), start(2, Some("SCIENCE_Training"))],
    };
    assert_eq!(experience("Tank"), tank);
    assert_eq!(experience("TankRed"), tank);
    assert_eq!(experience("Rock"), IniExperience::default());
    // A level of no veterancy's name is refused.
    let wrong = b"Object A
 Behavior = VeterancyGainCreate M
  StartingLevel = Hero
 End
End
";
    assert_eq!(
        ObjectFiles::default().read(wrong),
        Err(IniError::NotListed { line: 3 })
    );
    // `parseIntList` reads four, and refuses a list of three.
    let short = ObjectFiles::default().read(b"Object A\n ExperienceValue = 1 2 3\nEnd\n");
    assert_eq!(short, Err(IniError::NoValue { line: 2 }));
}

#[test]
fn crate_templates_and_crate_modules_read_as_the_crate_system_reads_them() {
    let mut ini = ObjectFiles::default();
    ini.read(
        b"Object Technical\n  KindOf = VEHICLE SALVAGER WEAPON_SALVAGER\n  \
          Behavior = CreateCrateDie ModuleTag_01\n    CrateData = SalvageCrateData\n  End\n  \
          Behavior = CreateCrateDie ModuleTag_02\n    CrateData = A\n    CrateData = B\n    \
          DeathTypes = ALL -CRUSHED\n  End\nEnd\n",
    )
    .unwrap();
    ini.read(
        b"CrateData SalvageCrateData\n  CreationChance = 1.0\n  KilledByType = SALVAGER\n  \
          KillerScience = SCIENCE_GLA\n  CrateObject = SalvageCrate 1.0\nEnd\n\
          CrateData Tank\n  VeterancyLevel = ELITE\n  CrateObject = Money .75\n  \
          CrateObject = Level .25\n  OwnedByMaker = Yes\nEnd\n\
          Object SalvageCrate\n  KindOf = PARACHUTABLE SELECTABLE\n  \
          Behavior = SalvageCrateCollide ModuleTag_02\n    ForbiddenKindOf = PROJECTILE\n    \
          PickupScience = SCIENCE_GLA\n    WeaponChance = 100%\n    LevelChance = 25%\n    \
          MinMoney = 25\n    MaxMoney = 75\n  End\n  \
          Behavior = DeletionUpdate ModuleTag_03\n    MinLifetime = 30000\n    \
          MaxLifetime = 35000\n  End\nEnd\n\
          Object Money\n  Behavior = MoneyCrateCollide M\n    MoneyProvided = 1000\n    \
          UpgradedBoost = UpgradeType:Upgrade_AmericaSupplyLines Boost:25\n    \
          BuildingPickup = Yes\n  End\nEnd\n\
          Object Level\n  Behavior = VeterancyCrateCollide M\n    EffectRange = 100\n    \
          IsPilot = Yes\n  End\nEnd\n\
          Object Bare\n  Behavior = SalvageCrateCollide M\n  End\nEnd\n\
          Object Units\n  Behavior = UnitCrateCollide M\n    RequiredKindOf = INFANTRY\n    \
          UnitCount = 2\n    UnitName = Crusader\n    HumanOnly = Yes\n  End\nEnd\n",
    )
    .unwrap();
    let ini = ini.finish();
    // The technical's two deaths, the second of a die filter the import does not read.
    let technical = ini.named("Technical").unwrap();
    let die = |templates: &[&str], filtered| IniCrateDie {
        templates: templates.iter().map(|name| (*name).to_owned()).collect(),
        filtered,
    };
    assert_eq!(
        technical.crate_dies(),
        [die(&["SalvageCrateData"], false), die(&["A", "B"], true)]
    );
    assert!(technical.crate_collides().is_empty());
    assert_eq!(technical.deletion_ms(), None);
    // The templates, a level of elite 2, a chance of 0 by default and of 1 given.
    let kinds = |kinds: &[ObjectKind]| KindMask::of(ObjectKinds::of(kinds));
    let choice = |name: &str, chance| CrateChoice {
        name: name.to_owned(),
        chance,
    };
    assert_eq!(
        ini.crate_template("SalvageCrateData"),
        Some(&IniCrateTemplate {
            chance: 1.0,
            level: None,
            killed_by: kinds(&[ObjectKind::Salvager]),
            killer_science: Some("SCIENCE_GLA".to_owned()),
            crates: vec![choice("SalvageCrate", 1.0)],
            owned_by_maker: false,
        })
    );
    assert_eq!(
        ini.crate_template("Tank"),
        Some(&IniCrateTemplate {
            chance: 0.0,
            level: Some(2),
            killed_by: KindMask::default(),
            killer_science: None,
            crates: vec![choice("Money", 0.75), choice("Level", 0.25)],
            owned_by_maker: true,
        })
    );
    assert_eq!(ini.crate_template("salvagecratedata"), None);
    // Each crate's module: its percents over 100; a salvage of none, a weapon's chance of 1, a
    // level's of 0.25, and 25 to 75 money.
    let collide = |name: &str| ini.named(name).unwrap().crate_collides().to_vec();
    let salvage = IniCrateCollide {
        forbidden: kinds(&[ObjectKind::Projectile]),
        science: Some("SCIENCE_GLA".to_owned()),
        gift: CrateGift::Salvage {
            weapon_chance: 1.0,
            level_chance: 0.25,
            money: [25, 75],
        },
        ..IniCrateCollide::new(CrateClass::Salvage)
    };
    assert_eq!(collide("SalvageCrate"), [salvage]);
    let bare = IniCrateCollide::new(CrateClass::Salvage);
    assert_eq!(
        bare.gift,
        CrateGift::Salvage {
            weapon_chance: 1.0,
            level_chance: 0.25,
            money: [25, 75],
        }
    );
    assert_eq!(collide("Bare"), [bare]);
    assert_eq!(
        ini.named("SalvageCrate").unwrap().deletion_ms(),
        Some([30000.0, 35000.0])
    );
    let money = IniCrateCollide {
        building_pickup: true,
        gift: CrateGift::Money {
            provided: 1000,
            boosted: true,
        },
        ..IniCrateCollide::new(CrateClass::Money)
    };
    assert_eq!(collide("Money"), [money]);
    let level = IniCrateCollide {
        gift: CrateGift::Veterancy {
            range: 100,
            adds_owner: false,
            pilot: true,
        },
        ..IniCrateCollide::new(CrateClass::Veterancy)
    };
    assert_eq!(collide("Level"), [level]);
    let units = IniCrateCollide {
        required: kinds(&[ObjectKind::Infantry]),
        human_only: true,
        gift: CrateGift::Unit {
            count: 2,
            name: Some("Crusader".to_owned()),
        },
        ..IniCrateCollide::new(CrateClass::Unit)
    };
    assert_eq!(collide("Units"), [units]);
    // A second template of a name is refused, as is a field no template has and a block the
    // file ends inside.
    let mut twice = ObjectFiles::default();
    twice.read(b"CrateData A\nEnd\n").unwrap();
    assert_eq!(
        twice.read(b"CrateData A\nEnd\n"),
        Err(IniError::Redefined { line: 1 })
    );
    let read = |text: &str| ObjectFiles::default().read(text.as_bytes());
    assert_eq!(
        read("CrateData A\n  Chance = 1\nEnd\n"),
        Err(IniError::NotListed { line: 2 })
    );
    assert_eq!(read("CrateData A\n"), Err(IniError::Unclosed));
    assert_eq!(read("CrateData\nEnd\n"), Err(IniError::NoName { line: 1 }));
}

#[test]
fn a_building_leaves_a_hole_of_its_body_that_rebuilds_it() {
    // A hole of a worker it makes 20,000 ms after it spawns and a heal of 0.5 % of its most life
    // a second, and its reskin, which a barracks leaves of 500 life; a narrowed module, of a hole
    // of no object, no transfer and no crushing, which a `SOLD` it requires narrows and an
    // `ExemptStatus` of none does not; a hole of the module's defaults; and an object of neither.
    let mut ini = ObjectFiles::default();
    ini.read(
        b"Object Hole\n KindOf = STRUCTURE REBUILD_HOLE\n Body = StructureBody B\n  \
          MaxHealth = 9999999.9\n  InitialHealth = 9999999.9\n End\n \
          Behavior = RebuildHoleBehavior R\n  WorkerObjectName = Worker\n  \
          WorkerRespawnDelay = 20000\n  HoleHealthRegen%PerSecond = 0.5%\n End\n \
          Geometry = CYLINDER\n GeometryMajorRadius = 25.0\nEnd\n\
          ObjectReskin HoleBarracks Hole\nEnd\n\
          Object Barracks\n Behavior = RebuildHoleExposeDie E\n  HoleName = HoleBarracks\n  \
          HoleMaxHealth = 500.0\n End\n Geometry = BOX\n GeometryMajorRadius = 12\n \
          GeometryMinorRadius = 9\n GeometryHeight = 40\nEnd\n\
          Object Narrow\n Behavior = RebuildHoleExposeDie E\n  HoleName = Missing\n  \
          HoleMaxHealth = 10\n  TransferAttackers = No\n  DeathTypes = ALL -CRUSHED\n  \
          ExemptStatus = NONE\n  RequiredStatus = SOLD\n End\nEnd\n\
          Object Spared\n Behavior = RebuildHoleExposeDie E\n  ExemptStatus = NONE\n End\nEnd\n\
          Object Bare\n Behavior = RebuildHoleBehavior R\n End\nEnd\n\
          Object Plain\nEnd\n",
    )
    .unwrap();
    let named = |name| ini.named(name).unwrap();
    let rebuild = IniRebuildHole {
        worker: Some("Worker".to_owned()),
        worker_delay_ms: 20_000.0,
        regen_share: 0.005,
    };
    assert_eq!(named("Hole").rebuild_hole(), Some(&rebuild));
    assert_eq!(named("HoleBarracks").rebuild_hole(), Some(&rebuild));
    assert_eq!(
        named("Bare").rebuild_hole(),
        Some(&IniRebuildHole {
            worker: None,
            worker_delay_ms: 0.0,
            regen_share: 0.1,
        })
    );
    assert_eq!(named("Plain").rebuild_hole(), None);
    let barracks = IniHoleExpose {
        hole: Some("HoleBarracks".to_owned()),
        life: 500.0,
        transfers: true,
        deaths: DeathTypes::ALL,
        narrowed: false,
    };
    assert_eq!(named("Barracks").hole_expose(), Some(&barracks));
    let narrow = named("Narrow").hole_expose().unwrap();
    assert_eq!(
        (
            narrow.hole.as_deref(),
            narrow.life,
            narrow.transfers,
            narrow.narrowed
        ),
        (Some("Missing"), 10.0, false, true)
    );
    let deaths: Vec<DeathType> = narrow.deaths.iter().collect();
    let kept: Vec<DeathType> = (DeathType::ALL.into_iter())
        .filter(|&death| death != DeathType::Crushed)
        .collect();
    assert_eq!(deaths, kept);
    assert_eq!(
        named("Spared").hole_expose(),
        Some(&IniHoleExpose::default())
    );
    assert_eq!(named("Plain").hole_expose(), None);
    // Finished, the barracks' hole is the reskin's, of its kinds and its rebuild, of the barracks'
    // box and of 500 life, most and first, where the reskin's is 9,999,999.9, which an `f32`
    // holds as 10,000,000; a hole of no object, and a module of no hole, leave none.
    let ini = ini.finish();
    let hole = ini.named("Barracks_Hole").unwrap();
    let base = ini.named("HoleBarracks").unwrap();
    assert_eq!(hole.geometry(), ini.named("Barracks").unwrap().geometry());
    assert_ne!(hole.geometry(), base.geometry());
    let body = hole.living_body().unwrap();
    assert_eq!((body.max, body.initial), (500.0, 500.0));
    assert_eq!(base.living_body().unwrap().max, 10_000_000.0);
    assert_eq!(hole.kinds(), base.kinds());
    assert_eq!(hole.rebuild_hole(), Some(&rebuild));
    assert_eq!(hole.hole_expose(), None);
    for leaves in ["Narrow", "Spared", "Plain"] {
        assert!(
            ini.named(&IniHoleExpose::hole_of(leaves)).is_none(),
            "{leaves}"
        );
    }
}

#[test]
fn a_steering_update_reads_its_hold_and_an_object_of_none_has_none() {
    let objects = ObjectIni::of(&[
        "Object Bike\n  Behavior = AnimationSteeringUpdate M1\n    MinTransitionTime = 300\n  \
         End\nEnd\nObject Bare\n  Behavior = AnimationSteeringUpdate M1\n  End\nEnd\n\
         Object Tank\nEnd\n",
    ]);
    let steering = |name| objects.named(name).unwrap().steering();
    assert_eq!(
        [steering("Bike"), steering("Bare"), steering("Tank")],
        [
            Some(IniSteering {
                transition_ms: 300.0
            }),
            Some(IniSteering { transition_ms: 0.0 }),
            None,
        ]
    );
}

#[test]
fn a_radius_decal_shows_the_decal_its_powers_attack_orders() {
    // The storm's power orders a list of one attack of a decal of radius 200: of a
    // `RadiusDecalUpdate`, its decal; of none, as the bare storm, none. An attack of no texture
    // or of no radius shows none either.
    let mut lists = CreationListIni::default();
    let attack = |name: &str, radius: &str, texture: &str| {
        format!(
            "ObjectCreationList {name}\n Attack\n  DeliveryDecalRadius = {radius}\n  DeliveryDecal\n{texture}  End\n End\nEnd\n"
        )
    };
    let storm = "   Texture = Storm\n";
    let text = [
        attack("OCL_Storm", "200", storm),
        attack("OCL_Blank", "200", ""),
        attack("OCL_Point", "0", storm),
    ]
    .concat();
    lists.read(text.as_bytes()).unwrap();
    let object = |name: &str, list: &str, decal: &str| {
        format!(
            "Object {name}\n Behavior = OCLSpecialPower M1\n  SpecialPowerTemplate = Storm\n  OCL = {list}\n End\n{decal}End\n"
        )
    };
    let decal = " Behavior = RadiusDecalUpdate M2\n End\n";
    let text = [
        object("Storm", "OCL_Storm", decal),
        object("BareStorm", "OCL_Storm", ""),
        object("Blank", "OCL_Blank", decal),
        object("Point", "OCL_Point", decal),
    ]
    .concat();
    let mut ini = ObjectFiles::default();
    ini.read(text.as_bytes()).unwrap();
    let shown = |name: &str| {
        let attack = ini.named(name).unwrap().attack_decal(&lists)?;
        Some((attack.decal.texture.clone(), attack.decal_radius))
    };
    assert_eq!(shown("Storm"), Some(("Storm".to_owned(), 200.0)));
    assert_eq!(shown("BareStorm"), None);
    assert_eq!(shown("Blank"), None);
    assert_eq!(shown("Point"), None);
}
