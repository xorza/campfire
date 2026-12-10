use std::collections::BTreeSet;

use fluent_syntax::ast::{Entry, Expression, InlineExpression, PatternElement};
use fluent_syntax::parser;

use campfire_actions::ActionKind;
use campfire_actions::SlotKindData;
use campfire_math::Num;
use campfire_navigation::ModeNavigationData;
use campfire_production::{EmptyPower, PowerSpeedData};
use campfire_progression::PerkData;
use campfire_stats::StatOp;
use campfire_values::{Number, Share, Stat};

use super::*;
use crate::zero_hour::combat_import::converted_weapon::StageModifier;
use crate::zero_hour::format::ini::damage_type::DamageType;

#[test]
fn a_mode_of_no_weapon_armor_or_action_writes_none_of_their_tables() {
    let name = |name| DeclaredName::new(name).unwrap();
    let start = SkirmishStart {
        factions: vec![FactionStart {
            name: name("america"),
            building: name("center"),
            units: vec![name("dozer")],
            offset: Num::int(2),
            base_side: None,
        }],
    };
    let money = MoneyChoices {
        values: vec![100],
        default: 100,
    };
    let data = |combat: &CombatImport| {
        ModeImport {
            start: &start,
            additions: &Additions::default(),
            production: &ProductionImport::default(),
            combat,
            upgrades: &UpgradeImport::default(),
            veterancy: &VeterancyImport::default(),
            sciences: &ScienceImport::default(),
            contains: &ContainImport::default(),
            start_money: &money,
            retaliation: None,
            movers: &MoverImport::default(),
            second_lives: &SecondLifeImport::default(),
            propaganda: &PropagandaImport::default(),
            energy: &EnergyImport::default(),
        }
        .data()
        .unwrap()
    };
    // An empty table would write `actions = {}` into `[params]`, and `armors = {}` under a
    // second `[combat]`.
    let none = data(&CombatImport::default());
    assert!(Toml::parse::<TomlTable>(&none).is_ok(), "{none}");
    assert!(
        !none.contains("actions") && !none.contains("armors") && !none.contains("modifiers"),
        "{none}"
    );
    // A stage's modifier reads back as the modifier that adds to the rate of fire and gives its
    // tag; a fall's, of no stat, as the one that gives its tag alone.
    let names = RulesNames::default();
    // The retaliation of `AIData.ini`'s values, its aggressors the enemies on the ground; none of
    // a file of none of them.
    let ai = AiRetaliation {
        distance: Some(200.0),
        radius: Some(120.0),
        chase_ms: Some(10_000),
        inner: Some(1.8),
        outer: Some(2.2),
    };
    let patch = retaliation(ai, &names).unwrap().unwrap();
    assert_eq!(
        patch,
        ModeRetaliationPatch {
            aggressors: Some(names.enemies_on_ground.clone()),
            distance: Some(Num::int(200)),
            radius: Some(Num::int(120)),
            chase_ms: Some(10_000),
        }
    );
    assert_eq!(retaliation(AiRetaliation::default(), &names).unwrap(), None);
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
    let written = ModeImport {
        start: &start,
        additions: &Additions::default(),
        production: &ProductionImport::default(),
        combat: &CombatImport::default(),
        upgrades: &UpgradeImport::default(),
        veterancy: &VeterancyImport::default(),
        sciences: &ScienceImport::default(),
        contains: &ContainImport::default(),
        start_money: &money,
        retaliation: Some(&patch),
        movers: &MoverImport::default(),
        second_lives: &SecondLifeImport::default(),
        propaganda: &PropagandaImport::default(),
        energy: &energy,
    }
    .data()
    .unwrap();
    assert!(
        written.contains("[retaliation]\naggressors = \"enemies:!air_target\"\nchase_ms = 10000\ndistance = \"200\"\nradius = \"120\""),
        "{written}"
    );
    assert!(!none.contains("retaliation"), "{none}");
    assert!(
        written.contains("[power.speed]\nempty = \"none\"\nmax = \"0.8\"\nmin = \"0.5\"\npenalty = 1\nslows = [\"train\", \"build\"]"),
        "{written}"
    );
    assert!(!none.contains("[power"), "{none}");

    // An upgrade and a science of one name, legal in the game, would give two modifiers of one
    // name: the mode's data refuses them, naming both.
    let shared = name("upgrade_shared");
    let upgrades = UpgradeImport {
        upgrades: BTreeSet::from([shared.clone()]),
        ..UpgradeImport::default()
    };
    let perk = PerkData {
        cost: None,
        requires: Vec::new(),
        track: None,
        level: None,
        modifier: shared,
    };
    let sciences = ScienceImport {
        perks: BTreeMap::from([(name("science"), perk)]),
        ..ScienceImport::default()
    };
    let clash = ModeImport {
        start: &start,
        additions: &Additions::default(),
        production: &ProductionImport::default(),
        combat: &CombatImport::default(),
        upgrades: &upgrades,
        veterancy: &VeterancyImport::default(),
        sciences: &sciences,
        contains: &ContainImport::default(),
        start_money: &money,
        retaliation: None,
        movers: &MoverImport::default(),
        second_lives: &SecondLifeImport::default(),
        propaganda: &PropagandaImport::default(),
        energy: &EnergyImport::default(),
    }
    .data();
    let clashed = NameClash {
        first: "an upgrade upgrade_shared".to_owned(),
        second: "a science upgrade_shared".to_owned(),
    };
    assert_eq!(clash, Err(NameError::Clash(clashed)));
    let rate = names.rate_of_fire.clone();
    let one = Number::Value(Scalar::Decimal(Num::ONE));
    let stage = StageModifier {
        stats: BTreeMap::from([(rate.clone(), one.clone())]),
        tags: vec![names.continuous_fire[0].clone()],
    };
    let fall = StageModifier {
        stats: BTreeMap::new(),
        tags: vec![names.continuous_fire_slow.clone()],
    };
    let mut combat = CombatImport::default();
    combat.modifiers.insert(name("weapon_w_mean"), stage);
    combat.modifiers.insert(name("weapon_w_slow"), fall);
    let mut written: TomlTable = Toml::parse(&data(&combat)).unwrap();
    let modifiers: ModifiersData = written.take("modifiers").unwrap().unwrap();
    let mean = &modifiers.0[&name("weapon_w_mean")];
    let change = &mean.stats[&rate];
    assert_eq!((change.op, &change.value), (StatOp::Add, &one));
    assert_eq!(mean.tags, [names.continuous_fire[0].clone()]);
    let slow = &modifiers.0[&name("weapon_w_slow")];
    assert!(slow.stats.is_empty());
    assert_eq!(slow.tags, [names.continuous_fire_slow]);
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
    ] {
        assert!(tags.holds(tag.as_str()), "{tag}");
    }
    assert_eq!(
        navigation.spawn_tags,
        [names.start.clone(), names.rally.clone()]
    );
    let marker_params = rules.take::<Vec<DeclaredName>>("marker_params");
    assert_eq!(
        marker_params.unwrap().unwrap(),
        [names.waypoint_name.clone(), names.player_slot.clone()]
    );
    let slots = rules.take::<Vec<SlotKindData>>("slots").unwrap().unwrap();
    let slots: Vec<&DeclaredName> = slots.iter().map(|slot| &slot.name).collect();
    assert_eq!(
        slots,
        [&names.weapon_slot, &names.command_slot, &names.use_slot]
    );
    let slot = turret.take::<DeclaredName>("slot").unwrap().unwrap();
    assert_eq!(slot, names.weapon_slot);
}

/// The text the Fluent message `value` gives, as `fluent-syntax` parses it.
fn read_back(value: &str) -> String {
    let source = format!("key = {value}\n");
    let resource = parser::parse(source.as_str()).expect("a message parses");
    let [Entry::Message(message)] = resource.body.as_slice() else {
        panic!("one message: {source:?}");
    };
    let pattern = message.value.as_ref().expect("a message with a value");
    pattern
        .elements
        .iter()
        .map(|element| match element {
            PatternElement::TextElement { value } => *value,
            PatternElement::Placeable {
                expression: Expression::Inline(InlineExpression::StringLiteral { value }),
            } => *value,
            PatternElement::Placeable { .. } => panic!("a literal: {source:?}"),
        })
        .collect()
}

#[test]
fn a_name_is_a_fluent_value_that_gives_it_back() {
    // Plain text is itself; braces are string literals; a later line is indented, its
    // leading `[`, `*` or `.` a literal too, where the first line's is plain; and the empty
    // text an empty literal.
    assert_eq!(fluent_value("Dozer"), "Dozer");
    assert_eq!(fluent_value("a {b}"), r#"a {"{"}b{"}"}"#);
    assert_eq!(
        fluent_value("[x]\n[y]\n*z\n.w"),
        "[x]\n    {\"[\"}y]\n    {\"*\"}z\n    {\".\"}w"
    );
    assert_eq!(fluent_value(""), r#"{""}"#);
    // Fluent's own parser reads each back as it was, the spaces that start or end a line and
    // the empty lines among them.
    for text in [
        "Dozer",
        "",
        "a {b}",
        "[x]\n[y]\n*z\n.w",
        "  lead",
        "trail  ",
        "a\n  b",
        "a\n\nb",
        "a\n",
        "\nb",
        "tab\tx",
        "}{",
        "   ",
        " a \n b \n",
        "a\n .b",
    ] {
        assert_eq!(read_back(&fluent_value(text)), text, "{text:?}");
    }
    // A mode's text holds its names, each of its eight players' teams among them, then
    // each action's.
    let texts = [("action-train-a".to_owned(), "A & {B}".to_owned())].into();
    let mut teams = String::new();
    for player in 1..=8 {
        writeln!(teams, "team-player-{player} = Player {player}").unwrap();
    }
    assert_eq!(
        mode_text(&texts),
        format!(
            "mode-name = Zero Hour\nchoice-faction = Faction\nchoice-start = Start\n{teams}team-neutral = Neutral\n\
                 action-train-a = A & {{\"{{\"}}B{{\"}}\"}}\n"
        )
    );
}

#[test]
fn the_actions_of_every_stage_merge_each_id_once() {
    let [fire, train] = ["weapon_gun", "train_tank"].map(|id| DeclaredName::new(id).unwrap());
    let table = TomlTable::default;
    let merged = merged_actions([(&fire, table()), (&train, table())]);
    assert_eq!(merged.keys().collect::<Vec<_>>(), [&&train, &&fire]);
}

#[test]
#[should_panic(expected = "an action id is one kind's: weapon_gun")]
fn two_stages_actions_of_one_id_are_a_logic_error() {
    let fire = DeclaredName::new("weapon_gun").unwrap();
    let table = TomlTable::default;
    drop(merged_actions([(&fire, table()), (&fire, table())]));
}
