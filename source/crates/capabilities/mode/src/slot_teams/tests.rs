use campfire_common::DeclaredName;

use super::*;

/// Three teams: `a` of 1 player slot that holds up to 3, `b` of 1, and `camps` of none.
fn teams() -> [TeamManifest; 3] {
    let team = |name: &str, player_slots, most| TeamManifest {
        name: DeclaredName::new(name).unwrap(),
        player_slots,
        most,
    };
    [
        team("a", 1, Some(3)),
        team("b", 1, None),
        team("camps", 0, None),
    ]
}

fn pick(player_slot: u32, team: &str) -> TeamPick {
    TeamPick {
        player_slot: PlayerSlot::new(player_slot),
        team: DeclaredName::new(team).unwrap(),
    }
}

#[test]
fn a_player_slot_plays_its_picked_team_and_one_of_none_fills_the_teams_in_order() {
    let teams = teams();
    let team = Team::new;
    // No pick: each player slot fills the next team's player slots in order.
    let none = SlotTeams::none(2);
    assert_eq!(none.places(), [SlotTeams::NONE; 2]);
    assert_eq!(none.teams(&teams), Ok(vec![team(0), team(1)]));
    // Player slots 1 and 2 picked on `a`, up to its most of 3: player slot 0, of no pick, finds
    // `a` full past its 1 player slot, and takes `b`.
    let picked = SlotTeams::named(&teams, 3, &[pick(1, "a"), pick(2, "a")]).unwrap();
    assert_eq!(picked.places(), [SlotTeams::NONE, 0, 0]);
    assert_eq!(picked.teams(&teams), Ok(vec![team(1), team(0), team(0)]));
    assert_eq!(SlotTeams::checked(&teams, 3, picked.places()), Ok(picked));
    // A pick may put a player on a team of its own beside one that fills in.
    let apart = SlotTeams::named(&teams, 2, &[pick(0, "b")]).unwrap();
    assert_eq!(apart.teams(&teams), Ok(vec![team(1), team(0)]));
}

#[test]
fn a_team_pick_the_teams_cannot_hold_is_refused() {
    let teams = teams();
    let named = |player_slots, picks: &[TeamPick]| SlotTeams::named(&teams, player_slots, picks);
    assert_eq!(
        named(2, &[pick(2, "a")]),
        Err(TeamPickError::PlayerSlot(PlayerSlot::new(2)))
    );
    assert_eq!(
        named(2, &[pick(0, "c")]),
        Err(TeamPickError::Unknown(DeclaredName::new("c").unwrap()))
    );
    assert_eq!(
        named(2, &[pick(0, "a"), pick(0, "b")]),
        Err(TeamPickError::Twice(PlayerSlot::new(0)))
    );
    // `b` holds 1, and `camps` none.
    let most = |team: &str, most| TeamPickError::Most {
        team: DeclaredName::new(team).unwrap(),
        most,
    };
    assert_eq!(named(2, &[pick(0, "b"), pick(1, "b")]), Err(most("b", 1)));
    assert_eq!(named(1, &[pick(0, "camps")]), Err(most("camps", 0)));
    assert_eq!(
        named(4, &[pick(0, "a"), pick(1, "a"), pick(2, "a"), pick(3, "a")]),
        Err(most("a", 3))
    );
    // Player slots 0 and 1 on `b`'s and `a`'s player slots leave player slot 2 no team.
    assert_eq!(
        named(3, &[pick(0, "b"), pick(1, "a")]),
        Err(TeamPickError::Full(PlayerSlot::new(2)))
    );
    // Terms of another count, or a place past the teams.
    assert_eq!(
        SlotTeams::checked(&teams, 2, &[SlotTeams::NONE]),
        Err(TeamPickError::Count {
            given: 1,
            expected: 2
        })
    );
    assert_eq!(
        SlotTeams::checked(&teams, 1, &[3]),
        Err(TeamPickError::Place {
            player_slot: PlayerSlot::new(0),
            place: 3
        })
    );
}
