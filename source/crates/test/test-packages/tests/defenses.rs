//! A type's defenses in the 3v3: a wolf that shoots at heroes, then at any enemy, which loads, and
//! each flaw of a defense, which fails the load with its own problem
//! (projectiles-that-can-be-shot.md, A type may defend with a weapon of its own).
use campfire_combat::DefenseError;
use campfire_names::Filter;
use campfire_package::{LoadProblem, Place};
use campfire_test_packages::Edit;
use campfire_values::{ActionId, Named, TimeTooLarge};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::rule_at;
use crate::name;

const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with a zap of the mode, an attack of 5 damage each 500 ms within 3 m, and a wolf that
/// fires it at an enemy avatar first, else any enemy, scanning each 500 ms within 6 m.
const ZAPS: [(&str, Edit<'static>); 2] = [
    (
        MODE_DATA,
        Edit::Set(
            "actions.zap",
            r#"{ kind = "attack", targeting = "enemies", range = "3.0", amount = 5, period_ms = 500, damage_kind = "physical" }"#,
        ),
    ),
    (
        UNITS,
        Edit::Set(
            "units.wolf.combat.defenses",
            r#"[{ weapon = "zap", targets = [["enemies:avatar"], ["enemies"]], scan_ms = 500, scan_range = "6" }]"#,
        ),
    ),
];

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

/// The wolf's defenses as `written`.
const fn defenses(written: &'static str) -> Edit<'static> {
    Edit::Set("units.wolf.combat.defenses", written)
}

const FLAWS: [Flaw; 10] = [
    // A defense names an attack of its package of no projectile, no speed and no clip that
    // refills at home, a rank of targets at least and a filter in each, of the match's tags, a
    // scan a match counts in ticks and a scan range of 0 or more.
    Flaw::of(
        UNITS,
        defenses(
            r#"[{ weapon = "drink_health_potion", targets = [["enemies"]], scan_range = "6" }]"#,
        ),
        MODE,
        |problem| {
            let error = DefenseError::NotAttack(name("drink_health_potion"));
            rule_at(problem, &wolf(), &error)
        },
    ),
    Flaw::of(
        UNITS,
        defenses(r#"[{ weapon = "scorch", targets = [["enemies"]], scan_range = "6" }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ActionId::NAMES, name } if *at == wolf() && name == "scorch"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.zap.delivery", r#"{ projectile = "tower_bolt" }"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::Projectile(name("zap"))),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.zap.speed", r#""10""#),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::Slow(name("zap"))),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.zap.clip",
            r#"{ shots = 2, reload_ms = 1000, refill = "home" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::HomeClip(name("zap"))),
    ),
    Flaw::of(
        UNITS,
        defenses(r#"[{ weapon = "zap", targets = [], scan_range = "6" }]"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::NoTargets),
    ),
    Flaw::of(
        UNITS,
        defenses(r#"[{ weapon = "zap", targets = [["enemies"], []], scan_range = "6" }]"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::NoTargets),
    ),
    Flaw::of(
        UNITS,
        defenses(r#"[{ weapon = "zap", targets = [["enemies:unheard"]], scan_range = "6" }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: Filter::NAMES, name } if *at == wolf() && name == "enemies:unheard"),
    ),
    Flaw::of(
        UNITS,
        defenses(r#"[{ weapon = "zap", targets = [["enemies"]], scan_range = "-1" }]"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::NegativeRange),
    ),
    Flaw::of(
        UNITS,
        defenses(
            r#"[{ weapon = "zap", targets = [["enemies"]], scan_ms = 9223372036854775807, scan_range = "6" }]"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &DefenseError::Time(TimeTooLarge)),
    ),
];

#[test]
fn every_flaw_of_a_defense_fails_the_load_with_its_own_problem() {
    let mut zaps = tree();
    zaps.edit_all(ZAPS.iter().copied());
    load(&edited(&zaps, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&zaps, edits.iter().copied())));
}
