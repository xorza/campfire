use crate::zero_hour::format::ini::ai_data_ini::samples::AI_DATA;
use crate::zero_hour::format::ini::command_button_ini::samples::COMMAND_BUTTONS;
use crate::zero_hour::format::ini::command_set_ini::samples::COMMAND_SETS;
use crate::zero_hour::format::ini::player_template_ini::samples::PLAYER_TEMPLATES;
use crate::zero_hour::format::ini::rank_ini::RankIni;
use crate::zero_hour::format::ini::rank_ini::samples::RANKS;
use crate::zero_hour::format::ini::science_ini::samples::SCIENCES;

use super::*;
use crate::zero_hour::error::{NameClash, NameError};
use crate::zero_hour::modifiers::imported_modifier::ImportedModifier;
use crate::zero_hour::modifiers::mode_modifiers::ModifierClash;
use crate::zero_hour::samples::declared;

/// The fixture's rules of ranks and sciences.
fn rules() -> ZeroHourRules {
    let mut rules = ZeroHourRules::default();
    rules.ranks.read(RANKS.as_bytes()).unwrap();
    rules.sciences.read(SCIENCES.as_bytes()).unwrap();
    rules.templates.read(PLAYER_TEMPLATES.as_bytes()).unwrap();
    rules.sets.read(COMMAND_SETS.as_bytes()).unwrap();
    rules.buttons.read(COMMAND_BUTTONS.as_bytes()).unwrap();
    rules.ai.read(AI_DATA.as_bytes()).unwrap();
    rules
}

/// The sciences of `rules`, of stages that need none, and the modifiers their perks gave over
/// those of `stores`.
fn import_of(rules: &ZeroHourRules, stores: &mut Stores) -> Result<ScienceImport, ZeroHourError> {
    let sources = ScienceSources {
        rules,
        production: &ProductionImport::default(),
        veterancy: &VeterancyImport::default(),
        crates: &CrateImport::default(),
        upgraded: &BTreeSet::new(),
    };
    ScienceImport::of(sources, stores)
}

#[test]
fn the_ranks_are_a_player_track_and_each_science_a_perk_of_its_rank_and_its_prerequisites() {
    // Ranks 2 to 5 at 800, 1,500, 2,500 and 5,000 skill points; points 1, 1, 1, 1 and 3.
    let mut stores = Stores::default();
    let import = import_of(&rules(), &mut stores).unwrap();
    let (track, data) = import.track.clone().unwrap();
    assert_eq!(track, declared("rank"));
    assert_eq!(data.holder, TrackHolder::Player);
    assert_eq!(
        data.levels.get(),
        [800, 1500, 2500, 5000].map(Num::int).as_slice()
    );
    assert_eq!(data.points, Some(vec![1, 1, 1, 1, 3]));
    let share = import.share.clone().unwrap();
    assert_eq!(
        share.to,
        ExperienceTo::Player {
            killer: rules().names.enemies
        }
    );
    // America's rank 3 set buys the paradrop's first two levels: the second of cost 1, at rank
    // 3, requires the first, which requires America's science, its rank's science a level; that
    // science of cost 0, which no player buys, America starts with.
    let perk = |cost, requires: &[&str], level: Option<u32>, modifier: &str| PerkData {
        cost: NonZeroU32::new(cost),
        requires: requires.iter().map(|&text| declared(text)).collect(),
        track: level.map(|_| declared("rank")),
        level: level.and_then(Level::new),
        modifier: declared(modifier),
    };
    let expected = BTreeMap::from([
        (
            declared("science_america"),
            perk(0, &[], None, "science_america"),
        ),
        (
            declared("science_paradrop1"),
            perk(1, &["science_america"], Some(3), "science_paradrop1"),
        ),
        (
            declared("science_paradrop2"),
            perk(1, &["science_paradrop1"], Some(3), "science_paradrop2"),
        ),
    ]);
    assert_eq!(import.perks, expected);
    // Each perk's modifier is the mode's, of nothing where no power gives it anything.
    let nothing = ImportedModifier::default();
    let given: Vec<_> = stores.modifiers.iter().collect();
    let perks: Vec<_> = expected.keys().map(|perk| (perk, &nothing)).collect();
    assert_eq!(given, perks);
    assert_eq!(
        import.intrinsic,
        BTreeMap::from([(declared("america"), vec![declared("science_america")])])
    );
    // America's side's two skill sets, which its bot buys.
    let sets = [
        vec![declared("science_paradrop1"), declared("science_paradrop2")],
        vec![declared("science_paradrop2")],
    ];
    assert_eq!(
        import.skill_sets,
        BTreeMap::from([(declared("america"), sets.to_vec())])
    );
}

#[test]
fn ranks_rise_from_1_at_no_points_and_a_science_needs_a_rank_the_game_has() {
    let fails = |ranks: &str, sciences: &str| {
        let mut rules = rules();
        rules.ranks = RankIni::default();
        rules.ranks.read(ranks.as_bytes()).unwrap();
        rules.sciences.read(sciences.as_bytes()).unwrap();
        import_of(&rules, &mut Stores::default()).err()
    };
    let two = "Rank 1\nEnd\nRank 2\n SkillPointsNeeded = 10\nEnd\n";
    // A first rank of points, a gap in the numbers, and a rank of no more than the one before.
    for ranks in [
        "Rank 1\n SkillPointsNeeded = 5\nEnd\nRank 2\n SkillPointsNeeded = 10\nEnd\n",
        "Rank 1\nEnd\nRank 3\n SkillPointsNeeded = 10\nEnd\n",
        "Rank 1\nEnd\nRank 2\nEnd\n",
    ] {
        assert!(
            matches!(fails(ranks, ""), Some(ZeroHourError::Ranks)),
            "{ranks}"
        );
    }
    // Of two ranks, the paradrop's rank 3 is past the last, its second level the first read;
    // a prerequisite no file defines.
    assert!(matches!(
        fails(two, ""),
        Some(ZeroHourError::ScienceRank(science)) if science == "SCIENCE_Paradrop2"
    ));
    let lost = "Science SCIENCE_Paradrop2\n PrerequisiteSciences = SCIENCE_Lost\nEnd\n";
    assert!(matches!(
        fails(RANKS, lost),
        Some(ZeroHourError::NoScience(science)) if science == "SCIENCE_Lost"
    ));
    // No ranks, no track and no perk.
    let mut none = rules();
    none.ranks = RankIni::default();
    let mut stores = Stores::default();
    let import = import_of(&none, &mut stores).unwrap();
    assert!(import.track.is_none() && import.perks.is_empty());
    assert_eq!(stores.modifiers.iter().len(), 0);
}

#[test]
fn a_perk_s_modifier_is_its_power_s_and_one_of_an_upgrade_s_name_is_refused() {
    // The power's perk gives what production made of it; the others, nothing; a perk of a
    // science a crate tests gives its tag besides, as America's and the paradrop's here, once
    // where a strike's level gave it, as the Fuel Air Bomb's MOAB here; and an upgrade's grant of
    // the MOAB makes its perk.
    let mut rules = rules();
    rules.sciences.read(b"Science SCIENCE_MOAB\nEnd\n").unwrap();
    let upgraded = BTreeSet::from(["SCIENCE_MOAB".to_owned()]);
    let tagged = ImportedModifier::tagged(&declared("power_drop"));
    let mut production = ProductionImport::default();
    (production.powers.modifiers).insert(declared("science_paradrop1"), tagged);
    let level = ImportedModifier::tagged(&declared("science_moab"));
    (production.powers.modifiers).insert(declared("science_moab"), level.clone());
    let crates = CrateImport {
        sciences: ["SCIENCE_AMERICA", "SCIENCE_Paradrop1", "SCIENCE_MOAB"]
            .map(str::to_owned)
            .into(),
        ..CrateImport::default()
    };
    let sources = ScienceSources {
        rules: &rules,
        production: &production,
        veterancy: &VeterancyImport::default(),
        crates: &crates,
        upgraded: &upgraded,
    };
    let mut stores = Stores::default();
    ScienceImport::of(sources, &mut stores).unwrap();
    let both = ImportedModifier {
        tags: vec![declared("power_drop"), declared("science_paradrop1")],
        ..ImportedModifier::default()
    };
    assert_eq!(stores.modifiers.of("science_paradrop1"), &both);
    assert_eq!(
        stores.modifiers.of("science_america"),
        &ImportedModifier::tagged(&declared("science_america"))
    );
    assert_eq!(
        stores.modifiers.of("science_paradrop2"),
        &ImportedModifier::default()
    );
    assert_eq!(stores.modifiers.of("science_moab"), &level);
    // An upgrade and a science of one name are legal in the game, and one modifier of the
    // mode each: the import refuses them, naming both.
    let mut taken = Stores::default();
    let upgrade = ModifierSource::Upgrade;
    (taken.modifiers)
        .insert(
            upgrade,
            declared("science_america"),
            ImportedModifier::default(),
        )
        .unwrap();
    let refused = ScienceImport::of(sources, &mut taken);
    assert!(
        matches!(
            &refused,
            Err(ZeroHourError::Modifier(clash)) if *clash == ModifierClash {
                name: declared("science_america"),
                first: upgrade,
                second: ModifierSource::Science,
            }
        ),
        "{refused:?}"
    );
}

#[test]
fn two_sciences_whose_names_give_one_perk_s_stop_the_import() {
    // Both are sciences of the game, which a train and a start need; one perk would be both.
    let mut rules = rules();
    let twins = "Science SCIENCE_Red-Guard
End
Science SCIENCE_Red_Guard
End
";
    rules.sciences.read(twins.as_bytes()).unwrap();
    let mut production = ProductionImport::default();
    (production.sciences).insert("SCIENCE_Red-Guard".to_owned());
    let mut veterancy = VeterancyImport::default();
    (veterancy.sciences).insert("SCIENCE_Red_Guard".to_owned());
    let sources = ScienceSources {
        rules: &rules,
        production: &production,
        veterancy: &veterancy,
        crates: &CrateImport::default(),
        upgraded: &BTreeSet::new(),
    };
    let refused = ScienceImport::of(sources, &mut Stores::default());
    // The sciences wanted are read from the last, so the start's takes the name first.
    let clash = NameClash {
        space: NameSpace::Science,
        first: "SCIENCE_Red_Guard".to_owned(),
        second: "SCIENCE_Red-Guard".to_owned(),
    };
    assert!(
        matches!(&refused, Err(ZeroHourError::Name(NameError::Clash(held))) if *held == clash),
        "{refused:?}"
    );
    // One of them, needed twice, is one perk.
    (veterancy.sciences).clear();
    (veterancy.sciences).insert("SCIENCE_Red-Guard".to_owned());
    let sources = ScienceSources {
        rules: &rules,
        production: &production,
        veterancy: &veterancy,
        crates: &CrateImport::default(),
        upgraded: &BTreeSet::new(),
    };
    let import = ScienceImport::of(sources, &mut Stores::default()).unwrap();
    assert!(import.perks.contains_key(&declared("science_red_guard")));
}
