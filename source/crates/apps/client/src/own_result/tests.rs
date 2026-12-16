use campfire_mode::MatchResult;
use campfire_values::Team;

use crate::own_result::OwnResult;

#[test]
fn the_result_stands_by_the_clients_team() {
    let [a, b] = [0, 1].map(Team::new);
    let won = MatchResult::Won(a);
    assert_eq!(OwnResult::of(won, Some(a)), Some(OwnResult::Victory));
    assert_eq!(OwnResult::of(won, Some(b)), Some(OwnResult::Defeat));
    assert_eq!(OwnResult::of(won, None), None);
    for own in [Some(a), None] {
        assert_eq!(OwnResult::of(MatchResult::Draw, own), Some(OwnResult::Draw));
    }
}
