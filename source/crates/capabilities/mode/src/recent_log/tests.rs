use super::*;

/// The values `log` still holds of those after its first `played`.
fn since(log: &RecentLog<char, 4>, played: u64) -> Vec<char> {
    log.since(played).map(|given| given.value).collect()
}

#[test]
fn a_client_plays_what_is_past_its_count_that_the_match_still_holds() {
    let mut log = RecentLog::default();
    assert!(since(&log, 0).is_empty());
    for (value, tick) in [('a', 4), ('b', 7), ('c', 7)] {
        log.give(value, Tick::new(tick));
    }
    // Of 3, a client that played 1 plays the 2 after it, the oldest first; one that played all
    // 3, or more, as a count it holds of an earlier match never is, plays none.
    assert_eq!(log.given(), 3);
    assert_eq!(since(&log, 1), ['b', 'c']);
    assert_eq!(since(&log, 0), ['a', 'b', 'c']);
    assert!(since(&log, 3).is_empty());
    assert!(since(&log, 4).is_empty());
    // Before tick 4 it gave none, before 5 to 7 one, and before 8 all 3.
    let before = [4, 5, 7, 8].map(|tick| log.given_before(Tick::new(tick)));
    assert_eq!(before, [0, 1, 1, 3]);
    // 3 more, 6 in all: the last 4 alone are held, the first 2 gone, so a client that played 1
    // plays the 4 it can.
    for value in ['d', 'e', 'f'] {
        log.give(value, Tick::new(9));
    }
    assert_eq!(log.given(), 6);
    assert_eq!(since(&log, 1), ['c', 'd', 'e', 'f']);
    assert_eq!(log.given_before(Tick::new(9)), 3);
    assert_eq!(since(&log, 4), ['e', 'f']);
}

#[test]
fn a_state_holds_no_more_than_the_match_gave_nor_than_its_most_in_the_order_of_ticks() {
    let log = |given, held: &[(char, u64)]| RecentLog::<char, 2> {
        given,
        recent: (held.iter())
            .map(|&(value, tick)| Logged {
                value,
                tick: Tick::new(tick),
            })
            .collect(),
    };
    let holds = |log: RecentLog<char, 2>| log.holds(char::is_ascii_lowercase);
    assert!(holds(log(0, &[])));
    assert!(holds(log(5, &[('a', 1), ('b', 1)])));
    assert!(!holds(log(1, &[('a', 1), ('b', 1)])));
    assert!(!holds(log(5, &[('a', 2), ('b', 1)])));
    assert!(!holds(log(5, &[('a', 1), ('b', 1), ('c', 1)])));
    assert!(!holds(log(5, &[('a', 1), ('B', 1)])));
}
