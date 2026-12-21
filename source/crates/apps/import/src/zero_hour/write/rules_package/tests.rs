use campfire_actions::ActionKind;
use campfire_actions::SlotKindData;
use campfire_math::Num;
use campfire_navigation::ModeNavigationData;
use campfire_production::{EmptyPower, LimitData, PowerSpeedData};
use campfire_stats::StatOp;
use campfire_values::{Number, Share, Stat};

use super::*;
use crate::zero_hour::format::ini::damage_type::DamageType;
use crate::zero_hour::format::map::map_script_list::script_kind::ScriptKind;
use crate::zero_hour::map::map_scripts::CallEntryKind;
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierSource;
use crate::zero_hour::stages::skirmish_ai_file::ai_script::AiCall;
use crate::zero_hour::types::text_pattern::TextPattern;

#[test]
fn a_mode_of_no_weapon_armor_or_action_writes_none_of_their_tables() {
    let name = |name| DeclaredName::new(name).unwrap();
    let start = SkirmishStart {
        factions: vec![FactionStart {
            name: name("america"),
            building: name("center"),
            units: vec![name("dozer")],
            angle: Num::ZERO,
            offset: Num::int(2),
            inner: Num::int(3),
            outer: Num::int(5),
            side: None,
            base_side: None,
            locked: false,
        }],
    };
    let money = MoneyChoices {
        values: vec![100],
        default: 100,
    };
    let data = |modifiers: &ModeModifiers| {
        ModeImport {
            start: &start,
            colors: &ColorChoice::default(),
            additions: &Additions::default(),
            production: &ProductionImport::default(),
            combat: &CombatImport::default(),
            veterancy: &VeterancyImport::default(),
            sciences: &ScienceImport::default(),
            contains: &ContainImport::default(),
            start_money: &money,
            retaliation: None,
            guard: &ModeGuardPatch::default(),
            priority: None,
            beacons: None,
            heals: &HealImport::default(),
            modifiers,
            energy: &EnergyImport::default(),
            limits: &LimitImport::default(),
            crates: &CrateImport::default(),
            crush: &CrushImport::default(),
            upgrades: &UpgradeImport::default(),
            drones: &DroneImport::default(),
            cues: &CueImport::new(),
        }
        .data()
    };
    // An empty table would write `actions = {}` into `[params]`, and `armors = {}` under a
    // second `[combat]`.
    let none = data(&ModeModifiers::default());
    let mut written = Toml::parse::<TomlTable>(&none).unwrap();
    for section in ["params", "combat"] {
        let mut table = written
            .take::<TomlTable>(section)
            .unwrap()
            .unwrap_or_default();
        for name in ["actions", "armors", "modifiers"] {
            assert!(table.take_value(name).is_none(), "{none}");
        }
    }
    for name in ["actions", "armors", "modifiers"] {
        assert!(written.take_value(name).is_none(), "{none}");
    }
    // A stage's modifier reads back as the modifier that adds to the rate of fire and gives its
    // tag; a fall's, of no stat, as the one that gives its tag alone.
    let names = RulesNames::default();
    // The retaliation of `AIData.ini`'s values, its aggressors the enemies on the ground; none of
    // a file of none of them.
    let ai = HumanAi {
        distance: Some(200.0),
        radius: Some(120.0),
        chase_ms: Some(10_000),
        inner: Some(1.8),
        outer: Some(2.2),
        scan_ms: Some(500),
        return_scan_ms: None,
    };
    let patch = retaliation(ai, &names).unwrap().unwrap();
    assert_eq!(
        patch,
        ModeRetaliationPatch {
            aggressors: Some(names.enemies_on_ground.clone()),
            distance: Distance::new(Num::int(200)),
            radius: Distance::new(Num::int(120)),
            chase_ms: Some(10_000),
        }
    );
    assert_eq!(retaliation(HumanAi::default(), &names).unwrap(), None);
    // A length below 0 is none the engine holds; one of 0 is.
    let with_radius = |radius| {
        let ai = HumanAi {
            radius: Some(radius),
            ..ai
        };
        retaliation(ai, &names)
    };
    assert!(matches!(with_radius(-1.0), Err(ZeroHourError::Retaliation)));
    let touching = with_radius(0.0).unwrap().unwrap();
    assert_eq!(touching.radius, Some(Distance::ZERO));
    // A shipped speed of 0.5 to 0.8, of a penalty of 1, writes its `[power]` patch, over the
    // rules package's stat and shortage; an import of none writes no `[power]`.
    let half = Share::billionths(500_000_000).unwrap();
    let energy = EnergyImport {
        power: ModePowerPatch {
            speed: Some(PowerSpeedData {
                penalty: Share::ALL,
                min: half,
                max: Share::billionths(800_000_000).unwrap(),
                empty: EmptyPower::None,
                slows: vec![ActionKind::Train, ActionKind::Build],
            }),
            ..ModePowerPatch::default()
        },
        ..EnergyImport::default()
    };
    // A key of the option and one of a count of 1.
    let limits = LimitImport {
        limits: BTreeMap::from([
            (name("jarmen"), LimitData::Count(NonZeroU32::MIN)),
            (
                name("superweapon"),
                LimitData::Option(name("superweapon_limit")),
            ),
        ]),
    };
    let beacons = ModeBeaconPatch {
        unit: Some(name("multiplayerbeacon")),
        most: NonZeroU8::new(3),
    };
    let written = ModeImport {
        start: &start,
        colors: &ColorChoice::default(),
        additions: &Additions::default(),
        production: &ProductionImport::default(),
        combat: &CombatImport::default(),
        veterancy: &VeterancyImport::default(),
        sciences: &ScienceImport::default(),
        contains: &ContainImport::default(),
        start_money: &money,
        retaliation: Some(&patch),
        guard: &guard(ai).unwrap(),
        priority: priority(Some(100.0)).unwrap().as_ref(),
        beacons: Some(&beacons),
        heals: &HealImport {
            struck: Some(names.struck.clone()),
        },
        modifiers: &ModeModifiers::default(),
        energy: &energy,
        limits: &limits,
        crates: &CrateImport::default(),
        crush: &CrushImport::default(),
        upgrades: &UpgradeImport::default(),
        drones: &DroneImport::default(),
        cues: &CueImport::new(),
    }
    .data();
    assert!(
        written.contains("[retaliation]\naggressors = \"enemies:!air_target\"\nchase_ms = 10000\ndistance = \"200\"\nradius = \"120\""),
        "{written}"
    );
    assert!(!none.contains("retaliation"), "{none}");
    // The guard's of the file's values, its ranges' ratios each the f32 the game reads, exactly,
    // the return's scan the rules package's; a mode of none writes no `[guard]`.
    assert!(
        written.contains("[guard]\nchase_ms = 10000\ninner = \"1.7999999523162841796875\"\nouter = \"2.2000000476837158203125\"\nscan_ms = 500\n"),
        "{written}"
    );
    assert!(!none.contains("[guard]"), "{none}");
    // The priorities' step of the file's modifier, 100; one of 0 or below, or of none, writes no
    // `[target_priority]`, as `AI::findClosestEnemy` takes off no point for a modifier of 0, nor
    // does a mode of none.
    assert!(
        written.contains("[target_priority]\nstep = \"100\"\n"),
        "{written}"
    );
    assert_eq!(
        [0.0, -5.0].map(|step| priority(Some(step)).unwrap()),
        [None, None]
    );
    assert_eq!(priority(None).unwrap(), None);
    assert!(matches!(
        priority(Some(f32::INFINITY)),
        Err(ZeroHourError::Priority)
    ));
    assert!(!none.contains("[target_priority]"), "{none}");
    // The beacons, of their unit type and their most; a mode of none writes no `[beacons]`.
    assert!(
        written.contains("[beacons]\nmost = 3\nunit = \"multiplayerbeacon\"\n"),
        "{written}"
    );
    assert!(!none.contains("[beacons]"), "{none}");
    // The struck modifier of the heals is the combat's; a mode of none writes no `[combat]`.
    assert!(
        written.contains("[combat]\nstruck = \"struck\"\n"),
        "{written}"
    );
    assert!(!none.contains("[combat]"), "{none}");
    let below = HumanAi {
        scan_ms: Some(-1),
        ..ai
    };
    assert!(matches!(guard(below), Err(ZeroHourError::Guard)));
    let infinite = HumanAi {
        inner: Some(f32::INFINITY),
        ..ai
    };
    assert!(matches!(guard(infinite), Err(ZeroHourError::Guard)));
    assert!(
        written.contains("[power.speed]\nempty = \"none\"\nmax = \"0.8\"\nmin = \"0.5\"\npenalty = 1\nslows = [\"train\", \"build\"]"),
        "{written}"
    );
    assert!(!none.contains("[power"), "{none}");
    // The limits, and the option of the restriction, of 0 and 1, 0 first; a mode of no limit
    // writes neither.
    assert!(
        written.contains(
            "[limits.jarmen]\ncount = 1\n\n[limits.superweapon]\noption = \"superweapon_limit\"\n"
        ),
        "{written}"
    );
    assert!(
        written.contains("[options.superweapon_limit]\ndefault = 0\nvalues = [0, 1]\n"),
        "{written}"
    );
    assert!(!none.contains("limit"), "{none}");

    // The modifiers the stages gave, each as the engine's modifier reads it.
    let rate = names.rate_of_fire.clone();
    let one = Number::Value(Scalar::Decimal(Num::ONE));
    let stage = ImportedModifier {
        tags: vec![names.continuous_fire[0].clone()],
        ..ImportedModifier::adding([(rate.clone(), one.clone())])
    };
    let fall = ImportedModifier::tagged(&names.continuous_fire_slow);
    let mut given = ModeModifiers::default();
    let stages = ModifierSource::WeaponStage;
    given.insert(stages, name("weapon_w_mean"), stage).unwrap();
    given.insert(stages, name("weapon_w_slow"), fall).unwrap();
    let upgrade = ImportedModifier::default();
    (given.insert(ModifierSource::Upgrade, name("upgrade_w"), upgrade)).unwrap();
    let mut written: TomlTable = Toml::parse(&data(&given)).unwrap();
    let modifiers: ModifiersData = written.take("modifiers").unwrap().unwrap();
    let mean = &modifiers.0[&name("weapon_w_mean")];
    let change = &mean.stats[&rate];
    assert_eq!((change.op, &change.value), (StatOp::Add, &one));
    assert_eq!(mean.tags, [names.continuous_fire[0].clone()]);
    let slow = &modifiers.0[&name("weapon_w_slow")];
    assert!(slow.stats.is_empty());
    assert_eq!(slow.tags, [names.continuous_fire_slow]);
    let upgrade = &modifiers.0[&name("upgrade_w")];
    assert!(upgrade.stats.is_empty());
    assert!(upgrade.tags.is_empty());
    assert_eq!(modifiers.0.len(), 3);
}

#[test]
fn the_rules_package_s_data_declares_each_name_the_import_gives_its_types() {
    // The rules data, as the import ships it, holds the game's damage types in the order of
    // `DamageType`, the life pool and stats, the tags and slot kinds the imported types name,
    // the command buttons' `command` among them, the player resource and the markers' start
    // tag, and the slot kind its types' turrets turn by default.
    let (_, text) = RULES_FILES
        .into_iter()
        .find(|(path, _)| *path == "data/rules.toml")
        .unwrap();
    let mut rules: TomlTable = Toml::parse(std::str::from_utf8(text).unwrap()).unwrap();
    let mut take = |key: &str| rules.take::<TomlTable>(key).unwrap().unwrap();
    let mut combat = take("combat");
    let (stats, pools, tags) = (take("stats"), take("pools"), take("tags"));
    let navigation: ModeNavigationData = take("navigation").read().unwrap();
    let mut turret = take("defaults")
        .take::<TomlTable>("turret")
        .unwrap()
        .unwrap();
    let kinds: Vec<DeclaredName> = DamageType::ALL.map(DamageType::kind).into();
    let damage_kinds = combat.take::<Vec<DeclaredName>>("damage_kinds");
    assert_eq!(damage_kinds.unwrap().unwrap(), kinds);
    let life = combat.take::<DeclaredName>("life").unwrap().unwrap();
    let resources = rules
        .take::<Vec<DeclaredName>>("resources")
        .unwrap()
        .unwrap();
    // Each name the import writes is one the rules package declares.
    let names = RulesNames::default();
    assert_eq!((&life, resources), (&names.life, vec![names.money.clone()]));
    for stat in [
        &names.life_stat,
        &names.rate_of_fire,
        &names.veterancy_damage,
        &names.veterancy_rate,
        &names.solo_rate,
        &names.garrison_range,
        &names.garrison_damage,
        &names.power,
    ] {
        assert!(stats.holds(stat.name()), "{stat}");
    }
    assert!(pools.holds(names.life.as_str()));
    assert_eq!(names.life_stat, Stat::named(names.life.as_str()).unwrap());
    for tag in [
        &names.counts_for_victory,
        &names.structure,
        &names.wall,
        &names.base_defense,
        &names.tech_base_defense,
        &names.infantry,
        &names.vehicle,
        &names.aircraft,
        &names.huge_vehicle,
        &names.no_garrison,
        &names.radar,
        &names.armor_upgrade,
        &names.weapon_upgrade,
        &names.continuous_fire[0],
        &names.continuous_fire[1],
        &names.continuous_fire_slow,
        &names.powered,
        &names.disabled,
        &names.dozer,
        &names.harvester,
        &names.hero,
        &names.ignores_select_all,
        &names.command_center,
        &names.score,
        &names.score_create,
        &names.score_destroy,
        &names.mine,
        &names.inert,
    ] {
        assert!(tags.holds(tag.as_str()), "{tag}");
    }
    assert_eq!(
        navigation.spawn_tags,
        [names.start.clone(), names.rally.clone()]
    );
    assert_eq!(
        navigation.surfaces,
        [&names.ground, &names.water, &names.rubble].map(Clone::clone)
    );
    // A walker's room is as wide as the original's `getRadiusAndCenter` makes its diameter, of
    // 10 m cells, in 32-bit arithmetic: a diameter between 10 and 20 counts 20; ⌊d / 10 + 0.3⌋,
    // at least 1, cells, the half of it at most 2 cells round a center one. Each width's least
    // diameter is the least float the test takes to it.
    let width = |diameter: f32| {
        let diameter = if diameter > 10.0 && diameter < 20.0 {
            20.0
        } else {
            diameter
        };
        let cells = (diameter / 10.0 + 0.3).floor().max(1.0);
        if (cells / 2.0).floor() > 2.0 {
            5.0
        } else {
            cells
        }
    };
    let least = (2_u8..=5).map(|cells| {
        let (mut low, mut high) = (1.0_f32.to_bits(), 100.0_f32.to_bits());
        while low < high {
            let middle = low + (high - low) / 2;
            if width(f32::from_bits(middle)) >= f32::from(cells) {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        game_float::to_num(f32::from_bits(low)).unwrap()
    });
    let room = navigation.room.expect("the mode's rooms of whole cells");
    assert_eq!(room.cells, least.collect::<Vec<Num>>());
    let marker_params = rules.take::<Vec<DeclaredName>>("marker_params");
    assert_eq!(
        marker_params.unwrap().unwrap(),
        [
            names.marker_name.clone(),
            names.place.clone(),
            names.labels.clone(),
            names.links.clone(),
        ]
    );
    let marker_tags = rules.take::<Vec<DeclaredName>>("marker_tags");
    assert_eq!(
        marker_tags.unwrap().unwrap(),
        [names.area.clone(), names.waypoint.clone()]
    );
    let slots = rules.take::<Vec<SlotKindData>>("slots").unwrap().unwrap();
    let slots: Vec<&DeclaredName> = slots.iter().map(|slot| &slot.name).collect();
    assert_eq!(
        slots,
        [&names.weapon_slot, &names.command_slot, &names.use_slot]
    );
    let slot = turret.take::<DeclaredName>("slot").unwrap().unwrap();
    assert_eq!(slot, names.weapon_slot);
    // The tallies, in the order of the score screen's columns.
    let tallies = rules.take::<Vec<TomlTable>>("tallies").unwrap().unwrap();
    let tallies: Vec<DeclaredName> = (tallies.into_iter())
        .map(|mut tally| tally.take::<DeclaredName>("name").unwrap().unwrap())
        .collect();
    assert_eq!(tallies, names.tallies);
}

#[test]
fn a_mode_s_text_holds_its_names_then_each_text() {
    // A mode's text holds its names, each of its fifteen players' teams and its 48 teams apart
    // among them, then each action's.
    let action = TextId::new("action-train-a").unwrap();
    let texts = ModeTexts::from([(action, TextPattern::from("A & {B}"))]);
    let mut teams = String::new();
    for player in 1..=15 {
        writeln!(teams, "team-player-{player} = Player {player}").unwrap();
    }
    teams.push_str("team-neutral = Neutral\n");
    for place in 1..=48 {
        writeln!(teams, "team-apart-{place} = Apart {place}").unwrap();
    }
    assert_eq!(
        mode_text(&texts),
        format!(
            "mode-name = Zero Hour\nchoice-faction = Faction\nchoice-start = Start\nchoice-rank = Rank\nchoice-start-place = Start place\nchoice-color = Color\n{teams}\
                 action-train-a = A & {{\"{{\"}}B{{\"}}\"}}\n"
        )
    );
}

#[test]
fn the_actions_of_every_stage_merge_each_id_once() {
    let [fire, train] = ["weapon_gun", "train_tank"].map(|id| DeclaredName::new(id).unwrap());
    let table = || Cow::Owned(TomlTable::default());
    let merged = merged_actions([(&fire, table()), (&train, table())]);
    assert_eq!(merged.keys().collect::<Vec<_>>(), [&&train, &&fire]);
}

#[test]
#[should_panic(expected = "an action id is one kind's: weapon_gun")]
fn two_stages_actions_of_one_id_are_a_logic_error() {
    let fire = DeclaredName::new("weapon_gun").unwrap();
    let table = || Cow::Owned(TomlTable::default());
    drop(merged_actions([(&fire, table()), (&fire, table())]));
}

#[test]
fn the_bot_and_the_mode_run_each_kind_the_import_counts_as_run() {
    let script = |name: &str| {
        let (_, script) = RULES_FILES.iter().find(|(path, _)| *path == name).unwrap();
        std::str::from_utf8(script).unwrap()
    };
    let (bot, mode) = (script("scripts/bot.rhai"), script("scripts/mode.rhai"));
    for kind in AiCall::RUN.map(ScriptKind::name) {
        assert!(bot.contains(&format!("\"{kind}\"")), "{kind}");
    }
    let camera = [
        CallEntryKind::Camera.name(),
        ScriptKind::CameraLookTowardObject.name(),
    ];
    for kind in MapScripts::RUN
        .map(ScriptKind::name)
        .into_iter()
        .chain(camera)
    {
        assert!(mode.contains(&format!("\"{kind}\"")), "{kind}");
    }
    // A kind neither names is none of them.
    assert!(!bot.contains("\"move_to\""));
    assert!(!mode.contains("\"set_cave_index\""));
}
