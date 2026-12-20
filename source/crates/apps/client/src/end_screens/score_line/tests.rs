use campfire_client_files::SideGroup;

use super::*;

fn text(id: &str) -> TextId {
    TextId::new(id).unwrap()
}

#[test]
fn lines_go_from_the_highest_score_and_a_tie_keeps_the_slots_order() {
    // Scores 10, 30, 30, 5 of slots 0, 1, 2 and 4: the two of 30 by their slots, then 10,
    // then 5.
    let scored = [(0, 10), (1, 30), (2, 30), (4, 5)];
    let lines = ScoreLine::by_score(scored.map(|(at, score)| ScoredPlayer {
        player_slot: PlayerSlot::new(at),
        score,
    }));
    let places: Vec<u32> = lines.iter().map(|line| line.last().get()).collect();
    assert_eq!(places, [1, 2, 0, 4]);
    assert!(lines.iter().all(|line| line.name.is_none()));
    assert!(ScoreLine::by_score([]).is_empty());
}

#[test]
fn a_maps_players_are_summed_by_side_after_the_clients_own() {
    let pick = |name: &str| DeclaredName::new(name).unwrap();
    let [america, stealth, gla, china] = ["america", "stealth", "gla", "china"].map(pick);
    let group = |name, relation, picks: &[&DeclaredName]| SideGroup {
        name: text(name),
        relation,
        picks: picks.iter().map(|&pick| pick.clone()).collect(),
    };
    let groups = vec![
        group("usa-allies", Relation::Friendly, &[&america]),
        group("gla-allies", Relation::Friendly, &[&gla, &stealth]),
        group("gla-enemies", Relation::Hostile, &[&gla, &stealth]),
    ];
    let sides = ScoreSides::new(text("player"), groups, None).unwrap();
    // The client plays slot 1 of America. Slots 0 and 5 are its friends; 2 and 4 its GLA
    // enemies, of two factions; 3, of no group's pick, and 6, whom it regards as neutral, on
    // no line; and no friend of GLA's, so no line of them.
    let others = [
        (0, Relation::Friendly, &america),
        (2, Relation::Hostile, &gla),
        (3, Relation::Hostile, &china),
        (4, Relation::Hostile, &stealth),
        (5, Relation::Friendly, &america),
        (6, Relation::Neutral, &gla),
    ];
    let others = others.map(|(at, relation, pick)| SidePlayer {
        player_slot: PlayerSlot::new(at),
        relation,
        pick,
    });
    let lines = ScoreLine::by_side(&sides, PlayerSlot::new(1), &others);
    let line = |name, players: &[u32]| ScoreLine {
        name: Some(text(name)),
        players: players.iter().copied().map(PlayerSlot::new).collect(),
    };
    assert_eq!(
        lines,
        [
            line("player", &[1]),
            line("usa-allies", &[0, 5]),
            line("gla-enemies", &[2, 4]),
        ]
    );
    assert_eq!(lines[2].last(), PlayerSlot::new(4));
}
