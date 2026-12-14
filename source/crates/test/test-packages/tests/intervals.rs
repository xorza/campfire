//! A modifier's actions in the 3v3: a sting of the mode that a stung modifier's interval casts,
//! and a mark that a marked modifier's start casts, which load, and each flaw of one, which fails
//! the load with its own problem.
use campfire_actions::{ActionProblem, PipelineField, SlotError};
use campfire_package::{LoadProblem, Place};
use campfire_stats::ModifierActionError;
use campfire_test_packages::Edit;
use campfire_values::{ActionId, Named};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::{entry, rule_at};
use crate::name;

const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const SPELLS: &str = "moba/spells/data/loadout.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with a sting of the mode, an interval action that deals 2 `true` damage, and a stung
/// modifier, held 1 s, whose interval of 500 ms casts it; and a mark, a start action alike, which a
/// marked modifier's start casts.
const STINGS: [(&str, Edit<'static>); 4] = [
    (
        MODE_DATA,
        Edit::Set(
            "actions.sting",
            r#"{ kind = "interval", targeting = "all", on_resolve = [{ damage = { amount = 2, kind = "true" } }] }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set(
            "modifiers.stung",
            r#"{ duration_ms = 1000, interval_ms = 500, interval_action = "sting" }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set(
            "actions.mark",
            r#"{ kind = "start", targeting = "all", on_resolve = [{ damage = { amount = 2, kind = "true" } }] }"#,
        ),
    ),
    (
        MODE_DATA,
        Edit::Set("modifiers.marked", r#"{ start_action = "mark" }"#),
    ),
];

/// The stung modifier's place.
fn stung() -> Place {
    entry("modifiers", "stung")
}

const FLAWS: [Flaw; 11] = [
    // A modifier's interval action is an action of its package of the `interval` kind, and the
    // modifier has an interval (04-capabilities/stats.md, A modifier's interval may cast an
    // action).
    Flaw::of(
        MODE_DATA,
        Edit::Set(
            "modifiers.stung.interval_action",
            r#""drink_health_potion""#,
        ),
        MODE,
        |problem| {
            let error = ModifierActionError::NotInterval(name("drink_health_potion"));
            rule_at(problem, &stung(), &error)
        },
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("modifiers.stung.interval_action", r#""prick""#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ActionId::NAMES, name } if *at == stung() && name == "prick"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Remove("modifiers.stung.interval_ms"),
        MODE,
        |problem| rule_at(problem, &stung(), &ModifierActionError::NoInterval),
    ),
    // A modifier's interval sets out no delivery, so its kind refuses one.
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.sting.delivery", r#"{ projectile = "tower_bolt" }"#),
        MODE,
        |problem| {
            let error = ActionProblem::KindField(PipelineField::Delivery);
            rule_at(problem, &entry("actions", "sting"), &error)
        },
    ),
    // It aims at a unit, and runs from no slot: no unit type's slots and no loadout name one.
    Flaw {
        file: MODE_DATA,
        edit: Edit::Set("actions.sting.targeting", r#""none""#),
        also: &[(MODE_DATA, Edit::Remove("actions.sting.on_resolve"))],
        package: MODE,
        refused: |problem| {
            rule_at(
                problem,
                &entry("actions", "sting"),
                &ActionProblem::UnslottedAims,
            )
        },
    },
    Flaw::of(
        UNITS,
        Edit::Set("units.wolf.slots.weapon", r#"["wolf_attack", "sting"]"#),
        MODE,
        |problem| {
            let error = SlotError::Unslotted(name("sting"));
            rule_at(problem, &Place::UnitType(name("wolf")), &error)
        },
    ),
    Flaw::of(
        SPELLS,
        Edit::Set(
            "actions.prick",
            r#"{ name = "action-blink", kind = "interval", targeting = "all" }"#,
        ),
        "player-spells",
        |problem| {
            let error = ActionProblem::LoadoutHolds;
            rule_at(problem, &entry("actions", "prick"), &error)
        },
    ),
    // A modifier's start action is an action of its package of the `start` kind, which aims at a
    // unit, and no unit type's slots name it (04-capabilities/stats.md, A modifier's start may
    // cast an action).
    Flaw::of(
        MODE_DATA,
        Edit::Set("modifiers.marked.start_action", r#""sting""#),
        MODE,
        |problem| {
            let error = ModifierActionError::NotStart(name("sting"));
            rule_at(problem, &entry("modifiers", "marked"), &error)
        },
    ),
    // A modifier's expire action is too (04-capabilities/stats.md, A modifier may act as it
    // expires).
    Flaw::of(
        MODE_DATA,
        Edit::Set("modifiers.marked.expire_action", r#""sting""#),
        MODE,
        |problem| {
            let error = ModifierActionError::NotStart(name("sting"));
            rule_at(problem, &entry("modifiers", "marked"), &error)
        },
    ),
    Flaw {
        file: MODE_DATA,
        edit: Edit::Set("actions.mark.targeting", r#""none""#),
        also: &[(MODE_DATA, Edit::Remove("actions.mark.on_resolve"))],
        package: MODE,
        refused: |problem| {
            rule_at(
                problem,
                &entry("actions", "mark"),
                &ActionProblem::UnslottedAims,
            )
        },
    },
    Flaw::of(
        UNITS,
        Edit::Set("units.wolf.slots.weapon", r#"["wolf_attack", "mark"]"#),
        MODE,
        |problem| {
            let error = SlotError::Unslotted(name("mark"));
            rule_at(problem, &Place::UnitType(name("wolf")), &error)
        },
    ),
];

#[test]
fn every_flaw_of_a_modifiers_action_fails_the_load_with_its_own_problem() {
    let mut stings = tree();
    stings.edit_all(STINGS.iter().copied());
    load(&edited(&stings, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| {
        load(&edited(&stings, edits.iter().copied()))
    });
}
