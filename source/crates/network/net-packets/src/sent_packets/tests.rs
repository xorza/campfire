use super::*;
use crate::new_reno::MIN_WINDOW;

impl SentPackets {
    /// The packets that wait for an ACK or behind one that does.
    pub(crate) fn len(&self) -> usize {
        self.packets.len()
    }
}

/// Packets 0 to `count` − 1, each of `bytes` and its own token, sent 10 ms apart from 0 by one
/// frame.
fn sent_of(count: u64, bytes: usize) -> (SentPackets, PathState) {
    let mut packets = SentPackets::default();
    let mut path = PathState::default();
    for number in 0..count {
        let sent = Sent {
            number: PacketNumber(number),
            at: Instant::from_millis(number * 10),
            bytes,
            token: Some(PayloadToken(number)),
        };
        packets.on_sent(sent, &mut path.reno);
    }
    path.reno.on_frame_sent();
    (packets, path)
}

/// Packets 0 to `count` − 1, each of 100 bytes.
fn sent(count: u64) -> (SentPackets, PathState) {
    sent_of(count, 100)
}

fn ack(largest: u64, bits: u64) -> Ack {
    Ack {
        largest: PacketNumber(largest),
        bits,
        delay: Some(Duration::ZERO),
    }
}

/// An ACK of 4 with the bits of 3 and 2 delivers 4, 3 and 2, and the packet threshold of 3 calls
/// 1 (3 below 4) and 0 (4 below) lost: 500 bytes were in flight, and 0 are after. The two losses
/// of the one ACK are one congestion event, which halves the window once, to 6,000.
#[test]
fn the_packet_threshold_calls_three_below_the_largest_lost() {
    let (mut packets, mut path) = sent(5);
    let mut fates = Vec::new();
    packets.on_ack(
        ack(4, 0b11),
        Instant::from_millis(45),
        &mut path,
        &mut fates,
    );
    assert_eq!(
        fates,
        [
            PayloadFate::Delivered(PayloadToken(2)),
            PayloadFate::Delivered(PayloadToken(3)),
            PayloadFate::Delivered(PayloadToken(4)),
            PayloadFate::Lost(PayloadToken(0)),
            PayloadFate::Lost(PayloadToken(1)),
        ]
    );
    assert_eq!(path.reno.bytes_in_flight(), 0);
    assert_eq!(path.reno.window(), 6_000);
    assert_eq!(packets.probe_deadline(&path.rtt), None);
}

/// One ACK of several packets grows the window by each or by none. Ten packets of 1,200 bytes
/// fill the window of 12,000, and the ACK of all ten grows it by each in slow start, to 24,000,
/// where the bytes in flight, which fall with each packet of the ACK, would stop the growth at
/// the second. Ten of 1,000 leave 2,000 of the window, a datagram and more: the frame was
/// app-limited, and its ACK grows nothing.
#[test]
fn one_ack_of_a_frames_packets_grows_the_window_by_each_or_by_none() {
    for (bytes, window) in [(1_200, 24_000), (1_000, 12_000)] {
        let (mut packets, mut path) = sent_of(10, bytes);
        let mut fates = Vec::new();
        packets.on_ack(
            ack(9, 0x1FF),
            Instant::from_millis(100),
            &mut path,
            &mut fates,
        );
        assert_eq!(fates.len(), 10, "{bytes}");
        assert_eq!(path.reno.window(), window, "{bytes}");
        assert_eq!(path.reno.bytes_in_flight(), 0, "{bytes}");
    }
}

/// The payload span counts from the oldest payload neither acknowledged nor lost: none with no
/// payload waiting, as before a send, with only a packet of the session's own waiting, and once
/// each payload is settled. With payloads 0 to 4 waiting, the next number, 5, is 5 past the
/// oldest; an ACK of 0 and 1 leaves 2 the oldest, 3 below 5; and an ACK of 4 with 3 calls 2 lost
/// by neither threshold yet, so it stays the oldest until its loss time.
#[test]
fn the_payload_span_counts_from_the_oldest_payload_that_waits() {
    let mut packets = SentPackets::default();
    let mut path = PathState::default();
    assert_eq!(packets.payload_span(PacketNumber(0)), 0);
    let ping = Sent {
        number: PacketNumber(0),
        at: Instant::from_millis(0),
        bytes: 20,
        token: None,
    };
    packets.on_sent(ping, &mut path.reno);
    assert_eq!(packets.payload_span(PacketNumber(1)), 0);

    let (mut packets, mut path) = sent(5);
    let mut fates = Vec::new();
    assert_eq!(packets.payload_span(PacketNumber(5)), 5);
    assert_eq!(packets.payload_span(PacketNumber(64)), 64);
    packets.on_ack(ack(1, 0b1), Instant::from_millis(41), &mut path, &mut fates);
    assert_eq!(packets.payload_span(PacketNumber(5)), 3);
    packets.on_ack(ack(4, 0b1), Instant::from_millis(42), &mut path, &mut fates);
    assert_eq!(packets.payload_span(PacketNumber(5)), 3);
    packets.detect_losses(packets.loss_time().unwrap(), &mut path, &mut fates);
    assert_eq!(fates.last(), Some(&PayloadFate::Lost(PayloadToken(2))));
    assert_eq!(packets.payload_span(PacketNumber(5)), 0);
}

/// The largest newly acknowledged gives the RTT sample: 4 was sent at 40 ms and acknowledged at
/// 100 ms with 10 ms of ACK delay, 60 − 10 = 50 ms. An ACK that names it again gives none.
#[test]
fn the_largest_newly_acknowledged_gives_the_rtt_sample() {
    let (mut packets, mut path) = sent(5);
    let mut fates = Vec::new();
    let delayed = Ack {
        delay: Some(Duration::from_millis(10)),
        ..ack(4, 0)
    };
    let report = packets.on_ack(delayed, Instant::from_millis(100), &mut path, &mut fates);
    assert_eq!(report.rtt_sample, Some(Duration::from_millis(50)));
    assert_eq!(path.rtt.smoothed(), Duration::from_millis(60));
    let report = packets.on_ack(
        ack(4, 0b1),
        Instant::from_millis(110),
        &mut path,
        &mut fates,
    );
    assert_eq!(report.rtt_sample, None);
    // A delay past what the header holds is not known: the largest is delivered, with no sample,
    // as one would be the delay's own length.
    let (mut packets, mut path) = sent(5);
    let mut fates = Vec::new();
    let saturated = Ack {
        delay: None,
        ..ack(4, 0)
    };
    let report = packets.on_ack(saturated, Instant::from_millis(100), &mut path, &mut fates);
    assert_eq!(report.rtt_sample, None);
    assert!(fates.contains(&PayloadFate::Delivered(PayloadToken(4))));
    // A packet sent before its path took over, at 50 ms, went the path before: it is delivered
    // and samples nothing, and the estimate stays the initial one (RFC 9000 §9.4).
    let (mut packets, path) = sent(5);
    let mut path = path.restarted(Instant::from_millis(50));
    let mut fates = Vec::new();
    let report = packets.on_ack(ack(4, 0), Instant::from_millis(100), &mut path, &mut fates);
    assert_eq!(report.rtt_sample, None);
    assert_eq!(fates[0], PayloadFate::Delivered(PayloadToken(4)));
    assert_eq!(path.rtt, RttEstimator::default());
    // Nor do the losses of 0 and 1, which the packet threshold finds, halve its window.
    assert_eq!(fates.len(), 3);
    assert_eq!(path.reno.window(), 12_000);
}

/// One below the largest is not lost by number, so it waits for the time threshold, 9/8 of the
/// RTT after its send at 0: with an RTT of 80 ms that its ACK's sample brings to 75 ms, at
/// 84.375 ms.
#[test]
fn a_packet_the_threshold_spares_is_lost_by_time() {
    let (mut packets, mut path) = sent(2);
    path.rtt.update(
        Duration::from_millis(80),
        Duration::ZERO,
        Instant::from_millis(0),
    );
    let mut fates = Vec::new();
    packets.on_ack(ack(1, 0), Instant::from_millis(50), &mut path, &mut fates);
    // The sample of 1, sent at 10 ms, is 40 ms: the smoothed RTT, (7 · 80 + 40) / 8 = 75 ms,
    // is the larger of the two, and 9/8 of it is 84.375 ms.
    assert_eq!(fates, [PayloadFate::Delivered(PayloadToken(1))]);
    let loss_time = packets.loss_time().unwrap();
    assert_eq!(
        loss_time,
        Instant::from_millis(0) + path.rtt.max_recent() * 9 / 8
    );
    assert_eq!(
        loss_time,
        Instant::from_millis(0) + Duration::from_micros(84_375)
    );
    // The loss time finds the loss a probe would ask after, so no probe timeout runs beside it
    // (RFC 9002 §6.2.1).
    assert_eq!(packets.probe_deadline(&path.rtt), None);
    let before = loss_time.saturating_sub(Duration::from_nanos(1));
    packets.detect_losses(before, &mut path, &mut fates);
    assert_eq!(fates.len(), 1);
    packets.detect_losses(loss_time, &mut path, &mut fates);
    assert_eq!(fates[1], PayloadFate::Lost(PayloadToken(0)));
}

/// The probe timeout runs from the last packet that needs an ACK, and doubles with each probe:
/// with no sample, 1,024 ms after the send at 20 ms, then 2,048 ms after it.
#[test]
fn the_probe_timeout_doubles_with_each_probe() {
    let (mut packets, _) = sent(3);
    let rtt = RttEstimator::default();
    assert_eq!(
        packets.probe_deadline(&rtt),
        Some(Instant::from_millis(20) + Duration::from_millis(1_024))
    );
    packets.on_probe();
    assert_eq!(
        packets.probe_deadline(&rtt),
        Some(Instant::from_millis(20) + Duration::from_millis(2_048))
    );
}

/// Losses with no acknowledgement among them that span more than three probe timeouts collapse
/// the window. Packets 0 to 20 go 10 ms apart; after a sample of 10 ms at 0 ms, an ACK of 20 alone
/// at 205 ms gives a sample of 5 ms: smoothed (7 · 10 + 5) / 8 = 9.375 ms, variance (3 · 5 + 5) /
/// 4 = 5 ms. It calls 0 to 17 lost by number, and 18 and 19 by time, 9/8 · 9.375 ms after their
/// sends. Those sent after the first sample, 1 to 19, span 180 ms, past (9.375 + 4 · 5 + 25) · 3
/// = 163.125 ms.
#[test]
fn losses_over_three_probe_timeouts_are_a_persistent_congestion() {
    let sample = |at_ms: u64| {
        let (packets, mut path) = sent(21);
        path.rtt.update(
            Duration::from_millis(10),
            Duration::ZERO,
            Instant::from_millis(at_ms),
        );
        (packets, path)
    };
    let (mut packets, mut path) = sample(0);
    let mut fates = Vec::new();
    packets.on_ack(ack(20, 0), Instant::from_millis(205), &mut path, &mut fates);
    let lost = fates
        .iter()
        .filter(|fate| matches!(fate, PayloadFate::Lost(_)))
        .count();
    assert_eq!(lost, 20);
    assert_eq!(path.reno.window(), MIN_WINDOW);

    // An acknowledgement among the losses breaks the span: the window only halves.
    let (mut packets, mut path) = sample(0);
    let mut fates = Vec::new();
    packets.on_ack(
        ack(20, 1 << 9),
        Instant::from_millis(205),
        &mut path,
        &mut fates,
    );
    assert_eq!(path.reno.window(), 6_000);

    // With the first sample at 100 ms, the losses sent after it, 11 to 19, span 80 ms: the
    // window only halves (RFC 9002 §7.6.2).
    let (mut packets, mut path) = sample(100);
    let mut fates = Vec::new();
    packets.on_ack(ack(20, 0), Instant::from_millis(205), &mut path, &mut fates);
    assert_eq!(path.reno.window(), 6_000);
}

/// A packet that carried no payload reports no fate, one that carried token 0 reports it, and
/// each record takes 32 bytes.
#[test]
fn a_packet_reports_the_payload_it_carried_alone() {
    let mut packets = SentPackets::default();
    let mut path = PathState::default();
    for (number, token) in [(0, None), (1, Some(PayloadToken(0)))] {
        let sent = Sent {
            number: PacketNumber(number),
            at: Instant::from_millis(number * 10),
            bytes: 100,
            token,
        };
        packets.on_sent(sent, &mut path.reno);
    }
    let mut fates = Vec::new();
    packets.on_ack(ack(1, 0b1), Instant::from_millis(20), &mut path, &mut fates);
    assert_eq!(fates, [PayloadFate::Delivered(PayloadToken(0))]);
    assert_eq!(path.reno.bytes_in_flight(), 0);
    assert_eq!(size_of::<SentPacket>(), 32);
}
