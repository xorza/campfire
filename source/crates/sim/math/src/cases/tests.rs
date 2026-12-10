use proptest::arbitrary::any;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;

use super::*;

#[test]
fn two_runs_draw_the_same_inputs() {
    let draw = || {
        let mut runner = TestRunner::new(config());
        let mut next = || any::<u64>().new_tree(&mut runner).unwrap().current();
        [next(), next(), next()]
    };
    let first = draw();
    assert_eq!(draw(), first);
    // The draws differ from each other, so the equality is of a sequence, not of a constant.
    assert_ne!(first[0], first[1]);
    assert!(config().failure_persistence.is_none());
}
