# Review: networking

Scope: the 24 crates of `source/crates/network` and `source/crates/test/net-harness`, about 92,000 lines, with
their callers in `source/crates/apps`, `source/crates/session` and `source/checks/lan-check` read to judge the API.
No code was changed. Paths are relative to `source/crates/network/` unless they begin with `source/` or `docs/`;
a dependency's file is named from `$CARGO_HOME/registry/src/<index>/`.

How to read the marks. **Bug, verified**: the trigger and the wrong result were traced and the lines re-read for
this document. **Bug**: traced by the review, the lines not re-read. **(suspected)**: the defect was read, its
trigger or its effect was not established; the item's first step is the test that shows it. Costs marked
"estimated" are computed from the code, not measured; no bench was run.

The scope's tests ran once: 965 pass. Eighteen of `net-harness`'s 61 tests run past the 1 s bound (2.35 s the
slowest, 48.9 s the binary); no test of any other crate does.

# Part 1: Proposal

## Root causes

**1. A lifecycle is held as flags, options and parallel maps, where it is one sum type.** A server link's seat is
seven components and two table entries; the server's phase a Bevy state and fourteen optional resources; a
handshake's keys, token and timer options beside its phase enum; the rollback check ten fields across three
resources; an endpoint's peer three fields that must agree, its routing mode stated three times; the stepper's
server an `App::new()` and `Entity::PLACEHOLDER`; a PCP mapping's nonce a field of a value a failed renewal drops.
Each admits states no code means, and each transition must know the whole set: that is how a client that
disconnects while linking ends connected, how a refused link keeps `Offered`, how a renewal loses its nonce.
Removed by: `Seat`, `ServerSession`, `ServerPhase` / `ClientPhase` with their data, `RollbackCheck`, `Carry`,
`Routes`, `ServerSlot`, `Mapper`, `LocallyPredicted`, `RuleWork`, `Current`. Canonical form: the project's own
`JoinState.step` on the client, one enum whose variants own their data and whose transitions replace it; rustls's
handshake, one state type a step (`rustls-0.23.48/src/server/hs.rs`).

**2. A bound or a rule lives in a comment, a `debug_assert!` or a careful caller, not in a type.** The receive
budget is charged by four scattered callers, one of which charges nothing, so a peer holds 19 MB on a 1 MiB budget;
a packet is refused after its prefix was applied; the send budget counts no entry; a frame's 64-packet window binds
the receiver and not the sender; setups are public fields that spin a thread or panic frames later; `Rollback` is a
public tuple struct that can shift the timeline forward; `MatchClock` is deserialized unchecked and aborts the
client; Replicon's 32 scopes are spent to the last with no count anywhere; `VarInt`, `NetTick` and `LinkModel`
check in debug builds or not at all. Removed by: a `Charge` only the budget makes and a packet admitted whole;
checked constructors that are the one way in (`PacketSessionSetup::new`, `SyncSetup::new`, `Rollback::within`,
`MatchClock::new`, `VarInt: TryFrom<u64>`, `Probability`); a handled end for each bound; a test of the built server
for the scope count. Canonical form: the project's Direction, "What can be forgotten is a type or a trait method
with no default"; quinn's `VarInt::from_u64(x) -> Result<Self, VarIntBoundsExceeded>`.

**3. Recovery, time sync and the port mapper were taken from their sources a call at a time, without the event the
source works on or the conditions this project adds.** `NewReno::on_acked` decides "window-limited" from the bytes
in flight as they fall inside one ACK, which quinn keeps as a fact of the last send (RFC 9002 §7.8 names the condition, not when it is read); one RTT and one window serve
a session whatever its path; the remote timeline is lightyear's EMA, which has no pause to expose that it never
steps; the interpolation objective has no latency term; a PCP renewal ignores the nonce and the epoch the RFC
builds on. The tests drive each piece the same way, one packet or one sample a call. Removed by: `NewReno::set_app_limited` and
`PathState`; an estimate that steps past a threshold and gives its consumers the present and the newest data
apart; `PortMapper.nonce` and `Mapping.epoch`. Canonical form: RFC 9002 §7 and Appendix B.5, RFC 9000 §9.4,
RFC 5905 §11.2.3 (step or slew), RFC 6887 §11.3 and §14.1.3.

**4. What a call or a thread needs from outside is stored in the shared object and set late; one truth has several
writers.** The endpoint core holds a clock eight call sites set; the host's wake is a `OnceLock` filled on the line
before its reader starts; `DatagramIo` is `&self` for a value one thread drives, so the socket holds three mutexes
and two threads' sends wait on one; the port mapper threads a stop flag through eleven signatures; a message
crosses three queues, one of them a type's own; the sim tick has three sources, `Time<Virtual>`'s speed and `max_delta` two writers each, the
protocol check two records, the fragment size a cache beside its source. Removed by: every `EndpointCore` entry
takes `now`; the pass owns its IO and `run` its wake; `Turn`; one send route; `MatchClock` the one source of the sim
tick, `frame_most` of the frame's bound, `Transport.check` of the gate. Canonical form: quinn-proto, whose
`Endpoint::handle(&mut self, now: Instant, ..)` holds no clock; quinn-udp, whose `recv` takes its caller's buffers.

**5. Siblings were written one at a time, and the copies parted.** The client and the server each check a finished
handshake, and only the server checks the cipher suite; each drives its side of a link's lifecycle, and only the
server lets the frame's packets leave before it unlinks; the test stack is declared a second time by seven
fixtures, one of which lacks a plugin production adds; the door exists three times, a match's begin three times,
the endpoint's frame steps twice, the rule registries' mechanics twice and a third time in prediction; some queries
over replicated entities allow `Disabled` and others forget; `add_filter` repeats observers Replicon has since
grown. Removed by: one `secure_establishment::seal`, `HandshakeTransport`, `ConnectionPlugin`, `Layer` as a flat
list, `Admission` and `Places`, `Host` with `frame_start` / `frame_end`, `RuleInstalls` and its four pieces,
`AnyReplicated`, `ToSenders` as Replicon's own filter. Canonical form: "the batch is the base operation and one item
its special case"; Bevy's `Plugins` for tuples (`bevy_app-0.20.1/src/plugin.rs:126-175`); Replicon's
`VisibilityFilter` (`bevy_replicon-0.45.11/src/server/visibility.rs:112-237`).

**6. Generality came with the ported code, with nothing behind it here.** `Timeline<T>`, `TimelineSetup`,
`NetworkTimeline`, `TimelineSync` have no generic consumer; five `Arc<dyn Any>` have one holder each; `Transport`,
`NetTick` and the timelines reach their fields through `Deref`; `dyn EntityCheck` has one implementation;
`EventSender` exists beside `MessageSender`; serde's `rc` is on in 44 manifests for one type that should not have
needed it. Removed by: concrete structs that own a `SyncController`; `Box`; private fields and named methods; the
feature removed. Canonical form: Rust API Guidelines, C-DEREF (only smart pointers implement `Deref`).

**7. Tests drive pieces one at a time under kind conditions, so the composite and the adverse case run nowhere.**
Recovery is acknowledged a packet a call; every full-stack test samples and heartbeats each frame, ten times
production's pace; the swarm's workload cannot fragment, predict, drift or deliver after the heal, its seeds
overlap, and a seed that panics is reported without its seed; the rollback decision is tested through a live
client and server the tests then neutralize, while the timeline switch, all schedule wiring, never runs in a
schedule; three rollback tests write their expected state by hand first; a mutation test pins two counts a seed
produced. Meanwhile 61 whole-match tests pay a process, a package load and hundreds of ticks each. Removed by: pure
decisions tested as tables (`RollbackCheck::decide`, `NewReno::on_acked`), one stepper test for each wiring,
`SyncPace::Production` in the full stack, `Seed::split`, a swarm workload that reaches what the layers promise.
Canonical form: testing.md's own "Invariants, not traces" and "A test lives in the lowest crate whose stack has
every layer it uses".

**8. A file holds five to seven responsibilities, or one concept is spread over twelve files.**
`sim_client/mod.rs` (998 lines), `sim_server/mod.rs` (593), `rollback_plugin/mod.rs` (848), `channels/mod.rs` (932
lines, 20 fields); against one delayed interpolation rule in twelve files with its building outside its type.
Removed by: the module layout below, one major type a file with its satellites.

## Target

### Data structures

Every type the target adds or changes, by layer, bottom first. A type not listed is kept as it is.

#### Wire: `net-bytes`, `net-core`, `net-payload`, `net-emulator`, `net-packets`

```rust
// net-bytes/src/var_int/mod.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VarInt(u64);
pub struct VarIntRange;                                   // the one error: a value past 2^62 - 1
impl From<u32> for VarInt { .. }
impl TryFrom<u64> for VarInt { type Error = VarIntRange; .. }
impl TryFrom<usize> for VarInt { type Error = VarIntRange; .. }
impl VarInt { pub const MAX: Self; pub const fn get(self) -> u64; pub const fn encoded_len(self) -> usize; }
// net-bytes/src/writer/mod.rs
pub trait WriteInteger { fn write_varint(&mut self, value: VarInt); /* write_u8/u16/u32 kept; write_u64 goes */ }
```
A `VarInt` holds a value its encoding has room for; the conversion is the one check, in every build, so
`write_varint` cannot write a tag over a value's top bits.

```rust
// net-bytes/src/byte_arena/mod.rs
enum Current { Empty, Chunk(BytesMut), Oversize { view: BytesMut, chunk: Option<BytesMut> } }
pub struct ByteArena { current: Current, spares: Vec<BytesMut>, chunk_len: usize, max_spares: usize, allocations: u64 }
```
`Current` replaces `current: BytesMut` + `chunked: bool`: an oversize view grows in its own allocation while the
chunk it interrupted waits in `chunk`, and "no chunk yet" is `Empty` alone. `ByteArena::with_capacity`,
`into_written`, `Writer::with_capacity`, `Writer::into_bytes`, `Reader::read_u64` go (bench needs move behind
`internals`).

```rust
// net-core/src/net_tick.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct NetTick(u32);                                   // field private; no Deref, no From<u32>
impl NetTick { pub const fn new(tick: u32) -> Self; pub const fn get(self) -> u32; pub const fn offset(self, by: i32) -> Self; }
impl Add<u32> for NetTick; impl Sub<u32> for NetTick; impl AddAssign<u32> for NetTick; impl SubAssign<u32> for NetTick;
impl Sub for NetTick { type Output = i32; }                // all saturating, as today
// net-core/src/instant.rs
impl Instant { pub const fn from_millis(millis: u64) -> Self; }     // replaces six copies of the tests' `at`
```

```rust
// net-emulator/src/wire_clock.rs                          replaces wire: TimeSource + origin + driven_now
#[derive(Debug, Clone, Copy)]
pub(crate) enum WireClock { Os(OsInstant), Driven(Instant) }
impl WireClock {
    pub(crate) fn new(source: TimeSource) -> Self;
    pub(crate) fn now(&self) -> Instant;
    pub(crate) fn set(&mut self, now: Instant);            // panics on `Os`: the one misuse, checked by the type
}
// net-emulator/src/probability.rs
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probability(Num);
impl Probability { pub const NEVER: Self; pub fn new(value: Num) -> Self; /* asserts 0 <= value <= 1 in every build */ }
// net-emulator/src/link_model.rs: loss, duplication, reorder fields become `Probability`; fields private,
// the `with_*` builders the one way in.
// net-emulator/src/link_conditioner.rs
pub enum Admitted { Dropped, Queued, Duplicated }
pub struct LinkConditioner<P> { run: LinkModelRun, in_flight: ReadyBuffer<Instant, P> }
impl<P: Clone> LinkConditioner<P> {
    pub fn condition(&mut self, model: &LinkModel, packet: P, bytes: usize, now: Instant) -> Admitted;
    pub fn pop_due(&mut self, now: Instant) -> Option<P>;
}
// net-emulator/src/emulated_direction.rs
pub(crate) struct EmulatedDirection { queue: LinkConditioner<Bytes>, phases: Vec<Phase>, counts: DirectionCounts, base: LinkModel }
// net-emulator/src/duplex_model.rs
impl DuplexModel { pub fn with_seed(self, seed: Seed) -> Self; }    // each direction takes `seed.split()`
```
Wire time is `Instant` through the whole crate (`Phase.start: Instant`, `EmulatedNetwork::send(.., now: Instant)`).

```rust
// net-emulator/src/seed.rs                                the lowest crate of every stream a test run seeds
#[derive(Debug, PartialEq, Eq)]
pub struct Seed(u64);                                      // no Clone, no Copy, no arithmetic
impl Seed {
    pub const fn new(seed: u64) -> Self;
    /// A child seed, the next word of a `SplitMix64` at this seed, and this seed advanced past it.
    pub const fn split(&mut self) -> Seed;
    pub const fn into_rng(self) -> SplitMix64;             // SplitMix64::new(seed): the reference generator, unchanged
}
```
A seed is spent once: split, which advances it, or turned into its generator, which consumes it. So one seed
never feeds two generators, and `seed + i` and `seed ^ k` have no spelling. A run's seed stays a `u64` in its setup
and its replay line, and becomes a `Seed` where the run starts.

```rust
// net-packets/src/packet_session_setup.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketSessionSetup { keep_alive: Duration, idle_timeout: Duration, bandwidth: Option<BandwidthLimit> }
impl PacketSessionSetup {
    /// Panics unless `GRANULARITY <= keep_alive < idle_timeout <= MAX_IDLE`: in a constant, at compile time.
    pub const fn new(keep_alive: Duration, idle_timeout: Duration) -> Self;
    pub const fn with_bandwidth(self, limit: BandwidthLimit) -> Self;
    pub const fn keep_alive(&self) -> Duration; pub const fn idle_timeout(&self) -> Duration;
}
```
No setup exists that spins `poll_due` (a zero keep-alive) or overflows an `Instant` (an idle timeout near
`Duration::MAX`); `EndpointCore::new`'s `assert!` and `PacketSession::new`'s `debug_assert!` go. The three setups
of the stack (`PacketSessionSetup`, `SyncSetup`, `InterpolationSetup`) fail one way: code builds them, so a refused
value is a bug of that code and panics in `new`, in every build.

```rust
// net-packets/src/path_state.rs
pub(crate) struct PathState { pub(crate) rtt: RttEstimator, pub(crate) reno: NewReno }
// net-packets/src/new_reno/mod.rs
impl NewReno {
    /// Set at the end of each `take_over`: the frame left a datagram of room unused.
    pub(crate) const fn set_app_limited(&mut self, app_limited: bool);
    /// One call for each acknowledged packet, as today; it reads the flag, and no longer the bytes in flight.
    pub(crate) fn on_acked(&mut self, bytes: usize, sent_at: Instant);
}
// net-packets/src/sent_packets/mod.rs
impl SentPackets {
    pub(crate) fn on_ack(&mut self, ack: Ack, now: Instant, path: &mut PathState, fates: &mut Vec<PayloadFate>) -> AckReport;
    /// Numbers from the oldest unsettled payload to `next`: a payload is sent only while this is under `WINDOW`.
    pub(crate) fn payload_span(&self, next: PacketNumber) -> u64;
    pub(crate) fn on_sent(&mut self, sent: Sent);          // Sent { number, bytes, at, token, counted: bool }: a path challenge is not counted
}
// net-packets/src/packet_session/mod.rs
pub struct PacketSession { path: PathState, /* received, sent, limiter, inbox, handed, control, protection as today */ }
impl PacketSession {
    /// The candidate answered. Another host: the RTT and the window start again, the bytes in flight kept.
    pub(crate) fn on_path_validated(&mut self, same_host: bool);
}
```
Whether the sender was limited is a fact of the send, not of the ACK's progress, so every packet of one ACK grows
the window or none does. `room()` is 0 while `payload_span(next) >= WINDOW`, which is the sender's half
of the design's "a frame already bounds at 64". A control packet past the packet-number reach ends the session
with `UnlinkReason::ProtocolViolation`, which bounds `SentPackets.packets` at 2^15 entries.

```rust
// net-packets/src/endpoint_core/mod.rs
enum Carry<C> { Pending, Carried(C), Released }
struct Peer<C> { key: PeerKey, address: SocketAddr, told: SocketAddr, candidate: Option<SocketAddr>, local: Option<IpAddr>,
                 mtu: NonZeroUsize, carry: Carry<C>, packet_session: PacketSession }
enum Routes { ById(BTreeMap<ConnectionId, usize>), ByAddress(BTreeMap<SocketAddr, usize>) }
impl Routes { fn insert(&mut self, established: &Established, slot: usize); fn find(&self, datagram: &Datagram) -> Option<usize>;
              fn remove(&mut self, route: RouteKey); fn clear(&mut self); }
pub enum News<C> { Linked { key: PeerKey, address: SocketAddr, mtu: NonZeroUsize, binding: Option<ChannelBinding> },
                   Ended { carrier: C, reason: UnlinkReason } }
pub(crate) struct HoldRest { pub(crate) datagrams: usize, pub(crate) due: bool, pub(crate) host_due: bool }
impl<C: Carrier> EndpointCore<C> {
    pub fn new(setup: PacketSessionSetup, side: EndpointSide, conditioner: Option<LinkConditioner<Datagram>>) -> Self;
    pub fn start(&mut self, now: Instant, carrier: C);
    /// The host unlinked its own entity: a client's attempt goes, a server takes no peer and drops its pending.
    pub fn stop(&mut self, now: Instant);                  // replaces stop_accepting
    pub(crate) fn pass(&mut self, now: Instant, mtu: impl Fn(SocketAddr) -> NonZeroUsize, datagrams: &mut Vec<Datagram>, out: &mut Vec<Outbound>) -> HoldRest;
    pub fn carry(&mut self, key: PeerKey, carrier: C) -> Option<UnlinkReason>;
    pub fn hand_over(&mut self, now: Instant, key: PeerKey, queues: &mut PacketSessionQueues);
    pub fn take_over(&mut self, now: Instant, key: PeerKey, queues: &mut PacketSessionQueues);
    pub(crate) fn close(&mut self, now: Instant, key: PeerKey, code: AppCode);
    pub(crate) fn take_outbound(&mut self, out: &mut Vec<Outbound>);   // what start, stop, take_over and close sealed
}
```
`Carry` replaces `carrier: Option<C>` + `carried: bool` + `mtu: usize`; the MTU is the pass's fact, read from the IO
where the session opens, so a carrier never exists without it. `Routes` holds the routing mode and its table as one
value and asserts that an `Established` carries the route its mode needs. `EndpointTime`, `set_time` and
`EndpointCore::now` go: every entry takes `now`, as each `PacketSession` method already does. The core owns
`outbound: Vec<Outbound>`, bounded by what its sessions' windows admit in one frame plus one control packet a
session, and `news`, two entries a peer slot at most. A move is no news: `Peer.told` is the address the host last
heard, and `frame_start` calls `Host::moved` when `address` differs from it, once a frame at most.

```rust
// net-packets/src/establish.rs
pub trait Establish {
    /// Ends every establishment in flight; none reports `Established` or `failed` after it. No default.
    fn abandon(&mut self, now: Instant, out: &mut Establishing);
    /* receive, poll, next_deadline, ended as today */
}
```

```rust
// net-packets/src/datagram_io.rs
/// What threads other than the pass's hold of an IO.
pub trait IoHandle: Clone + Send + Sync + Debug + 'static { fn wake(&self); }
/// The datagram IO one pass drives; whoever runs the pass owns it.
pub trait DatagramIo: Send + Debug + 'static {
    type Handle: IoHandle;
    fn handle(&self) -> Self::Handle;
    fn receive(&mut self, out: &mut Vec<Datagram>, max: usize) -> Result<(), IoFailed>;
    fn send(&mut self, outbound: &mut Vec<Outbound>);
    fn wait(&mut self, timeout: Option<Duration>);
    fn local_address(&self) -> SocketAddr;
    fn mtu(&self, peer: SocketAddr) -> NonZeroUsize;
}
// net-packets/src/emulated_wires.rs
pub struct EmulatedWires { ends: Vec<EmulatedIo>, by_peer: HashMap<SocketAddr, usize>, arena: ByteArena, handle: EmulatedWiresHandle, local: SocketAddr }
#[derive(Debug, Clone)]
pub struct EmulatedWiresHandle { added: Arc<Mutex<Vec<EmulatedIo>>>, signal: Arc<Signal> }
impl EmulatedWiresHandle { pub fn add(&self, wire: EmulatedIo); }   // queues the wire and wakes; `receive` takes the queue first
// net-socket/src/udp_io.rs
pub struct UdpIo { port: UdpPort, local: SocketAddr, reads: Reads, events: Events, joined: Vec<u8> }   // no mutex
```

```rust
// net-packets/src/endpoint_runtime/mod.rs
pub struct EndpointRuntime<Io: DatagramIo, C> { core: Mutex<EndpointCore<C>>, io: Io::Handle, local: SocketAddr }
/// What one pass owns: the IO and its batches.
pub struct Pass<Io> { io: Io, datagrams: Vec<Datagram>, outbound: Vec<Outbound> }
pub trait Host<C> {
    fn linked(&mut self, key: PeerKey, address: SocketAddr, mtu: NonZeroUsize, binding: Option<ChannelBinding>) -> C;
    fn moved(&mut self, carrier: C, address: SocketAddr);
    fn ended(&mut self, carrier: C, reason: UnlinkReason);
    fn queues(&mut self, carrier: C) -> Option<&mut PacketSessionQueues>;
}
impl<Io: DatagramIo, C: Carrier> EndpointRuntime<Io, C> {
    pub fn new(pieces: EndpointPieces<Io>) -> (Self, Pass<Io>);
    pub fn handle(&self) -> &Io::Handle;
    pub const fn local_address(&self) -> SocketAddr;
    /// One pass: read, the core over the batch and its timers, send; true when a hold left the host work.
    pub fn pass(&self, now: Instant, pass: &mut Pass<Io>) -> bool;
    /// The IO thread, until the endpoint ends: it owns `pass`, reads the OS clock from `origin`, and raises
    /// `host_wake` after each hold that left the host work.
    pub fn run(&self, origin: OsInstant, pass: Pass<Io>, host_wake: &Signal);
    /// The frame's first step, under one hold: the news, then each carried session's hand-over.
    pub fn frame_start(&self, now: Instant, host: &mut impl Host<C>);
    /// The frame's last step, under one hold: each carried session's take-over, sealed into the core's
    /// `outbound`; then the IO's wake when datagrams wait or a deadline moved earlier.
    pub fn frame_end(&self, now: Instant, host: &mut impl Host<C>);
    pub fn start(&self, now: Instant, carrier: C); pub fn stop(&self, now: Instant);
}
impl<Io: DatagramIo, C: Carrier> ClosePacketSession for EndpointRuntime<Io, C> { fn close(&self, now: Instant, key: PeerKey, code: AppCode); }
```
The runtime is whole after `new`: nothing is set late. `host_wake: OnceLock<Arc<Signal>>`, `wake_host_with`,
`send_from_frame`, `PassScratch` and the `HoldTiming` trait's second lock go (`HoldRest.host_due` carries the bit out
of the hold that found it). On a driven clock the host keeps the `Pass` and calls `pass` itself after `frame_end`;
on the OS clock the thread's closure owns it.

#### Establishment, socket, endpoint, port map: `net-udp`, `net-socket`, `net-endpoint`, `net-link`, `net-connection`, `net-port-map`

```rust
// net-udp/src/secure_establishment/mod.rs
/// The 1-RTT seal of a finished handshake; none unless it negotiated ChaCha20-Poly1305.
pub(crate) fn seal(tls: &Connection, keys: Keys) -> Option<RustlsSeal>;
// net-udp/src/secure_establishment/handshake_transport.rs
struct HandshakeTransport { id: [u8; ID_LEN], tls: Connection, received: [CryptoStream; 2], sent: [CryptoSend; 2], number: u16 }
impl HandshakeTransport {
    fn read(&mut self, space: Space, offset: u32, data: &[u8]) -> Result<bool, Alert>;      // false: nothing new
    fn write(&mut self, keys: Option<&Keys>, padding: Padding, out: &mut Vec<Bytes>) -> Option<KeyChange>;
    fn alert(&self) -> Bytes;                              // TLS's alert, else AlertDescription::InternalError
}
// net-udp/src/secure_establishment/server_side.rs
enum ServerPhase { Hello, Flight { datagrams: Vec<Bytes>, handshake: Keys, one_rtt: Keys, resend: ResendTimer } }
struct Pending { transport: HandshakeTransport, phase: ServerPhase, started: Instant, early: EarlyDatagrams, /* address, ids */ }
struct PendingHandshakes { by_client: BTreeMap<PendingKey, Pending>, by_id: BTreeMap<ConnectionId, PendingKey>, timers: BTreeSet<(Instant, PendingKey)> }
impl PendingHandshakes { fn insert(&mut self, key: PendingKey, pending: Pending); fn take(&mut self, key: PendingKey) -> Option<Pending>;
                         fn due(&mut self, now: Instant) -> Option<PendingKey>; fn drain(&mut self) -> impl Iterator<Item = Pending>; fn len(&self) -> usize; }
struct ResetBudget { second: Instant, sent: u32 }
pub(crate) struct ServerSide { admission: Admission, pending: PendingHandshakes, resets: ResetBudget, accepting: bool, /* config, secrets */ }
// net-udp/src/secure_establishment/client_side.rs
enum ClientPhase { Hello { token: Option<[u8; TOKEN_LEN]>, resend: ResendTimer }, Retried { token: [u8; TOKEN_LEN], resend: ResendTimer },
                   ServerHello, Handshake { keys: Keys } }
struct Attempt { transport: HandshakeTransport, phase: ClientPhase, started: Instant }
// net-udp/src/admission/mod.rs
pub(crate) struct Admission { setup: AdmissionSetup, addresses: Buckets, sites: Buckets,
                              holders: BTreeMap<ConnectionId, IpAddr>, counts: BTreeMap<AddressKey, u32> }
impl Admission {
    pub(crate) const fn new(setup: AdmissionSetup) -> Self;        // buckets count from Instant::ZERO
    pub(crate) fn admit(&mut self, ip: IpAddr, now: Instant) -> bool;
    pub(crate) fn hold(&mut self, id: ConnectionId, ip: IpAddr); pub(crate) fn release(&mut self, id: ConnectionId);
    pub(crate) fn holds(&self, id: ConnectionId) -> bool;
}
// net-udp/src/server_trust.rs
pub enum Trust { Pinned(PinnedKey), WebPki(ServerName<'static>) }  // parsed once, where the text enters
```
A phase holds what only it has, so `Flight` without keys, `Hello` with 1-RTT keys and `Retried` without a token
cannot be built, and the server's resend timer exists only while a flight does. `PendingHandshakes` is the one
writer of its three indexes. `Admission` is the one owner of who holds what; `ServerSide` no longer lends it its
counts through a closure. One `Arc<CryptoProvider>` is built by the identity or the trust and passed by reference.

```rust
// net-link/src/server.rs
#[derive(Component, Default, Debug, Reflect)]
pub struct Server;                                         // the app's marker; stays while no link exists
#[derive(Component, Debug, Reflect)]
#[relationship_target(relationship = LinkOf, linked_spawn)]
pub struct Links(Vec<Entity>);                             // Bevy removes it with the last link
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Reflect)]
#[relationship(relationship_target = Links)]
pub struct LinkOf { #[relationship] pub server: Entity }
// net-link/src/link_state.rs, net-connection/src/connection_state.rs
/// `on_insert` of each state of the set `S`: removes every other state of the set.
fn exclusive<S: Bundle>(world: DeferredWorld<'_>, context: HookContext);
// net-connection: ConnectionPlugin (every link: Linking -> Connecting, Linked -> Connected, Unlinked -> Disconnected,
//   Disconnect -> Disconnecting, and the `Last` system that unlinks a Disconnecting link of either side),
//   ClientPlugin (Connect), ServerPlugin (Start, Stop, despawn of a Disconnected ClientOf).
// net-endpoint/src/endpoint/mod.rs
enum Driver<Io: DatagramIo> { Frame(Pass<Io>), Thread(Worker) }
#[derive(Component, Debug)]
pub struct Endpoint<Io: DatagramIo> { runtime: Arc<EndpointRuntime<Io, Entity>>, driver: Option<Driver<Io>> }
impl<Io: DatagramIo> Endpoint<Io> { pub fn handle(&self) -> &Io::Handle; }
struct EndpointHost<'w, 's, 'a> { endpoint: Entity, client: bool, links: &'a mut Query<'w, 's, &'static mut Link>, commands: &'a mut Commands<'w, 's>, runtime: Weak<dyn ClosePacketSession> }
impl Host<Entity> for EndpointHost<'_, '_, '_> { .. }      // linked: spawns the LinkOf with RemoteId(PeerId::Session(key.id)); moved: writes RemoteAddress
// net-core/src/peer_id.rs: PeerId gains `Session(u64)`, the endpoint's never-reused id of a packet session.
```
`Driver::Frame` holds the pass while the frame runs it: on a driven clock for good, on the OS's until the first
frame, when `Endpoint::drive` moves it to its thread. `driver` is `None` only inside that move (`Option::take`,
std's form of a move out of a borrowed field), so "not yet driven" and "driven by the frame" are one state, and
the pass has one place to be. The markers stay the one state (11-net-stack/connection.md, One state per marker, in parallel for each layer); what changes
is who inserts them and one hook for their exclusion. `Server` no longer doubles as the relationship target, so `LinkOf`'s hand-written
`Relationship`, `set_risky` and `on_discard` go.

```rust
// net-port-map/src/port_mapper/mod.rs
pub(crate) struct PortMapper { nonce: MapNonce, random: Random, held: Option<Held>, /* setup */ }   // the nonce lives as long as the mapper
pub(crate) struct Turn<'a> { stop: &'a AtomicBool, random: &'a mut Random, times: MapTimes, gateway: Ipv4Addr }
enum Mapper { Pcp(PcpGateway), NatPmp(NatPmpGateway), Upnp(UpnpGateway) }
impl Mapper {
    fn map(&mut self, ask: MapAsk<'_>, turn: &mut Turn<'_>) -> Result<Mapping, PortMapError>;
    fn address(&self, turn: &Turn<'_>) -> Result<Ipv4Addr, PortMapError>;
    fn delete(&self, mapping: &Mapping, wait: Duration) -> Result<(), PortMapError>;       // one bounded try, no stop flag
}
pub(crate) struct Mapping { /* as today */ epoch: Option<Epoch> }
pub(crate) struct Epoch { seconds: u32, read_at: Instant }
impl PortMapper { /// A datagram to 224.0.0.1:5350 or an SSDP `alive`: true when the router started again, so a turn runs at once.
                  pub(crate) fn hear_gateway(&mut self, datagram: &[u8], from: SocketAddr, now: Instant) -> bool; }
// net-port-map/src/pcp_map/mod.rs
pub(crate) struct PcpReply { pub nonce: MapNonce, pub internal_port: u16, pub result: PcpResult }   // every result echoes its request
pub(crate) enum PcpResult { Granted(Granted), Refused(ResultCode), NatPmpOnly }
// net-port-map/src/control_schema/mod.rs
struct Action { name: String, inputs: Vec<String> }
pub(crate) struct ControlSchema(Vec<Action>);
// net-port-map/src/turn_wait.rs (was listening.rs): TurnWait watches SSDP's port and 224.0.0.1:5350, and reads at most one batch a wait.
```

#### Channels, transport, messages: `net-channels`, `net-transport`, `net-messages`

```rust
// net-channels/src/receive_budget.rs
/// Bytes the budget was charged for; only `ReceiveBudget` makes one, and a stored thing holds its own.
#[derive(Debug)]
pub(crate) struct Charge(usize);
impl ReceiveBudget {
    pub(crate) fn reserve(&mut self, reservation: Reservation, bytes: usize) -> Option<Charge>;
    pub(crate) fn release(&mut self, charge: Charge);
    /// One slot of a `BTreeMap<K, V>` with its share of the nodes: the one formula for `GapStore` and the partials.
    pub(crate) const fn slot<K, V>() -> usize;
}
// net-channels/src/fragment_receiver/mod.rs
pub(crate) enum Completed { Slice(Bytes), Owned(Bytes) }          // only a `Slice` pins a packet's chunk, so only it is copied past a packet
pub(crate) enum FragmentOutcome { Pending, Complete { tick: NetTick, message: Completed, charge: Charge }, OverBudget }
pub enum ReceiveError { /* as today */ InvalidFragmentCount { fragments: u32 } }   // a count under 2: no honest sender splits into one
enum PartialExpiry { Never, Since(Instant) }                       // kept while now.saturating_duration_since(received) < DISCARD_AFTER
// net-channels/src/gap_store.rs
impl GapStore<ChannelMessage> { pub(crate) fn insert(&mut self, entry: ChannelMessage, charge: Charge); }   // takes a charge, never a budget
```
A completion or a stored entry without a `Charge` cannot be built, so no caller assumes a callee charged.

```rust
// net-channels/src/channels/mod.rs
pub struct Channels { send: SendSide, receive: ReceiveSide }
impl Channels {
    /// Stages `bytes` on channel `id`, in call order, until the flush buffers and splits them. A refusal is as
    /// today: an unreliable message is dropped, a reliable one ends the link through `refused`.
    pub fn send(&mut self, id: NetId, bytes: Bytes, priority: f32);
    /// The frame's read: the senders' timers, each opened packet whole or not at all, then the fates of the sent.
    pub fn receive(&mut self, queues: &mut PacketSessionQueues, now: Instant) -> Result<Option<TickInstant>, ReceiveError>;
    pub fn flush(&mut self, queues: &mut PacketSessionQueues, gate: SendGate, at: TickInstant, now: Instant);
    pub fn held(&self) -> usize; pub fn held_max(&self) -> usize; pub fn queued(&self) -> usize;
}
// net-channels/src/channels/send_side.rs
pub(crate) struct Heartbeat { interval: Duration, last_sent: Option<Instant> }
pub(crate) struct SendSide { staged: Vec<StagedMessage>, senders: ChannelSlots<ChannelSender>, candidate_order: CandidateOrder, packet_builder: PacketBuilder,
                             sent: UnsettledPackets, tick_encoder: TickEncoder, heartbeat: Heartbeat, refused: Option<SendRefusal>,
                             queued: usize }               // running total: the staged bytes and each `QueuedMessage::cost`
impl SendSide { fn settle(&mut self, fates: impl Iterator<Item = PayloadFate>);
                fn flush(&mut self, queues: &mut PacketSessionQueues, gate: SendGate, at: TickInstant, now: Instant); }
// net-channels/src/channels/receive_side.rs
struct ParsedPart { channel: NetId, part: Part, needed: usize }    // Part: a whole message or a fragment, a slice of the packet
pub(crate) struct ReceiveSide { receivers: ChannelSlots<ChannelReceiver>, tick_decoder: TickDecoder, budget: ReceiveBudget,
                                parsed: Vec<ParsedPart> }  // scratch, cleared a packet
impl ReceiveSide {
    /// Parses `packet` into `parsed`, sums what it would hold, then stores all of it or none.
    fn read_packet(&mut self, kind: PayloadKind, packet: Bytes) -> Result<PacketOutcome, ReceiveError>;
}
// net-channels/src/queued_message.rs
impl QueuedMessage { /// Its bytes and its entry: what both budgets count.
                     pub(crate) const fn cost(&self) -> usize; }
// net-channels/src/wire.rs: SEND_WINDOW, LONG_TICK_MARK, SHORT_TICK_WINDOW, below the send and the receive modules.
```
`staged_len`, `send_mut`, `fragment_len`, `send_gate`, `set_send_gate` go. `staged` stays (11-net-stack/transport.md, A link's
`Channels` queue its sends in a `Vec`, in the `Transport` component): it is where a message waits whole, in call order, until the flush knows the
packet's room, so the fragment size is computed in `SendSide::flush` from the `max_payload` read there, and a part
past it is refused by an `assert!` in every build.

```rust
// net-transport/src/transport/mod.rs
#[derive(Component, Debug)]
pub struct Transport { channels: Channels, check: Option<ProtocolCheck> }      // private fields, no Deref
impl Transport {
    pub fn send<C: Channel>(&mut self, registry: &ChannelRegistry, bytes: Bytes, priority: f32);
    pub fn send_on(&mut self, channel: NetId, bytes: Bytes, priority: f32);   // Replicon's ids
    pub fn receiver_mut(&mut self, channel: NetId) -> Option<&mut ChannelReceiver>;
    pub fn refused(&self) -> Option<SendRefusal>;
    pub(crate) const fn gate(&self) -> SendGate;           // Waiting -> Only(ProtocolChannel::ID); Passed | None -> Open
}
// net-core/src/type_mapper.rs
pub struct Registered<K, V> { pub type_id: K, pub name: &'static str, pub value: V }
pub struct TypeMapper<K: RegisteredType, V> { entries: Vec<Registered<K, V>>, ids: HashMap<K, NetId> }
impl<K: RegisteredType, V> TypeMapper<K, V> {
    pub fn add<T: 'static>(&mut self, value: V) -> NetId;
    pub fn id<T: 'static>(&self) -> Option<NetId>;
    pub fn get(&self, id: NetId) -> &Registered<K, V>;     // panics on an id that is not the registry's
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (NetId, &Registered<K, V>)>;
}
// net-transport/src/channel_registry/mod.rs
pub struct ChannelRegistry { channels: TypeMapper<ChannelTypeId, RegisteredChannel>, seal: RegistrySeal }
impl ChannelRegistry { /// receive_budget + Σ ordered (max_message_len + fragment_len + slot): what a peer can make a link hold;
                       /// asserted against `HELD_MAX` at the seal.
                       pub fn held_max(&self) -> usize; }
```
The one record of the protocol check is `Transport.check`; the gate is derived from it at each flush.

```rust
// net-messages/src/message_registry/mod.rs
pub enum Delivery { Buffered, Triggered }                  // a message or an event: a property of the type
struct MessageCodec<M> { write: fn(&M, &mut Writer, &SendMapView<'_>), read: fn(&mut Reader, &ReceiveMapView<'_, '_, '_>) -> Result<M, MessageError> }
pub(crate) struct ErasedCodec { codec: Box<dyn Any + Send + Sync>, maps_entities: bool }
struct RegisteredMessage { delivery: Delivery, codec: ErasedCodec, directions: LinkDirections, receive: ReceiveFns }
pub struct MessageRegistry { messages: TypeMapper<MessageTypeId, RegisteredMessage>, seal: RegistrySeal }     // no Clone
// net-messages/src/message_sender.rs
/// The one sender, of messages and events, to one link or many: it serializes once for each distinct entity view
/// and stages the bytes in each link's `Transport` at the call. A link that is not `Connected` takes nothing, and a
/// send against the registered direction panics, both as `MultiMessageSender` does today.
#[derive(SystemParam)]
pub struct MessageSender<'w, 's> { messages: Res<'w, MessageRegistry>, channels: Res<'w, ChannelRegistry>,
                                   links: Query<'w, 's, (&'static mut Transport, &'static LinkEntities, Has<Client>), With<Connected>>,
                                   replicon: RepliconMapParam<'w, 's>, writer: Local<'s, Writer> }
impl MessageSender<'_, '_> {
    pub fn send<M: Message, C: Channel>(&mut self, message: &M, links: impl EntitySet);     // one link: `[link]`
    pub fn send_with_priority<M: Message, C: Channel>(&mut self, message: &M, links: impl EntitySet, priority: f32);
}
// net-messages/src/link_entities.rs
#[derive(Component, Debug, Default)]
pub struct LinkEntities(RemoteEntityMap);                  // private; insert and the two views are its methods
// net-messages/src/receive_map_view.rs
pub enum ReceiveMapView<'a, 'w, 's> { Trusted { .. }, Checked { link: Entity, replicated: &'a Query<'w, 's, (), With<Replicated>> } }
```
`MessageReceiver<M>` stays a component, and `add_direction` makes it a required component of the receiving side as
it makes nothing of the sending side: a link spawns with every receiver it will hold. A caller that holds the
world and no system runs one that takes the param, through `run_system_cached_with`, as the stack's observers do
(`net-replication/src/replication_target.rs:128`); an observer takes the param as a system does. `EventSender`, `QueuedSender`,
`SendQueue`, `MultiMessageSender` (it becomes `MessageSender`), `LinkMessages`, `EntityCheck`, `WireEntity`,
`ErasedSerializeFns`, `TypedSerializeFns`, `receive_component_ids` and its `Arc` go.

#### Replication: `net-replication`, `net-despawns`

```rust
// net-replication/src/any_replicated.rs
/// Every replicated entity, a disabled one among them: the filter of each query the crate runs over them.
pub(crate) type AnyReplicated = (With<Replicated>, Allow<Disabled>);
// net-replication/src/to_senders.rs                       replaces detached_bit.rs and its three observers
/// On every replicated entity, a required component of `Replicated`: visible to a link exactly while the link
/// holds its `ReplicationSender`.
#[derive(Component, Default)]
#[component(immutable)]
struct ToSenders;
// net-replication/src/replication_sender.rs
#[derive(Component, Debug, Default)]
#[component(immutable)]                                    // `VisibilityFilter::ClientComponent` asks for it; a unit has nothing to mutate
pub struct ReplicationSender;
impl VisibilityFilter for ToSenders {
    type ClientComponent = ReplicationSender; type Scope = Entity;
    const LIFETIME: ScopeLifetime = ScopeLifetime::WhileVisible;
    fn is_visible(&self, _link: Entity, sender: Option<&ReplicationSender>) -> bool;
}
// net-replication/src/component_scope.rs                  the one place a Replicon scope is built from a component set
pub struct ComponentScope(/* Replicon's scope of the listed components */);
impl ComponentScope { pub fn of<B: Bundle>(world: &mut World) -> Self; }
/// The scopes the stack's own plugins take of Replicon's 32; a test of the built server pins it.
pub const STACK_FILTER_SCOPES: usize = 3;                  // Replicate, PredictionTarget, ToSenders; each opt-in plugin adds its own
// net-replication/src/confirmed_tick_map/mod.rs
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmedTickFaults { pub invalid_userdata: u64, pub unmapped_confirms: u64 }   // what the map's observers count
// net-replication/src/receive_faults.rs
/// What a write function counts of a peer's data: a message no userdata named, a value or a diff that did not
/// decode. It lives in Replicon's `ReplicationStorage::global`, the one place a write reaches mutably: a write
/// reads the world shared, and the storage is out of the world while Replicon applies a message.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReceiveFaults { pub unmapped_messages: u64, pub undecodable_values: u64 }
impl ReceiveFaults { pub(crate) fn of<'a>(ctx: &'a mut WriteCtx<'_>) -> &'a mut Self; }       // ctx.storage.global.get_or_default()
#[derive(Resource, Debug, Default)]
pub struct ConfirmedTickMap { applying: Option<ConfirmedTick>,      // the message Replicon applies now, as its userdata named it
                              window: VecDeque<(RepliconTick, NetTick)>, last_confirmed: Option<ConfirmedTick>, faults: ConfirmedTickFaults }
impl ConfirmedTickMap { pub fn message_tick(&self, tick: RepliconTick) -> Option<NetTick>;   // applying.filter(|a| a.replicon_tick == tick)
                        pub fn protocol_faults(&self) -> u64; }                               // its two counts; `unlink_faulty_server` adds `ReceiveFaults`'s two
// net-replication/src/delayed_despawn.rs
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayedDespawn { tick: NetTick, message_tick: RepliconTick }
impl DelayedDespawn { /// A `ConfirmHistory` newer than the despawn's own message: the server showed the entity again.
                      pub fn is_revoked_by(&self, confirmed: &ConfirmHistory) -> bool; }
// net-replication/src/pre_spawned_receiver.rs
impl PreSpawnedReceiver { pub(crate) fn expire_all(&mut self, commands: &mut Commands<'_, '_>); }
// net-replication/src/deferred_entity_commands/mod.rs
impl DeferredEntityCommands { /// The last op of each component on each entity wins; earlier ones are dropped unapplied.
                              pub fn apply_to(&mut self, world: &mut World); }
// net-replication/src/rule_installs.rs                    the pair three registries hold today
#[derive(Debug, Default)]
pub struct RuleInstalls { pending: PendingInstalls, seal: RegistrySeal<()> }
impl RuleInstalls { pub fn defer(&mut self, name: &str, install: impl FnOnce(&mut App) + Send + Sync + 'static);
                    pub fn finish(&mut self, name: &str) -> PendingInstalls; }
```
Plugins by job, the same words on both sides: `ServerBridgePlugin` / `ClientBridgePlugin` (packets and Replicon's
state), `ServerSendPlugin` (tick, userdata, targets) / `ClientReceivePlugin` (confirmed ticks, despawn, parents,
faults, disconnect cleanup). `ControlPlugin`, `NetworkVisibilityPlugin` and the interpolation target's filters are
added by the server that uses them, as `RoomPlugin` is. `add_filter`, `DisabledFiltered`, `DetachedBit`,
`ConfirmedTickMap.late` and its `AtomicU64` go.

#### Time and sync: `net-timeline`, `net-sync`

```rust
// net-sync/src/sync_setup.rs
#[derive(Clone, Copy, Debug, Reflect)]
pub struct SyncMargins { pub jitter_multiple: u8, pub jitter_margin: PositiveTickSpan,
                         pub error_margin: PositiveTickSpan, pub max_error_margin: PositiveTickSpan }
#[derive(Clone, Copy, Debug, Reflect)]
pub struct SyncSetup { margins: SyncMargins, consecutive_errors_threshold: u8, speedup_factor: f32 }
impl SyncSetup {
    /// Panics unless `speedup_factor` is finite and above 1, and `error_margin <= max_error_margin`.
    pub fn new(margins: SyncMargins, consecutive_errors_threshold: u8, speedup_factor: f32) -> Self;
    pub fn jitter_margin_span(&self, jitter: Duration, rate: TickRate) -> TickSpan;
}
// net-sync/src/sync_controller.rs                         replaces sync_hysteresis.rs, timeline_sync.rs, sync_sample.rs
#[derive(Debug)]
pub struct SyncController { consecutive_errors: u8, previous_error_sign: bool, relative_speed: f32, is_synced: bool }
impl SyncController {
    /// The first sample after a reset resyncs; `error` is now − objective.
    pub fn correct(&mut self, setup: &SyncSetup, deficit: Deficit, error: TickSpan) -> SyncAdjustment;
    pub const fn relative_speed(&self) -> f32; pub const fn is_synced(&self) -> bool; pub fn reset(&mut self);
}
// net-sync/src/remote_timeline.rs
#[derive(Resource, Clone, Copy, Debug)]
pub struct RemoteTimelineSetup { pub step: PositiveTickSpan }     // the least distance of a sample from the estimate that steps it; default 2 ticks
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteCorrection { First, Slewed, Stepped(TickSpan) }
#[derive(Component, Debug)]
pub struct RemoteTimeline { now: TickInstant, offset: TickSpan, last_received: Option<TickInstant>, received_packet: bool }
impl RemoteTimeline {
    pub const fn now(&self) -> TickInstant; pub const fn tick(&self) -> NetTick; pub const fn overstep(&self) -> Overstep;
    /// The server's present, as estimated.
    pub const fn current_estimate(&self) -> TickInstant;
    /// The instant of the newest state the client can hold: the present less the one-way latency.
    pub fn newest_data(&self, estimate: LinkEstimate, rate: TickRate) -> TickInstant;
    /// Steps to a sample farther from the estimate than `max(step, 4 × jitter)`; slews to a nearer one by the EMA.
    /// `None` for a packet older than the last it took.
    pub(crate) fn update(&mut self, remote: TickInstant, estimate: LinkEstimate, rate: TickRate, step: PositiveTickSpan) -> Option<RemoteCorrection>;
}
// net-sync/src/local_timeline_sync/mod.rs
#[derive(Resource, Debug)]
pub struct LocalTimelineSync { controller: SyncController, input_delay_ticks: u16, link_input_delay_ticks: u16 }
```
The estimate owns its error: it steps past `max(step, 4 × jitter)` and slews inside it, so what the link measures
as noise never steps it, and it gives its two consumers the two instants they need. Its observer logs a `Stepped`
at `debug` and nothing else reads the return: a sync timeline whose error then passes `max_error_margin` resyncs,
as it does today. `SyncSystems::Sync` runs under `.run_if(not(virtual_time_paused))`, once, for both sync
systems. `update_virtual_time` is the one writer of `Time<Virtual>`'s speed (`set_relative_speed(factor)`);
`ComposedSpeed` goes. `net-timeline`'s `Timeline<T>`, `TimelineSetup`, `NetworkTimeline` and `net-sync`'s
`TimelineSync`, `SyncSample`, `SyncHysteresis`, `RemoteEstimate` go.

#### Interpolation: `net-interpolation`, `net-frame-interpolation`

```rust
// net-interpolation/src/interpolation_setup.rs
#[derive(Resource, Clone, Copy, Debug, Reflect)]
pub struct InterpolationSetup { min_delay: Duration, send_interval_ratio: f32, sync: SyncSetup }
impl InterpolationSetup {
    /// Panics unless `send_interval_ratio` is finite and not negative. The default ratio is 2.0.
    pub fn new(min_delay: Duration, send_interval_ratio: f32, sync: SyncSetup) -> Self;
    /// `max(max(send_interval, one tick) * ratio, min_delay)`, in ticks.
    pub(crate) fn delay(&self, send_interval: Duration, rate: TickRate) -> TickSpan;
}
// net-interpolation/src/interpolation_timeline/mod.rs
#[derive(Resource, Debug)]
pub struct InterpolationTimeline { now: TickInstant, remote_send_interval: Option<Duration>, controller: SyncController }
// objective = remote.newest_data(estimate, rate) − (setup.delay(interval, rate) + setup.sync.jitter_margin_span(jitter, rate));
// no objective, and no sync, while `remote_send_interval` is `None`.
// net-interpolation/src/interpolation_rule.rs
pub struct InterpolationRule<S> { work: RuleWork<S>, priority: Option<usize> }
enum RuleWork<S> { Apply(InterpolationFn<S>), HistoryOnly, Disabled }
impl<S> InterpolationRule<S> {
    pub fn with<M>(f: impl IntoLerpFn<S, M>) -> Self; pub fn with_cx<M>(f: impl IntoCxLerpFn<S, M>) -> Self;
    pub fn linear() -> Self where S: Component + Ease + Clone;
    pub const fn history_only() -> Self; pub const fn disabled() -> Self; pub const fn priority(self, priority: usize) -> Self;
}
// net-interpolation/src/interpolation_fn.rs
pub struct InterpolationFn<S> { erased: Box<dyn Any + Send + Sync>, shape: PhantomData<fn(S)> }   // no Clone
// net-interpolation/src/member_mode.rs
pub(crate) struct HistoryFns { replication: ReplicationKind, install_history: fn(&mut App), register_markers: fn(&mut App) }
// net-frame-interpolation/src/archetype_set.rs
impl ArchetypeSet { pub const EMPTY: &'static Self = &Self::new(); }
#[derive(Debug, Clone, Copy)]
pub struct RuleFilter(fn(&Components, &Archetype) -> bool);
impl RuleFilter { /// Registers `F`'s state, so `matches` never meets an unregistered filter.
                  pub fn of<F: ArchetypeFilter + 'static>(world: &mut World) -> Self;
                  pub fn matches(self, components: &Components, archetype: &Archetype) -> bool; }
#[derive(Debug, Default)]
pub struct RuleSets(Vec<ArchetypeSet>);
impl RuleSets { pub fn insert(&mut self, rule_index: usize, id: ArchetypeId); pub fn of(&self, rule_index: usize) -> &ArchetypeSet; }
#[derive(Debug)]
pub struct NewArchetypes(ArchetypeGeneration);
impl NewArchetypes { pub fn take<'a>(&mut self, archetypes: &'a Archetypes) -> &'a [Archetype]; }
// net-frame-interpolation/src/frame_source.rs
pub struct FrameSource { samples: Box<dyn Any + Send + Sync>, component_id: ComponentId }        // no Clone
```
Each crate keeps its own rule type, registry, resolution and systems (layering.md refuses one registry); what
they share is these four pieces and `RuleInstalls`. Both resolutions are a method of the holders
(`InterpolationHolders::refresh`, `FrameHolders::refresh`). `InterpolationFns`, `InterpolationPipeline`,
`InterpolationState`, `MemberHistoryFns` and `ConfirmedHistoryFns` (one record, `HistoryFns`) go.

#### Prediction: `net-prediction` (and `Rollback` in `net-timeline`)

```rust
// net-timeline/src/rollback.rs
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rollback { to: NetTick }                        // field private
impl Rollback {
    /// `None` when `to` is after `now` or more than `max_ticks` before it.
    pub fn within(to: NetTick, now: NetTick, max_ticks: u16) -> Option<Self>;
    pub const fn tick(&self) -> NetTick;
}
// net-prediction/src/rollback_check.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RollbackRequest { rollback: Rollback, kind: RollbackKind }     // made only from a `Rollback::within`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SurveyReport { has_check_entities: bool, earliest_pending: Option<NetTick> }
/// One frame's check: each stage replaces the value.
#[derive(Resource, Debug, Default)]
pub(crate) enum RollbackCheck { #[default] Idle,
                                Survey { now: NetTick, candidate: NetTick, report: SurveyReport },
                                Scan { now: NetTick, at: NetTick, mismatch: Option<Entity> },
                                Rollback(RollbackRequest) }
pub(crate) struct CheckInputs { now: NetTick, mode: RollbackMode, max_rollback_ticks: u16,
                                last_processed: Option<NetTick>, received_state: bool, forced: Option<(NetTick, RollbackKind)>,
                                candidate: Option<NetTick>,                 // newest completed <= now
                                checkable: Option<NetTick>,                 // the candidate, or the newest completed before the earliest pending diff
                                has_check_entities: bool, server_held_despawn_tick_min: Option<NetTick> }
pub(crate) enum Decision { None, Scan { at: NetTick }, Rollback(RollbackRequest), Refused(RollbackRefused) }
pub(crate) struct Decided { decision: Decision, last_processed: Option<NetTick> }
impl RollbackCheck { pub(crate) fn decide(inputs: &CheckInputs) -> Decided; }                    // pure: no world
// net-prediction/src/rollback_check_state.rs
#[derive(Resource, Debug, Default)]
pub struct RollbackCheckState { last_processed: Option<NetTick>, forced: Option<(NetTick, RollbackKind)> }   // what outlives the frame, nothing else
// net-prediction/src/replay_spawns.rs
#[derive(Resource, Debug, Default)]
pub(crate) struct ReplaySpawns { despawn: Vec<(NetTick, Entity)>, protected: Vec<(NetTick, Entity)> }       // both shift with the local timeline
// net-prediction/src/locally_predicted.rs
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocallyPredicted {
    /// Spawned by the simulation: a rollback to before its tick despawns it, and the replay spawns it again.
    /// Panics when added outside `FixedMain`, as a receiver's pre-spawn does.
    Replayed,
    /// A one-off spawn: rollbacks leave it alone for this many ticks.
    Protected { ticks: u8 },
}
// net-prediction/src/prediction_registry/mod.rs
struct PredictionFns { correction: Correction, mismatch: Box<dyn Any + Send + Sync> }
enum Correction { None, Custom, Stack(Box<dyn Any + Send + Sync>) }                // no Clone on the three
// net-prediction/src/prediction_history/mod.rs: clear, clear_until_tick, add_state, add, shift, clear_after_tick become
// pub(crate); `get` is renamed `get_at_or_before`; `update` cuts the front of each history it grows, and
// `prune_predicted` goes; `restore` (today's `prepare_rollback<C>`) lives here.
// net-prediction/src/tick_period_history/mod.rs
impl TickPeriodHistory { /// The period tick ran with, or `fallback` for a tick before the first recorded: the one fallback of rewind and replay.
                         pub(crate) fn period_or(&self, tick: NetTick, fallback: Duration) -> Duration; }
```
A rollback exists only inside its window, so the replay asserts `rollback.tick() <= now` and no caller can shift
the timeline forward or replay without bound. The check's decision is a function of nine plain values, tested as a
table on no app; the three stage systems gather `CheckInputs` and apply the `Decision`. `RollbackScan`'s ten fields,
`RollbackCheckState.rollback_kind` and `forced_rollback_tick` / `forced_rollback_kind` go. A component predicted on
a server-held entity seeds `Removed` in both histories at its `Add`, so absence is a state the scan compares and
the restore applies.

#### Session glue: `net` (with the `host` types it moves or changes, in `source/crates/session/host`)

```rust
// net/src/sim_server/seat.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LobbySeat { Player(Delegation), Spectator(Watching) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Inputs { Taken, Refused }
/// The one fact of a server link's place in the session. Immutable: a change is an insert, and its hooks write
/// what follows from it (`Joined`, `Viewer`, the slot's entry in `PlayerSlotLinks`) and retire what the old seat
/// wrote. The observer `Seat::tell` then sends the link its `MatchStart` or `WatchStart`, built from the session:
/// a hook has the deferred world and no system parameter to send with.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
#[component(immutable, on_insert = Seat::derive, on_replace = Seat::retire)]
pub(crate) enum Seat {
    Offered(Offered),                                      // as today; its `sent` goes only if the stack test of *Server session state* holds
    Lobby(LobbySeat),
    Player { slot: PlayerSlot, team: Team, inputs: Inputs },
    Spectator(Watching),
    Dismissed(Dismissing),                                 // with its JoinError or close code
}
/// Takes the seat unless the link holds an equal one. The one way a seat is set: `commands.entity(link).queue(seat)`
/// from a system, `seat.apply(world.entity_mut(link))` from the world.
impl EntityCommand for Seat { fn apply(self, link: EntityWorldMut<'_>); }
impl Seat { fn tell(insert: On<'_, '_, Insert<Seat>>, seats: Query<'_, '_, &Seat>, session: Res<'_, ServerSession>,
                    log: Res<'_, Session>, sender: MessageSender<'_, '_>); }
```
`Offered`, `Joined`'s insert, `PlayerLink`, `Refused`, `Dismissing` as loose components and `Lobby.joined` go:
`Joined` (the input channel's gate), `Viewer` (Replicon's client component) and `Rooms` stay as what `Seat::derive`
writes, never written elsewhere. `PlayerSlotLinks` stays a table (the design refuses a relationship for it), with
`Seat`'s hooks its one writer.

```rust
// net/src/sim_server/server_session.rs
pub(crate) struct LiveMatch { offering: Offering, links: PlayerSlotLinks, clock: MatchClock, frame_start: Tick, receipts: Receipts }
pub(crate) struct ReplayMatch { offering: Offering, clock: MatchClock, pace: Arc<Pace>, ended: bool }
pub(crate) struct SessionEnd { offering: Offering }       // the log holds the result
/// What the server is doing: the one phase, changed at once, each variant owning what `net` adds to it.
#[derive(Resource, Debug)]
pub(crate) enum ServerSession { Lobby(Lobby), Restoring(PendingRestore), ReplayWaiting(PendingReplay),
                                Live(LiveMatch), Replay(ReplayMatch), Ended(SessionEnd) }
pub(crate) enum MatchBeginError { /* the cases `PendingRestore::run` and `PendingReplay::run` log today */ }
impl ServerSession {
    pub(crate) const fn is_live(&self) -> bool;            // the one run condition of the tick's systems
    pub(crate) fn offering(&self) -> Option<&Offering>;
    /// Runs a waiting restore or replay; on an error logs it once and writes `AppExit::error()`.
    pub(crate) fn open_waiting(world: &mut World);
    /// The one function that changes the variant: it inserts and removes the host's resources of the new phase
    /// (`Session`, `BotDriver`, `Checkpoints`, `JournalWatch`).
    pub(crate) fn enter(world: &mut World, next: ServerSession);
}
impl LiveMatch { pub(crate) fn begin(world: &mut World, begin: MatchBegin) -> Result<Self, MatchBeginError>;
                 pub(crate) fn gone_from_now(&mut self, session: &mut Session, now: Tick); }
impl ReplayMatch { pub(crate) fn begin(world: &mut World, replay: PendingReplay) -> Result<Self, MatchBeginError>; }
// net/src/sim_server/admission.rs                          replaces Door::take_joins, Lobby::take_joins, ReplayDoor::take_joins
pub(crate) enum Places<'a> { Lobby(&'a mut Lobby), Live(&'a mut LiveMatch), Replay }
impl Places<'_> {
    fn watch(&mut self, link: Entity, teams: TeamSet, watching: &mut usize) -> Result<Seat, JoinError>;
    fn player(&mut self, link: Entity, delegation: Delegation) -> Result<Seat, JoinError>;
}
pub(crate) struct Admission;
impl Admission { /// The one system of joins, in every phase that admits.
                 fn take_joins(session: ResMut<'_, ServerSession>, links: JoinLinks<'_, '_>, seats: Query<'_, '_, &Seat>, commands: Commands<'_, '_>); }
```
`ServerPhase` (a Bevy state read through `NextState` because the code needs it at once), `Door`, `ReplayDoor`,
`ReplayEnd`, `ServerMatch`, `FrameStart`, the `PlayerSlots` trait in `host` and its three implementations, and
`Offering::offer_links::<H: AsRef<Offering>>` go.

```rust
// source/crates/session/host/src/match_clock.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MatchClock { start: NetTick, first: Tick }
pub struct MatchClockRange;                                // `first + u32::MAX` does not fit a `Tick`
impl MatchClock { pub fn new(start: NetTick, first: Tick) -> Result<Self, MatchClockRange>;
                  /// The clock whose next sim tick is `next` at the local timeline's tick: the one rebuild of begin, restore and load.
                  pub fn rebase(now: NetTick, next: Tick) -> Self; }
impl<'de> Deserialize<'de> for MatchClock { /* through `new` */ }
// source/crates/session/host/src/messages/offer.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOffer { pub terms: SessionTerms, pub times: SessionTimes, pub challenge: ConnectChallenge }
// net/src/sim_server/offering.rs
pub(crate) struct Offering { offer: SessionOffer, clock: /* as today */, entropy: /* as today */, verifier: /* as today */ }
// offer(link): self.offer.challenge = challenge; sender.send::<SessionOffer, MatchChannel>(&self.offer, [link]);
// net/src/local_pace.rs
/// The frame's bound at `rate`: `FRAME_MOST` ticks. The one source of `Time<Virtual>::max_delta`, on the server and the client.
pub(crate) fn frame_most(rate: TickRate) -> Duration;
// net/src/sim_server/data_filter/mod.rs
#[derive(Resource)]
struct FilterKinds(Vec<FilterKind>);                       // the filtered kinds, for the four observers that follow an entity's owner and team
struct FilterKind { filter: ComponentId, settle: fn(&mut EntityWorldMut<'_>, &Visibility) }
impl<K: FilteredKind> DataFilter<K> { /// Writes the filter its entity's owner and team give now, unless it holds that one.
                                      fn settle(entity: &mut EntityWorldMut<'_>, visibility: &Visibility); }   // DataFilter<K>: PartialEq
// net/src/sim_client/pending_orders.rs
pub struct PendingOrders { queue: VecDeque<Pending>, max: usize }   // `max`: what the server takes in a second, `terms.inputs.max_per_tick` × the
                                                                    // rate, set by `JoinState::start`; a push past it drops the oldest and logs once
#[derive(SystemParam)]
pub(crate) struct OrderSend<'w> { /* the seven resources `send_orders` reads */ }
// net/src/local/local_server/mod.rs
impl LocalServer { /// The server's app and its link, unstarted: a test updates the app itself on a driven time source.
                   pub fn app(setup: LocalServerSetup) -> Result<(App, LocalLink), LocalServerError>;
                   pub fn start(setup: LocalServerSetup) -> Result<Self, LocalServerError>; }   // `app`, then the thread
```
`MatchClock` is the one source of the sim tick on both ends: the server's `run_sim_tick` writes `SimTick` from it,
as the client does, and the `debug_assert_eq!` that held two sources together goes. A replay's end is
`ReplayMatch.ended`, which pauses `Time<Virtual>` once where `Paced::apply` reads it.

#### Facade and test support: `net-stack`, `net-stepper`, `source/crates/test/net-harness`, each crate's `fixtures`

```rust
// net-stepper/src/layer.rs                                replaces the `Stack` trait and its seven delegating implementations
/// One layer of a stack under test: only what is its own. No default method.
pub trait Layer {
    fn shared(&self, app: &mut App, tick_rate: TickRate);
    fn client(&self, app: &mut App);                       // its link parts: required components of `Client`
    fn server(&self, app: &mut App);                       // its link parts: required components of `LinkOf`
    fn protocol(&self, app: &mut App);
    fn is_ready(&self, world: &World) -> bool;
}
impl<A: Layer, B: Layer> Layer for (A, B) { /* A, then B */ }      // for tuples up to the stack's depth, as bevy_app implements `Plugins`
// each glue crate's `internals`
pub struct ConnectionLayer; pub struct TransportLayer; pub struct MessagesLayer; pub struct ReplicationLayer;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncPace { Production, EveryFrame }               // the estimator's sample interval and the heartbeat: 100 ms, or zero
pub struct SyncLayer { pub pace: SyncPace }
pub struct PredictionLayer; pub struct InterpolationLayer;
pub type InterpolationStack = (ConnectionLayer, TransportLayer, MessagesLayer, ReplicationLayer, SyncLayer, InterpolationLayer);
// net-stack/src/fixtures/full_stack/mod.rs
pub struct FullStack;                                      // `Layer` over `layers::shared/client/server`, with `SyncPace::Production`
```
A stack is a flat ordered list, so no layer runs twice, no `is_plugin_added` guard or `insert_if_new` is needed,
and the order a test runs its plugins in is the order written. `client_link`, `server_link`, the stepper's
observer and its clone of the stack go.

```rust
// net-stepper/src/stepper/mod.rs
enum ServerSlot { Built(ServerApp), Running(ServerApp), Stopped }
pub struct Stepper<S: Layer> { stack: S, server: ServerSlot, clients: Vec<ClientApp>, network: EmulatedNetwork, seed: Seed,
                               log: LogCheck, /* schedule, setup */ }
impl<S: Layer> Stepper<S> {
    fn server(&self) -> &ServerApp;                        // panics "the server is stopped", once, for every accessor
    pub fn app(&self, id: AppId) -> &App;
    /// Steps until `done`, or panics naming `what` after `frames`.
    pub fn step_until(&mut self, frames: usize, what: &str, done: impl FnMut(&Self) -> bool);
}
pub struct StepperSetup { pub ready_frames: usize, /* as today */ }
// Stepper::new: `let mut root = seed; ` each link takes `root.split()`, each direction a split of the link's, in a fixed order.
```
`Stepper::flush`, `Stepper::stack`, `AppSchedule.slowest`, `take_slowest_frame`, the `pub` on `start_server`, and
`Stack: Clone` go. `InProcessMatch` uses `AppId` (its `End` goes), `Stepper::step_until`, and takes its packages by
`Arc`:

```rust
// source/crates/test/net-harness/src/in_process_match/mod.rs
impl InProcessMatch { pub fn of_mode(setup: InProcessSetup, packages: Arc<ModePackages>) -> Self; }
// source/crates/test/net-harness/src/in_process_setup.rs
pub struct InProcessSetup { bots: Vec<OrderScript>, takeover: Vec<OrderScript>, visibility: HostVisibility, /* as today */ }   // parsed by the setters
// net-stack/src/scenario/faults.rs
pub(crate) struct Faults { /* as today */ mtu: Option<usize>, drift_ppm: Option<i32>, stall: Option<Outage> }
impl Faults { pub(crate) fn from_seed(seed: Seed) -> Self; }
// net-stack/src/scenario/tests.rs
/// The seed's report: its failures, or its panic's text, with its faults and the line that replays it.
fn broken_seed(seed: u64) -> Option<String>;               // catch_unwind around `Scenario::swarm(seed).run()`
```

### Ownership graph

One tree a root. `owns` is by value, `Box` or a collection; `══` joins the two holders of a shared value.

```
Client app, main thread: World                                     ownership
├─ owns Clock, Time<Virtual>, Time<Fixed>, TimelineRate, LocalTimeline
├─ owns LocalTimelineSync ── owns SyncController
├─ owns InterpolationTimeline ── owns SyncController
├─ owns RemoteTimelineSetup, InputTimelineSetup, InterpolationSetup ── owns SyncSetup
├─ owns ChannelRegistry ── owns TypeMapper<ChannelTypeId, RegisteredChannel>
├─ owns MessageRegistry ── owns TypeMapper<MessageTypeId, RegisteredMessage> ── owns ErasedCodec (Box)
├─ owns ConfirmedTickMap, PreSpawnedReceiver, DeferredEntityCommands
├─ owns Replicon's ReplicationStorage ── owns ReceiveFaults (in `global`; borrowed &mut by a write through its WriteCtx)
├─ owns RollbackCheck, RollbackCheckState, ReplaySpawns, Rollback (while one runs)
├─ owns PredictionRegistry ── owns RuleInstalls, PredictionFns (Box)
├─ owns InterpolationRegistry ── owns RuleInstalls, Vec<RegisteredRule> ── owns RuleFilter, RuleWork ── owns InterpolationFn (Box)
├─ owns InterpolationHolders ── owns RuleSets, NewArchetypes; borrows &InterpolationRegistry, &Archetypes for one refresh
├─ owns FrameRegistry, FrameHolders (the same pair)
├─ owns FrameWake ── shared Arc<Signal> ══ each IO thread
├─ owns JoinState, PendingOrders (≤ a second of the server's intake; the oldest dropped past it)
└─ entity: the client link
   ├─ owns Endpoint<Io>
   │  ├─ shared Arc<EndpointRuntime<Io, Entity>> ══ the IO thread
   │  └─ owns Driver<Io>: Frame(Pass<Io>) | Thread(Worker)
   ├─ owns Link ── owns PacketSessionQueues     borrowed &mut by frame_start / frame_end through Host::queues, under the core's lock
   ├─ owns Transport ── owns Channels, Option<ProtocolCheck>
   │  ├─ owns SendSide ── owns ChannelSlots<ChannelSender>, UnsettledPackets, PacketBuilder, Heartbeat
   │  └─ owns ReceiveSide ── owns ReceiveBudget, ChannelSlots<ChannelReceiver>, Vec<ParsedPart> (scratch)
   │                         each stored message and partial owns its Charge
   ├─ owns LinkEntities, MessageReceiver<M> for each M the side receives
   ├─ owns LinkEstimator, RemoteTimeline
   ├─ handle PacketSessionLink: PeerKey → EndpointCore.peers; shared Weak<dyn ClosePacketSession> → the runtime
   └─ markers: one of Linking | Linked | Unlinked; one of Connecting | Connected | Disconnecting | Disconnected

EndpointRuntime<Io, C>                                              crossed by the frame's thread and the IO thread
├─ owns core: Mutex<EndpointCore<C>>
│  ├─ owns side: EndpointSide ── owns Box<dyn ClientEstablish | ServerEstablish>
│  │     server: ServerSide ── owns Admission, PendingHandshakes ── owns Pending ── owns HandshakeTransport, ServerPhase
│  │     client: ClientSide ── owns Option<Attempt> ── owns HandshakeTransport, ClientPhase
│  ├─ owns peers: Vec<Option<Peer<C>>> ── owns PacketSession ── owns PathState, SentPackets, ReceivedWindow, inbox (≤ 64), handed (≤ 64)
│  │                                  └─ owns Carry<C>: the carrier is the host's handle (an Entity)
│  ├─ owns routes: Routes ── handle slot → peers          removed where its peer ends, so none is stale
│  ├─ owns timers ── handle PeerKey → peers               a stale key is caught by its id, which no later session of the slot shares
│  ├─ owns news: VecDeque<News<C>> (≤ 2 a peer slot), outbound: Vec<Outbound> (≤ a frame of the windows), conditioner: Option<LinkConditioner<Datagram>>
├─ shared io: Io::Handle        UdpIo: the wake; EmulatedWires: Arc<Mutex<Vec<EmulatedIo>>> (≤ one wire a client the host adds; emptied by each receive) + Arc<Signal>
└─ owns local: SocketAddr

IO thread (one an endpoint, on the OS clock)
├─ shared Arc<EndpointRuntime<Io, Entity>>
├─ owns Pass<Io> ── owns Io (the socket or the wires, its read batch, its arena, its GSO buffer), datagrams, outbound
├─ owns OsInstant
└─ shared Arc<Signal> (the app's FrameWake)
   crosses the boundary: datagrams, moved outside the lock; News and the queues' contents, under the core's lock;
   one raised flag each way (IoHandle::wake, Signal::raise). No channel.

Server app, main thread: World                                      (the clocks, registries and per-link Transport as the client's)
├─ owns ServerSession
│  ├─ Lobby(Lobby) ── owns Offering ── owns SessionOffer ── owns SessionTerms
│  ├─ Restoring(PendingRestore) | ReplayWaiting(PendingReplay)
│  ├─ Live(LiveMatch) ── owns Offering, MatchClock, Receipts, PlayerSlotLinks ── handle PlayerSlot → link Entity (written by Seat's hooks alone:
│  │                      a link that loses its seat or despawns retires its entry, so none is stale)
│  ├─ Replay(ReplayMatch) ── owns Offering, MatchClock; shared Arc<Pace>
│  └─ Ended(SessionEnd) ── owns Offering
├─ owns Session, BotDriver, Checkpoints, JournalWatch (the host's; inserted and removed by ServerSession::enter)
├─ owns FilterKinds
├─ shared Arc<Pace>, Arc<ModePackages>, Arc<Signer> ══ the client app's thread, in a local match
├─ entity: the server ── owns Server, Endpoint<Io>, Links ── handle Entity → each link
└─ entity: each link ── owns LinkOf { server }, RemoteId(PeerId::Session), RemoteAddress, Link, Transport, LinkEntities,
                        MessageReceiver<M>…, ReplicationSender, Seat (its hooks write Joined, Viewer, Rooms)

Port map thread
├─ owns PortMapper ── owns MapNonce, Random, Option<Held> ── owns Mapper, Mapping (with its Epoch)
├─ owns TurnWait ── owns two SharedPorts and the Poller
└─ shared Arc<ThreadStop> ══ PortMap (its drop raises the flag and notifies the poller)
   Turn<'a> borrows &ThreadStop's flag and &mut PortMapper.random for one turn

Local server thread ── owns the server's App; shared Arc<AtomicBool> (stop), Arc<Pace>, Arc<Mutex<LogSeen>>, Arc<ModePackages>
                       ══ LocalServer on the client's thread; the link between them is EmulatedNetwork

Stepper<S> (a test's thread)
├─ owns S: a tuple of layers
├─ owns ServerSlot: Built(ServerApp) | Running(ServerApp) | Stopped
├─ owns Vec<ClientApp>, Seed (the run's root: each link's seed is split from it)
└─ shared EmulatedNetwork (Arc<Mutex<EmulatedNetworkState>>) ══ each app's EmulatedWires
```

Every shared-ownership case of the current code, with its verdict. Searched: `Rc`, `Arc`, `Weak`, `RefCell`, `Cell`,
`Mutex`, `RwLock`, `OnceLock`, `OnceCell`, `LazyLock`, `Atomic*`, `static`, `thread_local!`, `Condvar`, `SyncCell`
over the scope's `src` and `tests`: 314 lines. No `Rc`, `RefCell`, `RwLock`, `static mut` or `thread_local!` exists
in the scope.

| Where | What | Verdict |
| --- | --- | --- |
| `net-packets/src/endpoint_runtime/mod.rs:22` | `Mutex<EndpointCore<C>>` | Kept: the frame and the IO thread both mutate the sessions (11-net-stack/packet-session.md, One endpoint core and one pass for each IO). |
| `endpoint_runtime/mod.rs:26` | `host_wake: OnceLock<Arc<Signal>>` | Replaced: a parameter of `EndpointRuntime::run`. |
| `net-endpoint/src/endpoint/mod.rs:53`, `net-packets/src/fixtures/plain_host.rs:29,66-68,79` | `Arc<EndpointRuntime<Io, C>>` | Kept: the thread outlives any borrow of a component. |
| `net-endpoint/src/packet_session_link.rs:18` | `Weak<dyn ClosePacketSession>` | Kept: a non-generic hook reaches a generic owner, and a link that outlives its endpoint closes nothing. |
| `net-endpoint/src/frame_wake.rs:11`, `net-packets/src/signal.rs:9-10` | `FrameWake(Arc<Signal>)`, `Mutex<bool>` + `Condvar` | Kept: the IO threads signal the frame; the flag-and-condvar keeps a raise that comes before the wait. |
| `net-packets/src/emulated_wires.rs:23` | `wires: Mutex<Wires>` | Replaced: the wires are the pass's own; the host hands a new wire through `EmulatedWiresHandle.added`, the one mutex left. |
| `emulated_wires.rs:26` | `arenas: Mutex<ByteArena>` | Replaced: a field of `EmulatedWires`, owned by the pass. |
| `emulated_wires.rs:27,61`, `net-emulator/src/emulated_network/mod.rs:47` | `Arc<Signal>` as a `Waker` in each link | Kept: two apps with independent lifetimes; `Waker` keeps `net-emulator` free of `net-packets`. |
| `net-emulator/src/emulated_network/mod.rs:30` | `Arc<Mutex<EmulatedNetworkState>>` | Kept: both apps' IOs and the harness hold the wire, on two threads under the OS clock. |
| `bytes::Bytes` / `BytesMut` views of `ByteArena` chunks, and in `StagedMessage`, `ChannelMessage`, `ProtocolHashes` | reference-counted slices | Kept: immutable after the split (11-net-stack/transport.md, What a channel holds past a packet is a copy, charged with its entry). |
| `net-socket/src/udp_io.rs:38,39,41` | `Mutex<Reads>`, `Mutex<Events>`, `Mutex<Vec<u8>>` | Replaced: plain fields of `UdpIo`, owned by the pass. |
| `net-socket/src/udp_port.rs:47` | `Wake::pending: AtomicBool` | Kept: the frame sets it, the IO thread clears it; it moves into `UdpIo`'s `Handle`. |
| `net-udp/src/secure_establishment/server_side.rs:57`, `client_side.rs:32`, `raw_key_signer.rs:28`, `tls_provider.rs:31`, `certificate_chain.rs:12`, `server_trust.rs:65,81`, `server_identity.rs:68-79` | `Arc<ServerConfig>`, `Arc<ClientConfig>`, `Arc<dyn SigningKey>`, `Arc<CertifiedKey>`, `Arc<dyn ServerCertVerifier>`, the resolver and session storage | Kept: rustls's API takes each by `Arc`. None is serialized. |
| `net-udp/src/tls_provider.rs:14` | `Arc<CryptoProvider>` built at four call sites | Kept as rustls requires; built once and passed by reference. |
| `net-port-map/src/port_map/mod.rs:25`, `listening.rs:28` | `Arc<ThreadStop>` (`AtomicBool` + the poller) | Kept: the drop raises the flag and notifies the poller the thread waits on. |
| `net-port-map/src/gateway/mod.rs:36`, `upnp_gateway/mod.rs:64,84,94,146,236,341`, `port_mapper/mod.rs:194-417` | `&AtomicBool` through eleven signatures | Replaced: `Turn.stop`. |
| `net-port-map/src/gateway/mod.rs:125` | a local `AtomicBool::new(false)` | Replaced: `Mapper::delete` takes no flag. |
| `net-connection/src/peer_set.rs:13` | `PeerSet(Arc<[PeerId]>)` | Kept (11-net-stack/transport.md, A network target holds its peers in one sorted, shared list); `Reflect` opaque, not serialized. |
| `net-messages/src/serialize_fns.rs:19,167,199` | `Arc<dyn Any + Send + Sync>` | Replaced: `ErasedCodec { codec: Box<..> }`; one holder, and the `Clone` it served has no caller. |
| `net-messages/src/message_registry/mod.rs:135,303`, `message_plugin/mod.rs:195` | `Arc<[ComponentId]>` | Replaced: receivers are required components, so no disconnect command needs their list. |
| `net-messages/src/message_registry/tests.rs:212` | `&Cell<u32>` | Kept: one test's counter. |
| `net-replication/src/confirmed_tick_map/mod.rs:50` | `unmapped_messages: AtomicU64` | Replaced: `ReceiveFaults` in Replicon's global storage, which a write function borrows mutably through its `WriteCtx`. |
| `net-replication/src/deferred_entity_commands/mod.rs:189` | `SpareBuffers(SyncCell<Vec<..>>)` | Kept: one owner; the cell only makes the resource `Sync`. |
| `net-replication/src/deferred_entity_commands/tests.rs:18` | `Counted(Arc<AtomicUsize>)` | Kept: a test's drop counter. |
| `net-prediction/src/prediction_registry/mod.rs:30,38,51,147,182` | two `Arc<dyn Any + Send + Sync>` | Replaced: `Box`; one holder each. |
| `net-interpolation/src/interpolation_fn.rs:18,26,46` | `Arc<dyn Any + Send + Sync>` around a `Box<dyn Fn>` | Replaced: `Box`. |
| `net-frame-interpolation/src/frame_source.rs:20,48` | `Arc<dyn Any + Send + Sync>` around a fn pointer | Replaced: `Box`; the install reads the typed pointer by reference. |
| `net-interpolation/src/interpolation_holders.rs:15`, `net-frame-interpolation/src/frame_holders.rs:12` | two `static NOWHERE: ArchetypeSet` | Replaced by one `ArchetypeSet::EMPTY` const. |
| `net-interpolation/src/pending_diffs.rs:50` | a local `OnceCell` | Kept: single owner, never escapes its closure. |
| `net-interpolation/src/interpolate/tests.rs:63-64` | two `static AtomicUsize` call counters | Replaced: the test asserts the lerps' values. |
| `net/src/sim_server/offering.rs:52,238,281`, `source/crates/session/host/src/messages/offer.rs:14` | `Arc<SessionTerms>`, **serialized** through serde's `rc` | Replaced: `SessionOffer { terms: SessionTerms }`, owned by `Offering` and sent by reference. |
| `net/src/local_pace.rs:22,34`, `local/local_server/mod.rs:60`, `sim_server/server_app_setup.rs:64`, `pending_replay.rs:29,35` | `Arc<Pace>` (two atomics) | Kept: two apps on two threads read one pace each frame (08-sessions.md, The pace sets the tick rate). Its third writer, `ReplayEnd`, goes. |
| `net/src/local/local_server/mod.rs:45,145,152`, `sim_server/server_app_setup.rs:63,72` | `Arc<AtomicBool>` stop | Kept: a one-way flag across a thread boundary that `Drop` sets. |
| `net/src/local/local_server/mod.rs:66`, `sim_server/server_app_setup.rs:66,113,137` | `Arc<Mutex<LogSeen>>` | Kept: the console's log reader and the server thread; taken once a console request. |
| `net/src/sim_client/mod.rs:104,323`, `local/local_server/mod.rs:117`, `sim_server/server_match.rs:127` | `Arc<Signer>` | Kept: a key is shared, never copied. |
| `net/src/sim_client/mod.rs:113,326`, `sim_server/lobby/mod.rs:48,67`, `pending_restore.rs:25,37`, `pending_replay.rs:26`, `local/local_server/mod.rs:56,181-258` | `Arc<ModePackages>` | Kept: megabytes, immutable, read by two threads. |
| `net/src/sim_client/mod.rs:118,333` | `Arc<ClientDir>` | Kept: crosses to the receipt writer's thread. |
| `net-stepper/src/fixed_run.rs:11` | `Mutex<Option<Run>>` in a resource | Replaced: `SyncCell`; nothing is shared. |
| `net-stepper/src/stepper/mod.rs:495-496` | `Arc<Mutex<Option<R>>>` out-slot of `client_fixed_update` | Kept: the `'static` closure and its caller, for one frame. |
| `net-stepper/src/stepper/tests.rs:130,149,155` | `Arc<Mutex<Vec<AppId>>>` | Kept: a test's order recorder across three apps. |
| `source/crates/test/net-harness/src/in_process_match/mod.rs:94-469`, `match_stack.rs:27-104`, `tests/restore.rs:136`, `tests/checkpoints.rs:109` | `Arc<ModePackages>`, `Arc<Pace>`, `Arc<Signer>`, `UnixClock::Manual(Arc<AtomicU64>)`, `keep_receipts(Arc::new(..))` | Kept: production's own shared types, and a test clock every end reads. |
| `net-stack/tests/alloc/main.rs:10` | `static GLOBAL: CountingAllocator` | Kept: `#[global_allocator]` forces it. |
| `source/crates/test/net-harness/src/in_process_match/bench.rs:36` | `static PICKS_3V3` | Replaced: a `const`. |

### Call graph

One tree an entry point, through the target's functions.

```
IO thread: EndpointRuntime::run(&self, origin: OsInstant, pass: Pass<Io>, host_wake: &Signal)     net-packets/endpoint_runtime
├─ lock → EndpointCore::arm() -> Option<Instant>
├─ DatagramIo::wait(&mut io, timeout)                                        [I/O: blocks]
└─ EndpointRuntime::pass(&self, now, &mut pass) -> bool
   ├─ DatagramIo::receive(&mut io, &mut datagrams, room) -> Result<(), IoFailed>   [I/O] → Err: lock → EndpointCore::fail()
   ├─ lock → EndpointCore::pass(now, |peer| io.mtu(peer), &mut datagrams, &mut outbound) -> HoldRest
   │  ├─ Routes::find(&datagram) -> Option<usize>
   │  ├─ ServerEstablish::receive(now, datagram, &mut establishing)          net-udp: Admission::admit(ip, now) -> bool;
   │  │     HandshakeTransport::read(..) -> Result<bool, Alert>; secure_establishment::seal(&tls, keys) -> Option<RustlsSeal>
   │  ├─ PacketSession::receive(now, payload, path, &mut transmits) -> Received
   │  │  └─ SentPackets::on_ack(ack, now, &mut path, &mut fates) -> AckReport → each packet: NewReno::on_acked(bytes, sent_at)
   │  ├─ PacketSession::on_path_validated(same_host)
   │  ├─ EndpointCore::poll_due(now, ..)                                    ends a session past its reach or its idle timeout
   │  └─ EndpointCore::take_outbound(&mut outbound)                          what the frame sealed since the last pass
   ├─ DatagramIo::send(&mut io, &mut outbound)                               [I/O]
   └─ HoldRest.host_due → Signal::raise(host_wake)

Frame start: Endpoint::receive (PreUpdate)                                   net-endpoint
├─ Endpoint::drive: Driver::Frame(pass) on a driven clock → EndpointRuntime::pass(clock.now(), pass); on the OS's, the pass moves to its thread
└─ EndpointRuntime::frame_start(&self, now, &mut EndpointHost)               one hold
   ├─ News::Linked → EndpointCore::carry(key, host.linked(key, address, mtu, binding)) -> Option<UnlinkReason>
   ├─ News::Ended → host.ended(carrier, reason)
   └─ each carried: host.moved(carrier, address) when the peer's address is not the one told; EndpointCore::hand_over(now, key, host.queues(carrier))

Frame end: Endpoint::send (PostUpdate)
├─ EndpointRuntime::frame_end(&self, now, &mut EndpointHost)                 one hold
│  └─ each carried: EndpointCore::take_over(now, key, queues) → PacketSession::take_over → NewReno::set_app_limited
│     then IoHandle::wake() when datagrams wait or a deadline moved earlier  [I/O: one wake]
└─ Driver::Frame(pass) → EndpointRuntime::pass(now, pass)

Unlink of an endpoint's own entity: Endpoint::unlink (observer)
└─ EndpointRuntime::stop(&self, now) → EndpointCore::stop(now) → Establish::abandon(now, &mut establishing); IoHandle::wake()

Receive: TransportPlugin::buffer_receive (PreUpdate)                         net-transport
└─ Channels::receive(&mut self, &mut queues, now) -> Result<Option<TickInstant>, ReceiveError>   net-channels
   ├─ SendSide::settle(fates)
   └─ each opened packet: ReceiveSide::read_packet(kind, packet) -> Result<PacketOutcome, ReceiveError>
      ├─ parse into `parsed`, summing `needed`                               no allocation: the scratch is kept
      ├─ ReceiveBudget::reserve(reservation, bytes) -> Option<Charge>        None → PacketOutcome::OverBudget, nothing stored
      └─ ChannelReceiver::store(part, charge) → GapStore::insert(entry, charge)
   Err(ReceiveError) → Unlink { ProtocolViolation }

Send: any system → MessageSender::send::<M, C>(&mut self, &message, links)   net-messages
├─ MessageCodec<M>::write(&message, &mut writer, &view)                      once for each distinct entity view
└─ each connected link: Transport::send::<C>(&registry, bytes, priority) → Channels::send(id, bytes, priority) → SendSide.staged
   a refusal: an unreliable message dropped; a reliable one sets `refused`, which TransportPlugin::buffer_send turns into Unlink
Flush: TransportPlugin::buffer_send (PostUpdate) → Channels::flush(&mut queues, transport.gate(), at, now) → SendSide::flush
       staged → each channel's sender, split at the fragment size of the `max_payload` read here → packets

Replication receive: Replicon applies a message (PreUpdate)                  net-replication
├─ On<UserdataReceived> → ConfirmedTickMap.applying = Some(..)
├─ each component: the stack's write fn → ConfirmedTickMap::message_tick → None: ReceiveFaults::of(ctx).unmapped_messages += 1
│                                          → a decode Err: ReceiveFaults::of(ctx).undecodable_values += 1, then the error to Replicon
├─ despawn fn → DelayedDespawn { tick, message_tick } on an interpolated entity
└─ ClientReceivePlugin::unlink_faulty_server → ConfirmedTickMap::protocol_faults() + ReplicationStorage.global's ReceiveFaults → Unlink

Time: On<PacketReceived> → RemoteTimeline::update(remote, estimate, rate, step) -> Option<RemoteCorrection>    net-sync
      Stepped → one `debug` line
SyncSystems::Sync (PostUpdate, not while paused)
├─ LocalTimelineSyncPlugin::sync_timelines → SyncController::correct(&setup, deficit, error) -> SyncAdjustment → LocalTimelineShift
└─ InterpolationTimelinePlugin::sync_timeline → RemoteTimeline::newest_data(estimate, rate) → InterpolationSetup::delay(interval, rate)
                                              → SyncController::correct(..)

Rollback: RollbackSystems::Check (PreUpdate)                                 net-prediction
├─ begin_check: gather CheckInputs → RollbackCheck::decide(&inputs) -> Decided
├─ scan (when Decision::Scan): scan_mismatches::<C> → RollbackCheck::Scan { mismatch }
├─ end_check: Rollback::within(to, now, max) -> Option<Rollback> → insert, or log RollbackRefused
└─ run_rollback: assert!(rollback.tick() <= now); ReplaySpawns::begin; PredictionHistory::<C>::restore; FixedMain × (now − to);
   TickPeriodHistory::period_or(tick, current)

Server joins: Admission::take_joins (Update, in each phase that admits)      net
├─ Offering::check_all(joins, &mut checked)
├─ Places::player(link, delegation) | Places::watch(link, teams, &mut watching) -> Result<Seat, JoinError>
└─ commands.entity(link).queue(seat) → Seat::apply: skipped when the link holds an equal seat; else the insert
   ├─ on_replace: Seat::retire; on_insert: Seat::derive (Joined, Viewer, the slot's entry)
   └─ On<Insert<Seat>>: Seat::tell → MessageSender::send (MatchStart or WatchStart, from the session's log and clock)
Server tick: run_sim_tick (FixedUpdate, run_if ServerSession::is_live) → SimTick from MatchClock::sim_tick(LocalTimeline::tick())
Server phase: ServerSession::open_waiting(world) → LiveMatch::begin | ReplayMatch::begin -> Result<_, MatchBeginError> → ServerSession::enter

Port map: PortMap's thread → PortMapper::turn(&mut self, stop: &AtomicBool) -> Duration                     net-port-map
├─ builds Turn { stop, random: &mut self.random, times, gateway }            the default gateway read once [I/O]
├─ Mapper::map(ask, &mut turn) -> Result<Mapping, PortMapError>              [I/O: UDP, or HTTP with no proxy]
├─ TurnWait::wait(deadline) → PortMapper::hear_gateway(datagram, from, now) -> bool        true: a turn at once
└─ drop: Mapper::delete(&mapping, wait)                                      [I/O: one bounded try]

Test seams
├─ Stepper::new(stack, setup) → Layer::shared / client / server / protocol on each app, in tuple order → step_until(ready_frames, ..)
├─ Scenario::swarm(seed) → broken_seed(seed) -> Option<String>               catch_unwind; the seed, its faults and its replay line
├─ RollbackCheck::decide(&CheckInputs)                                       a table, no app
└─ LocalServer::app(setup) -> Result<(App, LocalLink), LocalServerError>     stepped by hand on a driven source
```

### Module layout

The crate graph keeps every edge and gains none: `RuleInstalls` sits in `net-replication`, which `net-prediction`,
`net-interpolation` and `net-frame-interpolation` depend on; `RuleFilter`, `RuleSets`, `NewArchetypes` in
`net-frame-interpolation`, which `net-interpolation` depends on; `TypeMapper<K, V>` stays in `net-core`;
`ComponentScope` in `net-replication`, which `net` depends on; `Seed` in `net-emulator`, which `net-stepper` and
`net-stack` depend on. No crate cycle exists today and none is added. Inside `net`, the one module cycle (a child of
`sim_server` importing its parent's private items) ends with the split below.

```
net-bytes        var_int/ (VarInt, VarIntRange)   byte_arena/ (ByteArena, Current)
net-core         net_tick.rs (private field)   type_mapper.rs (TypeMapper<K, V>, Registered)   peer_id.rs (+ Session)
net-emulator     + wire_clock.rs   + probability.rs   + seed.rs   link_conditioner.rs (LinkConditioner, Admitted)
net-packets      + path_state.rs   datagram_io.rs (DatagramIo, IoHandle)   endpoint_runtime/ (EndpointRuntime, Pass, Host)
                 endpoint_core/ (EndpointCore, Peer, Carry, Routes, News)   fixtures/ (PlainHost: a Host; one scripted establishment)
net-udp          secure_establishment/ + handshake_transport.rs; server_side.rs (ServerSide, Pending, PendingHandshakes, ServerPhase,
                 ResetBudget); client_side.rs (ClientSide, Attempt, ClientPhase)   admission/ (Admission owns holders and counts)
net-socket       udp_io.rs (no mutex; UdpIoHandle)   udp_port.rs (no PollMode)
net-endpoint     endpoint/ (Endpoint, Driver, EndpointHost)
net-link         server.rs (Server, Links, LinkOf)   link_state.rs (exclusive)
net-connection   connection_plugin/   client_plugin/   server_plugin/     − client_connection_plugin/, server_connection_plugin/
net-port-map     port_mapper/ (PortMapper, Turn, Mapper, Held)   listening.rs → turn_wait.rs   control_schema/ (Action)
net-channels     channels/mod.rs (Channels)   + channels/send_side.rs   + channels/receive_side.rs   + wire.rs
                 receive_budget.rs (ReceiveBudget, Charge, Reservation)
net-transport    transport/ (Transport: private fields)   − protocol_check as a component
net-messages     message_sender.rs (the system param)   + link_entities.rs
                 − event_sender.rs, send_queue.rs, multi_message_sender/, link_messages.rs, entity_check.rs, wire_entity.rs
net-replication  + any_replicated.rs   + to_senders.rs   + component_scope.rs   + rule_installs.rs   + receive_faults.rs
                 server_bridge_plugin/, client_bridge_plugin/, server_send_plugin/, client_receive_plugin/, hierarchy_send_plugin/{mod,tests}.rs
                 − app_filter_ext.rs, detached_bit.rs, client_replicon_plugin/, client_replication_plugin.rs, server_replicon_plugin/
net-timeline     rollback.rs (Rollback::within)   − timeline.rs, timeline_setup.rs, network_timeline.rs
net-sync         + sync_controller.rs   remote_timeline.rs (RemoteTimeline, RemoteTimelineSetup, RemoteCorrection)
                 − sync_hysteresis.rs, timeline_sync.rs, sync_sample.rs
net-interpolation  interpolation_rule.rs (InterpolationRule, RuleWork)   interpolation_fn.rs (InterpolationFn, IntoLerpFn, IntoCxLerpFn)
                 member_mode.rs (MemberMode, HistoryFns, InterpolationMode)
                 interpolation_registry/ (InterpolationRegistry, RegisteredRule, RuleMember, InterpolationRuleId, build_component_rule, build_bundle_rule)
                 interpolation_holders.rs (InterpolationHolders, ResolvedRule, refresh)
                 − interpolation_fns.rs, into_interpolation_fn/, confirmed_history_fns.rs, interpolation_mode.rs, registered_rule.rs,
                   interpolation_rule_component.rs, interpolation_rule_id.rs, rule_resolution.rs, rule_building.rs, interpolation_state.rs
net-frame-interpolation  archetype_set.rs (ArchetypeSet, RuleFilter, RuleSets, NewArchetypes)
net-prediction   + rollback_check.rs   + replay_spawns.rs   + rollback_replay.rs   rollback_plugin.rs (build alone)
                 prediction_history/ (+ restore)   − rollback_scan.rs, prediction_gate/
net              sim_server/ + seat.rs, server_session.rs, admission.rs, input_record.rs, sim_tick_run.rs, journal_commands.rs, server_reports.rs
                             − door.rs, replay_door.rs, server_match.rs
                 sim_client/ + join_link.rs, pending_orders.rs, predicted_tick.rs, received_tick.rs, client_reports.rs
net-stepper      layer.rs (Layer; − stack.rs)   stepper/ (Stepper, ServerSlot)
```

### Agreement

- Every type a graph names is declared above or kept unchanged (`Link`, `PacketSessionQueues`, `LinkEstimator`,
  `Offering`, `Lobby`, `Receipts`, `PlayerSlotLinks`, `ChannelSender`, `ChannelReceiver`, `ReceivedWindow`,
  `RttEstimator`, `Worker`, `Signal`, `ThreadStop`).
- Each owner edge is a field: `Pass.io`, `EndpointRuntime.{core, io, local}`, `Peer.{carry, mtu, packet_session}`,
  `PacketSession.path`, `Channels.{send, receive}`, `Transport.{channels, check}`, `ServerSession`'s variants,
  `LiveMatch.links`, `PortMapper.nonce`, `Stepper.server`.
- Each call matches a signature: `frame_start` and `frame_end` take `now` and a `Host`; `pass` takes `now` and the
  `Pass`; `EndpointCore::pass` takes the MTU as a closure over the pass's IO, so the core never holds the IO.
- No borrow outlives its owner: `Host::queues` lends `&mut PacketSessionQueues` inside one hold of the core's lock;
  `Turn` borrows the mapper's `Random` for one turn; `EndpointHost` borrows the systems' `Query` and `Commands` for
  one call.
- One thing changes meaning between today and the target and is stated here once: `IoHandle::wake` after
  `frame_end` is the send's trigger on the OS clock, where today the frame sends itself and wakes only for a
  deadline it moved.
- What a hook cannot do, an observer does: `Seat::derive` and `Seat::retire` take the deferred world and write
  components and the slot table; `Seat::tell`, which needs `MessageSender`, is an observer.
- A write function's mutable state is in Replicon's storage: `ReceiveFaults::of` takes the `WriteCtx` every write
  function is given, and no write reaches a resource mutably.

### Decisions

Each is the choice, what was refused and why, and its source. A source marked *unverified* was not opened for this
review.

- **The sender keeps its payloads inside the window.** A payload is sent only while the numbers from the oldest
  unsettled payload to the next are fewer than 64, so one ACK can name every payload a receiver's frame holds.
  Cost: 64 packets (76.8 kB) a round trip, about 660 kB/s at an RTT of 100 ms and a 60 Hz receiver. Refused: an
  advertised receive room as QUIC's `MAX_DATA` (RFC 9000 §4), which bounds the receiver's memory but not what one
  64-bit ACK can name; ACK ranges, which packet-session.md already refuses, and which is the option to reopen if a
  measured bulk transfer needs more.
- **Whether the sender was limited is a fact of the send.** `set_app_limited` at the end of each `take_over`, read by
  `on_acked` for each acknowledged packet. Refused: the test inside `on_acked`, which reads the bytes in flight as
  one ACK lowers them; one summed event an ACK, which neither RFC 9002's `OnPacketAcked` nor quinn does, and which
  would have to split an ACK that crosses the slow start threshold. Source: [RFC 9002](https://www.rfc-editor.org/rfc/rfc9002)
  §7.8 ("When bytes in flight is smaller than the congestion window and sending is not pacing limited, the congestion
  window is underutilized") and Appendix B.5 (`if (IsAppOrFlowControlLimited()) return`, for each packet); quinn-proto,
  whose `poll_transmit` sets `self.app_limited = buf.is_empty() && !congestion_blocked` and whose acknowledgement of
  each packet passes it to `congestion.on_ack` ([connection/mod.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/connection/mod.rs)).
- **A path to another host starts its RTT and window again.** Refused: keeping both across any move, which calls
  packets lost on a slower path before their ACKs can arrive. Source: [RFC 9000](https://www.rfc-editor.org/rfc/rfc9000)
  §9.4 ("an endpoint MUST immediately reset the congestion controller and round-trip time estimator for the new path
  to initial values … unless the only change in the peer's address is its port number"); quinn-proto's `migrate`,
  which keeps both through `PathData::from_previous` only where `remote.is_ipv4() && remote.ip() ==
  self.path.remote.ip()` and builds `PathData::new` otherwise
  ([connection/mod.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/connection/mod.rs)).
- **The ACK delay's cap is 25 ms.** Chosen in review. The RTT estimator caps a peer's reported delay at the ACK-only
  timer's 25 ms, and the design states what that costs: a peer acknowledges what its frame accepted, so against a
  peer whose frame is longer the smoothed RTT is long by the mean excess, about 1 ms at 30 Hz, 6 ms at 20 Hz and
  28 ms at 10 Hz, which slows loss detection and loses nothing. Reopened when a server runs under 25 Hz. Refused:
  the cap sent in the establishment, QUIC's `max_ack_delay` (RFC 9000 §18.2, *unverified*), a wire change for a
  value a client's changing frame rate would outdate; no cap, which RFC 9002 §5.3 keeps against a peer that
  over-reports.
- **The pass owns the IO.** `DatagramIo` takes `&mut self`; other threads hold an `IoHandle`. This carries out
  packet-session.md, "The IO thread sends, planned", and names what that decision leaves unsaid: once one thread
  sends, the trait's `&self` and `Sync` guard nothing. Refused: `&self` with a `Reader` and a `Sender` scratch a
  caller, the smaller step that keeps two senders and so keeps the socket's join buffer contended. Source:
  quinn-udp, whose `recv(&self, socket, bufs: &mut [IoSliceMut], meta: &mut [RecvMeta])` takes its caller's buffers
  (`quinn-udp-0.6.3/src/unix.rs:253-258`).
- **The endpoint core takes `now`.** Refused: the stored `EndpointTime`, set from eight sites and read once a link
  under the lock. Source: quinn-proto's `Endpoint::handle(&mut self, now: Instant, remote: SocketAddr, ..)`
  ([endpoint.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/endpoint.rs)).
- **An unlink abandons an establishment, by a trait method with no default.** Refused: a flag the establishment
  reads for a new `Initial` alone, which is today's `set_accepting`; a check in `Endpoint::receive` that drops a
  late `News::Linked`, which leaves the peer with a session nobody holds.
- **Both sides of a handshake end through one `seal`.** Refused: restricting the client's provider to
  ChaCha20-Poly1305, which rustls's QUIC check does not allow (`ClientConfig::check_quic` needs the provider's
  initial suite, `rustls-0.23.48/src/client/client_conn.rs:428-439`).
- **The mapping's nonce is the mapper's, and the epoch is read.** Source: [RFC 6887](https://www.rfc-editor.org/rfc/rfc6887)
  §11.3 (in the Simple Threat Model a request whose nonce differs from a live mapping's "MUST be rejected with a
  NOT_AUTHORIZED error"), §11.4 (a reply is
  matched by protocol, internal port and nonce), §14.1.3 (the client listens on 224.0.0.1:5350 and maps again on an
  epoch that went back). How many routers enforce the nonce is *unverified*.
- **The UPnP agent takes no proxy.** `Agent::config_builder().proxy(None)`: ureq's default is
  `Proxy::try_from_env()` (`ureq-3.6.0/src/config.rs:1073`, the setter at `:557`).
- **A packet is admitted whole, and a charge travels with what it paid for.** Refused: a check at each store, which
  is today's four call sites and their one omission. Practice the design already cites for its budget:
  GameNetworkingSockets' `RecvBufferSize`, ENet's `maximumWaitingData`, QUIC's connection flow control; that each
  refuses a unit whole is *unverified*.
- **One send route, at the call.** Chosen in review. `MessageSender` is a system param that serializes when called
  and stages the bytes in the link's `Transport`, in call order, for one link or many: today's `MultiMessageSender`,
  the batch, with the single link its special case. It replaces transport.md's "A queued message keeps its channel's
  type until the flush", whose "A sender is a component, with no registry when it queues" no longer holds;
  transport.md's "A link's `Channels` queue its sends in a `Vec`" stays, and that `Vec` is where a message waits for
  the flush. Refused: typed senders with a stamp from a per-link counter, which makes each send borrow two
  components, merges every queue a link each frame and keeps the second route; order within one type only, which is
  bevy_replicon's, where a type is bound to one channel (`bevy_replicon-0.45.11/src/shared/message/client_message.rs:40`),
  and which lets a new type on a shared channel break an order silently. That ENet and GameNetworkingSockets queue
  on the connection at the call is *unverified*.
- **A receiver is a required component of its side.** Refused: the insert at the first message, which costs an
  archetype move a type at a frame a peer picks, against the Direction's "an entity spawns whole".
- **`Server` is a marker and `Links` the relationship target.** Source: Bevy removes a target whose collection
  empties (`bevy_ecs-0.20.1/src/relationship/mod.rs:219-257`), which is why the marker cannot be the target.
  Refused: the hand-written `Relationship` through `set_risky`, a copy of a hook each Bevy release may change.
- **The markers stay the one state; one hook excludes, one observer a layer gives the first.** connection.md's "One
  state per marker" is kept. Refused: an enum component, which that decision already refuses.
- **Every "this link, this entity" gate is a Replicon filter, and every query over replicated entities allows
  disabled ones.** Source: `bevy_replicon-0.45.11/src/server/visibility.rs:116,163,214`, whose three observers each
  query `(Without<ClientVisibility>, AllowDisabling)`. Refused: `add_filter` and the detach bit's three observers,
  second implementations that forget `Disabled`.
- **The stack takes three of Replicon's 32 scopes and each optional plugin its own.** A test of the built server
  pins the count. Refused: merging two data kinds into one filter, which frees a bit at the price of a mode that
  cannot set them apart; it is the option left when the 32 are spent. Source:
  `bevy_replicon-0.45.11/src/server/visibility/registry.rs:60`.
- **The remote estimate steps past a threshold and slews inside it.** The threshold is `max(step, 4 × jitter)`,
  `step` two ticks by default: a sample farther than four times the measured jitter is not noise. Refused: the EMA
  alone, which trails a standing server by nine to forty-nine sample intervals; a threshold in ticks alone, which
  noise passes at a high tick rate on a link with jitter; a pause of the estimate with `Time<Virtual>`, which is
  exact for a local match and wrong for a client that pauses beside a server that runs. Source:
  [RFC 5905](https://www.rfc-editor.org/rfc/rfc5905) §5 (the clock is adjusted gradually "if the adjustment is less
  than a designated threshold", and set "if above the threshold") and §11.2.3 ("STEP means the offset is … greater
  than the step threshold … the clock is stepped to the correct offset"); [RFC 6298](https://www.rfc-editor.org/rfc/rfc6298)
  §2.3, whose `max(G, K·RTTVAR)` with `K = 4` is the same bound of noise, a floor or four deviations (*unverified*:
  quoted from memory). The project's own precedent is time.md, "A client behind steps, a client ahead slews".
- **The interpolation objective is anchored to the newest data.** `newest_data − (delay + margin)`, the delay from
  `max(send interval, one tick)`. Refused: the estimate of the server's present as the anchor, which is `RTT/2`
  ahead of any state the client holds. Source: Netcode for Entities, which presents an interpolated object "in a
  state it has received data for" with a delay from "round trip time, jitter and packet arrival rate"
  ([Time synchronization](https://docs.unity3d.com/Packages/com.unity.netcode@1.2/manual/time-synchronization.html));
  [Entity interpolation](https://www.gabrielgambetta.com/entity-interpolation.html) ("show the other players in the
  past").
- **The interpolation delay is two send intervals.** Chosen in review. `send_interval_ratio` defaults to 2.0, so one
  lost update still leaves a successor to interpolate to. Cost: an interpolated entity is drawn 27 ms later at 30 Hz
  than at 1.2, 13 ms later at 60 Hz. Refused: 1.2, the default until now, with no reason recorded, at which each
  lost update stops an entity for 0.8 of an interval and then snaps it; a delay that follows the link's measured
  loss, as Netcode for Entities computes its own "by taking into account round trip time, jitter and packet arrival
  rate", which adds an estimator and a delay that moves during a match. That the Source engine's default
  `cl_interp_ratio` is 2 for this reason is *unverified*: its wiki refused the fetch.
- **Each timeline is a concrete struct that owns a `SyncController`.** Refused: `Timeline<T>` and the two traits,
  which no bound names. Source: [Rust API Guidelines, C-DEREF](https://rust-lang.github.io/api-guidelines/predictability.html).
  layering.md's "The link estimator and the timeline controller stay in `net-sync`" is kept.
- **Two rule registries, four shared pieces.** layering.md's refusal of one registry is kept; what is shared is
  mechanical (`RuleFilter`, `RuleSets`, `NewArchetypes`, `RuleInstalls`).
- **A rollback is made inside its window, and the check's decision is a pure function.** Refused: a clamp of a
  rollback past the window, which would restore a state the histories no longer hold. lightyear keeps a public
  `Rollback` resource and a metadata struct of the same loose fields (`crates/replication/prediction/src/rollback.rs`
  at `54e6be2`), so the form here is the project's own rule of one checked way in.
- **Absence is seeded in both histories when a component is predicted on a server-held entity.** Refused: an empty
  history that means both "absent before" and "unknown before". Source: GGPO, whose `save_game_state` "should create
  a buffer containing enough information to restore the current state of the game"
  ([Developer guide](https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md)): a whole-state rollback gets
  absence for nothing, a per-component one must record it.
- **A link's seat and the server's phase are each one enum.** `Seat` an immutable component whose hooks derive what
  follows; `ServerSession` a plain resource. Refused: Bevy's `States` for the phase, which changes once a frame and
  which the code already reads through `NextState` to get it at once; a relationship for `PlayerSlotLinks`, which
  the design refuses.
- **A test stack is a flat list of layers.** Source: Bevy's `Plugins`, implemented for tuples
  (`bevy_app-0.20.1/src/plugin.rs:126-175`). testing.md's "Each layer's `internals` gives its stack on the one
  below" is kept: the stack is still given, as a list in place of a call chain. Refused: delegation, whose diamond
  needs the guards api.md refuses for production.
- **A stream's seed is drawn from its parent's, and a seed is spent once.** `Seed::split` gives a child the next
  word of a SplitMix64 at the parent, so children are points the output function scatters over the one cycle of
  2^64 states: two streams of L draws overlap with a chance near 2L / 2^64. `Seed` has no `Clone` and no arithmetic.
  Refused: `seed + i` and `seed ^ k` on a generator whose state is its seed; a second gamma for each child, as
  Java's `SplittableRandom` keeps, which the project's `SplitMix64`, pinned to the reference words, has no place
  for. Source: the Rand book, which recommends a seed made from "a smaller key plus a stream counter" only "with
  cryptographic PRNGs" ([Parallel RNGs](https://rust-random.github.io/book/guide-parallel.html)); Java's
  `SplittableRandom::split`, which "constructs and returns a new SplittableRandom instance that shares no mutable
  state with the current instance" ([javadoc](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/SplittableRandom.html)).
- **A value from the wire is checked into an error, and a setup into a panic.** `MatchClock::new` and `VarInt`'s
  `TryFrom<u64>` return their error, as a peer's data may be anything; `PacketSessionSetup::new`, `SyncSetup::new`,
  `InterpolationSetup::new` and `Probability::new` panic in every build, as code builds them and a refused value is
  its bug, at compile time where the setup is a constant. Refused: a `SetupError` each caller would `expect`.
  Source: quinn-proto's `VarInt::from_u32(x: u32) -> Self` and `from_u64(x: u64) -> Result<Self, VarIntBoundsExceeded>`
  ([varint.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/varint.rs)).
- **What follows from a seat is written by its hooks, and told by an observer.** `Seat::derive` and `Seat::retire`
  write the components and the slot's entry a seat implies; `Seat::tell`, an observer of its insert, sends the
  `MatchStart` or `WatchStart`, since a hook has the deferred world and no system parameter. The seat is set through
  its `EntityCommand`, which skips an equal one. Refused: the send by each caller that places a link, which is
  today's three doors; a command the hook queues to run a system, a second hop for what an observer is.
- **A write function counts a peer's faults in Replicon's storage.** `ReceiveFaults` is a value of
  `ReplicationStorage::global`, which each write borrows mutably through its `WriteCtx`. Refused: an atomic in a
  resource the write reads shared, today's form, a mutation the borrow does not show; a count in
  `ConfirmedTickMap` by its observers, which do not see a write's result. Source: the storage's own doc, "Storage
  for data not tied to a specific entity" (`bevy_replicon-0.45.11/src/shared/replication/storage.rs:292`), and
  `client.rs:148`, which takes the storage out of the world while a message applies.
- **The frame holds the pass until a thread takes it.** `Driver::Frame(Pass)` is both "not yet driven" and "driven
  by the frame", which differ only by the clock the frame reads each time. Refused: an `Option<Driver>` beside an
  `Option<Pass>`, four states for two; the choice at construction, which would pass a clock through every caller
  that builds an endpoint.
- **A move is not news.** The host learns a peer's new address at the next `frame_start`, by comparison with the
  one it was told. Refused: a `News::Moved` for each validated move, a queue a peer that keeps moving through a
  stalled frame would grow.
- **A matched pre-spawn is the server's entity.** A match takes it off `ReplaySpawns`, so no rollback despawns
  it; the copy a replay then spawns at a tick the server already confirmed is expired by `expire_unmatched` at
  its next run, which the schedule places after the replay in the same frame. Refused: a memory of matched
  hashes, which the expiry makes needless.

# Part 2: Plan

Eighteen batches, one commit each, most impactful first, each after any batch it names under *Needs*. Every batch
leaves `cargo xtask gate` passing. An item gives where the defect is, what it is, and the target by the name the
proposal gives it; an item marked **Bug** adds the test that shows it before the change. Whoever addresses an item
deletes it, and a batch with no item left is deleted with its heading.

## Batch 1: Establishment

Files: `net-udp/src/secure_establishment/{mod,client_side,server_side,handshake_transport}.rs`, `net-udp/src/admission`,
`net-udp/src/{tls_provider,server_trust,server_identity,certificate_chain,pinned_key_verifier}.rs`,
`net-packets/src/{establish,endpoint_core,plain_establishment}`, `net-endpoint/src/endpoint/mod.rs` (`unlink`),
`docs/design/11-net-stack/{udp,connection}.md`. Root causes: 1, 5.

- [ ] `net-udp/src/secure_establishment/client_side.rs:395-415` against `server_side.rs:567-570`. **Bug, verified.**
  The server refuses a handshake that did not negotiate ChaCha20-Poly1305; the client never asks, so a server that is
  not this code makes it seal with AES-128-GCM and no key update, the state udp.md "The AEAD is ChaCha20-Poly1305
  only" refuses. Target: `secure_establishment::seal`, called by both sides. Test: a server whose provider lists AES
  first; the client fails with `handshake_failure`.
- [ ] `net-endpoint/src/endpoint/mod.rs:116-120`, `net-packets/src/endpoint_core/mod.rs:301-305`,
  `net-udp/src/secure_establishment/server_side.rs:359-362,398-446`. **Bug, verified.** `Unlink` only stops a server
  taking new `Initial`s: a client that disconnects while `Linking` ends `Connected`, and a handshake pending at a
  server's `Stop` spawns a `LinkOf` under the stopped server. Target: `Establish::abandon`, `EndpointCore::stop` (which
  reads the core's stored clock until *The pass owns the IO* gives it `now`).
  Tests: unlink a client while `Linking`, then deliver the server's flight (no `Linked`); stop a server with a
  handshake pending, then deliver its `Handshake` packet (no `LinkOf`).
- [ ] `server_side.rs:98-122`, `client_side.rs:47-81`. Keys, token and resend timer sit as options beside the phase
  enum; the server's timer runs in `Hello`, where it resends nothing, so a flight that completes after the first
  timer is resent once in the 5 s patience where one written at once is resent twice. Target: `ServerPhase`,
  `ClientPhase`. Test: a hello of two `Initial`s with one lost; the flight is resent at 1 s and 3 s after it was
  written.
- [ ] `server_side.rs:56-85,191-243,297-301,458-475`, `admission/mod.rs:149-175`. The admission is answered across
  two types with the counts lent back through a closure, and `pending`, `pending_ids`, `timers` are three indexes
  kept in step by hand. Target: `Admission`, `PendingHandshakes`, `ResetBudget`.
- [ ] `server_side.rs:585-626,643-654`, `client_side.rs:333-393`. Both sides hold their own crypto streams, packet
  number and chunking of `write_hs`, and end in `map_or(80, ..)`. Target: `HandshakeTransport`.
- [ ] `server_trust.rs:25`, `tls_provider.rs:14-27` and its four call sites. `Trust::WebPki(String)` is validated,
  dropped and parsed again behind an `expect`; `tls_provider::get()` builds a provider and an `Arc` four times.
  Target: `Trust::WebPki(ServerName<'static>)`; one provider built by the identity or the trust.
- [ ] No test replays a Retry token after its handshake ended, or presents a token from another address through
  `ServerSide` (`address_token.rs:140` covers the key alone). Target: both, as rows of the token test.
- [ ] `docs/design/11-net-stack/udp.md`, `connection.md`: add the decisions *Both sides of a handshake end through
  one `seal`* and *An unlink abandons an establishment, by a trait method with no default* of this proposal.

## Batch 2: Receive budget and the two sides of `Channels`

Files: `net-channels/src/{channels,channel_receiver,fragment_receiver,gap_store,receive_budget,queued_message,channel_sender,reliable_send_state,tick_encoder,tick_decoder,channel_setup}`,
new `channels/{send_side,receive_side}.rs`, `wire.rs`; `net-transport/src/channel_registry`; their tests;
`docs/design/11-net-stack/transport.md`. Root causes: 2, 8.

- [ ] `fragment_receiver/mod.rs:305-311`, `channel_receiver/mod.rs:247-258,397-406`, `receive_budget.rs:54-57`.
  **Bug, verified.** A "fragmented" message of one fragment completes before any charge, and its caller stores every
  completion under `Reservation::Head`, which never refuses: a linked peer that sends ids `pending + 1 ..= pending +
  16,383` and never `pending` makes one ordered channel hold 16,383 × (1,024 + 142) B = 19.1 MB against a budget of
  1 MiB, about 61 MB a link over the three channels a client that has not joined may send on. Target:
  `ReceiveError::InvalidFragmentCount`, `Charge`, `FragmentOutcome::Complete { charge }`, `GapStore::insert(entry,
  charge)`. Tests: `fragment_receiver/tests.rs:229` asserts the error; a one-fragment flood leaves `held() <=
  held_max()`.
- [ ] `channels/mod.rs:104-106,139-141,510-512`. **Bug, verified.** `OverBudget` returns from inside the loop over a
  packet's messages, after its prefix reached the channels; the packet is not accepted, so its duplicate is read
  again and an unreliable unordered batch in that prefix is delivered twice, where testing.md promises at-most-once.
  Target: `ReceiveSide::read_packet`, parse then admit all or none. Test: a packet of an unreliable batch then a
  reliable message over the budget, delivered twice; the batch arrives once, after room is made.
- [ ] `channels/mod.rs:446-449`, `reliable_send_state.rs:135`, `channel_sender/mod.rs:312`, `queued_message.rs:32-37`.
  The send budget counts payload bytes and no entry: 1 MiB of 1-byte reliable messages is 1,048,576 entries of about
  90 B, about 90 MiB a link, and a 0-byte message is never refused. Target: `QueuedMessage::cost` in every `queued`
  counter. Test: 1-byte messages are refused at `SEND_BUDGET / cost`.
- [ ] `channel_receiver/mod.rs:239-243`, `fragment_receiver/mod.rs:31`, `gap_store.rs:57-61`. The real receive bound
  is the budget plus one `Head` an ordered channel (2.5 MiB a link on the server today, stated nowhere), and
  `PARTIAL_COST` counts one map entry where `GapStore::SLOT` counts three. Target: `ChannelRegistry::held_max`
  asserted at the seal; `ReceiveBudget::slot`. Test: a `Head` partial on two ordered channels at once stays under
  `held_max`.
- [ ] `channel_receiver/mod.rs:397-401`, `fragment_receiver/mod.rs:286-290`. A reassembled message behind a gap is
  copied whole again (up to 512 KiB of `memcpy` and a second allocation) though it pins no packet. Target:
  `Completed::{Slice, Owned}`.
- [ ] `channel_receiver/mod.rs:164-165`, `fragment_receiver/mod.rs:81`. **Bug, edge.** A partial received at
  `Instant::ZERO` is dropped by the next update, 3 s early (`saturating_sub` leaves `ZERO`, and the test is
  `received > cleanup_time`). Target: `PartialExpiry::Since` compared by age. Test: a fragment at `ZERO`, an update
  at 1 s, the partial is held.
- [ ] `channel_receiver/mod.rs:336-342`, `channel_sender/mod.rs:299-302`, `reliable_send_state.rs:151-157`.
  (suspected; no production channel is sequenced) A sequenced receiver clears a complete message at the first
  fragment of a newer one that may never complete, and the two sequenced senders disagree on a fragmented message a
  packet started. Target: `ready` is replaced when the newer message completes; the reliable sender keeps a started
  message as the unreliable one does. Tests: both cases.
- [ ] `channels/mod.rs:152-201,483-570,583-714`. `Channels` is 20 fields in a 932-line file, 16 read by the send
  path and 4 by the receive path; `receive` advances timers, reads packets and settles the fates of the sent; the
  heartbeat packet repeats the token, send and record steps inline. Target: `SendSide`, `ReceiveSide`, `Heartbeat`,
  one file a side.
- [ ] `channels/mod.rs:172,290-292,583`, `packet_builder/mod.rs:149-153,195-199`,
  `net-transport/src/transport/mod.rs:33-45,58`. `fragment_len` is cached beside the `max_payload` it derives from,
  kept right by a contract in a comment of net-endpoint, and an oversize part is a `debug_assert!`. Target: the size
  computed in `SendSide::flush`; `assert!` in the packet builder. One test of the size replaces
  `the_fragment_len_follows_the_packet_sessions_largest_payload` in net-channels, net-transport and
  `net-replication/src/server_replicon_plugin/tests.rs:27`.
- [ ] `channels/mod.rs:236-243,404-410,437-461`, `channel_sender/mod.rs:327`. Each message sent and each packet read
  sums every channel. Target: `SendSide.queued`, `ReceiveBudget`'s own total.
- [ ] `channel_receiver/mod.rs:22`, `tick_decoder/mod.rs:5`. The receive side imports wire constants from the send
  side's modules. Target: `wire.rs`.
- [ ] `channel_setup.rs:71-73`, `net-transport/src/channel_registry/mod.rs:172-177`. (suspected) The channel hash
  holds `send_frequency`, `priority` and `retry_unsent_messages`, which only the sender reads, and omits whether a
  channel is gated, so a gated send reads as `UnknownChannel`, a violation, where the hash would say mismatch.
  Target: the hash holds what the wire depends on (mode, sizes, is-gated), as api.md states the criterion.
- [ ] `channels/tests.rs:605`. The mutation test pins `[3006, 3138]`, two counts a seed produced, asserts nothing
  else, and keeps one receiver across 6,144 mutations without reading what it holds. Target: `assert!(held <=
  held_max)` after each mutation; the counts go.
- [ ] `channel_receiver/tests.rs:8`, `channel_sender/tests.rs:8`, `channels/tests.rs:87-163`: each module declares
  its channels and fourteen tests begin with `Channels::default()` and `add_channel_*`. Target: one fixture,
  `LinkedChannels { sender, receiver, queues, ordered, unordered }`.
- [ ] `channels/mod.rs:740-741`, `packet_buffer_pool.rs:61-66`, `channel_sender/mod.rs:53`: `reset` drops the
  capacity of `candidate_order` and `packet_builder` where it clears every other field; a comparison of capacities
  that only skips an empty list; a doc that names an error no flush stops on. Target: cleared in place; deleted;
  corrected.

## Batch 3: Packet session recovery

Files: `net-packets/src/{new_reno,sent_packets,packet_session,rtt_estimator,packet_session_setup,path_state}`,
`net-packets/src/endpoint_core/mod.rs` (`check_path`, `new`), their tests; `docs/design/11-net-stack/packet-session.md`.
Root causes: 2, 3.

- [ ] `new_reno/mod.rs:56-71`, called per packet from `sent_packets/mod.rs:171`. **Bug.** `on_acked` tests
  "window-limited" against the bytes in flight as they fall inside one ACK, so an ACK of ten 1,200-byte packets at a
  window of 12,000 grows it to 13,200 where RFC 9002 §7.3.1 gives 24,000; slow start is linear in ACKs. Target:
  `NewReno::set_app_limited` at the end of `take_over`; `on_acked` reads it for each packet and no longer the bytes
  in flight. Test: ten packets, one ACK, window 24,000; the same with the frame app-limited, 12,000.
- [ ] `packet_session/mod.rs:462-466`, `received_window.rs:19,95-104`, `net-payload/src/packet_session_queues.rs:70-82`,
  `net-channels/src/channels/mod.rs:629-650`. **Bug.** The receiver keeps the payloads of 64 numbers a frame; the
  sender bounds a frame by bytes alone, so the 65th packet of a burst (a window past 78 kB, or three 60 Hz sender
  frames inside one 20 Hz receiver frame) is dropped unacknowledged, found lost, and halves the window. Target:
  `SentPackets::payload_span`, `room()` 0 at `WINDOW`. Test: a 100-packet send against a receiver that runs one frame;
  every fate is `Delivered`, the window never halves.
- [ ] `endpoint_core/mod.rs:580-590`, `packet_session/mod.rs:325-328`. **Bug.** A validated new path moves the address
  and keeps the old path's window and RTT (RFC 9000 §9.4 resets both unless only the port changed), and an unanswered
  `PathChallenge` to a candidate counts as a loss on the path that works. Target: `PathState`,
  `PacketSession::on_path_validated(same_host)`, `Sent.counted`. Test: extend
  `a_moved_peer_is_checked_under_loss_reorder_and_duplicates` with the RTT and window after a move to another host
  (initial values) and to another port (kept); an unanswered challenge leaves the window.
- [ ] `packet_session_setup.rs:9-17`, `endpoint_core/mod.rs:202-205`, `packet_session/mod.rs:540,584-601`. **Bug.**
  `keep_alive: Duration::ZERO` makes `pass_holding` loop for good in a release build (a `Ping` flood) and poisons the
  mutex in a debug build; `idle_timeout: Duration::MAX` panics in `Instant::add`. Target: `PacketSessionSetup::new`, a
  `const fn` that panics, private fields. Test: each bound builds, and the value one past it panics.
- [ ] `packet_session/mod.rs:191-195,300-339`, `sent_packets/mod.rs:93`. **Bug.** The packet-number reach binds
  payloads only; control packets walk past 2^15 against a peer that never acknowledges, and `SentPackets.packets` has
  no bound. Target: a control send past the reach ends the session with `UnlinkReason::ProtocolViolation`. Test: a
  peer that opens and never acks; the session ends at the reach and `packets` holds 2^15 entries at most.
- [ ] `packet_session/mod.rs:239-247`. (suspected) `take_over` skips an accept it does not find with `continue`: a
  frame that broke the accept order has consumed a payload the session never acknowledges. Target: `debug_assert!`
  on the miss.
- [ ] `packet_session/mod.rs:594-605`, `:511-513`. Two departures from RFC 9002 and RFC 9000 the design does not
  state: the probe timer runs while the loss timer is set (RFC 9002 §6.2.1: "The PTO timer MUST NOT be set if a
  timer is set for time threshold loss detection"), and an ACK of a number never sent is dropped (RFC 9000 §13.1
  makes it a violation). Target: the probe timer armed only when no loss timer is; `UnlinkReason::ProtocolViolation`
  for an ACK past `next_number`. Tests: a pending loss timer leaves no probe deadline; an ACK of `next_number`
  ends the session.
- [ ] `rtt_estimator.rs:84,98-100`, `docs/design/11-net-stack/packet-session.md:145`. The 25 ms cap on a peer's ACK
  delay is a constant, though a peer acknowledges only what its frame accepted: against a peer whose frame is longer
  the smoothed RTT is long by the mean of `max(delay − 25 ms, 0)`, about 1 ms at 30 Hz, 6 ms at 20 Hz, 28 ms at
  10 Hz. Target: no code change; packet-session.md gains the decision *The ACK delay's cap is 25 ms* of this
  proposal.
- [ ] `packet_session/tests.rs:282-316`. `an_accept_behind_the_window_is_skipped` passes 40 `Ping`s over a 64-number
  window, so it runs the accepted branch; the `false` arm of `is_new` has no test. Target: 65 `Ping`s, and the
  sender's fate is `Lost`.
- [ ] `new_reno/tests.rs`, `sent_packets/tests.rs`: recovery is driven one packet a call. Target: each growth and loss
  test also runs as one ACK of several packets (the two tests above are the first rows of that table).
- [ ] `docs/design/11-net-stack/packet-session.md`, "One window of 64 packets…": add the sender's bound as the
  decision *The sender keeps its payloads inside the window* of this proposal.

## Batch 4: Port map

Files: `net-port-map/src/{port_mapper,gateway,upnp_gateway,pcp_map,nat_pmp_map,control_schema,port_map}`,
`listening.rs` → `turn_wait.rs`, their tests and fakes; `docs/design/11-net-stack/port-map.md`. Root causes: 1, 3.

- [ ] `upnp_gateway/mod.rs:99-103`. **Bug, verified.** The agent keeps ureq's default proxy, which reads
  `HTTP_PROXY` / `ALL_PROXY`, so the description, the schema and every SOAP action for the LAN router go to the
  proxy: UPnP fails where it would map, and the host's LAN address and port leave the LAN. Target: `.proxy(None)`.
  Test: the agent's config holds no proxy with `HTTP_PROXY` set.
- [ ] `port_mapper/mod.rs:208-210,294-297`, `port_mapper/tests.rs:106-140`. **Bug, verified.** A failed renewal
  drops the gateway with its nonce and asks again with a new one, which RFC 6887 §11.3 refuses (`NOT_AUTHORIZED`)
  while the old mapping lives: "no router mapped the port" is logged over a live mapping, `end` deletes nothing, and
  a UPnP fallback announces a second port. Target: `PortMapper.nonce`. Test: the fake gateway keeps its nonce and
  refuses another; `a_renewal_the_gateway_refuses…` asserts `[first, first, first]`.
- [ ] `pcp_map/mod.rs`, `nat_pmp_map.rs:13`, `port_mapper/mod.rs:266`, `listening.rs`. **Bug.** The epoch is in the
  header and read by nothing, and no socket listens on 224.0.0.1:5350 (RFC 6887 §14.1.3): a router that started
  again maps nothing for up to 75 minutes, with nothing logged. Target: `Mapping.epoch`, `PortMapper::hear_gateway`,
  `TurnWait` on a second port. Test: the fake announces a lower epoch; a turn runs at once.
- [ ] `gateway/mod.rs:163-176`. (suspected) A `Refused` or `NatPmpOnly` reply is taken unmatched, and the socket is
  not read empty before a request, so the second answer of a slow gateway is read as the answer of the next renewal.
  Target: `PcpReply { nonce, internal_port, result }` matched on every result; `exchange` drains before its first
  send.
- [ ] `gateway/mod.rs:62,110,123-131`, `upnp_gateway/mod.rs:143,197,213`, `port_mapper/mod.rs:270-277,388-432`.
  `map`, `address` and `delete` have three signatures on two siblings, `stop: &AtomicBool` passes through eleven
  signatures, `Gateway::delete` builds a dummy flag, `nat_pmp_only: bool` sits beside a nonce NAT-PMP does not use.
  Target: `Mapper`, `Turn`.
- [ ] `port_mapper/mod.rs:195,295`: the default gateway is read twice a turn. Target: `Turn.gateway`.
- [ ] `listening.rs:106-115`. (suspected) `TurnWait::hear` reads until `WouldBlock` with no count. Target: one batch
  a wait.
- [ ] `control_schema/mod.rs:8`: `Vec<(String, Vec<String>)>`. Target: `Action`.
- [ ] `port_map/tests.rs:31-42,103-113`, `gateway/tests.rs:141-145`, `net-socket/src/server_socket/tests.rs:16,43-52,90-99`:
  assertions of 200–800 ms of wall clock. Target: each wait blocks on the fake's `Condvar` under a hang guard of
  seconds; the assertion is the order of events.
- [ ] `net-socket/src/udp_port.rs:34,55-59,95-99`: `PollMode::Oneshot` is taken only where `supports_level()` is
  false, which no supported platform returns. Target: `PollMode::Level`, `assert!(poller.supports_level())` in
  `bind`, no `mode` field.
- [ ] `docs/design/11-net-stack/port-map.md`: add the decisions *The mapping's nonce is the mapper's, and the epoch
  is read* and *The UPnP agent takes no proxy* of this proposal.

## Batch 5: Rollback

Files: `net-timeline/src/rollback.rs`, `net-prediction/src/{rollback_plugin,rollback_scan,rollback_check_state,rollback_systems,rollback_setup,locally_predicted,prediction_history,history_receive,tick_period_history,prediction_plugin,prediction_registration,prediction_gate,correction_policy,timeline_switch_plugin,correction,prediction_marker_plugin,prediction_setup,fixtures/steps.rs}`,
new `rollback_check.rs`, `replay_spawns.rs`, `rollback_replay.rs`; `docs/design/11-net-stack/replication.md`.
Root causes: 1, 2, 7, 8.

- [ ] `net-timeline/src/rollback.rs:11`, `rollback_plugin/mod.rs:326-327,361,417-418`, `fixtures/steps.rs:50-52`.
  **Bug, verified.** `Rollback(pub NetTick)` is a public resource with no check: a tick after the present makes
  `run_rollback` shift `LocalTimeline` forward and replay nothing, for good (the crate's own
  `a_skip_despawn_entity_joins_rollback_after_its_spawn` does it and passes on an unrelated assertion), and
  `Rollback(NetTick(0))` at tick 100,000 runs `FixedMain` 100,000 times in one frame. Target: `Rollback::within`,
  `assert!(rollback.tick() <= now)` in the replay; `trigger_state_rollback` goes through the constructor. Tests:
  `within` at `now + 1`, `now`, `now − max`, `now − max − 1`; the test above asks for a tick in the window.
- [ ] `rollback_scan.rs:152-157`, `rollback_plugin/mod.rs:208-227,284-294`, `history_receive.rs:151-178`,
  `prediction_history/mod.rs:302-325`. **Bug, by trace.** A predicted insert the server never makes gets an empty
  `PredictionHistory<C>` and no `ConfirmedHistory<C>`, so it is never compared and a rollback leaves it: the
  component stays on the client for good. Target: `Removed` seeded in both histories at `Add<C>` on a predicted,
  server-held entity. Test: an insert at tick 105 the server refuses is removed by the scan's rollback;
  `a_rollback_keeps_an_insert_that_has_no_confirmed_history` keeps only the case of a component no network
  replicates.
- [ ] `rollback_plugin/mod.rs:772-788`, `rollback_check_state.rs:55-58`, `tests/pre_spawned.rs:244-315`. (suspected,
  traced) A matched pre-spawn stays on the replay list; a rollback to before its tick despawns the client's copy of
  a server entity, Replicon drops the mapping, and the replayed pre-spawn cannot match a spawn already consumed: the
  entity never returns on this client. Target: a match takes the entity off `ReplaySpawns`; the copy the replay spawns is
  expired by `expire_unmatched`, scheduled after the replay (the decision *A matched pre-spawn is the server's
  entity*). Test: the pinning test stops removing `PreSpawned` by hand, asserts `client_copy(0, server_pre_spawn)`
  after the rollback, and asserts that one entity holds the hash at the frame's end.
- [ ] `locally_predicted.rs`, `rollback_plugin/mod.rs:235-250,284-294`. `LocallyPredicted { skip_despawn: bool,
  enable_rollback_after: u8 }` has a third outcome it does not name: one spawned outside `FixedMain` is neither
  despawned nor protected, keeps its live value through a rollback and is simulated again (a projectile at 3 ends at
  8). Target: `LocallyPredicted::{Replayed, Protected}`; `Replayed` outside `FixedMain` panics.
- [ ] `tick_period_history/mod.rs:32-34`, `rollback_plugin/mod.rs:375-379`. (suspected) The rewind takes nothing off
  for a tick with no recorded period while the replay advances it by the current period, so `Time<Fixed>` runs up to
  five periods ahead during a replay inside an app's first ticks. Target: `TickPeriodHistory::period_or`.
- [ ] `rollback_scan.rs:24-44`, `rollback_check_state.rs:35-61`, `rollback_plugin/mod.rs:427,502-503,711-714,753`.
  The check's state is ten fields of options and flags across three resources; each stage `expect`s what the stage
  before should have set, and the kind is stored twice. Target: `RollbackCheck`, `RollbackRequest`,
  `RollbackCheckState` of two fields.
- [ ] `rollback_plugin/mod.rs:476-715`, `tests/mod.rs:239-285,724-1500`. The decision reads nine values through
  seven system parameters in three systems, so ten tests build a client and a server and then neutralize them with
  fake completions and reset resources. Target: `CheckInputs`, `RollbackCheck::decide`; the ten tests become one
  table of `(CheckInputs, Decision, last_processed)` on no app, and one stepper test keeps the wiring.
- [ ] `rollback_plugin/mod.rs:140-845` (848 lines, 13 systems, five responsibilities), `rollback_check_state.rs:23-62`.
  Target: `rollback_check.rs`, `replay_spawns.rs` (`ReplaySpawns` and its six systems, `finalize_local_despawns`
  among them), `rollback_replay.rs`, `prediction_history/restore`, `rollback_plugin.rs` with `build` alone.
- [ ] `prediction_history/mod.rs:209-221,233-250`, `prediction_plugin.rs:52-55,77-82`,
  `rollback_plugin/mod.rs:218-233`. `prune_predicted::<C>` visits every history each frame (8,000 binary searches a
  frame at 400 units and 10 components, about 0.1 ms, estimated) though a stale front is harmless; the restore
  clones each state twice. Target: the cut inside `update`; one clone. `prune_confirmed` stays (11-net-stack/replication.md, Each
  frame prunes every diff receiver to its history's front).
- [ ] `prediction_history/mod.rs:89-136`. Six mutators are `pub` with no caller outside the crate, and `add_state`'s
  order is a `debug_assert!`, so a release build's out-of-order `add` breaks every binary search silently; `get` is
  at-or-before where `ConfirmedHistory::get_state_at` is exact. Target: `pub(crate)`, `get_at_or_before`.
- [ ] `timeline_switch_plugin/tests.rs` (26 tests, no schedule ever runs), `correction/tests.rs:225`,
  `tests/mod.rs:357-360,1604-1617,1660-1663,1698-1701`, `tests/pre_spawned.rs`. No timeline switch runs in a
  schedule; `correct_custom` is exercised only by its panic; three rollback tests apply their expected state by hand
  before the rollback, so the restore's removal of a live component has no test; no rollback over an unmatched
  pre-spawn; one test asserts nothing. Target: one stepper test a switch direction; one for `correct_custom`; one
  over an unmatched pre-spawn; the three lose their manual writes; the last asserts no rollback ran.
- [ ] `tests/mod.rs:204` and the eight restore tests (`:291,340,476,522,597,1496,1652,1689`),
  `timeline_switch_plugin/tests.rs:466-513,694-725`, `prediction_marker_plugin/tests.rs:359`,
  `prediction_setup/tests.rs:23,34`. 24 of 34 tests start from a connected pair the assertions never read; the
  restores that assert one value are rows of one table on the bare `rollback_world`; two helpers differ in three
  lines; three tests sit in the wrong crate or test a dependency. Target: the table; one helper;
  `reinserting_replicate_creates_no_duplicate_entity` to net-replication; the `ServerMutateTicks` test deleted.
- [ ] `rollback_systems.rs:9-18`, `rollback_plugin/mod.rs:209-210,271,705-710`, `rollback_setup.rs:7,13`,
  `prediction_registry/mod.rs:94`, `rollback_check_state.rs:96-100`, `prediction_history/tests.rs:366-367,461-462`.
  Docs that describe code that moved. Target: corrected or deleted.
- [ ] `correction_policy.rs:57-69`, `prediction_registration.rs:62-109`, `prediction_gate/mod.rs:6`. Two names for
  one constructor; the same three `set_marker_fns` calls twice; a forwarder with one caller; a module directory for a
  three-line `const fn`. Target: `CorrectionPolicy::exponential` alone; `set_receive_fns<C>(app, history, initial)`;
  `PredictionSetup::predicts`.
- [ ] `docs/design/11-net-stack/replication.md`: add the decisions *A rollback is made inside its window, and the
  check's decision is a pure function*, *Absence is seeded in both histories…* and *A matched pre-spawn is the
  server's entity* of this proposal.

## Batch 6: Replication on Replicon

Files: `net-replication/src/{client_replicon_plugin,client_replication_plugin,server_replicon_plugin,server_send_plugin,app_filter_ext,detached_bit,visibility_bits,control_plugin,network_visibility_plugin,despawn,delayed_despawn,confirmed_tick_map,component_registration,hierarchy_send_plugin,hierarchy,interpolation_yield,controlled_by,inheritance_plugin,pre_spawned_plugin,pre_spawned_receiver,deferred_entity_commands,replication_target}`,
`net-interpolation/src/interpolation_plugin/mod.rs:77-89`, `net/src/sim_server/data_filter/mod.rs:288`,
`docs/design/11-net-stack/replication.md`, `docs/design/10-replication-audiences.md`. Root causes: 2, 5.

- [ ] `client_replicon_plugin/mod.rs:103-112`, `confirmed_tick_map/mod.rs:262-264`,
  `history_diff_receiver/mod.rs:166,197,203`. **Bug.** A component or a diff that does not decode returns `Err` to
  Replicon, which logs one `error!` and drops the rest of the message; the updates channel is reliable, so the client
  stays linked with a world that differs from the server's for good. The doc of `unlink_faulty_server` promises the
  unlink. Target: `ReceiveFaults` in Replicon's global storage, counted where the stack's write function
  returns the error, and read by `unlink_faulty_server` beside the map's own. Test: an update with a truncated
  component unlinks the server.
- [ ] `despawn/mod.rs:25-27`, `net-interpolation/src/interpolation_plugin/mod.rs:77-89`. **Bug** (needs
  `Interpolated` entities, which no production caller makes yet). Replicon sends one despawn for a visibility loss
  and a real despawn; an entity hidden and shown again inside the interpolation delay is written into while its
  `DelayedDespawn` waits, then despawned, and stays invisible on that client until the next hide and show. Target:
  `DelayedDespawn.message_tick`, `is_revoked_by`; the system removes the component instead of the entity. Test: hide
  and show within the delay; the entity lives and takes its later mutations.
- [ ] `server_replicon_plugin/mod.rs:145-191` (`:149`, `:168`), `:114-138`. **Bug.** The detach bit is a
  `VisibilityFilter` written by hand as three observers whose sweeps skip `Disabled` entities: a disabled rider is
  not hidden at a detach, and one hidden at the detach and disabled at the re-attach stays hidden for good. Target:
  `ToSenders`, with `ReplicationSender` immutable as Replicon's `ClientComponent` asks. Test: a disabled twin beside
  each entity of the detach tests.
- [ ] `hierarchy_send_plugin.rs:93-108,147`, `interpolation_yield.rs:32-47`, `controlled_by.rs:53-63`,
  `client_replicon_plugin/mod.rs:225`, `inheritance_plugin/mod.rs:160-178,249-250,269-270` (the last suspected).
  **Bug.** Queries that must act on every replicated entity have no `Allow<Disabled>`: a disabled child never gains
  `ReplicateLike` (the walk runs again only on `Changed<Children>`), a prediction target written on a disabled rider
  leaves the yield mirror stale, a `Link`-lifetime entity outlives its link, a disabled received entity survives a
  disconnect. Target: `AnyReplicated` in each. Tests: each server fixture spawns a disabled twin, as
  `room_plugin/tests.rs:175-178` does.
- [ ] `app_filter_ext.rs:29-31` and its seven callers. `add_filter` works around `bevy_replicon` 0.45.2; the
  workspace pins 0.45.11, whose three observers read disabled entities (`server/visibility.rs:116,163,214`), and
  replication.md's own condition for the removal is met. Cost today: 84 extra observers on the server, each a second
  evaluation at every link admission. Target: `add_visibility_filter`; `app_filter_ext.rs` goes; replication.md, "A
  filter reads a disabled entity for every link" shrinks to its test.
- [ ] `server_send_plugin/mod.rs:60-66`, `control_plugin/mod.rs:13`, `visibility_bits.rs:60`, `detached_bit.rs:20`,
  `room_plugin/mod.rs:53`, `net/src/sim_server/data_filter/mod.rs:77-122`. Replicon's 32 scopes are all taken, 10 by
  the stack and 22 by the sim's kinds, so the next kind or filter panics at server start; seven of the stack's ten
  serve features no app calls. `10-replication-audiences.md:8` states the bound as 32 kinds. Target:
  `STACK_FILTER_SCOPES`, the opt-in plugins out of `ServerReplicationPlugins`, a test of the built server that
  asserts the count; the document says "32 less the stack's own".
- [ ] `pre_spawned_plugin.rs:66-85,103`, `client_replicon_plugin/mod.rs:145-147,225,238-243`,
  `pre_spawned_receiver.rs:56-68`. (the two leaks suspected) A pre-spawn made while a client has no link gets no
  expiry; the unmatched pre-spawns at a disconnect stay in the world; two observers run one cleanup. Target: the
  listing observer in `ClientReplicationPlugins`, `PreSpawnedReceiver::expire_all` at the disconnect,
  `cleanup_despawned_pre_spawn` goes.
- [ ] `confirmed_tick_map/mod.rs:42-50,119-132`. The tick of the message in hand is stored in a 256-entry window and
  searched back at each write, with a `late` slot for the one case the window misses and an `AtomicU64` because the
  search runs under a shared borrow. Target: `ConfirmedTickMap.applying`; the unmapped count moves to `ReceiveFaults`.
- [ ] `deferred_entity_commands/mod.rs:19-20,85-88,164-166`. (failure mode suspected) "At most one insertion of a
  component in each apply" is a sentence: two inserts of one component reach Bevy as one bundle with the component
  twice, which panics inside the flush, and insert-then-remove leaves the component. Target: `apply_to`, last op
  wins. Test: insert twice, insert then remove.
- [ ] `client_replicon_plugin/mod.rs`, `client_replication_plugin.rs:24-27`, `client_replication_plugins.rs`.
  `ClientRepliconPlugin`, `ClientReplicationPlugin` and `ClientReplicationPlugins` differ by a letter group, and
  neither side's pair splits as the other's. Target: `ServerBridgePlugin` / `ClientBridgePlugin`, `ServerSendPlugin`
  / `ClientReceivePlugin`; `expire_unmatched_pre_spawns` scheduled by the plugin that defines it.
- [ ] `replication_target.rs:228-376`, `hierarchy/tests.rs`, `server_send_plugin/tests.rs`. Tests sit under modules
  they do not test (148 lines of tick tests under `ReplicationTarget`; 1,056 lines of plugin tests under 67 lines of
  rule functions). Target: each under the module it tests; the end-to-end cases in a module of their own name.
- [ ] `client_replicon_plugin/tests.rs:17-90`. Two disconnect tests on one fixture, the first asserting the opposite
  of its name. Target: one test with both halves.
- [ ] `bench.rs:86-136`. The bench is one archetype, every entity visible to every client, so no cost this crate
  adds is measured. Target: a case with rooms and a predicted component. (Run only on request.)
- [ ] `docs/design/11-net-stack/replication.md`: add the decisions *Every "this link, this entity" gate is a
  Replicon filter…*, *The stack takes three of Replicon's 32 scopes…* and *A write function counts a peer's faults
  in Replicon's storage* of this proposal.

## Batch 7: Timelines and sync

Files: `net-timeline/src/{timeline,timeline_setup,network_timeline}.rs`, `net-sync/src/*`,
`net-interpolation/src/{interpolation_timeline,interpolation_timeline_plugin,interpolation_setup,interpolation_state}`,
`net-replication/src/hello_plugin/mod.rs:25,56-59`, `net/src/sim_client/mod.rs:805-815`,
`docs/design/11-net-stack/time.md`. Root causes: 3, 6.

- [ ] `net-sync/src/remote_timeline.rs:114-127,192-200,221-239`. **Bug** (estimate traced; the effect on a match not
  run). The estimate advances by real time and is corrected by an EMA alone (gain 1/10 to 1/50), so it follows a
  standing or jumped server with a lag of 9 to 49 sample intervals: a paused local match (every console match starts
  paused) leaves the client's estimate 0.9 s ahead at 100 Hz, read at the unpause as a step forward and then repeated
  backward resyncs. Target: `RemoteTimelineSetup.step`, `RemoteCorrection`, the threshold `max(step, 4 ×
  jitter)`. Tests: a remote held still for 20 samples stays within the threshold; a jump of 30 ticks is one
  `Stepped`; samples that scatter by three times the jitter step nothing.
- [ ] `net-interpolation/src/interpolation_timeline/mod.rs:47-55`. **Bug** (latent: no production code registers a
  delayed rule). The objective trails the server's present by `delay + margin` with no latency term, but the newest
  data is `RTT/2` older: at 30 Hz and 2 ms of jitter the buffer runs dry for part of each interval past an RTT of 96
  ms and for all of it past 163 ms. Target: `RemoteTimeline::newest_data`. Test: the objective at RTT 0, 100 and
  200 ms; a history sampled through a link with latency always finds a successor.
- [ ] `net-replication/src/hello_plugin/mod.rs:25,56-59`, `net-interpolation/src/interpolation_setup.rs:49-52`,
  `interpolation_state.rs:18`, `interpolation_timeline/mod.rs:104`. **Bug** (latent). The server's timer defaults to
  zero, sent as the interval; the client reads zero as an interval, as "no hello yet" and as "link reset", and the
  delay becomes 5 ms where updates arrive a tick or a frame apart. Target: `remote_send_interval: Option<Duration>`,
  `InterpolationSetup::delay` with `max(send_interval, one tick)`. Tests: `receive_sender_hello` at the default; no
  sync before the hello.
- [ ] `net-interpolation/src/interpolation_timeline_plugin.rs:68-134` against
  `net-sync/src/local_timeline_sync_plugin.rs:119-123`. The interpolation sync has no pause guard though its advance
  stops, so a paused timeline takes resyncs; it reads `Time<Real>` where time.md, "One clock per app" names `Clock`.
  Target: the run condition on `SyncSystems::Sync`; `Clock`. Test: both sync systems skipped while paused.
- [ ] `net-sync/src/local_timeline_sync_plugin.rs:62-80`. `Time<Virtual>`'s speed has two writers told apart by
  float equality (`ComposedSpeed`): an app that sets the speed the sync last wrote loses its write. Target: the sync
  is the one writer.
- [ ] `net-timeline/src/timeline.rs:14-18`, `network_timeline.rs:15-59`, `net-sync/src/timeline_sync.rs:22-113`,
  `sync_sample.rs`, `remote_timeline.rs:50-52`, `net-interpolation/src/interpolation_setup.rs:55-57`. `Timeline<T>`,
  `TimelineSetup`, `NetworkTimeline`, `TimelineSync` and `SyncSample` have no generic consumer (no bound names
  either trait); fields are reached through two `Deref` levels, and six trait methods exist so two default methods
  reach three fields both implementors declare alike. Target: `SyncController`, concrete `RemoteTimeline`,
  `InterpolationTimeline`, `LocalTimelineSync`.
- [ ] `net-sync/src/sync_setup.rs:13-37,43`, `net-interpolation/src/interpolation_setup.rs:37-50`. Public fields
  with rules nobody checks: a `speedup_factor` at or under 0.5 panics in `Time<Virtual>::set_relative_speed` frames
  later, a negative or NaN ratio in `Duration::mul_f32`; a field and a method both named `jitter_margin` in
  different units; two routes to one value. Target: `SyncSetup::new`, `SyncMargins`, `InterpolationSetup::new`.
  Tests: each refused value panics at the constructor.
- [ ] `net-sync/src/link_estimator.rs:76-85`: three arms where the first is what the last computes. Target: `if
  interval.is_zero() { ZERO } else { overrun % interval }`.
- [ ] `net-sync/src/local_timeline_sync/tests.rs`: the four-field `SyncSample` literal ten times (it goes with the
  type). No test runs `sync_timelines` or `sync_timeline` as a system: the pause skip, a frame without a packet, the
  reset on a topology change, the interpolation slew and resync. `RttEstimatorEwma`: no lasting rise through the
  clamp, no fall. Target: those cases, on the concrete types.
- [ ] `net-interpolation/src/interpolation_setup.rs:29`. The default ratio is 1.2: with one update lost the
  neighbours are two intervals apart, and the buffer is dry for 0.8 of an interval. Target: 2.0 (the decision *The
  interpolation delay is two send intervals*). Test: with every other update dropped, a history sampled at the
  objective finds a successor at each frame.
- [ ] `docs/design/11-net-stack/time.md`: add the decisions *The remote estimate steps past a threshold and slews
  inside it*, *The interpolation objective is anchored to the newest data* and *The interpolation delay is two send
  intervals* of this proposal.

## Batch 8: Server session state

Files: `net/src/sim_server/{mod,offering,door,replay_door,lobby,spectators,server_match,pending_restore,pending_replay,sim_server_world,receipts,server_console}`,
new `seat.rs`, `server_session.rs`, `admission.rs`; `source/crates/session/host/src/{server/player_link,server/player_slots,server/server_phase,match_clock,messages/offer}.rs`,
`net/Cargo.toml:98`, `source/crates/session/host/Cargo.toml:58`; `docs/design/08-sessions.md`. Root causes: 1, 2, 4, 5.
(`SessionOffer` goes by reference through `MultiMessageSender` until *One send route for messages* renames it.)

- [ ] `source/crates/session/host/src/match_clock.rs:63-66`, `client/join_state/mod.rs:433-503`,
  `source/crates/base/common/src/tick.rs:31-33`, `net/src/sim_client/mod.rs:801`. **Bug, verified.** `MatchClock`
  derives `Deserialize` unchecked and `sim_tick` adds through `expect("tick numbers exhausted")`: a server that
  sends `MatchStart { clock: MatchClock { start: 0, first: Tick(u64::MAX) } }` aborts each client at its first fixed
  tick. Target: `MatchClock::new`, `Deserialize` through it; `JoinState::start` refuses a `player_slot` or `team`
  outside the answered terms with a `Loss` case. Tests: the clock at `u64::MAX − u32::MAX` and one past; a
  `MatchStart` with a slot outside the terms.
- [ ] `net/src/sim_server/offering.rs:62-82,104,150-171`, `door.rs:200,245,280,297`, `lobby/mod.rs:349,405,419`,
  `replay_door.rs:138`, `spectators/mod.rs:80,97`, `mod.rs:483`. A link's seat is seven components and two table
  entries, each transition removing its own subset, so states no document names are built (a failed player link
  keeps `Joined` and `Offered`; a refused link keeps `Offered`). Target: `Seat`, set through its `EntityCommand`;
  `Seat::derive` and `Seat::retire` write what follows, `Seat::tell` sends the start. Tests: each transition leaves
  exactly the components its seat implies; a link that despawns leaves no entry in `PlayerSlotLinks`.
- [ ] `net/src/sim_server/mod.rs:148-149,169-176,186-189,200-213,263-264,294-308,511-534`,
  `sim_server_world/mod.rs:113-129,170`. The phase is a Bevy state plus fourteen optional resources, gated twice;
  an ended session is `Running` with a result in the log, so six systems carry `session_running` and `sim_tick_due`
  takes two `Option<Res<_>>`. Target: `ServerSession`.
- [ ] `net/src/sim_server/door.rs:82-100,372-412`, `lobby/mod.rs:262-277,382-426`, `replay_door.rs:40-57,89-151`,
  `offering.rs:290-297`, `source/crates/session/host/src/server/player_slots.rs:10`. The door exists three times
  behind a trait for a closed set, declared in `host` with every implementation in `net`. Target: `Admission`,
  `Places`.
- [ ] `net/src/sim_server/door.rs:270-287`, `net/src/sim_client/mod.rs:127,655-665`. `LeaveMatch` is read from placed
  players alone: a spectator's, a lobby player's or a replay viewer's is decoded and dropped; and only a bot sends
  it, so a player who closes the window holds the slot for the 60 s grace. Target: any seated link's `LeaveMatch` is
  answered (`Seat::Player` logs `Leave`, any other closes with `CloseCode::Left`); the window client's exit inserts
  `LeaveRequest` and waits a frame (in `source/crates/apps/client`, outside the scope: in the issue log). Test: a spectator's `LeaveMatch` closes its link.
- [ ] `net/src/sim_server/server_match.rs:38,116-209,216-252,280-332`, `pending_restore.rs:69-99`,
  `pending_replay.rs:42-73`. `ServerMatch` lives for one call; the clock's start is written three times,
  `Receipts::new` twice, the "gone from now" loop twice, and the two `run`s are one function around two begins.
  Target: `LiveMatch::begin`, `ReplayMatch::begin`, `ServerSession::open_waiting`, `LiveMatch::gone_from_now`,
  `MatchClock::rebase`.
- [ ] `net/src/sim_server/mod.rs:519-546`, `pending_replay.rs:76-99`. The sim tick has three sources held by a
  `debug_assert_eq!`, and a replay at its end runs `ReplayEnd::hold` each fixed step and each frame, forcing the
  shared `Pace` sixty times a second. Target: `SimTick` written from `MatchClock`; `ReplayMatch.ended`.
- [ ] `source/crates/session/host/src/messages/offer.rs:12-17`, `net/src/sim_server/offering.rs:52,238,280-284`.
  `SessionOffer` serializes an `Arc<SessionTerms>` through serde's `rc` feature: the sharing the type states does
  not survive the wire. Target: `SessionOffer { terms: SessionTerms }`, `Offering.offer`; the feature goes from both
  manifests.
- [ ] `net/src/sim_server/offering.rs:37-39,246-284`. (suspected) The offer is sent again every second on an ordered
  reliable channel, against a loss its comment names and the stack does not show. Target: first a stack test, "a
  message sent on a reliable channel of a `Connected` link arrives", with the packet arriving before the client's
  protocol check passes; if it holds, `Offered.sent`, `resends_at` and
  `an_unanswered_offer_goes_again_a_second_after_it_went` go; if it fails, the defect is the stack's and is fixed
  there.
- [ ] `net/src/sim_server/server_match.rs:250`: `FrameStart` inserted by `begin_replay` is never read (it goes with
  `LiveMatch.frame_start`). `source/crates/apps/client/src/connection.rs`, `Connection::link`: its doc says a new
  link after each load; a load keeps the link.
- [ ] Gaps: `record_inputs` on `InputError::LogFull` (`mod.rs:445-447`); `ServerConsole::refuse_links` for a link
  that never joined. Target: a case each.
- [ ] `docs/design/08-sessions.md`: add the decisions *A link's seat and the server's phase are each one enum* and
  *What follows from a seat is written by its hooks, and told by an observer* of this proposal.

## Batch 9: Audiences

Files: `net/src/sim_server/{data_filter,spectators,viewer,kind_shows}`, `net-replication/src/component_scope.rs`,
`docs/design/10-replication-audiences.md`. Needs: *Replication on Replicon* (`add_filter` is gone, the scope count
is pinned), *Server session state* (`Seat`). Root causes: 2, 5.

- [ ] `net/src/sim_server/spectators/mod.rs:87-100`. **Bug, verified.** `choose_teams` inserts `Viewer` without
  comparing it with the one held; each insert re-enters the rooms and re-evaluates every filter, so a spectator that
  sends the teams it already watches each frame costs the server about E·(1 + F) evaluations and hash writes a frame
  (22,000 at E = 2,000, F = 10) for a 35-byte message. Target: `Seat`'s `EntityCommand`, which skips an equal seat. Test: the same
  `WatchTeams` twice; the second runs no filter.
- [ ] `net/src/sim_server/data_filter/mod.rs:287-378`. Each of the 22 kinds registers four observers of its own, 44
  of them on `Insert<Owner>` or `Insert<Team>` of any entity, and a spawned entity's filter of each kind is written
  three times after it comes closed: 4·F·K evaluations a unit where 2·F·K is the least (320 against 160 at F = 10,
  K = 8; 32,000 for a wave of 100). Target: `FilterKinds`, `DataFilter::settle`, four observers in all.
- [ ] `net/src/sim_server/data_filter/mod.rs:130-177`. `KindScope<K>::visibility_scope` builds Replicon scopes from
  Replicon's registry in the session's glue, the one use of Replicon outside `net-replication`, and walks the
  release's state list once a kind. Target: `ComponentScope` in `net-replication`; one walk that fills the 22 scopes
  by `C::KIND`.
- [ ] `net/src/sim_server/data_filter/mod.rs:50-55,77-122`, `docs/design/10-replication-audiences.md:8,11-28`.
  `register_kinds` asserts nothing of Replicon's bound, and the document's table lacks `riders`. Target: an
  `assert!` in `DataFilters::register` with both counts in its message (`kinds + STACK_FILTER_SCOPES + the opt-in
  plugins' <= 32`); the table gains `riders`.

## Batch 10: The pass owns the IO

Files: `net-packets/src/{datagram_io,endpoint_runtime,endpoint_core,emulated_wires,close_packet_session,fixtures/plain_host}`,
`net-socket/src/udp_io.rs`, `net-endpoint/src/{endpoint,packet_session_link,frame_wake}`, `net-emulator/src/{emulated_network,emulated_direction,link_conditioner,wire_clock}`,
`net/src/udp_links.rs`, the endpoint tests and benches, `docs/design/11-net-stack/packet-session.md`. Needs:
*Establishment* (it adds `EndpointCore::stop`).
Root cause: 4. This batch carries out packet-session.md, "The IO thread sends, planned".

- [ ] `net-packets/src/datagram_io.rs:27-52`, `net-socket/src/udp_io.rs:35-42,99,129-160,173`,
  `net-packets/src/emulated_wires.rs:23-27,77-81`. `DatagramIo` is `&self` and `Sync` for a value one thread
  drives: `UdpIo` holds `Mutex<Reads>`, `Mutex<Events>`, `Mutex<Vec<u8>>`, `EmulatedWires` a `Mutex<ByteArena>`, and
  the frame's send and the IO thread's send wait on `joined` across every `sendmsg` of a batch (160 items at 2–5 µs,
  0.3–0.8 ms, estimated). Target: `DatagramIo` with `&mut self` and `type Handle: IoHandle`; `Pass<Io>` owns the
  IO; `UdpIo` and `EmulatedWires` hold no mutex but `EmulatedWiresHandle.added`.
- [ ] `net-packets/src/endpoint_core/mod.rs:75-87,178,232,270-276` and readers `:281,317,650,668,684,727`; setters
  `net-endpoint/src/endpoint/mod.rs:101,220,252,262-263`, `fixtures/plain_host.rs:67,110,143,150`. The core stores a
  clock eight call sites set; on the OS clock `hand_over` and `take_over` read it once a link under the lock. Target:
  every `EndpointCore` entry takes `now`; `EndpointTime` goes.
- [ ] `net-packets/src/endpoint_runtime/mod.rs:26,43,49-51,85-88,131-137`, `net-endpoint/src/endpoint/mod.rs:253`.
  `host_wake: OnceLock<Arc<Signal>>` is set on the line before its only reader starts, and read under a second lock a
  hold. Target: `EndpointRuntime::run(origin, pass, host_wake)`, `HoldRest.host_due`.
- [ ] `net-packets/src/endpoint_core/mod.rs:102-109,549-560,622-630`. `Peer` holds its carry as `carrier:
  Option<C>`, `carried: bool`, `mtu: usize`, builds `(Some, true, 0)` for a client, and is right only because both
  hosts read the news before the hand-overs. Target: `Carry<C>`, `Peer.mtu` from the pass, `News::Linked.mtu`.
- [ ] `net-endpoint/src/endpoint/mod.rs:53-57,244-262`. The driver is an `Option` filled at the first frame, and the
  pass's scratch sits beside it whichever thread runs the pass. Target: `Driver::{Frame(Pass), Thread(Worker)}`.
- [ ] `net-packets/src/endpoint_core/mod.rs:36-40,66-70,206-215,441-453`, `establish.rs:82-91`. The routing mode is
  stated three times; an establishment with a path check that hands over `route: None` makes a session no datagram
  finds. Target: `Routes`.
- [ ] `net-packets/src/fixtures/plain_host.rs:147-226` against `net-endpoint/src/endpoint/mod.rs:126-244`. The
  frame's steps are written twice and already differ (the engine hands a new server link over at once). Target:
  `Host<C>`, `EndpointRuntime::frame_start` / `frame_end`; `PlainHost` and `EndpointHost` implement `Host` and hold
  no step of their own.
- [ ] `net-endpoint/src/endpoint/mod.rs:206-244`, `endpoint_runtime/mod.rs:97-109,153-161`. The frame thread sends:
  a `sendmsg` a peer on the frame (1.5–3 ms of a 16.7 ms tick at a thousand clients, the design's own figure), and
  `close` allocates a `Vec` a call. Target: `frame_end` and `close` seal into the core's `outbound` and wake; the
  pass sends.
- [ ] `net-emulator/src/emulated_network/mod.rs:34-39,89-98,194-200`, `emulated_direction.rs:51,75,87-109`. The
  wire's time is three fields guarded by an `assert_eq!`, and a `Duration` in the API against an `Instant` inside,
  four conversions in one file. Target: `WireClock`, `Instant` throughout.
- [ ] `net-emulator/src/link_conditioner.rs:15-48`, `emulated_direction.rs:19-21,60-70,96-119`. Both wrap a
  `LinkModelRun` and a `ReadyBuffer` and repeat admit-push-copy and pop-due. Target: `EmulatedDirection.queue:
  LinkConditioner<Bytes>`, `Admitted`.
- [ ] `net-endpoint/src/endpoint/tests.rs:452-468`. `a_stalled_app_keeps_its_link` sleeps 400 ms and passes only if
  two threads were each scheduled within 200 ms. Target: both endpoints on a driven clock stepped past the idle
  timeout; `a_real_clock_runs_the_pass_on_a_thread` keeps the OS clock's case.
- [ ] `net-packets/src/endpoint_core/tests.rs:35-130,362-393`, `endpoint_runtime/tests.rs:103-130`, and `Bound` in
  net-endpoint's tests: five test establishments spell six methods to vary one. Target: one scripted establishment in
  `net-packets/src/fixtures` (what `unknown` establishes, what `poll` establishes, whether it checks paths, the read
  cost).
- [ ] `docs/design/11-net-stack/packet-session.md`: "The IO thread sends, planned" becomes the decisions *The pass
  owns the IO*, *The endpoint core takes `now`* and *The frame holds the pass until a thread takes it* of this
  proposal.

## Batch 11: Link and connection lifecycle

Files: `net-link/src/{server,link_state}.rs`, `net-connection/src/{client_connection_plugin,server_connection_plugin,client,connection_state}`,
`net-endpoint/src/endpoint/mod.rs` (`EndpointHost::linked`), `net-core/src/peer_id.rs`, callers of `Server`'s link list,
`docs/design/11-net-stack/connection.md`. Needs: *The pass owns the IO* (`Host::linked`, `Host::moved`), for its
PeerId item alone. Root causes: 1, 5.

- [ ] `client_connection_plugin/mod.rs:82-94` against `server_connection_plugin/mod.rs:166-186`. **Bug.** `Disconnect`
  on a `ClientOf` waits for `Last` "so that the packets sent this frame leave first"; on a `Client` it unlinks at
  once and `Unlinked::on_insert` clears the queues, so a client's last payloads of the frame never leave.
  `Disconnecting` is a state no code gives a client. Target: `ConnectionPlugin`'s one `Disconnect` observer and one
  `Last` system for both sides. Test: a client sends and disconnects in one frame; the server receives the message.
- [ ] `client_connection_plugin/mod.rs:35-50`, `server_connection_plugin/mod.rs:58-92,115-143`, `client.rs:16-27`,
  `net-link/src/server.rs:38-49`. A `LinkOf`'s lifecycle is driven by two plugins, one named for the other side; the
  first state comes by a hook, a hook plus a system, and an observer that inserts the same value again; link markers
  exclude each other in `on_insert`, connection markers in `on_add`. Target: `ConnectionPlugin`, `ClientPlugin`,
  `ServerPlugin`; `exclusive<S>`; one observer a layer for the first state.
- [ ] `net-link/src/server.rs:29-35,75-127`. `Server` is the marker and the relationship target, so `LinkOf`
  implements `Relationship` by hand through `set_risky` and `collection_mut_risky`, a copy of Bevy's hook less one
  line. Target: `Server`, `Links`, derived `LinkOf`.
- [ ] `server_connection_plugin/mod.rs:125-141`, `net-endpoint/src/endpoint/mod.rs:164-169`. (suspected) A server
  link is named `PeerId::Address` of the address it first came from, which a NAT rebinding makes untrue and a second
  client behind the same NAT can repeat: `Connected::on_add` overwrites the first's `peer_map` entry. Target:
  `PeerId::Session`, `Host::moved` from `Peer.told`. Tests: two sessions from one address, two peers in the map; a
  validated move writes `RemoteAddress` at the next frame, once.
- [ ] `docs/design/11-net-stack/connection.md`: add the decisions *`Server` is a marker and `Links` the relationship
  target*, *The markers stay the one state; one hook excludes…* and *A move is not news* of this proposal.

## Batch 12: One send route for messages

Files: `net-messages/src/*`, `net-transport/src/{transport,transport_plugin,protocol_check}`, `net-core/src/type_mapper.rs`,
`net-replication/src/component_registry.rs`, every caller of `MessageSender`, `EventSender`, `MultiMessageSender`
(`net/src/sim_server/*`, `net/src/sim_client/*`, `source/crates/session`), `docs/design/11-net-stack/{transport,api}.md`.
Needs: *Receive budget and the two sides of `Channels`*. Root causes: 5, 6.

- [ ] `net-messages/src/message_plugin/mod.rs:429-448`, `link_messages.rs:58-61`, `multi_message_sender/mod.rs:114`,
  `send_queue.rs:70-76,97-121`. **Bug, by trace.** On one channel the wire order is not the call order: senders
  drain type by type in list order, and `MultiMessageSender` stages at the call while `MessageSender` waits for
  `PostUpdate`. `MatchChannel` (ordered reliable) carries seven types through one and `InputAck` through the other.
  Target: `MessageSender` the system param, the one route, staging at the call. Test: two types, and one type by
  what were the two routes, on one ordered channel in one frame arrive in call order.
- [ ] `send_queue.rs:19`, `net-channels/src/channels/mod.rs:185,859-867`. A message crosses three queues, the first
  a queue of its type, and tests and benches enter by `send_mut`, a route production never takes. Target: the
  typed `SendQueue<M>` goes, so a message is staged once and buffered once; the tests send through `Channels::send`
  and a flush.
- [ ] `message_sender.rs`, `event_sender.rs`, `send_queue.rs:63-67`. `EventSender` and `MessageSender` are one type
  twice, joined by a trait that exists for that; the multi sender differs from both in its writer, its direction
  check and what it does with a link that is not connected. Target: one `MessageSender`, `Delivery` on the type.
- [ ] `message_registration.rs:42-53`, `message_receiver/mod.rs:73-87,105-113`, `message_plugin/mod.rs:195-205`,
  `message_registry/mod.rs:135`. A receiver is inserted by a boxed command at the first message of its type (an
  archetype move a type at an unpredictable frame, a second delivery path, an `Arc<[ComponentId]>` to remove them at
  disconnect). Target: the receiver a required component of the receiving side; disconnect clears through
  `message_clear_fn`. `a_direction_adds_the_senders_and_not_the_receivers` becomes "…adds the receivers".
- [ ] `net-transport/src/protocol_check.rs`, `transport/mod.rs:59-61,77-80`, `transport_plugin/mod.rs:72-73,124-127,158-160`,
  `net-channels/src/channels/mod.rs:192,262`. The protocol check is held twice (the component and
  `Channels.send_gate`), each transition writes both, and two observers each start it. Target: `Transport.check`,
  `Transport::gate`.
- [ ] `net-transport/src/transport/mod.rs:21-24`. `Transport(pub Channels)` with `DerefMut` hands `link`, `reset`,
  `open_send`, `set_heartbeat` to every app system that wants `send`. Target: `Transport`'s private fields and four
  methods.
- [ ] `serialize_fns.rs:17-22`, `app_message_ext.rs:54-55`, `app_event_ext.rs:47-48`. `Arc<dyn Any>` for a `Clone`
  no production code calls, and two fn pointers that are the same constant at both construction sites. Target:
  `MessageCodec<M>`, `ErasedCodec` over a `Box`; `MessageRegistry` and `ChannelRegistry` lose `Clone`.
- [ ] `net-transport/src/channel_registry/mod.rs:30-35,99-105,139-152,204-206`,
  `message_registry/mod.rs:129-137,220-222,283`, `net-replication/src/component_registry.rs:18`. Each registry is two
  parallel arrays zipped by position, and `name()` answers `"Unknown"` for an id every caller took from the same
  registry. Target: `TypeMapper<K, V>`.
- [ ] `entity_check.rs:11-19`, `replicon_map_param.rs:49`. `dyn EntityCheck` has one implementation, in this crate,
  whose filter the doc says the crate cannot name. Target: `ReceiveMapView::Checked { replicated }`; the test spawns
  one entity with `Replicated` and one without.
- [ ] `link_messages.rs:20-33`. `LinkMessages` holds the endpoint lists, a `Writer` and a `pub` entity map. Target:
  `LinkEntities`.
- [ ] `wire_entity.rs`, `message_receiver/mod.rs:35-45,61-63,114-128`, `remote_event.rs:30-32`,
  `multi_message_sender/mod.rs:30-32`. Dead and stale: `WireEntity` has no caller; private accessors of a private
  field; `has_messages` beside `is_empty`; a `# Safety` section on a safe fn; a doc that says a release build drops
  what the code asserts; two traces for one event. Target: deleted or corrected.
- [ ] `net-messages/Cargo.toml:51`: `bevy_utils/debug` for five log lines where the same files use
  `core::any::type_name`. Target: `type_name`, the feature goes.
- [ ] `message_plugin/tests.rs:60,101,176,256`: an `App` built by hand four times beside the `MessagesStack` stepper.
  Target: the stepper.
- [ ] `docs/design/11-net-stack/transport.md`: "A queued message keeps its channel's type until the flush" is
  replaced by the decision *One send route, at the call* of this proposal; "A link's `Channels` queue its sends in a
  `Vec`" stays. `api.md` gains *A receiver is a required component of its side*.

## Batch 13: Seeds and the swarm

Files: `net-emulator/src/{seed,duplex_model,link_model_run}`,
`net-stepper/src/stepper/mod.rs:299`, `net-stack/src/scenario/{mod,faults,tests,message_log,replication_workload}`.
Root cause: 7.

- [ ] `source/crates/sim/math/src/rng/split_mix64.rs:14-19`, `net-emulator/src/duplex_model.rs:88-90`,
  `net-stepper/src/stepper/mod.rs:299`, `net-stack/src/scenario/faults.rs:46`. **Bug, verified.** The run's one seed
  becomes the faults' generator as it is, each link's by `+ i`, each direction's by `^ 0x9E37_79B9_7F4A_7C15`, on a
  generator whose state is its seed: for a link seed `s` with `s & C == 0` (0, 2, 8, 10 among small seeds; the
  stepper's default is 0) the two directions are one draw apart on one sequence; the faults' six draws are client
  0's first six; client 1 of seed `s` is client 0 of seed `s + 1`. Seven of the default twelve swarm seeds hold such
  a link. Target: `Seed` in `net-emulator`, `Seed::split` at every derivation; `SplitMix64` is not changed. Test: the first 64 draws of a link's two directions, of the
  faults, and of client 1 against client 0 of the next seed, share no value, for seeds 0 to 15.
- [ ] `net-stack/src/scenario/tests.rs:44-56`, `scenario/mod.rs:118,142-145,171-175,214-264`. A swarm seed that
  panics is reported without its seed, its faults or its replay line: `Parallel::map` resumes the panic with its own
  message, and the scenario's lookups `unwrap`. Target: `broken_seed` with `catch_unwind`; the lookups push a
  failure (`try_client_of_entity` exists). Test: a scenario that asserts on seed 9 reports `CAMPFIRE_SWARM_SEED=9`.
- [ ] `net-stack/src/scenario/message_log.rs`, `faults.rs:10-17`, `scenario/mod.rs:138-151,267`,
  `replication_workload.rs:45`. The swarm's workload cannot reach fragments (`SeqMessage` is five bytes, so
  `partial_fragments != 0` is true of nothing), the MTU fault, an unreliable delivery after the heal (the senders
  stop at the heal, so a sequenced channel latched shut would pass), prediction or interpolation under faults, drift
  or a stall, or a reconnection. It has room: 12 seeds run 0.206 s of a 1 s bound. Target: one message past a
  packet's budget on each reliable channel; a tail after the heal in which each unreliable channel delivers at least
  one message; one predicted and one interpolated entity whose confirmed values are compared; `Faults.{mtu,
  drift_ppm, stall}`.
- [ ] `net-stack/src/scenario/mod.rs:207-227,260-263`. `check_backlogs` names an end `"client"` or `"server"` and
  matches on the string with a `_` arm, beside a `LinkDirection` that says the same. Target: match on the
  direction.
- [ ] `net-stack/src/scenario/tests.rs:76-86`: `swarm_seeds(first, count)` has one caller, `(0, 12)`. Target:
  `swarm_seeds(count)`.
- [ ] `net-stack/src/layers/tests.rs:105,139`, `scenario/tests.rs:145,208`, `scenario/mod.rs:17-18`,
  `scenario/wire_cost/mod.rs:29-33`. Four tests wrap their body in `LogCheck::scoped` while their `Stepper` holds the
  process's check; `#[cfg(test)] mod tests` inside a `#[cfg(test)]` module, twice; two doc lines for one constant.
  Target: deleted.

## Batch 14: The test stack and the stepper

Files: `net-stepper/src/{stack,stepper,connection_stack,app_schedule,stepper_setup}`, each `fixtures/*_stack.rs` of
`net-transport`, `net-messages`, `net-replication`, `net-sync`, `net-prediction`, `net-interpolation`,
`net-stack/src/fixtures/full_stack`, `net-stack/tests/alloc`, `docs/design/11-net-stack/testing.md`. Needs: *Seeds
and the swarm* (`Stepper.seed: Seed`), *The pass owns the IO* (`PlainHost` is its `Host`). Root causes: 5, 7.

- [ ] `net-stack/src/layers/mod.rs:37-74` against `net-prediction/src/fixtures/prediction_stack.rs:20-40`,
  `net-interpolation/src/fixtures/interpolation_stack.rs:22`, `net-stepper/src/connection_stack/mod.rs:16-32`,
  `net-stepper/src/stepper/mod.rs:166-179`. **Bug in the tests.** The stack is declared a second time by seven
  delegating fixtures, and the copies parted: `PredictionStack::add_server` lacks the `PredictionRegistryPlugin`
  production adds on both sides, so net-prediction's 146 tests run a server production never builds; the plugin
  order differs; link parts are inserted by hand where production requires them; a diamond needs 21
  `is_plugin_added` guards, the form api.md refuses for production. Target: `Layer`, the `*Layer` types, stacks as
  tuples, link parts as required components.
- [ ] `net-sync/src/fixtures/sync_stack.rs:32-41`. Every full-stack test (the swarm, the canary, the outage test,
  all ten allocation audits) runs with the estimator's sample interval and the heartbeat at zero, ten times
  production's cadence at the stepper's 100 Hz: the `idle` audit measures a link that is never idle, and no fault
  that needs 100 ms between samples can occur. Target: `SyncPace`; `FullStack` takes `Production`.
- [ ] `net-stepper/src/stepper/mod.rs:126-128,146-148,433-437,514,529-531`. The server is `App::new()` and
  `Entity::PLACEHOLDER` until built and again once stopped, and every accessor answers in that state. Target:
  `ServerSlot`.
- [ ] `net-stepper/src/stepper/mod.rs:333-363`, `source/crates/test/net-harness/src/in_process_match/mod.rs:215-229`,
  `match_stack.rs:123-127`, and about ten hand-written bounded loops (`prototype.rs:302-313,394-399`,
  `leak.rs:296-302`, the alloc audit's `replicate_to_client`). "Step until ready" has three forms with three bounds,
  one of them dead. Target: `Stepper::step_until`, `StepperSetup.ready_frames`; `MatchStack::is_ready` the one
  statement of a match's readiness.
- [ ] `net-stepper/src/stepper/mod.rs:535-542`, `in_process_match/mod.rs:577-589`. Every step of every test reads
  `Instant::now()` twice an app and keeps a maximum that three benches read. Target: the bench times
  `Stepper::frame(app)` itself.
- [ ] `net-stepper/src/stepper/mod.rs:405,616-621,644-646`, `in_process_match/mod.rs:77-81`. `Stepper::flush` and
  `Stepper::stack` have no caller; `start_server` is `pub` for two callers in its own file; `End` is `AppId` under a
  second name, 113 uses. Target: deleted; private; `AppId`.
- [ ] `net-stepper/src/connection_stack/tests.rs:20-93`. The connection layer's two tests run on a 70-line harness of
  their own, client and server in one world. Target: `Stepper::new(ConnectionLayer, ..)` with `stop_server`.
- [ ] `docs/design/11-net-stack/testing.md`: "Each layer's `internals` gives its stack on the one below" becomes
  the decision *A test stack is a flat list of layers* of this proposal, and gains *A stream's seed is drawn from
  its parent's, and a seed is spent once*.
- [ ] `net-stack/tests/alloc/fixtures/*`. The allocation audit has no rollback, no interpolated entity, no payload,
  fragment or entity in a message, no lost packet, one client; its budgets name sites by
  `bevy_replicon-0.45.11/src/…`, so a patch bump fails every audit. Target: fixtures for a forced misprediction every
  k ticks, an interpolated entity, a seeded lossy link and two clients; a site is a crate name and a path inside the
  crate.

## Batch 15: Rule registries and interpolation files

Files: `net-interpolation/src/{interpolation_rule,interpolation_fns,interpolation_fn,into_interpolation_fn,member_mode,confirmed_history_fns,interpolation_mode,registered_rule,interpolation_rule_component,interpolation_rule_id,rule_resolution,rule_building,interpolation_registry,interpolation_holders,interpolation_bundle,interpolate}`,
`net-frame-interpolation/src/{frame_registry,frame_holders,frame_source,frame_systems,frame_rule,archetype_set,app_frame_interpolation_ext}`,
`net-prediction/src/prediction_registry/mod.rs`, `net-replication/src/rule_installs.rs`. Root causes: 5, 6, 8.

- [ ] `net-interpolation/src/registered_rule.rs:9,35-38,51-57`, `rule_building.rs:152`,
  `interpolation_registry/mod.rs:28-34,50-56,130-170`, `interpolation_holders.rs:15`;
  `net-frame-interpolation/src/frame_registry/mod.rs:12,25-26,185-205`, `frame_holders.rs:12,58-60,74-112`,
  `app_frame_interpolation_ext.rs:42`; `net-prediction/src/prediction_registry/mod.rs`. The two rule registries write
  five mechanical pieces twice (the filter fn, the filter-state init, the archetype walk, the per-rule sets with a
  `static NOWHERE`, the deferred-install pair), the last a third time in prediction, and one resolution has two
  homes. Target: `RuleFilter`, `ArchetypeSet::EMPTY`, `RuleSets`, `NewArchetypes`, `RuleInstalls`; the refresh a
  method of each holders type.
- [ ] `interpolation_fns.rs:27-31,54-105`, `interpolation_rule.rs:12-15`, `rule_building.rs:136-140`,
  `interpolation_bundle/mod.rs:142`. `InterpolationFns { interpolation: Option<_>, pipeline }` states one choice
  twice and both users `expect` what the type could give; three wrappers carry one rule. Target:
  `InterpolationRule<S>`, `RuleWork<S>`; `.interpolate(rule)`.
- [ ] `interpolation_fn.rs:16-19,43-50`, `net-frame-interpolation/src/frame_source.rs:17-21`,
  `app_frame_interpolation_ext.rs:51`, `net-prediction/src/prediction_registry/mod.rs:30,38,51,147,182`. Four
  `Arc<dyn Any + Send + Sync>` with one holder each. Target: `Box<dyn Any + Send + Sync>`, no `Clone`; the frame
  install reads `Option<(ComponentId, FrameSamplesFn<C>)>` from the registry by reference.
- [ ] The twelve files of one delayed rule (`interpolation_rule.rs` … `rule_building.rs`). Target: five files,
  as the module layout lists; `rule_building.rs`'s seven free functions become
  `InterpolationRegistry::build_component_rule` / `build_bundle_rule`.
- [ ] `net-interpolation/src/confirmed_history_fns.rs:93-132`, `net-frame-interpolation/src/frame_systems.rs:116-143`.
  (suspected; the bench was not run) Both pipelines visit entities whose inputs did not change: at 120 frames and 30
  ticks a second three history passes of four are no-ops (3,000 visits a frame at E = 1,000, C = 3), and the visual
  write maps `(live, live)` each frame for an unframed entity. Target: the history system under a run condition on
  its two inputs; the unframed write a system over `Changed<C>`.
- [ ] `net-interpolation/src/interpolation_registry/mod.rs:256-261`: candidates sorted by priority for each new
  archetype. Target: rules kept in priority order at the seal.
- [ ] `net-interpolation/src/interpolate/tests.rs:63-64,187-283,801-802`, `interpolation_registry/tests.rs:88,500`,
  `fixtures/interpolation_stack.rs:64-87`. Five ways to build an interpolation test app; two `static AtomicUsize`
  call counters where the lerps' values already differ; `both_timelines_sync` asserts the predicate `Stepper::new`
  returned on. Target: one builder with its three options; the values asserted; the assertion deleted.

## Batch 16: Session files and edges

Files: `net/src/sim_client/mod.rs` → `join_link.rs`, `pending_orders.rs`, `predicted_tick.rs`, `received_tick.rs`,
`client_reports.rs`; `net/src/sim_server/mod.rs` → `input_record.rs`, `sim_tick_run.rs`, `journal_commands.rs`,
`server_reports.rs`; `net/src/{local_pace,udp_links}.rs`, `net/src/local/local_server`. Needs: *Server session
state*. Root causes: 2, 4, 7, 8.

- [ ] `net/src/sim_client/mod.rs` (998 lines), `net/src/sim_server/mod.rs` (593 lines). Each holds six or seven
  responsibilities; a child reaches into its parent's private items (`use crate::sim_server::{FrameStart,
  SimServerPlugin, replayed}`), the crate's one cycle; `send_orders` takes fourteen parameters under an `expect`;
  about twenty systems are free functions where the project's rule makes them associated functions of their
  module's type. Target: the files above, each one type with its systems; `OrderSend`; `mod.rs` keeps the plugin's
  wiring.
- [ ] `net/src/sim_client/mod.rs:141,163,204-276,798-815`. (suspected) `PendingOrders(Vec<Pending>)` has no bound and
  fills while the client watches or waits to rejoin, so a rejoin sends orders issued up to three minutes before.
  Target: `PendingOrders` with its `max`; the UI's push systems in a set gated by `is_playing`. Tests: no order is
  pushed while the client watches; a push past `max` drops the oldest.
- [ ] `net/src/local_pace.rs:65-74`, `net/src/sim_server/server_match.rs:259-272`. `Time<Virtual>::max_delta` has two
  writers, one scaling the other's result in integer nanoseconds: on the client the bound is Bevy's 250 ms scaled
  (7.5 ticks at 30 Hz, and 250,000,000 → 124,999,995 → 249,999,997 over one round trip of speed), so it differs from
  the server's nine ticks. Target: `frame_most(rate)`, called at the begin, by `Paced::apply` and by the client
  plugin. Test: the bound after a change of speed and back, as an exact duration, equal on both ends.
- [ ] `net/src/local/local_server/tests.rs:46-51,131-147,185-221`, `mod.rs:104-160`, `net/src/udp_links.rs:71`. The
  local server's one test (0.76 s) sleeps 2 ms a frame under a 10 s wall-clock deadline, because `LocalServer::start`
  always spawns a thread on real time. Target: `LocalServer::app`; the play test steps it on a driven source; one
  short test keeps the thread, the stop flag and the drop.

## Batch 17: Match tests

Files: `source/crates/test/net-harness/{src/in_process_match,src/in_process_setup.rs,tests/*}`. Needs: *The test stack
and the stepper*. Root cause: 7.

- [ ] `tests/{scenario,prototype,leak,spectators,checkpoints,receipts,auras}.rs`. Eighteen of 61 tests run past the
  1 s bound (2.35 s the slowest; the binary sums to 48.9 s), none of them a `scripted_match`: scenarios play 600
  ticks for a claim settled at tick 64; `checkpointed()` is built in three tests; a join burst builds two matches
  identical until the join; `receipts.rs:79,133` sleeps in polls. Target: each scenario cut to the tick of its last
  assertion; the three checkpoint continuations in one test from one fixture; the burst's second rate branched at the
  join; the polls on `step_until`.
- [ ] `tests/scenario.rs` (`a_1v1_through_perfect_links` / `_delayed_links`; the stall test's end positions),
  `tests/prototype.rs` (`a_dead_hero_stays…`), `tests/leak.rs` (both). Pairs that run one script and one set of
  assertions over one parameter. Target: one table-driven test a pair, or the stricter case alone.
- [ ] `src/in_process_match/mod.rs:153-164`. Each match reads its package tree from disk and wraps it in a new
  `Arc`: five reads in `prototype::server_and_replay…`, again at each `restart_server`. Target: `of_mode(setup,
  packages: Arc<ModePackages>)`.
- [ ] `src/in_process_setup.rs:39-45`, `in_process_match/mod.rs:347-362,475-480`. `bots`, `takeover` and
  `visibility` are `&'static str` parsed at each use. Target: the setters parse.
- [ ] `src/in_process_match/bench.rs:36`: `static PICKS_3V3` with no need of an address. Target: `const`.

## Batch 18: Value types and dead API

Files: `net-bytes/src/{var_int,writer,reader,byte_arena}`, `net-core/src/{net_tick,instant}.rs`,
`net-emulator/src/{link_model,probability}.rs`, every `Cargo.toml` of the workspace that enables serde's `rc`,
callers of `NetTick(..)`, `write_varint` and the tests' `at`. Needs: *Server session state* (the last serialized `Arc`
goes there). Root causes: 2, 6.

- [ ] `net-bytes/src/var_int/mod.rs:12-15`, `writer/mod.rs:91-96`. `VarInt::new` checks in debug builds only, and
  `write_varint(u64)` ORs the length tag over the value's top bits: in a release build `2^62 + 2^40` is written and
  read back as `2^40` with no error. No caller passes such a value today; nine call sites state each value twice,
  once for `encoded_len` and once for the write. Target: `VarInt` with `From<u32>` and `TryFrom<u64>`;
  `write_varint(VarInt)`. Test: `2^62 − 1` round-trips; `2^62` is `VarIntRange`.
- [ ] `net-bytes/src/byte_arena/mod.rs:141-171`. `chunked == false` means "no chunk yet" and "the buffer is an
  oversize view's own allocation": a small view after an oversize one abandons its part-used chunk and allocates a
  spare and a chunk though a spare waits (8 KiB every second large message with `Writer`'s 4,096 B chunks), and
  `allocations` counts an oversize `reserve` whether or not it allocated. Target: `Current`. Test:
  `a_message_above_a_chunk_gets_its_own_allocation` asserts the allocation count across large-small alternations.
- [ ] `net-core/src/net_tick.rs:19-33,44-64`. `pub struct NetTick(pub u32)` with `From<u32>` and `Deref<Target =
  u32>`: three ways to the number, every `u32` method leaked (wrapping arithmetic among them, which the type exists
  to forbid), an uneven operator set; 62 non-test lines build `NetTick(expr)` outside the file. Target: `NetTick`
  with a private field, `new`, `get`, the closed operator set.
- [ ] `net-emulator/src/link_model.rs:17-45,86-90,98-101,121-124,215-226`. The builders `debug_assert!` that a `Num`
  is a probability while the same fields are `pub`. Target: `Probability`, private fields.
- [ ] `net-bytes/src/writer/mod.rs:32-36,59-61,85-88`, `byte_arena/mod.rs:48-52,135-137`, `reader/mod.rs:90-92`.
  `Writer::with_capacity`, `Writer::into_bytes`, `ByteArena::with_capacity`, `ByteArena::into_written`,
  `write_u64`, `read_u64` are called by tests and benches alone. Target: deleted, or behind `internals` where a bench
  needs one.
- [ ] `net-core/Cargo.toml:19`, `net-payload/Cargo.toml:16`, `net-connection/Cargo.toml:16`,
  `net-messages/Cargo.toml:42`, `net-interpolation/Cargo.toml:41`, `net-replication/Cargo.toml:46`, and the rest of
  the 44 manifests that enable serde's `rc`. After *Server session state* no serialized type of the scope holds an
  `Rc` or an `Arc`; the feature is the serializer switch that would hide the next one, and Cargo unifies it on for
  every crate while one asks. Target: removed from the seven manifests of the scope; the 37 others are in the issue log.
- [ ] `fn at(millis: u64) -> Instant` in six test modules of net-packets (`received_window.rs:196`,
  `endpoint_core/tests.rs:22`, `sent_packets/tests.rs:4`, `bandwidth_limiter/tests.rs:5`, `packet_session/tests.rs:10`,
  `new_reno/tests.rs:15`); `packet_session/tests.rs:57-64`, `outgoing(token, data)` with a dead parameter beside
  `OutgoingPayload::buffer`. Target: `Instant::from_millis`; `OutgoingPayload::buffer`.
- [ ] `net-stepper/src/fixed_run.rs:11`: `Mutex<Option<Run>>` only makes a `Send` closure `Sync`. Target:
  `bevy_platform`'s `SyncCell` through `resource_mut`.
