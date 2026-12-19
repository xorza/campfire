//! How a map's scripts set its teams to regard another, or to be regarded, otherwise than their
//! players do, as Zero Hour's rules package's mode runs them, played by a test mode (campaign.md, A
//! map's team that regards apart is a team of its own).

use campfire_common::PlayerSlot;
use campfire_mode::internals::ModeWorldInternals;
use campfire_names::MatchNames;
use campfire_units::{Owner, UnitsWorld};
use campfire_values::{Relation, Team, UnitType};

use crate::runner::map_sequences::{Runs, Scripts, SequenceMatch, scripts};

/// The four teams a case reads, then the neutral side's.
const TEAMS: [&str; 5] = ["player_1", "player_2", "apart_1", "apart_2", "neutral"];

/// How each of `TEAMS` regards each, a row a team, by the first letter of each relation. The test
/// mode leaves Hero and the neutral side hostile.
fn regards(play: &SequenceMatch) -> [String; 5] {
    let world = play.world();
    let relations = world.relations();
    let teams = TEAMS.map(|name| world.resource::<MatchNames>().named::<Team>(name).unwrap());
    teams.map(|of| {
        let regard = |other| match relations.between(of, other) {
            Relation::Hostile => 'h',
            Relation::Neutral => 'n',
            Relation::Friendly => 'f',
        };
        teams.map(regard).iter().collect()
    })
}

/// The player and the team of the map's unit of the name `name`.
fn side(play: &SequenceMatch, name: &str) -> (Option<u32>, String) {
    let world = play.world();
    let unit = world.map_unit_named(name).unwrap();
    let side = world.allegiance_of(unit).unwrap();
    let names = world.resource::<MatchNames>();
    let player = side.owner.map(|slot: PlayerSlot| slot.get());
    let team = names.teams().unwrap().names().name(side.team).unwrap();
    (player, team.to_owned())
}

#[test]
fn a_maps_team_regards_apart_from_its_player_and_is_regarded_so() {
    // Hero and Enemy are hostile. At the start Enemy regards Hero's Captives as neutral: they take
    // the first team apart, of Hero's still, a friend of Hero's own that sees as one with it,
    // which regards Enemy as Hero does, an enemy.
    let mut play = SequenceMatch::start(UNITS, &scripts(OVERRIDES));
    play.play(1);
    assert_eq!(side(&play, "Captive"), (Some(0), "apart_1".to_owned()));
    assert_eq!(side(&play, "Guard"), (Some(1), "player_2".to_owned()));
    assert_eq!(regards(&play)[..3], ["fhfhh", "hfnhn", "fhfhn"]);
    let world = play.world();
    let named = |name: &str| world.resource::<MatchNames>().named::<Team>(name).unwrap();
    let relations = world.relations();
    assert!(relations.see_as_one(named("player_1"), named("apart_1")));
    assert!(!relations.see_as_one(named("player_2"), named("apart_1")));
    assert_eq!(play.ints("map_teams_apart"), [0]);

    // Enemy's Guards regard Hero as neutral, so the Captives with him, whom they then take as
    // friends, as a team's regard of a team comes before that of its player; Hero still regards them
    // as enemies, and Enemy's own team keeps its regards.
    play.play(11);
    assert_eq!(side(&play, "Guard"), (Some(1), "apart_2".to_owned()));
    assert_eq!(
        regards(&play),
        ["fhfhh", "hfnfn", "fhfhn", "nfffn", "hnnnf"]
    );

    // Enemy's regard of the Captives goes, so it is hostile again, and Hero takes Enemy as a friend,
    // as do his Captives, one way. Guard comes off Guards, so it is back on Enemy's team, while a
    // dozer made on Guards stands on its team apart.
    play.play(21);
    assert_eq!(
        regards(&play),
        ["ffffh", "hfhfn", "ffffn", "nfffn", "hnnnf"]
    );
    assert_eq!(side(&play, "Guard"), (Some(1), "player_2".to_owned()));
    let world = play.world();
    let apart = world
        .resource::<MatchNames>()
        .named::<Team>("apart_2")
        .unwrap();
    let mut units = world.try_query::<(&Team, &Owner, &UnitType)>().unwrap();
    let made: Vec<PlayerSlot> = (units.iter(world))
        .filter(|&(&team, ..)| team == apart)
        .map(|(_, owner, _)| owner.player_slot())
        .collect();
    assert_eq!(made, [PlayerSlot::new(1)]);

    // Enemy's own team regards the Captives as neutral, before how Enemy does, and holds no team
    // apart; they join Scouts, of Enemy's, so come to Enemy's team. A team of no unit's instance, as
    // Lost, and a removal of none change nothing.
    play.play(31);
    assert_eq!(regards(&play)[1], "hfnfn");
    assert_eq!(side(&play, "Captive"), (Some(1), "player_2".to_owned()));
    assert_eq!(play.ints("map_teams_apart"), [0, 2, 1]);
    assert_eq!(play.ints("map_override_regards"), [1, 2, 1]);

    // Scouts takes the last team apart, and Captive with it, so Lost, which has an instance now,
    // finds none left, and its override changes nothing.
    play.play(41);
    assert_eq!(side(&play, "Captive"), (Some(1), "apart_4".to_owned()));
    assert_eq!(play.ints("map_teams_apart"), [0, 2, 1, 3]);
    assert_eq!(play.ints("map_override_regards"), [1, 2, 1, 1]);
}

/// Hero's Captive, and Enemy's Tank, Guard and Scout.
const UNITS: &str = r#"
[[units]]
unit_type = "dozer"
team = "player_1"
owner = 0
name = "Captive"
position = [0, 0]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Tank"
position = [8, 0]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Guard"
position = [8, 5]

[[units]]
unit_type = "dozer"
team = "player_2"
owner = 1
name = "Scout"
position = [8, -5]
"#;

/// The overrides, at frames 0, 10, 20, 30 and 40.
const OVERRIDES: Scripts<'_> = Scripts {
    teams: r#"{ name = "Captives", team = "player_1", player = 0, units = [0] }, { name = "teamEnemy", team = "player_2", player = 1, units = [1], kept = true }, { name = "Guards", team = "player_2", player = 1, units = [2] }, { name = "Scouts", team = "player_2", player = 1, units = [3] }, { name = "Lost", team = "player_2", player = 1, units = [] }"#,
    lists: &[
        (
            Runs::AtStart,
            &[
                "player_set_override_relation_to_team { player = 1 }, { team = 0 }, 1",
                "set_timer 0, 10",
                "set_timer 1, 20",
                "set_timer 2, 30",
                "set_timer 3, 40",
            ],
        ),
        (
            Runs::After(0),
            &[
                "team_set_override_relation_to_player { team = 2 }, { player = 0 }, 1",
                "team_set_override_relation_to_team { team = 2 }, { team = 0 }, 2",
            ],
        ),
        (
            Runs::After(1),
            &[
                "player_remove_override_relation_to_team { player = 1 }, { team = 0 }",
                "player_relates_player { player = 0 }, { player = 1 }, 2",
                "team_stop_and_disband { team = 2 }",
                r#"create_unnamed_on_team_at_waypoint { unit_type = "dozer" }, { team = 2 }, { waypoint = 0 }"#,
            ],
        ),
        (
            Runs::After(2),
            &[
                "team_set_override_relation_to_team { team = 1 }, { team = 0 }, 1",
                "team_set_override_relation_to_team { team = 4 }, { team = 0 }, 1",
                "player_remove_override_relation_to_team { player = 0 }, { team = 0 }",
                "team_merge_into_team { team = 0 }, { team = 3 }",
            ],
        ),
        (
            Runs::After(3),
            &[
                "player_set_override_relation_to_team { player = 0 }, { team = 3 }, 1",
                r#"create_unnamed_on_team_at_waypoint { unit_type = "dozer" }, { team = 4 }, { waypoint = 0 }"#,
                "player_set_override_relation_to_team { player = 0 }, { team = 4 }, 2",
            ],
        ),
    ],
};
