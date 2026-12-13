//! A death's kind and the death actions that test it (04-capabilities/combat.md, A death has a
//! kind; 04-capabilities/combat.md, A death action may test the kind; 04-capabilities/combat.md,
//! A detonation is an effect).

use campfire_sim::internals::SimWorldInternals;
use campfire_units::Deaths;
use campfire_values::{DeathKind, NameId};

use super::*;

/// The mode's death kinds, a blast that splashes 30 true damage 3 m about where it goes off and
/// kills by burning, and a bomb's death action that detonates the blast when it burns.
const BLAST: &str = r#"
[actions.blast]
kind = "attack"
targeting = "enemies"
range = "1.0"
windup_ms = 0
period_ms = 1000
amount = 30
damage_kind = "true"
death_kind = "burned"
splash = { radius = "3.0", affects = "enemies" }

[actions.boom]
kind = "death"
targeting = "none"
deaths = ["burned"]
on_resolve = [{ detonate = { weapon = "blast" }, to = "source" }]
"#;

/// Each unit that died in the last tick, with the kind of its death.
fn deaths(game: &Match) -> Vec<(StableId, DeathKind)> {
    let deaths = game.resource::<Deaths>();
    deaths
        .iter()
        .map(|death| (death.fallen.id, death.kind))
        .collect()
}

#[test]
fn a_death_action_of_a_kind_detonates_as_its_unit_dies_of_it() {
    // Three bombs of team 0 at the origin, and a target of team 1 2 m off, in a blast's 3 m, of
    // 50 health: one blast takes it to 20, a second kills it.
    let mut set = mode_packages("fn calc_damage(ctx, d) { d.amount }");
    set.edit(
        DATA,
        Edit::Set("combat.death_kinds", r#"["normal", "burned"]"#),
    );
    set.edit(DATA, Edit::Append(BLAST));
    let bomb = replaced(
        &stat_type("bomb", &[]),
        "on_death = \"stay\" }",
        "on_death = \"stay\", deaths = [\"boom\"] }",
    );
    let target = replaced(
        &stat_type("target", &[]),
        "health = { base = 1000 }",
        "health = { base = 50 }",
    );
    set.edit(UNITS, Edit::Append(&format!("{bomb}{target}")));
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    // The kinds by their places in the mode's `death_kinds`.
    let [normal, burned] = [0, 1].map(DeathKind::at);
    let place = |game: &mut Match, name, x: i32, team| {
        Spawn::named(game, name, (x, 0, 0))
            .team(Team::new(team))
            .place(game)
    };
    let [first, second, third] = [0, 0, 0].map(|x| place(&mut game, "bomb", x, 0));
    let target = place(&mut game, "target", 2, 1);
    Mode::tick_inputs(&mut game, &[]);
    let life = |game: &Match, unit| game.part::<Life>(unit).current();
    let kill = |game: &mut Match, bomb, death| {
        Mode::damage_of_kind(
            game,
            None,
            bomb,
            1000,
            "true",
            DamageCause::Effect { death },
        );
        Mode::tick_inputs(game, &[]);
    };
    assert_eq!(life(&game, target), Num::int(50));

    // A bomb that dies a death of the first kind runs no `boom`: the target keeps its health,
    // the next tick too.
    kill(&mut game, first, normal);
    assert_eq!(deaths(&game), [(first, normal)]);
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(life(&game, target), Num::int(50));

    // One that burns detonates its blast as it dies, which goes off in the next tick's hits:
    // 30 to the target, an enemy, and none to the third bomb, an ally of the blast's team.
    kill(&mut game, second, burned);
    assert_eq!(deaths(&game), [(second, burned)]);
    assert_eq!(life(&game, target), Num::int(50));
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(life(&game, target), Num::int(20));
    assert_eq!(life(&game, third), Num::int(1000));
    assert!(deaths(&game).is_empty());

    // The third's blast kills the target, whose death is of the blast's weapon's kind, burned,
    // where a death of a damage that names none is of the first.
    kill(&mut game, third, burned);
    Mode::tick_inputs(&mut game, &[]);
    assert_eq!(deaths(&game), [(target, burned)]);
    assert!(Mode::failures(&mut game).is_empty());
}
