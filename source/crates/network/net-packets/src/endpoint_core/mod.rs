//! An endpoint's packet sessions and its establishment, which its pass drives with the IO's
//! datagrams and its timers, and which the frame reads and feeds through each link's queues.

pub(crate) mod host;

use core::cmp::Reverse;
use core::net::{IpAddr, SocketAddr};
use core::num::NonZeroUsize;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use bytes::Buf;
use campfire_common::ChannelBinding;
use campfire_net_core::Instant;
use campfire_net_emulator::LinkConditioner;
use campfire_net_payload::{AppCode, UnlinkReason};
use campfire_vitals::SampleWindow;

use crate::carrier::Carrier;
use crate::connection_id::ConnectionId;
use crate::datagram_io::{Datagram, Outbound};
use crate::endpoint_core::host::{Host, OpenedSession};
use crate::endpoint_pieces::EndpointSide;
use crate::endpoint_vitals::{EndpointSection, EndpointVitals};
use crate::establish::{Established, Establishing, ReadCost};
use crate::established_route::EstablishedRoute;
use crate::header::IO_BIT;
use crate::packet_session::{PacketSession, PathOutcome, Received};
use crate::packet_session_setup::PacketSessionSetup;
use crate::packet_session_vitals::PacketSessionSection;
use crate::stateless_reset;
use crate::transmit::{Path, Transmit};

/// A packet session's slot in its endpoint's table, and its id, which no later packet session in
/// the slot shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerKey {
    slot: usize,
    id: u64,
}

/// A packet session's entry in its endpoint's timers: when its pass polls it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct PollTimer {
    at: Instant,
    key: PeerKey,
}

/// What the pass tells the endpoint's host, which the frame's first step reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum News<C> {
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

/// The slot of each packet session by what routes its datagrams, fixed as its endpoint is made:
/// the connection ID each starts with, on a server whose establishment checks a peer's new path,
/// or else the address it came from (11-net-stack/packet-session.md, A pass touches only the
/// packet sessions that need it).
#[derive(Debug)]
enum PeerRoutes {
    ById(BTreeMap<ConnectionId, usize>),
    ByAddress(BTreeMap<SocketAddr, usize>),
}

/// Where a datagram routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Routed {
    To(usize),
    /// To no packet session the endpoint holds, which a server's establishment may take new.
    Unknown,
    /// Nowhere: it is shorter than the connection ID its route is.
    Unread,
}

impl PeerRoutes {
    /// Routes the packet session an establishment made with the peer at `address`, routed by
    /// `route`, to `slot`. An establishment gives an ID route where it checks paths, and only
    /// there, as the endpoint's routes were made for it.
    fn insert(&mut self, route: &EstablishedRoute, address: SocketAddr, slot: usize) {
        let replaced = match (self, route) {
            (Self::ById(slots), EstablishedRoute::ById(id)) => slots.insert(*id, slot),
            (
                Self::ByAddress(slots),
                EstablishedRoute::Client { .. } | EstablishedRoute::ByAddress,
            ) => slots.insert(address, slot),
            (routes, route) => {
                panic!("an endpoint routing {routes:?} takes a packet session routed {route:?}")
            }
        };
        debug_assert!(replaced.is_none(), "one packet session holds each route");
    }

    fn find(&self, datagram: &Datagram) -> Routed {
        let slot = match self {
            Self::ById(slots) => {
                let Some(id) = datagram
                    .payload
                    .first_chunk()
                    .and_then(|bytes| ConnectionId::from_bytes(*bytes))
                else {
                    return Routed::Unread;
                };
                slots.get(&id)
            }
            Self::ByAddress(slots) => slots.get(&datagram.from),
        };
        slot.map_or(Routed::Unknown, |&slot| Routed::To(slot))
    }

    /// The bytes of its route that start each datagram, before what its packet session reads.
    const fn prefix_len(&self) -> usize {
        match self {
            Self::ById(_) => ConnectionId::LEN,
            Self::ByAddress(_) => 0,
        }
    }

    /// Forgets the route to `slot`, by `route` or by `address`, unless it leads to another slot
    /// by now, as an address does once its peer opened a new packet session from it.
    fn remove(&mut self, route: &EstablishedRoute, address: SocketAddr, slot: usize) {
        match (self, route) {
            (Self::ById(slots), EstablishedRoute::ById(id)) => {
                if slots.get(id) == Some(&slot) {
                    slots.remove(id);
                }
            }
            (Self::ByAddress(slots), _) => {
                if slots.get(&address) == Some(&slot) {
                    slots.remove(&address);
                }
            }
            (Self::ById(_), EstablishedRoute::Client { .. } | EstablishedRoute::ByAddress) => {
                unreachable!("an endpoint routing by ID took only packet sessions routed by ID")
            }
        }
    }

    fn clear(&mut self) {
        match self {
            Self::ById(slots) => slots.clear(),
            Self::ByAddress(slots) => slots.clear(),
        }
    }
}

/// Who carries a packet session for the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carry<C> {
    /// No one yet: the host has not heard that it opened, and its end before then keeps its
    /// reason for the carry.
    Pending,
    Carried(C),
    /// No one any more: the host closed it, or heard its end, and no end is left to tell.
    Released,
}

/// How far a carried packet session that ended holding payloads its host had not taken is from
/// telling its end (11-net-stack/packet-session.md, An end is told after what was opened before
/// it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EndWait {
    /// It has not ended, or ended holding none.
    No,
    /// The host takes what it opened at its next frame's start,
    Opened,
    /// and hears its end at the start of the frame after that one.
    End,
}

#[derive(Debug)]
struct Peer<C> {
    packet_session: PacketSession,
    key: PeerKey,
    address: SocketAddr,
    /// The address the host last heard: the one the packet session opened at, then each that
    /// `Host::moved` told.
    told: SocketAddr,
    /// The local address the peer's datagrams came to, which the packet session's leave from.
    local: Option<IpAddr>,
    /// A new address the peer's packets came from, which its packet session checks.
    candidate: Option<SocketAddr>,
    /// How its datagrams route; on a client, the token of the server's stateless reset, which
    /// ends the packet session with no packet it opens.
    route: EstablishedRoute,
    carry: Carry<C>,
    end_wait: EndWait,
    /// The largest datagram the IO carries to the peer, read as the packet session opened: a
    /// peer's MTU holds for its packet session's life.
    mtu: NonZeroUsize,
    /// When the packet session's entry in the timers is due, at or before its next deadline; none
    /// while the pass runs it. An entry of another time is stale.
    scheduled: Option<Instant>,
}

impl<C: Carrier> Peer<C> {
    /// Whether its packet session ended and the pass has yet to tell it: to its host's news, or
    /// to the reason an uncarried one keeps for its carry.
    fn end_untold(&self) -> bool {
        let untold = match self.carry {
            Carry::Carried(_) => self.end_wait == EndWait::No,
            Carry::Pending => true,
            Carry::Released => false,
        };
        untold && self.packet_session.ended().is_some()
    }

    /// Whether its packet session is over and its end waits for its host's frames alone, so no
    /// timer of the pass moves it.
    fn waits_for_frame(&self) -> bool {
        matches!(self.carry, Carry::Carried(_))
            && self.end_wait != EndWait::No
            && self.packet_session.is_over()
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

/// What a hold left: for its pass's next, the datagrams it took and did not route, and whether a
/// packet session it did not poll, or a datagram its conditioner holds, is due; and whether it
/// left the host work.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HoldRest {
    pub(crate) datagrams: usize,
    pub(crate) due: bool,
    /// The host has news it has not taken, or a packet session opened a payload since the last
    /// hold (11-net-stack/packet-session.md, The IO thread wakes the frame).
    pub(crate) host_due: bool,
}

impl HoldRest {
    pub(crate) const fn is_empty(self) -> bool {
        self.datagrams == 0 && !self.due
    }
}

/// An endpoint's packet sessions and its establishment, which a host drives through an
/// `EndpointRuntime`, and whose packet sessions each carrier `C` of the host carries
/// (11-net-stack/packet-session.md, The endpoint core names each packet session by its carrier).
/// It keeps no clock: each entry takes its moment (11-net-stack/packet-session.md, The endpoint
/// core takes `now`).
#[derive(Debug)]
pub(crate) struct EndpointCore<C> {
    setup: PacketSessionSetup,
    side: EndpointSide,
    routes: PeerRoutes,
    /// The host's own carrier, its endpoint's, which the start gives: a client's carries its packet
    /// session, and either learns that the IO failed.
    own: Option<C>,
    /// The reason each packet session ended that ended before the host carried it, which the carry
    /// gives the host, so the link it made for it unlinks.
    ended_uncarried: BTreeMap<PeerKey, UnlinkReason>,
    peers: Vec<Option<Peer<C>>>,
    /// The empty slots of `peers`, which a new packet session takes before the vector grows.
    free: Vec<usize>,
    /// Each packet session's next deadline, so a pass polls only the packet sessions that are due.
    timers: BinaryHeap<Reverse<PollTimer>>,
    next_id: u64,
    /// What the host has not taken, at most two for each packet session, its open and its end.
    news: VecDeque<News<C>>,
    /// The datagrams the frame's steps and each hold sealed, which the pass sends: at most what
    /// the packet sessions' windows admit in a frame, and a control packet of each
    /// (11-net-stack/packet-session.md, The pass owns the IO).
    outbound: Vec<Outbound>,
    /// The model the endpoint applies to each datagram the IO gives, before the packet sessions see
    /// it.
    conditioner: Option<LinkConditioner<Datagram>>,
    /// The datagrams a hold took and left for the next, as it ended at a handshake's start.
    backlog: VecDeque<Datagram>,
    establishing: Establishing,
    transmits: Vec<Transmit>,
    /// The latest moment an entry named. Each entry runs at no earlier a moment, as the frame's
    /// thread and the pass's each read their own, and a drop, which reads none, closes at it.
    latest: Instant,
    /// Whether the endpoint dropped: its pass ends once its closes went.
    ended: bool,
    /// Whether a packet session opened a payload since the IO thread last asked.
    opened: bool,
    /// What the IO thread sleeps to, as it read it under the lock.
    sleeps_to: SleepsTo,
    pub(crate) vitals: EndpointVitals,
}

/// The vitals of a packet session its host carries, by the carrier that carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarriedSession<C> {
    pub carrier: C,
    pub section: PacketSessionSection,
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
        let checks_paths = match &mut side {
            EndpointSide::Server { establish } => establish.path_check().is_some(),
            EndpointSide::Client { .. } => false,
        };
        let routes = if checks_paths {
            PeerRoutes::ById(BTreeMap::new())
        } else {
            PeerRoutes::ByAddress(BTreeMap::new())
        };
        Self {
            setup,
            side,
            routes,
            own: None,
            ended_uncarried: BTreeMap::new(),
            peers: Vec::new(),
            free: Vec::new(),
            timers: BinaryHeap::new(),
            next_id: 0,
            news: VecDeque::new(),
            outbound: Vec::new(),
            conditioner,
            backlog: VecDeque::new(),
            establishing: Establishing::default(),
            transmits: Vec::new(),
            latest: Instant::ZERO,
            ended: false,
            opened: false,
            sleeps_to: SleepsTo::Unknown,
            vitals: EndpointVitals::default(),
        }
    }

    /// The deadline the IO thread sleeps to from now, which it records under the lock.
    pub(crate) fn arm(&mut self) -> Option<Instant> {
        let next = self.next_deadline();
        self.sleeps_to = next.map_or(SleepsTo::Idle, SleepsTo::Deadline);
        next
    }

    /// Whether the frame's work needs the pass awake: it sealed datagrams for it to send, ended
    /// the endpoint, or left it a deadline earlier than the one the thread sleeps to, as quinn's
    /// driver moves its timer only when `poll_timeout` changes (11-net-stack/packet-session.md,
    /// The IO thread wakes only for a send or a deadline it does not know).
    pub(crate) fn is_wake_due(&self) -> bool {
        if self.ended || !self.outbound.is_empty() {
            return true;
        }
        match (self.sleeps_to, self.next_deadline()) {
            (SleepsTo::Unknown, _) => true,
            (SleepsTo::Deadline(armed), Some(next)) => next < armed,
            (SleepsTo::Idle, next) => next.is_some(),
            (SleepsTo::Deadline(_), None) => false,
        }
    }

    pub(crate) const fn is_ended(&self) -> bool {
        self.ended
    }

    pub(crate) const fn is_client(&self) -> bool {
        matches!(self.side, EndpointSide::Client { .. })
    }

    /// The moment an entry that named `now` runs at: no earlier than the last.
    fn at(&mut self, now: Instant) -> Instant {
        self.latest = self.latest.max(now);
        self.latest
    }

    /// Starts the endpoint at `now`: a client connects to its server, its packet session the
    /// host's to carry as `carrier` learns a failed connect, and a server accepts. What its
    /// establishment made opens at the next pass, which knows the IO's MTU.
    pub(crate) fn start(&mut self, now: Instant, carrier: C) {
        let now = self.at(now);
        self.own = Some(carrier);
        match &mut self.side {
            EndpointSide::Client { server, establish } => {
                // A client that connects again drops its last packet session, closing or not, and
                // one its last connect made that no pass opened: the new one's datagrams come
                // from the same address. What the host has not heard of the last connect goes
                // with it, as its carrier is the new one's.
                self.free.clear();
                for peer in self.peers.drain(..).flatten() {
                    establish.ended(&peer.route);
                }
                for established in self.establishing.established.drain(..) {
                    establish.ended(&established.route);
                }
                self.establishing.failed = None;
                self.news.clear();
                self.ended_uncarried.clear();
                self.routes.clear();
                self.timers.clear();
                establish.connect(now, *server, &mut self.establishing);
            }
            EndpointSide::Server { establish } => establish.accept(),
        }
        self.outbound.append(&mut self.establishing.outbound);
    }

    /// Stops the endpoint at `now` as its entity unlinks: its establishment abandons what it has
    /// under way, and each packet session the host has not heard of closes with `code`, its news
    /// gone, so nothing links after the unlink (11-net-stack/connection.md, An unlink abandons an
    /// establishment, by a trait method with no default).
    pub(crate) fn stop(&mut self, now: Instant, code: AppCode) {
        let now = self.at(now);
        self.abandon();
        self.outbound.append(&mut self.establishing.outbound);
        let news = self.news.len();
        for _ in 0..news {
            match self.news.pop_front() {
                // No carry comes for it, so its end keeps no reason for one.
                Some(News::Linked { key, .. }) => self.close(now, key, code),
                Some(ended @ News::Ended { .. }) => self.news.push_back(ended),
                None => unreachable!("the news held as many"),
            }
        }
    }

    /// Has the establishment abandon what it has under way, its last words left in
    /// `establishing.outbound`; what it made that no pass opened goes with it.
    fn abandon(&mut self) {
        let establish = self.side.establish();
        for established in self.establishing.established.drain(..) {
            establish.ended(&established.route);
        }
        self.establishing.failed = None;
        establish.abandon(&mut self.establishing);
        debug_assert!(
            self.establishing.established.is_empty(),
            "an abandoned establishment establishes nothing"
        );
        debug_assert!(
            self.establishing.failed.is_none(),
            "an abandoned establishment fails nothing"
        );
    }

    /// Takes the datagrams the IO gave, `datagrams`, at `now`, for the holds' passes to route:
    /// through the conditioner, where the endpoint has one.
    pub(crate) fn intake(&mut self, now: Instant, datagrams: &mut Vec<Datagram>) {
        let now = self.at(now);
        self.vitals.received(datagrams);
        if let Some(conditioner) = &mut self.conditioner {
            for datagram in datagrams.drain(..) {
                let bytes = datagram.payload.len();
                conditioner.condition_packet(datagram, bytes, now);
            }
        } else {
            self.backlog.extend(datagrams.drain(..));
        }
    }

    /// One hold's pass at `now`: the datagrams it holds, in order up to a handshake's start, then
    /// the packet sessions due, at most a batch of them together. What it and the frame's steps
    /// since the last hold sealed is appended to `out`, and what it did not reach waits for the
    /// pass's next hold. A packet session that opens reads its MTU from `mtu`, the IO's
    /// (11-net-stack/packet-session.md, A hold starts at most one handshake;
    /// 11-net-stack/packet-session.md, A pass opens a bounded batch under each hold of the lock).
    pub(crate) fn pass(
        &mut self,
        now: Instant,
        mtu: &dyn Fn(SocketAddr) -> NonZeroUsize,
        out: &mut Vec<Outbound>,
    ) -> HoldRest {
        let now = self.at(now);
        let mut room = HOLD_BATCH - DUE_SHARE;
        // The conditioner gives the backlog no more than a hold routes; what it holds due waits
        // for the pass's next hold.
        if let Some(conditioner) = &mut self.conditioner {
            for _ in self.backlog.len()..room {
                let Some(datagram) = conditioner.pop_packet(now) else {
                    break;
                };
                self.backlog.push_back(datagram);
            }
        }
        while room > 0
            && let Some(datagram) = self.backlog.pop_front()
        {
            room -= 1;
            if self.route(now, datagram, mtu) == ReadCost::Handshake {
                room = 0;
            }
        }
        self.side.establish().poll(now, &mut self.establishing);
        self.apply_establishing(now, mtu);
        self.poll_due(now, room + DUE_SHARE);
        debug_assert!(
            self.peers
                .iter()
                .flatten()
                .all(|peer| peer.waits_for_frame()
                    || peer.scheduled.is_some_and(|at| peer
                        .packet_session
                        .next_deadline()
                        .is_none_or(|due| at <= due))),
            "each packet session's timer is due at or before its next deadline, but one whose \
             end waits for its host's frame"
        );
        self.take_outbound(out);
        HoldRest {
            datagrams: self.backlog.len(),
            due: self
                .timers
                .peek()
                .is_some_and(|&Reverse(timer)| timer.at <= now)
                || self
                    .conditioner
                    .as_ref()
                    .and_then(LinkConditioner::next_due)
                    .is_some_and(|at| at <= now),
            host_due: core::mem::take(&mut self.opened) || !self.news.is_empty(),
        }
    }

    /// Polls the packet sessions due at `now` in the order of their deadlines, at most `room` of
    /// their timers. A poll leaves a packet session's next deadline after `now`, or ends it, so
    /// a pass polls each once.
    fn poll_due(&mut self, now: Instant, room: usize) {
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
            Self::flush(peer, &mut self.transmits, &mut self.outbound);
            if let Some(reason) = peer.packet_session.ended() {
                match peer.carry {
                    // What it opened and its host has not taken goes first, at the frame's
                    // start, and its end follows a frame later.
                    Carry::Carried(_) if peer.packet_session.has_inbox() => {
                        if peer.end_wait == EndWait::No {
                            peer.end_wait = EndWait::Opened;
                        }
                    }
                    Carry::Carried(_) if peer.end_wait != EndWait::No => {}
                    Carry::Carried(carrier) => {
                        self.news.push_back(News::Ended { carrier, reason });
                        peer.carry = Carry::Released;
                    }
                    Carry::Pending => {
                        self.ended_uncarried.insert(key, reason);
                        peer.carry = Carry::Released;
                    }
                    Carry::Released => {}
                }
                // It stays while its host has yet to hear its end, and while it drains, routed,
                // so its peer's repeats of the close find it.
                if peer.carry == Carry::Released && peer.packet_session.is_over() {
                    self.side.establish().ended(&peer.route);
                    self.routes.remove(&peer.route, peer.address, key.slot);
                    *slot = None;
                    self.free.push(key.slot);
                } else if !peer.waits_for_frame() {
                    Self::schedule(peer, &mut self.timers, now);
                }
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
        // An end its host has yet to hear of is due at once, though its packet session drains
        // on for a while.
        let deadline = peer.packet_session.next_deadline();
        let due = deadline.filter(|_| !peer.end_untold()).unwrap_or(now);
        if peer.scheduled.is_none_or(|at| due < at) {
            peer.scheduled = Some(due);
            timers.push(Reverse(PollTimer {
                at: due,
                key: peer.key,
            }));
        }
    }

    /// Hands `datagram` to the establishment or to its packet session: what the read cost.
    fn route(
        &mut self,
        now: Instant,
        datagram: Datagram,
        mtu: &dyn Fn(SocketAddr) -> NonZeroUsize,
    ) -> ReadCost {
        let Some(&first) = datagram.payload.first() else {
            return ReadCost::Light;
        };
        if first & IO_BIT != 0 {
            let cost = self
                .side
                .establish()
                .receive(now, datagram, &mut self.establishing);
            self.apply_establishing(now, mtu);
            return cost;
        }
        self.deliver(now, datagram, mtu);
        ReadCost::Light
    }

    /// Hands a packet session's `datagram` to the packet session its route names, or one that a
    /// server takes new.
    fn deliver(
        &mut self,
        now: Instant,
        datagram: Datagram,
        mtu: &dyn Fn(SocketAddr) -> NonZeroUsize,
    ) {
        let mut routed = self.routes.find(&datagram);
        // A packet session that ended, and drains, gives way to its peer's next one from the
        // same address: the opening packet is an unknown peer's again, which no repeat of the
        // old one's close is.
        if let Routed::To(slot) = routed
            && matches!(self.routes, PeerRoutes::ByAddress(_))
            && PacketSession::opens(&datagram.payload)
            && self.peers[slot]
                .as_ref()
                .is_some_and(|peer| peer.packet_session.ended().is_some())
        {
            self.give_way(now, slot);
            routed = Routed::Unknown;
        }
        let slot = match routed {
            Routed::To(slot) => slot,
            Routed::Unread => return,
            Routed::Unknown => {
                let EndpointSide::Server { establish } = &mut self.side else {
                    return;
                };
                establish.unknown(now, &datagram, &mut self.establishing);
                self.apply_establishing(now, mtu);
                let Routed::To(slot) = self.routes.find(&datagram) else {
                    return;
                };
                slot
            }
        };
        let from = datagram.from;
        let mut payload = datagram.payload;
        payload.advance(self.routes.prefix_len());
        let peer = self.peers[slot]
            .as_mut()
            .expect("a slot that routes holds a peer");
        if (peer.route.reset_token()).is_some_and(|token| stateless_reset::matches(&payload, token))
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
        Self::flush(peer, &mut self.transmits, &mut self.outbound);
        Self::schedule(peer, &mut self.timers, now);
    }

    /// Takes the route of the ended packet session in `slot` from it, and ends its drain: it
    /// goes at once when its host heard its end, and else as its host does.
    fn give_way(&mut self, now: Instant, slot: usize) {
        let held = &mut self.peers[slot];
        let peer = held.as_mut().expect("a slot that routes holds a peer");
        peer.packet_session.end_drain();
        self.routes.remove(&peer.route, peer.address, slot);
        if peer.carry == Carry::Released {
            self.side.establish().ended(&peer.route);
            *held = None;
            self.free.push(slot);
        } else if !peer.waits_for_frame() {
            Self::schedule(peer, &mut self.timers, now);
        }
    }

    /// Hands the establishment's output on: its datagrams go out, each packet session it made takes
    /// a slot, and a failed connect ends the client's carrier.
    fn apply_establishing(&mut self, now: Instant, mtu: &dyn Fn(SocketAddr) -> NonZeroUsize) {
        self.outbound.append(&mut self.establishing.outbound);
        for established in core::mem::take(&mut self.establishing.established) {
            self.open(now, established, mtu);
        }
        if let Some(reason) = self.establishing.failed.take()
            && self.is_client()
            && let Some(carrier) = self.own
        {
            self.news.push_back(News::Ended { carrier, reason });
        }
    }

    fn open(
        &mut self,
        now: Instant,
        established: Established,
        mtu: &dyn Fn(SocketAddr) -> NonZeroUsize,
    ) {
        let Established {
            peer: address,
            local,
            protection,
            route,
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
        let mut packet_session = PacketSession::new(protection, route.prefix(), self.setup, now);
        // Each end's first packet tells its peer the packet session is open: a client's server
        // spawns its link, and a server's client stops sending its handshake's end.
        packet_session.ping(now, &mut self.transmits);
        self.routes.insert(&route, address, slot);
        let mut peer = Peer {
            packet_session,
            key,
            address,
            told: address,
            local,
            candidate: None,
            route,
            carry: Carry::Pending,
            end_wait: EndWait::No,
            mtu: mtu(address),
            scheduled: None,
        };
        Self::flush(&peer, &mut self.transmits, &mut self.outbound);
        Self::schedule(&mut peer, &mut self.timers, now);
        self.news.push_back(News::Linked {
            key,
            address,
            binding,
        });
        self.peers[slot] = Some(peer);
        for datagram in early {
            self.deliver(now, datagram, mtu);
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

    fn peer(&mut self, key: PeerKey) -> Option<&mut Peer<C>> {
        self.peers
            .get_mut(key.slot)
            .and_then(Option::as_mut)
            .filter(|peer| peer.key == key)
    }

    /// The frame's first step at `now`: the host hears each carried peer's move since its last
    /// frame, each packet session a carrier carries hands the host's queues of it what it has, and
    /// the host hears the news, each open of which it carries.
    pub(crate) fn frame_start(&mut self, now: Instant, host: &mut impl Host<C>) {
        let now = self.at(now);
        for peer in self.peers.iter_mut().flatten() {
            let Carry::Carried(carrier) = peer.carry else {
                continue;
            };
            if peer.end_wait == EndWait::End {
                let reason = peer.packet_session.ended();
                let reason = reason.expect("a packet session whose end waits ended");
                self.news.push_back(News::Ended { carrier, reason });
                peer.carry = Carry::Released;
                Self::schedule(peer, &mut self.timers, now);
                continue;
            }
            if peer.told != peer.address {
                peer.told = peer.address;
                host.moved(carrier, peer.address);
            }
            if let Some(queues) = host.queues(carrier) {
                peer.packet_session.hand_over(queues, peer.mtu.get(), now);
            }
            if peer.end_wait == EndWait::Opened {
                peer.end_wait = EndWait::End;
            }
        }
        while let Some(news) = self.news.pop_front() {
            match news {
                News::Linked {
                    key,
                    address,
                    binding,
                } => host.linked(OpenedSession {
                    core: self,
                    now,
                    key,
                    address,
                    binding,
                }),
                News::Ended { carrier, reason } => host.ended(carrier, reason),
            }
        }
    }

    /// The frame's last step at `now`: each packet session a carrier carries takes what the
    /// host's queues of it give, and seals what goes out for the pass to send.
    pub(crate) fn frame_end(&mut self, now: Instant, host: &mut impl Host<C>) {
        let now = self.at(now);
        for peer in self.peers.iter_mut().flatten() {
            if let Carry::Carried(carrier) = peer.carry
                && let Some(queues) = host.queues(carrier)
            {
                peer.packet_session
                    .take_over(queues, now, &mut self.transmits);
                Self::flush(peer, &mut self.transmits, &mut self.outbound);
                Self::schedule(peer, &mut self.timers, now);
            }
        }
    }

    /// Closes packet session `key` with `code` at `now`, which then answers its peer for a while
    /// with no carrier: a link its own end closed has no loss to tell.
    pub(crate) fn close(&mut self, now: Instant, key: PeerKey, code: AppCode) {
        let now = self.at(now);
        let Some(slot) = self.peers.get_mut(key.slot) else {
            return;
        };
        let Some(peer) = slot.as_mut().filter(|peer| peer.key == key) else {
            return;
        };
        peer.carry = Carry::Released;
        peer.packet_session.close(now, code, &mut self.transmits);
        Self::flush(peer, &mut self.transmits, &mut self.outbound);
        Self::schedule(peer, &mut self.timers, now);
    }

    /// Ends every packet session as the IO failed: the host's own carrier learns it, a client's
    /// that still connects among them, then each other carrier of one, and a server's that the
    /// host carries next; and the pass ends.
    pub(crate) fn fail(&mut self) {
        self.ended = true;
        // The IO that failed sends nothing more, an establishment's last word among it.
        self.abandon();
        self.establishing.outbound.clear();
        self.outbound.clear();
        self.free.clear();
        let reason = UnlinkReason::SocketFailed;
        // The own carrier learns it once: a frame's pass over a failed IO fails again each
        // frame, until a start names the carrier again.
        let own = self.own.take();
        if let Some(carrier) = own {
            self.news.push_back(News::Ended { carrier, reason });
        }
        // A client's one packet session is its own carrier's, which the line above told.
        let client = self.is_client();
        for peer in self.peers.drain(..).flatten() {
            match peer.carry {
                Carry::Carried(carrier) if Some(carrier) != own => {
                    self.news.push_back(News::Ended { carrier, reason });
                }
                Carry::Pending if !client => {
                    self.ended_uncarried.insert(peer.key, reason);
                }
                Carry::Carried(_) | Carry::Pending | Carry::Released => {}
            }
        }
        self.routes.clear();
        self.timers.clear();
    }

    /// Closes every packet session with `AppCode::DROPPED` at the latest moment an entry named,
    /// as the endpoint drops, takes no new one, and lets the pass end once it sent the closes.
    pub(crate) fn close_all(&mut self) {
        let now = self.latest;
        self.ended = true;
        self.abandon();
        self.outbound.append(&mut self.establishing.outbound);
        for peer in self.peers.iter_mut().flatten() {
            peer.carry = Carry::Released;
            peer.packet_session
                .close(now, AppCode::DROPPED, &mut self.transmits);
            Self::flush(peer, &mut self.transmits, &mut self.outbound);
            Self::schedule(peer, &mut self.timers, now);
        }
    }

    /// Moves what the frame's steps sealed since the last hold to `out`, for a pass that ends to
    /// send.
    pub(crate) fn take_outbound(&mut self, out: &mut Vec<Outbound>) {
        self.vitals.sent(&self.outbound);
        out.append(&mut self.outbound);
    }

    /// The endpoint's vitals in `window`, and those of each packet session its host carries into
    /// `carried`, which it empties first.
    pub(crate) fn take_vitals(
        &mut self,
        window: SampleWindow,
        carried: &mut Vec<CarriedSession<C>>,
    ) -> EndpointSection {
        carried.clear();
        for peer in self.peers.iter_mut().flatten() {
            if let Carry::Carried(carrier) = peer.carry {
                carried.push(CarriedSession {
                    carrier,
                    section: peer.packet_session.take_vitals(window),
                });
            }
        }
        self.vitals.take(window)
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
    use crate::endpoint_core::{Carry, EndpointCore};
    use crate::packet_session_vitals::PacketSessionSection;

    impl<C: Carrier> EndpointCore<C> {
        /// The vitals since it opened of the packet session that `carrier` carries.
        pub(crate) fn packet_session_lifetime(
            &mut self,
            carrier: C,
        ) -> Option<PacketSessionSection> {
            self.peers
                .iter_mut()
                .flatten()
                .find(|peer| peer.carry == Carry::Carried(carrier))
                .map(|peer| peer.packet_session.lifetime_vitals())
        }
    }
}

#[cfg(test)]
mod tests;
