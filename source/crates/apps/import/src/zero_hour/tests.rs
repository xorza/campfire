use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use bevy_math::UVec2;
use campfire_actions::{
    ActionData, ActionKeys, ActionRange, ActionsData, RangeField, SlotKinds, Targeting,
    TypeSlotsData,
};
use campfire_client_files::{
    ActionLook, AnimationMode, Axle, BarrelFlash, ClientModel, ClientUnit, ClientUnitsFields,
    ClipRounds, ColorsFile, ConditionTest, FireBarrel, FireBone, Key, LookDraw, LookShown,
    LookState, LookTransition, LookVariation, ModelScale, ModelTop, NodeUpgrade, ObjectLook,
    PanelButton, PanelCommand, PanelPlace, PlayerColors, PlayerSetting, Press, Ridden,
    StateAnimation, StateBone, StateClip, StatePlay, StateSystem, SwayFrame, SystemBones, Tire,
    TireLook, WheelSide,
};
use campfire_client_files::{
    ButtonProgress, CameraFile, Chord, ClientUnits, EndFile, HitMark, HudFile, IdleWorkers,
    KeyModifiers, KeysFile, LayoutFile, PanelPlaces, PerkPage, PerkPlace, PerksFile, PlaceOrder,
    RadarShown, ShellFile, ShownBars,
};
use campfire_codec::Toml;
use campfire_combat::{
    ArmorShare, AttackData, BarrelData, BonusData, ClipData, ClipRefill, CombatData, DeathWayData,
    ModeCombatData, OnDeathData, PitchData, ScatterData, SplashData, TurretData, UnitOffset,
    WeaponValue,
};
use campfire_common::DeclaredName;
use campfire_math::{Num, Rounding};
use campfire_mode::{ChoiceData, ListEntry, ModeParam, Offers, OptionData, RelationData};
use campfire_navigation::ModeNavigationData;
use campfire_orders::AcquireData;
use campfire_package::{LoadProblem, ModePackages};
use campfire_package_disk::PackageDir;
use campfire_package_format::ContentHash;
use campfire_production::{
    BuildData, BuildStart, ConstructData, DoorsData, FramePoint, ProductionData, RequiredUnit,
    RequiresData, ResearchData, ResearchHolder, TrainData,
};
use campfire_projectiles::{ProjectileData, ProjectileDeliveryData};
use campfire_sim::Capability;
use campfire_stats::{
    ModeStatsData, ModifierData, ModifiersData, StatOp, StatsData, TypePoolsData, UpgradeData,
    UpgradesData,
};
use campfire_store::internals::PinnedFile;
use campfire_store::internals::TestDir;
use campfire_store::{DirEntries, InputFile, PathError, ReadError};
use campfire_units::TypeTagsData;
use campfire_values::Speed;
use campfire_values::{
    FilterData, Number, Ranked, Relation, RelationSet, Scalar, Share, Stat, TagFilterData, TextId,
};

use super::*;
use crate::texture::samples::ktx2;
use crate::zero_hour::error::{NameClash, NameError, NameSpace, VersionDifference};
use crate::zero_hour::format::big::big_archive::samples::big;
use crate::zero_hour::format::csf::string_table::StringTable;
use crate::zero_hour::format::csf::string_table::samples::strings;
use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;
use crate::zero_hour::format::ini::armor_ini::samples::ARMORS;
use crate::zero_hour::format::ini::command_button_ini::samples::COMMAND_BUTTONS;
use crate::zero_hour::format::ini::command_set_ini::samples::COMMAND_SETS;
use crate::zero_hour::format::ini::death_type::DeathType;
use crate::zero_hour::format::ini::game_data_ini::GameDataIni;
use crate::zero_hour::format::ini::game_data_ini::TerrainDraw;
use crate::zero_hour::format::ini::locomotor_ini::samples::LOCOMOTORS;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::ini::object_ini::samples::{DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS};
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::ini::upgrade_ini::samples::UPGRADES;
use crate::zero_hour::format::ini::water_ini::WaterTransparency;
use crate::zero_hour::format::ini::weapon_ini::samples::WEAPONS;
use crate::zero_hour::format::map::map_file::ZeroHourMap;
use crate::zero_hour::format::map::map_file::samples::map;
use crate::zero_hour::install::samples::{
    FixtureInstall, FixtureMap, fixture, fixture_of, packed_map,
};
use crate::zero_hour::looks::animation_import::ConvertedAnimation;
use crate::zero_hour::looks::breeze::Breeze;
use crate::zero_hour::looks::look_flags::FlagCondition;
use crate::zero_hour::looks::look_flags::LookFlags;
use crate::zero_hour::looks::looks_import::LooksImport;
use crate::zero_hour::looks::model_assets::ModelAssets;
use crate::zero_hour::looks::model_import::{Converted, ModelImport};
use crate::zero_hour::looks::object_flight::samples::shell_projectile;
use crate::zero_hour::loss::animation_drop_cause::AnimationDropCause;
use crate::zero_hour::loss::bone_drop_cause::BoneDropCause;
use crate::zero_hour::loss::button_drop_cause::ButtonDropCause;
use crate::zero_hour::loss::dropped::Dropped;
use crate::zero_hour::loss::dropped_roads::DroppedRoads;
use crate::zero_hour::loss::dropped_states::DroppedStates;
use crate::zero_hour::loss::effect_drop_cause::EffectDropCause;
use crate::zero_hour::loss::loss_log::LossLog;
use crate::zero_hour::loss::road_drop_cause::RoadDropCause;
use crate::zero_hour::loss::skipped_model::SkipReason;
use crate::zero_hour::loss::skipped_model::SkippedModel;
use crate::zero_hour::loss::state_drop_cause::StateDropCause;
use crate::zero_hour::loss::upgrade_drop_cause::UpgradeDropCause;
use crate::zero_hour::loss::weapon_drop_cause::WeaponDropCause;
use crate::zero_hour::map::bridge_models::BridgeModels;
use crate::zero_hour::map::map_import::{MapImport, MapSources};
use crate::zero_hour::map::map_roads::MapRoads;
use crate::zero_hour::map::terrain_atlas::PackageTexture;
use crate::zero_hour::rules::rules_names::RulesNames;
use crate::zero_hour::rules::type_name::TypeName;
use crate::zero_hour::samples::{declared, every_rate};
use crate::zero_hour::stages::combat_import::CombatImport;
use crate::zero_hour::stages::contain_import::{ContainImport, ContainSources};
use crate::zero_hour::stages::crate_import::CrateImport;
use crate::zero_hour::stages::heal_import::HealImport;
use crate::zero_hour::stages::production_cx::ProductionCx;
use crate::zero_hour::stages::production_import::ProductionImport;
use crate::zero_hour::stages::skirmish_ai_file::AiValues;
use crate::zero_hour::stages::skirmish_start::SkirmishStart;
use crate::zero_hour::stages::upgrade_import::{UpgradeImport, UpgradeSources};
use crate::zero_hour::stages::veterancy_import::VeterancyImport;
use crate::zero_hour::types::carried_look::{CarriedLook, CarriedParts};
use crate::zero_hour::types::import_names::ImportNames;
use crate::zero_hour::types::model_bones::ModelBones;
use crate::zero_hour::types::stores::Stores;

/// The fixture install's version, as its archives hold their bytes now.
fn version_of(test_dir: &TestDir) -> &'static [GameVersion] {
    let files = [
        "A.big",
        "b.big",
        "c.BIG",
        "ZH_Generals/base.big",
        "Data/Scripts/SkirmishScripts.scb",
    ];
    let files = files.map(|path| (path, ContentHash::of(&test_dir.read(format!("zh/{path}")))));
    GameVersion::fixture("fixture", files)
}

/// The fixture install, imported into `one/` of its test directory.
#[derive(Debug)]
struct FixtureImport {
    test_dir: TestDir,
    zero_hour: ZeroHour,
    imported: Imported,
}

impl FixtureImport {
    /// The fixture install of the version it is, imported.
    fn new() -> Self {
        let test_dir = TestDir::new();
        fixture(&test_dir);
        let known = version_of(&test_dir);
        let zero_hour = ZeroHour::open_among(&test_dir.path("zh"), known).unwrap();
        assert_eq!(zero_hour.version().name(), "fixture");
        let imported = zero_hour.write(&test_dir.path("one")).unwrap();
        Self {
            test_dir,
            zero_hour,
            imported,
        }
    }

    /// The imported mode, as the package's own reader takes it on the fixture map.
    fn mode(&self) -> ModePackages {
        let place = PackageDir::new(self.test_dir.path("one/game"));
        ModePackages::at(&place, Some(&fixture_map())).unwrap()
    }
}

/// The fixture's one map, in its directory `Fixture Map`.
fn fixture_map() -> MapName {
    MapName::parse("fixture_map").unwrap()
}

fn all_declared(names: &[&str]) -> Vec<DeclaredName> {
    names.iter().map(|&name| declared(name)).collect()
}

fn one(value: i64) -> Ranked<Number> {
    Ranked::One(Number::from(value))
}

#[test]
fn an_install_of_a_known_version_imports_its_maps_and_another_does_not() {
    let FixtureImport {
        test_dir,
        zero_hour,
        imported,
    } = FixtureImport::new();
    // The fixture map, in its directory `Fixture Map`, is `fixture_map`: its files are the ones
    // its import gives, and the unit types it places the package's.
    let fingerprint = imported.fingerprint;
    // Its terrain's sand of 2 × 1 texels holds no tile, and its grass has no texture, so each
    // of the 3 × 2 cells the game draws is untextured.
    let named = fixture_map();
    assert_eq!(imported.maps, std::slice::from_ref(&named));
    let untextured = ImportLoss::UntexturedCells {
        map: named,
        cells: 6,
    };
    // The losses are in the order of the work: the looks', then the maps', then the buttons',
    // then the weapons'.
    let first = |kind: fn(&ImportLoss) -> bool| imported.losses.iter().position(kind);
    let order = [
        first(|loss| matches!(loss, ImportLoss::States(_))),
        imported.losses.iter().position(|loss| *loss == untextured),
        first(|loss| matches!(loss, ImportLoss::Button(_))),
        first(|loss| matches!(loss, ImportLoss::Weapon(_))),
    ];
    assert!(order[0].is_some(), "{order:?}");
    assert!(order.is_sorted(), "{order:?}");
    assert!(
        !imported
            .losses
            .iter()
            .any(|loss| matches!(loss, ImportLoss::Waypoint { .. }))
    );
    // Beside it, the rules package as the workspace holds it, which the imported mode, of
    // its manifest and mode data, depends on and loads with.
    assert_eq!(test_dir.names("one"), ["game", "zero-hour"]);
    assert_eq!(
        test_dir.names("one/game"),
        [
            "client",
            "data",
            "locale",
            "manifest.toml",
            "map",
            "package.index"
        ]
    );
    assert_eq!(
        test_dir.read("one/zero-hour/package.index"),
        include_bytes!("../../../../../packages/zero-hour/package.index")
    );
    assert_eq!(test_dir.names("one/game/map"), ["fixture_map"]);
    assert_eq!(
        test_dir.names("one/game/map/fixture_map"),
        ["heights.bin", "map.toml"]
    );
    assert_eq!(
        test_dir.names("one/game/client/maps/fixture_map"),
        [
            "conditions.toml",
            "lights.toml",
            "objects.toml",
            "terrain.bin"
        ]
    );
    // Two imports write the same bytes, and the package reads as the fingerprint names it.
    assert_eq!(
        zero_hour.write(&test_dir.path("two")).unwrap().fingerprint,
        fingerprint
    );
    assert_eq!(
        test_dir.read("two/game/package.index"),
        test_dir.read("one/game/package.index")
    );
    assert_eq!(
        PackageDir::new(test_dir.path("one/game"))
            .files()
            .unwrap()
            .fingerprint(),
        fingerprint
    );
    // And on each OS, and after each change that means to keep them (09-zero-hour.md, One
    // reproducible package): `CAMPFIRE_BLESS=1` writes the fingerprint again, beside the
    // importer's version that wrote it. A fingerprint that moved under the version pinned beside
    // it fails, blessed or not, as a check would keep its last import of that version
    // (09-zero-hour.md, A check keeps an unchanged import).
    let pinned = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/zero_hour/fixture.fingerprint"
    ));
    let now = format!("{} {fingerprint}\n", ZeroHour::OUTPUT_VERSION);
    let was = InputFile::read_text(pinned, 1 << 7).unwrap();
    let (version, was_fingerprint) = was.trim_end().split_once(' ').unwrap();
    if version == ZeroHour::OUTPUT_VERSION.to_string() {
        assert_eq!(
            was_fingerprint,
            fingerprint.to_string(),
            "the import's output moved under its version: raise ZeroHour::OUTPUT_VERSION past {version}"
        );
    }
    PinnedFile::new(pinned).pin(now.as_bytes(), 1 << 7);
}

#[test]
fn an_imported_mode_reads_its_types_its_start_and_its_choices() {
    let mode = FixtureImport::new().mode();
    // The package's own reader takes its units file: the tank, the wall and the rocks the map
    // places, America's start objects, the barracks, the power plant, the ranger and the pathfinder
    // their command sets make, and the shell the tank's cannon fires. Its units drive, by stats,
    // orders and navigation, no faster than the tank's 30.5 m a second.
    let types: Vec<String> = mode
        .content()
        .units
        .keys()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        types,
        [
            "americabarracks",
            "americacommandcenter",
            "americainfantrypathfinder",
            "americainfantryranger",
            "americapowerplant",
            "americatankcrusader",
            "americavehicledozer",
            "fortresswall",
            "rocks1",
            "tankshell"
        ]
    );
    // Its players pick America, the fixture's one faction, of the choice `faction`, and start
    // with its command center and dozer, the dozer half the center's sphere of 25 m, 12.5 m,
    // along +z where a map has no rally, at the markers tagged `start`, which the load checks a
    // walker can stand on, and with the money its host picks of the fixture's three choices,
    // 10,000 by default.
    // Its mode data lies over the rules package's, as the load lays them.
    let data = mode.data();
    let navigation = data.section::<ModeNavigationData>().unwrap();
    assert_eq!(navigation.spawn_tags, all_declared(&["start", "rally"]));
    // Its base, as the dozer builds the power plant, which America's science lets it, and the
    // barracks, and the center and the barracks train, and two of each unit (09-zero-hour.md, A
    // base start); its army the ranger alone, as the sample's pathfinder holds no weapon.
    let names = |names: &[&str]| {
        ModeParam::List(
            names
                .iter()
                .map(|&name| ListEntry::Name(declared(name)))
                .collect(),
        )
    };
    assert_eq!(
        data.params,
        BTreeMap::from([
            (
                declared("army_units_america"),
                names(&["americainfantryranger"])
            ),
            (
                declared("base_buildings_america"),
                names(&["americapowerplant", "americabarracks"])
            ),
            (declared("base_count"), ModeParam::Value(Scalar::Int(2))),
            (declared("drawn_factions"), names(&["america"])),
            // The sample's dozer builds and does not gather, and no building takes a load.
            (declared("drop_offs_america"), names(&[])),
            (declared("gatherers_america"), names(&[])),
            // America starts with its science, which the mode's start grants, and its bot buys
            // its side's two skill sets, a list each.
            (declared("perks_america"), names(&["science_america"])),
            // The power plant gives power, which its bot builds while short.
            (
                declared("power_plants_america"),
                names(&["americapowerplant"])
            ),
            (
                declared("skill_sets_america"),
                names(&["skill_set_1_america", "skill_set_2_america"])
            ),
            (
                declared("skill_set_1_america"),
                names(&["science_paradrop1", "science_paradrop2"])
            ),
            (
                declared("skill_set_2_america"),
                names(&["science_paradrop2"])
            ),
            (
                declared("base_units_america"),
                names(&[
                    "americavehicledozer",
                    "americainfantryranger",
                    "americainfantrypathfinder"
                ])
            ),
            (
                declared("start_building_america"),
                ModeParam::Name(declared("americacommandcenter"))
            ),
            (
                declared("start_angle_america"),
                ModeParam::Value(Scalar::Decimal(Num::int(-135)))
            ),
            (
                declared("start_offset_america"),
                ModeParam::Value(Scalar::Decimal(Num::int(25) / Num::int(2)))
            ),
            (
                declared("start_inner_america"),
                ModeParam::Value(Scalar::Decimal(Num::int(35) / Num::int(2)))
            ),
            (
                declared("start_outer_america"),
                ModeParam::Value(Scalar::Decimal(Num::int(65) / Num::int(2)))
            ),
            (
                declared("start_units_america"),
                ModeParam::List(vec![ListEntry::Name(declared("americavehicledozer"))])
            ),
            (
                declared("apart_teams"),
                ModeParam::List(
                    (1..=48)
                        .map(|place| ListEntry::Name(declared(&format!("apart_{place}"))))
                        .collect()
                )
            ),
        ])
    );
    let choice = |name: &str, values: &[&str]| ChoiceData {
        name: TextId::new(name).unwrap(),
        offers: Offers::Values,
        unique: false,
        count: NonZeroU8::MIN,
        slot: None,
        values: all_declared(values),
    };
    let places = [1, 2, 3, 4, 5, 6, 7, 8].map(|place| format!("place_{place}"));
    assert_eq!(
        data.choices,
        BTreeMap::from([
            (declared("faction"), choice("choice-faction", &["america"])),
            (
                declared("start"),
                choice("choice-start", &["standard", "base"])
            ),
            (
                declared("rank"),
                choice(
                    "choice-rank",
                    &["rank_1", "rank_2", "rank_3", "rank_4", "rank_5"]
                )
            ),
            (
                declared("start_place"),
                ChoiceData {
                    unique: true,
                    ..choice("choice-start-place", &places.each_ref().map(String::as_str))
                }
            ),
            // The fixture's two colors, one player's each.
            (
                declared("color"),
                ChoiceData {
                    unique: true,
                    ..choice("choice-color", &["gold", "red"])
                }
            ),
        ])
    );
    let money = [5000, 10000, 20000].map(Scalar::Int).into();
    assert_eq!(
        data.options,
        BTreeMap::from([
            (
                declared("start_money"),
                OptionData::new(money, Scalar::Int(10000)).unwrap()
            ),
            (
                declared("difficulty"),
                OptionData::new([0, 1, 2].map(Scalar::Int).into(), Scalar::Int(1)).unwrap()
            ),
        ])
    );
    // Each of the fifteen players regards the neutral team as neutral, as the original's players
    // regard its neutral player; each of the 48 teams apart sees as one with it, their friend.
    let neutral = |team: String, relation, vision| RelationData {
        teams: [declared(&team), declared("neutral")],
        relation,
        back: None,
        vision,
    };
    let neutral: Vec<RelationData> = (1..=15)
        .map(|player| neutral(format!("player_{player}"), Relation::Neutral, false))
        .chain((1..=48).map(|place| neutral(format!("apart_{place}"), Relation::Friendly, true)))
        .collect();
    assert_eq!(data.relations, neutral);
    let slots = data.section::<SlotKinds>().unwrap().kinds();
    let slots: Vec<&str> = slots.iter().map(|kind| kind.name.as_str()).collect();
    assert_eq!(slots, ["weapon", "command", "use"]);
    let manifest = mode.manifest();
    assert_eq!(manifest.max_move_speed.get(), Num::int(61) / Num::int(2));
    let drives = [
        Capability::Stats,
        Capability::Orders,
        Capability::Navigation,
        Capability::Abilities,
        Capability::Production,
        Capability::Combat,
        Capability::Vision,
    ];
    // Eight players, each a team of one slot of room for eight, seven more teams of a map's
    // sides, of no slot and room for one, and the neutral team of none.
    let counts: Vec<[u32; 2]> = (manifest.teams.iter())
        .map(|team| [team.player_slots, team.most.unwrap_or(team.player_slots)])
        .collect();
    let expected: Vec<[u32; 2]> = [[1, 8]; 8]
        .into_iter()
        .chain([[0, 1]; 7])
        .chain([[0, 0]; 1 + 48])
        .collect();
    assert_eq!(counts, expected);
    assert!(
        drives
            .iter()
            .all(|&capability| manifest.capabilities.contains(capability))
    );
}

#[test]
fn an_imported_mode_holds_the_command_sets_actions_and_the_starting_weapons() {
    let fixture = FixtureImport::new();
    let mode = fixture.mode();
    let FixtureImport {
        test_dir, imported, ..
    } = fixture;
    // The command sets' trains and builds: the center's dozer, the dozer's barracks, which
    // starts as it is ordered and its builder builds within 10 m, and the barracks' ranger,
    // which needs a barracks; each its object's cost, and the milliseconds of its frames, 5 s
    // 150 and 10 s 300, ⌊frames × 100 / 3⌋, which round back up to them.
    let made = |id: &str, cost: i64, windup_ms: i64, action: ActionData| {
        let name = format!("action-{}", id.replace('_', "-"));
        let action = ActionData {
            keys: ActionKeys {
                name: Some(TextId::new(&name).unwrap()),
                cost: BTreeMap::from([(declared("money"), one(cost))]),
                windup_ms: Some(one(windup_ms)),
                ..action.keys
            },
            ..action
        };
        (declared(id), action)
    };
    let meters = |range: i64| {
        let range = RangeField::Range(ActionRange::meters(Num::int(range)));
        Some(Ranked::One(range))
    };
    let train = |unit_type: &str, requires: Option<RequiresData>| {
        let train = TrainData {
            unit_type: declared(unit_type),
            requires,
            at_place: false,
        };
        ActionData::of(Targeting::None, train)
    };
    let barracks = BuildData {
        unit_type: declared("americabarracks"),
        requires: None,
        construct: ConstructData::Builder,
        start: BuildStart::Order,
        // The barracks' site starts at 1 of its 1,200 life, 833,333.3… billionths rounded up.
        start_life: Share::billionths(833_334),
        cancel_refund: None,
        placement: None,
        life_ms: None,
    };
    let mut barracks = ActionData::of(Targeting::Point, barracks);
    barracks.keys.range = meters(10);
    // The power plant, of no cost and of no body, needs America's science: its perk's modifier
    // (04-capabilities/progression.md, A perk's modifier is a player modifier).
    let power_plant = BuildData {
        unit_type: declared("americapowerplant"),
        requires: Some(RequiresData {
            units: Vec::new(),
            modifiers: vec![declared("science_america")],
        }),
        construct: ConstructData::Builder,
        start: BuildStart::Order,
        start_life: None,
        cancel_refund: None,
        placement: None,
        life_ms: None,
    };
    let mut power_plant = ActionData::of(Targeting::Point, power_plant);
    power_plant.keys.range = meters(10);
    power_plant.keys.windup_ms = Some(one(1000));
    power_plant.keys.name = Some(TextId::new("action-build-americapowerplant").unwrap());
    let ranger = train(
        "americainfantryranger",
        Some(RequiresData {
            units: vec![RequiredUnit::from(declared("americabarracks"))],
            modifiers: Vec::new(),
        }),
    );
    // The pathfinder's line of two objects, either of which passes it.
    let either = ["americabarracks", "americacommandcenter"].map(declared);
    let pathfinder = train(
        "americainfantrypathfinder",
        Some(RequiresData {
            units: vec![RequiredUnit::any_of(either).unwrap()],
            modifiers: Vec::new(),
        }),
    );
    // The weapons of the starting sets that hit one target at once: the rifle, the ranger's and
    // the crusader's, once, its 5 damage of small arms within 100 m, a shot each 100 ms, 3
    // frames, `ceil(100 × 0.03)`, in a clip of 3 that reloads in 700 ms, 21 frames.
    let damage = |amount: i64| {
        let amount = Number::Value(Scalar::Decimal(Num::int(amount)));
        WeaponValue::Own(Ranked::One(amount))
    };
    let enemies = Targeting::Unit(vec![FilterData::parse("enemies:!air_target").unwrap()]);
    // Each aims within the least of 0.035 radians, 0.035 × 180 ÷ π degrees, but the cannon's 30°.
    let radians: Num = "0.035".parse().unwrap();
    let least = radians.checked_mul_div(Num::int(180), Num::PI, Rounding::NearestEven);
    // Each takes the veterancy's and the garrison's damage, and the garrison's range.
    let names = RulesNames::default();
    let fixed_damage = BonusData::of([names.veterancy_damage, names.garrison_damage]).unwrap();
    let garrison_range = BonusData::from(names.garrison_range);
    let rifle_attack = AttackData {
        rate: WeaponValue::Own(one(100)),
        period_max: None,
        rate_bonus: Some(every_rate()),
        damage: damage(5),
        damage_bonus: Some(fixed_damage.clone()),
        range_bonus: Some(garrison_range.clone()),
        damage_kind: declared("small_arms"),
        death_kind: None,
        prefers: None,
        clip: Some(ClipData {
            shots: one(3),
            reload_ms: one(700),
            refill: ClipRefill::Time,
        }),
        splash: None,
        scatter: None,
        pattern: None,
        pitch_deg: None,
        speed: None,
        streak: None,
        pre_attack: None,
        aim_deg: least,
        assist: None,
        suicide: None,
    };
    // The ranger's pistol of its starting set alone, while it lacks the weapon set's tag: 4
    // damage of small arms within 90 m, each shot after a draw from 200 ms, 6 frames, to 400 ms,
    // 12.
    let pistol = AttackData {
        rate: WeaponValue::Own(one(200)),
        period_max: Some(one(400)),
        damage: damage(4),
        clip: None,
        ..rifle_attack.clone()
    };
    let mut pistol = ActionData::of(enemies.clone(), pistol);
    pistol.keys.range = meters(90);
    pistol.keys.when = Some(TagFilterData::new(
        FilterData::parse("all:!weapon_upgrade").unwrap().tags,
    ));
    let rifle = || {
        let mut rifle = ActionData::of(enemies.clone(), rifle_attack.clone());
        rifle.keys.range = meters(100);
        rifle
    };
    // The crusader's rifle, of its set of no condition alone, holds while it holds no crate's
    // first level, as its set of that level holds no rifle.
    let mut crusader_rifle = rifle();
    crusader_rifle.keys.when = Some(TagFilterData::new(
        FilterData::parse("all:!set_crate_upgrade_one")
            .unwrap()
            .tags,
    ));
    // The crusader's cannon fires its shell, of 60 armor-piercing damage within 5 m of where it
    // ends, to all but its own unit, which scatters 10 m at infantry, within 15° of level, and
    // kills by `EXPLODED`.
    let cannon = AttackData {
        rate: WeaponValue::Own(one(2000)),
        period_max: None,
        rate_bonus: Some(every_rate()),
        damage: damage(60),
        damage_bonus: Some(fixed_damage),
        range_bonus: Some(garrison_range.clone()),
        damage_kind: declared("armor_piercing"),
        death_kind: Some(declared("exploded")),
        prefers: None,
        clip: None,
        splash: SplashData::new(Num::int(5), RelationSet::All.into(), true),
        scatter: ScatterData::new(
            Num::ZERO,
            BTreeMap::from([(declared("infantry"), Num::int(10))]),
        ),
        pattern: None,
        pitch_deg: PitchData::new(Num::int(-15), Num::int(15)),
        speed: None,
        streak: None,
        pre_attack: None,
        aim_deg: Some(Num::int(30)),
        assist: None,
        suicide: None,
    };
    let mut cannon = ActionData::of(enemies.clone(), cannon);
    cannon.keys.range = meters(150);
    cannon.delivery = Some(Box::new(ProjectileDeliveryData::one(declared("tankshell"))));
    // The bolt of the ranger's upgraded set alone, while it holds the weapon set's tag: 30
    // explosive damage within 100 m at 2,400 m/s, a shot each 1,000 ms, 30 frames; its upgrade's
    // 125 % names the stat of that percent.
    let bolt = AttackData {
        rate: WeaponValue::Own(one(1000)),
        period_max: None,
        rate_bonus: Some(every_rate()),
        damage: damage(30),
        damage_bonus: BonusData::of([
            RulesNames::default().veterancy_damage,
            RulesNames::default().garrison_damage,
            Stat::named("upgrade_damage_125").unwrap(),
        ]),
        range_bonus: Some(garrison_range),
        damage_kind: declared("explosion"),
        death_kind: None,
        prefers: None,
        clip: None,
        splash: None,
        scatter: None,
        pattern: None,
        pitch_deg: None,
        speed: Speed::new(Num::int(2400)),
        streak: None,
        pre_attack: None,
        aim_deg: least,
        assist: None,
        suicide: None,
    };
    let bolt_attack = bolt.clone();
    let mut bolt = ActionData::of(enemies.clone(), bolt);
    bolt.keys.range = meters(100);
    bolt.keys.when = Some(TagFilterData::new(
        FilterData::parse("all:weapon_upgrade").unwrap().tags,
    ));
    // The flamer of the same set: 10 flame damage within 60 m, a shot each 300 ms, 9 frames,
    // of no upgrade's bonus, splashing 5 m about its target to every relation but its own unit.
    let flamer = AttackData {
        rate: WeaponValue::Own(one(300)),
        damage: damage(10),
        damage_bonus: BonusData::of([
            RulesNames::default().veterancy_damage,
            RulesNames::default().garrison_damage,
        ]),
        damage_kind: declared("flame"),
        death_kind: None,
        splash: SplashData::new(Num::int(5), RelationSet::All.into(), true),
        speed: None,
        ..bolt_attack
    };
    let mut flamer = ActionData::of(enemies.clone(), flamer);
    flamer.keys.range = meters(60);
    flamer.keys.when = bolt.keys.when.clone();
    // The center's and the barracks' researches, each of its upgrade's cost and time, 30 s, 15.5
    // s and 10 s, 900, 465 and 300 frames, ⌊frames × 100 / 3⌋ ms; the barracks' walls an
    // object's upgrade, which its producer holds.
    let research = |upgrade: &str, holder| {
        let research = ResearchData {
            modifier: declared(upgrade),
            holder,
            requires: None,
        };
        ActionData::of(Targeting::None, research)
    };
    let actions = &mode.content().section::<ActionsData>().unwrap().0;
    let expected = BTreeMap::from([
        made("build_americabarracks", 600, 10000, barracks),
        (declared("build_americapowerplant"), power_plant),
        made("train_americainfantrypathfinder", 300, 6000, pathfinder),
        made("train_americainfantryranger", 225, 5000, ranger),
        made(
            "train_americavehicledozer",
            1000,
            5000,
            train("americavehicledozer", None),
        ),
        made(
            "research_upgrade_americabarrackswalls",
            400,
            10000,
            research("upgrade_americabarrackswalls", ResearchHolder::Producer),
        ),
        made(
            "research_upgrade_americacompositearmor",
            1000,
            30000,
            research("upgrade_americacompositearmor", ResearchHolder::Player),
        ),
        made(
            "research_upgrade_americarangerflashbang",
            500,
            15500,
            research("upgrade_americarangerflashbang", ResearchHolder::Player),
        ),
        (declared("weapon_bolt_if_u"), bolt),
        (declared("weapon_flamer_if_u"), flamer),
        (declared("weapon_pistol_if_nu"), pistol),
        (declared("weapon_rangerrifle"), rifle()),
        (declared("weapon_rangerrifle_if_nc1"), crusader_rifle),
        (declared("weapon_tankcannon"), cannon),
    ]);
    // Compared by their dumps, which print every field, a `Num` to its bits: an action's section,
    // delivery and effects are of open sets, which hold no equality.
    assert_eq!(format!("{actions:#?}"), format!("{expected:#?}"));
    // The names, of the string table's labels, their hotkeys' markers dropped and `&&` an
    // `&`, braces escaped as Fluent reads them; the power plant's, the ranger's and the
    // pathfinder's labels the table lacks, so their objects' names; then, by their ids, the
    // chat's labels, the control bar's lines, the money's of its format string and the site's,
    // whose label the table lacks, of its percent alone, the labels the end's windows show, the
    // texts of the setup's rows, none of them in the table, and the dozer's description, its
    // second line indented.
    let apart: Vec<String> = (1..=48)
        .map(|place| format!("team-apart-{place} = Apart {place}\n"))
        .collect();
    assert_eq!(
        test_dir
            .read_text("one/game/locale/en.ftl")
            .replace(&apart.concat(), ""),
        "mode-name = Zero Hour\nchoice-faction = Faction\nchoice-start = Start\nchoice-rank = Rank\nchoice-start-place = Start place\nchoice-color = Color\nteam-player-1 = Player 1\nteam-player-2 = Player 2\n\
         team-player-3 = Player 3\nteam-player-4 = Player 4\nteam-player-5 = Player 5\n\
         team-player-6 = Player 6\nteam-player-7 = Player 7\nteam-player-8 = Player 8\n\
         team-player-9 = Player 9\nteam-player-10 = Player 10\nteam-player-11 = Player 11\n\
         team-player-12 = Player 12\nteam-player-13 = Player 13\nteam-player-14 = Player 14\n\
         team-player-15 = Player 15\n\
         team-neutral = Neutral\n\
         action-build-americabarracks = Barracks & {\"{\"}Yard{\"}\"}\n\
         action-build-americapowerplant = AmericaPowerPlant\n\
         action-research-upgrade-americabarrackswalls = Upgrade_AmericaBarracksWalls\n\
         action-research-upgrade-americacompositearmor = Upgrade_AmericaCompositeArmor\n\
         action-research-upgrade-americarangerflashbang = Upgrade_AmericaRangerFlashBang\n\
         action-train-americainfantrypathfinder = AmericaInfantryPathfinder\n\
         action-train-americainfantryranger = AmericaInfantryRanger\n\
         action-train-americavehicledozer = Dozer\n\
         chat-allies = Allies\nchat-everyone = Everyone\n\
         control-bar-funds = $ { $money }\ncontrol-bar-site = { $percent }\n\
         diplomacy-alive = PlayerAlive\ndiplomacy-dead = PlayerDead\n\
         label-gui-mainmenu = Main Menu\n\
         label-gui-unitsbuilt = Units Built\n\
         score-player = Player\nscore-usa-allies = USAAllies\nscore-usa-enemies = USAEnemies\n\
         setup-color-gold = Gold\n\
         setup-color-random = ???\n\
         setup-color-red = red\n\
         setup-faction-america = America\n\
         setup-money-10000 = $10000\n\
         setup-money-20000 = $20000\n\
         setup-money-5000 = $5000\n\
         setup-player-closed = Closed\n\
         setup-player-easy = EasyAI\n\
         setup-player-hard = HardAI\n\
         setup-player-medium = MediumAI\n\
         setup-player-open = Open\n\
         setup-random = Random\n\
         setup-team-0 = 0\n\
         setup-team-1 = 1\n\
         setup-team-2 = 2\n\
         setup-team-3 = 3\n\
         setup-team-4 = 4\n\
         tip-action-train-americavehicledozer = Builds structures\n    Repairs them\n"
    );
    // The buttons dropped, each by its cause, in the order the sets are read: the dozer's, then
    // the barracks', which the dozer's set makes, the research of no upgrade last.
    let dropped: Vec<(&str, ButtonDropCause)> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::Button(dropped) => Some((dropped.name.as_str(), dropped.cause)),
            _ => None,
        })
        .collect();
    assert_eq!(
        dropped,
        [
            ("Command_ConstructAmericaFireBase", ButtonDropCause::NoBody),
            (
                "Command_ConstructAmericaInfantryRanger",
                ButtonDropCause::NoQueue
            ),
            ("Command_ConstructFortressWall", ButtonDropCause::NoWalker),
            ("Command_ConstructGhost", ButtonDropCause::NoObject),
            ("Command_UpgradeLost", ButtonDropCause::NoObject),
        ]
    );
}

#[test]
fn an_imported_type_holds_its_combat_its_slots_and_its_production() {
    let fixture = FixtureImport::new();
    let mode = fixture.mode();
    let data = mode.data();
    let imported = fixture.imported;
    // The game's 38 damage types, in its order, as the mode's kinds; life the pool `life`;
    // every armor, of each kind it does not take whole: the soldier's crushing and sniping
    // twice, the building's every kind by `DEFAULT` at half and small arms at a quarter, but
    // `UNRESISTABLE` and `SUBDUAL_UNRESISTABLE`, which pass whole.
    let combat = data.section::<ModeCombatData>().unwrap();
    assert_eq!(combat.damage_kinds.len(), 38);
    assert_eq!(
        [&combat.damage_kinds[0], &combat.damage_kinds[37]],
        [&declared("explosion"), &declared("status")]
    );
    // Its 21 death types, in its order, each as its `DeathType` names its kind.
    let deaths: Vec<DeclaredName> = DeathType::ALL.into_iter().map(DeathType::kind).collect();
    assert_eq!(combat.death_kinds, deaths);
    assert_eq!(
        [&combat.death_kinds[0], &combat.death_kinds[20]],
        [&declared("normal"), &declared("poisoned_gamma")]
    );
    assert_eq!(combat.life, Some(declared("life")));
    let share = |share: Num| ArmorShare::new(share).unwrap();
    assert_eq!(
        combat.armors[&declared("humanarmor")],
        BTreeMap::from([
            (declared("crush"), share(Num::int(2))),
            (declared("sniper"), share(Num::int(2))),
        ])
    );
    let building = &combat.armors[&declared("structurearmor")];
    assert_eq!(building.len(), 36);
    assert_eq!(
        building[&declared("explosion")],
        share(Num::int(1) / Num::int(2))
    );
    assert_eq!(
        building[&declared("small_arms")],
        share(Num::int(1) / Num::int(4))
    );
    assert!(!building.contains_key(&declared("unresistable")));
    assert!(!building.contains_key(&declared("subdual_unresistable")));
    // Each producer holds its converted buttons in its set's order; a trainer its queue, 9
    // by default, and its exit's points, the game's `y` its `−z`.
    let units = &mode.content().units;
    let unit = |name: &str| &units[&declared(name)];
    let slotted = |name: &str, kind: &str| {
        let slots = unit(name).section::<TypeSlotsData>();
        let slotted = slots.and_then(|slots| slots.0.get(&declared(kind)));
        slotted.cloned().unwrap_or_default()
    };
    let command = |name: &str| slotted(name, "command");
    assert_eq!(
        command("americacommandcenter"),
        all_declared(&[
            "train_americavehicledozer",
            "research_upgrade_americacompositearmor"
        ])
    );
    assert_eq!(
        command("americavehicledozer"),
        all_declared(&["build_americapowerplant", "build_americabarracks"])
    );
    assert_eq!(
        command("americabarracks"),
        all_declared(&[
            "train_americainfantryranger",
            "train_americainfantrypathfinder",
            "build_americapowerplant",
            "research_upgrade_americarangerflashbang",
            "research_upgrade_americabarrackswalls"
        ])
    );
    assert_eq!(command("americainfantryranger"), Vec::<DeclaredName>::new());
    // Each type's weapons, of its starting set and its upgraded set, in slot order, those
    // dropped left out: the ranger's rifle, in both of its sets, its upgraded set's bolt, its
    // starting set's pistol, and its flamer; its life, its armor, and the command center's tag of
    // victory.
    let weapons = |name: &str| slotted(name, "weapon");
    assert_eq!(
        weapons("americainfantryranger"),
        all_declared(&[
            "weapon_rangerrifle",
            "weapon_bolt_if_u",
            "weapon_pistol_if_nu",
            "weapon_flamer_if_u"
        ])
    );
    assert_eq!(
        weapons("americatankcrusader"),
        all_declared(&["weapon_tankcannon", "weapon_rangerrifle_if_nc1"])
    );
    assert_eq!(weapons("americavehicledozer"), Vec::<DeclaredName>::new());
    // The crusader scans each 250 ms, written as 266, for the rules data's targets: a hostile unit
    // that is no structure, a hostile base defense, and a hostile container that holds riders;
    // the dozer's AI says `Yes` too, but it has no weapon, so it scans for none.
    let filters = [
        "hostiles:!structure",
        "hostiles:base_defense",
        "hostiles:holding",
    ];
    // The Crusader hides not, so its scan requires nothing of its tags.
    let acquire = AcquireData {
        scan_ms: 266,
        targets: filters.map(|text| FilterData::parse(text).unwrap()).into(),
        requires: TagFilterData::default(),
    };
    let scan = |name: &str| unit(name).section::<AcquireData>().cloned();
    assert_eq!(scan("americatankcrusader"), Some(acquire));
    assert_eq!(scan("americavehicledozer"), None);
    let life_stat = Stat::named("life").unwrap();
    let life = |name: &str| {
        let unit = unit(name);
        let pools = unit.section::<TypePoolsData>();
        let stats = unit.section::<StatsData>();
        let life = stats.and_then(|stats| stats.value(&life_stat));
        (
            pools.map(|pools| pools.0.clone()),
            life.map(|life| life.base),
            unit.section::<CombatData>(),
        )
    };
    // A type's death and its turret's tolerance and slot kind are Zero Hour's rules data, which
    // lies under each type's own.
    let combat = |armor: Option<&str>| CombatData {
        on_death: OnDeathData::Despawn,
        armor: armor.map(declared),
        armors: Vec::new(),
        deaths: Vec::new(),
        pulses: Vec::new(),
        defenses: Vec::new(),
        mine: None,
        responses: Vec::new(),
        assists: None,
        struck: None,
        deploy: None,
    };
    let lives = Some(all_declared(&["life"]));
    // The ranger's slow death keeps it 1001 ms, ⌈1001 · 0.03⌉ = 31 of the game's frames, 1033 ms.
    let kept = CombatData {
        on_death: OnDeathData::Ways(vec![DeathWayData {
            weight: NonZeroU32::new(10).unwrap(),
            ..DeathWayData::kept(1033)
        }]),
        ..combat(Some("humanarmor"))
    };
    assert_eq!(
        life("americainfantryranger"),
        (lives.clone(), Some(Num::int(180)), Some(&kept))
    );
    assert_eq!(
        life("americacommandcenter"),
        (
            lives.clone(),
            Some(Num::int(5000)),
            Some(&combat(Some("structurearmor")))
        )
    );
    assert_eq!(
        life("americavehicledozer"),
        (lives.clone(), Some(Num::int(250)), Some(&combat(None)))
    );
    assert_eq!(life("fortresswall"), (None, None, None));
    let tags = |name: &str| {
        unit(name)
            .section::<TypeTagsData>()
            .map(|tags| tags.0.clone())
    };
    assert_eq!(
        tags("americacommandcenter"),
        Some(all_declared(&["counts_for_victory", "structure"]))
    );
    assert_eq!(tags("americabarracks"), Some(all_declared(&["structure"])));
    assert_eq!(
        tags("americainfantryranger"),
        Some(all_declared(&["infantry"]))
    );
    assert_eq!(
        tags("americatankcrusader"),
        Some(all_declared(&["vehicle"]))
    );
    // The crusader's turret turns 180° a second, starts an attack within the original's 0.035
    // radians of its aim, 2.00535… degrees, 33,644,228 · 2⁻²⁴, and carries its `PRIMARY` cannon
    // alone, at place 0, not its `SECONDARY` rifle; its shell, of no body or tag, lives by its
    // active body's 100 and flies at its cannon's 400 m/s, 2 m wide, on its curve of 50% and 90%,
    // 10 m up, detonating on what is no player's own structure and on walls, for 10 s.
    assert_eq!(
        unit("americatankcrusader").section::<TurretData>(),
        TurretData::new(
            Num::int(180),
            Num::from_bits(33_644_228),
            declared("weapon")
        )
        .and_then(|turret| turret.carrying(vec![0]))
        .as_ref()
    );
    assert_eq!(
        life("tankshell"),
        (lives, Some(Num::int(100)), Some(&combat(None)))
    );
    assert_eq!(tags("tankshell"), None);
    assert_eq!(
        unit("tankshell").section::<ProjectileData>(),
        Some(&shell_projectile(400))
    );
    // The weapons dropped, each by its cause, in the order the types are read: the crusader's
    // railgun no file defines. The wall's inactive
    // body gives no life; the dozer starts at 200 of its 250, which the engine starts full.
    let dropped: Vec<(&str, WeaponDropCause)> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::Weapon(dropped) => Some((dropped.name.as_str(), dropped.cause)),
            _ => None,
        })
        .collect();
    assert_eq!(dropped, [("Railgun", WeaponDropCause::NoWeapon)]);
    let named_by = |kind: fn(&ImportLoss) -> Option<&str>| {
        imported.losses.iter().filter_map(kind).collect::<Vec<_>>()
    };
    let unliving = named_by(|loss| match loss {
        ImportLoss::Unliving(object) => Some(object.as_str()),
        _ => None,
    });
    let wounded = named_by(|loss| match loss {
        ImportLoss::Wounded(object) => Some(object.as_str()),
        _ => None,
    });
    assert_eq!(
        (unliving, wounded),
        (vec!["FortressWall"], vec!["AmericaVehicleDozer"])
    );
    let point = |x: i64, z: i64| FramePoint::new([Num::int(x), Num::int(z)]);
    let trainer = |queue: u8, exit, rally| ProductionData {
        queue: NonZeroU8::new(queue).unwrap(),
        exit,
        rally,
        gathers: false,
        free: Vec::new(),
        places: Vec::new(),
        doors: None,
    };
    let production = |name: &str| unit(name).section::<ProductionData>();
    assert_eq!(
        production("americacommandcenter"),
        Some(&trainer(9, point(-18, -35), point(60, -35)))
    );
    // The barracks' door of 3,250 ms to open, 3,000 open and 4,000 to close.
    let doors = DoorsData {
        count: NonZeroU8::new(1).unwrap(),
        opening_ms: 3250,
        open_ms: 3000,
        closing_ms: 4000,
    };
    assert_eq!(
        production("americabarracks"),
        Some(&ProductionData {
            doors: Some(doors),
            ..trainer(5, point(0, 0), point(55, 0))
        })
    );
    assert_eq!(production("americavehicledozer"), None);
}

#[test]
fn an_imported_type_takes_its_upgrades_by_their_modifiers() {
    let fixture = FixtureImport::new();
    let mode = fixture.mode();
    let data = mode.data();
    let imported = fixture.imported;
    let units = &mode.content().units;
    let unit = |name: &str| &units[&declared(name)];
    // Each type's upgrades: the crusader's armor and its 100 more life by the composite armor;
    // the ranger's weapon set by the flash bang, and its weapon bonus by both, unless its
    // barracks walls, as a conflict no file defines goes; the barracks' 200 more life by its
    // own walls.
    let upgrades = |name: &str| unit(name).section::<UpgradesData>().cloned();
    let entry = |triggers: &[&str], all, conflicts: &[&str], modifier| UpgradeData {
        triggers: all_declared(triggers),
        all,
        sources: NonZeroU32::MIN,
        conflicts: all_declared(conflicts),
        when: None,
        below: None,
        stays: true,
        modifier: declared(modifier),
    };
    let [armor, flash, walls] = [
        "upgrade_americacompositearmor",
        "upgrade_americarangerflashbang",
        "upgrade_americabarrackswalls",
    ];
    assert_eq!(
        upgrades("americatankcrusader"),
        Some(UpgradesData(vec![
            entry(&[armor], false, &[], "upgrade_americacompositearmor_armor"),
            entry(
                &[armor],
                false,
                &[],
                "upgrade_americacompositearmor_life_100"
            ),
        ]))
    );
    assert_eq!(
        upgrades("americainfantryranger"),
        Some(UpgradesData(vec![
            entry(
                &[flash],
                false,
                &[],
                "upgrade_americarangerflashbang_weapons"
            ),
            entry(
                &[flash, armor],
                true,
                &[walls],
                "upgrade_americarangerflashbang_bonus"
            ),
        ]))
    );
    assert_eq!(
        upgrades("americabarracks"),
        Some(UpgradesData(vec![entry(
            &[walls],
            false,
            &[],
            "upgrade_americabarrackswalls_life_200"
        )]))
    );
    assert_eq!(upgrades("americavehicledozer"), None);
    // The modifiers: each upgrade's, of nothing of its own, and each effect's: the tags of the
    // armor set's and the weapon set's flag, the bonus's 125 % less 1, and the life added; and
    // America's faction's, of nothing, which its rules script gives its players (09-zero-hour.md,
    // A faction is a player modifier).
    let modifiers = &mode.content().section::<ModifiersData>().unwrap().0;
    let modifier = |name: &str| &modifiers[&declared(name)];
    assert_eq!(modifier("faction_america"), &ModifierData::default());
    let added = |name: &str, stat: &str| {
        let change = &modifier(name).stats[&Stat::named(stat).unwrap()];
        (change.op, change.value.clone())
    };
    let value = |value: Num| Number::Value(Scalar::Decimal(value));
    for upgrade in [armor, flash, walls] {
        let held = modifier(upgrade);
        assert!(held.tags.is_empty() && held.stats.is_empty(), "{upgrade}");
    }
    assert_eq!(
        modifier("upgrade_americacompositearmor_armor").tags,
        all_declared(&["armor_upgrade"])
    );
    assert_eq!(
        modifier("upgrade_americarangerflashbang_weapons").tags,
        all_declared(&["weapon_upgrade"])
    );
    assert_eq!(
        added("upgrade_americarangerflashbang_bonus", "upgrade_damage_125"),
        (StatOp::Add, value(Num::int(1) / Num::int(4)))
    );
    assert_eq!(
        added("upgrade_americacompositearmor_life_100", "life"),
        (StatOp::Add, Number::from(100))
    );
    assert_eq!(
        added("upgrade_americabarrackswalls_life_200", "life"),
        (StatOp::Add, Number::from(200))
    );
    assert!(
        data.section::<ModeStatsData>()
            .unwrap()
            .0
            .contains_key(&Stat::named("upgrade_damage_125").unwrap())
    );
    // The modules dropped, in the order of the types' names, and the crusader for its set of a
    // crate's condition: the ranger's armor of an upgrade no file defines, the crusader's life of
    // a change that keeps its share, and its stealth, an effect of none of the four, and the
    // bonus of its shell, a projectile's type.
    let dropped: Vec<&ImportLoss> = imported
        .losses
        .iter()
        .filter(|loss| {
            matches!(
                loss,
                ImportLoss::Upgrade(_) | ImportLoss::UpgradeModule { .. }
            )
        })
        .collect();
    let module = |object: &str, class: &str, cause| ImportLoss::UpgradeModule {
        object: object.to_owned(),
        class: class.to_owned(),
        cause,
    };
    assert_eq!(
        dropped,
        [
            &module(
                "AmericaInfantryRanger",
                "ArmorUpgrade",
                UpgradeDropCause::NoUpgrade
            ),
            &module(
                "AmericaTankCrusader",
                "MaxHealthUpgrade",
                UpgradeDropCause::HealthChange
            ),
            &module(
                "AmericaTankCrusader",
                "LocomotorSetUpgrade",
                UpgradeDropCause::Locomotor
            ),
            &module(
                "TankShell",
                "WeaponBonusUpgrade",
                UpgradeDropCause::Projectile
            ),
        ]
    );
    assert_eq!(
        dropped[0].to_string(),
        "an upgrade module is not imported: AmericaInfantryRanger ArmorUpgrade (NoUpgrade)"
    );
}

#[test]
fn an_imported_map_and_units_file_are_their_stages_own() {
    let test_dir = FixtureImport::new().test_dir;
    // The class whose type's texture the install holds names it, the sign's TGA of 2 × 1
    // texels; the other names none.
    let file = ZeroHourMap::read(&map(8)).unwrap();
    let mut textures = vec![None; file.terrain.fields().classes.len()];
    textures[0] = Some(PackageTexture {
        path: PackagePath::parse("client/textures/art/terrain/tsand.ktx2").unwrap(),
        size: UVec2::new(2, 1),
    });
    let mut rules = ZeroHourRules {
        ..ZeroHourRules::of_objects(ObjectIni::of(&[DEFAULT_OBJECTS, MORE_OBJECTS, OBJECTS]))
    };
    rules.locomotors.read(LOCOMOTORS.as_bytes()).unwrap();
    rules.templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
    rules.sets.read(COMMAND_SETS.as_bytes()).unwrap();
    rules.buttons.read(COMMAND_BUTTONS.as_bytes()).unwrap();
    rules.upgrades.read(UPGRADES.as_bytes()).unwrap();
    rules.strings = StringTable::read(&strings()).unwrap();
    rules.weapons.read(WEAPONS.as_bytes()).unwrap();
    rules.armors.read(ARMORS.as_bytes()).unwrap();
    rules.ai.read(AI_DATA.as_bytes()).unwrap();
    let looks: ClientUnits =
        Toml::parse(&test_dir.read_text("one/game/client/units.toml")).unwrap();
    let mut names = ImportNames::default();
    let roads = MapRoads::of(&file.objects, &rules.roads);
    let sources = MapSources {
        rules: &rules,
        names: &mut names,
        object_looks: looks.objects(),
        lights: 3,
        game: TerrainDraw {
            adjust_cliff_textures: true,
            three_way_blends: false,
        },
        textures: &textures,
        roads: &roads,
        road_textures: &[],
        bridge_models: &BridgeModels::default(),
        bridge_look: &DeclaredName::new("bridges_0").unwrap(),
        map: &fixture_map(),
        water: &WaterTransparency::default(),
        water_texture: None,
        ai: &AiValues::of(&rules.ai.skirmish, &rules.ai.human).unwrap(),
    };
    let mut losses = LossLog::default();
    let expected = MapImport::new(&file, sources, &mut losses).unwrap();
    // Its losses are the map's own, by its name, in the order it meets them: the six cells of the
    // classes this map's install gives no texture, then the gravel road, of a type the roads'
    // INI here lacks.
    let map = fixture_map();
    assert_eq!(
        losses.losses(),
        [
            ImportLoss::UntexturedCells {
                map: map.clone(),
                cells: 6,
            },
            ImportLoss::Road {
                map,
                dropped: DroppedRoads {
                    road: "GravelRoad".to_owned(),
                    cause: RoadDropCause::NoType,
                    count: 1,
                },
            },
        ]
    );
    assert_eq!(
        test_dir.read_text("one/game/map/fixture_map/map.toml"),
        expected.map
    );
    assert_eq!(
        test_dir.read("one/game/map/fixture_map/heights.bin"),
        expected.heights
    );
    assert_eq!(
        test_dir.read("one/game/client/maps/fixture_map/terrain.bin"),
        expected.terrain
    );
    assert_eq!(
        test_dir.read("one/game/client/maps/fixture_map/lights.toml"),
        expected.lights
    );
    assert_eq!(
        test_dir.read("one/game/client/maps/fixture_map/objects.toml"),
        expected.objects
    );
    assert_eq!(
        test_dir.read("one/game/client/maps/fixture_map/conditions.toml"),
        expected.conditions
    );
    // The units file holds the map's types and the start's, which the start's own reading
    // of the templates adds, those the command sets make, as the import adds them, their
    // weapons, the shell the crusader's cannon fires, and the dozer's repair.
    SkirmishStart::of(&rules, &mut names).unwrap();
    let mut stores = Stores::default();
    let mut names = names.into_production();
    let cx = ProductionCx {
        rules: &rules,
        names: &mut names,
        stores: &mut stores,
    };
    let production = ProductionImport::of(cx, &BTreeSet::new()).unwrap();
    let crates = CrateImport::plan(&rules, &mut names, &mut stores.losses).unwrap();
    let mut names = names.into_projectiles();
    let combat =
        CombatImport::of(&rules, &mut names, &mut stores, &production.detonations()).unwrap();
    let veterancy = VeterancyImport::of(&rules, &names, &mut stores).unwrap();
    let sources = UpgradeSources {
        rules: &rules,
        production: &production,
        combat: &combat,
        veterancy: &veterancy,
    };
    UpgradeImport::convert(sources, &names, &mut stores).unwrap();
    HealImport::convert(&rules, &names, &mut stores).unwrap();
    crates
        .convert(&rules, &names, &veterancy, &mut stores)
        .unwrap();
    let sources = ContainSources {
        rules: &rules,
        names: &names,
        hackers: &production.supply.hackers,
    };
    ContainImport::of(sources, &mut stores).unwrap();
    let types = names.close();
    let modifiers = types
        .modifiers(&rules.names, &mut stores.modifiers, &mut stores.additions)
        .unwrap();
    let units = types.units_file(&stores.additions, &modifiers, &rules.names);
    assert_eq!(test_dir.read_text("one/game/data/units.toml"), units.text);
}

#[test]
fn an_import_writes_the_client_files_and_each_drawn_texture_once() {
    let test_dir = FixtureImport::new().test_dir;
    let camera = Toml::parse::<CameraFile>(&test_dir.read_text("one/game/client/camera.toml"));
    assert_eq!(camera.unwrap().field_of_view, 50.0);
    // A press drags past `Mouse.ini`'s 4 pixels and clicks within its 167 ms.
    let keys = Toml::parse::<KeysFile>(&test_dir.read_text("one/game/client/keys.toml")).unwrap();
    let press = Press {
        drag_px: 4.0,
        click_s: 0.167,
        double_s: 0.5,
    };
    assert_eq!(keys.press, press);
    // Select all on F5, so save on Shift with it; the hero on the INI map's J, with the language
    // map's Shift and Control; the idle worker on the game's Control with I.
    let with = |key, shift, control| Chord {
        key,
        modifiers: KeyModifiers {
            shift,
            control,
            alt: false,
        },
    };
    assert_eq!(keys.select_army, [Chord::plain(Key::F5)]);
    assert_eq!(keys.save, [with(Key::F5, true, false)]);
    assert_eq!(keys.select_hero, [with(Key::KeyJ, true, true)]);
    assert_eq!(keys.idle_worker, [with(Key::KeyI, false, true)]);
    let hud = Toml::parse::<HudFile>(&test_dir.read_text("one/game/client/hud.toml")).unwrap();
    assert_eq!(
        (hud.bars, hud.hit_mark, hud.idle_workers),
        (ShownBars::Selected, HitMark::Hidden, IdleWorkers::Counted)
    );
    // A button's clock of America's scheme, black at alpha 160.
    assert_eq!(hud.progress, ButtonProgress::Clock([0, 0, 0, 160]));
    // The control bar: America's of its scheme, the observer's for a player of no faction, and
    // the windows the HUD draws in, of their layouts.
    let bar = hud.control_bar.expect("the import lays a control bar");
    assert_eq!(bar.choice, declared("faction"));
    assert_eq!(
        bar.layouts,
        BTreeMap::from([(declared("america"), declared("control_bar_america8x6"))])
    );
    assert_eq!(bar.unpicked, declared("control_bar_observer8x6"));
    assert_eq!(bar.windows.places.len(), 14);
    assert_eq!(bar.windows.funds, declared("money_display"));
    // The selection's sets by the game's kinds.
    let selecting = test_dir.read_text("one/game/client/selecting.toml");
    assert_eq!(
        selecting,
        "army = \"all:!structure:!dozer:!harvester:!ignores_select_all\"\n\
         aircraft = \"all:aircraft:!structure:!dozer:!harvester:!ignores_select_all\"\n\
         workers = \"all:dozer\"\n\
         heroes = \"all:hero\"\n\
         bases = [\"all:command_center\", \"all:structure\"]\n"
    );
    // America's panel of perks: its rank 3 set, the paradrop's first level at 1 and its second at
    // 4, of no icon, as the fixture maps no image; by the choice of a faction.
    let perks =
        Toml::parse::<PerksFile>(&test_dir.read_text("one/game/client/perks.toml")).unwrap();
    let place = |at, perk: &str| PerkPlace {
        place: NonZeroU8::new(at).unwrap(),
        perk: DeclaredName::new(perk).unwrap(),
        icon: None,
    };
    assert_eq!(perks.choice, DeclaredName::new("faction").unwrap());
    assert_eq!(
        perks.pages(&DeclaredName::new("america").unwrap()),
        [PerkPage {
            places: vec![place(1, "science_paradrop1"), place(4, "science_paradrop2")],
        }]
    );
    assert_eq!(
        (
            perks.grid.columns.get(),
            perks.grid.rows.get(),
            perks.grid.order
        ),
        (5, 3, PlaceOrder::Columns)
    );
    let picking = test_dir.read_text("one/game/client/picking.toml");
    assert_eq!(
        picking,
        "tiers = [\"all:!structure\"]\nleast_radius_px = 10.0\n"
    );
    let colors = test_dir.read_text("one/game/client/colors.toml");
    let colors = Toml::parse::<ColorsFile>(&colors).unwrap();
    // The eight slots take the fixture's two colors in turn; the neutral team, the ninth, the
    // civilians' white, as the fixture's templates give it none.
    let (gold, red) = ([255, 200, 0], [255, 0, 0]);
    let mut slots = [gold, red].repeat(4);
    slots.push([255; 3]);
    assert_eq!(colors.teams(), slots);
    // Each player draws in its pick of the mode's colors.
    let players = PlayerColors {
        choice: declared("color"),
        values: BTreeMap::from([(declared("gold"), gold), (declared("red"), red)]),
    };
    assert_eq!(colors.players(), Some(&players));
    // The control bar's layouts, the chat's and the diplomacy screen's; the end's screens: its three layouts, and its
    // file, which names them, its one row and its faction's icon; and the shell's main menu, its
    // options, its skirmish's setup and its maps, its lobby, and its file.
    assert_eq!(
        test_dir.names("one/game/client/layouts"),
        [
            "control_bar_america8x6.toml",
            "control_bar_observer8x6.toml",
            "defeat.toml",
            "diplomacy.toml",
            "in_game_chat.toml",
            "lan_lobby.toml",
            "main_menu.toml",
            "options_menu.toml",
            "score_screen.toml",
            "skirmish.toml",
            "skirmish_maps.toml",
            "victorious.toml"
        ]
    );
    for layout in test_dir.names("one/game/client/layouts") {
        Toml::parse::<LayoutFile>(&test_dir.read_text(format!("one/game/client/layouts/{layout}")))
            .unwrap();
    }
    let end = Toml::parse::<EndFile>(&test_dir.read_text("one/game/client/end.toml")).unwrap();
    assert_eq!(end.banners.shown_ms, 4000);
    assert_eq!(end.score.rows().len(), 1);
    assert_eq!(end.score.picks().unwrap().icons.len(), 1);
    let shell =
        Toml::parse::<ShellFile>(&test_dir.read_text("one/game/client/shell.toml")).unwrap();
    assert_eq!(shell.main_menu().buttons().len(), 11);
    assert_eq!(shell.setup().unwrap().fields().slots.len(), 8);
    assert_eq!(shell.lobby().unwrap().fields().layout.as_str(), "lan_lobby");
    // The fixture's game data and no audio settings: the scroll's slider alone, of its own 50.
    let sliders = &shell.options().unwrap().fields().sliders;
    let own: Vec<(PlayerSetting, f32)> = (sliders.iter())
        .map(|slider| (slider.setting, slider.own))
        .collect();
    assert_eq!(own, [(PlayerSetting::Scroll, 50.0)]);
    // Each texture a model, the terrain or a window draws with once, at its path in the
    // archives, as its conversion gives it: the model's rock, the terrain's sand, whose TGA is
    // the sign's, and the sign, which the end's windows draw, whose bytes the package stores
    // once with the sand's.
    let [rock, sign] = ktx2();
    assert_eq!(
        test_dir.names("one/game/client/textures/art/textures"),
        ["rock.ktx2"]
    );
    let index = test_dir.read_text("one/game/package.index");
    let hash = |path: &str| {
        let line = index.lines().find(|line| line.ends_with(path)).unwrap();
        line.split(' ').next().unwrap().to_owned()
    };
    assert_eq!(
        hash(" client/textures/art/textures/sign.ktx2"),
        hash(" client/textures/art/terrain/tsand.ktx2")
    );
    assert_eq!(
        test_dir.read("one/game/client/textures/art/textures/rock.ktx2"),
        rock
    );
    assert_eq!(
        test_dir.read("one/game/client/textures/art/terrain/tsand.ktx2"),
        sign
    );
}

#[test]
fn an_install_of_no_map_the_game_lists_does_not_import() {
    // The install holds a map outside a directory of its name alone, which the game lists not;
    // its mode, load-checked alone, needs a map and names none, so a match never loads it.
    let test_dir = TestDir::new();
    fixture_of(&test_dir, FixtureMap::Absent);
    let known = version_of(&test_dir);
    let zero_hour = ZeroHour::open_among(&test_dir.path("zh"), known).unwrap();
    let refused = zero_hour.write(&test_dir.path("one")).unwrap_err();
    assert!(
        matches!(&refused, ZeroHourError::LoadMode { error }
            if matches!(&*error.problem, LoadProblem::MapNeeded(named) if named.is_empty())),
        "{refused:?}"
    );
}

#[test]
fn an_install_of_two_maps_of_one_name_or_of_an_unknown_version_does_not_import() {
    let test_dir = TestDir::new();
    fixture(&test_dir);
    // A second directory whose name gives `fixture_map` is refused.
    test_dir.write(
        "zh/c.BIG",
        big(&[
            ("c.ini", b"c"),
            ("Maps\\Fixture_Map\\Fixture_Map.map", &packed_map()),
        ]),
    );
    let known = version_of(&test_dir);
    let clash = ZeroHour::open_among(&test_dir.path("zh"), known).unwrap();
    assert!(matches!(
        clash.write(&test_dir.path("three")),
        Err(ZeroHourError::MapNameClash { first, second })
            if first.as_str() == "maps\\fixture map\\fixture map.map"
                && second.as_str() == "maps\\fixture_map\\fixture_map.map"
    ));

    // An archive of other bytes is no version the importer knows; the install is closed first,
    // as Windows replaces no file a program holds open.
    drop(clash);
    test_dir.write("zh/c.BIG", b"BIGF");
    assert!(matches!(
        ZeroHour::open_among(&test_dir.path("zh"), known),
        Err(ZeroHourError::Archive { .. })
    ));
    test_dir.write("zh/c.BIG", big(&[("c.ini", b"C")]));
    assert!(matches!(
        ZeroHour::open_among(&test_dir.path("zh"), known),
        Err(ZeroHourError::UnknownVersion {
            file,
            difference: VersionDifference::OtherBytes,
        }) if file == "c.big"
    ));
}

#[test]
fn an_import_writes_each_model_once_and_each_object_s_models() {
    let test_dir = TestDir::new();
    fixture(&test_dir);
    let known = version_of(&test_dir);
    let zero_hour = ZeroHour::open_among(&test_dir.path("zh"), known).unwrap();
    let imported = zero_hour.write(&test_dir.path("one")).unwrap();
    // Each model the objects name once, as its conversion gives it; and
    // each object's models with the nodes its default look hides. The tank's turret is hidden
    // with the flash on the bone below it, which its muzzle flash hides as well; the crate's
    // box and the marker's `NULL` draw nothing; the tank's aggregate, the emitter, the absent
    // model, the tank's really damaged model and the tree's, which the fixture install lacks,
    // are skipped, in the order of their objects' names.
    let skipped: Vec<SkippedModel> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::Model(skipped) => Some(skipped.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        skipped,
        [
            SkippedModel {
                name: "tank.smoke".to_owned(),
                reason: SkipReason::Aggregate,
            },
            SkippedModel {
                name: "absent".to_owned(),
                reason: SkipReason::Missing,
            },
            SkippedModel {
                name: "spray".to_owned(),
                reason: SkipReason::Emitter,
            },
            SkippedModel {
                name: "tank_d".to_owned(),
                reason: SkipReason::Missing,
            },
            SkippedModel {
                name: "ptoak01".to_owned(),
                reason: SkipReason::Missing,
            },
        ]
    );
    // The flash's texture is in no archive: its triangle is untextured, and the import says so;
    // as the water's, which the fixture map's pond draws, is in none either.
    let textures: Vec<&str> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::Texture(texture) => Some(texture.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(textures, ["TWWater01.tga", "gone.tga"]);
    // The rocks, a fence 10 m long at a scale of 2, draw the rock moved 5 m back from the middle
    // of their line, 2.5 at their scale (09-zero-hour.md, A fence is a line).
    assert_eq!(
        test_dir.names("one/game/client/models"),
        ["rock01.glb", "rock01@x-2.5.glb", "tank.glb"]
    );
    let install = Install::open(&test_dir.path("zh")).unwrap();
    let mut assets = ModelAssets::new(&install);
    let Ok(Converted::Model(tank)) = ModelImport::convert("tank", &mut assets) else {
        panic!("the tank converts");
    };
    assert_eq!(
        test_dir.read("one/game/client/models/tank.glb"),
        tank.glb.encode()
    );
    let Ok(Converted::Model(mut rock)) = ModelImport::convert("rock01", &mut assets) else {
        panic!("the rock converts");
    };
    rock.glb.moved([-2.5, 0.0, 0.0]);
    assert_eq!(
        test_dir.read("one/game/client/models/rock01@x-2.5.glb"),
        rock.glb.encode()
    );

    // Only a unit type's look is written (09-zero-hour.md, A look is a unit type's): the 12 of
    // the fixture's objects that no map places, no start makes, no command set builds and no
    // weapon fires go, the tank's among them, and with it the one animation its states name, its
    // aim's, which no other look names, so the package holds no animation; its walk's, of a
    // hierarchy no file holds, is dropped as it converts.
    let unnamed = imported
        .losses
        .iter()
        .filter(|loss| matches!(loss, ImportLoss::UnnamedLooks { .. }));
    assert_eq!(
        unnamed.collect::<Vec<_>>(),
        [&ImportLoss::UnnamedLooks { looks: 12 }]
    );
    assert!(matches!(
        ConvertedAnimation::of("tank.tank_aim", &mut assets),
        Ok(ConvertedAnimation::Glb { .. })
    ));
    assert!(matches!(
        DirEntries::read(&test_dir.path("one/game/client/animations")),
        Err(PathError {
            error: ReadError::Missing,
            ..
        })
    ));
    let dropped: Vec<&Dropped<AnimationDropCause>> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::Animation(dropped) => Some(dropped),
            _ => None,
        })
        .collect();
    assert_eq!(
        dropped,
        [&Dropped::of(
            "ghost.ghost_walk",
            AnimationDropCause::NoHierarchy
        )]
    );
    let states: Vec<&DroppedStates> = imported
        .losses
        .iter()
        .filter_map(|loss| match loss {
            ImportLoss::States(dropped) => Some(dropped),
            _ => None,
        })
        .collect();
    // The states dropped, each look's own: of a draw module that draws no model, the tank's and
    // its camo's debris, the camo's once though it drops as its own look and as the pair's
    // variation, and the crate's, the marker's and the stump's only module; and of an object
    // whose default model the package lacks, the ghost's, the hydrant's and the tree's.
    let dropped = |object: &str, cause, states| DroppedStates {
        object: object.to_owned(),
        cause,
        states,
    };
    let (undrawn, missing) = (StateDropCause::Undrawn, StateDropCause::Missing);
    assert_eq!(
        states,
        [
            &dropped("Crate", undrawn, 1),
            &dropped("Ghost", missing, 1),
            &dropped("Hydrant", missing, 1),
            &dropped("Marker", undrawn, 1),
            &dropped("Stump", undrawn, 1),
            &dropped("Tank", undrawn, 1),
            &dropped("TankCamo", undrawn, 1),
            &dropped("Tree", missing, 1),
        ]
    );
    // Each model's top, at its scale, on glTF's axes, `(x, y, z)` as `(x, z, −y)`. The tank's:
    // its hull flat at 0; its turret's pivot 3 up, its half turn about `y` keeping heights, and
    // its mesh's triangle 5 up in it, so 8, its vertex no triangle draws, 9 up, not written; the
    // flash on the turret's bone, 3 up, its triangle flat; its skin's vertices 3, 3 and 4 up. So
    // 8 whole, and 4 of its turret and flash hidden. The rock's triangle is 1 m tall.
    let scaled = |name: &str, scale: f32, hide: &[&str]| ClientModel {
        rounds: Vec::new(),
        stock: Vec::new(),
        model: PackagePath::parse(&format!("client/models/{name}.glb")).unwrap(),
        scale: ModelScale::new(scale).unwrap(),
        hide: hide.iter().map(|&node| node.to_owned()).collect(),
        top: ModelTop::new(match (name, hide.contains(&"tank.turret")) {
            ("tank", false) => 8.0,
            ("tank", true) => 4.0,
            _ => scale,
        }),
        upgrades: Vec::new(),
        bone: None,
    };
    let model = |name: &str, hide: &[&str]| scaled(name, 1.0, hide);
    let unit = ClientUnit::still;
    // No fixture object gives a `RadarPriority`, a garrison or a capture, so the minimap shows
    // none of them.
    // The looks of the unit types alone stay, each the look it is of its object.
    let typed = [
        "americabarracks",
        "americacommandcenter",
        "americainfantrypathfinder",
        "americainfantryranger",
        "americapowerplant",
        "americatankcrusader",
        "americavehicledozer",
        "fortresswall",
        "rocks1",
        "tankshell",
    ];
    let looks = |looks: Vec<(&str, ClientUnit)>| {
        looks
            .into_iter()
            .filter(|(name, _)| typed.contains(name))
            .map(|(name, unit)| {
                let unit = ClientUnit {
                    radar: RadarShown::Never,
                    ..unit
                };
                (DeclaredName::new(name).unwrap(), unit)
            })
            .collect()
    };
    // The tank's states: its default, of its turret hidden, and with it the flash below; its
    // really damaged state, of a model the package lacks, so of none; and its night state, which
    // shows its turret, but not its first slot's muzzle flash, which each shot of its one barrel
    // of no recoil bone shows for a frame, 33 ms. Its debris module draws no model, so its look
    // has no draw of it. Its turret turns the node of its bone `Turret`, the model's pivot
    // `TURRET`, as the converted model names it; its red reskin's own draw module names no
    // turret.
    let hidden = || vec![model("tank", &["tank.turret", "tank.flash"])];
    // Each of its tank models shows its turret and hides its flash by its armor's sub-object
    // upgrade, which the condition of the upgrade's tag tests; of a state whose slot flashes at
    // it, the flash stays hidden, so out of the upgrade.
    let armor = DeclaredName::new("upgrade_americacompositearmor_subobjects").unwrap();
    let armored = |models: Vec<ClientModel>, hide: &[&str]| -> Vec<ClientModel> {
        let upgrade = NodeUpgrade {
            condition: armor.clone(),
            show: vec!["tank.turret".to_owned()],
            hide: hide.iter().map(|&node| node.to_owned()).collect(),
        };
        let armored = |model| ClientModel {
            upgrades: vec![upgrade.clone()],
            ..model
        };
        models.into_iter().map(armored).collect()
    };
    // The tank's own draw module shows its first slot's rounds, of its `WeaponHideShowBone`
    // `Turret`: one round of the turret, but the flash on its child pivot; its third slot names
    // no bone of rounds; its red reskin's module shows none.
    let rounded = |models: Vec<ClientModel>| -> Vec<ClientModel> {
        let rounds = ClipRounds {
            slot: 0,
            rounds: vec![vec!["tank.turret".to_owned()]],
        };
        let rounded = |model| ClientModel {
            rounds: vec![rounds.clone()],
            ..model
        };
        models.into_iter().map(rounded).collect()
    };
    let state = |sets: &[&[&str]], models, animation| LookState {
        animation,
        ..LookState::new(
            sets.iter()
                .map(|set| {
                    set.iter()
                        .map(|name| DeclaredName::new(name).unwrap())
                        .collect()
                })
                .collect(),
            models,
        )
    };
    // Its default plays its aim once, of the key `rest`, which its other states copy; its really
    // damaged state's idle walk, of a hierarchy no file holds, converts to none, so that state
    // plays none, and it rises by the tank's height, its default sphere's radius of 1 at its
    // scale of 1; its night state's key is `Lit-Up`, `lit_up` in the package. Between the two,
    // the default's copy plays its aim once backwards.
    let aim = |mode| {
        let clip = StateClip {
            animation: PackagePath::parse("client/animations/tank.tank_aim.glb").unwrap(),
            stride: None,
        };
        StateAnimation::new(vec![clip], mode, StatePlay::default())
    };
    let name = declared;
    let keyed = |state: LookState, key: &str| LookState {
        key: Some(name(key)),
        ..state
    };
    let flashing = |state: LookState| LookState {
        fire_bones: vec![FireBone {
            slot: 0,
            model: 0,
            barrels: vec![FireBarrel {
                bone: None,
                flash: Some(BarrelFlash {
                    node: "tank.flash".to_owned(),
                    ms: 33,
                }),
            }],
        }],
        ..state
    };
    let tank = || ClientUnit {
        turret: Some("turret".to_owned()),
        ..ClientUnit::new(vec![
            LookDraw::new(
                vec![
                    keyed(
                        flashing(state(
                            &[&[]],
                            rounded(armored(hidden(), &[])),
                            aim(AnimationMode::Once),
                        )),
                        "rest",
                    ),
                    keyed(
                        LookState {
                            rise: Some(Num::ONE),
                            ..state(&[&["reallydamaged"]], Vec::new(), None)
                        },
                        "rest",
                    ),
                    keyed(
                        flashing(state(
                            &[&["night"]],
                            rounded(armored(vec![model("tank", &["tank.flash"])], &[])),
                            aim(AnimationMode::Once),
                        )),
                        "lit_up",
                    ),
                ],
                Vec::new(),
                vec![
                    LookTransition::new(
                        name("rest"),
                        name("lit_up"),
                        LookShown {
                            models: rounded(armored(hidden(), &[])),
                            animation: aim(AnimationMode::OnceBackwards),
                            rise: None,
                            systems: Vec::new(),
                        },
                    )
                    .unwrap(),
                ],
            )
            .unwrap(),
        ])
    };
    // The rock and its reskin at the rock's scale, which the reskin cannot set; the tree's
    // look as a unit of both its models, and as the client's of its tree draw module's; the
    // fluff's as a unit of its hidden turret, with the flash below it, and as the client's of
    // none. An object of no draw module, of a model of `NONE`, of `NULL` or of a box draws
    // nothing, so its look is empty; one of a model the package lacks has none. The command
    // center's look keeps the angle its build's preview places it at.
    let rock = || unit(vec![scaled("rock01", 1.5, &[])]);
    let empty = || ClientUnit::new(Vec::new());
    let objects = ObjectIni::of(&[]);
    let flags = LookFlags::of(&GameDataIni::default(), &RulesNames::default(), &objects).unwrap();
    let test = |flag: &str| {
        let FlagCondition { name, test } = flags.condition(flag).unwrap();
        (name, test.expect("a tested flag"))
    };
    let armed = |slots: &[&str]| ClientUnit {
        weapons: slots
            .iter()
            .map(|weapon| vec![DeclaredName::new(weapon).unwrap()])
            .collect(),
        ..empty()
    };
    // The panels of the sets: each converted button at its place, the command center's rally at
    // its 13, its second research of one action and the barracks' wall left out (12-client.md,
    // A look places its buttons).
    let declared = declared;
    let panel = |places: &[(u8, &str)]| {
        let places = places.iter().map(|&(place, button)| PanelPlace {
            place: NonZeroU8::new(place).unwrap(),
            button: match button {
                "rally" => PanelButton::Command(PanelCommand::Rally),
                action => PanelButton::Action(declared(action)),
            },
        });
        PanelPlaces::try_from(places.collect::<Vec<_>>()).unwrap()
    };
    let swaying = |frame, model| ObjectLook {
        sway: Some(Breeze::START.sway(frame)),
        ..ObjectLook::new(vec![model])
    };
    let expected = ClientUnits::new(ClientUnitsFields {
        units: looks(vec![
            (
                "americabarracks",
                ClientUnit {
                    panel: panel(&[
                        (1, "train_americainfantryranger"),
                        (2, "train_americainfantrypathfinder"),
                        (6, "build_americapowerplant"),
                        (7, "research_upgrade_americarangerflashbang"),
                        (8, "research_upgrade_americabarrackswalls"),
                    ]),
                    ..empty()
                },
            ),
            (
                "americacommandcenter",
                ClientUnit {
                    placement_angle: Some(Num::int(-135)),
                    turret: None,
                    panel: panel(&[
                        (1, "train_americavehicledozer"),
                        (2, "research_upgrade_americacompositearmor"),
                        (13, "rally"),
                    ]),
                    ..empty()
                },
            ),
            ("americafirebase", empty()),
            ("americainfantrypathfinder", empty()),
            // The Ranger's rifle, of both its sets, in slot A, its upgrade set's bolt and its
            // starting set's pistol in slot B and its flamer in C, the groups its look's attack
            // conditions test; the Crusader's cannon in A and its rifle of no crate level in B.
            (
                "americainfantryranger",
                ClientUnit {
                    weapons: [
                        &["weapon_rangerrifle"][..],
                        &["weapon_bolt_if_u", "weapon_pistol_if_nu"],
                        &["weapon_flamer_if_u"],
                    ]
                    .map(|group| group.iter().map(|&weapon| declared(weapon)).collect())
                    .to_vec(),
                    ..empty()
                },
            ),
            ("americapowerplant", empty()),
            (
                "americatankcrusader",
                armed(&["weapon_tankcannon", "weapon_rangerrifle_if_nc1"]),
            ),
            (
                "americavehicledozer",
                ClientUnit {
                    panel: panel(&[(1, "build_americapowerplant"), (3, "build_americabarracks")]),
                    ..empty()
                },
            ),
            ("bush", unit(hidden())),
            ("crate", empty()),
            ("fortresswall", empty()),
            ("marker", empty()),
            (
                "oak",
                ClientUnit::new(vec![
                    LookDraw::still(vec![model("tank", &[])]),
                    LookDraw::still(vec![model("rock01", &[])]),
                ]),
            ),
            ("rock", rock()),
            ("rockred", rock()),
            (
                "rocks1",
                unit(vec![ClientModel {
                    model: PackagePath::parse("client/models/rock01@x-2.5.glb").unwrap(),
                    ..scaled("rock01", 2.0, &[])
                }]),
            ),
            ("stump", empty()),
            ("tank", tank()),
            ("tankcamo", tank()),
            // The pair draws no model of its own, and each of its variations the look of its
            // object, its turret's node among it
            // (12-client.md, A look varies by its unit's variation).
            (
                "tankpair",
                ClientUnit {
                    variations: vec![
                        LookVariation {
                            draws: tank().draws,
                            turret: tank().turret,
                            turret_pitch: tank().turret_pitch,
                            tires: None,
                        },
                        LookVariation {
                            draws: unit(armored(vec![model("tank", &[])], &["tank.flash"])).draws,
                            turret: None,
                            turret_pitch: None,
                            tires: None,
                        },
                    ],
                    ..empty()
                },
            ),
            (
                "tankred",
                unit(armored(vec![model("tank", &[])], &["tank.flash"])),
            ),
            ("tankshell", empty()),
        ]),
        conditions: ["night", "reallydamaged"]
            .map(test)
            .into_iter()
            .chain([(armor.clone(), ConditionTest::Tag { tag: armor.clone() })])
            .collect(),
        // The tree sways in the world's frame, the rock of a `SwayClientUpdate` and its reskin in
        // their own, each by the breeze a match starts with.
        objects: [
            ("bush", ObjectLook::new(vec![model("tank", &[])])),
            ("oak", swaying(SwayFrame::World, model("rock01", &[]))),
            ("rock", swaying(SwayFrame::Own, scaled("rock01", 1.5, &[]))),
            (
                "rockred",
                swaying(SwayFrame::Own, scaled("rock01", 1.5, &[])),
            ),
        ]
        .into_iter()
        .map(|(name, look)| (DeclaredName::new(name).unwrap(), look))
        .collect(),
        // The buttons' keys, the letters their labels mark, the dozer's `d` and the barracks'
        // `r`, and the dozer's description; the fixture maps no image, so none has an icon.
        actions: BTreeMap::from([
            (
                declared("build_americabarracks"),
                ActionLook {
                    key: Some(Key::KeyR),
                    ..ActionLook::default()
                },
            ),
            (
                declared("train_americavehicledozer"),
                ActionLook {
                    key: Some(Key::KeyD),
                    description: TextId::new("tip-action-train-americavehicledozer"),
                    ..ActionLook::default()
                },
            ),
        ]),
    })
    .unwrap();
    assert_eq!(
        Toml::parse::<ClientUnits>(&test_dir.read_text("one/game/client/units.toml")).unwrap(),
        expected
    );

    // Two objects whose names give one unit type, each with a model, are refused. The install is
    // closed first, as Windows replaces no file a program holds open.
    drop(assets);
    drop(install);
    drop(zero_hour);
    let clash = "Object Rock!\nDraw = W3DPropDraw M\nModelName = Rock01\nEnd\nEnd\nObject Rock?\nDraw = W3DPropDraw M\nModelName = Rock01\nEnd\nEnd\n";
    test_dir.write(
        "zh/c.BIG",
        big(&[
            ("c.ini", b"c"),
            ("Data\\INI\\Object\\Clash.ini", clash.as_bytes()),
        ]),
    );
    let known = version_of(&test_dir);
    let clash = ZeroHour::open_among(&test_dir.path("zh"), known).unwrap();
    let taken = NameClash {
        space: NameSpace::UnitType,
        first: "Rock!".to_owned(),
        second: "Rock?".to_owned(),
    };
    let refused = clash.write(&test_dir.path("two"));
    assert!(
        matches!(&refused, Err(ZeroHourError::Name(NameError::Clash(held))) if *held == taken),
        "{refused:?}"
    );
}

#[test]
fn a_types_bones_stand_as_its_first_variations_first_animation_places_them() {
    // The tank's turret bone, `(1, 2, 3)` turned a half turn about `z`, which its aim's first
    // frame leaves as it is: on glTF's axes `(x, z, −y)`, `(1, 3, −2)`. It names no `Barrel`
    // pivot, its pitch bone, and no launch bone, so no barrels. The pair of variations takes its
    // first's, the reskin's, which are the tank's; the red reskin's draw names no turret.
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let rules = ZeroHourRules::read(&install).unwrap();
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    let tank = ModelBones {
        pivot: UnitOffset::new([1, 3, -2].map(Num::int)),
        ..ModelBones::default()
    };
    let bones: Vec<(&str, &ModelBones)> = stores
        .additions
        .iter()
        .filter_map(|(name, added)| Some((name.declared().as_str(), added.bones.as_ref()?)))
        .collect();
    assert_eq!(
        bones,
        [("tank", &tank), ("tankcamo", &tank), ("tankpair", &tank)]
    );
}

#[test]
fn a_fault_of_one_objects_look_or_bones_drops_that_part_alone() {
    // The frame of a unit holds 2048 either way, and a number below 2³⁹ = 549755813888. The
    // tank's turret bone is `(1, 2, 3)`, so at a scale of 682 its `z` is 2046, and at 683 2049,
    // past the frame. `Fast` plays its aim from twice its speed to once, a range out of order;
    // `Far`, the pair's second variation, strides 2³⁹ a cycle.
    let turreted = |name: &str, lines: &str| {
        format!(
            "Object {name}\n{lines}  Draw = W3DModelDraw M\n    DefaultConditionState\n      \
             Model = TANK\n      Turret = Turret\n    End\n  End\nEnd\n"
        )
    };
    let animated = |name: &str, lines: &str| {
        format!(
            "Object {name}\n  Draw = W3DModelDraw M\n    DefaultConditionState\n      \
             Model = TANK\n{lines}    End\n    ConditionState = NIGHT\n      Model = TANK\n    \
             End\n  End\nEnd\n"
        )
    };
    let objects = [
        turreted("Wide", "  Scale = 682\n"),
        turreted("Wider", "  Scale = 683\n"),
        animated(
            "Fast",
            "      Animation = TANK.TANK_AIM\n      AnimationSpeedFactorRange = 2.0 1.0\n",
        ),
        animated("Near", ""),
        animated("Far", "      Animation = TANK.TANK_AIM 549755813888\n"),
        "Object Pair\n  BuildVariations = Near Far\nEnd\n".to_owned(),
    ]
    .concat();
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    let looks = models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    // The wider tank keeps its look and reads no bone; the wide one's pivot is on glTF's axes,
    // `(x, z, −y)` of `(682, 1364, 2046)`.
    let bones = |unit: &str| stores.additions.get(&TypeName::named(unit))?.bones.clone();
    let wide = ModelBones {
        pivot: UnitOffset::new([682, 2046, -1364].map(Num::int)),
        ..ModelBones::default()
    };
    assert_eq!(bones("wide"), Some(wide));
    assert_eq!(bones("wider"), None);
    let bound = stores.losses.dropped(|loss| match loss {
        ImportLoss::Bones(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(bound, [("Wider", BoneDropCause::Bound)]);
    // The looks of `Far` and `Fast` drop, each of its two states, in the objects' order; `Far`
    // drops again as the pair's variation, which draws as the pair, of no draw, where `Near`
    // draws its own, and its states are one loss.
    let drawn: Vec<&str> = looks.units.keys().map(DeclaredName::as_str).collect();
    assert_eq!(drawn, ["near", "pair", "wide", "wider"]);
    let dropped = |object: &str| {
        ImportLoss::States(DroppedStates {
            object: object.to_owned(),
            cause: StateDropCause::Number,
            states: 2,
        })
    };
    let states = stores.losses.losses().iter();
    let states: Vec<_> = states
        .filter(|loss| matches!(loss, ImportLoss::States(_)))
        .cloned()
        .collect();
    assert_eq!(states, [dropped("Far"), dropped("Fast")]);
    let [near, pair] = ["near", "pair"].map(|unit| &looks.units[&DeclaredName::new(unit).unwrap()]);
    let variations: Vec<&[LookDraw]> = (pair.variations.iter())
        .map(|variation| variation.draws.as_slice())
        .collect();
    assert_eq!(variations, [near.draws.as_slice(), pair.draws.as_slice()]);
    assert_eq!((near.draws.len(), pair.draws.len()), (1, 0));
}

#[test]
fn a_truck_draws_tires_are_its_looks_by_their_axles_and_sides() {
    // Of the tank's pivots `turret`, `muzzlefx01` and `roottransform`: the truck's front left
    // turns alone, its right missing; its rear pair goes with its left missing; its mid front
    // pair turns both; its mid rear goes with its right missing; and its mid mid turns both. It
    // spins 0.25 rad a metre and slides 0.25 × 2 = 0.5 rad a step, its spray a system the
    // install defines. The tank truck reads no mid mid pair, its rear left turns alone, and it
    // slides none, its spray a system of none. The plain draw and the truck of no tire its model
    // has turn none. A pair's second variation turns its own tires, its first the parent's none.
    let object = |name: &str, draw: &str, lines: &str| {
        format!(
            "Object {name}\n  Draw = {draw} M\n    DefaultConditionState\n      Model = TANK\n    \
             End\n{lines}  End\nEnd\n"
        )
    };
    let truck = "    LeftFrontTireBone = Turret\n    RightFrontTireBone = Gone\n    \
                 RightRearTireBone = MuzzleFX01\n    MidLeftFrontTireBone = MuzzleFX01\n    \
                 MidRightFrontTireBone = RootTransform\n    MidLeftRearTireBone = Turret\n    \
                 MidLeftMidTireBone = RootTransform\n    MidRightMidTireBone = Turret\n    \
                 TireRotationMultiplier = 0.25\n    PowerslideRotationAddition = 2\n    \
                 PowerslideSpray = Spray\n";
    let tank_truck = "    LeftRearTireBone = Turret\n    MidLeftMidTireBone = RootTransform\n    \
                      MidRightMidTireBone = Turret\n    TireRotationMultiplier = 0.5\n    \
                      PowerslideRotationAddition = 2\n    PowerslideSpray = Nothing\n";
    let objects = [
        object("Truck", "W3DTruckDraw", truck),
        object("Quad", "W3DTankTruckDraw", tank_truck),
        object("Plain", "W3DModelDraw", "    LeftFrontTireBone = Turret\n"),
        object("Bare", "W3DTruckDraw", "    LeftFrontTireBone = Gone\n"),
        "Object Pair\n  BuildVariations = Plain Quad\nEnd\n".to_owned(),
    ]
    .concat();
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    rules
        .particles
        .read(b"ParticleSystem Spray\nEnd\n")
        .unwrap();
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    let looks = models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    let look = |unit: &str| &looks.units[&DeclaredName::new(unit).unwrap()];
    let tire = |node: &str, axle, side| Tire {
        node: node.to_owned(),
        axle,
        side,
    };
    let half = Num::HALF;
    assert_eq!(
        look("truck").tires,
        Some(TireLook {
            nodes: vec![
                tire("turret", Axle::Front, WheelSide::Left),
                tire("muzzlefx01", Axle::Front, WheelSide::Left),
                tire("roottransform", Axle::Front, WheelSide::Right),
                tire("roottransform", Axle::Rear, WheelSide::Left),
                tire("turret", Axle::Rear, WheelSide::Right),
            ],
            spin: Num::QUARTER,
            slide: half,
        })
    );
    let quad = TireLook {
        nodes: vec![tire("turret", Axle::Rear, WheelSide::Left)],
        spin: half,
        slide: Num::ZERO,
    };
    assert_eq!(look("quad").tires, Some(quad.clone()));
    assert_eq!([&look("plain").tires, &look("bare").tires], [&None, &None]);
    let pair = look("pair");
    assert_eq!(pair.tires, None);
    let varied: Vec<_> = pair
        .variations
        .iter()
        .map(|variation| &variation.tires)
        .collect();
    assert_eq!(varied, [&None, &Some(quad)]);
}

#[test]
fn a_crushed_types_look_says_how_a_tread_rides_it_by_its_kinds() {
    // A soldier and a sandbag, infantry and low overlappable, each crushed, are ridden flat at
    // 0.5; a crushed car over its body; a crushed bush, shrubbery, and a car of level 4, which no
    // crusher passes, not at all, nor a car of no level, as uncrushable; and a parent of build
    // variations as its first chassis, a crushed car (09-zero-hour.md, The import says how each
    // type is ridden).
    let object = |name: &str, lines: &str| {
        format!(
            "Object {name}\n  Draw = W3DModelDraw M\n    DefaultConditionState\n      Model = TANK\n    \
             End\n  End\n{lines}End\n"
        )
    };
    let objects = [
        object("Soldier", "  KindOf = INFANTRY\n  CrushableLevel = 0\n"),
        object(
            "Sandbag",
            "  KindOf = LOW_OVERLAPPABLE\n  CrushableLevel = 1\n",
        ),
        object("Car", "  KindOf = VEHICLE\n  CrushableLevel = 1\n"),
        object("Bush", "  KindOf = SHRUBBERY\n  CrushableLevel = 0\n"),
        object("Truck", "  KindOf = VEHICLE\n  CrushableLevel = 4\n"),
        object("Plain", "  KindOf = VEHICLE\n"),
        "Object Pair\n  BuildVariations = Car Plain\nEnd\n".to_owned(),
    ]
    .concat();
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let rules = ZeroHourRules::of_objects(ObjectIni::of(&[&objects]));
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    let looks = models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    let ridden = |unit: &str| looks.units[&DeclaredName::new(unit).unwrap()].ridden;
    let flat = Some(Ridden::Flat(Num::HALF));
    assert_eq!([ridden("soldier"), ridden("sandbag")], [flat; 2]);
    assert_eq!(ridden("car"), Some(Ridden::Over));
    assert_eq!(
        [ridden("bush"), ridden("truck"), ridden("plain")],
        [None; 3]
    );
    assert_eq!(ridden("pair"), Some(Ridden::Over));
}

#[test]
fn a_portable_structures_model_is_drawn_at_its_carriers_bone_while_its_upgrades_tag_holds() {
    // A carrier of the tank's model whose upgrade makes a turret, of the tank's model too, drawn
    // at its container's `Turret` bone: each of the carrier's states draws the turret's model at
    // that bone, hidden from its root down, the tank's `RootTransform`, but while the carrier
    // holds the upgrade's tag (12-client.md, A model may be drawn at another's bone).
    // The turret's first slot flashes the tank's `MuzzleFX`, which its model hides as the turret's
    // state does, and which waits, of the turret's own slot, for the slots its weapons take
    // (12-client.md, A carried model's barrels are its carrier's). It launches from the bone
    // of its state drawn as it fires, its `FIRING_A`'s `TURRET`, numbered for none of that
    // state's bones, as `getProjectileLaunchOffset`
    // takes it: a half turn about `z` at (1, 2, 3); drawn at the carrier's `TURRET`, the same
    // pose, it stands at (1, 2, 3) + (−1, −2, 3) = (0, 0, 6), its two half turns none, so along
    // `x`: on glTF's axes (0, 6, 0), where its default state's `MUZZLEFX01`, 1 up the `TURRET`
    // pivot's `y`, stands at (0, 1, 6), (0, 6, −1). Its state's steam is not drawn with its
    // carrier.
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let mut rules = ZeroHourRules::read(&install).unwrap();
    let carried = "Object Carrier
  Draw = W3DModelDraw ModuleTag_01
    DefaultConditionState
      Model = Tank
    End
  End
  Behavior = ObjectCreationUpgrade ModuleTag_02
    UpgradeObject = OCL_Turret
    TriggeredBy = Upgrade_Turret
  End
End
Object Turret
  KindOf = PORTABLE_STRUCTURE
  Draw = W3DDependencyModelDraw ModuleTag_01
    AttachToBoneInContainer = Turret
    DefaultConditionState
      Model = Tank
      WeaponMuzzleFlash = PRIMARY MuzzleFX
      WeaponLaunchBone = PRIMARY MuzzleFX
      ParticleSysBone = MuzzleFX01 Steam
    End
    ConditionState = FIRING_A
      WeaponMuzzleFlash = PRIMARY Turret
      WeaponLaunchBone = PRIMARY Turret
    End
  End
End
";
    // Two carriers more, of a scale: the turret's barrel stands at the carrier's bone at that
    // scale and 3 past it, `(s − 1, 2s − 2, 3s + 3)`, so within the unit frame's 2048 at 681,
    // `(680, 1360, 2046)`, and past it at 682, where the carrier drops what it carries.
    let scaled = |name: &str, scale: u32| {
        let carrier = carried.split("Object Turret").next().unwrap();
        carrier.replace(
            "Object Carrier\n",
            &format!("Object {name}\n  Scale = {scale}\n"),
        )
    };
    let carried = [
        carried.to_owned(),
        scaled("Hauler", 681),
        scaled("Heavy", 682),
    ]
    .concat();
    let carried = carried.as_str();
    rules.set_objects(ObjectIni::of(&[carried]));
    let list = "ObjectCreationList OCL_Turret\n  CreateObject\n    ObjectNames = Turret\n    \
                ContainInsideSourceObject = Yes\n  End\nEnd\n";
    rules.creation_lists.read(list.as_bytes()).unwrap();
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    let looks = models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    let carrier = Toml::write(&looks.units[&DeclaredName::new("carrier").unwrap()]);
    let tag = "upgrade_turret_created";
    let attached = format!(
        "model = \"client/models/tank.glb\"\nhide = [\"{root}\", \"tank.flash\"]\n\
         bone = \"turret\"\n\n[[draws.states.models.upgrades]]\ncondition = \"{tag}\"\n\
         show = [\"{root}\"]",
        root = "roottransform"
    );
    assert!(carrier.contains(&attached), "{carrier}");
    let turret = |launch: [i64; 3]| {
        let flash = FireBone {
            slot: 0,
            model: 0,
            barrels: vec![FireBarrel {
                bone: None,
                flash: Some(BarrelFlash {
                    node: "tank.flash".to_owned(),
                    ms: 33,
                }),
            }],
        };
        let launch = BarrelData::new(
            UnitOffset::new(launch.map(Num::int)).unwrap(),
            [Num::ONE, Num::ZERO, Num::ZERO],
        );
        CarriedLook::new(
            DeclaredName::new("turret").unwrap(),
            PackagePath::parse("client/models/tank.glb").unwrap(),
            CarriedParts {
                fire_bones: vec![flash],
                rounds: Vec::new(),
                launches: [vec![launch.unwrap()], Vec::new(), Vec::new()],
            },
        )
    };
    let carried = |unit: &str| {
        let added = stores.additions.get(&TypeName::named(unit));
        added.map_or(&[][..], |added| added.carried.as_slice())
    };
    assert_eq!(carried("carrier"), [turret([0, 6, 0])]);
    assert_eq!(carried("hauler"), [turret([680, 2046, -1360])]);
    assert_eq!(carried("heavy"), []);
    assert!(
        looks
            .conditions
            .contains_key(&DeclaredName::new(tag).unwrap())
    );
    let models_of = |unit: &str| {
        let look = &looks.units[&DeclaredName::new(unit).unwrap()];
        look.draws[0].states()[0].models.len()
    };
    assert_eq!((models_of("hauler"), models_of("heavy")), (2, 1));
    let bound = stores.losses.dropped(|loss| match loss {
        ImportLoss::Bones(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(bound, [("Heavy", BoneDropCause::Bound)]);
    // The turret's steam is not its carriers', counted once.
    let systems = stores.losses.dropped(|loss| match loss {
        ImportLoss::Effect(dropped) => Some(dropped),
        _ => None,
    });
    assert_eq!(systems, [("Turret", EffectDropCause::CarriedSystem)]);
}

#[test]
fn a_states_particle_systems_stand_at_their_bones_and_a_draw_of_systems_alone_stays() {
    // The smoker's default state runs a smoke at its `Turret` bone, the model's pivot `TURRET`,
    // as the converted model names it; a fire at a bone its model lacks, and sparks at `NONE`,
    // each at its unit. Its damaged state copies them and adds steam at `MuzzleFX01`. Its
    // `AnimatedParticleSysBoneClientUpdate` makes its first model draw's systems follow their
    // bones. The wall's segment draws no model, only its fire at its origin, so its draw stays.
    let FixtureInstall {
        test_dir: _held,
        install,
    } = FixtureInstall::new();
    let mut rules = ZeroHourRules::read(&install).unwrap();
    let objects = "Object Smoker
  Draw = W3DModelDraw ModuleTag_01
    DefaultConditionState
      Model = Tank
      ParticleSysBone = Turret SmolderingSmoke
      ParticleSysBone = Missing SmolderingFire
      ParticleSysBone NONE Sparks ; at its origin
    End
    ConditionState = DAMAGED
      ParticleSysBone = MuzzleFX01 Steam
    End
  End
  ClientUpdate = AnimatedParticleSysBoneClientUpdate ModuleTag_02
  End
End
Object Segment
  Draw = W3DModelDraw ModuleTag_01
    DefaultConditionState
      Model = NONE
      ParticleSysBone = None FireWallSegmentSystem
    End
  End
End
";
    rules.set_objects(ObjectIni::of(&[objects]));
    let mut stores = Stores::default();
    let mut models = LooksImport::new(ModelAssets::new(&install), &mut stores);
    let flags = LookFlags::of(&rules.game_data, &rules.names, &rules.objects).unwrap();
    let looks = models
        .units(&rules, &mut ImportNames::default(), &flags)
        .unwrap();
    let system = |system: &str, node: Option<&str>| StateSystem {
        system: DeclaredName::new(system).unwrap(),
        bone: node.map(|node| StateBone {
            model: 0,
            node: node.to_owned(),
        }),
    };
    let defaults = [
        system("smolderingsmoke", Some("turret")),
        system("smolderingfire", None),
        system("sparks", None),
    ];
    let smoker = &looks.units[&DeclaredName::new("smoker").unwrap()].draws[0];
    let states = smoker.states();
    assert_eq!(states[0].systems, defaults);
    let steam = system("steam", Some("muzzlefx01"));
    assert_eq!(states[1].systems, [defaults.as_slice(), &[steam]].concat());
    assert_eq!(smoker.system_bones(), SystemBones::Followed);
    let segment = &looks.units[&DeclaredName::new("segment").unwrap()].draws;
    assert_eq!(segment.len(), 1);
    let fire = system("firewallsegmentsystem", None);
    assert_eq!(segment[0].states()[0].models, []);
    assert_eq!(segment[0].states()[0].systems, [fire]);
    assert_eq!(segment[0].system_bones(), SystemBones::Placed);
}
