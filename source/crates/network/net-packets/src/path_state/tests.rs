use core::time::Duration;

use super::*;
use crate::new_reno::MAX_DATAGRAM;
use crate::rtt_estimator::INITIAL_RTT;

/// A path with a sample of 40 ms, a window a loss halved to 6,000 and two datagrams in flight
/// is restarted at 100 ms: the estimate is the initial 333 ms, the window 12,000 with the
/// 2,400 bytes in flight, so 9,600 of room. A packet sent at 100 ms or before is the old
/// path's: its loss halves nothing and its acknowledgement grows nothing, while one sent
/// after, with the frame's window full, grows the window by its bytes.
#[test]
fn a_restarted_path_keeps_the_flight_and_takes_nothing_from_the_old_packets() {
    let mut path = PathState::default();
    path.rtt.update(
        Duration::from_millis(40),
        Duration::ZERO,
        Instant::from_millis(40),
    );
    for _ in 0..3 {
        path.reno.on_sent(MAX_DATAGRAM);
    }
    path.reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(10),
        Instant::from_millis(50),
    );
    assert_eq!(path.reno.window(), 6_000);
    assert!(path.carried(Instant::from_millis(0)));

    let mut path = path.restarted(Instant::from_millis(100));
    assert_eq!(path.rtt.smoothed(), INITIAL_RTT);
    assert_eq!(path.rtt.first_sample(), None);
    assert_eq!(path.reno.window(), 12_000);
    assert_eq!(path.reno.bytes_in_flight(), 2_400);
    assert_eq!(path.reno.room(), 9_600);
    assert_eq!(
        [
            Instant::from_millis(99),
            Instant::from_millis(100),
            Instant::from_millis(101)
        ]
        .map(|sent_at| path.carried(sent_at)),
        [false, false, true]
    );
    path.reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(100),
        Instant::from_millis(150),
    );
    assert_eq!(path.reno.window(), 12_000);
    for _ in 0..9 {
        path.reno.on_sent(MAX_DATAGRAM);
    }
    path.reno.on_frame_sent();
    path.reno.on_acked(MAX_DATAGRAM, Instant::from_millis(100));
    assert_eq!(path.reno.window(), 12_000);
    path.reno.on_acked(MAX_DATAGRAM, Instant::from_millis(101));
    assert_eq!(path.reno.window(), 13_200);
    assert_eq!(path.reno.bytes_in_flight(), 8 * MAX_DATAGRAM);
}
