use campfire_protocol::ChatText;
use campfire_protocol::internals::TestKey;

use super::*;

const MODE: PackageFingerprint = PackageFingerprint::new([7; 32]);

/// The line `text` of the test's player `player` in the lobby of `mode`, signed at the tests'
/// time and `second` after it.
fn line(player: u8, mode: PackageFingerprint, text: &str, second: u64) -> LobbyLine {
    let main = TestKey::client_signer(TestKey::of(player));
    LobbyLine::sign(
        &main,
        mode,
        &ChatText::new(text).unwrap(),
        TestKey::NOW + second,
    )
}

fn texts(lines: &LobbyLines) -> Vec<&str> {
    lines.iter().map(|line| line.text().as_str()).collect()
}

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

#[test]
fn the_lobby_holds_each_line_once_paced_by_its_author_and_its_newest_hundred() {
    let mut lines = LobbyLines::default();
    let hello = line(1, MODE, "hello", 0);
    assert!(lines.take(hello.clone(), MODE, ms(1_000)));
    // The same line from another relay, however late, is held once.
    assert!(!lines.take(hello, MODE, ms(5_000)));
    // Another player's line comes at once; its author's next within 0.66 s of their last is
    // dropped, and one at 0.66 s is held.
    assert!(lines.take(line(2, MODE, "hi", 0), MODE, ms(1_001)));
    assert!(!lines.take(line(1, MODE, "flood", 1), MODE, ms(1_659)));
    assert!(lines.take(line(1, MODE, "again", 1), MODE, ms(1_660)));
    // Another mode's line is not held.
    let other = PackageFingerprint::new([8; 32]);
    assert!(!lines.take(line(3, other, "lost", 0), MODE, ms(9_000)));
    assert_eq!(texts(&lines), ["hello", "hi", "again"]);
    // Past 100, the oldest go: 98 more of player 3, a second apart, keep the last 100.
    for at in 0..98 {
        let said = line(3, MODE, &format!("{at}"), at);
        assert!(lines.take(said, MODE, ms(10_000 + 1_000 * at)));
    }
    let held = texts(&lines);
    assert_eq!(held.len(), LobbyLines::MOST);
    assert_eq!(held[..3], ["hi", "again", "0"]);
    assert_eq!(held[99], "97");
}
