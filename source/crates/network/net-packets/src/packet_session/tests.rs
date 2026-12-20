use campfire_net_payload::PayloadToken;

use super::*;
use crate::bandwidth_limit::BandwidthLimit;
use crate::new_reno::MAX_DATAGRAM;
use crate::open_error::OpenError;
use crate::packet_session_vitals::RttSection;
use crate::received_window::MAX_ACK_DELAY;
use crate::rtt_estimator::INITIAL_RTT;
use crate::seal::Seal;

impl PacketSession {
    /// What the packet session knows of its path.
    pub(crate) const fn path(&self) -> PathState {
        self.path
    }
}

/// A seal for tests: each byte XORed with the packet number's low byte, and a tag of the
/// wrapping sum of the header, the plain bytes and the number, repeated.
#[derive(Debug)]
struct TestSeal;

impl TestSeal {
    fn tag(number: PacketNumber, header: &[u8], plain: &[u8]) -> [u8; TAG_LEN] {
        let sum = header
            .iter()
            .chain(plain)
            .fold(number.0 as u8, |sum, byte| sum.wrapping_add(*byte));
        [sum; TAG_LEN]
    }
}

impl Seal for TestSeal {
    fn seal(&self, number: PacketNumber, header: &[u8], payload: &mut [u8]) -> [u8; TAG_LEN] {
        let tag = Self::tag(number, header, payload);
        for byte in payload.iter_mut() {
            *byte ^= number.0 as u8;
        }
        tag
    }

    fn open(
        &self,
        number: PacketNumber,
        header: &[u8],
        sealed: &mut [u8],
    ) -> Result<usize, OpenError> {
        let len = sealed.len().checked_sub(TAG_LEN).ok_or(OpenError)?;
        let (payload, tag) = sealed.split_at_mut(len);
        for byte in payload.iter_mut() {
            *byte ^= number.0 as u8;
        }
        if tag[..] != Self::tag(number, header, payload) {
            return Err(OpenError);
        }
        Ok(len)
    }
}

/// Two packet sessions and the frame's queues of each, joined by a wire that delivers at once.
#[derive(Debug)]
struct Pair {
    ends: [End; 2],
}

#[derive(Debug)]
struct End {
    packet_session: PacketSession,
    queues: PacketSessionQueues,
}

impl Pair {
    fn new(protection: impl Fn() -> Protection, setup: PacketSessionSetup) -> Self {
        let end = || End {
            packet_session: PacketSession::new(protection(), None, setup, Instant::from_millis(0)),
            queues: PacketSessionQueues::default(),
        };
        Self {
            ends: [end(), end()],
        }
    }

    fn plain() -> Self {
        Self::new(|| Protection::Plain, PacketSessionSetup::default())
    }

    /// End `from` sends `data` as payload `token` at `now`, and its datagrams reach the other end
    /// at `arrival`, or never.
    fn send(
        &mut self,
        from: usize,
        token: u64,
        data: &[u8],
        now: Instant,
        arrival: Option<Instant>,
    ) {
        let end = &mut self.ends[from];
        end.queues.send(
            PayloadToken(token),
            PayloadKind::new(1),
            OutgoingPayload::buffer(data),
        );
        let mut out = Vec::new();
        end.packet_session.take_over(&mut end.queues, now, &mut out);
        if let Some(arrival) = arrival {
            self.deliver(1 - from, out, arrival);
        }
    }

    fn deliver(&mut self, to: usize, transmits: Vec<Transmit>, now: Instant) {
        let mut answers = Vec::new();
        for transmit in transmits {
            self.ends[to].packet_session.receive(
                now,
                transmit.datagram,
                transmit.path,
                &mut answers,
            );
        }
        if !answers.is_empty() {
            self.deliver(1 - to, answers, now);
        }
    }

    /// End `end`'s frame takes what its packet session opened, and accepts each payload when
    /// `accept` holds, by the packet session's next take: the data of each, in order. An ACK
    /// the take sends at once reaches the other end at `now`.
    fn take(&mut self, end: usize, accept: bool, now: Instant) -> Vec<Vec<u8>> {
        let peer = 1 - end;
        let end = &mut self.ends[end];
        end.packet_session.hand_over(&mut end.queues, 1_200, now);
        let opened: Vec<_> = end.queues.opened().collect();
        let mut data = Vec::new();
        for payload in opened {
            if accept {
                end.queues.accept(payload.number);
            }
            data.push(payload.payload.freeze().to_vec());
        }
        let mut out = Vec::new();
        end.packet_session.take_over(&mut end.queues, now, &mut out);
        let sent: Vec<_> = out
            .iter()
            .map(|transmit| Header::read(&transmit.datagram).unwrap().packet_type)
            .collect();
        assert!(
            sent.iter()
                .all(|&packet_type| packet_type == PacketType::AckOnly),
            "the frame queued no payload"
        );
        self.deliver(peer, out, now);
        data
    }

    /// Runs end `end`'s timers at `now`, and delivers what they send unless `drop` holds: the
    /// datagrams' packet types.
    fn poll(&mut self, end: usize, now: Instant, drop: bool) -> Vec<PacketType> {
        let mut out = Vec::new();
        self.ends[end].packet_session.poll(now, &mut out);
        let types = out
            .iter()
            .map(|transmit| Header::read(&transmit.datagram).unwrap().packet_type)
            .collect();
        if !drop {
            self.deliver(1 - end, out, now);
        }
        types
    }

    fn fates(&mut self, end: usize) -> Vec<PayloadFate> {
        let end = &mut self.ends[end];
        end.packet_session
            .hand_over(&mut end.queues, 1_200, Instant::from_millis(0));
        end.queues.fates().collect()
    }

    /// End `end`'s vitals since the test's last take of them.
    fn vitals(&mut self, end: usize) -> PacketSessionSection {
        self.ends[end]
            .packet_session
            .take_vitals(SampleWindow::Second)
    }

    /// The samples of `end`'s last hand-over.
    fn rtt_samples(&self, end: usize) -> &[Duration] {
        self.ends[end].queues.rtt_samples()
    }
}

/// A payload crosses in 5 ms and its frame accepts it: the peer's reply, 5 ms after it arrived and
/// 5 ms on the wire, acknowledges it 15 ms after its send, and the sender learns its delivery and
/// an RTT sample of 15 ms less the 5 ms the acknowledgement waited: 10 ms, the two legs.
#[test]
fn an_accepted_payload_is_delivered_and_gives_a_sample() {
    for sealed in [false, true] {
        let mut pair = if sealed {
            Pair::new(
                || Protection::Sealed(Box::new(TestSeal)),
                PacketSessionSetup::default(),
            )
        } else {
            Pair::plain()
        };
        pair.send(
            0,
            7,
            b"hello",
            Instant::from_millis(10),
            Some(Instant::from_millis(15)),
        );
        assert_eq!(
            pair.take(1, true, Instant::from_millis(17)),
            [b"hello".to_vec()]
        );
        pair.send(
            1,
            8,
            b"reply",
            Instant::from_millis(20),
            Some(Instant::from_millis(25)),
        );
        assert_eq!(
            pair.take(0, true, Instant::from_millis(30)),
            [b"reply".to_vec()]
        );
        assert_eq!(
            pair.rtt_samples(0),
            [Duration::from_millis(10)],
            "sealed: {sealed}"
        );
        assert_eq!(pair.fates(0), [PayloadFate::Delivered(PayloadToken(7))]);
        assert!(
            pair.rtt_samples(0).is_empty(),
            "a hand-over replaces the samples"
        );
    }
}

/// A payload the frame refuses is never acknowledged: three later payloads that it accepts call
/// it lost by the packet threshold.
#[test]
fn a_refused_payload_is_never_acknowledged_and_is_lost() {
    let mut pair = Pair::plain();
    pair.send(
        0,
        0,
        b"refused",
        Instant::from_millis(0),
        Some(Instant::from_millis(0)),
    );
    pair.take(1, false, Instant::from_millis(1));
    for token in 1..=3 {
        pair.send(
            0,
            token,
            b"accepted",
            Instant::from_millis(token),
            Some(Instant::from_millis(token)),
        );
        pair.take(1, true, Instant::from_millis(token));
    }
    pair.send(
        1,
        100,
        b"acks",
        Instant::from_millis(5),
        Some(Instant::from_millis(5)),
    );
    pair.take(0, true, Instant::from_millis(5));
    assert_eq!(
        pair.fates(0),
        [
            PayloadFate::Delivered(PayloadToken(1)),
            PayloadFate::Delivered(PayloadToken(2)),
            PayloadFate::Delivered(PayloadToken(3)),
            PayloadFate::Lost(PayloadToken(0)),
        ]
    );
    // End 0 sent its four payloads; the ACK of 1 to 3 calls 0 lost by the packet threshold, 3
    // numbers below the largest, and the smoothed RTT is the sample of 3, sent at 3 ms and
    // acknowledged at 5 ms with no delay. The loss halved the window, 12,000 to 6,000 bytes,
    // and the four payloads left flight, each acknowledged or lost.
    let sender = pair.vitals(0);
    assert_eq!(
        sender,
        PacketSessionSection {
            rtt: Some(RttSection {
                latest_ns: 2_000_000,
                smoothed_ns: 2_000_000,
                min_ns: 2_000_000,
            }),
            window_bytes: 6_000,
            in_flight_bytes: 0,
            sent: 4,
            acked: 3,
            lost: 1,
            ..PacketSessionSection::default()
        }
    );
    // The window's take leaves the counts at zero and the levels as they stand.
    assert_eq!(
        pair.vitals(0),
        PacketSessionSection {
            sent: 0,
            acked: 0,
            lost: 0,
            ..sender
        }
    );
}

/// A datagram that arrives twice is read once, before and after its frame decided on it.
#[test]
fn a_replayed_datagram_is_dropped() {
    let mut pair = Pair::plain();
    let end = &mut pair.ends[0];
    end.queues.send(
        PayloadToken(0),
        PayloadKind::new(1),
        OutgoingPayload::buffer(b"once"),
    );
    let mut out = Vec::new();
    end.packet_session
        .take_over(&mut end.queues, Instant::from_millis(0), &mut out);
    let datagram = out.pop().unwrap().datagram;
    let receiver = &mut pair.ends[1].packet_session;
    let mut answers = Vec::new();
    for _ in 0..2 {
        receiver.receive(
            Instant::from_millis(1),
            datagram.clone(),
            Path::Peer,
            &mut answers,
        );
    }
    assert_eq!(
        pair.take(1, true, Instant::from_millis(2)),
        [b"once".to_vec()]
    );
    let receiver = &mut pair.ends[1].packet_session;
    assert_eq!(
        receiver.receive(Instant::from_millis(3), datagram, Path::Peer, &mut answers),
        Received::Dropped
    );
    assert!(answers.is_empty());
    // The second arrival before the frame decided, and the one after.
    assert_eq!(pair.vitals(1).duplicates, 2);
}

/// A sender keeps its payloads inside the window of 64 its receiver's frame holds: of 100
/// payloads its frame has, the first frame sends 64, numbers 0 to 63, and has no budget for the
/// 65th while none is acknowledged; the receiver's one frame finds all 64 and acknowledges them
/// at once, and the next frame sends the other 36. Every payload is delivered, in order, and no
/// loss halves the window, which stays 12,000 as neither frame filled it.
#[test]
fn a_sender_keeps_its_payloads_inside_the_receivers_window() {
    let mut pair = Pair::plain();
    let mut tokens = 0..100_u64;
    let mut received = Vec::new();
    for (now, sends) in [
        (Instant::from_millis(0), 64),
        (Instant::from_millis(10), 36),
    ] {
        let end = &mut pair.ends[0];
        end.packet_session.hand_over(&mut end.queues, 1_200, now);
        let mut sent = 0;
        while end.queues.budget() >= size_of::<u64>()
            && let Some(token) = tokens.next()
        {
            let payload = OutgoingPayload::buffer(&token.to_be_bytes());
            end.queues
                .send(PayloadToken(token), PayloadKind::new(1), payload);
            sent += 1;
        }
        assert_eq!(sent, sends);
        let mut out = Vec::new();
        end.packet_session.take_over(&mut end.queues, now, &mut out);
        assert_eq!(out.len(), sends);
        pair.deliver(1, out, now);
        received.extend(pair.take(1, true, now));
    }
    let expected: Vec<Vec<u8>> = (0..100_u64)
        .map(|token| token.to_be_bytes().to_vec())
        .collect();
    assert_eq!(received, expected);
    let delivered: Vec<PayloadFate> = (0..100)
        .map(|token| PayloadFate::Delivered(PayloadToken(token)))
        .collect();
    assert_eq!(pair.fates(0), delivered);
    assert_eq!(pair.ends[0].packet_session.path().reno.window(), 12_000);
}

/// A payload its frame queued after a packet of the session's own took the window's last number
/// is lost before its send, for its frame to send again: with payload 0 waiting and 63 `Ping`s
/// after it, numbers 1 to 63, the next number is 64 past it. With 62 `Ping`s the payload takes
/// number 63, the window's last.
#[test]
fn a_payload_past_the_window_is_lost_before_its_send() {
    for (pings, fates) in [(62, vec![]), (63, vec![PayloadFate::Lost(PayloadToken(1))])] {
        let mut pair = Pair::plain();
        pair.send(0, 0, b"waits", Instant::from_millis(0), None);
        let end = &mut pair.ends[0];
        let mut out = Vec::new();
        for _ in 0..pings {
            end.packet_session.ping(Instant::from_millis(0), &mut out);
        }
        out.clear();
        end.queues.send(
            PayloadToken(1),
            PayloadKind::new(1),
            OutgoingPayload::buffer(b"late"),
        );
        end.packet_session
            .take_over(&mut end.queues, Instant::from_millis(0), &mut out);
        assert_eq!(out.len(), usize::from(fates.is_empty()), "{pings}");
        assert_eq!(pair.fates(0), fates, "{pings}");
        assert_eq!(pair.ends[0].queues.budget(), 0, "{pings}");
        let vitals = pair.vitals(0);
        assert_eq!(vitals.held_back, u64::from(!fates.is_empty()), "{pings}");
        assert_eq!(vitals.pings, pings, "{pings}");
    }
}

/// A payload that waits for its frame while packets of its sender's own pass it stays in the
/// wait through 63 of them, which leave it the lowest of the 64 pending numbers, and leaves it
/// at the 64th, unacknowledged: its sender learns its loss from the ACK of what passed it.
#[test]
fn a_payload_leaves_the_wait_once_64_numbers_pass_it() {
    let cases = [
        (63, 1, PayloadFate::Delivered(PayloadToken(0))),
        (64, 0, PayloadFate::Lost(PayloadToken(0))),
    ];
    for (pings, found, fate) in cases {
        let mut pair = Pair::plain();
        pair.send(
            0,
            0,
            b"waits",
            Instant::from_millis(0),
            Some(Instant::from_millis(1)),
        );
        for _ in 0..pings {
            let mut out = Vec::new();
            pair.ends[0]
                .packet_session
                .ping(Instant::from_millis(1), &mut out);
            pair.deliver(1, out, Instant::from_millis(1));
        }
        assert_eq!(
            pair.take(1, true, Instant::from_millis(2)).len(),
            found,
            "{pings}"
        );
        assert_eq!(pair.fates(0), [fate], "{pings}");
    }
}

/// A payload the frame holds while `Ping`s pass it is accepted while an ACK can name it, 64
/// numbers below the largest accepted, and its accept is skipped at 65, so it is never
/// acknowledged and its sender learns its loss; a copy of it is dropped either way, as accepted
/// or as too old to tell.
#[test]
fn an_accept_behind_the_window_is_skipped() {
    let cases = [
        (64, PayloadFate::Delivered(PayloadToken(0))),
        (65, PayloadFate::Lost(PayloadToken(0))),
    ];
    for (pings, fate) in cases {
        let mut pair = Pair::plain();
        let end = &mut pair.ends[0];
        end.queues.send(
            PayloadToken(0),
            PayloadKind::new(1),
            OutgoingPayload::buffer(b"held"),
        );
        let mut out = Vec::new();
        end.packet_session
            .take_over(&mut end.queues, Instant::from_millis(0), &mut out);
        let held = out[0].datagram.clone();
        pair.deliver(1, out, Instant::from_millis(1));
        let end = &mut pair.ends[1];
        end.packet_session
            .hand_over(&mut end.queues, 1_200, Instant::from_millis(1));
        for _ in 0..pings {
            let mut out = Vec::new();
            pair.ends[0]
                .packet_session
                .ping(Instant::from_millis(1), &mut out);
            pair.deliver(1, out, Instant::from_millis(1));
        }
        let end = &mut pair.ends[1];
        let number = end.queues.opened().next().unwrap().number;
        end.queues.accept(number);
        let mut out = Vec::new();
        end.packet_session
            .take_over(&mut end.queues, Instant::from_millis(2), &mut out);
        pair.deliver(0, out, Instant::from_millis(3));
        assert_eq!(pair.fates(0), [fate], "{pings}");
        let mut answers = Vec::new();
        assert_eq!(
            pair.ends[1].packet_session.receive(
                Instant::from_millis(3),
                held,
                Path::Peer,
                &mut answers
            ),
            Received::Dropped,
            "{pings}"
        );
    }
}

/// A peer that answers and acknowledges nothing is one that breaks the protocol: each `Ping`
/// takes a number, and the one past the last number the peer reads whole against none
/// acknowledged, 32,765, ends the packet session instead of going out, with the 32,766 packets
/// before it the most that wait for an ACK. A closing packet session there ends as closed.
#[test]
fn a_control_packet_past_the_reach_ends_the_packet_session() {
    let setup = PacketSessionSetup::default();
    let mut packet_session =
        PacketSession::new(Protection::Plain, None, setup, Instant::from_millis(0));
    let mut out = Vec::new();
    for _ in 0..32_766 {
        packet_session.ping(Instant::from_millis(0), &mut out);
        out.clear();
    }
    assert_eq!(packet_session.ended(), None);
    assert_eq!(packet_session.sent.len(), 32_766);
    packet_session.ping(Instant::from_millis(0), &mut out);
    assert!(out.is_empty());
    assert_eq!(
        packet_session.ended(),
        Some(UnlinkReason::ProtocolViolation)
    );
    assert_eq!(packet_session.sent.len(), 32_766);

    let mut packet_session =
        PacketSession::new(Protection::Plain, None, setup, Instant::from_millis(0));
    packet_session.next_number = PacketNumber(32_766);
    let code = AppCode::new(AppCode::FIRST);
    packet_session.close(Instant::from_millis(0), code, &mut out);
    assert!(out.is_empty());
    assert_eq!(packet_session.ended(), Some(UnlinkReason::Closed(code)));
}

/// An ACK names only numbers its reader sent: one of the next number, 1 past the largest sent,
/// ends the packet session as a protocol violation (RFC 9000 §13.1), and so does any ACK to an
/// end that sent nothing, while an ACK of the largest sent is read.
#[test]
fn an_ack_of_a_number_never_sent_ends_the_packet_session() {
    // The peer's payload acknowledges `largest`, whose low 16 bits its header holds.
    let acking = |largest: u16| {
        let header = Header {
            packet_type: PacketType::Payload,
            kind: PayloadKind::new(1),
            number: 0,
            acks: Some(AckFields::new(largest, 0, Duration::ZERO)),
        };
        let mut datagram = BytesMut::zeroed(header.len());
        header.write(&mut datagram);
        datagram
    };
    for (pings, largest, ended) in [
        (2, 1, None),
        (2, 2, Some(UnlinkReason::ProtocolViolation)),
        (0, 0, Some(UnlinkReason::ProtocolViolation)),
    ] {
        let setup = PacketSessionSetup::default();
        let mut packet_session =
            PacketSession::new(Protection::Plain, None, setup, Instant::from_millis(0));
        let mut out = Vec::new();
        for _ in 0..pings {
            packet_session.ping(Instant::from_millis(0), &mut out);
        }
        let received = packet_session.receive(
            Instant::from_millis(1),
            acking(largest),
            Path::Peer,
            &mut out,
        );
        assert_eq!(packet_session.ended(), ended, "{pings} {largest}");
        assert_eq!(
            received == Received::Dropped,
            ended.is_some(),
            "{pings} {largest}"
        );
    }
}

/// The control packets split from the packet session's arena: with each one dropped once it is
/// sent, as an IO does, the arena holds `CONTROL_ARENA_BYTES / (HEADROOM + TAILROOM)` pings, and
/// the next reuses the first one's bytes instead of an allocation.
#[test]
fn control_packets_reuse_their_arena() {
    let mut pair = Pair::plain();
    let fit = CONTROL_ARENA_BYTES / (OutgoingPayload::HEADROOM + OutgoingPayload::TAILROOM);
    let starts: Vec<*const u8> = (0..=fit)
        .map(|_| {
            let mut out = Vec::new();
            pair.ends[0]
                .packet_session
                .ping(Instant::from_millis(0), &mut out);
            out.pop().unwrap().datagram.as_ptr()
        })
        .collect();
    assert_eq!(starts[fit], starts[0]);
    assert!(starts[1..fit].iter().all(|&start| start != starts[0]));
}

/// An end with nothing to send acknowledges an accepted payload 25 ms after it arrived, in an
/// ACK-only packet, and not before.
#[test]
fn an_ack_only_packet_waits_for_the_ack_delay() {
    let mut pair = Pair::plain();
    pair.send(
        0,
        0,
        b"data",
        Instant::from_millis(0),
        Some(Instant::from_millis(0)),
    );
    pair.take(1, true, Instant::from_millis(0));
    let due = Instant::from_millis(0) + MAX_ACK_DELAY;
    assert_eq!(pair.ends[1].packet_session.next_deadline(), Some(due));
    assert!(pair.poll(1, Instant::from_millis(24), false).is_empty());
    assert_eq!(pair.poll(1, due, false), [PacketType::AckOnly]);
    assert_eq!(pair.fates(0), [PayloadFate::Delivered(PayloadToken(0))]);
}

/// A frame that stalls past its peer's probe timeout leaves no loss: payloads 0 and 1 arrive at
/// once and wait for end 1's frame, end 0's probe at 1,024 ms reaches end 1, whose ACK-only would
/// name the probe, number 2, above the two held, so none goes, at 1,049 ms or later. The frame
/// accepts both at 1,100 ms, and the ACK-only then due names 0 to 2: both delivered, none lost.
#[test]
fn a_probe_past_payloads_a_stalled_frame_holds_finds_no_loss() {
    let setup = PacketSessionSetup::new(Duration::from_secs(4), Duration::from_secs(5));
    let mut pair = Pair::new(|| Protection::Plain, setup);
    for token in 0..2 {
        let at = Instant::from_millis(0);
        pair.send(0, token, b"held", at, Some(at));
    }
    let probe = Instant::from_millis(1_024);
    assert_eq!(pair.poll(0, probe, false), [PacketType::Ping]);
    // End 1's next timer is its keep-alive, 4 s after its start: no ACK is due.
    assert_eq!(
        pair.ends[1].packet_session.next_deadline(),
        Some(Instant::from_millis(4_000))
    );
    assert_eq!(pair.poll(1, probe + MAX_ACK_DELAY, false), []);
    assert_eq!(pair.vitals(0).lost, 0);
    let frame = Instant::from_millis(1_100);
    assert_eq!(
        pair.take(1, true, frame),
        [b"held".to_vec(), b"held".to_vec()]
    );
    assert_eq!(pair.poll(1, frame, false), [PacketType::AckOnly]);
    assert_eq!(
        pair.fates(0),
        [
            PayloadFate::Delivered(PayloadToken(0)),
            PayloadFate::Delivered(PayloadToken(1)),
        ]
    );
    let sender = pair.vitals(0);
    assert_eq!((sender.acked, sender.lost), (3, 0));
}

/// A silent packet session sends a keep-alive after 1 s, and one that hears nothing for 5 s ends
/// with `TimedOut`.
#[test]
fn a_silent_session_keeps_alive_and_a_deaf_one_times_out() {
    let mut pair = Pair::plain();
    assert_eq!(pair.poll(0, Instant::from_millis(999), true), []);
    assert_eq!(
        pair.poll(0, Instant::from_millis(1_000), true),
        [PacketType::Ping]
    );
    assert_eq!(pair.ends[0].packet_session.ended(), None);
    pair.poll(0, Instant::from_millis(5_000), true);
    assert_eq!(
        pair.ends[0].packet_session.ended(),
        Some(UnlinkReason::TimedOut)
    );
}

/// A payload whose acknowledgement does not come is probed at the probe timeout: with no sample,
/// 333 + 4 · 166.5 + 25 = 1,024 ms after its send. The probe needs an ACK too, so the next one
/// counts from it, doubled: 2,048 ms later. A keep-alive of 4 s stays out of the way.
#[test]
fn an_unacknowledged_payload_is_probed_at_the_probe_timeout() {
    let setup = PacketSessionSetup::new(Duration::from_secs(4), Duration::from_secs(5));
    let mut pair = Pair::new(|| Protection::Plain, setup);
    pair.send(0, 0, b"data", Instant::from_millis(0), None);
    let probe = Instant::from_millis(0) + INITIAL_RTT + INITIAL_RTT * 2 + MAX_ACK_DELAY;
    assert_eq!(probe, Instant::from_millis(1_024));
    assert_eq!(pair.ends[0].packet_session.next_deadline(), Some(probe));
    assert_eq!(pair.poll(0, probe, true), [PacketType::Ping]);
    assert_eq!(
        pair.ends[0].packet_session.next_deadline(),
        Some(probe + Duration::from_millis(2_048))
    );
}

/// A close reaches the peer with its code; the closer answers late packets with its close again,
/// at the 1st, 2nd, 4th and 8th of 8 of them, and ends 3 probe timeouts after it closed. The
/// peer that took the close has ended for its host at once, and drains 3 probe timeouts of its
/// own, 3,072 ms from the close's read at 1 ms: silent to each packet, a repeat of the close
/// among them, and over at their end, with the reason it ended by, which a reset does not
/// change.
#[test]
fn a_close_carries_its_code_and_answers_for_three_probe_timeouts() {
    let mut pair = Pair::plain();
    let code = AppCode::new(42);
    let mut out = Vec::new();
    pair.ends[0]
        .packet_session
        .close(Instant::from_millis(0), code, &mut out);
    let close = out.pop().unwrap().datagram;
    let received = |pair: &mut Pair, at: u64, out: &mut Vec<Transmit>| {
        let peer = &mut pair.ends[1].packet_session;
        peer.receive(Instant::from_millis(at), close.clone(), Path::Peer, out)
    };
    assert_eq!(
        received(&mut pair, 1, &mut out),
        Received::Read { largest: true }
    );
    let ended = Some(UnlinkReason::ClosedByPeer(code));
    let drained = Instant::from_millis(1) + Duration::from_millis(1_024) * 3;
    let peer = |pair: &Pair| {
        let peer = &pair.ends[1].packet_session;
        (peer.ended(), peer.is_over(), peer.next_deadline())
    };
    assert_eq!(peer(&pair), (ended, false, Some(drained)));
    assert_eq!(received(&mut pair, 2, &mut out), Received::Dropped);
    assert_eq!(out.len(), 0);
    pair.ends[1].packet_session.reset();
    pair.poll(1, drained.saturating_sub(Duration::from_nanos(1)), true);
    assert_eq!(peer(&pair), (ended, false, Some(drained)));
    assert_eq!(pair.poll(1, drained, true), []);
    assert_eq!(peer(&pair), (ended, true, None));
    // A packet session's first packet opens one, and no other does: a close, or a payload.
    let mut opening = Pair::plain();
    opening.ends[0]
        .packet_session
        .ping(Instant::from_millis(0), &mut out);
    assert!(PacketSession::opens(&out.pop().unwrap().datagram));
    assert!(!PacketSession::opens(&close));
    // A packet the peer sent before it read the close.
    let mut late = Pair::plain();
    late.ends[1].queues.send(
        PayloadToken(0),
        PayloadKind::new(1),
        OutgoingPayload::buffer(b"late"),
    );
    late.ends[1].packet_session.take_over(
        &mut late.ends[1].queues,
        Instant::from_millis(1),
        &mut out,
    );
    let late = out.pop().unwrap().datagram;
    assert!(!PacketSession::opens(&late));
    let answered: Vec<usize> = (1..=8)
        .filter(|_| {
            pair.ends[0].packet_session.receive(
                Instant::from_millis(2),
                late.clone(),
                Path::Peer,
                &mut out,
            );
            out.pop().is_some_and(|answer| {
                Header::read(&answer.datagram).unwrap().packet_type == PacketType::Close
            })
        })
        .collect();
    assert_eq!(answered, [1, 2, 4, 8]);
    let until = Instant::from_millis(0) + Duration::from_millis(1_024) * 3;
    pair.poll(0, until.saturating_sub(Duration::from_nanos(1)), true);
    assert_eq!(pair.ends[0].packet_session.ended(), None);
    pair.poll(0, until, true);
    assert_eq!(
        pair.ends[0].packet_session.ended(),
        Some(UnlinkReason::Closed(code))
    );
}

/// Two ends that close at once each end at the other's close, with their own code, and answer it
/// with nothing. Under a seal, a close whose bytes changed, as a forger on the path sends one,
/// ends nothing: the end stays closing and answers it with its own close.
#[test]
fn two_ends_that_close_at_once_end_at_each_others_close() {
    let sealed = || {
        Pair::new(
            || Protection::Sealed(Box::new(TestSeal)),
            PacketSessionSetup::default(),
        )
    };
    for (seal, mut pair) in [("plain", Pair::plain()), ("sealed", sealed())] {
        let codes = [AppCode::new(20), AppCode::new(21)];
        let closes = [0, 1].map(|end| {
            let mut out = Vec::new();
            pair.ends[end]
                .packet_session
                .close(Instant::from_millis(0), codes[end], &mut out);
            out.pop().unwrap().datagram
        });
        if seal == "sealed" {
            let mut forged = closes[0].clone();
            let last = forged.len() - 1;
            forged[last] ^= 1;
            let mut answers = Vec::new();
            pair.ends[1].packet_session.receive(
                Instant::from_millis(1),
                forged,
                Path::Peer,
                &mut answers,
            );
            assert_eq!(pair.ends[1].packet_session.ended(), None, "{seal}");
            assert_eq!(answers.len(), 1, "{seal}");
        }
        for (end, close) in closes.into_iter().enumerate() {
            let mut answers = Vec::new();
            pair.ends[1 - end].packet_session.receive(
                Instant::from_millis(1),
                close,
                Path::Peer,
                &mut answers,
            );
            assert!(answers.is_empty(), "{seal}");
        }
        for (end, code) in codes.into_iter().enumerate() {
            assert_eq!(
                pair.ends[end].packet_session.ended(),
                Some(UnlinkReason::Closed(code)),
                "{seal}"
            );
        }
    }
}

/// A sealed packet whose bytes changed does not authenticate, and goes back to the IO whole.
#[test]
fn a_tampered_sealed_packet_is_unauthentic() {
    let mut pair = Pair::new(
        || Protection::Sealed(Box::new(TestSeal)),
        PacketSessionSetup::default(),
    );
    let end = &mut pair.ends[0];
    end.queues.send(
        PayloadToken(0),
        PayloadKind::new(1),
        OutgoingPayload::buffer(b"sealed"),
    );
    let mut out = Vec::new();
    end.packet_session
        .take_over(&mut end.queues, Instant::from_millis(0), &mut out);
    let mut datagram = out.pop().unwrap().datagram;
    // 3 bytes of header, 6 of data, 16 of tag.
    assert_eq!(datagram.len(), 3 + 6 + TAG_LEN);
    datagram[4] ^= 1;
    let received = pair.ends[1].packet_session.receive(
        Instant::from_millis(1),
        datagram,
        Path::Peer,
        &mut out,
    );
    assert_eq!(received, Received::Unauthentic);
    assert_eq!(pair.vitals(1).unauthentic, 1);
}

/// A packet session with a prefix starts each datagram with it, and counts it in its overhead: 8 +
/// 14 with no seal, 8 + 14 + 16 with one.
#[test]
fn a_prefix_starts_each_datagram_and_counts_in_the_overhead() {
    const PREFIX: ConnectionId = ConnectionId::from_random([0x12, 0x34, 0x56, 0x78, 0, 0, 0, 1]);
    let mut packet_session = PacketSession::new(
        Protection::Plain,
        Some(PREFIX),
        PacketSessionSetup::default(),
        Instant::from_millis(0),
    );
    assert_eq!(packet_session.overhead(), 22);
    let sealed = PacketSession::new(
        Protection::Sealed(Box::new(TestSeal)),
        Some(PREFIX),
        PacketSessionSetup::default(),
        Instant::from_millis(0),
    );
    assert_eq!(sealed.overhead(), 38);
    let mut queues = PacketSessionQueues::default();
    queues.send(
        PayloadToken(0),
        PayloadKind::new(3),
        OutgoingPayload::buffer(b"x"),
    );
    let mut out = Vec::new();
    packet_session.take_over(&mut queues, Instant::from_millis(0), &mut out);
    let datagram = &out[0].datagram;
    assert_eq!(datagram[..8], PREFIX.to_bytes());
    let header = Header::read(&datagram[8..]).unwrap();
    assert_eq!(header.kind, PayloadKind::new(3));
    assert_eq!(&datagram[8 + header.len()..], b"x");
}

/// A candidate that echoes its challenge is validated; one that does not answer fails after 3
/// tries, each a probe timeout apart.
#[test]
fn a_path_check_validates_an_answer_and_fails_silence() {
    let mut pair = Pair::plain();
    let mut out = Vec::new();
    pair.ends[0].packet_session.start_challenge(
        Instant::from_millis(0),
        [9; CHALLENGE_LEN],
        &mut out,
    );
    pair.deliver(1, out, Instant::from_millis(1));
    assert_eq!(
        pair.ends[0].packet_session.take_path_outcome(),
        Some(PathOutcome::Validated)
    );

    let mut pair = Pair::plain();
    let mut out = Vec::new();
    pair.ends[0].packet_session.start_challenge(
        Instant::from_millis(0),
        [9; CHALLENGE_LEN],
        &mut out,
    );
    assert_eq!(out[0].path, Path::Candidate);
    let timeout = Duration::from_millis(1_024);
    let mut now = Instant::from_millis(0);
    for _ in 0..2 {
        now += timeout;
        let mut out = Vec::new();
        pair.ends[0].packet_session.poll(now, &mut out);
        assert!(out.iter().any(|transmit| transmit.path == Path::Candidate));
    }
    pair.poll(0, now + timeout, true);
    assert_eq!(
        pair.ends[0].packet_session.take_path_outcome(),
        Some(PathOutcome::Failed)
    );
    // The silence of a candidate is no loss on the path that works: its three challenges were
    // never in flight, and leave the window as it was. The one packet that waits for an ACK is
    // the keep-alive of the last poll, a second after the last challenge: a `Ping` of 3 bytes.
    let end = &pair.ends[0].packet_session;
    assert_eq!(end.path().reno.window(), 12_000);
    assert_eq!(end.path().reno.bytes_in_flight(), 3);
    assert_eq!(end.sent.len(), 1);
    assert_eq!(pair.fates(0), []);
}

/// A path that starts again takes the initial RTT and window, 333 ms and 12,000, in place of
/// what the packet session learned: here a sample of 10 ms and, after a frame of ten datagrams
/// that its ACK doubled, a window of 24,000.
#[test]
fn a_path_that_starts_again_takes_the_initial_rtt_and_window() {
    let mut pair = Pair::plain();
    let end = &mut pair.ends[0];
    for token in 0..10 {
        // A datagram of 1,200 bytes with its header of 3, which acknowledges nothing.
        let payload = OutgoingPayload::buffer(&[0; MAX_DATAGRAM - 3]);
        end.queues
            .send(PayloadToken(token), PayloadKind::new(1), payload);
    }
    let mut out = Vec::new();
    end.packet_session
        .take_over(&mut end.queues, Instant::from_millis(0), &mut out);
    pair.deliver(1, out, Instant::from_millis(5));
    pair.take(1, true, Instant::from_millis(5));
    // The peer's reply carries its ACK, 10 ms after the frame's send, with no ACK delay.
    pair.send(
        1,
        100,
        b"reply",
        Instant::from_millis(5),
        Some(Instant::from_millis(10)),
    );
    let end = &mut pair.ends[0].packet_session;
    assert_eq!(end.path().rtt.smoothed(), Duration::from_millis(10));
    assert_eq!(end.path().reno.window(), 24_000);
    end.restart_path(Instant::from_millis(20));
    assert_eq!(end.path().rtt.smoothed(), INITIAL_RTT);
    assert_eq!(end.path().reno.window(), 12_000);
}

/// The room is the window's, of 64 payloads, and of none past the numbers the peer reads whole.
#[test]
fn the_room_stops_where_the_peer_cannot_read_a_number() {
    let mut packet_session = PacketSession::new(
        Protection::Plain,
        None,
        PacketSessionSetup::default(),
        Instant::from_millis(0),
    );
    assert_eq!(packet_session.room(Instant::from_millis(0)), 12_000);
    assert_eq!(packet_session.payload_room(), 64);
    packet_session.next_number = PacketNumber(32_765);
    assert_eq!(packet_session.payload_room(), 64);
    packet_session.next_number = PacketNumber(32_766);
    assert_eq!(packet_session.payload_room(), 0);
    let mut queues = PacketSessionQueues::default();
    packet_session.hand_over(&mut queues, 1_200, Instant::from_millis(0));
    assert_eq!(queues.budget(), 0);
}

/// An app's rate holds the room below the window: a burst of 2,000 at 1,000 B/s. A payload of
/// 1,000 bytes and its header of 3, which acknowledges nothing yet, take 1,003 of it, and 100 ms
/// refill 100: 2,000 − 1,003 + 100 = 1,097.
#[test]
fn the_apps_rate_holds_the_room_below_the_window() {
    let limit = BandwidthLimit::new(1_000).with_burst(2_000);
    let setup = PacketSessionSetup::default().with_bandwidth(limit);
    let mut packet_session =
        PacketSession::new(Protection::Plain, None, setup, Instant::from_millis(0));
    assert_eq!(packet_session.room(Instant::from_millis(0)), 2_000);
    let mut queues = PacketSessionQueues::default();
    let payload = OutgoingPayload::buffer(&[0; 1_000]);
    queues.send(PayloadToken(1), PayloadKind::new(0), payload);
    packet_session.take_over(&mut queues, Instant::from_millis(0), &mut Vec::new());
    assert_eq!(packet_session.room(Instant::from_millis(100)), 1_097);
}

/// Datagrams of each type a packet session sends: a payload that acknowledges the peer's, a ping, a
/// path challenge and a close, each under `protection`.
fn datagrams_of_each_type(protection: impl Fn() -> Protection) -> Vec<BytesMut> {
    let mut pair = Pair::new(protection, PacketSessionSetup::default());
    pair.send(
        0,
        1,
        b"first",
        Instant::from_millis(10),
        Some(Instant::from_millis(15)),
    );
    pair.take(1, true, Instant::from_millis(16));
    let end = &mut pair.ends[1];
    end.queues.send(
        PayloadToken(2),
        PayloadKind::new(2),
        OutgoingPayload::buffer(b"reply"),
    );
    let mut out = Vec::new();
    end.packet_session
        .take_over(&mut end.queues, Instant::from_millis(20), &mut out);
    end.packet_session.ping(Instant::from_millis(21), &mut out);
    end.packet_session
        .start_challenge(Instant::from_millis(22), [9; CHALLENGE_LEN], &mut out);
    end.packet_session
        .close(Instant::from_millis(23), AppCode::new(40), &mut out);
    out.into_iter().map(|transmit| transmit.datagram).collect()
}

/// A ping, a path challenge or a close of a body one byte longer, or one shorter, than its type's
/// is dropped before it is acknowledged, and each as sent is read.
#[test]
fn a_control_packet_of_another_body_length_is_dropped() {
    let datagrams = datagrams_of_each_type(|| Protection::Plain);
    let fresh = || {
        PacketSession::new(
            Protection::Plain,
            None,
            PacketSessionSetup::default(),
            Instant::from_millis(0),
        )
    };
    for original in &datagrams[1..] {
        let longer = [&**original, &[0]].concat();
        let shorter = &original[..original.len() - 1];
        for changed in [&*longer, shorter] {
            let mut receiver = fresh();
            let mut answers = Vec::new();
            let received = receiver.receive(
                Instant::from_millis(30),
                BytesMut::from(changed),
                Path::Peer,
                &mut answers,
            );
            assert_eq!(received, Received::Dropped, "{changed:?}");
            assert!(answers.is_empty());
            let vitals = receiver.take_vitals(SampleWindow::Second);
            assert_eq!(vitals.malformed, 1, "{changed:?}");
        }
        let received = fresh().receive(
            Instant::from_millis(30),
            original.clone(),
            Path::Peer,
            &mut Vec::new(),
        );
        assert!(matches!(received, Received::Read { .. }), "{original:?}");
    }
}

/// A seeded mutation test of the packet session's parsers: 2,048 mutations of each datagram type
/// reach a fresh packet session of each protection, and none panics; a packet session reads a
/// mutation only when its header parses. The test seal's tag is a byte sum, which a mutation can
/// keep, so the UDP crate's test with ChaCha20-Poly1305 shows that a seal refuses every changed
/// datagram.
#[test]
fn a_mutated_datagram_is_refused_or_read() {
    use campfire_net_bytes::internals::Mutations;

    type Case = (&'static str, fn() -> Protection);
    let protections: [Case; 2] = [
        ("plain", || Protection::Plain),
        ("sealed", || Protection::Sealed(Box::new(TestSeal))),
    ];
    let mut mutations = Mutations::new(0x5e55_1011);
    let mut mutated = Vec::new();
    for (name, protection) in protections {
        let [mut read, mut refused] = [0; 2];
        for original in datagrams_of_each_type(protection) {
            let mut receiver = PacketSession::new(
                protection(),
                None,
                PacketSessionSetup::default(),
                Instant::from_millis(0),
            );
            for _ in 0..2_048 {
                mutations.mutate(&original, &mut mutated);
                let parses = Header::read(&mutated).is_ok();
                let received = receiver.receive(
                    Instant::from_millis(30),
                    BytesMut::from(&*mutated),
                    Path::Peer,
                    &mut Vec::new(),
                );
                if matches!(received, Received::Read { .. }) {
                    assert!(parses, "{name}: a read datagram has a header");
                    read += 1;
                } else {
                    refused += 1;
                }
            }
        }
        assert!(
            read > 0 && refused > 0,
            "{name}: {read} read, {refused} refused"
        );
    }
}

/// A burst of 40 packets that reach the receiver before one of its frames, which accepts them all,
/// is delivered whole: the reply after that frame names each, and none is lost for want of a bit.
#[test]
fn a_burst_one_frame_accepts_is_acknowledged_whole() {
    let mut pair = Pair::plain();
    for token in 0..40 {
        pair.send(
            0,
            token,
            b"burst",
            Instant::from_millis(1),
            Some(Instant::from_millis(2)),
        );
    }
    assert_eq!(pair.take(1, true, Instant::from_millis(3)).len(), 40);
    pair.send(
        1,
        100,
        b"reply",
        Instant::from_millis(4),
        Some(Instant::from_millis(5)),
    );
    pair.take(0, true, Instant::from_millis(5));
    let fates = pair.fates(0);
    let lost: Vec<_> = fates
        .iter()
        .filter(|fate| matches!(fate, PayloadFate::Lost(_)))
        .collect();
    assert_eq!(lost, Vec::<&PayloadFate>::new());
    assert_eq!(fates.len(), 40);
}

/// Two frames of 40 packets each, with no packet of the receiver's own between them: the first
/// leaves 40 unacknowledged, past half the window of 64, so an ACK-only packet goes at its end,
/// and the second's 40 come in the next; none is lost for want of a bit.
#[test]
fn two_frames_of_a_burst_leave_no_packet_unnamed() {
    let mut pair = Pair::plain();
    for frame in 0..2 {
        for token in 0..40 {
            let at_ms = 1 + frame * 10;
            pair.send(
                0,
                frame * 40 + token,
                b"burst",
                Instant::from_millis(at_ms),
                Some(Instant::from_millis(at_ms + 1)),
            );
        }
        assert_eq!(
            pair.take(1, true, Instant::from_millis(3 + frame * 10))
                .len(),
            40
        );
    }
    let fates = pair.fates(0);
    assert!(
        fates
            .iter()
            .all(|fate| matches!(fate, PayloadFate::Delivered(_))),
        "{fates:?}"
    );
    assert_eq!(fates.len(), 80);
}
