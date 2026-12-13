//! A run in the 3v3: hawks that fly in from the map's edge at a point, which loads, and each flaw
//! of a run, which fails the load with its own problem (strikes-from-the-air.md, A run is an
//! effect of airfields).
use campfire_airfields::RunError;
use campfire_package::LoadProblem;
use campfire_test_packages::Edit;
use campfire_values::{Named, UnitType};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::{entry, rule_at};
use crate::name;

const MANIFEST: &str = "moba/modes/3v3/manifest.toml";
const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with airfields and the production it needs, a hawk that flies on wings at 8 m, and a
/// strike of the mode at a point, of three hawks 40 m back, 10 m apart.
const HAWKS: [(&str, Edit<'static>); 3] = [
    (
        MANIFEST,
        Edit::Replace(r#""items"]"#, r#""items", "production", "airfields"]"#),
    ),
    (
        UNITS,
        Edit::Set(
            "units.hawk",
            r#"{ flight = { height = "8", climb = "4", airborne = "3", wings = { least_speed = "4", circling = "10" } } }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set(
            "actions.air_strike",
            r#"{ targeting = "point", on_resolve = [{ run = { unit_type = "hawk", lead = "40", formation = { count = 3, spacing = "10" } } }] }"#,
        ),
    ),
];

/// The strike's run as `written`.
const fn run(written: &'static str) -> Edit<'static> {
    Edit::Set("actions.air_strike.on_resolve", written)
}

const FLAWS: [Flaw; 4] = [
    // A run's type is one of its package that flies on wings, and its lead and spacing lie from 0
    // to the world's bound.
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "kraken" } }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: UnitType::NAMES, name, .. } if name == "kraken"),
    ),
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "wolf" } }]"#),
        MODE,
        |problem| {
            let error = RunError::Wings(name("wolf"));
            rule_at(problem, &entry("actions", "air_strike"), &error)
        },
    ),
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", lead = "-1" } }]"#),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Reach),
    ),
    Flaw::of(
        MODE_DATA,
        run(
            r#"[{ run = { unit_type = "hawk", formation = { count = 2, spacing = "2000000" } } }]"#,
        ),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Reach),
    ),
];

#[test]
fn every_flaw_of_a_run_fails_the_load_with_its_own_problem() {
    let mut hawks = tree();
    hawks.edit_all(HAWKS.iter().copied());
    load(&edited(&hawks, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&hawks, edits.iter().copied())));
}
