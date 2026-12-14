//! A type's pulses in the 3v3: a wolf that burns about it and an ember of no life that burns
//! alone, swelling and spreading its shots, which load, and each flaw of a pulse, which fails the
//! load with its own problem (04-capabilities/combat.md, A type may fire at its place;
//! 04-capabilities/combat.md, A type of no life may pulse; 04-capabilities/combat.md, A pulse may
//! swell; 04-capabilities/combat.md, A pulse may spread its shots).
use campfire_combat::PulseError;
use campfire_package::{LoadProblem, Place};
use campfire_package_format::ContentError;
use campfire_stats::UnitStartError;
use campfire_test_packages::Edit;
use campfire_values::{ActionId, Named, TimeTooLarge};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::rule_at;
use crate::name;

const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with a burn of the mode, an attack of 5 fire damage each 500 ms that splashes 2 m, a
/// wolf that fires it at its place from 1 s after its spawn, and an ember, of no life, that fires
/// one alike alone, its splash growing over 1 s and shrinking over 0.5 s, its 4 shots spread over
/// 2 s.
const BURNS: [(&str, Edit<'static>); 4] = [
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
    (
        MODE_DATA,
        Edit::Set(
            "actions.ember_burn",
            r#"{ kind = "attack", targeting = "enemies", range = "2.0", amount = 5, period_ms = 500, damage_kind = "physical", splash = { radius = "2", affects = "all" } }"#,
        ),
    ),
    (
        UNITS,
        Edit::Set(
            "units.ember",
            r#"{ combat = { pulses = [{ weapon = "ember_burn", swell = { grow_ms = 1000, shrink_ms = 500 }, spread = { count = 4, over_ms = 2000 } }] } }"#,
        ),
    ),
];

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

const FLAWS: [Flaw; 12] = [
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
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.ember.combat.pulses",
            r#"[{ weapon = "ember_burn", swell = { grow_ms = 9223372036854775807, shrink_ms = 0 } }]"#,
        ),
        MODE,
        |problem| {
            let ember = Place::UnitType(name("ember"));
            rule_at(problem, &ember, &PulseError::Time(TimeTooLarge))
        },
    ),
    // A unit swells once: its swelling pulses share one swell and one delay.
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.ember.combat.pulses",
            r#"[{ weapon = "ember_burn", swell = { grow_ms = 1000, shrink_ms = 500 } }, { weapon = "burn", swell = { grow_ms = 1000, shrink_ms = 0 } }]"#,
        ),
        MODE,
        |problem| {
            let ember = Place::UnitType(name("ember"));
            rule_at(problem, &ember, &PulseError::Swells(name("burn")))
        },
    ),
    // A spread counts a shot at least, in a time a match counts, of a weapon of no clip.
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.ember.combat.pulses",
            r#"[{ weapon = "ember_burn", spread = { count = 4, over_ms = 9223372036854775807 } }]"#,
        ),
        MODE,
        |problem| {
            let ember = Place::UnitType(name("ember"));
            rule_at(problem, &ember, &PulseError::Time(TimeTooLarge))
        },
    ),
    Flaw::of(
        UNITS,
        Edit::Set(
            "units.ember.combat.pulses",
            r#"[{ weapon = "ember_burn", spread = { count = 0, over_ms = 2000 } }]"#,
        ),
        MODE,
        |problem| {
            matches!(problem, LoadProblem::Content(ContentError::Data { path, error })
                if path.as_str() == "data/units.toml" && error.message().contains("nonzero"))
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "actions.ember_burn.clip",
            r#"{ shots = 2, reload_ms = 1000, refill = "time" }"#,
        ),
        MODE,
        |problem| {
            let ember = Place::UnitType(name("ember"));
            rule_at(problem, &ember, &PulseError::SpreadClip(name("ember_burn")))
        },
    ),
    // A type of no life holds pulses alone.
    Flaw::of(
        UNITS,
        Edit::Set("units.ember.combat.on_death", r#""stay""#),
        MODE,
        |problem| {
            let ember = Place::UnitType(name("ember"));
            rule_at(problem, &ember, &UnitStartError::NoLifePool)
        },
    ),
];

#[test]
fn every_flaw_of_a_pulse_fails_the_load_with_its_own_problem() {
    let mut burns = tree();
    burns.edit_all(BURNS.iter().copied());
    load(&edited(&burns, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&burns, edits.iter().copied())));
}
