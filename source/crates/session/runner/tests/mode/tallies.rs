//! The mode's tallies count each player's made units, losses, kills and gains through a match, and
//! its end puts them and each score on the match's entity (04-capabilities/games.md, A player's tallies
//! are the mode's).

use std::error::Error as _;

use campfire_actions::ProgressDues;
use campfire_package::LoadProblem;
use campfire_players::GainKind;
use campfire_sim::internals::SimWorldInternals;
use campfire_values::DeathKind;

use super::*;

#[test]
fn a_matchs_end_holds_each_players_tallies_and_the_score_they_weigh() {
    let script = r#"
fn on_input(ctx, player, name, value) {
    if name == "gold" {
        ctx.add_resource(player, "gold", 7);
    } else if name == "hero" {
        ctx.win(value);
    }
}
"#;
    // Grunts made, worth 100 each; grunts lost; grunts killed, worth 100; and the gold the script
    // gave, worth 1 each, which leaves out a gain of income.
    let tallies = "\n[[tallies]]\nname = \"made\"\nmade = \"all:grunt\"\nscore = 100\n\n\
                   [[tallies]]\nname = \"lost\"\nlost = \"all:grunt\"\n\n\
                   [[tallies]]\nname = \"killed\"\nkilled = \"all:grunt\"\nscore = 100\n\n\
                   [[tallies]]\nname = \"earned\"\nearned = { resource = \"gold\", from = \
                   [\"script\"] }\nscore = 1\n\n\
                   [actions.train_grunt]\nname = \"action-train-grunt\"\nkind = \"train\"\ntargeting = \"none\"\n\
                   cost = { mana = 30 }\nwindup_ms = 100\nunit_type = \"grunt\"\n";
    let mut set = mode_packages(script);
    set.edit(DATA, Edit::Append(tallies));
    set.edit(LOCALE, Edit::Append("action-train-grunt = Grunt"));
    set.edit(UNITS, Edit::Append(&stat_type("barracks", &[])));
    set.edit(
        UNITS,
        Edit::Append("production = { queue = 2 }\nslots = { spell = [\"train_grunt\"] }\n"),
    );
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let [first, second, third] = [0, 1, 2].map(PlayerSlot::new);
    // Player 0's barracks and player 1's grunt, of team a, and player 2's two grunts, of b; each
    // placed, so made by no production.
    let place = |game: &mut Match, name, slot: PlayerSlot, team| {
        Spawn::named(game, name, Vec3::ZERO)
            .team(Team::new(team))
            .owner(slot)
            .place(game)
    };
    let barracks = place(&mut game, "barracks", first, 0);
    let ally = place(&mut game, "grunt", second, 0);
    let [foe, stray] = [0, 0].map(|_| place(&mut game, "grunt", third, 1));
    Mode::tick_inputs(&mut game, &[]);
    // The barracks trains a grunt in 100 ms, a tick, which leaves as the tick ends.
    let producer = game.unit_entity(barracks);
    ProgressDues::change(&mut game, barracks, producer, |progress, dues| {
        progress.order(0, ActionTarget::None, dues);
    })
    .unwrap();
    Mode::tick_inputs(&mut game, &[]);
    Mode::tick_inputs(&mut game, &[]);
    // The barracks kills the foe, of a hostile team, and the ally, of its own; the stray dies of
    // no unit's hand: player 2 lost one grunt, player 1 one, and player 0 killed one.
    let kill = |game: &mut Match, killer, victim| {
        Mode::damage_of_kind(
            game,
            killer,
            victim,
            1000,
            "true",
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
    };
    kill(&mut game, Some(barracks), foe);
    kill(&mut game, Some(barracks), ally);
    kill(&mut game, None, stray);
    Mode::tick_inputs(&mut game, &[]);
    // Player 0 takes 7 gold from the script twice, and 50 of income, which no tally counts.
    let gold = resource("gold").unwrap();
    let mut resources = game.player_resources_mut(first).unwrap();
    resources.try_gain(gold, 50, GainKind::Income).unwrap();
    Mode::tick_inputs(&mut game, &[(0, input("gold", "")), (0, input("gold", ""))]);
    assert!(
        game.get::<MatchTallies>(game.match_entity().unwrap())
            .is_none()
    );
    Mode::tick_inputs(&mut game, &[(0, input("hero", "a"))]);
    assert_eq!(Mode::failures(&mut game), []);
    let entity = game.match_entity().unwrap();
    let ended = game.get::<MatchTallies>(entity).unwrap();
    let names = game.resource::<MatchNames>();
    let ids =
        ["made", "lost", "killed", "earned"].map(|name| names.named::<TallyId>(name).unwrap());
    let counts = |slot| ids.map(|id| ended.count(slot, id));
    assert_eq!(ended.player_slots(), 3);
    assert_eq!(counts(first), [1, 0, 1, 14]);
    assert_eq!(counts(second), [0, 1, 0, 0]);
    assert_eq!(counts(third), [0, 1, 0, 0]);
    // Player 0: 1 × 100 + 1 × 100 + 14 × 1.
    let scores = [first, second, third].map(|slot| ended.score(slot));
    assert_eq!(scores, [214, 0, 0]);

    // Two tallies of one name refuse the mode's load.
    let mut set = mode_packages(script);
    set.edit(
        DATA,
        Edit::Append("\n[[tallies]]\nname = \"lost\"\nlost = \"all\"\n\n[[tallies]]\nname = \"lost\"\nkilled = \"all\"\n"),
    );
    let error = set.load().unwrap_err();
    assert!(matches!(*error.problem, LoadProblem::Rule { .. }));
    let problem = error.problem.source().unwrap();
    assert_eq!(problem.to_string(), "two tallies named lost");
}

#[test]
fn a_script_pauses_a_tally_and_leaves_a_players_score_out() {
    // Each input names what the script does: pauses or counts the losses, shows or hides its
    // player's score, pauses the gains, or ends the match.
    let script = r#"
fn on_input(ctx, player, name, value) {
    if name == "gold" {
        ctx.set_tally_counting("lost", value == "on");
    } else if name == "out" {
        ctx.set_score_shown(player, value == "on");
    } else if name == "probe" {
        ctx.set_tally_counting("earned", false);
    } else if name == "hero" {
        ctx.win(value);
    }
}
"#;
    let tallies = "\n[[tallies]]\nname = \"lost\"\nlost = \"all:grunt\"\nscore = 10\n\n\
                   [[tallies]]\nname = \"killed\"\nkilled = \"all:grunt\"\n\n\
                   [[tallies]]\nname = \"earned\"\nearned = { resource = \"gold\", from = \
                   [\"script\"] }\n";
    let mut set = mode_packages(script);
    set.edit(DATA, Edit::Append(tallies));
    let mut game = started(&set, ScriptLimits::ROOMY).unwrap();
    let [first, second, third] = [0, 1, 2].map(PlayerSlot::new);
    let place = |game: &mut Match, slot: PlayerSlot, team| {
        Spawn::named(game, "grunt", Vec3::ZERO)
            .team(Team::new(team))
            .owner(slot)
            .place(game)
    };
    let killer = place(&mut game, first, 0);
    let [before, paused, after, spared, hunted] = [0; 5].map(|_| place(&mut game, third, 1));
    Mode::tick_inputs(&mut game, &[]);
    let kill = |game: &mut Match, victim| {
        let cause = DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        };
        Mode::damage_of_kind(game, Some(killer), victim, 1000, "true", cause);
    };
    // One grunt dies with the losses counted, one with them paused, and one with them counted
    // again: the count holds through the pause, and the kills, never paused, count all three.
    kill(&mut game, before);
    Mode::tick_inputs(&mut game, &[]);
    Mode::tick_inputs(
        &mut game,
        &[(0, input("gold", "off")), (1, input("out", "off"))],
    );
    kill(&mut game, paused);
    Mode::tick_inputs(&mut game, &[(2, input("out", "off"))]);
    Mode::tick_inputs(
        &mut game,
        &[(0, input("gold", "on")), (2, input("out", "on"))],
    );
    kill(&mut game, after);
    Mode::tick_inputs(&mut game, &[]);
    // A kill counts by how the killer's team regards the fallen's, not by how that regards it.
    for (victim, regards) in [
        (spared, [Relation::Neutral, Relation::Hostile]),
        (hunted, [Relation::Hostile, Relation::Neutral]),
    ] {
        let [a, b] = [0, 1].map(Team::new);
        let mut relations = game.relations_mut();
        relations.regard(a, b, regards[0]);
        relations.regard(b, a, regards[1]);
        kill(&mut game, victim);
        Mode::tick_inputs(&mut game, &[]);
    }
    assert_eq!(Mode::failures(&mut game), []);
    // A tally of gains is the player's resources' own, so the call to pause it fails.
    Mode::tick_inputs(&mut game, &[(0, input("probe", ""))]);
    let failures = Mode::failures(&mut game);
    assert_eq!(failures.len(), 1, "{failures:?}");
    Mode::tick_inputs(&mut game, &[(0, input("hero", "a"))]);
    let ended = (game.get::<MatchTallies>(game.match_entity().unwrap())).unwrap();
    let names = game.resource::<MatchNames>();
    let [lost, killed] = ["lost", "killed"].map(|name| names.named::<TallyId>(name).unwrap());
    assert_eq!(ended.count(third, lost), 4);
    assert_eq!(ended.count(first, killed), 4);
    assert_eq!(ended.score(third), 40);
    let shown = [first, second, third].map(|slot| ended.shows(slot));
    assert_eq!(shown, [true, false, true]);
}
