use super::*;

#[test]
fn a_team_pick_reads_as_a_player_slot_and_a_team() {
    let read = |text: &str| text.parse::<TeamPick>();
    assert_eq!(
        read("2=player_1"),
        Ok(TeamPick {
            player_slot: PlayerSlot::new(2),
            team: DeclaredName::new("player_1").unwrap(),
        })
    );
    assert_eq!(read("player_1"), Err(TeamPickTextError::Form));
    assert_eq!(
        read("two=player_1"),
        Err(TeamPickTextError::PlayerSlot("two".to_owned()))
    );
    assert_eq!(
        read("-1=player_1"),
        Err(TeamPickTextError::PlayerSlot("-1".to_owned()))
    );
    assert_eq!(
        read("0=Player 1"),
        Err(TeamPickTextError::Team("Player 1".to_owned()))
    );
}
