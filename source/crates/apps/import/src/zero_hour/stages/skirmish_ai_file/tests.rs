use campfire_progression::PerkData;

use super::*;
use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;
use crate::zero_hour::format::ini::object_ini::ObjectIni;
use crate::zero_hour::format::map::skirmish_scripts::SkirmishScripts;
use crate::zero_hour::format::map::skirmish_scripts::samples::skirmish_scripts;
use crate::zero_hour::loss::import_loss::ImportLoss;
use crate::zero_hour::stages::skirmish_ai_file::ai_script::{AiCall, AiParam, LostName};
use crate::zero_hour::stages::skirmish_start::FactionStart;
use crate::zero_hour::types::imported_type::ImportedType;

/// The objects of the conversion: America's command center, a box of radii 30 and 40 that
/// generates cash, its power plant, a cylinder of 20 built at −45° that leaves a hole of the
/// object `Pit` as it dies, a ranger, a Humvee of no unit type, no Patriot, a supply dock, a
/// structure of a dock module that leaves a hole of no object, and a pile of one that is no
/// structure.
const OBJECTS: &str = "Object AmericaCommandCenter\n  KindOf = STRUCTURE COMMANDCENTER CASH_GENERATOR\n\
    Geometry = BOX\n  GeometryMajorRadius = 30\n  GeometryMinorRadius = 40\nEnd\n\
    Object AmericaPowerPlant\n  KindOf = STRUCTURE\n  Geometry = CYLINDER\n\
    GeometryMajorRadius = 20\n  PlacementViewAngle = -45\n\
    Behavior = RebuildHoleExposeDie D\n    HoleName = Pit\n    HoleMaxHealth = 50\n  End\nEnd\n\
    Object Pit\n  KindOf = STRUCTURE\nEnd\n\
    Object AmericaInfantryRanger\nEnd\n\
    Object AmericaVehicleHumvee\nEnd\n\
    Object SupplyDock\n  KindOf = STRUCTURE\n  Geometry = CYLINDER\n  GeometryMajorRadius = 25\n\
    Behavior = SupplyWarehouseDockUpdate M1\n    StartingBoxes = 400\n  End\n\
    Behavior = RebuildHoleExposeDie D\n    HoleName = Gone\n    HoleMaxHealth = 50\n  End\nEnd\n\
    Object SupplyPile\n  Behavior = SupplyWarehouseDockUpdate M1\n  End\nEnd\n\
    Object House\n  KindOf = STRUCTURE\n  Behavior = GarrisonContain M1\n    ContainMax = 5\n  End\nEnd\n\
    Object Shed\n  KindOf = STRUCTURE\n  Behavior = GarrisonContain M1\n  End\nEnd\n\
    Object Wagon\n  Behavior = GarrisonContain M1\n  End\nEnd\n\
    Object TechOilDerrick\n  KindOf = STRUCTURE TECH_BUILDING\nEnd\n\
    Object TechHut\n  KindOf = TECH_BUILDING\nEnd\n\
    Object TechShack\n  KindOf = STRUCTURE TECH_BUILDING\nEnd\n\
    Object GLATunnelNetwork\n  KindOf = STRUCTURE\n  Behavior = TunnelContain M1\n  End\nEnd\n\
    Object GLATunnelCart\n  Behavior = TunnelContain M1\n  End\nEnd\n";

fn name(text: &str) -> DeclaredName {
    DeclaredName::new(text).unwrap()
}

#[test]
fn an_offset_turns_by_135_degrees_rounded_once() {
    let num = |bits| Num::from_bits(bits);
    let one = Num::ONE;
    // 2²⁴/√2 = 11,863,283.2…, and 2·2²⁴/√2 = 23,726,566.4…; 0 stays 0.
    assert_eq!(
        BuildSpot::turned([one, Num::ZERO]),
        [num(-11_863_283), num(11_863_283)]
    );
    assert_eq!(
        BuildSpot::turned([Num::ZERO, one]),
        [num(-11_863_283), num(-11_863_283)]
    );
    assert_eq!(BuildSpot::turned([one, one]), [num(-23_726_566), Num::ZERO]);
    assert_eq!(BuildSpot::turned([Num::ZERO; 2]), [Num::ZERO; 2]);
    // The integer root agrees with the float's rounding of a sweep of offsets far from a tie.
    for bits in (-(1_i64 << 40)..(1_i64 << 40)).step_by(9_876_543_211) {
        let turned = BuildSpot::over_root_2(num(bits)).to_bits();
        #[expect(clippy::cast_precision_loss, reason = "40 bits fit the mantissa")]
        let expected = (bits as f64 / std::f64::consts::SQRT_2).round();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "the bits of a value of 40 bits"
        )]
        let expected = expected as i64;
        assert_eq!(turned, expected, "{bits}");
    }
}

#[test]
fn a_faction_keeps_its_sides_build_list_scripts_and_teams() {
    let mut rules = ZeroHourRules::of_objects(ObjectIni::of(&[OBJECTS]));
    rules.ai.read(AI_DATA.as_bytes()).unwrap();
    rules.skirmish = SkirmishScripts::read(&skirmish_scripts()).unwrap();
    // America's default team gives its priority and is no team of the AI's.
    rules.skirmish.teams.push(TeamTemplate {
        name: "teamSkirmishAmerica".to_owned(),
        owner: "SkirmishAmerica".to_owned(),
        priority: 7,
        ..TeamTemplate::default()
    });
    let faction = |faction: &str, side: Option<&str>| FactionStart {
        name: name(faction),
        building: name("americacommandcenter"),
        units: Vec::new(),
        angle: Num::ZERO,
        offset: Num::ZERO,
        inner: Num::ZERO,
        outer: Num::ZERO,
        side: side.map(str::to_owned),
        base_side: None,
        locked: false,
    };
    // A faction of no side has none; one of a side of no information, scripts or list, empty.
    let start = SkirmishStart {
        factions: vec![
            faction("america", Some("America")),
            faction("china", Some("China")),
            faction("civilian", None),
        ],
    };
    let typed = [
        "AmericaCommandCenter",
        "AmericaPowerPlant",
        "AmericaPowerPlant_Hole",
        "AmericaInfantryRanger",
        "SupplyDock",
        "SupplyPile",
        "House",
        "Wagon",
        "TechOilDerrick",
        "TechHut",
        "GLATunnelNetwork",
        "GLATunnelCart",
    ];
    let types = ImportedTypes::new(
        typed
            .into_iter()
            .map(|object| {
                let object = rules.objects.named(object).unwrap();
                let decoy = ImportedType::decoy(object, &rules.names);
                (TypeName::of(object).unwrap(), decoy)
            })
            .collect(),
    );
    let perk = PerkData {
        cost: None,
        requires: Vec::new(),
        track: None,
        level: None,
        modifier: name("science_paradrop1"),
    };
    let sciences = ScienceImport {
        perks: BTreeMap::from([(name("science_paradrop1"), perk)]),
        ..ScienceImport::default()
    };
    // The cluster mines, of a cursor of 125, made twice, of China's command center and of its
    // general's, a third time of the first's again; the gone power, of a template but no action.
    rules
        .powers
        .read(
            b"SpecialPower SuperweaponClusterMines\n  Enum = SPECIAL_CLUSTER_MINES\n\
        RadiusCursorRadius = 125\nEnd\nSpecialPower SuperweaponGone\nEnd\n",
        )
        .unwrap();
    let mines = "SuperweaponClusterMines";
    let production = ProductionImport::researching("Upgrade_AmericaTOWMissile")
        .with_power(
            "nuke_chinacommandcenter",
            mines,
            "power_superweaponclustermines_2",
        )
        .with_power("chinacommandcenter", mines, "power_superweaponclustermines")
        .with_button(
            "americapowerplant",
            "Command_UpgradeControlRods",
            "research_upgrade_americaadvancedcontrolrods",
        )
        .with_button(
            "americapowerplant_hole",
            "Command_UpgradeControlRods",
            "research_upgrade_americaadvancedcontrolrods_2",
        );
    let sources = SkirmishAiSources {
        rules: &rules,
        start: &start,
        types: &types,
        sciences: &sciences,
        production: &production,
    };
    let mut losses = LossLog::default();
    let file = SkirmishAiFile::convert(sources, &mut losses).unwrap();
    // The values of `AI_DATA`.
    let decimal = |text: &str| text.parse::<Num>().unwrap();
    assert_eq!(
        file.values,
        AiValues {
            structure_s: Num::ZERO,
            team_s: Num::int(10),
            wealthy: Num::int(7000),
            poor: Num::int(2000),
            structures_wealthy_rate: Num::int(2),
            structures_poor_rate: game_float::to_num(0.6).unwrap(),
            teams_wealthy_rate: Num::int(2),
            teams_poor_rate: game_float::to_num(0.6).unwrap(),
            team_resources_to_start: game_float::to_num(0.1).unwrap(),
            recruit_radius: Num::int(500),
            defense_distance: Num::int(150),
            supply_safe_radius: Num::int(300),
            rebuild_delay_s: 30,
            guard_chase_ms: 10_000,
        }
    );
    assert_eq!(
        file.factions.keys().collect::<Vec<_>>(),
        [&name("america"), &name("china")]
    );
    let china = &file.factions[&name("china")];
    assert_eq!(china.gatherers, [0; 3]);
    assert!(china.build_list.is_empty());
    assert!(china.scripts.is_empty());
    assert!(china.teams.is_empty());
    assert_eq!(china.default_priority, 0);
    let america = &file.factions[&name("america")];
    assert_eq!(america.side, "America");
    assert_eq!(america.gatherers, [2, 3, 4]);
    // The Patriot of no object is none.
    assert_eq!(america.base_defense, None);
    // The power plant's offset from the center, (269.25, 181.5), turned: −450.75/√2 and
    // 87.75/√2, whose bits are 5,347,374,904.3… and 1,041,003,100.6…, its north the engine's −z;
    // the center is initially built at no offset, its angle not turned, and its rebuilds of all
    // ones are no bound; the plant's 2 rebuilds are 3 builds, its first among them.
    assert_eq!(
        america.build_list,
        [
            BuildSpot {
                kind: name("americacommandcenter"),
                offset: [Num::ZERO; 2],
                degrees: Num::int(-135),
                builds: None,
                initially_built: true,
                automatic: true,
            },
            BuildSpot {
                kind: name("americapowerplant"),
                offset: [
                    Num::from_bits(-5_347_374_904),
                    Num::from_bits(-1_041_003_101)
                ],
                degrees: Num::int(-45),
                builds: Some(3),
                initially_built: false,
                automatic: false,
            },
        ]
    );
    // The base's center is the middle of the two spots, −2,673,687,452 and −520,501,550.5 bits,
    // the tie to the even; the command center is the farther, √((159.37… + 0.4·50)² + (31.02… +
    // 20)²) = 186.48…, rounded once to the game's f32; its ring 150 beyond turns 4 / 336.48…
    // radians, 0.6811…°, for each unit of a defense's radius.
    assert_eq!(
        america.base,
        BaseCircle {
            center: [Num::from_bits(-2_673_687_452), Num::from_bits(-520_501_550)],
            radius: Num::from_bits(3_128_624_384),
            defense_degrees: Num::from_bits(11_427_273),
        }
    );
    assert_eq!(china.base.radius, Num::ZERO);
    // The structures its names resolved to, of their radii and angles, the dock among them, the
    // only supply source: the pile is no structure.
    let structure = |radius: i64, degrees: i64, cash_generator, hole: Option<&str>| AiStructure {
        radius: Num::int(radius),
        degrees: Num::int(degrees),
        cash_generator,
        hole: hole.map(name),
    };
    // The plant's hole is its type of the import's name; the dock's names no object, so none.
    assert_eq!(
        file.structures,
        BTreeMap::from([
            (name("americacommandcenter"), structure(50, 0, true, None)),
            (
                name("americapowerplant"),
                structure(20, -45, false, Some("americapowerplant_hole"))
            ),
            (name("supplydock"), structure(25, 0, false, None)),
        ])
    );
    assert_eq!(file.supply_sources, [name("supplydock")]);
    // The garrisons: the house, a structure of a garrison, of its room of 5; not the shed, of no
    // type, nor the wagon, no structure; and none of them among the structures the scripts name.
    assert_eq!(file.garrisons, BTreeMap::from([(name("house"), 5)]));
    // The tech buildings: the derrick, a structure of `TECH_BUILDING`; not the hut, no structure,
    // nor the shack, of no type. The tunnels: the network, not the cart, no structure.
    assert_eq!(file.tech_buildings, [name("techoilderrick")]);
    assert_eq!(file.tunnels, [name("glatunnelnetwork")]);
    // Each parameter by its type: the counter's name, the comparison's operator, the integer,
    // the object type's unit type, the point, the perk, the science of no perk lost, the
    // upgrade's modifier, the upgrade of no research lost, the flag, the real, the paths in
    // lower case, the power by its own name, the power of no action lost, the button by its own
    // name and the button of no action lost.
    let text = |text: &str| AiParam::Text(text.to_owned());
    let lost = |lost: &str| {
        AiParam::Lost(LostName {
            lost: lost.to_owned(),
        })
    };
    let top = &america.scripts[0];
    assert_eq!((top.name.as_str(), top.delay_s), ("Top", 5));
    assert_eq!(top.levels, [true; 3]);
    assert_eq!(
        top.conditions[0],
        [AiCall {
            kind: "counter".to_owned(),
            params: vec![text("Count"), text(">="), AiParam::Int(3)],
        }]
    );
    assert_eq!(top.conditions[1][0].kind, "condition_true");
    // Its team's condition names its condition team, the sample's singleton; `Inner` names none.
    assert_eq!(top.conditions[1][1].params, [text("USA Team")]);
    assert_eq!(top.team, "USA Team");
    assert_eq!(america.groups[0].scripts[0].team, "");
    assert_eq!(
        top.actions,
        [AiCall {
            kind: "skirmish_build_building".to_owned(),
            params: vec![text("americapowerplant")],
        }]
    );
    assert_eq!(
        top.actions_false[0].params,
        [
            AiParam::Point([decimal("1.5"), decimal("-2"), decimal("0.25")]),
            text("science_paradrop1"),
            lost("SCIENCE_Gone"),
            text("upgrade_americatowmissile"),
            lost("Upgrade_Gone"),
            AiParam::Flag(true),
            AiParam::Decimal(decimal("2.5")),
            text("center"),
            text("tank3 path"),
            text("SuperweaponClusterMines"),
            lost("SuperweaponGone"),
            text("Command_UpgradeControlRods"),
            lost("Command_Gone"),
        ]
    );
    // The mines keep their actions in order, each once, their cursor's radius and their aim.
    assert_eq!(
        file.powers,
        BTreeMap::from([(
            mines.to_owned(),
            AiPower {
                actions: vec![
                    name("power_superweaponclustermines"),
                    name("power_superweaponclustermines_2"),
                ],
                radius: Num::int(125),
                aim: PowerAim::Mines,
            }
        )])
    );
    // The control rods' button, of the action each type whose command set holds it made.
    assert_eq!(
        file.buttons,
        BTreeMap::from([(
            "Command_UpgradeControlRods".to_owned(),
            BTreeMap::from([
                (
                    name("americapowerplant"),
                    name("research_upgrade_americaadvancedcontrolrods")
                ),
                (
                    name("americapowerplant_hole"),
                    name("research_upgrade_americaadvancedcontrolrods_2")
                ),
            ])
        )])
    );
    let group = &america.groups[0];
    assert_eq!(
        (group.name.as_str(), group.active, group.subroutine),
        ("Group", true, true)
    );
    assert_eq!(group.scripts[0].levels, [false, false, true]);
    // The team's ranger; its Humvee of no unit type dropped.
    let [team] = &*america.teams else {
        panic!("one team");
    };
    assert_eq!(america.default_priority, 7);
    assert_eq!(
        team.units,
        [AiTeamUnits {
            kind: name("americainfantryranger"),
            least: 2,
            most: 4,
        }]
    );
    assert_eq!(
        (team.on_idle.as_str(), &*team.hooks),
        ("Inner", &["Hook".to_owned()][..])
    );
    assert_eq!(team.destroyed_threshold, decimal("0.5"));
    let dropped = |name: &str, cause| ImportLoss::Skirmish(Dropped::of(name, cause));
    assert_eq!(
        losses.losses(),
        [
            dropped("SCIENCE_Gone", SkirmishDropCause::NoPerk),
            dropped("Upgrade_Gone", SkirmishDropCause::NoResearch),
            dropped("SuperweaponGone", SkirmishDropCause::NoPower),
            dropped("Command_Gone", SkirmishDropCause::NoButton),
            dropped("move_to", SkirmishDropCause::NotRun),
            dropped("AmericaVehicleHumvee", SkirmishDropCause::NoType),
            dropped("AmericaPatriotBattery", SkirmishDropCause::NoObject),
        ]
    );
    // The file's TOML holds a decimal as its exact text, a point as three of them.
    let toml = campfire_codec::Toml::write(&file);
    assert!(
        toml.contains("team_resources_to_start = \"0.10000002384185791015625\""),
        "{toml}"
    );
    assert!(
        toml.contains(
            r#"params = [["1.5", "-2", "0.25"], "science_paradrop1", { lost = "SCIENCE_Gone" }"#
        ),
        "{toml}"
    );
}

#[test]
fn a_text_that_reads_as_a_number_is_refused() {
    let rules = ZeroHourRules::default();
    let start = SkirmishStart {
        factions: Vec::new(),
    };
    let types = ImportedTypes::new(BTreeMap::new());
    let sciences = ScienceImport::default();
    let production = ProductionImport::default();
    let sources = SkirmishAiSources {
        rules: &rules,
        start: &start,
        types: &types,
        sciences: &sciences,
        production: &production,
    };
    let mut losses = LossLog::default();
    let names = AiNames {
        sources,
        losses: &mut losses,
        structures: BTreeMap::new(),
        powers: BTreeMap::new(),
        buttons: BTreeMap::new(),
    };
    assert_eq!(names.text("Top").unwrap(), "Top");
    assert!(matches!(
        names.text("-1.5"),
        Err(ZeroHourError::SkirmishParam(text)) if text == "-1.5"
    ));
    // A value of timing no file gives.
    assert!(matches!(
        SkirmishAiFile::convert(sources, &mut LossLog::default()),
        Err(ZeroHourError::SkirmishValue("StructureSeconds"))
    ));
}
