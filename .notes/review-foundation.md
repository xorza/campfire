# Review: the foundation's dependency graph and ownership graph

A review of `source/` by the review-modules method, made 2026-12-21 at `37c182e19`. It reads the workspace through two graphs only: which crate requires which, and who owns what at run time, from the base crates to the process roots. The code review of each part is `.notes/review-workspace.md`; its open items are named here as `P<part>-B<batch>` and are not repeated. Paths are relative to `source/`; a design document is named as the code cites it, relative to `docs/design/`.

- **Part 1, the proposal:** the verdict, the root causes, and the target: the dependency graph, the data structures, the ownership graph with every shared-ownership verdict, the call graph, the layout, and the decisions with their sources.
- **Part 2, the plan:** eleven batches as `[ ]` items, most impactful first. Whoever addresses an item deletes it.

## Part 1 — Proposal

### Scope and method

- **The crate graph was built from `cargo metadata`,** not from the documents: 87 crates, each with its kind, its required, optional and dev edges, and its required closure.
- **The ownership graph was built from the code:** every `Arc`, `Rc`, `RefCell`, `Cell`, `Mutex`, `RwLock`, atomic, `static`, `thread_local!`, `OnceLock`, `LazyLock`, `unsafe`, `dyn Any`, `Arc::ptr_eq`, non-send resource and feature gate of the production code was found by search and judged, and one ownership tree was drawn for each process root.
- **Four readers, one each for** the base and the sim; the capabilities' core, the top crate and the edges between capabilities; the network; the session and the process roots. Each finding below was read again at its site during the merge, unless it is marked *suspected*.
- **Nothing was built or run** but `cargo rules`, as this file is a note.
- **A second reading, by the review-proposal method, checked each declaration against its site and each source against its page.** What it dropped is listed under [Checked and kept](#checked-and-kept), and what it changed is in the [Decisions](#decisions).

### Verdict

The large shapes are canonical, and the list is worth stating first, since the question was whether the foundation holds tricks:

- **No cycle, and every ban holds.** The crate graph is acyclic, each proxy is the one crate that names what its ban forbids, and `rhai` is named by `script` alone.
- **The network stack does not depend on the scripts.** No `net-*` crate has `rhai`, a sim crate or a capability in its closure; of the sim's directory it takes `math` only. The question in `.notes/TODO.md` comes from one crate's name (root cause B).
- **`script` at the bottom of the capabilities' core is right.** Scripts are rules inside the deterministic sim; a binding layer above the capabilities would split each module's one declaration and give no binary a smaller closure. A match with no scripts exists at run time, by its role.
- **One match is one `World`, and a local server is a second `App` on its own thread.** Both are forced by a replication library that replicates the world its app holds, and both are the library's own documented shapes.
- **`Module`, `Declarations` and the one walk** have the shape of serde's `Serialize`: a thing describes itself once, through a trait with no default, to any consumer.
- **No mutable global state but what the outside forces:** the allocator, the tracing subscriber and the panic hook, the signal flag, Rhai's hashing seed, and one `LazyLock` catalog that is never written after its walk.
- **The stack's own transport is soundly cut:** the packet session takes `now`, sees its seal and its handshake as trait objects, and the TLS library is named by `net-udp` alone.
- **Every thread is a `Job` of one list, every channel has a bound,** and `Worker` is the join-on-drop pattern with the two escapes its documentation names.

The defects are of six kinds. None needs a redesign: three change the crate graph, one is a robustness bug on the exit path, one changes who owns what, and one is a set of promises kept by convention.

### Root causes

**A. The two rules that guard the graph say less than the graph needs.**
The layer rule writes a partial order as a total order of directory prefixes, and the kind vocabulary has a word for network IO only.

- `crates/test/rules/src/layers.rs:14-29`: the stack sits "between" the sim and the capabilities, though it is beside them. So the rule grants itself an exemption (`STACK_TAKES_OF_SIM = ["campfire-math"]`), and lets any capability require a `net-*` crate.
- The same file tells `crates/network/net-` (index 2) from `crates/network/net` (index 6) by the first matching prefix. A new stack crate named `netcode` would land in the top layer.
- An optional edge passes every layer and kind check, whatever turns it on.
- `problem` is checked for "no engine crate" only. `vitals` requires `platform` for its process half, so `sim`, `script`, `navigation`, `capabilities`, `net-channels`, `net-packets`, `net-udp` and `package-format` carry `libc`, `signal-hook`, `socket2` and `windows` in their closure for a counter.
- `logging` installs the subscriber and the panic hook, starts two threads and reads `argv`, and is declared `problem`; `package-disk` reads directories, holds no ECS, and is declared `glue`.
- `host` requires `logging`, and through it `clap`, for one 40-line type, `LogTap`, against "A binary's start is a crate apart from its events".

**B. The session's top crate is filed and named as the network.**
`crates/network/net` is the session's server and client: the lobby, seats, receipts, the server console, the local and hosted servers, the predicting client. It requires `host`, `runner`, `bots`, `package`, `protocol`, `console`, `capabilities` and `mode`, and names `campfire_script` nowhere.

- Its IO sits behind features that every app turns on (`udp`, `hosting`; `net-stack`'s `emulator`, `udp`), so "a glue crate requires no IO crate" holds on its letter alone, and a feature decides which plugins a public plugin group contains. No command builds either crate with those features off, so `11-net-stack/testing.md:171`, "Every gate builds the code a feature gates off", is false under feature unification.
- Seven crates and the net harness import `bevy_replicon` (`net-replication` in 55 files, `net-prediction` 18, `net-interpolation` 11, `net-messages` 5, `net-stack` 3, the session's top crate 3, `net-despawns` 1), and no rule lists who may. The places where Replicon's assumptions meet the stack's are bridged in five crates. One has a hard ceiling, which a const assert holds: 27 of Replicon's 32 filter scopes are used (`net/src/sim_server/data_filter/mod.rs:376-380`).

**C. A vocabulary type lives with its first user, so each other user inherits that crate's closure.**

- `TlsKey` is in `net-core`: `protocol` requires `net-core` for one alias (`protocol/src/server_listing/mod.rs:6`), and the verifier, the importer, the soak and the Zero Hour check hold `net-core`, `net-bytes`, `bytes` and `bevy_platform` through it.
- `protocol`'s public signatures name `secp256k1::XOnlyPublicKey`, so `runner`, `host`, `client` and `harness` each declare the curve library to name a key.
- `SettingsFile` is in `client-files`, which so requires `protocol`, which puts `secp256k1` and `getrandom` in the importer's build (`P09-B4` moves it; still open).
- `runner` holds a test fixture, `Arena`, as six optional dependencies and a feature, for one test file.
- The OS's random bytes are read by two wrappers of two shapes (`net-core`'s `Random`, `protocol`'s `Entropy`) and by three bare `getrandom::fill` calls in `relays`, whose masks and jitter no seed can fix; the comment at `net-core/src/random.rs:3-5` claims one source.

**D. The exit's bound and the threads' supervision stop short of the largest writers.**

- `exit_due` (`net/src/sim_server/sim_server_world/mod.rs:131-161`) bounds the journal's close, then waits with no bound for the checkpoint thread's snapshot (`host/src/server/checkpoints/mod.rs:132-141`) and writes the published log durably on the frame thread (`host/src/server/session_dir/mod.rs:264-278`).
- A local or hosted server's holder sets a flag and joins the server's thread with no bound (`net/src/local/local_server/mod.rs:49,295-299`, `hosted_server/mod.rs:44,196-200`), on the path of a player's closed window. "An exit waits two seconds for a disk" refuses exactly this.
- The field is `_worker`, and nothing checks it: a server thread that ends while its client plays is seen as a lost link after the idle timeout.

**E. A secret or a shared value has more holders than it has owners.**

- `ServerIdentity` keeps the server's root secret for the endpoint's life (`net-udp/src/server_identity.rs:17-18`), though it is read twice, at construction, to derive the TLS key and the reset key. The root has a second long-lived owner in the crate that parses every hostile packet.
- `Entropy::keypair` and `decode_nsec` are public and return `secp256k1::Keypair`, which is `Copy`, against "A key has one owner".
- `SessionSigner(Mutex<Option<Signer>>)` (`host/src/client/session_signer.rs:9`) is a lock and an option that model a move, because the client is composed by a `Plugin`, whose `build` takes `&self`; the server is composed by a consuming builder and needs none.
- `Pace` is one `Arc` of three atomics doing two jobs, what a player asks and the rate the server sustains (`host/src/pace/mod.rs:14-18`), so a local client holds its server's `sustained_hz`, the "second way to its rate" the design refuses. Its clones in up to seven resources of one world are `P10-B3`'s.
- `ConsoleStdio.lines` is a `Mutex<Receiver<_>>` that its one system reaches by `get_mut` alone and never locks (`host/src/console/console_stdio.rs:143-147`), and `MatchConsole.queues` a mutex of the same kind (`P08-B3`).

**F. A promise of the design is kept by convention where a type or a rule can keep it.**

- "A book is an immutable resource", but `World::resource_scope` hands `Mut<Book>` at four sites (`combat/src/damage_pass.rs:407`, `production/src/trains.rs:276`, `production/src/construction/mod.rs:78`, `progression/src/progression_effect.rs:291`); all four only read, and one `mut` would compile a write.
- "Contracts through `units`" says a capability never writes another's state. The code writes downward, along a need or a use, through the owner's public methods, at about twenty sites; and production's pairing of `HeldPlaces` with `MadeAt` has a second keeper in `airfields` (`P07-B1`).
- `Release::build` names one capability's step, `Navigation::load_map` (`capabilities/capabilities/src/release/mod.rs:279-281`, again at `:592`), the one thing a module does that the walk does not carry.
- A script's unit handle guards a stale row by `debug_assert_eq!` alone (`core/script/src/scripts/view/unit.rs:58-70`): in the build that ships, a handle whose row moved reads another unit, in bounds, inside the deterministic sim. *Suspected* that a script can reach it today; every route out of a call found is closed.
- A view column is default-built with no world, so it fetches its book at its first batch and compares `Arc` pointers at each later one (`core/actions/src/actions_column.rs:75-88`), a fact of the install read each batch.
- `values`' `ecs` feature has an off-state that the kind rule reads for three crates, `package-format`, `package-disk` and `client-files`, and no command compiles it: every binary builds `values` with `ecs` on.
- `Reflect` is derived on 99 types of the stack, behind two features, and nothing linked reads the type registry, against "A feature exists only with a caller and a test".
- The stack's core is given its clock, and the OS's is read beside it (`net-packets/src/shared_core.rs:23`, `endpoint_runtime/mod.rs:115,165`; `net-port-map/src/turn_wait.rs:94,99,108`); the end of the `[patch]` of `bevy_replicon` is a comment; a local or hosted match runs two threads of one name, `net-endpoint`; and `PlainEstablishment` with its two constructors is public for tests alone (batch 9).
- 184 system `Local`s are scratch by convention; no audit or snapshot sees one.
- Five sentences of the design name code that has moved, and the client's decisions sit in the engine core's document (batch 11).

### The dependency graph

Today's layers are a list; the real order is two towers over the base that meet at the session.

```
today (layers.rs, lowest first)              target
0 crates/base/                               roots (apps, test, checks)
1 crates/sim/            math geometry sim   └─ session            + session (was network/net)
2 crates/network/net-    the stack              ├─ capabilities ─ core ─ sim ─┐
3 crates/capabilities/core/                     └─ network ───────────────────┴─ base
4 crates/capabilities/                                                 base: + math, process-vitals, random
5 crates/session/
6 crates/network/net     the session's top   a layer names what it takes; a crate's layer is the
7 apps, test, checks                         longest prefix of its path
```

Edges the target cuts, each with what cuts it:

| Edge | Named for | Cut by |
| --- | --- | --- |
| `vitals → platform` | `ProcessCounts` in the process half | `process-vitals`, a crate of its own |
| `host → logging (→ clap)` | `LogTap` | `LogTap` moves to `log` |
| `host`, session → `ProcessVitals` | the sampler's process section | the port `vitals::ProcessSource` |
| network → `sim/math` | `Num`, `TickRate`, `SplitMix64`, `Rounding` | `math` moves to `crates/base/` |
| `net → net-socket`, `net → relays` (optional) | the hosted server, the lister | the client app composes its hosted server, as the server app composes its own; the lister holds a `ListingWriter` |
| `net-stack → net-socket` (optional) | the plugin groups' endpoints | the crate that names an IO adds its plugin |
| `protocol → net-core` | `TlsKey` | `TlsKey` moves to `common` |
| `net-port-map → net-core` | `Random` | `Random` moves to `random` |
| `runner`, `host`, `client`, `harness` → `secp256k1` | `XOnlyPublicKey` | `protocol::PublicKey` |
| `client-files → protocol` | `SettingsFile` | `P09-B4` |
| `runner → actions`, `math`, `stats`, `units`, `values`, `vision` (optional) | `Arena` | the fixture moves to the test that uses it |

Kinds after the change:

| Kind | Means | Rule |
| --- | --- | --- |
| `problem` | one problem with no engine and no OS in it | its required closure holds no engine crate, no `io` crate, and none of `platform`, `store`, `threads` |
| `io` | an engine-free crate that holds an IO of the OS: a socket, a file, a thread or a process global | its required closure holds no engine crate |
| `proxy` | a proxy of the bans | as today |
| `glue` | what binds problem crates to the ECS | requires no `io` crate, with no clause for a feature |
| `test`, `check`, `app` | as today | a library requires no `test` crate |

`logging`, `package-disk` and the new `process-vitals` become `io`; the new `random` is a `proxy`.

### Data structures

Signatures only. A type the target keeps is named where a graph refers to it.

#### A. Layers and kinds

```rust
// crates/test/rules/src/layers.rs
struct Layer {
    name: &'static str,
    /// The directories whose crates it holds.
    dirs: &'static [&'static str],
    /// The layers its crates may require, beside their own.
    takes: &'static [&'static str],
}

const LAYERS: [Layer; 7] = [
    Layer { name: "base",         dirs: &["crates/base/"],              takes: &[] },
    Layer { name: "sim",          dirs: &["crates/sim/"],               takes: &["base"] },
    Layer { name: "network",      dirs: &["crates/network/"],           takes: &["base"] },
    Layer { name: "core",         dirs: &["crates/capabilities/core/"], takes: &["base", "sim"] },
    Layer { name: "capabilities", dirs: &["crates/capabilities/"],      takes: &["base", "sim", "core"] },
    Layer { name: "session",      dirs: &["crates/session/"],
            takes: &["base", "sim", "network", "core", "capabilities"] },
    Layer { name: "roots",        dirs: &["crates/apps/", "crates/test/", "checks/"],
            takes: &["base", "sim", "network", "core", "capabilities", "session"] },
];

/// The layer whose directory is the longest prefix of `path`; none fails the rule.
fn layer(path: &str) -> Option<&'static Layer>;
/// Each edge, required or optional, to a layer its crate's layer does not take, but an optional
/// edge to a crate of kind `test`, which the kind rule holds.
fn layer_problems(crates: &[Crate]) -> Vec<String>;
```

- One responsibility: which layer may require which. `STACK`, `STACK_TAKES_OF_SIM` and the first-prefix order go.
- Invariants, each by a test of the table: every `takes` names a layer of the table; the table has no cycle; no directory is a layer's twice. "No crate a match runs on requires a network crate" becomes a fact of the table.
- The order inside a layer stays Cargo's. The core's ten crates are already a total chain, so any reverse edge is a cycle Cargo refuses; the session's glue crates are ordered the same way once `package-disk` is `io`, as it can then require no crate with the engine in it.

```rust
// crates/test/rules/src/manifests.rs
/// The proxies of the OS: its own calls, its files and its threads.
const OS_PROXIES: [&str; 3] = ["campfire-platform", "campfire-store", "campfire-threads"];
/// Crates a sim's match runs on and whose code may not reach: files, threads, the OS, its random
/// bytes and the logs.
const NO_SIM_DEPENDENCY: [&str; 7] = [
    "campfire-log", "campfire-platform", "campfire-random", "campfire-store", "campfire-threads",
    "log", "tracing",
];
```

`kind_problems` gains one check, by the walk it already has: a `problem` crate whose required closure holds an `OS_PROXIES` crate or an `io` crate. The glue check loses nothing in code; the design's sentence loses its clause "or holds one only behind a feature an app turns on".

```rust
// crates/base/vitals/src/process_section.rs      (ProcessSection moves here, fields unchanged)
pub struct ProcessSection { /* unchanged */ }

/// What reads a process's own counts for a sampler: the port a sampler holds, so no crate under
/// an app links the OS's reading.
pub trait ProcessSource: fmt::Debug + Send + Sync + 'static {
    fn read(&mut self) -> io::Result<()>;
    fn take(&mut self, window: SampleWindow) -> ProcessSection;
}

// crates/base/process-vitals/src/process_vitals.rs   (new crate, kind `io`; requires vitals, platform)
pub struct ProcessVitals { /* allocator, log, os: unchanged */ }
impl ProcessVitals {
    pub fn open(allocator: &'static CountingAllocator, log: Arc<LogCounts>) -> io::Result<Self>;
}
impl ProcessSource for ProcessVitals { /* today's `read` and `take`, no inherent twins */ }

// crates/session/host/src/vitals/vitals_sampler/mod.rs
pub struct VitalsSampler<S> { process: Option<Box<dyn ProcessSource>>, /* rest unchanged */ }
impl<S> VitalsSampler<S> { pub fn hold(&mut self, process: Box<dyn ProcessSource>); }
```

- `vitals` keeps `Counter`, `SharedCounter`, `Peak`, `Histogram`, `SampleWindow`, `LogCounts`, `CountingAllocator` and `AllocatorCounts`, none of which names the platform, and requires `serde` alone.
- `LogTap` moves unchanged from `crates/base/logging/src/log_tap/` to `crates/base/log/src/log_tap/`; it names `LogRecord` and `RecordLayer`, both `log`'s, and `log` already requires `tracing-subscriber`.
- The port is a trait object, as the session log's `dyn RecordSink` and a package's `dyn PackageSource` are: a type parameter would be `VitalsSampler<S>`'s second, in the eight files that name the sampler, for one call a second.

#### B. The session's top crate and its IO

```rust
// crates/session/session/   (was crates/network/net; package `campfire-session`, no feature but `internals`)

// crates/network/net-stack/src/layers/mod.rs: no `#[cfg(feature)]`; `shared` adds
// `PacketSessionLinkPlugin` always, and no `EndpointPlugin`. `net-stack` has no feature but
// `internals`, and requires `net-endpoint`.

// The crate that names an IO adds its plugin.
// crates/apps/server/src/main.rs, crates/apps/client/src/lib.rs, and the hosted server's app:
app.add_plugins(EndpointPlugin::<UdpIo>::default());
// crates/session/session: `SimClientSetup::install`, and `LocalServer::start` on its server's app:
app.add_plugins(EndpointPlugin::<EmulatedWires>::default());

// crates/apps/client/src/hosted_server/mod.rs   (moved whole from the session crate's local/hosted_server/)
pub(crate) struct HostedServerSetup { /* unchanged */ }
pub(crate) struct HostedServer { stop: Arc<AtomicBool>, pin: ServerPin, local: SocketAddr, worker: Worker }
impl HostedServer {
    /// Unchanged but for its two IOs, which it now names in an app: the socket it binds and the
    /// relay writer it starts.
    pub(crate) fn start(setup: HostedServerSetup) -> Result<Self, HostedServerError>;
}
// crates/session/session/src/local/local_server/: `OpenedServer`, its two fields, `open` and
// `tls_key` become `pub`, and `LocalLobby::open` (`mod.rs:218`) too, for this caller.

// crates/session/protocol/src/listing_writer.rs
/// What publishes a server's signed listings: the port a lister holds.
pub trait ListingWriter: fmt::Debug + Send + Sync + 'static {
    /// Why its last listing did not reach every reader.
    type Failure: std::error::Error + 'static;
    /// Takes the newest listing, which replaces one not yet published.
    fn give(&self, event: NostrEvent);
    fn take_failure(&self) -> Option<Self::Failure>;
}
// crates/session/relays/src/relay_writer/mod.rs
impl ListingWriter for RelayWriter {
    type Failure = RelayPublishError;
    /* today's `give` and `take_failure`, which leave the inherent impl */
}

// crates/session/session/src/session_lister/mod.rs
#[derive(Resource, Debug)]
pub struct SessionLister<W: ListingWriter> { writer: W, /* rest unchanged */ }
impl<W: ListingWriter> SessionLister<W> {
    pub fn new(writer: W, fields: ListingFields, server: &ServerSetup) -> Self;
    /* `list` and `close` unchanged: an app adds `SessionLister::<RelayWriter>::list` */
}
```

- A server is composed where its socket is bound. `apps/server/src/main.rs:108-170` already opens the key, binds, opens the session and builds `ServerAppSetup`; the hosted server is the same composition on a thread of the client, so it moves beside the client's own bind, and the session crate keeps what both share: `OpenedServer`, the lobby's open, `UdpLinks`, `ServerAppSetup`, `SessionLister`.
- A pre-bound endpoint cannot be handed in: the bind needs the TLS key of the key in the server's directory (`hosted_server/mod.rs:83-87`), and the endpoint the admission of its lobby's seats (`:117`), and both are known only inside `start`, between its steps.
- The lister is generic over its writer, so a failure keeps its own type, `RelayPublishError`, which the lister logs through `ErrorReport` as today, and no call is dynamic. `list` and `close` are generic systems; both callers already add them by hand (`apps/server/src/main.rs:170`, `hosted_server/mod.rs:133-141`).

```rust
// crates/network/net-replication/src/replicon/   (the bridges to Replicon, in one tree)
//   client_bridge_plugin/, server_bridge_plugin/, confirmed_tick_map/   (moved, unchanged)

// crates/test/rules/src/bans.rs
/// The crates that may import `bevy_replicon`, each with what it takes of it.
const REPLICON_IMPORTERS: [(&str, &str); 8];
```

- The eight are today's seven and the net harness. The session's entry is its `VisibilityFilter`, `DataFilter<K>` over its own `Viewer` client component (`data_filter/mod.rs`): Replicon's extension point for an app, used as one. The scope budget stays the const assert it is, in the lowest crate that knows its three terms.

#### C. Vocabulary

```rust
// crates/base/common/src/tls_key.rs               (moved from net-core/src/tls_key.rs, unchanged)
pub type TlsKey = Value32<TlsKeyMeaning>;

// crates/base/random/src/lib.rs                   (new crate, kind `proxy`: the one caller of `getrandom`)
pub enum Random { Os, Seeded(SplitMix64) }         // moved from net-core/src/random.rs, unchanged
impl Random {
    pub const fn os() -> Self;
    pub const fn seeded(seed: u64) -> Self;
    pub fn fill(&mut self, bytes: &mut [u8]);
    pub fn array<const N: usize>(&mut self) -> [u8; N];
}

// crates/session/protocol/src/entropy.rs: `Entropy::System` fills through `Random::os()`.
// crates/session/relays: each reader of random bytes takes an `Entropy`
impl RelayReader { pub fn start(relays: Vec<RelayUrl>, filter: &NostrFilter, entropy: Entropy) -> Self; }
impl RelayWriter { pub fn start(relays: Vec<RelayUrl>, most: NonZeroUsize, entropy: Entropy) -> Self; }

// crates/session/protocol/src/public_key/mod.rs
/// A player's or a server's public key: the one name of the curve's type outside `protocol`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]                              // `XOnlyPublicKey`'s own forms: no golden and no wire byte moves
pub struct PublicKey(XOnlyPublicKey);
impl PublicKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, PublicKeyError>;
    pub fn to_bytes(self) -> [u8; 32];
}
// `Display` and `FromStr` delegate to `XOnlyPublicKey`'s, lowercase hex; `FromStr::Err` is `PublicKeyError`.

// crates/session/protocol/src/public_key/error.rs
/// The 32 bytes are the x of no point of the curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the bytes are no public key")]
pub struct PublicKeyError;
```

- `clippy.toml` bans `getrandom`'s functions; `random`'s crate root alone `expect`s the ban.
- `Entropy` and `Random` stay two types, as their contracts differ: a `Copy` source of 32-byte draws a signer reads through `&self`, and a seeded stream a holder steps through `&mut self`. Both now reach the OS through one call.

#### D. The exit and a server's thread

```rust
// crates/base/threads/src/worker/mod.rs
/// How a bounded join ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome { Joined, Left }
/// Whether a worker's thread ended, for a holder that is not the worker's.
#[derive(Debug, Clone)]
pub struct WorkerWatch(Arc<AtomicBool>);
impl WorkerWatch { pub fn ended(&self) -> bool; }
impl Worker {
    pub fn watch(&self) -> WorkerWatch;
    /// Waits `wait` at most for the thread to end: joins it, passing its panic on, or leaves it.
    pub fn join_within(&mut self, wait: Duration) -> JoinOutcome;
}

// crates/base/threads/src/exchange/mod.rs   (P01-B1's type, one method more)
/// A bounded wait ended with no answer: the worker is still at its job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unanswered { pub waited: Duration }
impl<J, A> Exchange<J, A> {
    /// As `wait`, for `wait` at most; none when no job is on the thread.
    pub fn wait_within(&mut self, wait: Duration) -> Result<Option<A>, Unanswered>;
}

// crates/session/host/src/server/checkpoint_thread.rs
impl CheckpointThread {
    pub(crate) fn wait_within(&mut self, wait: Duration) -> Result<Option<Returned>, Unanswered>;
}
// crates/session/host/src/server/checkpoints/mod.rs
impl Checkpoints {
    /// Waits `wait` at most, in all, for every delta on the thread and queued for it.
    pub fn settle(world: &mut World, wait: Duration) -> Result<(), SnapshotWriteError>;
}
// crates/session/host/src/faults/error.rs
pub enum SnapshotWriteError { /* Dir, File */ Unwritten { waited: Duration } }

// crates/session/host/src/server/session_dir/mod.rs
impl SessionDir {
    /// `publish` on a thread of its own, `Job::Publish`, waited for `wait` at most.
    pub fn publish_within(layout: ServerLayout, session: SessionId, shape: JournalShape,
                          revealed: ServerSeed, wait: Duration) -> Result<PathBuf, SessionPublishError>;
    pub fn publish(layout: &ServerLayout, session: SessionId, shape: &JournalShape,
                   revealed: &ServerSeed) -> Result<PathBuf, SessionPublishError>;   // was `data: &ServerDir`
}
// crates/session/host/src/server/session_dir/error.rs
pub enum SessionPublishError { /* Read, Journal, Log, Dir, … */ Unwritten { waited: Duration } }

// crates/session/session/src/local/local_server/mod.rs   (the client's HostedServer the same)
pub struct LocalServer { stop: Arc<AtomicBool>, pin: ServerPin, link: Option<LocalLink>, worker: Worker }
impl LocalServer {
    /// The longest its server's exit waits for its disk: the snapshot, the journal and the
    /// published log, `EXIT_WAIT` each.
    pub const STOP_WAIT: Duration;                       // EXIT_WAIT * 3
    pub fn watch(&self) -> WorkerWatch;
    /// Asks the server to stop and waits `STOP_WAIT` at most for its thread.
    pub fn stop(mut self) -> JoinOutcome;
}
impl Drop for LocalServer { /* sets the flag and calls `worker.leave()`: no drop joins without a bound */ }

// crates/apps/client/src/connection.rs
impl Connection {
    /// Its own server's thread, of a local or a hosted match; none for a server elsewhere.
    pub(crate) fn watch(&self) -> Option<WorkerWatch>;
    /// Stops its own server, where it has one; `Joined` where it has none.
    pub(crate) fn stop(self) -> JoinOutcome;
}

// crates/apps/client/src/server_watch.rs
/// A client's sight of its own server's thread.
#[derive(Resource, Debug)]
pub(crate) struct ServerWatch(WorkerWatch);
impl ServerWatch {
    pub(crate) const fn new(watch: WorkerWatch) -> Self;
    /// Ends the client with an error once its server's thread ended while it plays.
    pub(crate) fn end_with_server(watch: Res<'_, Self>, exit: MessageWriter<'_, AppExit>);
}
```

- `Worker`'s wrapper raises the watch's flag and notifies a condition variable from a drop guard, so a panic raises them too. `join_within` waits on it, then joins a thread that is past its job, or calls `leave`. `P01-B1`'s `ClosingWorker` closes through `join_within`, so the workspace has one bounded join.
- A wait that ends unanswered is a case of the error its caller already returns, as `RelayPublishError::Unwritten { waited }` is. `SnapshotWriteError::Unwritten` takes the route `ServerSession::end` has for a failed write: the session ends with no result and a `Fault::Snapshot`, "as the log can then not be published" (`server_session/mod.rs:64-69`). `SessionPublishError::Unwritten` takes the publish's.
- `publish_within` moves a copy of the directory's layout, its path alone, onto the thread; the lock stays with `ServerDir`. The result crosses a `sync_channel(1)`, and `recv_timeout(wait)` bounds it: on a timeout the worker is left, and on a disconnect its drop joins it and passes its panic on.
- An exit waits `EXIT_WAIT` for each of its three writers in turn, the snapshot, the journal and the published log, so a server's stop takes three times `EXIT_WAIT`, six seconds, at most on a disk that stalled: `LocalServer::STOP_WAIT`.
- A log not published in time is not lost: its journal holds it, and the next start restores and publishes it, as after a crash.

#### E. Keys and single owners

```rust
// crates/network/net-udp/src/server_identity.rs
pub struct ServerIdentity { presented: Presented, reset: ResetKey }        // no `secret`
impl ServerIdentity {
    pub fn raw_key(secret: &ServerSecret) -> Self;                          // derives both keys, keeps neither input
    pub fn certificate(secret: &ServerSecret, chain: CertificateChain) -> Self;
}

// crates/session/protocol/src/signer.rs
impl Signer {
    pub fn generate(entropy: Entropy) -> Self;                             // was Signer::new(entropy.keypair(), entropy)
    pub fn from_nsec(nsec: &[u8], entropy: Entropy) -> Result<Self, NsecError>;
}
// `Signer::new(Keypair, Entropy)`, `Entropy::keypair` and `decode_nsec` become `pub(crate)`.

// crates/session/session/src/sim_client/mod.rs
/// What a client's app is built from: `SimClientPlugin`'s fields, the session's key held plain.
pub struct SimClientSetup {
    pub main: Arc<Signer>,
    pub name: Option<PlayerName>,
    pub session: Signer,                                                   // was SessionSigner
    pub server: ServerPin,
    pub role: JoinRole,
    pub hosting: Hosting,
    pub packages: Arc<ModePackages>,
    pub os: Os,
    pub data: Option<Arc<ClientDir>>,
    pub bot: Option<BotScript>,
}
impl SimClientSetup {
    pub fn check(&self) -> Result<(), TermsError>;                         // unchanged
    /// Adds what the plugin's `build` added, and moves the session's key into the app's world;
    /// panics on a setup `check` refuses, as the plugin did.
    pub fn install(self, app: &mut App);                                   // mirrors ServerAppSetup::build(self)
    pub fn spawn(world: &mut World) -> Entity;                             // unchanged
}

// crates/session/host/src/pace/mod.rs
/// What a player asks of a match's pace.
pub struct Pace { paused: AtomicBool, speed: AtomicU8 }                    // no `sustained_hz`; `sustain` and `rate` go

// crates/session/session/src/sim_server/server_pace/mod.rs
#[derive(Resource, Debug)]
pub struct ServerPace { sustained_hz: Option<NonZeroU32>, /* rest unchanged but its `pace`, which P10-B3 takes */ }
impl ServerPace {
    pub const fn sustain(&mut self, hz: NonZeroU32);                       // was Pace::sustain
    /// The rate `session` at `speed`, which the rate the server sustains caps.
    pub fn rate(&self, session: TickRate, speed: PaceSpeed) -> TickRate;   // was Pace::rate
}

// crates/session/host/src/console/console_stdio.rs
pub struct ConsoleStdio { lines: SyncCell<Receiver<Vec<u8>>>, /* rest unchanged */ }
```

- `sustained_hz` is a plain field only the server's world holds, so a local client has no way to it but the rate its server tells every client. `ServerLoad` writes it through `ResMut<ServerPace>`.
- The ask stays one `Arc<Pace>`, as a local match's two threads both write it, and `P10-B3` makes it one resource a world.

#### F. The capabilities' promises

```rust
// crates/capabilities/core/declarations/src/book.rs
pub trait BookWorld {
    /// Runs `f` with the world and its book `B` beside it: the one caller of `resource_scope`
    /// for a book, which hands `&B`.
    fn with_book<B: Book, U>(&mut self, f: impl FnOnce(&mut World, &B) -> U) -> U;
}
impl BookWorld for World { /* ... */ }

// crates/capabilities/core/declarations/src/declarations.rs
pub trait Declarations {
    /* ... */
    /// What the module does once every system is installed, in a match that loads a map.
    fn built(&mut self, step: fn(&mut World));
}

// crates/capabilities/core/script/src/scripts/view/view_column.rs
pub trait ViewColumn: Any + fmt::Debug {
    /// The column over its module's books, which the install has put in.
    fn new(world: &World) -> Self where Self: Sized;     // replaces the `Default` bound of `column` and `add_source`
    /* `kept`, `kept_mut` and `hides` unchanged; `begin` keeps only what changes during a match */
}

// crates/capabilities/core/script/src/scripts/error.rs
pub enum ApiError {
    /* … */
    /// The handle's row holds another unit: the handle outlived the call that made it.
    Stale,
}

// crates/capabilities/core/script/src/scripts/view/unit.rs
impl Unit {
    /// `ApiError::Stale` when the row is another unit's, in every build.
    pub(crate) fn row_index(&self) -> Checked<usize>;
}

// crates/capabilities/production/src/made_at.rs
pub struct MadeAt { producer: StableId, place: u8 }      // private
impl MadeAt { pub const fn producer(self) -> StableId; pub const fn place(self) -> u8; }
```

### Ownership graph

The target, one tree per root; `◄` marks an edge the target changes.

```
server main()                                                       ownership
├─ owns LogOutputs → threads Job::Terminal, Job::Log (close waits EXIT_WAIT)
├─ owns ProcessVitals ─ moved as Box<dyn ProcessSource> into the App            ◄ port
├─ owns PortMap → thread Job::PortMap (dropped after the App)
└─ owns App → main World: the sim, the session and the stack are one World
   ├─ the match, built in by LiveMatch::begin
   ├─ resource Session
   │  ├─ owns SessionLog
   │  └─ owns SessionRole::Server{signer: shared Arc<Signer>, journal → thread Job::Journal}
   ├─ resource ServerDir: the data directory, held locked
   ├─ resource Checkpoints → thread Job::Checkpoints (owns its copy of the state, a second World)
   │     settle waits EXIT_WAIT                                                 ◄ bounded
   ├─ resource ServerPace{sustained_hz, ..}: a plain field                      ◄ out of the shared Pace
   ├─ resource VitalsSampler ─ owns Option<Box<dyn ProcessSource>>              ◄ port
   ├─ resource SessionLister<RelayWriter> ─ owns RelayWriter → thread Job::RelayWriter  ◄ built by the app
   ├─ non-send BotDriver (Rhai values)
   └─ entity Server
      ├─ Endpoint<UdpIo>: shared Arc<SharedCore> (frame, IO thread, vitals reader) → thread Job::Endpoint
      └─ ServerIdentity{presented, reset}: derived keys, no root secret          ◄ one owner
at exit: thread Job::Publish ─ owns ServerLayout (a path), JournalShape, ServerSeed, each moved in   ◄ bounded
         channel SyncSender<Result<PathBuf, SessionPublishError>> (bound 1) → exit_due, which waits EXIT_WAIT
shared Arc<Signer> (holders: ServerSetup, Session.role, SessionLister; mutated by: none)

client run(), a local match                                         ownership
├─ owns LogOutputs
├─ shared Arc<ModePackages> (holders: run, JoinState, the server thread's lobby; mutated by: none)
├─ owns Connection, its local case {server: LocalServer, data: Arc<ClientDir>}
│  └─ LocalServer{stop, pin, link, worker} → thread Job::LocalServer
│     │   thread boundary: ServerAppSetup crosses once, by move; the App is built and run there
│     └─ owns a second App and World: the server tree above, with Endpoint<EmulatedWires> and no lister
│  shared between the two worlds, all of it:
│  ├─ shared Arc<AtomicBool> stop (holders: LocalServer, the server's ClientStop)
│  ├─ shared Arc<Pace>{paused, speed} (one resource in each world, by P10-B3; mutated by: keys, console)  ◄ the ask alone
│  ├─ shared Arc<LogSeen> (the consoles, the tap)
│  └─ the emulated wires' pair: shared EmulatedNetwork = Arc<Mutex<State>>
└─ owns App → main World: the view, the predicting sim and the replication are one World
   ├─ resource PlayerSigner(Signer): moved in by SimClientSetup::install         ◄ no lock
   ├─ resource ServerWatch(WorkerWatch) → the server thread's ended flag         ◄ watched
   ├─ resource ReceiptWriter → thread Job::Receipts
   └─ entity Client: Endpoint<EmulatedWires> → thread Job::Endpoint
after app.run(): connection.stop() → JoinOutcome, STOP_WAIT at most              ◄ bounded
a hosted match: the same tree, the connection's hosted case owning the client app's HostedServer, whose
server's app holds Endpoint<UdpIo> and SessionLister<RelayWriter>                ◄ composed by the app

a match's World (unchanged but two edges)
├─ owns MatchNames, ~136 books (immutable resources), state, scratch, caches
│     a book beside the world is read through BookWorld::with_book → &B          ◄ no Mut<Book>
├─ non-send View = Rc<ViewFields>
│  └─ owns ViewColumns: each column built by ViewColumn::new(&World) at install  ◄ no poll
├─ non-send Ctx = Rc<CtxShared>, ScriptHost (a server's match), ModifierEvents
└─ handle Unit{id, at: Row} → ViewRows.units[row], checked against its id in every build  ◄ checked
```

Every shared-ownership case of the current code, with its verdict:

| Case | Where | Verdict |
| --- | --- | --- |
| `Arc<LogCounts>` | `logging`, `ProcessVitals` | Kept: any thread that logs counts; atomics. |
| `LogTap = Arc<OnceLock<_>>` | `logging/src/log_tap/` | Kept: set once, read on every thread that logs. Moves to `log`. |
| `Arc<Shared>` of `LatestWriter`, `AppendWriter`, `StreamWriter`, `Exchange` | `threads`, `store` | One `ClosingWorker` (`P01-B1`). |
| `SharedCounter`, `Box<[AtomicBool]>` | `vitals`, `package-format` | Kept: an owner threads share by an outside API's design. |
| `static` allocator, signal flag, subscriber, panic hook | the roots, `platform`, `logging` | Kept: forced by the language and the OS. |
| `CopyQueries(Vec<Option<Box<dyn Any>>>)` | `sim/src/state_registry/copy_queries.rs` | Kept: type-erased rows of one registry, read back by the place they were stored at. |
| `Arc<PackageNames>`, `Option<Arc<Teams>>`, compared by `Arc::ptr_eq` | `core/names/src/match_names.rs` | Kept: immutable after the load; `ViewNames` keeps the old `Arc`, so identity has no ABA. |
| a book as `Arc<Tables>` | every capability | Kept: immutable, shared with the non-send view. Read beside the world through `with_book`. |
| a column's `Arc` of its book, compared each batch | `core/actions/src/actions_column.rs:75-88` and nine like it | Replaced: the column takes its book in `ViewColumn::new` at install. |
| `View`, `Ctx`, `CallMeter`, `Rc<RefCell<ScriptPrints>>`, `ModifierHandle`, `GameMap`, `Marker` (`Rc`) | `script`, `units`, `stats`, `mode` | Kept: a Rhai custom type is `Clone + 'static`; no cycle; confined to a role that runs scripts. |
| `RefCell` in `View`, `Ctx.frame`, `NavigationColumn` | `script`, `navigation` | Kept: each borrow is inside one native function, which calls no script. |
| `BotCall`'s `Arc::ptr_eq` cache key | `capabilities/src/bot/bot_call.rs:77` | Kept: the call holds the `Arc` it compares, so the pointer cannot be reused. The earlier review said replace; read again, it is sound. |
| `LazyLock<ReleaseCatalog>` | `capabilities/src/release/release_catalog.rs:19` | Kept: derived from the type list, never written after. |
| `Arc<EndpointRuntime>` over `Arc<SharedCore>`, `Weak<dyn ClosePacketSession>` | `net-endpoint`, `net-packets` | One shared layer (the earlier review's item, open). |
| `Arc<SharedCore> = Arc<Mutex<EndpointCore>>` | `net-packets/src/shared_core.rs:12` | Kept: the frame, the IO thread and the vitals reader; the IO thread runs timers the frame cannot. |
| `Arc<Signal>`, `Arc<Wake>` | `net-endpoint`, `net-packets`, `net-socket` | Kept: a wake is shared by definition. |
| `EmulatedNetwork = Arc<Mutex<State>>` | `net-emulator` | Kept: one network of many apps for the stepper, and the one in-process IO of a local match, by the owner's decision. |
| `AtomicU64` in `ConfirmedTickMap` | `net-replication` | Kept: Replicon's write fns get `&World`. |
| `Box<dyn Any>` rows, `Box<dyn Seal>`, `Box<dyn …Establish>`, rustls's `Arc`s | the stack | Kept: registry rows read back by their `TypeId`; the seams that keep TLS in `net-udp`; rustls's API. |
| `Arc<Signer>` | `host`, `runner`, the lister, `JoinState` | Kept by "A key has one owner". The shell's has one holder (`client/src/shell/lobby_screen/mod.rs:72`): a plain `Signer`. |
| `ServerSecret` kept in `ServerIdentity` | `net-udp/src/server_identity.rs:17` | Replaced: the identity holds derived keys. |
| `Mutex<Option<Signer>>` | `host/src/client/session_signer.rs:9` | Replaced by a move: `SimClientSetup::install(self)`. |
| `Arc<ModePackages>`, `Arc<ModeBase>`, `Arc<Books>`, `Arc<DataTree>`, `Arc<FileIndex>`, `Arc<FluentResource>` | `package`, `host`, `bots` | Kept: immutable content that crosses to the local server's thread. |
| `Arc<PackageReader>` inside `Package` | `package/src/package.rs:25` | Kept: each package's files are read on demand by the client's asset source, on Bevy's IO pool, past the life of any borrow, as the field's comment says. |
| `Arc<Pace>`, three atomics | `host/src/pace/mod.rs:14-18` and about fourteen holders | Kept for the ask, `paused` and `speed`, which a local match's two threads share; one resource a world by `P10-B3`. `sustained_hz` leaves it: `ServerPace`'s plain field. |
| `Arc<LogSeen>` with `Mutex<Seen>` | `host/src/console/log_seen/mod.rs:14` | Kept: written on every thread that logs; the lock is held inside its own methods. |
| `Arc<ClientDir>`, `Arc<AtomicBool>` stop | client, `host`, `net` | Kept: the receipts' worker and the frame; two threads. |
| `Mutex<Receiver<_>>`, `Mutex<ConsoleQueues>` | `host/src/console/` | Replaced: `SyncCell`, and a plain field (`P08-B3`). |
| `Signer`'s `AtomicU64` draw counter | `protocol/src/signer.rs:30` | Kept: the price of signing through `&Signer`. |
| `Arc<Games>`, `Arc<GameLink>`, `Arc<MessageWriter>`, `Arc<CallCancel>`, three mutexes | `mcp` | Kept: call threads really share the table, a cancel and the one stdout. |
| `WorkerLock` with `Condvar` | `relays`, `mcp` | Kept: a bounded slot that drops its oldest, which a channel does not give. |
| `UnixClock::Manual(Arc<AtomicU64>)` | `host/src/unix_clock.rs:9` | Kept: a test clock behind `internals`. |

### Call graph

One tree per entry the target changes.

```
SimServerWorld::exit_due(&mut self, StopRequest) -> Option<AppExit>            session/sim_server
├─ ServerSession::end(world) -> Result<(), SnapshotWriteError>
│  └─ Checkpoints::settle(world, EXIT_WAIT) -> Result<(), SnapshotWriteError>  host
│     └─ CheckpointThread::wait_within(what is left of the wait) -> Result<Option<Returned>, Unanswered>
│        [I/O: snapshot, on Job::Checkpoints]; Err(Unanswered) → Err(SnapshotWriteError::Unwritten)
│  Err(e) → Fault::Snapshot(e), the session ends with no result, AppExit::error
├─ Session::close_journal() -> Option<JournalShape>                            runner   [I/O: sync, on Job::Journal, ≤ EXIT_WAIT]
└─ SessionDir::publish_within(layout, id, shape, seed, EXIT_WAIT) -> Result<PathBuf, SessionPublishError>   host
   ├─ Worker::start(Job::Publish, ..) → SessionDir::publish(&layout, id, &shape, &seed)   [I/O: publish, on Job::Publish]
   ├─ Ok(file)   → SessionWritten, AppExit::Success
   └─ Err(e), `Unwritten` among its cases → logged, AppExit::error; the journal restores at the next start

client run()                                                                   apps/client
├─ Connection::local(..) -> Connection                                          builds LocalServer → Worker::start
├─ SimClientSetup{..}.install(&mut app)                                         session/sim_client   (moves the session's Signer)
├─ Connection::watch(&self) -> Option<WorkerWatch> → app.insert_resource(ServerWatch::new(watch))
├─ app.run()
│  └─ each frame, in Last: ServerWatch::end_with_server → AppExit::error once the server's thread ended
└─ Connection::stop(self) -> JoinOutcome
   └─ LocalServer::stop(self) → Worker::join_within(&mut self, STOP_WAIT)       threads   (a panic passes on here)

UdpLinks::server(&Signer) -> UdpServer                                          session/udp_links
└─ ServerIdentity::raw_key(&ServerSecret) -> ServerIdentity                      net-udp   (derives both keys, keeps no secret)

ServerAppSetup::build(self) -> App                                              session/sim_server
├─ app.add_plugins(ServerPlugins{..})                                            net-stack: the layers, no IO
├─ app.world_mut().spawn(self.endpoint)                                          the caller's: Endpoint<UdpIo> or Endpoint<EmulatedWires>
└─ VitalsSampler::hold(Box<dyn ProcessSource>)                                   host
apps/server main, HostedServer::start (apps/client), on the app `build` returned:
├─ app.add_plugins(EndpointPlugin::<UdpIo>::default())                           the IO's plugin, by the crate that names the IO
└─ app.insert_resource(SessionLister::new(RelayWriter::start(relays, most, entropy), fields, &server))
LocalServer::start (session/local) → app.add_plugins(EndpointPlugin::<EmulatedWires>::default())

Release::build(world, spec)                                                     capabilities/release
├─ declare walk → books in, parts declared
├─ install walk → systems; Installer gathers each module's `built` steps
├─ for step in built: step(world)                                                a match that loads a map (Navigation::load_map)
└─ mode: compile and load

VitalsSampler::sample(..)                                                       host
└─ ProcessSource::read(&mut self) -> io::Result<()>                              [I/O in ProcessVitals; none in a test's source]
   └─ ProcessSource::take(window) -> ProcessSection

Unit::row_index(&self) -> Checked<usize>                                        script   (hot: one compare a unit read)
└─ Err(ApiError::Stale) when the row's id is not the handle's
```

### Module layout

```
crates/base/
  math/                    from crates/sim/math
  process-vitals/          new: ProcessVitals
  random/                  new: Random
  vitals/src/process_section.rs      ProcessSection, ProcessSource (process_vitals/ leaves)
  log/src/log_tap/         from logging/src/log_tap/
  common/src/tls_key.rs    from network/net-core/src/tls_key.rs
  threads/src/worker/      + WorkerWatch, JoinOutcome, join_within
  threads/src/exchange/    + Unanswered, wait_within (on P01-B1's type)
  threads/src/job.rs       + Job::Publish
crates/sim/                geometry, sim
crates/network/            net-* only
  net-replication/src/replicon/      the bridges to Replicon
crates/session/
  session/                 from crates/network/net
    src/local/hosted_server/         leaves, to the client app
  protocol/src/public_key/{mod.rs,error.rs}, listing_writer.rs     new
  host/src/client/session_signer.rs  deleted
  runner/tests/arena/      from runner/src/arena.rs
crates/apps/client/src/
  hosted_server/           from the session crate
  server_watch.rs          new
crates/test/rules/src/layers.rs, manifests.rs, bans.rs     the table; the OS check; Replicon's importers
checks/xtask/src/lanes/mod.rs                              the off-state step
```

The crate graph after the change is the diagram under [The dependency graph](#the-dependency-graph), with no cycle and no edge the table refuses.

### Decisions

- **Layers are a table of what each takes.** A layer names the layers below it that its crates may require, so two towers that meet only at the session are two entries, and the stack's place needs no exemption. Refused: the ordered list, which can state no pair of independent layers and so let a capability require a network crate; a list with independent siblings on one line, as import-linter's layers contract writes them ("higher layers may depend on lower layers, but not the other way around", siblings split by `|`: [import-linter, Layers](https://import-linter.readthedocs.io/en/stable/contract_types/layers/)), which cannot say that the network is beside three layers at once; a layer derived from the manifests, which the design already refuses. Source: ArchUnit's layer checks state each layer's access by name, `whereLayer("Service").mayOnlyBeAccessedByLayers("Controller")` ([ArchUnit user guide, 4.6](https://www.archunit.org/userguide/html/000_Index.html)).
- **A directory stays a layer.** Refused: a flat `crates/*`, which matklad recommends for a workspace of this size because "tree structure tends to deteriorate over time, while flat structure doesn't need maintenance" ([Large Rust Workspaces](https://matklad.github.io/2021/08/22/large-rust-workspaces.html)): here a test fails on a crate in the wrong directory, so the tree is maintained by the gate, and it is the layer rule's only input.
- **`math` is a base crate.** Every layer takes it, it requires `common` and `blake3` alone, and the rule's own comment says it "holds no match's type". Refused: the network layer naming one crate of the sim's, an exemption by name. The wall-clock rule's `TICK_CRATES` gains `crates/base/math/`.
- **`io` means any IO of the OS, and a problem crate links none.** Refused: `io` for a socket alone, under which a crate that installs a panic hook is a "problem" and a signal library sits under the sim; a check by hand list. Source: rust-analyzer states it for every kind of IO, "never does any IO" ([architecture](https://rust-analyzer.github.io/book/contributing/architecture.html)); `quinn-proto` "contains no networking code and does not get any relevant timestamps from the operating system" ([quinn-proto](https://docs.rs/quinn-proto/latest/quinn_proto/)).
- **A sampler holds its process's counts through a port.** `host` and the session's top crate are glue, and glue requires no `io` crate, so the sampler holds `Box<dyn ProcessSource>`, as the session log holds `dyn RecordSink` and a package `dyn PackageSource`. It also makes the lost-counts path testable with exact values. Refused: an exception that lets glue require `process-vitals`, the first of its kind; the process half in `platform`, which would put instruments in the crate of the OS's differences; a type parameter, the sampler's second, in the eight files that name it, for one call a second. My own reasoning, on the workspace's ports.
- **The session's top crate is `campfire-session` in `crates/session/session`.** A group's top crate carries the group's name, as `sim/sim` and `capabilities/capabilities`. Refused: the name `net`, under which the graph reads as the network requiring the scripts; `session-net`, which keeps the family it is not of. "The stack's crates are `net-<name>`" loses its clause that `net` and the stack read as one family. Taken on the workspace's own convention.
- **An IO is added by the crate that names it, and a server is composed where its socket is bound.** No feature picks a plugin group's contents: the apps add `EndpointPlugin::<UdpIo>`, and the session crate, which builds the in-process link, adds that IO's. The hosted server moves to the client app, where the server app's own composition already is. Refused: a feature every app turns on, the design's own refusal one layer down ("which every app turns on, so the rule holds on its letter alone", `11-net-stack/layering.md`, The UDP protocol is a problem crate, and its socket an IO crate); a pre-bound endpoint handed to the session crate, which cannot be made, as the bind needs the key of the server's directory and the endpoint the admission of its lobby; a binder closure, a callback for what straight-line code in the app does. Cargo unifies features ("Cargo will use the union of all features enabled on that dependency", so "features should be additive": [Cargo, Feature unification](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification)), so a feature that picks a plugin group's contents has an off-state no workspace build compiles. Source: `bevy_replicon` "doesn't provide any I/O, so you need to add a messaging backend" ([bevy_replicon](https://docs.rs/bevy_replicon/latest/bevy_replicon/)).
- **The lister is generic over its writer.** `ListingWriter` has an associated failure, so `RelayPublishError` stays its own type and no call is dynamic. Refused: `Box<dyn ListingWriter>`, which must box the failure or move `relays`' errors into `protocol`; the lister sending each listing as a message that an app's system forwards, the same system written in two apps.
- **The emulator stays the one in-process link.** The owner's decision, on this review's question. A local match's two apps link through `EmulatedNetwork` on the OS clock with a perfect model, as `08-sessions.md`, One in-process link, says, so singleplayer runs over the wires every test of the stack runs over, and the transport crates keep requiring `net-emulator`, a problem crate with no OS and no engine in it. Refused: `MemoryWires`, a pipe in `net-packets` with the emulator a test crate, the first reading's pick, as smoltcp keeps `Loopback` apart from `FaultInjector<D: Device>` ([smoltcp `phy`](https://docs.rs/smoltcp/latest/smoltcp/phy/struct.FaultInjector.html)) and lightyear its in-process IO apart from its conditioner: a second in-process IO that the stack's tests do not run over, which the design refuses three times, and Valve's pair exists to bypass "the chopping up of messages into packets, encryption" ([GameNetworkingSockets, `CreateSocketPair`](https://raw.githubusercontent.com/ValveSoftware/GameNetworkingSockets/master/include/steam/isteamnetworkingsockets.h)), which "The answer binds to the TLS session" refuses. Refused too: the edge reversed, the emulated wires and the conditioner moved up into `net-emulator`, which takes the conditioner out of the endpoint core, against "The link conditioner goes into the endpoint, before the packet sessions", for no change in what runs.
- **Replicon stays, and its importers are a list.** The pairing is the lineage's own (lightyear "uses bevy_replicon to enable world replication features", [lightyear](https://docs.rs/lightyear/latest/lightyear/)), so it is kept; a `rules` test lists the crates that import it, and `net-replication`'s bridges sit in one tree. The session keeps its `VisibilityFilter`, Replicon's extension point for an app. Refused: a filter API of `net-replication`'s own between the session and Replicon, a mirror of `VisibilityFilter` that hides no variation; vendoring it now, which removes the patch and the 32-scope ceiling at the price of owning its code, and which becomes the pick when the scope budget's const assert fails, at a sixth further filtered kind; owning replication, a rewrite nothing found justifies.
- **A foreign type is not a crate's vocabulary.** `protocol::PublicKey` hides the curve's type (C-NEWTYPE-HIDE: "A newtype can be used to hide representation details while making precise promises to the client", [API Guidelines](https://rust-lang.github.io/api-guidelines/future-proofing.html)). Refused: four crates that follow a pre-1.0 library's version to name a key.
- **One caller of the OS's random bytes, in a proxy.** The ban is the workspace's own mechanism for "one source", and only a proxy's crate root may exempt one. Refused: `platform` as the home, which would put the OS's proxy under `protocol` and `net-core`, problem crates; one merged type, as `Entropy` is drawn through `&self` and its fixed byte is in every pinned key and signature of the tests; the convention as it is, which a third reader already broke.
- **Every exit wait has a bound, the join among them, and a wait that ends unanswered is a case of its caller's error.** `Worker::join_within` is the one bounded join, in `threads`, as "When a proxy lacks what a caller needs, the proxy gains it": std has no timed join, and its `JoinHandle::is_finished` answers the handle's holder alone, so the worker raises a flag another holder can watch. The last log is published on a thread of its own, awaited by `recv_timeout`, std's bounded wait for a thread's result. Refused: bounded by construction, each disk wait on the server's thread bounded and the join left bare, which a new unbounded step breaks in silence; a `Signal` of each holder's own; the publish as a job of `P08-B1`'s report thread, behind a queue of up to eight reports whose writes it would wait for; a checkpoint left unrecorded and the log published without it, which `ServerSession::end` refuses today; a result enum beside the error, where `RelayPublishError::Unwritten { waited }` already names the case. This applies "An exit waits two seconds for a disk" to the writers it missed; it is no new decision.
- **A consumer holds derived keys, not the root.** HKDF's `info` exists "to bind the derived key material to application- and context-specific information" ([RFC 5869 §3.2](https://www.rfc-editor.org/rfc/rfc5869)); the derivation and its labels are unchanged, so no pin moves.
- **A setup that owns a key is a function that takes it.** Bevy's `Plugin::build` takes `&self` ([bevy_app `Plugin`](https://docs.rs/bevy_app/latest/bevy_app/trait.Plugin.html)), so a plugin is for what can be read by reference. Refused: `Mutex<Option<Signer>>`, a lock that models a move.
- **A value is shared only where two threads must both see it.** What a player asks of a local match's pace is shared; the rate its server sustains is the server's own. `SyncCell` is Bevy's own wrapper for a `Send` value one system drains: it "allows making any type unconditionally `Sync` by only providing mutable access" ([bevy_platform `SyncCell`](https://docs.rs/bevy_platform/latest/bevy_platform/cell/struct.SyncCell.html)).
- **A capability writes another's state only downward, through the owner's operations.** The owner's decision, on this review's question. The design's sentence and `AGENTS.md`'s Direction are reworded to the rule the code holds: along a need or a use it declares, a capability calls the owner's methods on parts whose fields are private; upward or sideways it asks through a contract of `units`; an invariant across two of an owner's parts has one keeper, the owner; and a contract enters `units` when its two parties have no edge between them. Cargo holds "downward", as a crate names only what it requires, and private fields hold "through the owner's methods". Refused: the sentence as written, every write an event or a contract part that the owner applies, which adds about twenty contracts as a second route beside each need edge and moves each write's place in the tick. Source: the design's own, 0 A.D., where a component takes another's interface and calls it: `const cmpUnitMotion = Engine.QueryInterface(ent, IID_UnitMotion);`, then `cmpUnitMotion.SetSpeedMultiplier(minSpeed / cmpUnitMotion.GetWalkSpeed());` ([Formation.js](https://raw.githubusercontent.com/0ad/0ad/master/binaries/data/mods/public/simulation/components/Formation.js)).
- **A stale handle fails its call in every build.** The handle already carries the id that proves its row, as a generational index does. Refused: a debug-only check on a value untrusted code holds.
- **A module's step after the install is a declaration.** `Declarations::built` carries `Navigation::load_map`, the one thing a module does that the walk did not carry (`AGENTS.md`, Direction: "What a module adds is declared once"). Refused: the named call with its exception written down, which the top crate repeats for the next module that needs a step.
- **`values`' off-state is a step of the gate.** Every binary of the workspace builds `values` with `ecs` on, the importer among them, through `package → capabilities`, so the build the kind rule reads for `package-format`, `package-disk` and `client-files` is one no command compiles. The gate checks the four crates with no feature, selected by `-p` as its lint of the build that ships already selects its binaries (`checks/xtask/src/lanes/mod.rs:185,236,262`). Cargo's own warning: "By default, tests, docs, and other tooling such as Clippy will only run with the default set of features" ([Cargo, Feature combinations](https://doc.rust-lang.org/cargo/reference/features.html#feature-combinations)). Refused: the ECS required and `values` glue, which puts the engine under `package-format`, a problem crate; a vocabulary crate split from its ECS impls, against "A plain type's state impls sit beside it".
- **`Reflect` leaves the stack's types.** No reader of the type registry is linked: a search of every `Cargo.toml` and `.rs` of the workspace for `bevy_remote`, an inspector, `AppTypeRegistry`, `DynamicScene`, `clone_entity` and `EntityCloner` finds none, the only hits for `ReflectComponent` and `ReflectMapEntities` are the derives' own imports, and Replicon is built without its scenes. The client's `reflect_auto_register` serves its glTF scenes, which hold Bevy's components. The 99 derives came with the fork. Refused: kept for a tool to come, which adds them back with its reader.

### Checked and kept

Each was weighed as a possible trick and stands.

- **The `internals` feature** and its two gates follow the owner's Rust rules. Two gates are worth a line: a gated trait method (batch 8), and the next entry.
- **The LAN check runs binaries built with every feature** (`.cargo/config.toml:36`), so with `internals` on: one unit set for the whole gate, by "The LAN check builds in the dev profile". It is sound while `internals` adds only checks and seams a test must ask for; the one behaviour it adds to a production fn, `finish_open` in `SimWorld::step`, is `P01-B2`'s to remove. That no check runs the binaries as they ship is that decision's own trade, taken on its measurements and with its alternatives refused.
- **The sim's `StageClock`** reads the wall clock inside the sim, outside its state, by decision and behind the wall-clock rule.
- **`SimWorldBuilder`'s drop bomb,** `Entry`'s table of function pointers, `Unpredicted` by Bevy's default query filters, and `Restoring` as a marker resource bracketed around a restore.
- **`Capability` and `Job` as closed enums in base crates.** Each is a closed set and a sum type; "Every thread is a job of one list" refuses a name each crate declares.
- **Exact version pins, and the patched `bevy_replicon`:** about 35 lines, one consumer, already upstream and unreleased. Batch 9 adds the rule that names its end.
- **The stack's own secure transport.** Every piece read follows the RFC it cites, and the reason for leaving QUIC is real: QUIC datagrams give no fate for a payload. It is a standing cost. Its header in the clear and its seeded mutation test in place of a fuzzer are decisions the design already holds, each with what it refused (`11-net-stack/packet-session.md`, The header is the AEAD's associated data: authenticated, not encrypted; `11-net-stack/testing.md`, A parser's robustness is a seeded mutation test); the first reading listed both as open.
- **The 23-crate split of the stack.** Each crate holds a kind boundary or a seam two others need; prediction, interpolation and frame interpolation are never held apart by a dependant, and are kept for the compiler-checked boundary between them.
- **The top `capabilities` crate is one crate.** Each of its four clusters needs nearly every capability, so a split saves no dependant a rebuild.
- **`units/contracts`, 66 contract types in one home.** One home is one way, and the reworded rule now says what enters it. Batch 8 reads the contracts whose two parties already share an edge against that rule.
- **`xtask` requiring four base crates,** `mcp` holding no engine, `lib` + `bin` packages for the verifier, the importer and the client, and `verifier → host` for two on-disk layouts.
- **`common` as shared plain values.** `threads` and `platform` each take one item of it; no split pays for itself.
- **`net-packets` and `net-udp` requiring `net-emulator`,** by the decision above. The first reading called the link's constructors seeded test constructors: their seeds are drawn from the server's entropy (`net/src/udp_links.rs:66-80`). `EndpointSetup.conditioner` and `UdpSetup.conditioner`, which no app sets, are in the issue log.
- **`bots → package`, for `ModeBot`.** Every dependant of `bots` requires `package` itself, and `bots`' tests read it, so the cut gives no crate a smaller build; `ModeBot` is the borrowed view its one constructor reads. The first reading cut it.
- **`Package`'s reader and its public fields.** Each package's files are read on demand by the client's asset source, past the life of any borrow, as the field's comment says, and a mode has one reader for each of its packages, so the reader has no single home above them. The value is reached through `Arc<ModePackages>` alone, which hands no `&mut`. The first reading moved the reader to `ModeRead`.
- **`PaceSpeed` beside `console::GameSpeed`.** One is the console protocol's word and the other the pace's, with its `rate` and its order; two `From`s join them at the boundary. The first reading merged them.
- **The session's `VisibilityFilter` over Replicon,** and the scope budget's const assert in the lowest crate that knows its three terms. The first reading put an API of `net-replication` between them.
- **`CheckedTerms` and `OfferedTerms`** have public fields, which `#[non_exhaustive]` seals against construction outside `runner` and not against a write; they are `P08-B7`'s.

### Decisions the owner took

Two were asked, one at a time, and each is recorded under [Decisions](#decisions) with what it refused:

- **The in-process link:** keep the emulator, recorded as *The emulator stays the one in-process link*.
- **Writes between capabilities:** reword the rule, recorded as *A capability writes another's state only downward, through the owner's operations*.

The first reading listed thirteen more as the owner's. The second took ten on their research, as none changes what a player sees, an outside contract or a dependency of the workspace, and each is a decision above: `math` in the base, the IO added by the crate that names it, the `random` proxy, `Reflect`, `values`' off-state, `built`, the exit's bound, the sampler's port, the session crate's name and Replicon. The admission to `units/contracts` is part of the second answer. Two, the transport's header and fuzzing and the LAN check's build, are decisions the design already holds, and stand under Checked and kept.

## Part 2 — Plan

Each batch is one commit, leaves `cargo xtask gate` green, and names the decisions it rewords. A batch that changes the network crates, the server, the host or the client's start also runs `cargo xtask lan`.

### Batch 1 — The exit is bounded, and a server's thread is watched

After `P01-B1`, whose `Exchange` it adds a method to and whose `ClosingWorker` closes through `join_within`.

Files: `crates/base/threads/src/{worker/,exchange/,job.rs}`, `crates/network/net/src/local/{local_server,hosted_server}/mod.rs`, `crates/network/net/src/sim_server/{sim_server_world/mod.rs,server_session/mod.rs}`, `crates/session/host/src/server/{checkpoints/mod.rs,checkpoint_thread.rs,session_dir/{mod.rs,error.rs}}`, `crates/session/host/src/faults/error.rs`, `crates/apps/client/src/{lib.rs,connection.rs,server_watch.rs}`, `docs/design/02-engine-core.md`.

- [ ] `threads/src/worker/mod.rs:16-100` — a holder can join only without a bound, or leave → `Worker::join_within(&mut self, wait) -> JoinOutcome` and `Worker::watch() -> WorkerWatch`, the thread's wrapper raising the flag and notifying from a drop guard. Tests: a thread that ends is `Joined`; one blocked past `wait` is `Left`, and the call returns within `wait`; a panic passes on from `join_within`; `ended()` is false while it runs and true after a return and after a panic.
- [ ] `threads/src/exchange/` — `Exchange::wait` has no bound → `wait_within(wait) -> Result<Option<A>, Unanswered>` beside it. Tests: an answer in time is `Ok(Some(_))`; no job on the thread is `Ok(None)` at once; a worker blocked past `wait` is `Err(Unanswered { waited: wait })` within `wait`, and a later call gives the answer once it came.
- [ ] `local_server/mod.rs:43-50,295-299`, `hosted_server/mod.rs:39-45,196-200` — `_worker` is never checked, and its drop joins the server's thread over durable writes with no bound → the field `worker`, `watch()`, `stop(self) -> JoinOutcome` within `STOP_WAIT`; `Drop` sets the flag and leaves the worker.
- [ ] `apps/client/src/server_watch.rs` (new) — a server thread that ended is seen as a lost link after the idle timeout → `ServerWatch` and `ServerWatch::end_with_server` in `Last`, inserted by `run` where `Connection::watch` gives a watch. Test: a server whose app returns on its second frame ends its client with an error in the frame after, not after the idle timeout.
- [ ] `apps/client/src/lib.rs:212-214`, `connection.rs` — `drop(connection)` → `Connection::stop(self)`; a `Left` outcome is logged and ends the process with an error code.
- [ ] `checkpoints/mod.rs:132-141`, `checkpoint_thread.rs:144-148`, `faults/error.rs:9` — `settle` waits for a snapshot with no bound → `settle(world, EXIT_WAIT)`, one deadline for its whole loop, through `CheckpointThread::wait_within`; an unanswered wait is `SnapshotWriteError::Unwritten { waited }`, which `ServerSession::end` (`server_session/mod.rs:70-73`) returns as it returns a failed write. *Suspected* that each of `end`'s three callers is followed by the server's exit; `live_match.rs:549` is the one to read first. Test: a snapshot write that stalls returns `settle` within `EXIT_WAIT` with `Unwritten`, and the session ends with no result.
- [ ] `sim_server_world/mod.rs:155-161`, `session_dir/mod.rs:264-278`, `session_dir/error.rs:58` — the last log is published durably on the frame thread, with no bound → `SessionDir::publish_within(layout, id, shape, seed, EXIT_WAIT)` on `Job::Publish`; `publish` and `publish_into` take `&ServerLayout` (*suspected* that they read the directory's layout alone; `P08-B1`'s `ReportWork::Journal` then carries the layout where it declares `Arc<ServerDir>`); `SessionPublishError::Unwritten { waited }`. Tests: the published file is byte-identical to today's; a publish that stalls ends `exit_due` within the bound with `Unwritten`, and the next start restores and publishes the session from its journal.
- [ ] `docs/design/02-engine-core.md`, An exit waits two seconds for a disk — it names the journal, the log streams and the receipts → also the last snapshot and the published log, and the bounded join of a local server.

### Batch 2 — A key has one owner

Files: `crates/network/net-udp/src/{server_identity.rs,udp_server/mod.rs}`, `crates/network/net/src/{udp_links.rs,local/local_server/opened_server.rs,sim_client/mod.rs}`, `crates/session/protocol/src/{signer.rs,entropy.rs,nsec/mod.rs}`, `crates/session/host/src/{client/session_signer.rs,key_file/mod.rs}`, `crates/apps/client/src/{lib.rs,shell/lobby_screen/mod.rs}`.

- [ ] `server_identity.rs:17-18,30-33,55-56`, `udp_server/mod.rs:41` — the identity keeps the root secret for the endpoint's life → `ServerIdentity { presented, reset }`, both keys derived in `raw_key(&ServerSecret)` and `certificate(&ServerSecret, chain)`. Test: the TLS key and the reset key equal today's for a fixed secret.
- [ ] `udp_links.rs:39-40` — builds a `ServerSecret` that lives on → a `Zeroizing` temporary that the derivation borrows.
- [ ] `opened_server.rs:50-52` — derives the TLS key a third time → reads it from the identity it built.
- [ ] `entropy.rs:31`, `nsec/mod.rs:37`, `signer.rs:43` — a public API returns a `Copy` `Keypair` → `Signer::generate(entropy)`, `Signer::from_nsec(bytes, entropy)`; `Entropy::keypair`, `decode_nsec` and `Signer::new` become `pub(crate)`. Callers: `apps/client/src/lib.rs:179-180,223`, `host/src/key_file/mod.rs:18-19,31`. Tests build theirs through `protocol`'s `TestKey`, which gains `signer_with(key: Keypair, fixed: u8) -> Signer` for the one test that picks its entropy (`host/src/client/join_state/mod.rs:753,781`).
- [ ] `host/src/client/session_signer.rs` (whole), `sim_client/mod.rs:70-135` — a `Mutex<Option<Signer>>` moves a key through a plugin's `&self` → `SimClientSetup`, with `check` and `spawn` as they are and `install(self, &mut App)`; the file is deleted. Callers: `apps/client/src/lib.rs:176-210`, the net harness (`in_process_match/match_stack.rs:72`), `test_app.rs`.
- [ ] `apps/client/src/shell/lobby_screen/mod.rs:72` — `Arc<Signer>` with one holder → `Signer`.

### Batch 3 — Kinds say what a crate may link

Files: `crates/base/{vitals,process-vitals,log,logging}/`, `crates/session/{host,package-disk}/`, `crates/network/net/src/sim_server/{server_app_setup.rs,server_vitals.rs}`, `crates/apps/{client,server}/`, `crates/test/rules/src/manifests.rs`, `Cargo.toml`, `docs/design/02-engine-core.md`.

- [ ] `vitals/src/process_vitals/`, `vitals/Cargo.toml` — a problem crate requires `platform` for its process half → `crates/base/process-vitals` (kind `io`) takes `ProcessVitals`; `vitals` keeps `ProcessSection` and gains `ProcessSource`, and drops `campfire-platform`. Callers: `apps/client/src/lib.rs:25,121`, `apps/server/src/main.rs:41,73`.
- [ ] `host/src/vitals/vitals_sampler/mod.rs:13,32,79,169-171`, `net/src/sim_server/server_app_setup.rs:26,61` — glue names the OS's reader → `Box<dyn ProcessSource>`. Tests, with a source of fixed values: a read that fails reports `ProcessVitalsLost` once and the section is none from then on; a read that succeeds gives the exact section.
- [ ] `logging/src/log_tap/` → `log/src/log_tap/`; `host/src/console/console_stdio.rs:15` imports it from `log`, and `host/Cargo.toml` drops `campfire-logging`.
- [ ] `logging/Cargo.toml:8` — `problem` → `io`. `package-disk/Cargo.toml:8` — `glue` → `io`.
- [ ] `rules/src/manifests.rs:149-185` — `problem` is checked for the engine alone → also for `OS_PROXIES` and `io` crates in its required closure, with a case of each in the sample test. `:259` — `NO_SIM_DEPENDENCY` gains `campfire-platform` and `campfire-threads`.
- [ ] `docs/design/02-engine-core.md` — Every crate declares its kind: `io`'s meaning and the problem rule; Four instruments, in a base crate: `vitals` over `serde` alone, and the process section a crate of its own; the modules table.

### Batch 4 — The session's top crate takes its name, and layers become a table

Files: `crates/network/net/` → `crates/session/session/`, `crates/sim/math/` → `crates/base/math/`, `Cargo.toml:72,106,153,154`, `crates/test/rules/src/{layers.rs,bans.rs}`, the `use campfire_net::` sites (24 files of `client`, 5 of `server`, 15 of `net-harness`, 4 of `lan-check`), `docs/design/`.

- [ ] `crates/network/net` — the session's server and client, named and filed as the stack → `crates/session/session`, package `campfire-session`.
- [ ] `crates/sim/math` — the one crate of the sim's directory every layer takes → `crates/base/math`. `rules/src/bans.rs:1031` — `TICK_CRATES` gains `crates/base/math/`.
- [ ] `rules/src/layers.rs:14-66` — a total order of prefixes, an exemption, and no check of an optional edge → the `Layer` table, `layer()` by the longest prefix, `layer_problems` over required and optional edges but an optional one to a `test` crate. Sample test: a capability that requires a network crate fails; a network crate that requires a sim crate fails; a crate in no layer fails; a `takes` that names no layer fails.
- [ ] `docs/design/02-engine-core.md` — Layers; The stack's crates are `net-<name>`; The session host is a crate apart from its glue to the stack; the modules table. `11-net-stack/layering.md`, A stack crate depends on Campfire's base crates, never on `sim` or a capability: it loses its exception for `math`.

### Batch 5 — An IO is added by the crate that names it, and no feature picks it

After batch 4.

Files: `crates/network/net-stack/{Cargo.toml,src/layers/mod.rs}`, `crates/session/session/{Cargo.toml,src/lib.rs,src/local/,src/session_lister/mod.rs,src/sim_client/mod.rs}`, `crates/session/protocol/src/listing_writer.rs` (new), `crates/session/relays/src/relay_writer/mod.rs`, `crates/apps/{client,server}/`, each manifest that names a feature `udp`, `emulator` or `hosting`, `docs/design/`.

- [ ] `net-stack/Cargo.toml:10-36`, `src/layers/mod.rs:10-46` — features `emulator` and `udp` choose what a public plugin group contains → no feature but `internals`; `PacketSessionLinkPlugin` always; `net-endpoint` required; no `EndpointPlugin` in a group. Each crate that names an IO adds its plugin: `apps/server/src/main.rs`, `apps/client/src/lib.rs` and the hosted server's app for `UdpIo`; `SimClientSetup::install` and `LocalServer::start` for the in-process IO; the stepper and the harnesses for theirs.
- [ ] `session/Cargo.toml:10-16`, `src/lib.rs:15,25,27,38`, `src/local/mod.rs:4` — `udp` and `hosting`, on in every app → removed, with the optional `net-socket` and `relays` edges and their gates.
- [ ] `local/hosted_server/` — glue that binds a socket and starts a relay writer, behind `hosting` → moved whole, with its tests, to `apps/client/src/hosted_server/`, beside its one caller (`connection.rs:137`); `OpenedServer` with its fields, `open` and `tls_key`, and `LocalLobby::open` (`local_server/mod.rs:218`), become `pub`.
- [ ] `session_lister/mod.rs:12,23,43-45` — names `RelayWriter` → `SessionLister<W: ListingWriter>`; the trait in `protocol`, its impl in `relays`, whose inherent `give` and `take_failure` become the trait's; `apps/server` (`main.rs:223-242`) and the hosted server build the writer and add `SessionLister::<RelayWriter>::list`. Tests, over a writer that records what it is given: the lister signs at the first frame, at a change in a later second, and at the renewal, with exact timestamps; a failure the writer holds is taken once.
- [ ] `docs/design/02-engine-core.md`, Every crate declares its kind — drop "or holds one only behind a feature an app turns on". `11-net-stack/testing.md:171` — the false sentence goes. `11-net-stack/api.md`, A feature exists only with a caller and a test: unchanged, and now true of the stack.

### Batch 6 — Vocabulary at the level of its users

After batch 4. `P09-B4` moves `SettingsFile`, which cuts `client-files → protocol`.

Files: `crates/base/{common,random}/`, `crates/network/{net-core,net-port-map,net-udp,net-socket}/`, `crates/session/{protocol,relays,runner,host}/`, `crates/apps/client/`, `crates/test/{harness,rules}/`, `clippy.toml`, `docs/design/02-engine-core.md`.

- [ ] `net-core/src/tls_key.rs` → `common/src/tls_key.rs`; `protocol/Cargo.toml` drops `campfire-net-core`.
- [ ] `net-core/src/random.rs` → `crates/base/random` (kind `proxy`); `clippy.toml` bans `getrandom`'s functions; `rules`' proxy list and `NO_SIM_DEPENDENCY` gain it; `net-port-map` drops `campfire-net-core`. `random.rs:3-5` — the comment becomes true.
- [ ] `protocol/src/entropy.rs:16` — a second caller of `getrandom` → `Random::os().fill`.
- [ ] `relays/src/relay_reader.rs:137`, `web_socket/mod.rs:133,440` — three bare reads of the OS → an `Entropy` each of `RelayReader::start` and `RelayWriter::start` is given; `relays` drops `getrandom`. Callers: the two builders of a lister's writer, the client's lobby, `lan-check`. Test: a fixed entropy gives the exact nonce, mask and first retry wait.
- [ ] `protocol/src/public_key/{mod.rs,error.rs}` (new) — `protocol`'s public signatures name `XOnlyPublicKey` → `PublicKey`, serde-transparent; `runner`, `host`, `client` and `harness` drop `secp256k1` (`runner/src/session_rules/mod.rs:13`, `host/src/client/server_pin.rs:4`, `host/src/events/listening.rs:6`, `client/src/command_line/mod.rs:14`, `client/src/shell/lobby_listings/mod.rs:3`). Tests: hex, and serde in a text and a binary format, equal `XOnlyPublicKey`'s for a fixed key; 32 bytes that are no point are `PublicKeyError`.
- [ ] `runner/src/arena.rs`, `runner/Cargo.toml:12,37-53` — a fixture behind six optional dependencies → `runner/tests/arena/mod.rs`, the six as dev-dependencies. *Suspected* that it reads only public items; if not, it goes to `crates/test/harness`.
- [ ] `docs/design/02-engine-core.md`, One source of OS random bytes — the source is `random`, which `Entropy` and the stack both read.

### Batch 7 — The server's rate leaves the shared pace, and the console's lines their lock

Beside `P10-B3`, which makes the pace one resource a world, and `P08-B7`, which holds the checked terms.

Files: `crates/session/host/src/{pace/,console/console_stdio.rs}`, `crates/session/session/src/{sim_server/{server_load.rs,server_pace/mod.rs},local_pace/mod.rs}`.

- [ ] `host/src/pace/mod.rs:14-18,89-101` — one `Arc` of three atomics for two jobs, what a player asks and the rate the server sustains, so a local client holds its server's rate → `Pace { paused, speed }`; `sustain` and `rate` become `ServerPace`'s, over a plain `sustained_hz`, and `server_load.rs:16,99-104` writes `ResMut<ServerPace>`. `local_pace/mod.rs:20,31`: *suspected* that the client reads `Pace::rate` there; it then reads the rate its server tells, as a client of a server elsewhere does. Tests: the server's rate follows its load with the exact window math of today; at `Fastest`, a local client's rate is the rate its server told.
- [ ] `host/src/console/console_stdio.rs:32,70,144-149` — a `Mutex` its one system never locks, only `get_mut`s → `SyncCell<Receiver<Vec<u8>>>`.

### Batch 8 — The capabilities' promises, held by types

`P07-B1` gives production the one keeper of its places; this batch adds what it leaves.

Files: `crates/capabilities/core/{declarations,script,actions,names}/`, `crates/capabilities/{capabilities,navigation,combat,production,progression,airfields}/`, `crates/test/rules/`, `docs/design/`.

- [ ] `declarations/src/book.rs` — `resource_scope` hands `Mut<Book>` → `BookWorld::with_book`; the four sites call it (`combat/src/damage_pass.rs:407`, `production/src/trains.rs:276`, `production/src/construction/mod.rs:78`, `progression/src/progression_effect.rs:291`). A `rules` test refuses `Mut<'_, …Book>` outside `declarations`, with a sample that fails it.
- [ ] `capabilities/src/release/mod.rs:279-281,592` — the build names one capability's step → `Declarations::built`; `Navigation::declare` declares `load_map`; the `Installer` gathers; `ignored!` gains the word. Test: a release with no navigation runs no step, and the declaration audit names `built`.
- [ ] `script/src/scripts/view/unit.rs:58-70`, `script/src/scripts/error.rs:42` — a stale row is caught in a debug build alone → `Err(ApiError::Stale)` in every build. Test: a handle whose row another unit took fails its call with `Stale`, and reads nothing.
- [ ] `script/src/scripts/view/view_column.rs:22`, `declarations/src/declarations.rs:109`, `units/src/script/view_reader.rs:400-406`, the ten columns (`actions/src/actions_column.rs:75-88` first) — a column fetches its book at its first batch and compares pointers after → `ViewColumn::new(&World)`, which `ViewReader::add_source` calls with the world it is given (`capabilities/src/release/installer.rs:199`) in place of `C::default()`. *Suspected* that no production path replaces a book after the build: the one found is the `internals`' `BookLoad::load_into`, which then runs before the column is built.
- [ ] `production/src/made_at.rs:19-22` — public fields on half of a pairing → private, with `producer()` and `place()`.
- [ ] `names/src/kind_names.rs:27-28,77-80` — a gated trait method, which can move → an extension trait in the file's `internals` mod.
- [ ] `rules` — a system's `Local` is scratch by convention → a test that each `Local<T>` names a type of an allow-list of scratch kinds (`QueryState`, `SystemState`, the scratch buffers by name), with a sample that fails it.
- [ ] `units/src/contracts/` — eleven of the 66 contracts join two crates that already have an edge (*suspected*: the count of the capabilities' reader, not read again) → each is read against the reworded rule: one whose every reader requires its provider moves to the provider's crate; one with a reader below or beside the provider stays.
- [ ] `docs/design/02-engine-core.md`, Contracts through `units`, and `AGENTS.md`, Direction, "a capability asks another for its work through a contract below both, never by writing its state" — both reworded to the downward rule, with what enters `units/contracts`: a contract whose two parties have no edge between them. The 0 A.D. source stays, read as it is: a component takes another's interface and calls it.

### Batch 9 — Replicon's importers are a list, the stack's clock, the patch's end

Files: `crates/network/{net-replication,net-packets,net-port-map,net-endpoint}/`, `crates/base/threads/src/job.rs`, `crates/test/rules/`.

- [ ] `net-replication/src/{client_bridge_plugin,server_bridge_plugin,confirmed_tick_map}/` — the bridges to Replicon sit among the crate's 117 files → under `net-replication/src/replicon/`, unchanged.
- [ ] `rules/src/bans.rs` — eight crates import `bevy_replicon`, and no rule lists who may → `REPLICON_IMPORTERS`, each with what it takes, and a sample that fails on a ninth.
- [ ] `net-packets/src/shared_core.rs:23`, `endpoint_runtime/mod.rs:115,165` — the OS's time read beside the clock the core is given → behind `HoldTiming`, which records nothing on a driven clock. `net-port-map/src/turn_wait.rs:94,99,108` → `map_io`'s clock. `P10-B3` holds `server_load.rs:50`.
- [ ] `rules` — the patch's end is a comment (`Cargo.toml:263-267`) → a test that `[patch]` holds only the entries a list names, each with the release that ends it.
- [ ] `threads/src/job.rs` — a local or hosted match runs two threads named `net-endpoint` → `Job::ServerEndpoint` and `Job::ClientEndpoint`, chosen by the endpoint's side.
- [ ] `net-packets/src/endpoint_pieces.rs:76-97` — `PlainEstablishment`, `plain_client` and `plain_server` are public and reached from tests alone → into the file's `internals` mod.

### Batch 10 — Every feature's off-state is built, or the feature goes

Files: `checks/xtask/src/lanes/mod.rs`, `crates/network/{net-core,net-payload}/Cargo.toml` and the twelve manifests that name `bevy_reflect`, `docs/design/02-engine-core.md`.

- [ ] `checks/xtask/src/lanes/mod.rs:18,29` — `values` without `ecs` is compiled by no command → one step of the gate, selected as the lint of the build that ships selects its binaries (`:185,236,262`), that checks `campfire-values`, `campfire-package-format`, `campfire-package-disk` and `campfire-client-files` together with no feature.
- [ ] `net-core/Cargo.toml:11,22`, `net-payload/Cargo.toml:12,18`, the 99 derives of the network crates — `Reflect` with no reader → removed, with `bevy_reflect` from each manifest that names it for them. The build is the check: a bound that names `Reflect` fails it.
- [ ] `docs/design/02-engine-core.md`, Every crate declares its kind — a problem crate's optional dependency may be glue, and its off-state is the build its kind describes, which the gate compiles.

### Batch 11 — Documents follow the code

Documents alone; ends with `cargo rules`.

- [ ] `docs/design/02-engine-core.md:115`, A plain type's state impls sit beside it — "`units`' `SimComponent` and `Replication`" → `sim`'s `SimComponent` and `states`' `Replication`.
- [ ] `docs/design/02-engine-core.md:118`, The senders' `Order` lives at the top — "`Order` and its `Action`" → `Order { units, directive }` and `Directive`.
- [ ] `docs/design/02-engine-core.md:249`, A hook skips a restore's rules — "a hook that asserts a rule of the state" → a hook that asserts or derives: two of the three hooks that read `Restoring` derive state (`navigation/src/fliers.rs:121`, `stats/src/level.rs:62`).
- [ ] `docs/design/02-engine-core.md:124`, The core's crates in order — "four layers" → one layer of the rule, ordered by Cargo, as every pair of its crates is joined by a path.
- [ ] `docs/design/02-engine-core.md`, The session host is a crate apart from its glue to the stack — "names no network item" → no link, channel or plugin of the stack: `host` names `NetTick` and `Instant` of `net-core` in `MatchClock` and the sampler.
- [ ] `docs/design/02-engine-core.md:343-561` — about 220 decisions of the client sit in the engine core's document → a document of the client's own.
