//! A type's deploy in the 3v3: a wolf that deploys to attack, held still meanwhile, which loads,
//! and each flaw of a deploy, which fails the load with its own problem
//! (04-capabilities/combat.md, A type may deploy to attack).
use campfire_combat::DeployError;
use campfire_package::{LoadProblem, Place};
use campfire_test_packages::Edit;
use campfire_values::{ModifierId, Named, TimeTooLarge};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::rule_at;
use crate::name;

const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with a wolf that unpacks over 1 s and packs over 500 ms, hardened meanwhile.
const DEPLOYS: [(&str, Edit<'static>); 1] = [(
    UNITS,
    Edit::Set(
        "units.wolf.combat.deploy",
        r#"{ unpack_ms = 1000, pack_ms = 500, modifier = "hardened" }"#,
    ),
)];

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

const FLAWS: [Flaw; 2] = [
    // A deploy holds a modifier of its package, over times a match counts in ticks.
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.wolf.combat.deploy",
            r#"{ unpack_ms = 1000, pack_ms = 500, modifier = "steadied" }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ModifierId::NAMES, name } if *at == wolf() && name == "steadied"),
    ),
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.wolf.combat.deploy",
            r#"{ unpack_ms = 9223372036854775807, pack_ms = 500, modifier = "hardened" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &DeployError::Time(TimeTooLarge)),
    ),
];

#[test]
fn every_flaw_of_a_deploy_fails_the_load_with_its_own_problem() {
    let mut deploys = tree();
    deploys.edit_all(DEPLOYS.iter().copied());
    load(&edited(&deploys, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| {
        load(&edited(&deploys, edits.iter().copied()))
    });
}
