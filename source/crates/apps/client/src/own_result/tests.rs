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

#[test]
fn a_matchs_output_tells_its_outcome_by_its_last_line() {
    assert_eq!(OwnResult::Victory.line(), "{\"outcome\":\"victory\"}\n");
    for result in [OwnResult::Victory, OwnResult::Defeat, OwnResult::Draw] {
        assert_eq!(OwnResult::of_output(result.line().as_bytes()), Some(result));
    }
    let output = format!(
        "{}{}\n",
        OwnResult::Defeat.line(),
        OwnResult::Victory.line()
    );
    assert_eq!(
        OwnResult::of_output(output.as_bytes()),
        Some(OwnResult::Victory)
    );
    // No output, a line of no outcome, another field, and bytes of no text tell none.
    for output in [
        &b""[..],
        b"{\"outcome\":\"won\"}\n",
        b"{\"outcome\":\"victory\",\"tick\":3}\n",
        &[0xff, 0xfe, b'\n'],
    ] {
        assert_eq!(OwnResult::of_output(output), None, "{output:?}");
    }
}
