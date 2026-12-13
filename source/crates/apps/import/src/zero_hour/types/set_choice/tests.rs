use campfire_values::FilterData;

use super::*;
use crate::zero_hour::format::ini::object_ini::set_condition::SetCondition;
use crate::zero_hour::format::ini::object_ini::set_condition::SetCondition::{
    CrateUpgradeOne, CrateUpgradeTwo, PlayerUpgrade, Rider2, Rider3, SecondLife,
};

fn tags(text: &str) -> TagFilterData {
    TagFilterData::new(FilterData::parse(text).unwrap().tags)
}

fn of(conditions: &[SetCondition]) -> SetConditions {
    SetConditions::of(conditions.iter().copied())
}

fn test(held: &[SetCondition], lacked: &[SetCondition]) -> SetTest {
    SetTest {
        held: of(held),
        lacked: of(lacked),
    }
}

#[test]
fn each_set_serves_the_conditions_its_best_match_takes_and_no_other() {
    // Sets of none, upgrade, crate one, crate one and upgrade: of upgrade and crate one, a unit
    // may hold 4 sets. None serves only the unit of neither, as the others' extra conditions
    // lose to its none: `!u:!c1`; upgrade the one of upgrade alone, which it matches once with
    // nothing extra, where the last matches once with one extra; crate one serves crate one
    // alone; crate one and upgrade, both, which it matches twice.
    let sets = [
        SetConditions::NONE,
        of(&[PlayerUpgrade]),
        of(&[CrateUpgradeOne]),
        of(&[CrateUpgradeOne, PlayerUpgrade]),
    ];
    let choice = SetChoice::of(&sets).unwrap();
    let tests = |set: usize| choice.tests(|at| at == set);
    assert_eq!(tests(0), [test(&[], &[PlayerUpgrade, CrateUpgradeOne])]);
    assert_eq!(tests(1), [test(&[PlayerUpgrade], &[CrateUpgradeOne])]);
    assert_eq!(tests(2), [test(&[CrateUpgradeOne], &[PlayerUpgrade])]);
    assert_eq!(tests(3), [test(&[PlayerUpgrade, CrateUpgradeOne], &[])]);
    // A weapon both of the first two sets hold serves the units of no crate.
    assert_eq!(choice.tests(|at| at < 2), [test(&[], &[CrateUpgradeOne])]);
    assert_eq!(choice.tests(|_| true), [test(&[], &[])]);
    assert_eq!(choice.tests(|_| false), []);
    assert_eq!(choice.starting(), 0);
}

#[test]
fn a_set_of_a_condition_the_unit_lacks_may_win_and_one_may_never() {
    // Of none and crate one with upgrade, a unit of upgrade alone matches the second once and
    // the first never, so it takes the second, as does one of crate one: the second serves
    // either tag.
    let choice =
        SetChoice::of(&[SetConditions::NONE, of(&[CrateUpgradeOne, PlayerUpgrade])]).unwrap();
    assert_eq!(
        choice.tests(|at| at == 1),
        [test(&[PlayerUpgrade], &[]), test(&[CrateUpgradeOne], &[])]
    );
    assert_eq!(
        choice.tests(|at| at == 0),
        [test(&[], &[PlayerUpgrade, CrateUpgradeOne])]
    );
    // A second set of upgrade after a first never wins, as a tie keeps the first.
    let twice = SetChoice::of(&[of(&[PlayerUpgrade]), of(&[PlayerUpgrade])]).unwrap();
    assert!(twice.chooses(0));
    assert!(!twice.chooses(1));
    assert_eq!(twice.tests(|at| at == 1), []);
    // A set of the fewest conditions comes first for none: a second life's alone serves all.
    let alone = SetChoice::of(&[of(&[SecondLife])]).unwrap();
    assert_eq!(alone.starting(), 0);
    assert_eq!(alone.tests(|at| at == 0), [test(&[], &[])]);
}

#[test]
fn riders_of_one_bike_are_never_held_together() {
    // Sets of none, rider two, rider three: no unit holds both riders, so rider three's set
    // serves rider three without asking for no rider two, and the first serves the unit of
    // neither.
    let choice = SetChoice::of(&[SetConditions::NONE, of(&[Rider2]), of(&[Rider3])]).unwrap();
    assert_eq!(choice.tests(|at| at == 2), [test(&[Rider3], &[])]);
    assert_eq!(choice.tests(|at| at == 0), [test(&[], &[Rider2, Rider3])]);
    // Of more than six conditions, no choice.
    let many = of(&[
        PlayerUpgrade,
        CrateUpgradeOne,
        CrateUpgradeTwo,
        Rider2,
        Rider3,
        SecondLife,
        SetCondition::CarBomb,
    ]);
    assert_eq!(SetChoice::of(&[many]), None);
    assert_eq!(SetChoice::of(&[]), None);
}

#[test]
fn a_test_names_its_conditions_by_their_tags_and_codes() {
    let names = RulesNames::default();
    let upgraded = test(&[PlayerUpgrade], &[CrateUpgradeOne]);
    assert_eq!(
        upgraded.when(SetKind::Weapon, &names),
        Some(tags("all:weapon_upgrade:!set_crate_upgrade_one"))
    );
    assert_eq!(
        upgraded.when(SetKind::Armor, &names),
        Some(tags("all:armor_upgrade:!set_crate_upgrade_one"))
    );
    let codes = |test: SetTest| {
        let mut suffix = String::new();
        test.push_codes(&mut suffix);
        suffix
    };
    assert_eq!(codes(upgraded), "_u_nc1");
    let always = test(&[], &[]);
    assert_eq!(always.when(SetKind::Weapon, &names), None);
    assert_eq!(codes(always), "");
}
