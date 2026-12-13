//! A type's mine in the 3v3: a wolf whose touchers set off a zap, which loads, and each flaw of a
//! mine, which fails the load with its own problem (04-capabilities/combat.md, A mine is a unit its
//! toucher sets off).
use campfire_combat::MineError;
use campfire_names::Filter;
use campfire_package::{LoadProblem, Place};
use campfire_test_packages::Edit;
use campfire_values::{ActionId, DamageKind, ModifierId, Named};

use crate::flaws::{Flaw, fails_each};
use crate::moba::{edited, load, tree};
use crate::module_rules::rule_at;
use crate::name;

const MODE_DATA: &str = "moba/modes/3v3/data/mode.toml";
const UNITS: &str = "moba/modes/3v3/data/units.toml";
const MODE: &str = "moba-3v3";

/// The 3v3 with a zap of the mode, an attack of 5 damage each 500 ms within 3 m, and a wolf of 4
/// mines that set off the zap at an enemy that touches it, once until it moves 2 m, each spending
/// its share of the wolf's life by true damage, never below 1.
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
            "units.wolf.combat.mine",
            r#"{ weapon = "zap", touchers = ["enemies"], count = 4, moved = "2", spend = "true", least = "1" }"#,
        ),
    ),
];

/// The wolf's place.
fn wolf() -> Place {
    Place::UnitType(name("wolf"))
}

/// The wolf's mine as `written`.
const fn mine(written: &'static str) -> Edit<'static> {
    Edit::Set("units.wolf.combat.mine", written)
}

const FLAWS: [Flaw; 11] = [
    // A mine names an attack of its package of no projectile and no speed, a toucher at least, of
    // the match's tags, a damage kind of the match, and a move, a least life and a drain of 0 or
    // more; a type's own struck modifier is one of its package.
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "drink_health_potion", touchers = ["enemies"], count = 4, moved = "2", spend = "true" }"#,
        ),
        MODE,
        |problem| {
            let error = MineError::NotAttack(name("drink_health_potion"));
            rule_at(problem, &wolf(), &error)
        },
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "scorch", touchers = ["enemies"], count = 4, moved = "2", spend = "true" }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ActionId::NAMES, name } if *at == wolf() && name == "scorch"),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.zap.delivery", r#"{ projectile = "tower_bolt" }"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::Projectile(name("zap"))),
    ),
    Flaw::of(
        MODE_DATA,
        Edit::Set("actions.zap.speed", r#""10""#),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::Slow(name("zap"))),
    ),
    Flaw::of(
        UNITS,
        mine(r#"{ weapon = "zap", touchers = [], count = 4, moved = "2", spend = "true" }"#),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::NoTouchers),
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "zap", touchers = ["enemies:unheard"], count = 4, moved = "2", spend = "true" }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: Filter::NAMES, name } if *at == wolf() && name == "enemies:unheard"),
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "zap", touchers = ["enemies"], count = 4, moved = "2", spend = "fire" }"#,
        ),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: DamageKind::NAMES, name } if *at == wolf() && name == "fire"),
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "zap", touchers = ["enemies"], count = 4, moved = "-1", spend = "true" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::Negative),
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "zap", touchers = ["enemies"], count = 4, moved = "2", spend = "true", least = "-1" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::Negative),
    ),
    Flaw::of(
        UNITS,
        mine(
            r#"{ weapon = "zap", touchers = ["enemies"], count = 4, moved = "2", spend = "true", drain = "-0.5" }"#,
        ),
        MODE,
        |problem| rule_at(problem, &wolf(), &MineError::Negative),
    ),
    Flaw::of(
        UNITS,
        Edit::Set("units.wolf.combat.struck", r#""unheard""#),
        MODE,
        |problem| matches!(problem, LoadProblem::Unknown { at, of: ModifierId::NAMES, name } if *at == wolf() && name == "unheard"),
    ),
];

#[test]
fn every_flaw_of_a_mine_fails_the_load_with_its_own_problem() {
    let mut mines = tree();
    mines.edit_all(ZAPS.iter().copied());
    load(&edited(&mines, Vec::new())).unwrap();
    fails_each(&FLAWS, |edits| load(&edited(&mines, edits.iter().copied())));
}
