use campfire_net_sync::InputDelaySetup;

use super::*;

#[test]
fn the_rollback_depth_keeps_to_the_prediction_limit() {
    let mut policy = RollbackSetup::default();
    assert_eq!(policy.max_rollback_ticks, 20);

    let balanced = InputTimelineSetup::default().with_input_delay(InputDelaySetup::balanced());
    assert_eq!(policy.effective_max_rollback_ticks(&balanced), 7);

    policy.max_rollback_ticks = 5;
    assert_eq!(policy.effective_max_rollback_ticks(&balanced), 5);

    let three_predicted =
        InputTimelineSetup::default().with_input_delay(InputDelaySetup::new(0, 3, 3));
    assert_eq!(policy.effective_max_rollback_ticks(&three_predicted), 3);
}
