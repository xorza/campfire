//! A type's responses in the 3v3: a wolf that the magic it takes past a limit blesses, which
//! loads, and each flaw of a response, which fails the load with its own problem
//! (streams-fire-and-poison.md, A type answers the damage it takes).
use campfire_combat::ResponseError;
use campfire_package::{LoadProblem, Place};
use campfire_test_packages::Edit;
use campfire_values::{DamageKind, ModifierId, Named};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::rule_at;
use crate::name;

const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";
const AT: &str = "units.wolf.combat.responses";

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

const FLAWS: [Flaw; 3] = [
    // A response names damage kinds of the mode and modifiers of its type's package, and a limit
    // of at least 0.
    Flaw::of(
        UNITS,
        Edit::Set(
            AT,
            r#"[{ kinds = ["fire"], modifiers = ["warden_blessing"] }]"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: DamageKind::NAMES, name } if *at == wolf() && name == "fire"),
    ),
    Flaw::of(
        UNITS,
        Edit::Set(AT, r#"[{ kinds = ["magic"], modifiers = ["blessing"] }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ModifierId::NAMES, name } if *at == wolf() && name == "blessing"),
    ),
    Flaw::of(
        UNITS,
        Edit::Set(
            AT,
            r#"[{ kinds = ["magic"], limit = "-1", modifiers = ["warden_blessing"] }]"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &ResponseError::Negative),
    ),
];

#[test]
fn every_flaw_of_a_response_fails_the_load_with_its_own_problem() {
    let mut blessed = tree();
    let response = r#"[{ kinds = ["magic", "true"], limit = "20", window_ms = 2000, modifiers = ["warden_blessing"] }]"#;
    blessed.edit_all([(UNITS, Edit::Set(AT, response))]);
    load(&edited(&blessed, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| {
        load(&edited(&blessed, edits.iter().copied()))
    });
}
