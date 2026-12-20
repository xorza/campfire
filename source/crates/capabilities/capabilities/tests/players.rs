use std::panic;
use std::sync::Arc;

use campfire_capabilities::{Match, Release};
use campfire_common::PlayerSlot;
use campfire_declarations::Role;
use campfire_names::{MatchNames, Teams};
use campfire_players::*;
use campfire_sim::{Capability, SimComponent, SnapshotError, StableId};
use campfire_stats::PlayerModifiers;
use campfire_units::UnitsWorld;
use campfire_values::{Names, Relations, Team};

#[test]
fn a_match_with_no_mode_starts_with_its_entity_then_its_players_and_none_joins_one_unstarted() {
    // Two players, of teams 1 then 0, with two resources each: the match's entity holds
    // relations of hostile teams, and each player's its slot, its team, the stats' part and
    // two resources at 0.
    let mut game = Match::builder(&[Capability::Stats])
        .role(Role::Rules)
        .unstarted()
        .build();
    Players::start_without_mode(&mut game, [Team::new(1), Team::new(0)], 2);
    let entity = game.match_entity().unwrap();
    assert_eq!(game.get::<Relations>(entity), Some(&Relations::default()));
    for (slot, team) in [(0, 1), (1, 0)] {
        let slot = PlayerSlot::new(slot);
        let player = game.entity(game.player_entity(slot).unwrap());
        assert_eq!(player.get::<Player>(), Some(&Player::new(slot)));
        assert_eq!(player.get::<Team>(), Some(&Team::new(team)));
        assert_eq!(
            player.get::<PlayerModifiers>(),
            Some(&PlayerModifiers::default())
        );
        assert_eq!(game.player_resources(slot), Some(&PlayerResources::new(2)));
    }
    assert_eq!(game.player_entity(PlayerSlot::new(2)), None);

    // A player joins only a match that started: one of no match entity refuses it.
    let mut unstarted = Match::builder(&[Capability::Stats])
        .role(Role::Rules)
        .unstarted()
        .build();
    let joined = panic::catch_unwind(panic::AssertUnwindSafe(|| {
        Players::spawn(&mut unstarted, 1, 0);
    }));
    let refusal = joined.unwrap_err();
    assert_eq!(
        refusal.downcast_ref::<&str>(),
        Some(&"players join a match that started, which holds its entity")
    );
}

#[test]
fn a_player_restores_only_on_the_team_it_plays_for() {
    // Two teams of a player slot each: player 0 plays for the first, player 1 for the second.
    let start = || {
        let mut game = Match::builder(&[Capability::Stats])
            .role(Role::Rules)
            .unstarted()
            .build();
        let mut names = Names::default();
        for name in ["north", "south"] {
            names.add(name);
        }
        let teams = Teams::new(Arc::new(names), [1, 1], vec![Team::new(0), Team::new(1)]);
        MatchNames::amend(&mut game, |_, names| names.set_teams(Arc::new(teams)));
        Players::start_without_mode(&mut game, [Team::new(0), Team::new(1)], 0);
        game
    };
    let mut game = start();
    assert_eq!(Release::refusal_into(&game, &mut start()), None);
    // A snapshot whose player 0 holds the other team is refused at that player: vision would
    // fill its sight by the team its entity holds.
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(player).insert(Team::new(1));
    let refused = SnapshotError::Invalid {
        ty: Player::NAME,
        id: Some(StableId::of_player(PlayerSlot::new(0))),
    };
    assert_eq!(Release::refusal_into(&game, &mut start()), Some(refused));
}

#[test]
fn a_restore_refuses_an_amount_or_a_total_below_none() {
    // One player of two resources: its amounts and totals at 0 restore, and each held at -1,
    // which no payment or gain leaves, is refused at that player.
    let start = || {
        let mut game = Match::builder(&[Capability::Stats])
            .role(Role::Rules)
            .unstarted()
            .build();
        Players::start_without_mode(&mut game, [Team::new(0)], 2);
        game
    };
    let mut game = start();
    assert_eq!(Release::refusal_into(&game, &mut start()), None);
    let player = game.player_entity(PlayerSlot::new(0)).unwrap();
    let refused = SnapshotError::Invalid {
        ty: PlayerResources::NAME,
        id: Some(StableId::of_player(PlayerSlot::new(0))),
    };
    for (row, at) in [(0, 1), (1, 0), (1, 5)] {
        let mut flawed = game.get::<PlayerResources>(player).unwrap().clone();
        flawed.held_mut()[row][at] = -1;
        game.entity_mut(player).insert(flawed);
        assert_eq!(
            Release::refusal_into(&game, &mut start()),
            Some(refused.clone()),
            "{row} {at}"
        );
        game.entity_mut(player).insert(PlayerResources::new(2));
    }
}
