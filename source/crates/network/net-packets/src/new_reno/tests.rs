use super::*;

impl NewReno {
    pub(crate) const fn window(&self) -> usize {
        self.window
    }

    pub(crate) const fn bytes_in_flight(&self) -> usize {
        self.bytes_in_flight
    }
}

/// With the window full, an acknowledgement of 1,200 bytes grows it by 1,200 in slow start:
/// 12,000 to 13,200. A loss halves it to 6,600 and sets the threshold there; an
/// acknowledgement of a packet sent before the loss grows nothing, and one sent after, in
/// congestion avoidance, grows it by nothing until a window's bytes were acknowledged.
#[test]
fn the_window_grows_and_halves_by_newreno() {
    let mut reno = NewReno::default();
    for _ in 0..10 {
        reno.on_sent(MAX_DATAGRAM);
    }
    reno.on_frame_sent();
    assert_eq!(reno.room(), 0);
    reno.on_acked(MAX_DATAGRAM, Instant::from_millis(0));
    assert_eq!(reno.window(), 13_200);
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(1),
        Instant::from_millis(10),
    );
    assert_eq!(reno.window(), 6_600);
    // The frame filled its window, so its acknowledgements may grow it: the first is of the
    // recovery's own packet, and the second finds no window's bytes acknowledged yet.
    reno.on_acked(MAX_DATAGRAM, Instant::from_millis(5));
    assert_eq!(reno.window(), 6_600);
    reno.on_acked(MAX_DATAGRAM, Instant::from_millis(11));
    assert_eq!(reno.window(), 6_600);
    assert_eq!(reno.bytes_in_flight(), 6 * MAX_DATAGRAM);
}

/// In congestion avoidance at 6,000 bytes, with the window kept full of 200-byte packets, 29
/// acknowledgements, 5,800 bytes, grow nothing, and the 30th, 6,000, grows it by a datagram, to
/// 7,200; the next datagram takes 7,200 bytes more. Each acknowledgement's 1,200 · 200 / 6,000
/// = 40 bytes would grow it the same here, but 36.4, at 6,600, truncates to 36.
#[test]
fn the_window_grows_a_datagram_for_each_window_acknowledged() {
    let mut reno = NewReno::default();
    reno.on_sent(MAX_DATAGRAM);
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(1),
        Instant::from_millis(10),
    );
    assert_eq!(reno.window(), 6_000);
    let mut windows = Vec::new();
    for _ in 0..66 {
        while reno.room() > 0 {
            reno.on_sent(200);
        }
        reno.on_frame_sent();
        reno.on_acked(200, Instant::from_millis(11));
        windows.push(reno.window());
    }
    assert_eq!(windows[28], 6_000);
    assert_eq!(windows[29], 7_200);
    // 7,200 more bytes: 36 acknowledgements after the 30th.
    assert_eq!(windows[64], 7_200);
    assert_eq!(windows[65], 8_400);

    // The same 30 packets acknowledged by one ACK, with no send between them, grow it the same:
    // the bytes in flight fall to none through the ACK, and its frame's window was full.
    let mut reno = NewReno::default();
    reno.on_sent(MAX_DATAGRAM);
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(1),
        Instant::from_millis(10),
    );
    for _ in 0..30 {
        reno.on_sent(200);
    }
    reno.on_frame_sent();
    for _ in 0..30 {
        reno.on_acked(200, Instant::from_millis(11));
    }
    assert_eq!(reno.window(), 7_200);
    assert_eq!(reno.bytes_in_flight(), 0);
}

/// A loss of a packet sent before the recovery began starts no other, and the window does not
/// fall below two datagrams.
#[test]
fn one_recovery_halves_once_and_the_window_has_a_floor() {
    let mut reno = NewReno::default();
    for _ in 0..4 {
        reno.on_sent(MAX_DATAGRAM);
    }
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(1),
        Instant::from_millis(10),
    );
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(2),
        Instant::from_millis(11),
    );
    assert_eq!(reno.window(), 6_000);
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(12),
        Instant::from_millis(20),
    );
    reno.on_lost(
        MAX_DATAGRAM,
        Instant::from_millis(21),
        Instant::from_millis(30),
    );
    assert_eq!(reno.window(), MIN_WINDOW);
    reno.on_persistent_congestion();
    assert_eq!(reno.window(), MIN_WINDOW);
}

/// Whether a frame was app-limited is read as its send ends, and each of its acknowledgements
/// reads that: a frame that leaves a datagram of the window, 1,200 bytes, grows nothing, and
/// one that leaves a byte less grows by every byte acknowledged, however the bytes in flight
/// fall through the ACK. Each row is a frame's packets, all acknowledged at once from a window
/// of 12,000, and the window after: ten datagrams fill it and double it; nine leave 1,200; nine
/// and a byte leave 1,199 and grow it by 10,801; a controller that sent nothing yet is limited.
#[test]
fn a_frame_that_leaves_a_datagram_of_the_window_grows_nothing() {
    let cases: [(&[usize], usize); 4] = [
        (&[MAX_DATAGRAM; 10], 24_000),
        (&[MAX_DATAGRAM; 9], 12_000),
        (
            &[
                1_200, 1_200, 1_200, 1_200, 1_200, 1_200, 1_200, 1_200, 1_200, 1,
            ],
            22_801,
        ),
        (&[1_000; 10], 12_000),
    ];
    for (packets, window) in cases {
        let mut reno = NewReno::default();
        for &bytes in packets {
            reno.on_sent(bytes);
        }
        reno.on_frame_sent();
        for &bytes in packets {
            reno.on_acked(bytes, Instant::from_millis(0));
        }
        assert_eq!(reno.window(), window, "{packets:?}");
        assert_eq!(reno.bytes_in_flight(), 0);
    }
    // No frame's send ended yet: the first packet's acknowledgement grows nothing.
    let mut reno = NewReno::default();
    reno.on_sent(MAX_DATAGRAM);
    reno.on_acked(MAX_DATAGRAM, Instant::from_millis(0));
    assert_eq!(reno.window(), INITIAL_WINDOW);
}
