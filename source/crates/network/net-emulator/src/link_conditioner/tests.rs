use core::time::Duration;

use campfire_math::Num;

use super::*;

#[test]
fn a_duplicated_packet_is_queued_twice() {
    let mut conditioner = LinkConditioner::new(
        LinkModel::perfect()
            .with_latency(Duration::from_millis(30))
            .with_duplicate(Num::ONE),
    );
    conditioner.condition_packet(7_u32, 100, Instant::ZERO);
    let due = Instant::from_elapsed(Duration::from_millis(30));
    assert_eq!(
        conditioner.pop_packet(due.saturating_sub(Duration::from_millis(1))),
        None,
        "nothing is due before the latency"
    );
    assert_eq!(conditioner.pop_packet(due), Some(7));
    assert_eq!(conditioner.pop_packet(due), Some(7));
    assert_eq!(conditioner.pop_packet(due), None);
}

/// A frame's packets share one receive instant, so a constant latency makes them due together.
#[test]
fn packets_due_at_one_instant_leave_in_their_arrival_order() {
    let mut conditioner =
        LinkConditioner::new(LinkModel::perfect().with_latency(Duration::from_millis(30)));
    for packet in 0..8_u32 {
        conditioner.condition_packet(packet, 100, Instant::ZERO);
    }
    let due = Instant::from_elapsed(Duration::from_millis(30));
    let delivered = core::iter::from_fn(|| conditioner.pop_packet(due)).collect::<Vec<_>>();
    assert_eq!(delivered, (0..8).collect::<Vec<_>>());
}
