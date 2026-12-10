use super::*;

/// From tick 20 with a window of 16, tick 20 itself and tick 4, 16 back, are within, and tick 21,
/// ahead, and tick 3, 17 back, are not. A window of 0 holds the present tick alone, and a tick as
/// far ahead as a tick's number goes is still ahead, with no wrap.
#[test]
fn a_rollback_exists_only_within_its_window() {
    for (to, now, max_ticks, within) in [
        (20, 20, 16, true),
        (4, 20, 16, true),
        (21, 20, 16, false),
        (3, 20, 16, false),
        (20, 20, 0, true),
        (19, 20, 0, false),
        (u32::MAX, 0, u16::MAX, false),
    ] {
        assert_eq!(
            Rollback::within(NetTick::new(to), NetTick::new(now), max_ticks)
                .map(|rollback| rollback.tick()),
            within.then_some(NetTick::new(to)),
            "{to} from {now} within {max_ticks}"
        );
    }
}
