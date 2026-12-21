# Review: the foundation's dependency graph and ownership graph

A review of `source/` by the review-modules method, made 2026-12-21 at `37c182e19`. It reads the workspace through two graphs only: which crate requires which, and who owns what at run time, from the base crates to the process roots. The code review of each part is `.notes/review-workspace.md`; its open items are named here as `P<part>-B<batch>` and are not repeated. Paths are relative to `source/`; a design document is named as the code cites it, relative to `docs/design/`.

- **Part 1, the proposal:** the verdict, the root causes, and the target: the dependency graph, the data structures, the ownership graph with every shared-ownership verdict, the call graph, the layout, and the decisions with their sources.
- **Part 2, the plan:** twelve batches as `[ ]` items, most impactful first. Whoever addresses an item deletes it.

## Part 1 — Proposal

### Scope and method

- **The crate graph was built from `cargo metadata`,** not from the documents: 87 crates, each with its kind, its required, optional and dev edges, and its required closure.
- **The ownership graph was built from the code:** every `Arc`, `Rc`, `RefCell`, `Cell`, `Mutex`, `RwLock`, atomic, `static`, `thread_local!`, `OnceLock`, `LazyLock`, `unsafe`, `dyn Any`, `Arc::ptr_eq`, non-send resource and feature gate of the production code was found by search and judged, and one ownership tree was drawn for each process root.
- **Four readers, one each for** the base and the sim; the capabilities' core, the top crate and the edges between capabilities; the network; the session and the process roots. Each finding below was read again at its site during the merge, unless it is marked *suspected*.
- **Nothing was built or run** but `cargo rules`, as this file is a note.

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

The defects are of seven kinds. None needs a redesign; three change the crate graph, two change who owns what, one is a robustness bug on the exit path, and one is a set of promises kept by convention.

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
- Six crates import `bevy_replicon`, the session's `data_filter` among them, so the nine places where Replicon's assumptions meet the stack's are bridged in five crates. One has a hard ceiling: 27 of Replicon's 32 filter scopes are used (`net/src/sim_server/data_filter/mod.rs:376-380`).

**C. The test network model is under the production transport.**
Singleplayer links its two apps by `EmulatedNetwork` at its perfect setting. So `net-packets` and `net-udp`, production problem crates, require `net-emulator`; `EndpointSetup.conditioner` and `UdpSetup.conditioner` are public fields no shipped app sets; the production link is built by the seeded test constructors `UdpServer::emulated` and `UdpClient::emulated` (`net/src/udp_links.rs:65-83`); and each in-process message crosses the model's mutex.

**D. A vocabulary type lives with its first user, so each other user inherits that crate's closure.**

- `TlsKey` is in `net-core`: `protocol` requires `net-core` for one alias (`protocol/src/server_listing/mod.rs:6`), and the verifier, the importer, the soak and the Zero Hour check hold `net-core`, `net-bytes`, `bytes` and `bevy_platform` through it.
- `protocol`'s public signatures name `secp256k1::XOnlyPublicKey`, so `runner`, `host`, `client` and `harness` each declare the curve library to name a key.
- `SettingsFile` is in `client-files`, which so requires `protocol`, which puts `secp256k1` and `getrandom` in the importer's build (`P09-B4` moves it; still open).
- `bots` requires `package` for one borrowed view, `ModeBot` (`bots/src/thinking_bot/mod.rs:8`).
- `runner` holds a test fixture, `Arena`, as six optional dependencies and a feature, for one test file.
- The OS's random bytes are read by two wrappers of two shapes (`net-core`'s `Random`, `protocol`'s `Entropy`) and by three bare `getrandom::fill` calls in `relays`, whose masks and jitter no seed can fix; the comment at `net-core/src/random.rs:3-5` claims one source.

**E. The exit's bound and the threads' supervision stop short of the largest writers.**

- `exit_due` (`net/src/sim_server/sim_server_world/mod.rs:131-161`) bounds the journal's close, then waits with no bound for the checkpoint thread's snapshot (`host/src/server/checkpoints/mod.rs:132-141`) and writes the published log durably on the frame thread (`host/src/server/session_dir/mod.rs:264-278`).
- A local or hosted server's holder sets a flag and joins the server's thread with no bound (`net/src/local/local_server/mod.rs:49,295-299`, `hosted_server/mod.rs:44,196-200`), on the path of a player's closed window. "An exit waits two seconds for a disk" refuses exactly this.
- The field is `_worker`, and nothing checks it: a server thread that ends while its client plays is seen as a lost link after the idle timeout.

**F. A secret or a shared value has more holders than it has owners.**

- `ServerIdentity` keeps the server's root secret for the endpoint's life (`net-udp/src/server_identity.rs:17-18`), though it is read twice, at construction, to derive the TLS key and the reset key. The root has a second long-lived owner in the crate that parses every hostile packet.
- `Entropy::keypair` and `decode_nsec` are public and return `secp256k1::Keypair`, which is `Copy`, against "A key has one owner".
- `SessionSigner(Mutex<Option<Signer>>)` (`host/src/client/session_signer.rs:9`) is a lock and an option that model a move, because the client is composed by a `Plugin`, whose `build` takes `&self`; the server is composed by a consuming builder and needs none.
- `Pace` is one `Arc` of three atomics doing three jobs, cloned into up to seven resources, and built even where one thread holds it (`net/src/sim_server/server_app_setup.rs:111-118`). A local client holds the server's `sustained_hz`, the "second way to its rate" the design refuses.
- `ConsoleStdio.lines` is a `Mutex<Receiver<_>>` locked by its one system, and `MatchConsole.queues` a mutex of the same kind (`P08-B3`).
- `Package` is four public fields, one of them a live `Arc<PackageReader>` over a directory, inside a value presented and shared as loaded content (`package/src/package.rs:18-25`). `CheckedTerms` and `OfferedTerms` are checked values with public fields (`runner/src/session_rules/mod.rs:36-41,51-55`).

**G. A promise of the design is kept by convention where a type or a rule can keep it.**

- "A book is an immutable resource", but `World::resource_scope` hands `Mut<Book>` at four sites (`combat/src/damage_pass.rs:407`, `production/src/trains.rs:276`, `production/src/construction/mod.rs:78`, `progression/src/progression_effect.rs:291`); all four only read, and one `mut` would compile a write.
- "Contracts through `units`" says a capability never writes another's state. The code writes downward, along a need or a use, through the owner's public methods, at about twenty sites; and production's pairing of `HeldPlaces` with `MadeAt` has a second keeper in `airfields` (`P07-B1`).
- `Release::build` names one capability's step, `Navigation::load_map` (`capabilities/capabilities/src/release/mod.rs:279-281`, again at `:592`), the one thing a module does that the walk does not carry.
- A script's unit handle guards a stale row by `debug_assert_eq!` alone (`core/script/src/scripts/view/unit.rs:58-70`): in the build that ships, a handle whose row moved reads another unit, in bounds, inside the deterministic sim. *Suspected* that a script can reach it today; every route out of a call found is closed.
- A view column is default-built with no world, so it fetches its book at its first batch and compares `Arc` pointers at each later one (`core/actions/src/actions_column.rs:75-88`), a fact of the install read each batch.
- `values`' `ecs` feature has an off-state three crates really build against, and no command compiles it.
- 184 system `Local`s are scratch by convention; no audit or snapshot sees one.
- Five sentences of the design name code that has moved, and the client's decisions sit in the engine core's document (batch 12).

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
| `net → net-socket`, `net → relays` (optional) | the hosted server, the lister | the app injects the socket and the writer |
| `net-stack → net-socket`, `net-packets`, `net-endpoint` (optional) | the plugin groups' endpoints | the app adds its IO's plugin |
| `net-packets → net-emulator`, `net-udp → net-emulator` | the in-process link | `MemoryWires`; the emulator requires `net-packets` |
| `protocol → net-core` | `TlsKey` | `TlsKey` moves to `common` |
| `net-port-map → net-core` | `Random` | `Random` moves to `random` |
| `runner`, `host`, `client`, `harness` → `secp256k1` | `XOnlyPublicKey` | `protocol::PublicKey` |
| `client-files → protocol` | `SettingsFile` | `P09-B4` |
| `bots → package` | `ModeBot` | `ThinkingBot::new` takes its four values |
| `runner → actions`, `math`, `stats`, `units`, `values`, `vision` (optional) | `Arena` | the fixture moves to the test that uses it |
| session → `bevy_replicon` | `data_filter` | a typed API of `net-replication` |

Kinds after the change:

| Kind | Means | Rule |
| --- | --- | --- |
| `problem` | one problem with no engine and no OS in it | its required closure holds no engine crate, no `io` crate, and none of `platform`, `store`, `threads` |
| `io` | an engine-free crate that holds an IO of the OS: a socket, a file, a thread or a process global | its required closure holds no engine crate |
| `proxy` | a proxy of the bans | as today |
| `glue` | what binds problem crates to the ECS | requires no `io` crate, with no clause for a feature |
| `test`, `check`, `app` | as today | a library requires no `test` crate |

`logging`, `package-disk` and the new `process-vitals` become `io`; `net-emulator` becomes `test`; the new `random` is a `proxy`.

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

#### B. The session's top crate and its IO

```rust
// crates/session/session/   (was crates/network/net; package `campfire-session`, no feature but `internals`)

// crates/network/net-stack/src/layers/mod.rs: no `#[cfg(feature)]`; `shared` adds
// `PacketSessionLinkPlugin` always, and no `EndpointPlugin`. `net-stack` has no feature but `internals`.

// crates/apps/server, crates/apps/client: the app that owns an IO adds its plugin
app.add_plugins(EndpointPlugin::<UdpIo>::default());
// crates/session/session/src/local/: the crate that builds a local link adds
app.add_plugins(EndpointPlugin::<MemoryWires>::default());

// crates/session/session/src/local/hosted_server/mod.rs
pub struct HostedServerSetup<E: Bundle> {
    /// The server's endpoint on the socket its caller bound.
    pub endpoint: E,
    pub local: SocketAddr,
    pub tls_key: TlsKey,
    /* rest unchanged */
}

// crates/session/protocol/src/listing_writer.rs
/// What publishes a server's signed listings: the port a lister holds.
pub trait ListingWriter: fmt::Debug + Send + Sync + 'static {
    /// Takes the newest listing, which replaces one not yet published.
    fn give(&self, event: NostrEvent);
    fn take_failure(&self) -> Option<ListingFailure>;
}
// crates/session/relays: `impl ListingWriter for RelayWriter`

// crates/session/session/src/session_lister/mod.rs
pub struct SessionLister { writer: Box<dyn ListingWriter>, /* rest unchanged */ }
impl SessionLister {
    pub fn new(writer: Box<dyn ListingWriter>, fields: ListingFields, server: &ServerSetup) -> Self;
}
```

- `ServerAppSetup<E: Bundle>` is already generic over its endpoint; only the `ServerSocket::bind` call moves, to `apps/client/src/connection.rs`, beside the client's own bind.
- `ListingFailure` is the type `RelayWriter::take_failure` returns today, moved to `protocol` with the trait.

```rust
// crates/network/net-replication/src/replicon/   (one tree for every bridge to Replicon)
//   client_bridge.rs, server_bridge.rs, channel_map.rs, confirmed_tick_map/, network_ids.rs,
//   scope_budget.rs, filter.rs
pub const SCOPES_LEFT: u32;                       // 32 less the stack's, the rooms' and the session's
pub trait AppFilterExt {
    /// Sends `C` to a client only while it holds the scope `scope`.
    fn filter_component<C: Component>(&mut self, scope: SessionScope) -> &mut Self;
}
pub struct SessionScope(/* private: an index below `SCOPES_LEFT` */);
impl SessionScope { pub const fn new(index: u32) -> Self; }   // a const assert holds the budget
```

No crate above `net-replication` imports `bevy_replicon`; `net-messages`, `net-interpolation`, `net-prediction` and `net-despawns` take what they name of it through `net-replication`'s `replicon` tree or stay below it as today, each import listed in one `rules` allow-list.

#### C. The in-process link

```rust
// crates/network/net-packets/src/memory_wires.rs
/// One end of a pair of datagram queues inside a process: a perfect, bounded pipe.
pub struct MemoryWires { /* its inbound queue, its peer's, a wake for each, a fixed address */ }
impl MemoryWires {
    /// Two ends, each holding at most `capacity` datagrams inbound; a full queue drops, as a
    /// socket's buffer does.
    pub fn pair(capacity: NonZeroUsize) -> (Self, Self);
}
impl DatagramIo for MemoryWires { /* ... */ }

// crates/network/net-emulator/   (kind `test`; requires net-packets)
pub struct EmulatedWires { /* moved from net-packets/src/emulated_wires.rs */ }
/// An IO whose received datagrams pass a link model first.
pub struct Conditioned<Io: DatagramIo> { inner: Io, model: LinkConditioner }
impl<Io: DatagramIo> DatagramIo for Conditioned<Io> { /* ... */ }

// crates/network/net-udp/src/admission_setup.rs
impl AdmissionSetup { pub const fn unlimited() -> Self; }   // the one peer of a process
```

- `EndpointCore` loses its `Option<LinkConditioner>`; `EndpointSetup` and `UdpSetup` lose `conditioner`; `UdpServer::emulated` and `UdpClient::emulated` go, and callers use `endpoint(io, …, random)`, which exists.
- `PlainEstablishment`, `EndpointPieces::plain_client` and `plain_server` move into `net-packets`' `internals`.
- The link stays sealed, so "The answer binds to the TLS session" is untouched.

#### D. Vocabulary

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
impl RelayReader { pub fn start(relays: Vec<RelayUrl>, filter: Filter, entropy: Entropy) -> Self; }
impl RelayWriter { pub fn start(relays: Vec<RelayUrl>, most: NonZeroUsize, entropy: Entropy) -> Self; }

// crates/session/protocol/src/public_key.rs
/// A player's or a server's public key: the one name of the curve's type outside `protocol`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PublicKey(XOnlyPublicKey);
impl PublicKey {
    pub fn from_bytes(bytes: &[u8; 32]) -> Result<Self, PublicKeyError>;
    pub fn to_bytes(self) -> [u8; 32];
}
// `Display` and `FromStr` in hex, and serde as the bytes `XOnlyPublicKey` gives today, so no
// golden and no wire byte moves.

// crates/session/bots/src/thinking_bot/mod.rs
impl ThinkingBot {
    pub fn new(script: ScriptId, think_ms: NonZeroU32,
               params: Arc<[(DeclaredName, ModeParam)]>, data: Option<Arc<DataTree>>) -> Self;
}
```

- `clippy.toml` bans `getrandom`'s functions; `random`'s crate root alone `expect`s the ban.
- `Entropy` and `Random` stay two types, as their contracts differ: a `Copy` source of 32-byte draws a signer reads through `&self`, and a seeded stream a holder steps through `&mut self`. Both now reach the OS through one call.

#### E. The exit and a server's thread

```rust
// crates/base/threads/src/worker/mod.rs
/// How a bounded join ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome { Joined, Left }
/// Whether a worker's thread ended, for a holder that cannot reach the worker.
#[derive(Debug, Clone)]
pub struct WorkerWatch(/* the flag and the condition variable its thread raises as it ends */);
impl WorkerWatch { pub fn ended(&self) -> bool; }
impl Worker {
    pub fn watch(&self) -> WorkerWatch;
    /// Waits `wait` at most for the thread to end: joins it, passing its panic on, or leaves it.
    pub fn join_within(self, wait: Duration) -> JoinOutcome;
}

// crates/session/session/src/local/local_server/mod.rs   (HostedServer the same)
pub struct LocalServer { stop: Arc<AtomicBool>, pin: ServerPin, link: Option<LocalLink>, worker: Worker }
impl LocalServer {
    pub fn watch(&self) -> WorkerWatch;
    /// Asks the server to stop and waits `wait` at most for its thread.
    pub fn stop(self, wait: Duration) -> JoinOutcome;
}
impl Drop for LocalServer { /* sets the flag and leaves the worker: no drop joins without a bound */ }

// crates/session/session/src/local/server_watch.rs
/// A client's sight of its own server's thread.
#[derive(Resource, Debug)]
pub struct ServerWatch(WorkerWatch);
impl ServerWatch {
    /// Ends the client with an error once its server's thread ended while it plays.
    pub fn end_with_server(watch: Res<'_, Self>, exit: MessageWriter<'_, AppExit>);
}

// crates/session/host/src/server/checkpoint_thread.rs
pub(crate) enum CheckpointWait { Idle, Returned(Returned), Stalled }
impl CheckpointThread { pub(crate) fn wait(&mut self, wait: Duration) -> CheckpointWait; }

// crates/session/host/src/server/report_thread.rs   (the thread P08-B1 adds)
pub enum ReportWork { /* Journal, Replayed: P08-B1's */ Session { session: SessionId, shape: JournalShape, revealed: ServerSeed } }
pub enum ReportDone { /* P08-B1's */ Session(Result<PathBuf, SessionPublishError>) }
impl ReportThread { pub fn wait(&mut self, wait: Duration) -> Option<ReportDone>; }
```

- `Worker`'s wrapper raises the watch's flag from a drop guard, so a panic raises it too.
- An exit waits `EXIT_WAIT` for each of its three writers in turn, the snapshot, the journal and the published log, so a server's stop takes six seconds at most on a disk that stalled, and `LocalServer::stop` is given that sum.
- A log not published in time is not lost: its journal holds it, and the next start restores and publishes it, as after a crash.

#### F. Keys and single owners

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
pub struct SimClientSetup {
    pub main: Arc<Signer>,
    pub session: Signer,
    /* name, server, role, hosting, packages, os, data, bot: SimClientPlugin's fields today */
}
impl SimClientSetup { pub fn install(self, app: &mut App); }                // mirrors ServerAppSetup::build(self)

// crates/session/host/src/pace/mod.rs
/// What a local match's player asks of its pace: the one value its two apps share.
#[derive(Debug, Default)]
pub struct PaceAsk { paused: AtomicBool, speed: AtomicU8 }
#[derive(Resource, Debug, Clone)]
pub struct LocalPace(Arc<PaceAsk>);                                        // one resource in each world of a local match
impl LocalPace {
    pub fn paused(&self) -> bool;
    pub fn set_paused(&self, paused: bool);
    pub fn speed(&self) -> GameSpeed;
    pub fn set_speed(&self, speed: GameSpeed);
}

// crates/session/session/src/sim_server/server_pace/mod.rs
#[derive(Resource, Debug)]
pub struct ServerPace { session: TickRate, sustained_hz: Option<NonZeroU32>, /* told: unchanged */ }

// crates/session/host/src/console/console_stdio.rs
pub struct ConsoleStdio { lines: SyncCell<Receiver<Vec<u8>>>, /* rest unchanged */ }

// crates/session/package/src/package.rs
pub struct Package { header: PackageHeader, scripts: Vec<Script>, text: PackageText }   // private, read-only accessors
// crates/session/package/src/mode_packages/mode_read.rs
pub struct ModeRead { base: Arc<ModeBase>, files: Arc<PackageReader> }      // the open mode: content and its one reader
impl ModeRead {
    pub fn on(&self, map: Option<&MapName>) -> Result<ModePackages, LoadError>;
    pub fn files(&self) -> &Arc<PackageReader>;
}

// crates/session/runner/src/session_rules/mod.rs
pub struct CheckedTerms { visibility: Visibility, picks: OptionPicks }      // private; built by SessionRules alone
impl CheckedTerms { pub const fn visibility(&self) -> &Visibility; pub const fn picks(&self) -> &OptionPicks; }
pub struct OfferedTerms { terms: SessionTerms, checked: CheckedTerms }
impl OfferedTerms { pub fn into_parts(self) -> (SessionTerms, CheckedTerms); }
```

- `PaceSpeed` goes; `console::GameSpeed` is the one enum of the set, stored by its own checked conversion. `sustained_hz` is a plain field only the server's world holds, so a local client has no way to it.
- `ServerLoad` writes `ResMut<ServerPace>`; `MatchConsole`, `Paced` and the client's `LocalKeys` take `Res<LocalPace>` as a parameter and hold no clone. A dedicated or hosted server builds no `Arc`. This replaces `P10-B3`'s `SharedPace`, which kept the three jobs in one value.
- `ModePackages` is content only: nothing in it does IO. The client keeps the `ModeRead` for its asset source; a server and the verifier drop it after `on(map)`.

#### G. The capabilities' promises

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
pub trait ViewColumn: 'static {
    /// The column over its module's books, which the install has put in.
    fn new(world: &World) -> Self;                       // replaces the `Default` bound
    /* `begin` keeps only what changes during a match */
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
   ├─ resource Checkpoints → thread Job::Checkpoints (owns its copy of the state, a second World)
   │     close waits EXIT_WAIT                                                  ◄ bounded
   ├─ resource ReportThread → its thread (P08-B1); the last log is its job      ◄ bounded
   ├─ resource ServerPace{session, sustained_hz}: plain fields                  ◄ no Arc
   ├─ resource VitalsSampler ─ owns Option<Box<dyn ProcessSource>>              ◄ port
   ├─ resource SessionLister ─ owns Box<dyn ListingWriter> → thread Job::RelayWriter  ◄ port
   ├─ non-send BotDriver (Rhai values)
   └─ entity Server
      ├─ Endpoint<UdpIo>: shared Arc<SharedCore> (frame, IO thread, vitals reader) → thread Job::Endpoint
      └─ ServerIdentity{presented, reset}: derived keys, no root secret          ◄ one owner
shared Arc<Signer> (holders: ServerSetup, Session.role, SessionLister; mutated by: none)

client run(), a local match                                         ownership
├─ owns LogOutputs
├─ shared Arc<ModePackages>: content only (holders: run, JoinState, the server thread's lobby)
├─ owns ModeRead ─ shared Arc<PackageReader> (holders: ModeRead, the asset source's IO tasks)  ◄ reader out of the content
├─ owns Connection::Local{server: LocalServer, data: Arc<ClientDir>}
│  └─ LocalServer{stop, pin, link, worker} → thread Job::LocalServer
│     │   thread boundary: ServerAppSetup crosses once, by move; the App is built and run there
│     └─ owns a second App and World: the server tree above, with Endpoint<MemoryWires>   ◄ pipe
│  shared between the two worlds, all of it:
│  ├─ shared Arc<AtomicBool> stop (holders: LocalServer, the server's ClientStop)
│  ├─ shared LocalPace = Arc<PaceAsk> (one resource in each world; mutated by: keys, console)  ◄ one job
│  ├─ shared Arc<LogSeen> (the consoles, the tap)
│  └─ the MemoryWires pair: one bounded queue each way, a wake each end           ◄ no network model
└─ owns App → main World: the view, the predicting sim and the replication are one World
   ├─ resource PlayerSigner(Signer): moved in by SimClientSetup::install         ◄ no lock
   ├─ resource ServerWatch(WorkerWatch) → the server thread's ended flag         ◄ watched
   ├─ resource ReceiptWriter → thread Job::Receipts
   └─ entity Client: Endpoint<MemoryWires> → thread Job::Endpoint
after app.run(): connection.stop(wait) → JoinOutcome                             ◄ bounded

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
| `EmulatedNetwork = Arc<Mutex<State>>` | `net-emulator` | Kept for the stepper, one network of many apps. Leaves production: `MemoryWires`. |
| `AtomicU64` in `ConfirmedTickMap` | `net-replication` | Kept: Replicon's write fns get `&World`. |
| `Box<dyn Any>` rows, `Box<dyn Seal>`, `Box<dyn …Establish>`, rustls's `Arc`s | the stack | Kept: registry rows read back by their `TypeId`; the seams that keep TLS in `net-udp`; rustls's API. |
| `Arc<Signer>` | `host`, `runner`, the lister, `JoinState` | Kept by "A key has one owner". The shell's has one holder (`client/src/shell/lobby_screen/mod.rs:72`): a plain `Signer`. |
| `ServerSecret` kept in `ServerIdentity` | `net-udp/src/server_identity.rs:17` | Replaced: the identity holds derived keys. |
| `Mutex<Option<Signer>>` | `host/src/client/session_signer.rs:9` | Replaced by a move: `SimClientSetup::install(self)`. |
| `Arc<ModePackages>`, `Arc<ModeBase>`, `Arc<Books>`, `Arc<DataTree>`, `Arc<FileIndex>`, `Arc<FluentResource>` | `package`, `host`, `bots` | Kept: immutable content that crosses to the local server's thread. |
| `Arc<PackageReader>` inside `Package` | `package/src/package.rs:25` | Moved to `ModeRead`, the open mode. |
| `Arc<Pace>`, three atomics | `host/src/pace/mod.rs:14-18` and about fourteen holders | Replaced: `LocalPace(Arc<PaceAsk>)` in a local match only; `ServerPace`'s rate a plain field. |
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
│  └─ Checkpoints::settle(world, EXIT_WAIT)                                    host
│     └─ CheckpointThread::wait(EXIT_WAIT) -> CheckpointWait                   [I/O: snapshot, on Job::Checkpoints]
├─ Session::close_journal() -> Option<JournalShape>                            runner   [I/O: sync, on Job::Journal, ≤ EXIT_WAIT]
├─ ReportThread::send(ReportWork::Session{..})                                 host
└─ ReportThread::wait(EXIT_WAIT) -> Option<ReportDone>                         [I/O: publish, on the report thread]
   ├─ Some(Session(Ok(file)))  → SessionWritten, AppExit::Success
   ├─ Some(Session(Err(e)))    → SessionPublishError logged, AppExit::error
   └─ None                     → SessionUnpublished logged, AppExit::error; the journal restores at the next start

client run()                                                                   apps/client
├─ Connection::local(..) -> Connection                                          builds LocalServer → Worker::start
├─ SimClientSetup{..}.install(&mut app)                                         session/sim_client   (moves the session's Signer)
├─ app.insert_resource(ServerWatch(connection.watch()))
├─ app.run()
│  └─ each frame: ServerWatch::end_with_server → AppExit::error once the server's thread ended
└─ Connection::stop(self, wait) -> JoinOutcome
   └─ LocalServer::stop(self, wait) → Worker::join_within(wait)                 threads   (a panic passes on here)

UdpLinks::local(&Signer) -> LocalPair                                           session/udp_links
├─ UdpLinks::server(signer) -> UdpServer
│  └─ ServerIdentity::raw_key(&ServerSecret) -> ServerIdentity                   net-udp   (derives, keeps no secret)
├─ MemoryWires::pair(capacity) -> (MemoryWires, MemoryWires)                     net-packets
├─ UdpServer::endpoint(wires, AdmissionSetup::unlimited(), Random::os())         net-udp
└─ UdpClient::endpoint(wires, address, Random::os())                             net-udp

ServerAppSetup::build(self) -> App                                              session/sim_server
├─ app.add_plugins(ServerPlugins{..})                                            net-stack: the layers, no IO
├─ app.world_mut().spawn(self.endpoint)                                          the caller's: Endpoint<UdpIo> or Endpoint<MemoryWires>
└─ VitalsSampler::hold(Box<dyn ProcessSource>)                                   host
apps/server main → app.add_plugins(EndpointPlugin::<UdpIo>::default())           the IO's plugin, by the app that owns the IO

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
  threads/src/worker/      + WorkerWatch, JoinOutcome
crates/sim/                geometry, sim
crates/network/            net-* only
  net-packets/src/memory_wires.rs    new; emulated_wires.rs leaves
  net-emulator/            + EmulatedWires, Conditioned<Io>; kind test
  net-replication/src/replicon/      every bridge to Replicon
crates/session/
  session/                 from crates/network/net
    src/local/server_watch.rs        new
  protocol/src/public_key.rs, listing_writer.rs     new
  host/src/client/session_signer.rs  deleted
  runner/tests/arena/      from runner/src/arena.rs
crates/test/rules/src/layers.rs, manifests.rs       the table; the OS check
```

The crate graph after the change is the diagram under [The dependency graph](#the-dependency-graph), with no cycle and no edge the table refuses.

### Decisions

- **Layers are a table of what each takes.** A layer names the layers below it that its crates may require, so two towers that meet only at the session are two entries, and the stack's place needs no exemption. Refused: the ordered list, which can state no pair of independent layers and so let a capability require a network crate; a list with independent siblings on one line, as import-linter's layers contract writes them ("higher layers may depend on lower layers, but not the other way around", siblings split by `|`: [import-linter, Layers](https://import-linter.readthedocs.io/en/stable/contract_types/layers/)), which cannot say that the network is beside three layers at once; a layer derived from the manifests, which the design already refuses. Source: ArchUnit's layer checks state each layer's access by name, `whereLayer("Service").mayOnlyBeAccessedByLayers("Controller")` ([ArchUnit user guide, 4.6](https://www.archunit.org/userguide/html/000_Index.html)).
- **A directory stays a layer.** Refused: a flat `crates/*`, which matklad recommends for a workspace of this size because "tree structure tends to deteriorate over time, while flat structure doesn't need maintenance" ([Large Rust Workspaces](https://matklad.github.io/2021/08/22/large-rust-workspaces.html)): here a test fails on a crate in the wrong directory, so the tree is maintained by the gate, and it is the layer rule's only input.
- **`math` is a base crate.** Every layer takes it, it requires `common` and `blake3` alone, and the rule's own comment says it "holds no match's type". Refused: the network layer naming one crate of the sim's, an exemption by name. The wall-clock rule's `TICK_CRATES` gains `crates/base/math/`.
- **`io` means any IO of the OS, and a problem crate links none.** Refused: `io` for a socket alone, under which a crate that installs a panic hook is a "problem" and a signal library sits under the sim; a check by hand list. Source: rust-analyzer states it for every kind of IO, "never does any IO" ([architecture](https://rust-analyzer.github.io/book/contributing/architecture.html)); `quinn-proto` "contains no networking code and does not get any relevant timestamps from the operating system" ([quinn-proto](https://docs.rs/quinn-proto/latest/quinn_proto/)).
- **A sampler holds its process's counts through a port.** `host` and the session's top crate are glue, and glue requires no `io` crate, so the sampler holds `Box<dyn ProcessSource>`, as the session log holds `dyn RecordSink` and a package `dyn PackageSource`. It also makes the lost-counts path testable with exact values. Refused: an exception that lets glue require `process-vitals`, the first of its kind; the process half in `platform`, which would put instruments in the crate of the OS's differences. My own reasoning, on the workspace's ports.
- **The session's top crate is `campfire-session` in `crates/session/session`.** A group's top crate carries the group's name, as `sim/sim` and `capabilities/capabilities`. Refused: the name `net`, under which the graph reads as the network requiring the scripts; `session-net`, which keeps the family it is not of. "The stack's crates are `net-<name>`" loses its clause that `net` and the stack read as one family.
- **An IO is injected by the app that owns it.** Refused: a feature every app turns on, the design's own refusal one layer down ("which every app turns on, so the rule holds on its letter alone", `11-net-stack/layering.md`, The UDP protocol is a problem crate, and its socket an IO crate). Cargo unifies features ("Cargo will use the union of all features enabled on that dependency", so "features should be additive": [Cargo, Feature unification](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification)), so a feature that picks a plugin group's contents has an off-state no workspace build compiles. Source: `bevy_replicon` "doesn't provide any I/O, so you need to add a messaging backend" ([bevy_replicon](https://docs.rs/bevy_replicon/latest/bevy_replicon/)).
- **A pipe is not a network model.** The in-process link is `MemoryWires`, and the emulator decorates an IO and is a test crate. "One code path" is kept: the link is still the sealed packet session. Refused: the emulator at its perfect setting, which puts the model's state, lock and test API under two production crates. Source: smoltcp keeps the two apart the same way, `Loopback`, "A loopback device", and `FaultInjector<D: Device>`, "A fault injector device", a decorator over any device ([smoltcp `phy`](https://docs.rs/smoltcp/latest/smoltcp/phy/struct.FaultInjector.html)); lightyear ships its in-process IO as a crate beside its link conditioner ([lightyear workspace](https://raw.githubusercontent.com/cBournhonesque/lightyear/main/Cargo.toml)).
- **Replicon stays, behind one tree.** The pairing is the lineage's own (lightyear 0.31 "uses bevy_replicon to enable world replication features"), so it is kept, and every bridge and the scope budget get one home. Refused: vendoring it now, which removes the patch and the 32-scope ceiling at the price of owning its code; owning replication, a rewrite nothing found justifies.
- **A foreign type is not a crate's vocabulary.** `protocol::PublicKey` hides the curve's type (C-NEWTYPE-HIDE: "A newtype can be used to hide representation details while making precise promises to the client", [API Guidelines](https://rust-lang.github.io/api-guidelines/future-proofing.html)). Refused: four crates that follow a pre-1.0 library's version to name a key.
- **One caller of the OS's random bytes, in a proxy.** The ban is the workspace's own mechanism for "one source", and only a proxy's crate root may exempt one. Refused: `platform` as the home, which would put the OS's proxy under `protocol` and `net-core`, problem crates; one merged type, as `Entropy` is drawn through `&self` and its fixed byte is in every pinned key and signature of the tests; the convention as it is, which a third reader already broke.
- **Every exit wait has a bound, the join among them.** `Worker::join_within` is the one bounded join, in `threads`, as "When a proxy lacks what a caller needs, the proxy gains it". Refused: bounded by construction, each disk wait on the server's thread bounded and the join left bare, which a new unbounded step breaks in silence; a `Signal` of each holder's own. This applies "An exit waits two seconds for a disk" to the writers it missed; it is no new decision.
- **A consumer holds derived keys, not the root.** HKDF's `info` exists "to bind the derived key material to application- and context-specific information" ([RFC 5869 §3.2](https://www.rfc-editor.org/rfc/rfc5869)); the derivation and its labels are unchanged, so no pin moves.
- **A setup that owns a key is a function that takes it.** Bevy's `Plugin::build` takes `&self` ([bevy_app `Plugin`](https://docs.rs/bevy_app/latest/bevy_app/trait.Plugin.html)), so a plugin is for what can be read by reference. Refused: `Mutex<Option<Signer>>`, a lock that models a move.
- **A value is shared only where two threads must both see it.** The player's ask of a local match is the one shared part of the pace. `SyncCell` is Bevy's own wrapper for a `Send` value one system drains: it "allows making any type unconditionally `Sync` by only providing mutable access" ([bevy_platform `SyncCell`](https://docs.rs/bevy_platform/latest/bevy_platform/cell/struct.SyncCell.html)).
- **A checked value has private fields and no IO left to do** (C-STRUCT-PRIVATE: a public field "prevents the type from providing any validation or maintaining any invariants", [API Guidelines](https://rust-lang.github.io/api-guidelines/future-proofing.html)).
- **A capability writes another's state only downward, through the owner's operations.** The design's sentence is reworded to the rule the code holds: upward or sideways a capability asks through a contract of `units`; along a need or a use it calls the owner's methods on parts whose fields are private, and an invariant across two of an owner's parts has one keeper, the owner. Refused: the sentence as written, which would add a contract in `units` as a second route beside each downward write. My own reasoning.
- **A stale handle fails its call in every build.** The handle already carries the id that proves its row, as a generational index does. Refused: a debug-only check on a value untrusted code holds.

### Checked and kept

Each was weighed as a possible trick and stands.

- **The `internals` feature** and its two gates follow the owner's Rust rules. Two gates are worth a line: a gated trait method (batch 9), and the next entry.
- **The LAN check runs binaries built with every feature** (`.cargo/config.toml:36`), so with `internals` on: one unit set for the whole gate. It is sound while `internals` adds only checks and seams a test must ask for; the one behaviour it adds to a production fn, `finish_open` in `SimWorld::step`, is `P01-B2`'s to remove. Listed among the owner's decisions.
- **The sim's `StageClock`** reads the wall clock inside the sim, outside its state, by decision and behind the wall-clock rule.
- **`SimWorldBuilder`'s drop bomb,** `Entry`'s table of function pointers, `Unpredicted` by Bevy's default query filters, and `Restoring` as a marker resource bracketed around a restore.
- **`Capability` and `Job` as closed enums in base crates.** Each is a closed set and a sum type; "Every thread is a job of one list" refuses a name each crate declares.
- **Exact version pins, and the patched `bevy_replicon`:** about 35 lines, one consumer, already upstream and unreleased. Batch 10 adds the rule that names its end.
- **The stack's own secure transport.** Every piece read follows the RFC it cites, and the reason for leaving QUIC is real: QUIC datagrams give no fate for a payload. It is a standing cost, listed among the owner's decisions.
- **The 23-crate split of the stack.** Each crate holds a kind boundary or a seam two others need; prediction, interpolation and frame interpolation are never held apart by a dependant, and are kept for the compiler-checked boundary between them.
- **The top `capabilities` crate is one crate.** Each of its four clusters needs nearly every capability, so a split saves no dependant a rebuild.
- **`units/contracts`, 66 contract types in one home.** One home is one way; what enters is unwritten, and is listed among the owner's decisions.
- **`xtask` requiring four base crates,** `mcp` holding no engine, `lib` + `bin` packages for the verifier, the importer and the client, and `verifier → host` for two on-disk layouts.
- **`common` as shared plain values.** `threads` and `platform` each take one item of it; no split pays for itself.

### Decisions that are the owner's

Each is researched above or in its reader's notes; the pick is the first option.

| # | Decision | Options | Why it needs a call |
| --- | --- | --- | --- |
| 1 | The stack's own transport | **Keep**, and decide header protection before a third party implements the protocol (rustls already returns the key; `net-udp/src/rustls_seal.rs:16-19` drops it); or QUIC through `quinn-proto` | About 8,400 lines of security-relevant protocol code of the project's own, with no coverage-guided fuzzing; packet numbers and connection ids are readable on the wire. A fuzz target is a tool and a dependency, so it waits for a word. |
| 2 | Replicon | **Keep behind one tree**; vendor into `net-replication`; own replication | 27 of 32 filter scopes are used. More than five further filtered kinds would move the pick to vendoring. |
| 3 | The in-process link | **`MemoryWires`**; keep the emulator in production | It rewords three decisions (`08-sessions.md`, One in-process link; two of `11-net-stack/`). |
| 4 | The session crate's name | **`campfire-session`**; `campfire-session-net` | A rename across about 50 files of four crates. |
| 5 | `math` | **Move to `crates/base/`**; name `campfire-math` in the network layer's `takes` | A crate moves between groups. |
| 6 | IO by injection | **Inject**; keep the features, fix `testing.md:171`, and add a gate step that builds the two crates alone | It removes four features and one clause of "Every crate declares its kind". |
| 7 | The OS's random bytes | **A `random` proxy crate and a ban**; `relays` takes `Entropy` and the comment is fixed, with no ban | A new base crate. |
| 8 | `Reflect` on the stack's types | **Remove if no tool reads the type registry** (99 derives, two features, `bevy_reflect` in ten manifests); keep and name the reader | *Suspected*: no reader was found in the workspace; only the owner knows of one outside it. |
| 9 | `values` without `ecs` | **One gate step that checks `values`, `package-format`, `package-disk` and `client-files` with no feature**; make the ECS required and `values` glue; split the package vocabulary out | The step is the first command that takes `-p`, against the Checks' rule. |
| 10 | Cross-capability writes | **Reword the decision to the code's rule**; hold it as written, every write an event or a contract of `units` | The design and about twenty sites disagree; one of them changes. |
| 11 | `Navigation::load_map` | **A `built` declaration**; keep the named call and state the exception | One call today; the declaration costs one word in each of ten consumers. |
| 12 | A stalled disk at exit | **The bound wins, the journal is the record**; the published log wins, and the client shows it is still saving | The decision's text covers the first; the second needs an exception written into it. |
| 13 | The sampler's port | **`ProcessSource`**; let glue require `process-vitals` | A trait with one production implementor. |
| 14 | Admission to `units/contracts` | **Keep one home and write the rule of what enters**; move a contract to its provider where its two parties share an edge | Eleven of its contracts join crates that already have an edge. |
| 15 | The LAN check's build | **Keep `--all-features`**; build the checked binaries at default features | Today no check runs the binaries as they ship. |

## Part 2 — Plan

Each batch is one commit, leaves `cargo xtask gate` green, and names the decisions it rewords. A batch that changes the network crates, the server, the host or the client's start also runs `cargo xtask lan`.

### Batch 1 — The exit is bounded, and a server's thread is watched

After `P01-B1` and `P08-B1`, whose `ClosingWorker` and `ReportThread` it uses.

Files: `crates/base/threads/src/worker/`, `crates/network/net/src/local/{local_server,hosted_server}/mod.rs`, `crates/network/net/src/local/server_watch.rs` (new), `crates/network/net/src/sim_server/sim_server_world/mod.rs`, `crates/session/host/src/server/{checkpoints/mod.rs,checkpoint_thread.rs,report_thread.rs,session_dir/mod.rs}`, `crates/apps/client/src/{lib.rs,connection.rs}`, `docs/design/02-engine-core.md`.

- [ ] `threads/src/worker/mod.rs:16-100` — a holder can join only without a bound, or leave → `Worker::join_within(self, wait) -> JoinOutcome` and `Worker::watch() -> WorkerWatch`, the thread's wrapper raising the flag from a drop guard. Tests: a thread that ends is `Joined`; one blocked past `wait` is `Left`, and the call returns within `wait`; a panic passes on from `join_within`; `ended()` is false while it runs and true after a return and after a panic.
- [ ] `local_server/mod.rs:43-50,295-299`, `hosted_server/mod.rs:39-45,196-200` — `_worker` is never checked, and its drop joins the server's thread over durable writes with no bound → the field `worker`, `watch()`, `stop(self, wait) -> JoinOutcome`; `Drop` sets the flag and leaves the worker.
- [ ] `local/server_watch.rs` (new) — a server thread that ended is seen as a lost link after the idle timeout → `ServerWatch` and `ServerWatch::end_with_server`, added where a local or hosted link is built. Test: a server whose app returns on its second frame ends its client with an error in the frame after, not after the idle timeout.
- [ ] `apps/client/src/lib.rs:212-214`, `connection.rs` — `drop(connection)` → `Connection::stop(self, wait)` with the server's own bound; a `Left` outcome is logged and ends the process with an error code.
- [ ] `checkpoints/mod.rs:132-141`, `checkpoint_thread.rs:144-148` — `settle` waits for a snapshot with no bound → `CheckpointThread::wait(EXIT_WAIT) -> CheckpointWait`; on `Stalled` the worker is left, its checkpoint is not recorded, and its delta is logged lost. Test: a snapshot write that stalls returns `settle` within `EXIT_WAIT` with no record.
- [ ] `sim_server_world/mod.rs:155-161`, `session_dir/mod.rs:264-278` — the last log is published durably on the frame thread, with no bound → `ReportWork::Session`, awaited by `ReportThread::wait(EXIT_WAIT)`; `None` logs `SessionUnpublished` and exits with an error. Tests: the published file is byte-identical to today's; a publish that stalls ends `exit_due` within the bound, and the next start restores and publishes the session from its journal.
- [ ] `docs/design/02-engine-core.md`, An exit waits two seconds for a disk — it names the journal, the log streams and the receipts → also the last snapshot and the published log, and the bounded join of a local server.

### Batch 2 — A key has one owner

Files: `crates/network/net-udp/src/{server_identity.rs,udp_server/mod.rs}`, `crates/network/net/src/{udp_links.rs,local/local_server/opened_server.rs,sim_client/mod.rs}`, `crates/session/protocol/src/{signer.rs,entropy.rs,nsec/mod.rs}`, `crates/session/host/src/{client/session_signer.rs,key_file/mod.rs}`, `crates/apps/client/src/{lib.rs,shell/lobby_screen/mod.rs}`.

- [ ] `server_identity.rs:17-18,30-33,55-56`, `udp_server/mod.rs:41` — the identity keeps the root secret for the endpoint's life → `ServerIdentity { presented, reset }`, both keys derived in `raw_key(&ServerSecret)` and `certificate(&ServerSecret, chain)`. Test: the TLS key and the reset key equal today's for a fixed secret.
- [ ] `udp_links.rs:39-40` — builds a `ServerSecret` that lives on → a `Zeroizing` temporary that the derivation borrows.
- [ ] `opened_server.rs:50-52` — derives the TLS key a third time → reads it from the identity it built.
- [ ] `entropy.rs:31`, `nsec/mod.rs:37`, `signer.rs` — a public API returns a `Copy` `Keypair` → `Signer::generate(entropy)`, `Signer::from_nsec(bytes, entropy)`; `Entropy::keypair`, `decode_nsec` and `Signer::new` become `pub(crate)`. Callers: `apps/client/src/lib.rs:180,223`, `host/src/key_file/mod.rs:18,31`, the harness's fixed sessions.
- [ ] `host/src/client/session_signer.rs` (whole), `sim_client/mod.rs:70-76,129` — a `Mutex<Option<Signer>>` moves a key through a plugin's `&self` → `SimClientSetup::install(self, &mut App)`; the file is deleted. Callers: `apps/client/src/lib.rs:176-210`, the net harness, `test_app.rs`.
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

### Batch 5 — An IO is injected, and no feature picks it

After batch 4.

Files: `crates/network/net-stack/{Cargo.toml,src/layers/mod.rs}`, `crates/session/session/{Cargo.toml,src/local/hosted_server/mod.rs,src/session_lister/mod.rs}`, `crates/session/protocol/src/listing_writer.rs` (new), `crates/session/relays/`, `crates/apps/{client,server}/`, `docs/design/`.

- [ ] `net-stack/Cargo.toml:10-36`, `src/layers/mod.rs:10-46` — features `emulator` and `udp` choose what a public plugin group contains → no feature but `internals`; `PacketSessionLinkPlugin` always; `net-endpoint` and `net-packets` required; each `EndpointPlugin` added by the app that owns its IO.
- [ ] `session/Cargo.toml:10-16` — `udp` and `hosting`, on in every app → removed, with the optional `net-socket` and `relays` edges.
- [ ] `local/hosted_server/mod.rs:15,86,111` — binds the server's socket behind `hosting` → `HostedServerSetup<E: Bundle>`; the bind moves to `apps/client/src/connection.rs`, beside the client's own (`:263`).
- [ ] `session_lister/mod.rs:12,23,43-45` — names `RelayWriter` → `Box<dyn ListingWriter>`; the trait in `protocol`, its impl in `relays`; `apps/server` and the client's host job build the writer. Test: a lister over a writer that records what it is given signs at the first frame, at a change in a later second, and at the renewal, with exact timestamps.
- [ ] `docs/design/02-engine-core.md`, Every crate declares its kind — drop "or holds one only behind a feature an app turns on". `11-net-stack/testing.md:171` — the false sentence goes. `11-net-stack/api.md`, A feature exists only with a caller and a test: unchanged, and now true of the stack.

### Batch 6 — The in-process link is a pipe, and the emulator a test crate

After batch 5.

Files: `crates/network/net-packets/src/{memory_wires.rs,emulated_wires.rs,endpoint_setup.rs,endpoint_core/mod.rs,endpoint_pieces.rs}`, `crates/network/net-udp/src/{udp_client.rs,udp_server/mod.rs,udp_setup.rs}`, `crates/network/net-emulator/`, `crates/network/net-stepper/`, `crates/session/session/src/udp_links.rs`, `docs/design/`.

- [ ] `net-packets/src/memory_wires.rs` (new) — `MemoryWires::pair(capacity)`. Tests: what one end sends the other receives, in order; a full queue drops and counts; `wait` returns at a send, at its timeout and at a wake.
- [ ] `net-packets/src/emulated_wires.rs`, `endpoint_setup.rs:11`, `endpoint_core/mod.rs` (the conditioner) — the test model inside the production core → `EmulatedWires` and `Conditioned<Io>` in `net-emulator`, which requires `net-packets`; `net-packets` and `net-udp` drop `campfire-net-emulator`. Test: a conditioned IO delays and drops as today's conditioner does, for the same seed.
- [ ] `net-udp/src/udp_client.rs:36-40`, `udp_server/mod.rs:52-62`, `udp_setup.rs:13,33` — seeded test constructors and a field no app sets, in production → removed; callers use `endpoint(io, …, random)`.
- [ ] `session/src/udp_links.rs:65-83` — the emulator at its perfect setting, an admission "configured to admit everything", and seeds for a production link → `MemoryWires::pair`, `AdmissionSetup::unlimited()`, `Random::os()`.
- [ ] `net-packets/src/endpoint_pieces.rs:76-97` — `PlainEstablishment`, `plain_client`, `plain_server` are public and reached from tests alone → into `internals`.
- [ ] `net-emulator/Cargo.toml` — kind `problem` → `test`.
- [ ] `docs/design/08-sessions.md`, One in-process link; `11-net-stack/layering.md`, The emulated wires and `net-udp`'s emulated server and client are production; `11-net-stack/testing.md`, The emulated network is the in-process IO, in `net-emulator`.

### Batch 7 — Vocabulary at the level of its users

After batch 4. `P09-B4` moves `SettingsFile`, which cuts `client-files → protocol`.

Files: `crates/base/{common,random}/`, `crates/network/{net-core,net-port-map,net-udp,net-socket}/`, `crates/session/{protocol,relays,bots,runner,host}/`, `crates/apps/client/`, `crates/test/{harness,rules}/`, `clippy.toml`, `docs/design/02-engine-core.md`.

- [ ] `net-core/src/tls_key.rs` → `common/src/tls_key.rs`; `protocol/Cargo.toml` drops `campfire-net-core`.
- [ ] `net-core/src/random.rs` → `crates/base/random` (kind `proxy`); `clippy.toml` bans `getrandom`'s functions; `rules`' proxy list and `NO_SIM_DEPENDENCY` gain it; `net-port-map` drops `campfire-net-core`. `random.rs:3-5` — the comment becomes true.
- [ ] `protocol/src/entropy.rs:16` — a second caller of `getrandom` → `Random::os().fill`.
- [ ] `relays/src/relay_reader.rs:137`, `web_socket/mod.rs:133,440` — three bare reads of the OS → an `Entropy` each reader is given; `relays` drops `getrandom`. Callers: the lister's writer, the client's lobby, `lan-check`. Test: a fixed entropy gives the exact nonce, mask and first retry wait.
- [ ] `protocol/src/public_key.rs` (new) — `protocol`'s public signatures name `XOnlyPublicKey` → `PublicKey`; `runner`, `host`, `client` and `harness` drop `secp256k1` (`runner/src/session_rules/mod.rs:13`, `host/src/client/server_pin.rs:4`, `host/src/events/listening.rs:6`, `client/src/command_line/mod.rs:14`, `client/src/shell/lobby_listings/mod.rs:3`). Test: hex and serde bytes equal `XOnlyPublicKey`'s for a fixed key.
- [ ] `bots/src/thinking_bot/mod.rs:8` — requires `package` for `ModeBot` → `ThinkingBot::new` takes its four values; `host`'s `ServerBots` builds it; `bots/Cargo.toml` drops `campfire-package`.
- [ ] `runner/src/arena.rs`, `runner/Cargo.toml:12,37-53` — a fixture behind six optional dependencies → `runner/tests/arena/mod.rs`, the six as dev-dependencies. *Suspected* that it reads only public items; if not, it goes to `crates/test/harness`.
- [ ] `docs/design/02-engine-core.md`, One source of OS random bytes — the source is `random`, which `Entropy` and the stack both read.

### Batch 8 — One owner for the pace, the console's lines, a package's reader and checked terms

Replaces the first item of `P10-B3`; its clock items stand.

Files: `crates/session/host/src/{pace/,console/}`, `crates/session/session/src/{sim_server/,local_pace/}`, `crates/session/package/src/{package.rs,mode_packages/}`, `crates/session/runner/src/session_rules/mod.rs`, `crates/apps/client/src/`.

- [ ] `host/src/pace/mod.rs:14-67` — one `Arc` of three atomics for three jobs, and two enums of one set → `PaceAsk`, `LocalPace`; `PaceSpeed` goes for `console::GameSpeed`.
- [ ] `session/src/sim_server/server_app_setup.rs:111-118,174-178`, `server_load.rs:16`, `server_pace/mod.rs:27,35`, `local_pace/mod.rs:20,31`, `pending_replay.rs:22`, `host/src/console/match_console/mod.rs:37,85`, `apps/client/src/{connection.rs:46,164,client_module/mod.rs:183,196,local_keys.rs:21,26}` — each holds a clone → `ServerPace` holds `sustained_hz`; the others take `Res<LocalPace>`. Tests: a dedicated server's world holds no `LocalPace`; a pause set by the client's keys stops both worlds' virtual time in the same frame; the server's rate follows its load with the exact window math of today.
- [ ] `host/src/console/console_stdio.rs:32,70,144-149` — a `Mutex` its one system locks → `SyncCell<Receiver<Vec<u8>>>` through `ResMut`.
- [ ] `package/src/package.rs:18-25`, `mode_packages/mod.rs:32-48,190-210`, `mode_read.rs:32,119` — public fields and a live reader inside loaded content → private fields with accessors; the reader on `ModeRead`. Callers: the client's asset source, the importer's check of what it wrote.
- [ ] `runner/src/session_rules/mod.rs:36-41,51-55` — checked values anyone can build → private fields; the session crate's `lobby/mod.rs:228` takes `into_parts`.

### Batch 9 — The capabilities' promises, held by types

`P07-B1` gives production the one keeper of its places; this batch adds what it leaves.

Files: `crates/capabilities/core/{declarations,script,actions,names}/`, `crates/capabilities/{capabilities,navigation,combat,production,progression,airfields}/`, `crates/test/rules/`, `docs/design/`.

- [ ] `declarations/src/book.rs` — `resource_scope` hands `Mut<Book>` → `BookWorld::with_book`; the four sites call it (`combat/src/damage_pass.rs:407`, `production/src/trains.rs:276`, `production/src/construction/mod.rs:78`, `progression/src/progression_effect.rs:291`). A `rules` test refuses `Mut<'_, …Book>` outside `declarations`, with a sample that fails it.
- [ ] `capabilities/src/release/mod.rs:279-281,592` — the build names one capability's step → `Declarations::built`; `Navigation::declare` declares `load_map`; the `Installer` gathers; `ignored!` gains the word. Test: a release with no navigation runs no step, and the declaration audit names `built`.
- [ ] `script/src/scripts/view/unit.rs:58-70` — a stale row is caught in a debug build alone → `Err(ApiError::Stale)` in every build. Test: a handle whose row another unit took fails its call with `Stale`, and reads nothing.
- [ ] `script/src/scripts/view/view_column.rs:22`, `declarations/src/declarations.rs:109`, the ten columns (`actions/src/actions_column.rs:75-88` first) — a column fetches its book at its first batch and compares pointers after → `ViewColumn::new(&World)`, built by the `Installer` once its module's books are in. *Suspected* that no production path replaces a book after the build: the one found is the `internals`' `BookLoad::load_into`, which then runs before the column is built.
- [ ] `production/src/made_at.rs:19-22` — public fields on half of a pairing → private, with `producer()` and `place()`.
- [ ] `names/src/kind_names.rs:27-28,77-80` — a gated trait method, which can move → an extension trait in the file's `internals` mod.
- [ ] `rules` — a system's `Local` is scratch by convention → a test that each `Local<T>` names a type of an allow-list of scratch kinds (`QueryState`, `SystemState`, the scratch buffers by name), with a sample that fails it.
- [ ] `docs/design/02-engine-core.md`, Contracts through `units` — reword to the downward rule, and state what enters `units/contracts`.

### Batch 10 — Replicon behind one tree, the stack's clock, the patch's end

Files: `crates/network/{net-replication,net-messages,net-interpolation,net-prediction,net-packets,net-port-map,net-endpoint}/`, `crates/session/session/src/sim_server/data_filter/`, `crates/base/threads/src/job.rs`, `crates/test/rules/`.

- [ ] `net-replication/src/{client_bridge_plugin,server_bridge_plugin,confirmed_tick_map}/` and the scope constants — nine bridges in five crates → `net-replication/src/replicon/`, with `SCOPES_LEFT`.
- [ ] `session/src/sim_server/data_filter/mod.rs:15-18,376-380` — the session imports `bevy_replicon` and asserts the scope budget itself → `AppFilterExt::filter_component` and `SessionScope`; `session/Cargo.toml` drops `bevy_replicon`. A `rules` test lists the crates that may import it.
- [ ] `net-packets/src/shared_core.rs:23`, `endpoint_runtime/mod.rs:115,165` — the OS's time read beside the clock the core is given → behind `HoldTiming`, which records nothing on a driven clock. `net-port-map/src/turn_wait.rs:94,99,108` → `map_io`'s clock. `P10-B3` holds `server_load.rs:50`.
- [ ] `rules` — the patch's end is a comment (`Cargo.toml:263-267`) → a test that `[patch]` holds only the entries a list names, each with the release that ends it.
- [ ] `threads/src/job.rs` — a local or hosted match runs two threads named `net-endpoint` → `Job::ServerEndpoint` and `Job::ClientEndpoint`, chosen by the endpoint's side.

### Batch 11 — Every feature's off-state is built, or the feature goes

After the owner's word on decisions 8 and 9.

Files: `checks/xtask/src/lanes/mod.rs`, `crates/network/{net-core,net-payload}/Cargo.toml` and the manifests that name `bevy_reflect`, `docs/design/02-engine-core.md`.

- [ ] `checks/xtask/src/lanes/mod.rs:18,29` — `values` without `ecs` is compiled by no command → one step of the gate that checks `campfire-values`, `campfire-package-format`, `campfire-package-disk` and `campfire-client-files` together with no feature.
- [ ] `net-core/Cargo.toml:11,22`, `net-payload/Cargo.toml:12,18`, 99 derives — `Reflect` with no reader → removed, with `bevy_reflect` from ten manifests. *Suspected*: only if no tool reads the registry.
- [ ] `docs/design/02-engine-core.md`, Every crate declares its kind — a problem crate's optional dependency may be glue, and its off-state is the build its kind describes.

### Batch 12 — Documents follow the code

Documents alone; ends with `cargo rules`.

- [ ] `docs/design/02-engine-core.md:115`, A plain type's state impls sit beside it — "`units`' `SimComponent` and `Replication`" → `sim`'s `SimComponent` and `states`' `Replication`.
- [ ] `docs/design/02-engine-core.md:118`, The senders' `Order` lives at the top — "`Order` and its `Action`" → `Order { units, directive }` and `Directive`.
- [ ] `docs/design/02-engine-core.md:249`, A hook skips a restore's rules — "a hook that asserts a rule of the state" → a hook that asserts or derives: two of the three hooks that read `Restoring` derive state (`navigation/src/fliers.rs:121`, `stats/src/level.rs:62`).
- [ ] `docs/design/02-engine-core.md:124`, The core's crates in order — "four layers" → one layer of the rule, ordered by Cargo, as every pair of its crates is joined by a path.
- [ ] `docs/design/02-engine-core.md`, The session host is a crate apart from its glue to the stack — "names no network item" → no link, channel or plugin of the stack: `host` names `NetTick` and `Instant` of `net-core` in `MatchClock` and the sampler.
- [ ] `docs/design/02-engine-core.md:343-561` — about 220 decisions of the client sit in the engine core's document → a document of the client's own.
