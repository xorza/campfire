use super::*;

#[test]
fn each_wait_is_drawn_below_a_bound_that_doubles_to_the_longest() {
    let jitter = FullJitter::new(Duration::from_secs(1), Duration::from_secs(8));
    let bounds = [0, 1, 2, 3, 4, 9].map(|tries| jitter.wait(tries, [0xFF; 8]));
    let less_a_nanosecond = |seconds| {
        Duration::from_secs(seconds)
            .checked_sub(Duration::from_nanos(1))
            .unwrap()
    };
    assert_eq!(bounds, [1, 2, 4, 8, 8, 8].map(less_a_nanosecond));
    assert_eq!(jitter.wait(2, [0; 8]), Duration::ZERO);
    // Half the draws' range: half the bound.
    let mut half = [0; 8];
    half[7] = 0x80;
    assert_eq!(jitter.wait(1, half), Duration::from_secs(1));
    // Another longest takes the doublings further.
    let longer = FullJitter::new(Duration::from_secs(1), Duration::from_secs(32));
    assert_eq!(longer.wait(9, half), Duration::from_secs(16));
}

#[test]
#[should_panic(expected = "the longest wait is the first doubled")]
fn a_longest_wait_of_no_doubling_is_a_logic_error() {
    let _ = FullJitter::new(Duration::from_secs(1), Duration::from_secs(6));
}
