//! One link's packet stream, with no IO: it numbers, seals and acknowledges packets, finds their
//! losses, and keeps the timers, while its endpoint moves its datagrams and the frame's payloads.
use core::time::Duration;
use std::collections::VecDeque;

use bytes::{Buf, BytesMut};
use campfire_net_bytes::ByteArena;
use campfire_net_core::Instant;
use campfire_net_payload::{
    AppCode, OpenedPayload, OutgoingPayload, PacketNumber, PacketSessionQueues, PayloadFate,
    PayloadKind, UnlinkReason,
};
use campfire_vitals::SampleWindow;

use crate::bandwidth_limiter::BandwidthLimiter;
use crate::connection_id::ConnectionId;
use crate::header::{AckFields, CHALLENGE_LEN, CLOSE_LEN, Header, PacketType};
use crate::packet_numbers;
use crate::packet_session_setup::PacketSessionSetup;
use crate::packet_session_vitals::{
    PacketSessionLevels, PacketSessionSection, PacketSessionVitals,
};
use crate::path_state::PathState;
use crate::protection::Protection;
use crate::received_window::{ReceivedWindow, WINDOW};
use crate::seal::TAG_LEN;
use crate::sent_packets::{Ack, Sent, SentPackets};
use crate::transmit::{Path, Transmit};

/// The bytes a packet session splits its control packets from, about 20 of the largest: a pass
/// sends a few, the IO drops each once it sent it, and so the arena is whole again by the next
/// pass.
const CONTROL_ARENA_BYTES: usize = 1024;

/// The tries of a path challenge before its candidate is dropped.
const CHALLENGE_TRIES: u8 = 3;

/// A closed packet session answers the peer for this many probe timeouts (RFC 9000 §10.2).
const CLOSING_PROBE_TIMEOUTS: u32 = 3;

/// Failed decryptions past which a sealed packet session ends, as ChaCha20-Poly1305 bears no more
/// for one key (RFC 9001 §6.6).
const INTEGRITY_LIMIT: u64 = 1 << 36;

const _: () = assert!(
    OutgoingPayload::HEADROOM == ConnectionId::LEN + Header::MAX_LEN
        && OutgoingPayload::TAILROOM == TAG_LEN,
    "a payload's headroom holds a connection ID and the longest header, its tailroom the tag"
);

#[derive(Debug)]
pub(crate) struct PacketSession {
    protection: Protection,
    /// The connection ID each datagram this end sends starts with, which the peer's IO routes it
    /// by.
    prefix: Option<ConnectionId>,
    setup: PacketSessionSetup,
    next_number: PacketNumber,
    received: ReceivedWindow,
    sent: SentPackets,
    path: PathState,
    /// The app's rate below the window, if it set one.
    limiter: Option<BandwidthLimiter>,
    last_sent: Instant,
    last_received: Instant,
    /// Payloads opened and not yet handed to the frame.
    inbox: VecDeque<Inbound>,
    /// Payloads handed to the frame, which accepts or refuses each by its next send.
    handed: Vec<Handed>,
    fates: Vec<PayloadFate>,
    rtt_samples: Vec<Duration>,
    failed_opens: u64,
    challenge: Option<Challenge>,
    path_outcome: Option<PathOutcome>,
    state: State,
    /// What the control packets' buffers are split from, so that a Ping, an ACK or a close
    /// allocates nothing once the IO dropped the ones before it.
    control: ByteArena,
    vitals: PacketSessionVitals,
}

#[derive(Debug)]
struct Inbound {
    payload: OpenedPayload,
    received_at: Instant,
}

#[derive(Debug, Clone, Copy)]
struct Handed {
    number: PacketNumber,
    received_at: Instant,
}

#[derive(Debug, Clone, Copy)]
struct Challenge {
    data: [u8; CHALLENGE_LEN],
    sent_at: Instant,
    tries: u8,
}

/// What a path check came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathOutcome {
    /// The candidate answered: it is the peer's address now.
    Validated,
    /// The candidate did not answer its challenges: the peer keeps its address.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Open,
    /// This end closed with `code`, and answers the peer with its close until `until`, at the
    /// 1st, 2nd, 4th and each next power of two of the packets it `received` since: RFC 9000
    /// §10.2.1 limits the replies, which no packet authenticates, to an increasing count.
    Closing {
        code: AppCode,
        until: Instant,
        received: u32,
    },
    /// The peer closed, which ended the packet session for `reason`: it stays, silent, until
    /// `until`, as the peer answers each packet it still hears with its close again, and a
    /// repeat that found no packet session would be read as a new peer's first packet
    /// (11-net-stack/packet-session.md, A packet session drains after its peer's close).
    Draining {
        reason: UnlinkReason,
        until: Instant,
    },
    Ended(UnlinkReason),
}

/// What became of a received datagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Received {
    /// The packet session read it; `largest` when its number is above every number opened before,
    /// as a peer's packet from a new address is, once the peer moved.
    Read { largest: bool },
    /// The packet session dropped it: a replay, a malformed header, or a packet session that ended.
    Dropped,
    /// It did not authenticate.
    Unauthentic,
}

impl PacketSession {
    pub(crate) fn new(
        protection: Protection,
        prefix: Option<ConnectionId>,
        setup: PacketSessionSetup,
        now: Instant,
    ) -> Self {
        Self {
            protection,
            prefix,
            setup,
            next_number: PacketNumber(0),
            received: ReceivedWindow::default(),
            sent: SentPackets::default(),
            path: PathState::default(),
            limiter: setup
                .bandwidth()
                .map(|limit| BandwidthLimiter::new(limit, now)),
            last_sent: now,
            last_received: now,
            inbox: VecDeque::new(),
            handed: Vec::new(),
            fates: Vec::new(),
            rtt_samples: Vec::new(),
            failed_opens: 0,
            challenge: None,
            path_outcome: None,
            state: State::Open,
            control: ByteArena::new(CONTROL_ARENA_BYTES, 0),
            vitals: PacketSessionVitals::default(),
        }
    }

    /// How the packet session ended, once it did: at once for its host, though it drains on.
    pub(crate) const fn ended(&self) -> Option<UnlinkReason> {
        match self.state {
            State::Ended(reason) | State::Draining { reason, .. } => Some(reason),
            State::Open | State::Closing { .. } => None,
        }
    }

    /// Whether the packet session ended and drains no more, so its endpoint may forget it.
    pub(crate) const fn is_over(&self) -> bool {
        matches!(self.state, State::Ended(_))
    }

    /// Ends its drain at once, as its peer opened a new packet session from the address its
    /// repeats came from.
    pub(crate) const fn end_drain(&mut self) {
        if let State::Draining { reason, .. } = self.state {
            self.state = State::Ended(reason);
        }
    }

    /// Whether `datagram`, its IO's prefix off, is a packet session's first packet, the ping
    /// its opening sends: numbered 0, with no packet of its peer's to acknowledge.
    pub(crate) fn opens(datagram: &[u8]) -> bool {
        Header::read(datagram).is_ok_and(|header| {
            header.packet_type == PacketType::Ping && header.number == 0 && header.acks.is_none()
        })
    }

    /// The bytes each packet adds to its payload on the wire: the IO's prefix, the longest header
    /// and the tag.
    pub(crate) fn overhead(&self) -> usize {
        self.prefix.map_or(0, |_| ConnectionId::LEN) + Header::MAX_LEN + self.protection.tag_len()
    }

    /// Its vitals in `window`.
    pub(crate) fn take_vitals(&mut self, window: SampleWindow) -> PacketSessionSection {
        let levels = PacketSessionLevels::of(&self.path, &self.sent, self.failed_opens);
        self.vitals.take(window, levels)
    }

    /// The bytes on the wire the packet session sends at `now`: the window's room within the
    /// app's rate.
    fn room(&self, now: Instant) -> usize {
        let rate = self
            .limiter
            .as_ref()
            .map_or(usize::MAX, |limiter| limiter.available(now));
        self.path.reno.room().min(rate)
    }

    /// The payloads the packet session sends now, whatever their bytes: those that fit before
    /// the numbers from its oldest payload that waits reach the window, past which the peer's
    /// frame holds no payload (11-net-stack/packet-session.md, The sender keeps its payloads
    /// inside the window), and none past the packet numbers the peer reads whole, or once the
    /// packet session closed.
    fn payload_room(&self) -> usize {
        let open = matches!(self.state, State::Open);
        if !open || !packet_numbers::is_in_reach(self.next_number, self.sent.largest_acked()) {
            return 0;
        }
        let span = self.sent.payload_span(self.next_number);
        usize::try_from(WINDOW.saturating_sub(span)).expect("a window of 64 fits a usize")
    }

    /// Whether it opened a payload its host has not taken yet.
    pub(crate) fn has_inbox(&self) -> bool {
        !self.inbox.is_empty()
    }

    /// Hands the frame what it reads at `now`: the opened payloads, which it accepts or refuses by
    /// its next send, the fates, the RTT samples, and the room and the largest payload of a
    /// datagram of `mtu` bytes.
    pub(crate) fn hand_over(&mut self, queues: &mut PacketSessionQueues, mtu: usize, now: Instant) {
        for Inbound {
            payload,
            received_at,
        } in self.inbox.drain(..)
        {
            self.handed.push(Handed {
                number: payload.number,
                received_at,
            });
            queues.push_opened(payload);
        }
        for fate in self.fates.drain(..) {
            queues.push_fate(fate);
        }
        queues.set_rtt_samples(self.rtt_samples.drain(..));
        queues.set_room(self.room(now), self.overhead(), self.payload_room());
        queues.set_max_payload(mtu.saturating_sub(self.overhead()));
    }

    /// Takes what the frame gives at `now`: the packets it accepted of those handed to it, which
    /// refuses the rest, and its payloads, which go out at once.
    pub(crate) fn take_over(
        &mut self,
        queues: &mut PacketSessionQueues,
        now: Instant,
        out: &mut Vec<Transmit>,
    ) {
        // The frame accepts in the order it was handed the payloads, so one cursor finds each.
        let mut cursor = 0;
        for number in queues.take_accepted() {
            let Some(offset) = self.handed[cursor..]
                .iter()
                .position(|handed| handed.number == number)
            else {
                debug_assert!(
                    false,
                    "the frame accepts {number:?}, which it was not handed after its last accept"
                );
                continue;
            };
            let handed = self.handed[cursor + offset];
            cursor += offset + 1;
            // A later Ping or ACK can take the window past a payload while the frame holds it.
            if self.received.is_new(number) {
                self.received.accept(number, handed.received_at, true);
            }
        }
        for handed in self.handed.drain(..) {
            self.received.settle(handed.number);
        }
        // A packet session that ended sends no more, an ACK among it: the frame of a host that
        // has yet to hear its end gives it payloads no peer reads.
        if self.ended().is_some() {
            drop(queues.take_sends());
            return;
        }
        // A packet of the session's own may have taken a number since the frame read its room:
        // a payload that no longer fits the window is lost before its send, for its frame to
        // send again.
        let mut room = self.payload_room();
        for payload in queues.take_sends() {
            if room == 0 {
                self.fates.push(PayloadFate::Lost(payload.token));
                self.vitals.held_back.add(1);
                continue;
            }
            room -= 1;
            self.send_payload(now, payload, out);
        }
        self.path.reno.on_frame_sent();
        if self.received.acks_due_now() {
            self.send_control(now, PacketType::AckOnly, &[], Path::Peer, out);
        }
    }

    /// Sends `payload`, which has room, as the packet session is open.
    fn send_payload(&mut self, now: Instant, payload: OutgoingPayload, out: &mut Vec<Transmit>) {
        let number = self.take_number();
        let acks = self.received.ack_fields(now);
        let header = Header {
            packet_type: PacketType::Payload,
            kind: payload.kind,
            number: packet_numbers::truncate(number),
            acks,
        };
        let datagram = self.seal(number, header, payload.payload);
        if acks.is_some() {
            self.received.acks_sent();
        }
        if let Some(limiter) = &mut self.limiter {
            limiter.consume(datagram.len(), now);
        }
        let sent = Sent {
            number,
            at: now,
            bytes: datagram.len(),
            token: Some(payload.token),
        };
        self.sent.on_sent(sent, &mut self.path.reno);
        self.last_sent = now;
        self.vitals.sent.add(1);
        out.push(Transmit {
            path: Path::Peer,
            datagram,
        });
    }

    /// Sends a packet of the packet session's own of `packet_type`, carrying `content`, on `path`.
    /// Past the packet numbers the peer reads whole it sends none and the packet session ends: a
    /// peer that acknowledged nothing through that many packets breaks the protocol, and the
    /// packets that wait for its ACK stay within the reach.
    fn send_control(
        &mut self,
        now: Instant,
        packet_type: PacketType,
        content: &[u8],
        path: Path,
        out: &mut Vec<Transmit>,
    ) {
        if !packet_numbers::is_in_reach(self.next_number, self.sent.largest_acked()) {
            self.state = State::Ended(match self.state {
                State::Closing { code, .. } => UnlinkReason::Closed(code),
                State::Open => UnlinkReason::ProtocolViolation,
                State::Ended(reason) | State::Draining { reason, .. } => reason,
            });
            return;
        }
        let number = self.take_number();
        let acks = if packet_type == PacketType::AckOnly {
            self.received.ack_fields(now)
        } else {
            None
        };
        let header = Header {
            packet_type,
            kind: PayloadKind::new(0),
            number: packet_numbers::truncate(number),
            acks,
        };
        let buffer = self.control_buffer(content);
        let datagram = self.seal(number, header, buffer);
        if acks.is_some() {
            self.received.acks_sent();
        }
        // A challenge of a candidate path waits for its answer by its own timer: its silence is
        // no loss on the path that works, and its ACK no sample of it.
        if packet_type.is_ack_eliciting() && path == Path::Peer {
            let sent = Sent {
                number,
                at: now,
                bytes: datagram.len(),
                token: None,
            };
            self.sent.on_sent(sent, &mut self.path.reno);
        }
        self.last_sent = now;
        self.vitals.sent.add(1);
        match packet_type {
            PacketType::Ping => self.vitals.pings.add(1),
            PacketType::AckOnly => self.vitals.ack_only.add(1),
            PacketType::Payload
            | PacketType::PathChallenge
            | PacketType::PathResponse
            | PacketType::Close => {}
        }
        out.push(Transmit { path, datagram });
    }

    const fn take_number(&mut self) -> PacketNumber {
        let number = self.next_number;
        self.next_number = PacketNumber(number.0 + 1);
        number
    }

    /// A buffer of the control arena holding `content` behind the headroom, with room for the
    /// tag: the arena reuses its chunk once the IO dropped the packets before, and replaces it
    /// while one lives.
    fn control_buffer(&mut self, content: &[u8]) -> BytesMut {
        let len = OutgoingPayload::HEADROOM + content.len() + OutgoingPayload::TAILROOM;
        debug_assert!(
            len <= CONTROL_ARENA_BYTES,
            "an arena holds a control packet"
        );
        let mut buffer = self.control.take(len);
        buffer.resize(OutgoingPayload::HEADROOM, 0);
        buffer.extend_from_slice(content);
        buffer
    }

    /// Writes `header` and the prefix into `buffer`'s headroom, seals its data in place under
    /// `number`, and returns the datagram, which starts at its prefix.
    fn seal(&self, number: PacketNumber, header: Header, mut buffer: BytesMut) -> BytesMut {
        const HEADROOM: usize = OutgoingPayload::HEADROOM;
        let header_len = header.len();
        let prefix_len = self.prefix.map_or(0, |_| ConnectionId::LEN);
        let start = HEADROOM - header_len - prefix_len;
        header.write(&mut buffer[HEADROOM - header_len..HEADROOM]);
        if let Some(prefix) = self.prefix {
            buffer[start..start + prefix_len].copy_from_slice(&prefix.to_bytes());
        }
        if let Protection::Sealed(seal) = &self.protection {
            let (head, data) = buffer.split_at_mut(HEADROOM);
            let tag = seal.seal(number, &head[HEADROOM - header_len..], data);
            buffer.extend_from_slice(&tag);
        }
        buffer.advance(start);
        buffer
    }

    /// Whether `datagram` is the peer's close: a close's header, and under a seal, a payload
    /// that opens, which a forged header does not.
    fn opens_close(&self, datagram: &mut BytesMut) -> bool {
        let Ok(header) = Header::read(datagram) else {
            return false;
        };
        if header.packet_type != PacketType::Close {
            return false;
        }
        match &self.protection {
            Protection::Plain => true,
            Protection::Sealed(seal) => {
                let number = self.received.expand(header.number);
                let (head, sealed) = datagram.split_at_mut(header.len());
                seal.open(number, head, sealed).is_ok()
            }
        }
    }

    /// Reads `datagram`, its IO's prefix taken off, which arrived at `now` on `path`. A close's
    /// answer to it goes to `out`.
    pub(crate) fn receive(
        &mut self,
        now: Instant,
        mut datagram: BytesMut,
        path: Path,
        out: &mut Vec<Transmit>,
    ) -> Received {
        match self.state {
            State::Ended(_) | State::Draining { .. } => return Received::Dropped,
            State::Closing { code, .. } => {
                // The peer's own close ends the closing at once, as it hears no more, once it
                // opens, as a header alone anyone on the path can forge (RFC 9000 §10.2.2); any
                // other packet may hear the close again.
                if self.opens_close(&mut datagram) {
                    self.state = State::Ended(UnlinkReason::Closed(code));
                    return Received::Dropped;
                }
                let State::Closing { received, .. } = &mut self.state else {
                    unreachable!("the session is closing");
                };
                *received = received.saturating_add(1);
                if received.is_power_of_two() {
                    self.send_control(now, PacketType::Close, &code.get().to_be_bytes(), path, out);
                }
                return Received::Dropped;
            }
            State::Open => {}
        }
        let Ok(header) = Header::read(&datagram) else {
            self.vitals.malformed.add(1);
            return Received::Dropped;
        };
        let number = self.received.expand(header.number);
        let payload = header.packet_type == PacketType::Payload;
        if self.received.is_pending(number)
            || (payload && self.received.is_below_pending(number))
            || !self.received.is_new(number)
        {
            self.vitals.duplicates.add(1);
            return Received::Dropped;
        }
        let header_len = header.len();
        let content_len = match &self.protection {
            Protection::Plain => datagram.len() - header_len,
            Protection::Sealed(seal) => {
                let (head, sealed) = datagram.split_at_mut(header_len);
                let Ok(len) = seal.open(number, head, sealed) else {
                    self.failed_opens += 1;
                    if self.failed_opens >= INTEGRITY_LIMIT {
                        self.state = State::Ended(UnlinkReason::ProtocolViolation);
                    }
                    return Received::Unauthentic;
                };
                len
            }
        };
        if (header.packet_type.body_len()).is_some_and(|len| len != content_len) {
            self.vitals.malformed.add(1);
            return Received::Dropped;
        }
        let largest = self.received.is_largest(number);
        self.received.opened(number);
        self.last_received = now;
        if let Some(acks) = header.acks
            && !self.read_acks(now, acks)
        {
            self.state = State::Ended(UnlinkReason::ProtocolViolation);
            return Received::Dropped;
        }
        datagram.advance(header_len);
        datagram.truncate(content_len);
        if largest && let Some(floor) = self.received.pending_floor() {
            // The payloads below the pending bits leave the wait, unacknowledged, for their
            // sender to resend.
            self.inbox.retain(|inbound| inbound.payload.number >= floor);
        }
        match header.packet_type {
            PacketType::Payload => {
                self.received.hold(number);
                self.inbox.push_back(Inbound {
                    payload: OpenedPayload {
                        number,
                        kind: header.kind,
                        payload: datagram,
                    },
                    received_at: now,
                });
            }
            PacketType::AckOnly => self.received.accept(number, now, false),
            PacketType::Ping => self.received.accept(number, now, true),
            PacketType::PathChallenge => {
                self.received.accept(number, now, true);
                self.send_control(now, PacketType::PathResponse, &datagram, path, out);
            }
            PacketType::PathResponse => {
                self.received.accept(number, now, true);
                if self
                    .challenge
                    .is_some_and(|challenge| challenge.data[..] == datagram[..])
                {
                    self.challenge = None;
                    self.path_outcome = Some(PathOutcome::Validated);
                }
            }
            PacketType::Close => {
                let code = <[u8; CLOSE_LEN]>::try_from(&*datagram).expect("a close is its code");
                let code = AppCode::from_wire(u64::from_be_bytes(code));
                self.state = State::Draining {
                    reason: UnlinkReason::of_peer_close(code),
                    until: now + self.path.rtt.probe_timeout() * CLOSING_PROBE_TIMEOUTS,
                };
            }
        }
        Received::Read { largest }
    }

    /// Takes the peer's acknowledgements, read against this end's own largest number sent, and
    /// returns whether they are ones a peer may send: an ACK of a number this end never sent
    /// breaks the protocol (RFC 9000 §13.1).
    fn read_acks(&mut self, now: Instant, acks: AckFields) -> bool {
        let Some(largest_sent) = self.next_number.0.checked_sub(1) else {
            return false;
        };
        let largest = packet_numbers::expand(Some(PacketNumber(largest_sent)), acks.largest);
        if largest.0 > largest_sent {
            return false;
        }
        let ack = Ack {
            largest,
            bits: acks.bits,
            delay: acks.delay(),
        };
        let report = self.sent.on_ack(ack, now, &mut self.path, &mut self.fates);
        if let Some(sample) = report.rtt_sample {
            self.rtt_samples.push(sample);
        }
        true
    }

    /// Runs the timers due at `now`: the close's end, the idle timeout, the loss time, the probe,
    /// the path challenge, the ACK delay and the keep-alive.
    pub(crate) fn poll(&mut self, now: Instant, out: &mut Vec<Transmit>) {
        match self.state {
            State::Ended(_) => return,
            State::Closing { code, until, .. } => {
                if now >= until {
                    self.state = State::Ended(UnlinkReason::Closed(code));
                }
                return;
            }
            State::Draining { reason, until } => {
                if now >= until {
                    self.state = State::Ended(reason);
                }
                return;
            }
            State::Open => {}
        }
        if now >= self.last_received + self.setup.idle_timeout() {
            self.state = State::Ended(UnlinkReason::TimedOut);
            return;
        }
        if self.sent.loss_time().is_some_and(|time| time <= now) {
            self.sent
                .detect_losses(now, &mut self.path, &mut self.fates);
        }
        if self
            .sent
            .probe_deadline(&self.path.rtt)
            .is_some_and(|deadline| deadline <= now)
        {
            self.sent.on_probe();
            self.send_control(now, PacketType::Ping, &[], Path::Peer, out);
        }
        if let Some(challenge) = self.challenge
            && now >= challenge.sent_at + self.path.rtt.probe_timeout()
        {
            if challenge.tries >= CHALLENGE_TRIES {
                self.challenge = None;
                self.path_outcome = Some(PathOutcome::Failed);
            } else {
                self.challenge = Some(Challenge {
                    sent_at: now,
                    tries: challenge.tries + 1,
                    ..challenge
                });
                self.send_control(
                    now,
                    PacketType::PathChallenge,
                    &challenge.data,
                    Path::Candidate,
                    out,
                );
            }
        }
        if self
            .received
            .ack_deadline()
            .is_some_and(|deadline| deadline <= now)
        {
            self.send_control(now, PacketType::AckOnly, &[], Path::Peer, out);
        }
        if now >= self.last_sent + self.setup.keep_alive() {
            self.send_control(now, PacketType::Ping, &[], Path::Peer, out);
        }
    }

    /// The earliest moment a timer of `poll` is due; none once the packet session ended.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        match self.state {
            State::Ended(_) => None,
            State::Closing { until, .. } | State::Draining { until, .. } => Some(until),
            State::Open => [
                Some(self.last_received + self.setup.idle_timeout()),
                self.sent.loss_time(),
                self.sent.probe_deadline(&self.path.rtt),
                self.challenge
                    .map(|challenge| challenge.sent_at + self.path.rtt.probe_timeout()),
                self.received.ack_deadline(),
                Some(self.last_sent + self.setup.keep_alive()),
            ]
            .into_iter()
            .flatten()
            .min(),
        }
    }

    /// Closes the packet session with `code` at `now`: its close goes to the peer now, and again in
    /// answer to each packet of the next 3 probe timeouts.
    pub(crate) fn close(&mut self, now: Instant, code: AppCode, out: &mut Vec<Transmit>) {
        if !matches!(self.state, State::Open) {
            return;
        }
        self.state = State::Closing {
            code,
            until: now + self.path.rtt.probe_timeout() * CLOSING_PROBE_TIMEOUTS,
            received: 0,
        };
        self.send_control(
            now,
            PacketType::Close,
            &code.get().to_be_bytes(),
            Path::Peer,
            out,
        );
    }

    /// The peer's stateless reset ended the packet session: its endpoint holds it no more.
    pub(crate) const fn reset(&mut self) {
        // One that ended keeps the reason its host heard, or hears yet.
        if self.ended().is_none() {
            self.state = State::Ended(UnlinkReason::Reset);
        }
    }

    /// Sends a `Ping` at `now`, as each end's first packet tells its peer that the packet session
    /// is open.
    pub(crate) fn ping(&mut self, now: Instant, out: &mut Vec<Transmit>) {
        self.send_control(now, PacketType::Ping, &[], Path::Peer, out);
    }

    /// Checks a candidate path with the challenge `data`, at `now`.
    pub(crate) fn start_challenge(
        &mut self,
        now: Instant,
        data: [u8; CHALLENGE_LEN],
        out: &mut Vec<Transmit>,
    ) {
        self.challenge = Some(Challenge {
            data,
            sent_at: now,
            tries: 1,
        });
        self.send_control(now, PacketType::PathChallenge, &data, Path::Candidate, out);
    }

    /// What the last path check came to, once.
    pub(crate) const fn take_path_outcome(&mut self) -> Option<PathOutcome> {
        self.path_outcome.take()
    }

    /// The peer answers from another host from `now`: the path to it starts its RTT and its
    /// window again (RFC 9000 §9.4).
    pub(crate) fn restart_path(&mut self, now: Instant) {
        self.path = self.path.restarted(now);
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::packet_session::PacketSession;
    use crate::packet_session_vitals::{PacketSessionLevels, PacketSessionSection};

    impl PacketSession {
        /// Its vitals since it opened, as a bench reads them.
        pub(crate) fn lifetime_vitals(&mut self) -> PacketSessionSection {
            let levels = PacketSessionLevels::of(&self.path, &self.sent, self.failed_opens);
            self.vitals.lifetime(levels)
        }
    }
}

#[cfg(test)]
mod tests;
