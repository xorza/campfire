//! A type's pulses in the 3v3: a wolf that burns about it, which loads, and each flaw of a pulse,
//! which fails the load with its own problem (streams-fire-and-poison.md, A type may fire at
//! its place).
use campfire_combat::PulseError;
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

/// The 3v3 with a burn of the mode, an attack of 5 fire damage each 500 ms that splashes 2 m, and
/// a wolf that fires it at its place from 1 s after its spawn.
const BURNS: [(&str, Edit<'static>); 2] = [
    (
        MODE_DATA,
        Edit::Set(
            "actions.burn",
            r#"{ kind = "attack", targeting = "enemies", range = "2.0", amount = 5, period_ms = 500, damage_kind = "physical", splash = { radius = "2", affects = "all", spares_source = true } }"#,
        ),
    ),
    (
        UNITS,
        Edit::Set(
            "units.wolf.combat.pulses",
            r#"[{ weapon = "burn", delay_ms = 1000 }]"#,
        ),
    ),
];

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

const FLAWS: [Flaw; 6] = [
    // A pulse names an attack of its package of a splash, of no projectile and of no clip that
    // refills at home, and a delay a match counts in ticks.
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.wolf.combat.pulses",
            r#"[{ weapon = "drink_health_potion" }]"#,
        ),
        MODE,
        |problem| {
            let error = PulseError::NotAttack(name("drink_health_potion"));
            rule_at(problem, &wolf(), &error)
        },
    ),
    Flaw::of(
        UNITS,
        Edit::Set("units.wolf.combat.pulses", r#"[{ weapon = "scorch" }]"#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ActionId::NAMES, name } if *at == wolf() && name == "scorch"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Remove("actions.burn.splash"),
        MODE,
        |problem| rule_at(problem, &wolf(), &PulseError::NoSplash(name("burn"))),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.burn.delivery", r#"{ projectile = "tower_bolt" }"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &PulseError::Projectile(name("burn"))),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.burn.clip",
            r#"{ shots = 2, reload_ms = 1000, refill = "home" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &PulseError::HomeClip(name("burn"))),
    ),
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.wolf.combat.pulses",
            r#"[{ weapon = "burn", delay_ms = 9223372036854775807 }]"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &PulseError::Time(TimeTooLarge)),
    ),
];

#[test]
fn every_flaw_of_a_pulse_fails_the_load_with_its_own_problem() {
    let mut burns = tree();
    burns.edit_all(BURNS.iter().copied());
    load(&edited(&burns, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&burns, edits.iter().copied())));
}
