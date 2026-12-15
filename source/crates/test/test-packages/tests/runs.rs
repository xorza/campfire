//! A run in the 3v3: hawks that fly in from the map's edge at a point, which loads, and each flaw
//! of a run, which fails the load with its own problem (04-capabilities/airfields.md, A run is an
//! effect of airfields).
use campfire_actions::{ActionProblem, SlotError};
use campfire_airfields::RunError;
use campfire_package::{LoadProblem, Place};
use campfire_test_packages::Edit;
use campfire_values::{ActionId, Named, UnitType};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::{entry, rule_at};
use crate::name;

const MANIFEST: &str = "moba/modes/3v3/manifest.toml";
const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with airfields and the production it needs, a hawk that flies on wings at 8 m, a bomb
/// it drops, and a strike of the mode at a point, of three hawks 40 m back of the play area's
/// corner farthest from its aim, 10 m apart, which
/// converge halfway and scatter 5 m, each dropping two bombs a second apart within 30 m and
/// diving from 60 m to 20, strafing a bomb every 100 ms up to 40 m ahead; and a
/// death that aims at nothing and lets a gas fall from where its unit died
/// (09-zero-hour.md, A bomb's gas is its death's delivery).
const HAWKS: [(&str, Edit<'static>); 6] = [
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
            r#"{ targeting = "point", on_resolve = [{ run = { unit_type = "hawk", edge = "far_from_target", lead = "40", formation = { count = 3, spacing = "10", converge = "0.5", scatter = "5" }, drops = { action = "bomb", count = 2, every_ms = 1000, reach = "30" }, dive = { start = "60", end = "20", strafe = { action = "bomb", every_ms = 100, length = "40" } }, delay_ms_max = 500 } }] }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set("actions.bomb", r#"{ kind = "drop", targeting = "point" }"#),
    ),
    (
        UNITS,
        Edit::Set(
            "units.gas",
            r#"{ projectile = { speed = "5", fall = { gravity = "10" } } }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set(
            "actions.burst",
            r#"{ kind = "death", targeting = "none", delivery = { projectile = "gas" } }"#,
        ),
    ),
];

/// The strike's run as `written`.
const fn run(written: &'static str) -> Edit<'static> {
    Edit::Set("actions.air_strike.on_resolve", written)
}

const FLAWS: [Flaw; 15] = [
    // A run's type is one of its package that flies on wings; its lead, spacing, scatter and
    // reaches lie from 0 to the world's bound, its convergence from 0 to 1; and it drops an action
    // of its package of the `drop` kind (04-capabilities/airfields.md, A drop is an action cast at
    // the run's target).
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
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", formation = { count = 2, scatter = "-1" } } }]"#),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Reach),
    ),
    Flaw::of(
        MODE_DATA,
        run(
            r#"[{ run = { unit_type = "hawk", drops = { action = "bomb", count = 1, every_ms = 1, reach = "-1" } } }]"#,
        ),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Reach),
    ),
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", formation = { count = 2, converge = "1.5" } } }]"#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "air_strike"),
                &RunError::Converge,
            )
        },
    ),
    Flaw::of(
        MODE_DATA,
        run(
            r#"[{ run = { unit_type = "hawk", drops = { action = "fizzle", count = 1, every_ms = 1, reach = "1" } } }]"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: ActionId::NAMES, name, .. } if name == "fizzle"),
    ),
    Flaw::of(
        MODE_DATA,
        run(
            r#"[{ run = { unit_type = "hawk", drops = { action = "air_strike", count = 1, every_ms = 1, reach = "1" } } }]"#,
        ),
        MODE,
        |problem| {
            let error = RunError::NotDrop(name("air_strike"));
            rule_at(problem, &entry("actions", "air_strike"), &error)
        },
    ),
    // A run's aim moves within a reach above 0, for a type of its package
    // (04-capabilities/airfields.md, A run's aim may move to open ground).
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", open = { within = "0", unit_type = "hawk" } } }]"#),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Open),
    ),
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", open = { within = "1", unit_type = "nobody" } } }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { of: UnitType::NAMES, name, .. } if name == "nobody"),
    ),
    // A dive ends within its start, and strafes an action of the `drop` kind
    // (04-capabilities/airfields.md, A run may dive and strafe).
    Flaw::of(
        MODE_DATA,
        run(r#"[{ run = { unit_type = "hawk", dive = { start = "10", end = "10" } } }]"#),
        MODE,
        |problem| rule_at(problem, &entry("actions", "air_strike"), &RunError::Dive),
    ),
    Flaw::of(
        MODE_DATA,
        run(
            r#"[{ run = { unit_type = "hawk", dive = { start = "10", end = "1", strafe = { action = "air_strike", every_ms = 1, length = "1" } } } }]"#,
        ),
        MODE,
        |problem| {
            let error = RunError::NotDrop(name("air_strike"));
            rule_at(problem, &entry("actions", "air_strike"), &error)
        },
    ),
    // A drop runs from no slot, cast at its run's target: it aims at a point, and no slot holds
    // it (04-capabilities/actions.md, An action of no slot aims as its runner gives).
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.bomb.targeting", r#""all""#),
        MODE,
        |problem| {
            rule_at(
                problem,
                &entry("actions", "bomb"),
                &ActionProblem::UnslottedAims,
            )
        },
    ),
    Flaw::of(
        UNITS,
        Edit::Set("units.wolf.slots.weapon", r#"["wolf_attack", "bomb"]"#),
        MODE,
        |problem| {
            let error = SlotError::Unslotted(name("bomb"));
            rule_at(problem, &Place::UnitType(name("wolf")), &error)
        },
    ),
];

#[test]
fn every_flaw_of_a_run_fails_the_load_with_its_own_problem() {
    let mut hawks = tree();
    hawks.edit_all(HAWKS.iter().copied());
    load(&edited(&hawks, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&hawks, edits.iter().copied())));
}
