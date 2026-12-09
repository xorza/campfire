//! An endpoint's packet sessions and its establishment, which its pass drives with the IO's
//! datagrams and its timers, and which the frame reads and feeds through each link's queues.
use core::cmp::Reverse;
use core::net::{IpAddr, SocketAddr};
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use bevy_platform::time::Instant as OsInstant;
use bytes::Buf;
use campfire_common::{ChannelBinding, Secret};
use campfire_net_core::Instant;
use campfire_net_emulator::LinkConditioner;
use campfire_net_payload::{AppCode, PacketSessionQueues, UnlinkReason};

use crate::carrier::Carrier;
use crate::connection_id::ConnectionId;
use crate::datagram_io::Datagram;
use crate::datagram_io::Outbound;
use crate::endpoint_pieces::EndpointSide;
use crate::establish::{Established, Establishing, ReadCost};
use crate::header::IO_BIT;
use crate::packet_session::{PacketSession, PathOutcome, Received};
use crate::packet_session_setup::PacketSessionSetup;
use crate::stateless_reset;
use crate::transmit::{Path, Transmit};

/// A packet session's slot in its endpoint's table, and its id, which no later packet session in
/// the slot shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerKey {
    slot: usize,
    id: u64,
}

/// What routes a datagram to its packet session: the connection ID it starts with, or, on an
/// endpoint that routes by address, the address it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RouteKey {
    Id(ConnectionId),
    Address(SocketAddr),
}

/// A packet session's entry in its endpoint's timers: when its pass polls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PollTimer {
    at: Instant,
    key: PeerKey,
}

/// What the pass tells the endpoint's host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News<C> {
    /// A packet session opened with the peer at `address`, its TLS packet session's binding if it
    /// has one.
    Linked {
        key: PeerKey,
        address: SocketAddr,
        binding: Option<ChannelBinding>,
    },
    /// The packet session that `carrier` carries ended, as `reason` says, or the client's connect
    /// that it carries failed.
    Ended { carrier: C, reason: UnlinkReason },
}

/// What routes a packet session's datagrams, fixed as its endpoint is made: its connection ID, on a
/// server whose establishment checks a peer's new path, or else its peer's address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Routing {
    ById,
    ByAddress,
}

/// The time the endpoint's packet sessions read: the frame's, as the frame sets it, on a driven
/// clock; the OS's since the app's origin on a real one, so the IO thread reads the app's time.
#[derive(Debug, Clone, Copy)]
pub enum EndpointTime {
    Driven(Instant),
    Os(OsInstant),
}

impl EndpointTime {
    pub fn now(self) -> Instant {
        match self {
            Self::Driven(now) => now,
            Self::Os(origin) => Instant::from_elapsed(origin.elapsed()),
        }
    }
}

#[derive(Debug)]
struct Peer<C> {
    packet_session: PacketSession,
    key: PeerKey,
    /// The token of the peer's stateless reset, which ends the packet session with no packet it
    /// opens.
    reset_token: Option<Secret<{ stateless_reset::TOKEN_LEN }>>,
    address: SocketAddr,
    /// The local address the peer's datagrams came to, which the packet session's leave from.
    local: Option<IpAddr>,
    /// A new address the peer's packets came from, which its packet session checks.
    candidate: Option<SocketAddr>,
    route: Option<ConnectionId>,
    /// What carries the packet session for the host, once the host gave it one.
    carrier: Option<C>,
    /// Whether the host gave it a carrier, which a close takes back: a packet session that ends
    /// before its carry keeps its reason for it.
    carried: bool,
    /// The largest datagram the IO carries to the peer, which the host names as it carries the
    /// packet session: a peer's MTU holds for its packet session's life.
    mtu: usize,
    /// When the packet session's entry in the timers is due, at or before its next deadline; none
    /// while the pass runs it. An entry of another time is stale.
    scheduled: Option<Instant>,
}

impl<C> Peer<C> {
    fn route_key(&self) -> RouteKey {
        self.route
            .map_or(RouteKey::Address(self.address), RouteKey::Id)
    }
}

/// The most items of work a hold of the endpoint's lock takes, datagrams it routes and packet
/// sessions it polls together, for which the frame's endpoint systems wait: quinn's
/// `IO_LOOP_BOUND`, the lowest bound of its endpoint loop that did not lower throughput in its
/// benchmarks (11-net-stack/packet-session.md, A pass opens a bounded batch under each hold of the
/// lock).
pub(crate) const HOLD_BATCH: usize = 160;

/// The share of each hold kept for the packet sessions that are due, so a flood of datagrams that
/// fills every hold still leaves their timers, keep-alives and idle timeouts run.
const DUE_SHARE: usize = HOLD_BATCH / 4;

/// What a hold left for its pass's next: the datagrams it took and did not route, and whether a
/// packet session it did not poll is due.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HoldRest {
    pub(crate) datagrams: usize,
    pub(crate) due: bool,
}

impl HoldRest {
    pub(crate) const fn is_empty(self) -> bool {
        self.datagrams == 0 && !self.due
    }
}

/// An endpoint's packet sessions and its establishment, which a host drives through an
/// `EndpointRuntime`, and whose packet sessions each carrier `C` of the host carries
/// (11-net-stack/packet-session.md, The endpoint core names each packet session by its carrier).
#[derive(Debug)]
pub struct EndpointCore<C> {
    setup: PacketSessionSetup,
    side: EndpointSide,
    routing: Routing,
    /// The host's own carrier, its endpoint's, which the start gives: a client's carries its packet
    /// session, and either learns that the IO failed.
    own: Option<C>,
    /// The reason each packet session ended that ended before the host carried it, which the carry
    /// gives the host, so the link it made for it unlinks.
    ended_uncarried: BTreeMap<PeerKey, UnlinkReason>,
    peers: Vec<Option<Peer<C>>>,
    /// The empty slots of `peers`, which a new packet session takes before the vector grows.
    free: Vec<usize>,
    /// The slot of each packet session by what routes its datagrams
    /// (11-net-stack/packet-session.md, A pass touches only the packet sessions that need it).
    routes: BTreeMap<RouteKey, usize>,
    /// Each packet session's next deadline, so a pass polls only the packet sessions that are due.
    timers: BinaryHeap<Reverse<PollTimer>>,
    next_id: u64,
    news: VecDeque<News<C>>,
    /// The model the endpoint applies to each datagram the IO gives, before the packet sessions see
    /// it.
    conditioner: Option<LinkConditioner<Datagram>>,
    /// The datagrams a hold took and left for the next, as it ended at a handshake's start.
    backlog: VecDeque<Datagram>,
    establishing: Establishing,
    transmits: Vec<Transmit>,
    time: EndpointTime,
    /// Whether the endpoint dropped: its pass ends once its closes went.
    ended: bool,
    /// Whether a packet session opened a payload since the IO thread last asked.
    opened: bool,
    /// What the IO thread sleeps to, as it read it under the lock.
    sleeps_to: SleepsTo,
}

/// What an endpoint's IO thread sleeps to: nothing known before it first sleeps, a deadline, or
/// none, idle until a datagram or a wake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SleepsTo {
    Unknown,
    Deadline(Instant),
    Idle,
}

impl<C: Carrier> EndpointCore<C> {
    pub(crate) fn new(
        setup: PacketSessionSetup,
        mut side: EndpointSide,
        conditioner: Option<LinkConditioner<Datagram>>,
    ) -> Self {
        let routing = match &mut side {
            EndpointSide::Server { establish } => {
                if establish.path_check().is_some() {
                    Routing::ById
                } else {
                    Routing::ByAddress
                }
            }
            EndpointSide::Client { .. } => Routing::ByAddress,
        };
        Self {
            setup,
            side,
            routing,
            own: None,
            ended_uncarried: BTreeMap::new(),
            peers: Vec::new(),
            free: Vec::new(),
            routes: BTreeMap::new(),
            timers: BinaryHeap::new(),
            next_id: 0,
            news: VecDeque::new(),
            conditioner,
            backlog: VecDeque::new(),
            establishing: Establishing::default(),
            transmits: Vec::new(),
            time: EndpointTime::Driven(Instant::ZERO),
            ended: false,
            opened: false,
            sleeps_to: SleepsTo::Unknown,
        }
    }

    /// The deadline the IO thread sleeps to from now, which it records under the lock.
    pub(crate) fn arm(&mut self) -> Option<Instant> {
        let next = self.next_deadline();
        self.sleeps_to = next.map_or(SleepsTo::Idle, SleepsTo::Deadline);
        next
    }

    /// Whether the frame's work needs the IO thread awake: it ended the endpoint, or left it a
    /// deadline earlier than the one the thread sleeps to, as quinn's driver moves its timer only
    /// when `poll_timeout` changes (11-net-stack/packet-session.md, The IO thread wakes only for a
    /// deadline it does not know).
    pub(crate) fn is_wake_due(&self) -> bool {
        if self.ended {
            return true;
        }
        match (self.sleeps_to, self.next_deadline()) {
            (SleepsTo::Unknown, _) => true,
            (SleepsTo::Deadline(armed), Some(next)) => next < armed,
            (SleepsTo::Idle, next) => next.is_some(),
            (SleepsTo::Deadline(_), None) => false,
        }
    }

    pub const fn is_ended(&self) -> bool {
        self.ended
    }

    pub const fn is_client(&self) -> bool {
        matches!(self.side, EndpointSide::Client { .. })
    }

    pub fn now(&self) -> Instant {
        self.time.now()
    }

    pub const fn set_time(&mut self, time: EndpointTime) {
        self.time = time;
    }

    /// Starts the endpoint: a client connects to its server, its packet session carried by
    /// `carrier`, and a server accepts.
    pub fn start(&mut self, carrier: C, out: &mut Vec<Outbound>) {
        let now = self.now();
        self.own = Some(carrier);
        match &mut self.side {
            EndpointSide::Client { server, establish } => {
                // A client that connects again drops its last packet session, closing or not: the
                // new one's datagrams come from the same address.
                self.free.clear();
                for peer in self.peers.drain(..).flatten() {
                    establish.ended(peer.route);
                }
                self.routes.clear();
                self.timers.clear();
                establish.connect(now, *server, &mut self.establishing);
            }
            EndpointSide::Server { establish } => establish.accept(),
        }
        self.apply_establishing(now, out);
    }

    /// Stops the endpoint as its entity unlinks: its establishment abandons what it has under
    /// way, and each packet session the host has not heard of closes with `code`, its news gone,
    /// so nothing links after the unlink (11-net-stack/connection.md, An unlink abandons an
    /// establishment, by a trait method with no default).
    pub fn stop(&mut self, code: AppCode, out: &mut Vec<Outbound>) {
        self.abandon();
        out.append(&mut self.establishing.outbound);
        let news = self.news.len();
        for _ in 0..news {
            match self.news.pop_front() {
                Some(News::Linked { key, .. }) => {
                    // No carry comes for it, so its end keeps no reason for one.
                    if let Some(peer) = self.peer(key) {
                        peer.carried = true;
                    }
                    self.close(key, code, out);
                }
                Some(ended @ News::Ended { .. }) => self.news.push_back(ended),
                None => unreachable!("the news held as many"),
            }
        }
    }

    /// Has the establishment abandon what it has under way, its last words left in
    /// `establishing.outbound`.
    fn abandon(&mut self) {
        self.side.establish().abandon(&mut self.establishing);
        debug_assert!(
            self.establishing.established.is_empty(),
            "an abandoned establishment establishes nothing"
        );
        debug_assert!(
            self.establishing.failed.is_none(),
            "an abandoned establishment fails nothing"
        );
    }

    /// One hold's pass: the datagrams it kept and `datagrams` the IO gave, in order up to a
    /// handshake's start, then the packet sessions due, at most a batch of them together; what
    /// goes out is appended to `out`, and what it did not reach waits for the pass's next hold
    /// (11-net-stack/packet-session.md, A hold starts at most one handshake;
    /// 11-net-stack/packet-session.md, A pass opens a bounded batch under each hold of the lock).
    pub(crate) fn pass(
        &mut self,
        datagrams: &mut Vec<Datagram>,
        out: &mut Vec<Outbound>,
    ) -> HoldRest {
        let now = self.now();
        if let Some(conditioner) = &mut self.conditioner {
            for datagram in datagrams.drain(..) {
                let bytes = datagram.payload.len();
                conditioner.condition_packet(datagram, bytes, now);
            }
            while let Some(datagram) = conditioner.pop_packet(now) {
                self.backlog.push_back(datagram);
            }
        } else {
            self.backlog.extend(datagrams.drain(..));
        }
        let mut room = HOLD_BATCH - DUE_SHARE;
        while room > 0
            && let Some(datagram) = self.backlog.pop_front()
        {
            room -= 1;
            if self.route(now, datagram, out) == ReadCost::Handshake {
                room = 0;
            }
        }
        self.side.establish().poll(now, &mut self.establishing);
        self.apply_establishing(now, out);
        self.poll_due(now, room + DUE_SHARE, out);
        debug_assert!(
            self.peers
                .iter()
                .flatten()
                .all(|peer| peer.scheduled.is_some_and(|at| peer
                    .packet_session
                    .next_deadline()
                    .is_none_or(|due| at <= due))),
            "each packet session's timer is due at or before its next deadline"
        );
        HoldRest {
            datagrams: self.backlog.len(),
            due: self
                .timers
                .peek()
                .is_some_and(|&Reverse(timer)| timer.at <= now),
        }
    }

    /// Polls the packet sessions due at `now` in the order of their deadlines, at most `room` of
    /// their timers. A poll leaves a packet session's next deadline after `now`, or ends it, so
    /// a pass polls each once.
    fn poll_due(&mut self, now: Instant, room: usize, out: &mut Vec<Outbound>) {
        for _ in 0..room {
            let Some(&Reverse(PollTimer { at, key })) = self.timers.peek() else {
                break;
            };
            if at > now {
                break;
            }
            self.timers.pop();
            let Some(slot) = self.peers.get_mut(key.slot) else {
                continue;
            };
            let Some(peer) = slot
                .as_mut()
                .filter(|peer| peer.key == key && peer.scheduled == Some(at))
            else {
                continue;
            };
            peer.scheduled = None;
            peer.packet_session.poll(now, &mut self.transmits);
            Self::check_path(peer, now);
            Self::flush(peer, &mut self.transmits, out);
            if let Some(reason) = peer.packet_session.ended() {
                if let Some(carrier) = peer.carrier {
                    self.news.push_back(News::Ended { carrier, reason });
                } else if !peer.carried {
                    self.ended_uncarried.insert(key, reason);
                }
                self.side.establish().ended(peer.route);
                self.routes.remove(&peer.route_key());
                *slot = None;
                self.free.push(key.slot);
            } else {
                debug_assert!(
                    peer.packet_session
                        .next_deadline()
                        .is_none_or(|deadline| deadline > now),
                    "a poll leaves a packet session's next deadline after its time"
                );
                Self::schedule(peer, &mut self.timers, now);
            }
        }
    }

    /// Enters `peer`'s next deadline in `timers` when it comes before its entry: a packet session
    /// that ended is due at `now`, which removes it.
    fn schedule(peer: &mut Peer<C>, timers: &mut BinaryHeap<Reverse<PollTimer>>, now: Instant) {
        let due = peer.packet_session.next_deadline().unwrap_or(now);
        if peer.scheduled.is_none_or(|at| due < at) {
            peer.scheduled = Some(due);
            timers.push(Reverse(PollTimer {
                at: due,
                key: peer.key,
            }));
        }
    }

    /// Hands `datagram` to the establishment or to its packet session: what the read cost.
    fn route(&mut self, now: Instant, datagram: Datagram, out: &mut Vec<Outbound>) -> ReadCost {
        let Some(&first) = datagram.payload.first() else {
            return ReadCost::Light;
        };
        if first & IO_BIT != 0 {
            let cost = self
                .side
                .establish()
                .receive(now, datagram, &mut self.establishing);
            self.apply_establishing(now, out);
            return cost;
        }
        self.deliver(now, datagram, out);
        ReadCost::Light
    }

    /// Hands a packet session's `datagram` to the packet session its route names, or one that a
    /// server takes new.
    fn deliver(&mut self, now: Instant, datagram: Datagram, out: &mut Vec<Outbound>) {
        let from = datagram.from;
        let route = if self.routing == Routing::ById {
            let Some(id) = datagram
                .payload
                .first_chunk()
                .and_then(|bytes| ConnectionId::from_bytes(*bytes))
            else {
                return;
            };
            Some(id)
        } else {
            None
        };
        let route_key = route.map_or(RouteKey::Address(from), RouteKey::Id);
        let slot = if let Some(&slot) = self.routes.get(&route_key) {
            slot
        } else {
            let EndpointSide::Server { establish } = &mut self.side else {
                return;
            };
            establish.unknown(now, &datagram, &mut self.establishing);
            self.apply_establishing(now, out);
            let Some(&slot) = self.routes.get(&route_key) else {
                return;
            };
            slot
        };
        let mut payload = datagram.payload;
        if route.is_some() {
            payload.advance(ConnectionId::LEN);
        }
        let peer = self.peers[slot]
            .as_mut()
            .expect("a slot that routes holds a peer");
        if peer
            .reset_token
            .as_ref()
            .is_some_and(|token| stateless_reset::matches(&payload, token))
        {
            peer.packet_session.reset();
            Self::schedule(peer, &mut self.timers, now);
            return;
        }
        let path = if from == peer.address {
            Path::Peer
        } else {
            Path::Candidate
        };
        let received = peer
            .packet_session
            .receive(now, payload, path, &mut self.transmits);
        self.opened |= peer.packet_session.has_inbox();
        // A peer routed by its ID whose newest packet comes from an address of its own is
        // checked there before its datagrams go to it.
        if path == Path::Candidate
            && peer.candidate != Some(from)
            && received == (Received::Read { largest: true })
            && let EndpointSide::Server { establish } = &mut self.side
            && let Some(check) = establish.path_check()
        {
            peer.candidate = Some(from);
            let data = check.challenge();
            peer.packet_session
                .start_challenge(now, data, &mut self.transmits);
        }
        Self::check_path(peer, now);
        Self::flush(peer, &mut self.transmits, out);
        Self::schedule(peer, &mut self.timers, now);
    }

    /// Hands the establishment's output on: its datagrams go out, each packet session it made takes
    /// a slot, and a failed connect ends the client's carrier.
    fn apply_establishing(&mut self, now: Instant, out: &mut Vec<Outbound>) {
        out.append(&mut self.establishing.outbound);
        for established in core::mem::take(&mut self.establishing.established) {
            self.open(now, established, out);
        }
        if let Some(reason) = self.establishing.failed.take()
            && self.is_client()
            && let Some(carrier) = self.own
        {
            self.news.push_back(News::Ended { carrier, reason });
        }
    }

    fn open(&mut self, now: Instant, established: Established, out: &mut Vec<Outbound>) {
        let Established {
            peer,
            local,
            protection,
            prefix,
            route,
            reset_token,
            binding,
            early,
        } = established;
        let slot = self.free.pop().unwrap_or_else(|| {
            self.peers.push(None);
            self.peers.len() - 1
        });
        let key = PeerKey {
            slot,
            id: self.next_id,
        };
        self.next_id += 1;
        let mut packet_session = PacketSession::new(protection, prefix, self.setup, now);
        // Each end's first packet tells its peer the packet session is open: a client's server
        // spawns its link, and a server's client stops sending its handshake's end.
        packet_session.ping(now, &mut self.transmits);
        let carrier = self.own.filter(|_| self.is_client());
        let mut peer = Peer {
            packet_session,
            key,
            reset_token,
            address: peer,
            local,
            candidate: None,
            route,
            carrier,
            carried: carrier.is_some(),
            mtu: 0,
            scheduled: None,
        };
        Self::flush(&peer, &mut self.transmits, out);
        Self::schedule(&mut peer, &mut self.timers, now);
        self.news.push_back(News::Linked {
            key,
            address: peer.address,
            binding,
        });
        let replaced = self.routes.insert(peer.route_key(), slot);
        debug_assert!(replaced.is_none(), "one packet session holds each route");
        self.peers[slot] = Some(peer);
        for datagram in early {
            self.deliver(now, datagram, out);
        }
    }

    /// Takes what the peer's path check came to: an answered candidate is its address now, and a
    /// silent one goes.
    fn check_path(peer: &mut Peer<C>, now: Instant) {
        match peer.packet_session.take_path_outcome() {
            Some(PathOutcome::Validated) => {
                if let Some(candidate) = peer.candidate.take() {
                    // Another port of the same host is the same path, as a NAT's new mapping
                    // (11-net-stack/packet-session.md, A path to another host starts its RTT
                    // and window again).
                    if candidate.ip() != peer.address.ip() {
                        peer.packet_session.restart_path(now);
                    }
                    peer.address = candidate;
                }
            }
            Some(PathOutcome::Failed) => peer.candidate = None,
            None => {}
        }
    }

    /// Moves a packet session's transmits to `out`, each to the address of its path.
    fn flush(peer: &Peer<C>, transmits: &mut Vec<Transmit>, out: &mut Vec<Outbound>) {
        for Transmit { path, datagram } in transmits.drain(..) {
            let to = match path {
                Path::Peer => peer.address,
                Path::Candidate => peer.candidate.unwrap_or(peer.address),
            };
            out.push(Outbound {
                to,
                from_ip: peer.local,
                datagram: datagram.freeze(),
            });
        }
    }

    /// Whether the host has work: news it has not taken, or a payload a packet session opened
    /// since it was last asked, which it then forgets. The IO thread wakes the host's frame on it.
    pub(crate) fn take_host_due(&mut self) -> bool {
        let opened = core::mem::replace(&mut self.opened, false);
        opened || !self.news.is_empty()
    }

    /// The oldest news the host has not taken.
    pub fn next_news(&mut self) -> Option<News<C>> {
        self.news.pop_front()
    }

    /// Records that `carrier` carries the packet session `key` names, whose datagrams the IO
    /// carries at most `mtu` bytes; the reason it ended, when it ended before its carry, for the
    /// host to unlink `carrier` by.
    pub fn carry(&mut self, key: PeerKey, carrier: C, mtu: usize) -> Option<UnlinkReason> {
        let Some(peer) = self.peer(key) else {
            return self.ended_uncarried.remove(&key);
        };
        peer.carrier = Some(carrier);
        peer.carried = true;
        peer.mtu = mtu;
        None
    }

    fn peer(&mut self, key: PeerKey) -> Option<&mut Peer<C>> {
        self.peers
            .get_mut(key.slot)
            .and_then(Option::as_mut)
            .filter(|peer| peer.key == key)
    }

    /// Each packet session a carrier carries, with its carrier.
    pub fn carried(&self) -> impl Iterator<Item = (PeerKey, C)> + '_ {
        self.peers
            .iter()
            .flatten()
            .filter_map(|peer| peer.carrier.map(|carrier| (peer.key, carrier)))
    }

    /// Hands the host's queues of packet session `key` what its packet session has for them, its
    /// datagrams at most the MTU its carry named.
    pub fn hand_over(&mut self, key: PeerKey, queues: &mut PacketSessionQueues) {
        let now = self.now();
        if let Some(peer) = self.peer(key) {
            debug_assert!(
                peer.carrier.is_some(),
                "a host hands over a packet session it carries"
            );
            peer.packet_session.hand_over(queues, peer.mtu, now);
        }
    }

    /// Takes what the host's queues of packet session `key` give, and appends what goes out to
    /// `out`.
    pub fn take_over(
        &mut self,
        key: PeerKey,
        queues: &mut PacketSessionQueues,
        out: &mut Vec<Outbound>,
    ) {
        let now = self.now();
        let Some(slot) = self.peers.get_mut(key.slot) else {
            return;
        };
        let Some(peer) = slot.as_mut().filter(|peer| peer.key == key) else {
            return;
        };
        peer.packet_session
            .take_over(queues, now, &mut self.transmits);
        Self::flush(peer, &mut self.transmits, out);
        Self::schedule(peer, &mut self.timers, now);
    }

    /// Closes packet session `key` with `code`, which then answers its peer for a while with no
    /// carrier: a link its own end closed has no loss to tell.
    pub(crate) fn close(&mut self, key: PeerKey, code: AppCode, out: &mut Vec<Outbound>) {
        let now = self.now();
        let Some(slot) = self.peers.get_mut(key.slot) else {
            return;
        };
        let Some(peer) = slot.as_mut().filter(|peer| peer.key == key) else {
            return;
        };
        peer.carrier = None;
        peer.packet_session.close(now, code, &mut self.transmits);
        Self::flush(peer, &mut self.transmits, out);
        Self::schedule(peer, &mut self.timers, now);
    }

    /// Ends every packet session as the IO failed: the host's own carrier learns it, a client's
    /// that still connects among them, then each other carrier of one, and one the host carries
    /// next; and the pass ends.
    pub(crate) fn fail(&mut self) {
        self.ended = true;
        // The IO that failed sends no establishment's last word.
        self.abandon();
        self.establishing.outbound.clear();
        self.free.clear();
        let reason = UnlinkReason::SocketFailed;
        if let Some(carrier) = self.own {
            self.news.push_back(News::Ended { carrier, reason });
        }
        for peer in self.peers.drain(..).flatten() {
            match peer.carrier {
                Some(carrier) if Some(carrier) != self.own => {
                    self.news.push_back(News::Ended { carrier, reason });
                }
                Some(_) => {}
                None if !peer.carried => {
                    self.ended_uncarried.insert(peer.key, reason);
                }
                None => {}
            }
        }
        self.routes.clear();
        self.timers.clear();
    }

    /// Closes every packet session with `AppCode::DROPPED`, takes no new one, and lets the pass
    /// end.
    pub fn close_all(&mut self, out: &mut Vec<Outbound>) {
        let now = self.now();
        self.ended = true;
        self.abandon();
        out.append(&mut self.establishing.outbound);
        for peer in self.peers.iter_mut().flatten() {
            peer.carrier = None;
            peer.packet_session
                .close(now, AppCode::DROPPED, &mut self.transmits);
            Self::flush(peer, &mut self.transmits, out);
            Self::schedule(peer, &mut self.timers, now);
        }
    }

    /// The earliest moment the pass has work: a packet session's timer, the establishment's, or a
    /// datagram the conditioner holds. A stale timer may come first, and then wakes a pass
    /// that finds nothing to do.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.timers
            .peek()
            .map(|Reverse(timer)| timer.at)
            .into_iter()
            .chain(self.side.establish_ref().next_deadline())
            .chain(
                self.conditioner
                    .as_ref()
                    .and_then(LinkConditioner::next_due),
            )
            .min()
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use crate::carrier::Carrier;
    use crate::endpoint_core::EndpointCore;
    use crate::packet_session::internals::PacketSessionCounts;

    impl<C: Carrier> EndpointCore<C> {
        /// The counts of the packet session that `carrier` carries.
        pub fn packet_session_counts(&self, carrier: C) -> Option<PacketSessionCounts> {
            self.peers
                .iter()
                .flatten()
                .find(|peer| peer.carrier == Some(carrier))
                .map(|peer| peer.packet_session.counts())
        }
    }
}

#[cfg(test)]
mod tests;
