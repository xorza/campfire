# Review: the engine, with one plan

Scope: every crate of `source/crates`, the checks of `source/checks`, the packages of `source/packages` and the
workspace's manifests and CI: the 24 networking crates with `test/net-harness`, about 92,000 lines, and the 60
other crates, about 262,000 production lines, 371,000 with their tests. No code was changed. Paths are relative to
`source/crates/` unless they begin with `source/` or `docs/`; a dependency's file is named from
`$CARGO_HOME/registry/src/<index>/`.

How to read the marks. **Bug, verified**: the trigger and the wrong result were traced and the lines re-read for
this document. **Bug**: traced by the review, the lines not re-read. **(suspected)**: the defect was read, its
trigger or its effect was not established; the item's first step is the test that shows it. Costs marked
"estimated" are computed from the code, not measured; no bench was run. A source marked *unverified* was not
opened.

The tests ran once: 2,856 pass, 965 of them networking's. Twenty-seven run past the 1 s bound: eighteen of
`net-harness` (2.35 s the slowest, 48.9 s the binary), eight of `test/harness` and one of the verifier; the slowest
is the 3v3's scripted match at 22.4 s, and the suite took 26.0 s of its 30 s. The plan holds all of them.

The document is long because its scope is: the proposal draws each area's target apart, lower layers first, and
the plan orders every batch of every area in one list.

# Part 1: Proposal

## Root causes

**R1. A value from outside reaches an index, an `expect` or unchecked arithmetic.** The release profile sets
`overflow-checks = true` and `panic = "abort"`, so each is an abort of the process that read the value. A package's
data: an airfield's approach share checked against the world's bound and then multiplied, a streak of more than 256
stages, a track whose points pass `u32`, an `enter` payload whose rooms pass `u64`, a door whose times are all 0, a
bounty share with no upper bound. A snapshot: a rider's room summed inside the restore check itself, a rider's fire
point, a unit's `MadeAt` place, a projectile's launch, a player's tracks, each indexed or `expect`ed later by code
the check does not mirror. The wire and the session's files: a log carry one short of `u64::MAX`, a seed chain's
length past its constructor's bound, a server's `SessionTimes` and `ChainHead`, an input window multiplied from
offered terms. An install's files: an animation's frame count, a packed map's stated size, an armor set counted
twice. A tool's request: a count of ticks added unchecked. The cause is one: the check of a value and the code that
trusts it are written apart, by hand, and nothing ties them. Removed by: checked types that are the one way in,
made where the bytes enter (`Stages`, `FrameCount`, `InputSeq`, `SegmentCount`, `SessionTimes`, `ForcedStep`,
`AirfieldSpec`, the tracks' running totals), a restore check that tests the fact its reader `expect`s, and a wider
contract where one exists (`HeldPlaces::release` of a place it lacks frees nothing). Canonical form: parse at the
boundary into a type that cannot hold the bad value, as std's `NonZero` and the project's own `Tick`, whose
`Deserialize` refuses past its limit.

**R2. A contract is held by a `debug_assert!`, a comment, a public field or a careful caller.** About twenty-five
"not negative" preconditions on the public surface of `math` and `geometry` check in debug builds alone and give a
quietly wrong answer in release; `Rng::below(0)` panics in one build and returns 0 in the other; `Meter::add` can
leave `current` past `max`; `ScriptLimits`' rule that a budget holds a whole call is checked only when it is
deserialized, and eleven literals skip it; `SecretFile` promises a zeroed buffer and writes through one that is
not; `LogFile` promises that the logging thread never waits for the disk, and waits with no bound; the view
reader's release path is one no test runs, because a debug-only second read repairs its state. Removed by: the
type (`Distance` in `math`, `NonZeroU64` bounds, a checked `ScriptLimits::new`), an `assert!` in every build where
the value is the sim's own, and tests that run the path a release build runs. Source: the project's rule that
debug and release differ only in checks of internal contracts, and that a misused public API fails alike in every
build.

In networking, a bound or a rule lives in a comment, a `debug_assert!` or a careful caller, not in a type. The receive
budget is charged by four scattered callers, one of which charges nothing, so a peer holds 19 MB on a 1 MiB budget; a
packet is refused after its prefix was applied; the send budget counts no entry; a frame's 64-packet window binds the
receiver and not the sender; setups are public fields that spin a thread or panic frames later; `Rollback` is a public
tuple struct that can shift the timeline forward; `MatchClock` is deserialized unchecked and aborts the client;
Replicon's 32 scopes are spent to the last with no count anywhere; `VarInt`, `NetTick` and `LinkModel` check in debug
builds or not at all. Removed by: a `Charge` only the budget makes and a packet admitted whole; checked constructors
that are the one way in (`PacketSessionSetup::new`, `SyncSetup::new`, `Rollback::within`, `MatchClock::new`, `VarInt:
TryFrom<u64>`, `Probability`); a handled end for each bound; a test of the built server for the scope count. Canonical
form: the project's Direction, "What can be forgotten is a type or a trait method with no default"; quinn's
`VarInt::from_u64(x) -> Result<Self, VarIntBoundsExceeded>`.

**R3. A closed set is carried as a string, an id, a flag or loose options, and recovered by lookups.** A queue
entry is a bare `ActionId` whose kind is "which of two books answers", and the script column that assumed the
first book panics; a behavior module's class is recognized by eight string parsers in precedence order, which is
how four AI classes lost their flag; W3D blend codes are raw `u8` with two meanings for one number;
`ActionProgress` holds its aim as four options whose rules live in a 110-line restore check; `Weapon` has nine
options, `ProjectileData` three flags beside the enum that already models them, `ImportedType` a kind tag with
twenty optional fields; a track's holder is `level: bool` beside an enum, with an error variant for the fourth
combination; the client's job is positionals, a flag and a subcommand held together by two `expect`s. Removed by:
`QueuedSpec`, `ModuleClass`, the shader enums, `Aiming`, `WeaponDelivery`, `FlightData` and a four-case
`FlightState`, `TrackHolder`, `AttackMove` as an enum, `LookScenes` with `NodeAt`, the client's subcommands. Source:
the project's rule "No data in strings" and "A name is resolved once"; the reference game resolves a model's bones
to indices once a state.

In networking, a lifecycle is held as flags, options and parallel maps, where it is one sum type. A server link's seat
is seven components and two table entries; the server's phase a Bevy state and fourteen optional resources; a
handshake's keys, token and timer options beside its phase enum; the rollback check ten fields across three resources;
an endpoint's peer three fields that must agree, its routing mode stated three times; the stepper's server an
`App::new()` and `Entity::PLACEHOLDER`; a PCP mapping's nonce a field of a value a failed renewal drops. Each admits
states no code means, and each transition must know the whole set: that is how a client that disconnects while linking
ends connected, how a refused link keeps `Offered`, how a renewal loses its nonce. Removed by: `Seat`,
`ServerSession`, `ServerPhase` / `ClientPhase` with their data, `RollbackCheck`, `Carry`, `Routes`, `ServerSlot`,
`Mapper`, `LocallyPredicted`, `RuleWork`, `Current`. Canonical form: the project's own `JoinState.step` on the client,
one enum whose variants own their data and whose transitions replace it; rustls's handshake, one state type a step
(`rustls-0.23.48/src/server/hs.rs`).

**R4. One rule has several routes.** A rule hangs on one of the paths that need it: a queue's refund on the
cancel and not on a death or a change of owner, a building's spawns on its death and not on its sale, a reset's
mark on one of three callers of the function that gives an order, a cooldown's cut on the unit's slot and not on
the player's, a cast button's target on the keys and not on the panel. Two routes give one result and drift: a hold
joins an instance by a full application in one pass and by its own operation in another, two functions add a
modifier and differ on a disabled carrier, supply is summed by three counters, a shot is detected twice with
different rules for a replayed tick, the importer reports its losses through seven shapes merged by twelve
hand-written calls, `CI` is read two ways. Removed by: one function that owns the effect (`GivenOrder::announce`,
`Cooldowns`, `Modifiers::join`, `Production::leave` behind a `LeaveCallbacks` contract of `units`, `LossLog`,
`NameBook`, `Takes`), and one source read by the others (`PlayerSupply`, `FireSeen`).

In networking, siblings were written one at a time, and the copies parted. The client and the server each check a
finished handshake, and only the server checks the cipher suite; each drives its side of a link's lifecycle, and only
the server lets the frame's packets leave before it unlinks; the test stack is declared a second time by seven
fixtures, one of which lacks a plugin production adds; the door exists three times, a match's begin three times, the
endpoint's frame steps twice, the rule registries' mechanics twice and a third time in prediction; some queries over
replicated entities allow `Disabled` and others forget; `add_filter` repeats observers Replicon has since grown.
Removed by: one `secure_establishment::seal`, `HandshakeTransport`, `ConnectionPlugin`, `Layer` as a flat list,
`Admission` and `Places`, `Host` with `frame_start` / `frame_end`, `RuleInstalls` and its four pieces,
`AnyReplicated`, `ToSenders` as Replicon's own filter. Canonical form: "the batch is the base operation and one item
its special case"; Bevy's `Plugins` for tuples (`bevy_app-0.20.1/src/plugin.rs:126-175`); Replicon's
`VisibilityFilter` (`bevy_replicon-0.45.11/src/server/visibility.rs:112-237`).

**R5. Work is done each frame, tick or call that belongs to a change, a load, or once.** The client re-finds the
nodes of every kept model by name at each state change, poses a clip that stands still, copies and uploads effect
meshes four times for each step they take, scans every particle slot for each particle past the cap, and keeps a
second copy of every texture in RAM. The sim re-takes, sorts and diffs every static body for each one placed, so a
match's start is quadratic; each script call reads every player's points and perks; a package test reads a
162-file tree from disk for each of about 440 cases; a directory package lists its root three times. Removed by:
names resolved once into `LookScenes`, a clip's `ClipRun` state, rank lists in `ParticleRun`, `Spawner::spawn_all`
over a `SpawnBatch`, `BodyIndex` as a diff over geometry's `BodyGrid`, one listing an open, a tree read once a
test. Worst case a frame or a tick is the measure throughout, not the average.

**R6. A loop, a queue, a buffer or a wait has no bound.** The minimap's outline and the ground's ray walk a cell at a
time to a point that can lie 10¹¹ cells off the map; a line test against static bodies counts as one unit of route
work whatever it visits; `Reveals` has no most while a script adds one a call, and `RecentAttackers` forgets by death,
never by age; a decoded log costs four bytes for each empty tick's one; the console's reader and the MCP server's
pipes have no bound, and a read error is taken for the output's end, after which every call waits; the LAN check's
verifier runs with no deadline. Removed by: a clip to the grid's box before a walk and an asserted step bound,
`RouteBudget` that every spender holds, a most on each list with a handled refusal, `LogRoom`, a game owned by one
task behind a bounded channel, `ProcessGroup` as the one way a check starts a process.

**R7. Shared ownership where one owner exists.** `StateValue`, serialized and replicated, holds `Arc<str>` and
`Arc<[T]>`, which, with networking's `SessionOffer`, is why serde's `rc` feature is on in 44 manifests; a call counter
travels through three layers of `Rc`, `RefCell` and `Cell` and is swapped in after construction; `ModePackages` is
built half, with a `OnceLock` and an empty list the load check then reads; books that nothing clones are `Arc`s, some
compared by pointer to mean "same load"; a model's node names are per-state lists shared by `Arc` and compared by
pointer to mean "same scene", which is why every state change takes the slow path; `GridSearch`'s order is a global
behind a `prepare()` a caller can forget; a game of the MCP server sits behind five locks on a one-thread runtime.
Removed by: owned payloads with a `clone_from` that reuses the buffer, `CallMeter`, construction in order
(`ModeParts`), plain books, `SceneId`, an owned `SearchOrder`, one task a game. Every shared case of the current code
has its verdict in the ownership tables.

In networking, what a call or a thread needs from outside is stored in the shared object and set late; one truth has
several writers. The endpoint core holds a clock eight call sites set; the host's wake is a `OnceLock` filled on the
line before its reader starts; `DatagramIo` is `&self` for a value one thread drives, so the socket holds three
mutexes and two threads' sends wait on one; the port mapper threads a stop flag through eleven signatures; a message
crosses three queues, one of them a type's own; the sim tick has three sources, `Time<Virtual>`'s speed and
`max_delta` two writers each, the protocol check two records, the fragment size a cache beside its source. Removed by:
every `EndpointCore` entry takes `now`; the pass owns its IO and `run` its wake; `Turn`; one send route; `MatchClock`
the one source of the sim tick, `frame_most` of the frame's bound, `Transport.check` of the gate. Canonical form:
quinn-proto, whose `Endpoint::handle(&mut self, now: Instant, ..)` holds no clock; quinn-udp, whose `recv` takes its
caller's buffers.

**R8. A rule the documents state that no test holds, and tests that cannot see the defect.** The lockfile check of
CI is defeated by the alias that runs it; the error-report rule sees only a binding named `error`; the manifest
model drops target and build dependencies unread; nothing runs the citation rule for a change to documents alone;
the protocol specification contradicts itself on an early input and omits layouts the code fixes; lists said to be
"in the script's order" follow a hash map whose hasher differs by build; the fixture import's bytes are pinned
only by a check that needs the install; the airfields' refusals, the `ActionProgress` machine, the effects'
systems and the triggers of most bugs above have no test. Removed by: the rules reading syntax, not text
(`DeclaredTrait`, `ErrorBindings`, `TargetDependencies`), a `lock` step inside the gate, a pinned fingerprint, the
specification brought to the code, and each bug's test in the batch that ends it.

In networking, tests drive pieces one at a time under kind conditions, so the composite and the adverse case run
nowhere. Recovery is acknowledged a packet a call; every full-stack test samples and heartbeats each frame, ten times
production's pace; the swarm's workload cannot fragment, predict, drift or deliver after the heal, its seeds overlap,
and a seed that panics is reported without its seed; the rollback decision is tested through a live client and server
the tests then neutralize, while the timeline switch, all schedule wiring, never runs in a schedule; three rollback
tests write their expected state by hand first; a mutation test pins two counts a seed produced. Meanwhile 61
whole-match tests pay a process, a package load and hundreds of ticks each. Removed by: pure decisions tested as
tables (`RollbackCheck::decide`, `NewReno::on_acked`), one stepper test for each wiring, `SyncPace::Production` in the
full stack, `Seed::split`, a swarm workload that reaches what the layers promise. Canonical form: testing.md's own
"Invariants, not traces" and "A test lives in the lowest crate whose stack has every layer it uses".

**R9. Files with several responsibilities, flat lists of a hundred modules, cycles through a crate root.**
`session_log/mod.rs` is 1,513 lines with six jobs, `model_writer.rs` 1,173, `view/mod.rs` a 777-line root its own
children import; `units` is 101 flat modules and `production` 77; nine modules of `production` name the root's unit
type. Removed last, by moves alone, after the batches that edit the files.

In networking, a file holds five to seven responsibilities, or one concept is spread over twelve files.
`network/net/src/sim_client/mod.rs` (998 lines), `network/net/src/sim_server/mod.rs` (593),
`network/net-prediction/src/rollback_plugin/mod.rs` (848), `network/net-channels/src/channels/mod.rs` (932 lines, 20
fields); against one delayed interpolation rule in twelve files with its building outside its type. Removed by: the
module layout below, one major type a file with its satellites.

**R10. Recovery, time sync and the port mapper were taken from their sources a call at a time, without the event the
source works on or the conditions this project adds.** `NewReno::on_acked` decides "window-limited" from the bytes in
flight as they fall inside one ACK, which quinn keeps as a fact of the last send (RFC 9002 §7.8 names the condition,
not when it is read); one RTT and one window serve a session whatever its path; the remote timeline is lightyear's
EMA, which has no pause to expose that it never steps; the interpolation objective has no latency term; a PCP renewal
ignores the nonce and the epoch the RFC builds on. The tests drive each piece the same way, one packet or one sample a
call. Removed by: `NewReno::set_app_limited` and `PathState`; an estimate that steps past a threshold and gives its
consumers the present and the newest data apart; `PortMapper.nonce` and `Mapping.epoch`. Canonical form: RFC 9002 §7
and Appendix B.5, RFC 9000 §9.4, RFC 5905 §11.2.3 (step or slew), RFC 6887 §11.3 and §14.1.3.

**R11. Generality came with the ported code, with nothing behind it here.** `Timeline<T>`, `TimelineSetup`,
`NetworkTimeline`, `TimelineSync` have no generic consumer; five `Arc<dyn Any>` have one holder each; `Transport`,
`NetTick` and the timelines reach their fields through `Deref`; `dyn EntityCheck` has one implementation;
`EventSender` exists beside `MessageSender`; serde's `rc` is on in 44 manifests for two types that should not have
needed it. Removed by: concrete structs that own a `SyncController`; `Box`; private fields and named methods; the
feature removed. Canonical form: Rust API Guidelines, C-DEREF (only smart pointers implement `Deref`).

## Target

### Data structures

Every type the target adds or changes, by area, lower layers first. A type not listed is kept as it is.

#### The deterministic core and the test harness

##### Distance (R2 R4)
`sim/math/src/distance.rs`
```rust
/// A length in meters, from 0.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct Distance(Num);

/// Its `Display` is "a distance is a number from 0", the text a data file's error shows today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a distance is a number from 0")]
pub struct NegativeDistance;

impl Distance {
    pub const ZERO: Self;
    /// `None` for a negative `meters`.
    pub const fn new(meters: Num) -> Option<Self>;
    pub const fn get(self) -> Num;
}
impl TryFrom<Num> for Distance { type Error = NegativeDistance; }   // calls `new`; what serde reads through
impl From<Distance> for Num {}
// sim/geometry/src/radius/mod.rs
impl From<Radius> for Distance {}
// capabilities/core/script/src/scripts/distance_arg.rs, replaces `ScriptRadius`
impl ScriptArg for Distance {
    type Raw = Num;
    type Int = i64;
    const NUMBER: bool = true;
    const TYPE: &'static str = "Num";
}
```
The one type of a length that must not be negative, checked where its number enters: a data field by serde, a script
argument by `ScriptArg::take`, a computed number by `new`. Invariant `0 ≤ meters`: the field is private and `new` is the
only way in; `TryFrom` and serde call it. Its bytes are a `Num`'s, as today. `campfire_values` re-exports nothing.

##### Lengths of geometry (R2)
`sim/geometry/src/{metric/mod.rs, placed/mod.rs, volume/mod.rs, body_box/mod.rs, shape.rs, cell_levels/mod.rs}`
```rust
impl Metric {
    pub fn order(self, from: Placed, range: Distance, to: Placed) -> Ordering;
    pub fn reaches(self, from: Placed, range: Distance, to: Placed) -> bool;
}
impl Placed   { pub fn comes_closer(self, from: Vec3, to: Vec3, reach: Distance) -> bool; }
impl Volume   { pub fn new(base: Placed, height: Distance) -> Self;
                pub fn reaches(&self, point: Vec3, reach: Distance) -> bool; }
impl BodyBox  { pub fn grown(&self, by: Distance) -> Option<Self>; }
impl Shape    { pub fn grown(self, by: Distance) -> Option<Self>; }
impl CellLevels { pub const fn level(self, reach: Num) -> u8; }   // no loop; a reach below 0 is level 0
```
A range, reach, height or growth from data or a script arrives checked, so the `debug_assert!`s of these functions are
deleted. `CellLevels::level` keeps `Num`: for a reach at or below 0 the least level is 0, a true answer, and its result
is `ceil(log2(ceil(2·reach / base)))`, at most 43 as `base ≥ 2²¹` and `reach < 2⁶³`, inside `CellKey`'s 6 bits.

##### Draws with a bound (R1 R2)
`sim/math/src/rng/mod.rs`, `sim/math/src/rng/split_mix64.rs`
```rust
impl Rng {
    pub fn below(&mut self, bound: NonZeroU64) -> u64;
    pub fn pick(&mut self, len: NonZeroUsize) -> usize;
    // `chance_ratio` is deleted
}
impl SplitMix64 { pub fn below(&mut self, bound: NonZeroU64) -> u64; }
```
A draw below a bound cannot be asked for a bound of 0, in any build. A literal bound is a named
`const N: NonZeroU64 = NonZeroU64::new(n).unwrap()`, evaluated by the compiler; a computed bound decides its zero case
where it is computed.

##### Approach::point_order (R8)
`sim/geometry/src/approach.rs`
```rust
impl Approach {
    /// How a point's square distance orders against `reach`, exactly: `Less` when `square < reach²`,
    /// `Equal` when they are equal. `reach` is at most 2⁶³, so its square fits.
    const fn point_order(square: u128, reach: u128) -> Ordering;
}
```
The order of a path's end against a reach, by squares, with no root. `Stretch::Between` keeps its rounded measure.

##### GridOrder and SearchOrder (R7 R5)
`sim/geometry/src/grid_order.rs`, `capabilities/navigation/src/search_order.rs`
```rust
/// The steps of every grid search within `GridSearch::MAX_STEPS`, by square distance, then by angle.
#[derive(Debug)]
pub struct GridOrder(Box<[[i16; 2]]>);
impl GridOrder {
    pub fn new() -> Self;                                   // the sort the global made on first use
    pub(crate) fn steps(&self) -> &[[i16; 2]];
}
impl GridSearch {
    pub fn nearest(self, order: &GridOrder, passes: impl FnMut(Vec3) -> bool) -> Option<Vec3>;
    // `prepare` and `static ORDER` are deleted
}
// capabilities/navigation
#[derive(Resource, Debug)]
pub struct SearchOrder(GridOrder);
impl SearchOrder { pub fn new() -> Self; pub const fn get(&self) -> &GridOrder; }
```
`GridOrder` is the table a search reads; a search cannot run without one, so no tick builds it. `SearchOrder` is its
owner in a match's world, declared by navigation's module and made as the world is built.

##### Polygon side (R4)
`sim/geometry/src/polygon/mod.rs`
```rust
enum Side { Inside, Edge, Outside }
impl Polygon {
    fn side(&self, at: Flat) -> Side;                       // one pass over the edges
    pub(crate) fn holds(&self, at: Flat) -> bool;           // side != Outside
    pub fn holds_inside(&self, at: [Num; 2]) -> bool;       // side == Inside
}
```

##### State hash by holders (R5)
`sim/sim/src/state_registry/mod.rs`
```rust
/// A type with fewer holders than the entities divided by this gathers them from their archetypes and sorts
/// them by id; any other walks the entity index. The value is the crossover the bench
/// `integration/state_hash/3v3_wave` measures, named beside it.
const SPARSE_DIVISOR: usize;
struct Entry { encode: fn(&World, &mut Vec<(StableId, Entity)>, &mut dyn Sink), /* the other fields unchanged */ }
```
Both routes write the same bytes, in id order, so no hash, snapshot or golden moves. The scratch is one `Vec` of
`combine` and of `snapshot`, reserved once for the index's length.

##### Test support (R2 R8)
`sim/math/src/cases.rs` behind `#[cfg(test)]`, `test/harness/src/golden/mod.rs`, `test/measure/src/run_cost.rs`
```rust
pub(crate) fn config() -> ProptestConfig;   // cases: 10_000, rng_seed: RngSeed::Fixed(SEED), failure_persistence: None
pub struct Golden;                          // was pub(crate), with `new`, `record(&mut self, &Match, StateHash)`
                                            // and `compare`
impl RunCost { pub fn of(steps: NonZeroU64, step: impl FnMut() -> Duration) -> Self; }
```

##### Unchanged types the graphs name
`StateRegistry`, `StateCopy`, `StateDelta`, `EntityIndex`, `StableId`, `SimRng`, `SimTick`, `MatchRate`, `DueIndex<P>`,
`Radius`, `GridSearch`, `GridReach`, `FixedSession`, `FixedMatch`, `ScriptedMode<P>`, `MatchRecord`, `ReplayRecord`,
`CopyCheck`, `HashTrail`, `ArchetypeWatch`, `CountingAllocator`, `Tick`, `Ticks`.

#### Files, packages and the base crates

##### ModeBase, ModeParts, ModePackages, ModeRead (R7 R2 R4)
`session/package/src/mode_packages/mode_base.rs`, `mode_parts.rs` (new), `mod.rs`, `mode_read.rs`, `load_check.rs`
```rust
pub(crate) struct ModeBase {
    // mode, manifest, api, list, bots, data, content, dependencies, scripts, uses, overrides: unchanged
    list_packages: Vec<PackageIndex>,                      // one per entry of `list`, in its order
    bot_packages: BTreeMap<DeclaredName, PackageIndex>,    // one per bot of `bots`
}
impl ModeBase {
    pub(crate) fn read(files: PackageFiles, manifest: ModeManifest,
        dependencies: Vec<(PackageName, PackageFiles)>) -> Result<Self, LoadError>;
    pub(crate) fn mode(&self) -> PackageView<'_>;
    pub(crate) fn packages(&self) -> impl Iterator<Item = PackageView<'_>>;
    pub(crate) fn listed_in(&self, package: PackageIndex) -> impl Iterator<Item = &PackagePath>;
    pub(crate) fn book_packages(&self) -> Vec<SourcePackage<'_>>;
    fn holder(dependencies: &[Dependent], source: &ScriptSource) -> Result<PackageIndex, LoadProblem>;
    fn script_id(&self, holder: PackageIndex, path: &PackagePath) -> ScriptId;
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModeParts<'a> {
    pub base: &'a ModeBase,
    pub map: &'a MapData,
    pub heights: Option<&'a HeightGrid>,
}
impl<'a> ModeParts<'a> {
    pub(crate) fn book_input(self, rate: MatchRate, engine_tags: &'a [EngineTag]) -> BookInput<'a>;
}
impl LoadCheck<'_> {
    pub(crate) fn run(parts: ModeParts<'_>) -> Result<Books, LoadError>;
}
pub struct ModePackages {
    pub(crate) base: Arc<ModeBase>,
    list_ids: Vec<ScriptId>,
    bot_scripts: BTreeMap<DeclaredName, ScriptId>,
    load_books: Arc<Books>,
    map_name: MapName,
    pub(crate) map: MapData,
    pub(crate) heights: Option<HeightGrid>,
}
impl ModePackages {
    pub(crate) fn on_map(base: Arc<ModeBase>, map: Option<&MapName>) -> Result<Self, LoadError>;
    fn parts(&self) -> ModeParts<'_>;
}
pub struct ModeRead { base: Arc<ModeBase> }   // `at`, `found`, `on`: signatures unchanged
```
A mode is made from its parts in the order they depend on each other. `ModeBase::read` resolves each list script's
and each bot's package once, by `holder`, which is the check that gives `LoadProblem::ScriptPackage` today
(`mode_base.rs:110-122`) and now keeps what it found. `ModeParts::book_input` is the one builder of a `BookInput`: the
load's check and `ModePackages::books` both call it, so `mode_scripts` holds one entry per entry of `list` for both.
`ModePackages` has no state that is not final: `on_map` reads the map, runs `LoadCheck::run(parts)`, takes each
`ScriptId` by `script_id`, and only then builds the struct; `OnceLock` and the empty placeholders go.
`ListedScript`, `ModePackages::find_script` and `PackageView::holds` are deleted. `ModeRead::at` and `found` build
the base at once and keep neither the files nor the dependencies' files.

##### PackageReader, PackageFiles, PackageSource, PackageFinder (R7 R5 R2)
`session/package-format/src/package_reader.rs`, `package_files.rs`, `package_source.rs`, `package_finder.rs`,
`package_place.rs`; `session/package/src/package.rs`
```rust
#[derive(Debug)]                                  // no Clone
pub struct PackageReader {
    index: Arc<FileIndex>,                        // shared with PackageStore's StoredPackage
    source: Box<dyn PackageSource>,
    elsewhere: BTreeMap<PackagePath, PackagePath>,
}
impl PackageReader {
    pub(crate) fn open(index: Arc<FileIndex>, source: Box<dyn PackageSource>) -> Result<Self, ContentError>;
}
#[derive(Debug)]                                  // no Clone
pub struct PackageFiles { files: BTreeMap<PackagePath, Vec<u8>>, reader: PackageReader }
impl PackageFiles {
    pub fn read(source: Box<dyn PackageSource>) -> Result<Self, ContentError>;
    pub fn read_indexed(source: Box<dyn PackageSource>, index: Arc<FileIndex>) -> Result<Self, ContentError>;
    pub fn into_reader(self) -> PackageReader;
}
pub trait PackageSource: fmt::Debug + Send + Sync {
    fn read_index(&self) -> Result<Vec<u8>, ContentError>;       // one bounded read, lists nothing
    fn holds(&self, paths: &mut dyn Iterator<Item = &PackagePath>) -> Result<Vec<bool>, ContentError>;
    fn read(&self, path: &PackagePath, size: u64) -> Result<Vec<u8>, ContentError>;
}
pub trait PackageFinder {
    fn find(&self, fingerprint: PackageFingerprint) -> Result<Option<PackageFiles>, ContentError>;
}
pub struct Package { pub files: Arc<PackageReader>, /* its other fields unchanged */ }
```
`PackageReader::open` asks `holds` once, for `package.index` and then each path of the index, so one `Listings` serves
the exact-name check of the index and of every row, and each directory is listed once an open. It asserts, in every
build, that the answer has one entry a path. `Package` is the one holder of a reader; the client's asset source shares
that one `Arc`.

##### StreamWriter, StreamSender (R6 R7 R4)
`base/store/src/stream_writer/mod.rs`, `stream_sender.rs`
```rust
pub struct StreamWriter { shared: Arc<StreamShared>, _worker: Worker }
struct StreamShared { state: WorkerLock<StreamState>, filled: Condvar, written: Condvar, bound: usize }
struct StreamState {
    bytes: Vec<u8>, lost: u64, writing: bool,
    failure: Option<StreamError>, closing: bool, stopped: bool,
}
impl StreamWriter {
    pub fn create(name: impl Into<ThreadName>, path: &Path, bound: usize,
        lost: Box<dyn Fn(u64) + Send>) -> Result<Self, PathError<io::Error>>;
    // sender, take_failure, close: unchanged
}
impl StreamSender {
    pub fn put(&self, bytes: &[u8]);               // never waits
    pub fn drain(&self, bound: Duration) -> bool;  // whether all that was put is written
}
```
`put` appends while `bytes.len() < bound`, else adds one to `lost`; no caller waits, so `emptied` goes. The worker
takes `bytes` and `lost` together, writes, clears `writing`, wakes `written`, and then, with no lock held, calls `lost`
with a count above zero. `put` takes bytes and no closure, so no foreign code runs under the lock, which `drain` in a
panic hook relies on.

##### AppendShared, AppendState, Worker (R7 R6 R8)
`base/store/src/append_writer/mod.rs`, `base/threads/src/worker/mod.rs`
```rust
struct AppendShared {
    state: WorkerLock<AppendState>, wake: Condvar, settled: Condvar,
    durable: AtomicU64,                            // read each frame by the watch, without the lock
    bounds: AppendBounds,
}
struct AppendState {
    pending: Pending, failure: Option<AppendError>,
    slow: Option<SlowSync>, running: Option<Instant>,
}
impl AppendShared {
    fn check_hung(&self, now: Instant);
    fn note_sync(&self, took: Duration);
}
pub struct AppendWriter { shared: Arc<AppendShared>, worker: Worker }
impl Worker {
    /// Lets the thread go without a join: its holder gave up on what it waits for.
    pub fn leave(&mut self);
}
```
One lock holds everything the worker and its holder both write, so no order of locks exists to keep.
`threads::Failure` is deleted. `check_hung` takes the time, and `AppendWatch::take_failure` passes `Instant::now()`.
`AppendWriter`'s drop calls `worker.leave()` when `state.pending.stopped` and `state.running.is_some()`: a stopped
writer keeps no record, so nothing reads the result of the write its worker is still in.

##### LogTap, PanicLog, Panicked, LinesLost (R4 R8)
`base/logging/src/log_tap/mod.rs`, `panic_log.rs` (new), `logging.rs`, `log_file.rs`
```rust
impl LogTap {
    /// Sets the taker, then calls `tracing::callsite::rebuild_interest_cache()`.
    pub fn start(&self, take: impl Fn(&LogRecord) + Send + Sync + 'static);
}
pub struct Panicked { pub message: String, pub at: String, pub thread: String }   // impl LogEvent, level error
pub struct LinesLost { pub lines: u64 }                                           // impl LogEvent, level warn
pub(crate) struct PanicLog;
impl PanicLog {
    pub(crate) const DRAIN: Duration = Duration::from_secs(2);
    /// Chains a hook before the one std holds: the event, the file's drain, then the hook before.
    pub(crate) fn install(file: Option<StreamSender>);
}
impl Logging {
    fn subscriber(filters: &LogFilters, file: Option<LogLines>, tap: &LogTap) -> impl Subscriber + Send + Sync;
}
struct LogFilters { terminal: Vec<Directive>, file: Vec<Directive> }   // each variable read and parsed once
```
`Logging::start` builds its layers by `subscriber`, which its test builds too. The two events are declared as the
events of `base/log` are. The panic hook is process state std forces to be global; `install` says so where it stands.

##### DurableFile (R2 R4)
`base/store/src/durable_file/mod.rs`
```rust
impl DurableFile {
    fn create_temporary<'a>(path: &'a Path, suffix: &str) -> Result<(File, Temporary<'a>), DurableError>;
    fn write_beside<'a>(path: &'a Path, suffix: &str, bytes: &[u8]) -> Result<Temporary<'a>, DurableError>;
    fn fill_beside<'a>(path: &'a Path, suffix: &str,
        fill: &mut dyn FnMut(&mut dyn Write) -> io::Result<()>) -> Result<Temporary<'a>, DurableError>;
    fn name(temporary: Temporary<'_>, path: &Path) -> Result<(), DurableError>;
}
```
`write_beside` is `file.write_all(bytes)` then `sync_all`, with no buffer, so a secret passes through no heap but its
caller's `Zeroizing` one; `fill_beside` keeps `BufWriter` for `write_with` alone. `name` is the one rename, the one
`named = true` and the one `sync_dir`.

##### Secret (R2)
`base/common/src/secret.rs`
```rust
impl<const N: usize> subtle::ConstantTimeEq for Secret<N> { fn ct_eq(&self, other: &Self) -> subtle::Choice; }
impl<const N: usize> PartialEq for Secret<N> { /* self.ct_eq(other).into() */ }
```

##### Checked ways in (R2 R4)
`session/client-files/src/client_units/mod.rs`, `effects_file/mod.rs`, `texture_levels.rs`;
`base/codec/src/toml_table/mod.rs`; `base/log/src/log_line/mod.rs`, `log_record/mod.rs`
```rust
pub struct ClientUnitsFields { pub units: _, pub conditions: _, pub objects: _, pub actions: _ }   // the four maps
impl ClientUnits { pub fn new(fields: ClientUnitsFields) -> Result<Self, ClientUnitsError>; }
#[derive(Debug, Deserialize)] #[serde(deny_unknown_fields)]
pub struct EffectsFields { /* step, cap, wrecks, treads, tracks, systems, sounds, lists: public, typed as the
    private `Fields` of today's `Deserialize` (effects_file/mod.rs:190-206) */ }
impl EffectsFile { pub fn new(fields: EffectsFields) -> Result<Self, EffectsFileError>; }
impl TextureLevels { pub fn of_ktx2(bytes: &[u8], levels: NonZeroU32) -> Result<Self, TextureLevelsError>; }
impl TomlTable { pub fn take<T: DeserializeOwned>(&mut self, key: &str) -> Result<Option<T>, TomlError>; }
impl LogLine { pub fn read<E: LogEvent>(&self) -> Result<Option<E>, JsonError>; }
impl LogRecord { pub fn read<E: LogEvent>(&self) -> Result<Option<E>, LogFieldsError>; }
```
Each file type has one `new`, which checks its parts together, as `TerrainFile::new(TerrainFileFields)` already does;
`with_actions`, `set_wrecks`, `set_treads` and `add_sounds` are deleted, and the error types keep their names. The
map types of `ClientUnitsFields` are those of today's `new` and `with_actions`.

##### Native, NoFollow, UserOnly (R9 R5)
`base/platform/src/unix.rs`, `linux.rs` (new), `macos.rs` (new), `windows.rs`, `shared_port/mod.rs`
```rust
// linux.rs and macos.rs: each `impl Native { const DEBUG_BUILD_VARS; fn debug_moves(name, built, out) -> Vec<SplitMove>; }`
impl Native { pub(crate) fn open_no_follow(path: &Path) -> io::Result<NoFollowOpen>; }
pub enum NoFollowOpen { File(File, Metadata), Link, NotFile }
impl SharedPort { pub fn bind(address: SocketAddrV4) -> io::Result<UdpSocket>; }
struct UserOnlyDescriptors { object: Owned<HLOCAL>, container: Owned<HLOCAL> }   // windows.rs, one `OnceLock` static
```
`NoFollowOpen` is the whole answer of a no-follow open, so `InputFile::open` holds no kind check of its own: Unix
opens with `O_NOFOLLOW | O_NONBLOCK` and reads the handle's metadata, two calls; Windows keeps its check of the name
before the open, which it needs for a directory and a pipe.

#### The script host and the declarations

##### `StateValue` (R7, R5)
`capabilities/core/script/src/scripts/state_value.rs`
```rust
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StateValue {
    Int(i64), Num(Num), Bool(bool), Text(String), Unit(Option<StableId>), UnitList(Vec<StableId>), Vec(Vec3),
    IntList(Vec<i64>), NumList(Vec<Num>), BoolList(Vec<bool>), TextList(Vec<String>), Member(u8),
}
impl Clone for StateValue {
    fn clone(&self) -> Self;
    fn clone_from(&mut self, source: &Self);
}
impl StateValue {
    pub fn from_value(kind: StateType, value: &ScriptValue) -> Checked<Self>;
    pub fn of_kind(kind: StateType, value: &ScriptValue) -> Option<Self>;
    pub const fn kind(&self) -> StateType;
    pub fn to_value(&self, view: &View) -> ScriptValue;
}
// capabilities/core/script/src/scripts/script_value/mod.rs, added
impl ScriptValue { pub(super) const fn as_engine(&self) -> &Dynamic; }
// capabilities/core/units/src/units_column.rs, changed: the value by reference
impl UnitsColumn { pub(crate) fn write(view: &View, row: usize, field: StateField, value: &StateValue); }
```
The one stored form of a declared field: plain and owned, so a serialized, hashed or replicated copy is the value
itself. Its serialized form is the one it has today: a `String` writes as `Arc<str>` does and a `Vec<T>` as `Arc<[T]>`.
`clone_from` copies a text or a list of the same variant into the buffer `self` holds and assigns a fresh clone for any
other pair; `clone` matches every variant, so a new variant fails to compile until it has its arm. `of_kind` reads the
script's value through the engine's by-reference readers and copies nothing but the bytes it keeps. Invariant: a held
value's `kind()` is its field's type, which `UnitState::set` and the schemas already assert.

##### `StateDecl`, `DeclFields`, `StateDeclError` (R7, R4)
`capabilities/core/script/src/scripts/state_decl/mod.rs`
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DeclFields", into = "DeclFields")]
pub struct StateDecl { kind: StateType, initial: StateValue, members: Box<[Box<str>]> }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StateDeclError {
    #[error("an enum with no `values`")] EnumWithoutValues,
    #[error("`values` of the type {0:?}")] ValuesOfType(StateType),
    #[error("a default not of the type {0:?}, or members none or given twice")] DefaultOrMembers(StateType),
}
impl TryFrom<DeclFields> for StateDecl { type Error = StateDeclError; }
impl From<StateDecl> for DeclFields {}
impl StateDecl {
    pub fn new(kind: StateType, default: Option<StateDefault>) -> Option<Self>;
    pub fn enumeration(members: Vec<String>, default: Option<StateDefault>) -> Option<Self>;
    pub fn take(&self, value: &ScriptValue) -> Checked<StateValue>;
    pub fn read(&self, value: &StateValue, view: &View) -> ScriptValue;
    pub fn member(&self, at: u8) -> &str;
}
```
A declared field: its type, its first value and an enum's members. `DeclFields` keeps its keys and attributes; it is the
only shape serde reads, and `TryFrom` is the only way from it to a declaration, so a default not of its type cannot be
read. The error texts are today's, which `capabilities/core/script/src/scripts/state_decl/tests.rs:139,141` and
`test/test-packages/tests/mode_package/script.rs:192` pin. `StateDecl::of`, `StateDecl::fields` and both hand-written
impls go.

##### `StateFieldDecl` (R4)
`capabilities/core/script/src/scripts/state_decl/state_field_decl.rs`
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FieldDeclFields", into = "FieldDeclFields")]
pub struct StateFieldDecl { pub decl: StateDecl, pub audience: Audience }

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldDeclFields { /* the four keys and attributes of today's `Fields` */ }
impl TryFrom<FieldDeclFields> for StateFieldDecl { type Error = StateDeclError; }
impl From<StateFieldDecl> for FieldDeclFields {}
```
A field as a section declares it. `TryFrom` builds its `DeclFields` and converts that, so the declaration's check runs
once, in `StateDecl`'s conversion.

##### `CallMeter` (R7)
`capabilities/core/script/src/script_host/call_meter.rs`
```rust
#[derive(Debug, Clone, Default)]
pub(crate) struct CallMeter(Rc<MeterCells>);
#[derive(Debug, Default)]
struct MeterCells { allowed: Cell<u64>, counted: Cell<u64>, charged: Cell<u64> }
impl CallMeter {
    pub(crate) fn start(&self, allowed: u64);
    pub(crate) fn count(&self, operations: u64);
    pub(crate) fn charge(&self, steps: u64);
    pub(crate) fn spent(&self) -> u64;
    pub(crate) fn allowed(&self) -> u64;
}
```
The running call's count: what its budget has left, Rhai's operations as the progress callback last saw them, and the
steps its native lists add. `start` sets `allowed` and zeroes the other two; `charge` and `spent` saturate. It replaces
`CallProgress`, `CallCharge` and the `RefCell<CallCharge>` slot. One `Rc` has three holders: the host, the engine's
progress callback and the view.

##### `ScriptHost`, `Ctx`, `View` (R7, R6)
`capabilities/core/script/src/script_host/mod.rs`, `capabilities/core/script/src/scripts/ctx.rs`,
`capabilities/core/script/src/scripts/view/mod.rs`
```rust
pub struct ScriptHost {
    engine: Engine, scripts: Vec<AST>, per_call: u64, meter: CallMeter,
    properties: PropertyForwards, printed: Rc<RefCell<ScriptPrints>>, scope: Scope<'static>,
}
impl ScriptHost {
    pub fn new(per_call: NonZeroU64) -> Self;
    pub(crate) fn metered(per_call: NonZeroU64, meter: CallMeter) -> Self;
}
impl Ctx {
    pub fn new(view: View) -> Self;
    pub fn host(&self, per_call: NonZeroU64) -> ScriptHost;
}
struct ViewFields {
    // tick_rate, names, names_at, rows, targets, filters, read, sight, visibility: unchanged
    meter: CallMeter,
    members: RefCell<BTreeMap<Box<str>, ScriptText>>,
}
impl View {
    pub fn new(rate: MatchRate, visibility: Visibility, read: fn(&mut World)) -> Self;
    pub(crate) fn meter(&self) -> &CallMeter;
    pub(crate) fn member_text(&self, member: &str) -> ScriptText;
}
```
`metered` is the one constructor; `new` only calls it with a meter of its own, for a host no view serves: the load's
parser, the API's binding, a test. `Ctx::host` builds the match's host on its view's meter and tags it, so a host tagged
with a ctx and counting on another meter cannot be built; `Ctx::tag`, `ScriptHost::share_charge` and `View::charge` go.
`members` holds one script text for each distinct member text a script read; its bound is the count of members the
match's schemas declare, at most 256 an enum.

##### `ScriptLimits`, `ScriptLimitsData`, `LimitsError` (R2, R4)
`capabilities/core/script/src/scripts/script_limits.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptLimitsData { pub per_call: NonZeroU64, pub player: u64, pub think: u64, pub mode: u64 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ScriptLimitsData", into = "ScriptLimitsData")]
pub struct ScriptLimits(ScriptLimitsData);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LimitsError { #[error("a script budget holds less than a whole call")] BudgetUnderCall }
impl ScriptLimits {
    pub const fn new(data: ScriptLimitsData) -> Result<Self, LimitsError>;
    pub const fn per_call(self) -> NonZeroU64;
    pub const fn player(self) -> u64;
    pub const fn think(self) -> u64;
    pub const fn mode(self) -> u64;
}
impl TryFrom<ScriptLimitsData> for ScriptLimits { type Error = LimitsError; }
impl From<ScriptLimits> for ScriptLimitsData {}
```
The limits a manifest sets, each budget holding a whole call. `new` is the only way in, so the invariant holds for a
literal as for a manifest; `TryFrom` only calls it, for serde. `ROOMY` is a `const` built by a `match` on `new`, which
fails the build if its numbers break the rule. The manifest's keys and its error text do not change.

##### `FunctionScopes`, `FunctionScope` (R8, R4)
`capabilities/core/script/src/scripts/script_facts/function_scopes.rs`
```rust
#[derive(Debug, Default)]
pub(super) struct FunctionScope {
    /// The body's start and end; none for the statements outside every function.
    span: Option<(Position, Position)>,
    pub(super) params: Vec<(String, GivenNames)>,
    pub(super) shadowed: BTreeSet<String>,
}
#[derive(Debug)]
pub(super) struct FunctionScopes {
    /// The statements outside functions first, then each function by where its body starts.
    scopes: Vec<FunctionScope>,
}
impl FunctionScopes {
    pub(super) fn of(ast: &AST, api: &ScriptApi) -> Self;
    pub(super) fn count(&self) -> usize;
    pub(super) fn place(&self, path: &[ASTNode<'_>]) -> usize;
    pub(super) fn at(&self, place: usize) -> &FunctionScope;
    pub(super) fn at_mut(&mut self, place: usize) -> &mut FunctionScope;
}
// capabilities/core/script/src/scripts/script_facts/mod.rs
impl ScriptFacts {
    pub fn read(host: &ScriptHost, source: &str, api: &ScriptApi) -> Result<Self, CompileError>;
    fn of(ast: &AST, api: &ScriptApi) -> Self;
    fn append(&mut self, part: Self);
}
```
A script's scopes in source order, and the place of a statement among them. `place` gives the innermost body that holds
the position of the path's first statement: the last scope, in the order of their starts, whose span holds it, where a
span with no end holds its start alone, as Rhai gives the body of an expression closure; 0 when none holds it. Bodies
nest or are apart, so the last one that holds a position is the innermost. `of` sorts the functions by
`body.start_position()`, so no result depends on the order Rhai's function table iterates in. `append` destructures
`part` whole, so a new list of the facts fails to compile until it is appended; `ctx_misuse` keeps the first.

##### `MemberDecl` (R4)
`capabilities/core/script/src/scripts/member_decl.rs`
```rust
pub struct MemberDecl {
    // holder, name, kind, roles, capability, planned_in, forms, description, applies, since, own_script: unchanged
    pub args: ArgKinds,
}
impl MemberDecl { pub const fn with_args(self, args: ArgKinds) -> Self; }
```
`ArgKinds` is the one home of what a form's arguments name and take; the fields `names` and `enums` and the method
`args()` go.

#### Units, players and visibility

##### ViewReader (R2, R5, R8)
`capabilities/core/units/src/view_reader.rs`
```rust
#[derive(Resource, Debug, Default)]
pub struct ViewReader {
    core: Option<CoreSource>,              // unchanged: `Cache::installed` takes `&World`
    sources: Vec<Box<dyn FillRow>>,
    /// The components whose removal is observed, rising, each once.
    observed: Vec<ComponentId>,
    /// The rows the view held as the running read began; empty between reads.
    before: Vec<UnitRow>,
    removed: Vec<StableId>,
    touched: Vec<Touched>,
    marks: RowMarks,
    reads: SourceReads,
    refill: bool,
}
/// Which rows a read fills: those whose parts changed, or every one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fill { Changed, Every }

impl ViewReader {                          // `read` and `add_source` keep their signatures
    fn read_rows(&mut self, world: &mut World, rows: &mut ViewRows, fill: Fill);
    fn begin_read(&mut self, world: &World, rows: &mut ViewRows, fill: Fill) -> Fill;
    /// `held` is the rows the view holds now, which a read of every row visits too.
    fn touch(&mut self, world: &World, held: &[UnitRow], fill: Fill);
    fn observe_removals(&mut self, world: &mut World, components: &[(TypeId, &'static str)]);
}
impl CoreSource {
    fn new(world: &mut World) -> Self;                 // queries only, no observer
    fn components() -> Vec<(TypeId, &'static str)>;    // `StableId`, `UnitEntity`, then `CoreReads`
}
#[cfg(feature = "internals")]
impl ViewReader {
    /// Reads as `read` does in a build of no debug assertions: no check read.
    pub fn read_plain(world: &mut World);
    /// The units recorded as gone or stripped of a part since the last read.
    pub fn pending_removals(world: &World) -> Vec<StableId>;
}
```
Reads the units into the script view's rows. Invariants: `touch` takes the stale rows from its `held` parameter, so
no field says which read's rows it holds; `before` is empty outside `read_into`, which clears it last in every
build; `observed` is searched before an observer is spawned, so a component has one; `part_removed`, `disabled` and
`enabled` push an id only when it differs from the last pushed.

##### SpawnAt (R2, R4)
`capabilities/core/units/src/spawn_at.rs` (holds what `capabilities/core/units/src/unit_core.rs` held; `UnitCore`
goes)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnAt {
    pub id: StableId,
    pub unit_type: UnitType,
    pub side: Allegiance,                  // campfire_values::Allegiance, unchanged
    pub position: Vec3,
    pub angle: Num,
    pub variation: Option<Variation>,
}
impl SpawnAt {
    /// Every unit's one spawn, a delivery's among them, in one move between archetypes.
    pub fn spawn<K: EntityKind, B: Bundle<Effect: NoBundleEffect>>(self, world: &mut World, kind: K, parts: B)
        -> Entity;
}
// capabilities/core/units/src/tag_book/mod.rs
impl TagBook {
    /// Whether a unit of `unit_type` is an avatar: its type's own tags hold `avatar`.
    pub fn is_avatar(&self, unit_type: UnitType) -> bool;
}
```
What a unit spawns as. Invariant: an owner plays for its team, held by
`assert!(world.resource::<MatchNames>().has_allegiance(self.side))` at the head of `spawn`, in every build, on the
one path every spawn takes. The avatar rule is `is_avatar` alone: `spawn` and the `TagBook::give_tags` hook call it.

##### Variations (R2, R8)
`capabilities/core/units/src/variations.rs`, `capabilities/core/units/src/body_shape.rs`,
`capabilities/core/units/src/error.rs`
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variations { bodies: Box<[BodyForm]>, bound: BodyForm }
impl Variations {
    /// `VariationCount` for none or more than 256, `VariationLayers` for layers apart,
    /// `VariationBound` when no body a unit takes holds them all.
    pub fn new(bodies: impl IntoIterator<Item = BodyForm>) -> Result<Self, UnitTypeError>;
    /// The least body that holds every variation, at one position and one angle.
    pub const fn bound(&self) -> BodyForm;
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError>;
}                                          // `get`, `len`, `is_empty`, `iter` unchanged
impl BodyShape {
    /// The least shape that holds both: of two circles the wider; else a box of the greater width and
    /// the greater depth, a circle counted as a square of its diameter; the taller height. `None` past
    /// what `BodyBox` takes.
    pub(crate) fn covering(self, other: Self) -> Option<Self>;
}
pub enum UnitTypeError { /* … */ VariationBound }
```
A type's bodies and the one body that bounds them. Invariant: every variation fits `bound` at any angle, held by
`new`, the only constructor (`FromIterator` and `From<[BodyForm; N]>` go, as the input has a contract beyond its
items); `bound` is a fold of `covering` over the bodies, kept as a field.

##### Meter, PoolCost, PlayerResources (R2)
`capabilities/core/units/src/meter.rs`, `capabilities/core/units/src/pool_cost.rs`,
`capabilities/core/players/src/player_resources.rs`
```rust
impl Meter {
    /// Adds `amount`, of either sign, within 0 and the maximum.
    pub fn add(&mut self, amount: Num);
    /// Takes `amount`, of either sign, within 0 and the maximum; what it took, negative for a gain.
    pub fn take(&mut self, amount: Num) -> Num;
    pub fn set_max(&mut self, max: Num);                                        // assert!(max > 0)
}
impl PoolCost { pub fn new(amounts: impl IntoIterator<Item = (PoolId, Num)>) -> Self; }   // assert! each
impl PlayerResources {
    pub fn pay(&mut self, costs: &[ResourceAmount]);                            // assert!(affords)
    pub fn gain(&mut self, resource: ResourceId, gain: i64);                    // assert!(gain >= 0)
}
```
`0 <= current <= max` holds for every input of `add` and `take`, by a clamp at both ends. The other four have no
right answer for a breach, so they assert in every build.

##### TickCommand, PlayerUnits (R2, R5)
`capabilities/core/players/src/tick_commands.rs`, `capabilities/core/units/src/player_units.rs`
```rust
#[derive(Debug, Clone, Copy)]
pub struct TickCommand<'a, A> {
    pub player_slot: PlayerSlot,
    pub number: u32,
    pub directive: A,
    pub(crate) units: &'a [StableId],      // rising; read through `OrderedUnits` alone
}
#[derive(SystemParam)]
pub struct PlayerUnits<'w, 's> {
    index: Res<'w, EntityIndex>,
    avatars: Query<'w, 's, AvatarData, AvatarFilter>,
    living: Query<'w, 's, LivingData, LivingFilter>,
}
impl PlayerUnits<'_, '_> {                 // `avatar`, `typed`, `owned` unchanged
    /// Each living unit of `ids`, rising, that `player_slot` owns, each once, rising: one lookup an id.
    pub fn listed(&self, player_slot: PlayerSlot, ids: &[StableId], out: &mut Vec<StableId>);
}
```

##### MoveStep, TurnStep, AccelStep (R4)
`capabilities/core/units/src/move_step.rs`, `capabilities/core/units/src/turn_step.rs`,
`capabilities/core/units/src/accel_step.rs`, `capabilities/core/units/src/error.rs`
```rust
/// Meters walked in one tick: a length, so it holds `campfire_math::Distance`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MoveStep(Distance);
impl MoveStep {
    pub const fn new(step: Num) -> Option<Self>;       // `Distance::new`
    pub const fn get(self) -> Num;
}

/// Degrees a tick; `AccelStep`, meters a tick gained each tick, has the same form.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct TurnStep(Num);
impl TurnStep {
    pub const fn new(step: Num) -> Option<Self>;       // `None` for a negative step
    pub const fn get(self) -> Num;
}
impl TryFrom<Num> for TurnStep { type Error = NegativeStep; }   // `new`, else the error
impl From<TurnStep> for Num {}                                  // `get`

/// A step below 0, which a snapshot may hold and a decode refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a step is a number from 0")]
pub struct NegativeStep;
```
Each stays its own component with its own `SimComponent::check` and `Replication`. `MoveStep`'s rule "from 0" and
its decode are `Distance`'s. `TurnStep` and `AccelStep` are not lengths in meters, so each keeps its own checked
number, in the form `Distance` has: `new` is the one check, and serde reads through it. No hand-written
`Deserialize` stays. A snapshot's bytes do not change, as each writes as its number.

##### UnitTypes, UnitTypeBook (R2)
`capabilities/core/units/src/unit_types.rs`, `capabilities/core/units/src/unit_type_book.rs`
```rust
#[cfg(feature = "internals")]
impl UnitTypes {
    pub fn load(&mut self, scope: TypeScope, origin: TypeOrigin, data: &UnitTypeCore) -> Result<UnitType, TypesError>;
}
impl UnitTypeBook { pub fn types(&self) -> &Names<UnitType>; }
```
`build` is the one production way to add a type; the mutator that copies the shared table exists only where tests do.

#### Actions and value types

##### Cooldowns, SlotCommit, SlotSelect, Cut (R4, R2)
`capabilities/core/actions/src/cooldowns.rs`
```rust
/// The one writer of a unit's cooldowns, and of its player's for an action its player keeps.
#[derive(Debug)]
pub struct Cooldowns<'a> {
    times: &'a mut SlotTimes,
    /// The cooldowns of the unit's player; none for a unit of no player, or a match that keeps none.
    player: Option<&'a mut PlayerCooldowns>,
}

impl<'a> Cooldowns<'a> {
    pub const fn of(times: &'a mut SlotTimes, player: Option<&'a mut PlayerCooldowns>) -> Self;
    /// Runs `change` on the cooldowns of the unit of `entity` and of its owner's player entity, with the
    /// unit's slots, as an effect or an exclusive system changes them; none for a unit without slots.
    pub fn with<R>(
        world: &mut World,
        entity: Entity,
        change: impl FnOnce(&ActionSlots, Cooldowns<'_>) -> R,
    ) -> Option<R>;
    /// The commit step: the cooldown, a charge, the toggle turned on.
    pub fn commit(&mut self, commit: SlotCommit);
    /// Puts `slot` on cooldown until `ready_at`, and `kept` on the player's.
    pub fn cool_down(&mut self, slot: u8, kept: Option<ActionId>, ready_at: Tick);
    /// Cuts each slot `select` picks and the time to its next charge, and once for each picked action
    /// that `book` says its player keeps, the player's time of it.
    pub fn cut(&mut self, slots: &ActionSlots, book: &ActionBook, select: SlotSelect, cut: Cut, now: Tick);
}

pub struct SlotCommit { pub slot: u8, pub now: Tick, pub ready_at: Tick, pub charges: Option<ChargeRule>,
                        pub toggle: Option<Tick>, pub player: Option<ActionId> }   // moved, unchanged
pub enum SlotSelect { Action(ActionId), Kind(SlotKind) }                           // moved, unchanged
pub enum Cut { By(Ticks), Share(Num) }                                             // moved
impl Cut { pub(crate) fn of(self, at: Tick, now: Tick) -> Tick; }

// capabilities/core/actions/src/player_cooldowns.rs
impl PlayerCooldowns { pub(crate) fn cut(&mut self, action: ActionId, cut: Cut, now: Tick); }
// capabilities/core/actions/src/cooldown_holder.rs
impl CooldownHolder { pub const fn kept(self, action: ActionId) -> Option<ActionId>; }
// action_slots/slot_times.rs: `commit`, `cut`, `cool_down` go
impl SlotTimes { pub(crate) fn slot_mut(&mut self, slot: u8) -> &mut SlotTime; /* paired_mut: pub(crate) */ }
```
Every write of a ready tick goes through `Cooldowns`, which holds both holders: no caller chooses whether the player's
time follows. `PlayerCooldowns::cut` of an action with no entry does nothing, as it is ready.

##### Aiming, AimedAt, PreAttack, ActionProgress (R2, R3)
`capabilities/core/actions/src/action_slots/action_progress/aiming.rs`,
`capabilities/core/actions/src/action_slots/action_progress/pre_attack.rs`,
`capabilities/core/actions/src/action_slots/action_progress/mod.rs`
```rust
/// The unit a unit's attacks aim at, and what is chosen and prepared against it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Aiming {
    at: AimedAt,
    weapon: Option<u8>,
    pre_attack: Option<PreAttack>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum AimedAt { Attack(AttackTarget), Turret(StableId) }
impl Aiming {
    pub(crate) const fn at(at: AimedAt) -> Self;          // no weapon, no pre-attack
    pub(crate) const fn unit(&self) -> StableId;
}

pub struct PreAttack { pub slot: u8, pub done_at: Tick, pub spent: bool }      // `target` and `of` go

#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionProgress {
    underway: Option<InProgress>,
    aim: Option<Aiming>,
    interrupted: Option<ChannelCall>,
}
impl ActionProgress {
    // readers, unchanged signatures: attack_target, turret_target, aimed_at, target_source, weapon,
    // pre_attack, attacking, in_progress, ordered, is_approaching, has_order, channeling, …
    pub fn set_attack_target(&mut self, target: Option<AttackTarget>, dues: &mut ProgressDues<'_>);
    pub fn set_turret_target(&mut self, target: Option<StableId>, dues: &mut ProgressDues<'_>);
    pub fn choose_weapon(&mut self, slot: Option<u8>);
    pub fn begin_pre_attack(&mut self, slot: u8, done_at: Tick);
    pub fn approach(&mut self);
    pub fn begin(&mut self, checked: &CheckedAction<'_>, position: Vec3, now: Tick, windup: Ticks,
                 dues: &mut ProgressDues<'_>);
    pub fn schedule(&mut self, resolves_at: Tick, target: ActionTarget, start: ActionStart,
                    dues: &mut ProgressDues<'_>);
    pub fn release(&mut self, now: Tick, dues: &mut ProgressDues<'_>);
    pub fn step_channel(&mut self, now: Tick, book: &ActionBook, dues: &mut ProgressDues<'_>) -> ChannelStep;
}
```
- One aim: an attack target and a turret target cannot both be held (one enum); a weapon and a pre-attack exist only
  inside an aim; a pre-attack's target is the aim, not a copy. `fits` loses those three checks and keeps the ones that
  need the book.
- `set_attack_target(Some(t))`: an aim at another unit is replaced by `Aiming::at(Attack(t))` and an attack in its
  windup is cancelled; an aim at the same unit keeps its weapon and pre-attack and becomes `Attack(t)`.
  `set_attack_target(None)` clears an `Attack` aim and leaves a `Turret` aim. `set_turret_target(Some(t))` asserts, in
  every build, that no `Attack` aim is held; `None` clears a `Turret` aim and leaves an `Attack` aim.
  `choose_weapon(Some(_))` and `begin_pre_attack` assert an aim.
- `approach`, `begin`, `schedule` panic unless an order is under way, `release` unless a charge is; `charge` becomes
  private to `begin`. `cancel_charge` stays a no-op with no charge, which is its contract.
- `step_channel` reads the channel's tick from `book` at the channel's own action and rank; no caller hands in a rule's
  value.

##### ActionSlots, SlotsMut (R1, R2, R9)
`capabilities/core/actions/src/action_slots/mod.rs`, `capabilities/core/actions/src/action_slots/slots_mut.rs`
```rust
impl ActionSlots {
    pub const LIMIT: usize = 256;
    pub fn new(slots: impl IntoIterator<Item = (ActionId, SlotKind, Option<Rank>)>) -> Self;
    pub fn with_empty(self, kind: SlotKind, count: u8) -> Self;
    pub fn with_granted(self, kind: SlotKind, actions: &[ActionId], rank: Option<Rank>) -> Self;
    /// The first slot of `kind`; none for a kind it holds no slot of.
    pub fn first_of(&self, kind: SlotKind) -> Option<u8>;
    pub(super) fn insert(&mut self, kind: SlotKind, added: impl ExactSizeIterator<Item = ActionSlot>) -> usize;
    pub(super) fn granted(kind: SlotKind, actions: &[ActionId], rank: Option<Rank>)
        -> impl ExactSizeIterator<Item = ActionSlot> + '_;
    pub(super) fn set_action(&mut self, slot: u8, action: Option<ActionId>);
    pub(super) fn swap(&mut self, a: u8, b: u8);
}
// slots_mut.rs: `SlotsMut` and `impl SlotsMutItem` moved whole, signatures unchanged
```
`len() <= LIMIT` and "kind after kind" hold for every `ActionSlots`: `new` and `insert` assert them in every build, the
`Deserialize` impl refuses them. `first_of` is total. `indexed()` and `slots_added` then never meet a 257th slot.

##### ActionBook, ActionTable, EffectListBook, EffectLists (R7)
`capabilities/core/actions/src/action_book.rs`, `capabilities/core/actions/src/effect_list_book.rs`
```rust
#[derive(Resource, Debug, Clone)]
#[component(immutable)]
pub struct ActionBook(Arc<ActionTable>);

#[derive(Debug, Clone)]
struct ActionTable {
    actions: Box<[Action]>,
    names: Arc<Names<ActionId>>,
    /// Each name that an action has, by name, with its run of `named_ids`.
    named: Box<[NamedRun]>,
    named_ids: Box<[ActionId]>,
}
#[derive(Debug, Clone)]
struct NamedRun { name: Box<str>, ids: Range<u32> }

impl ActionBook {
    pub(crate) fn same(&self, other: &Self) -> bool;            // one Arc::ptr_eq
    pub const fn names(&self) -> &Arc<Names<ActionId>>;
    /// The actions named `name` in every package, by id; empty for a name of no action.
    pub fn actions_named(&self, name: &str) -> &[ActionId];
    pub fn get(&self, id: ActionId) -> Option<&Action>;         // and the other readers, unchanged
}

#[derive(Resource, Debug, Clone, Default)]
#[component(immutable)]
pub struct EffectListBook(Arc<EffectLists>);

#[derive(Debug, Clone, Default)]
struct EffectLists {
    effects: Box<[EffectSpec]>,
    runs: Box<[[Range<u32>; 3]]>,
    launches: Box<[[Range<u32>; 2]]>,
}
impl EffectListBook {
    pub fn of(&self, of: ListsOf) -> &[EffectSpec];   // a launch past the book panics by name: the restore checked it
    pub fn has_launch(&self, launch: LaunchId) -> bool;
    pub fn queue(world: &World, call: ListCall, ctx: &Ctx) -> Result<(), CallError>;
}
```
A book is one shared pointer to one table. The table is `Clone` only for the test seam that reopens a book
(`Arc::unwrap_or_clone`).

##### ActionPassiveData, ActionProblem (R3)
`capabilities/core/actions/src/action_keys.rs`, `capabilities/core/actions/src/error.rs`
```rust
/// An action's `passive`: the modifier of its package its holder holds, and whether only while it is ready.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionPassiveData {
    pub modifier: DeclaredName,
    #[serde(default, skip_serializing_if = "is_off")]
    pub while_ready: bool,
}
// in ActionKeys, in place of `passive_modifier` and `passive_while_ready`:
//     #[serde(skip_serializing_if = "Option::is_none")] pub passive: Option<ActionPassiveData>,
// PipelineField: `Passive` in place of `PassiveModifier` and `PassiveWhileReady`; `follows` keeps `MinRange`

// ActionProblem, in place of `Section(DeclaredName)`:
#[error("unit type {unit_type} lacks the section a delivery of {} needs", .capability.name())]
NoDeliveryAim { unit_type: DeclaredName, capability: Capability },
```
A flag with no modifier cannot be written: the read refuses the table. The message names the capability the delivery's
own section gives (`DeliverySection::capability`).

##### TrackId, Relations (R1, R2)
`capabilities/core/values/src/track_id.rs`, `capabilities/core/values/src/relations.rs`
```rust
impl<'de> Deserialize<'de> for TrackId { /* a u8 below LIMIT, else "a track is below 32" */ }
impl Relations { pub fn set(&mut self, of: Team, other: Team, relation: Relation, vision: VisionShare); } // assert_ne!
```
A `TrackId` is below its limit however it is made; a pair of a team with itself is refused in every build.

#### Stats, items and abilities

##### The join of a hold (R4, R2)
`capabilities/stats/src/modifiers/mod.rs`, `capabilities/stats/src/carried_mut.rs`
```rust
impl Modifiers {
    /// Lets `hold` keep the instance of `id` from `source` too, which it carries; nothing else of it changes.
    pub(crate) fn join(&mut self, id: ModifierId, source: Option<StableId>, hold: Hold) -> Touched;
}
impl CarriedMut<'_> {
    pub(crate) fn join(&mut self, id: ModifierId, source: Option<StableId>, hold: Hold);
    /// Runs `change` on what the unit `id` carries, if it is in the world.
    pub(crate) fn with_unit(world: &mut World, id: StableId, change: impl FnOnce(&mut CarriedMut<'_>));
}
```
The one way a hold joins an instance that exists: `Touched { stats: true, clocks: false }` for a new hold,
`Touched::default()` for one it has; it asserts the instance exists. `Modifiers::apply` is reached only for an
application of its own (`GrantChange::Apply`, `GrantChange::Rank`, an add, a held entry of no instance), so no hold
reaches `Reapply`.

##### A run of grants is a set (R2)
`capabilities/stats/src/grants.rs`
```rust
impl UnitRun<'_> {
    /// Adds `grant` to the unit's run, which it opens first. A grant of a modifier, source and hold the run
    /// already holds folds into that one: the higher rank stands with its action, `None` below every rank.
    pub fn push(&mut self, grant: Grant);
}
```
Invariant: a run holds each `(modifier, from, hold)` once, so it releases a hold only when no push keeps it; `push`
holds it by a search of the run's own grants, at most `ActionSlots::LIMIT`, and `GrantPass::run` debug-asserts it.

##### A handle reads its modifier's spec by id (R7, R1)
`capabilities/stats/src/modifier_handle.rs`, `stats_column.rs`, `modifier_spec.rs`, `error.rs` of the same crate
```rust
pub struct HandleData { /* as now, without `schema: Arc<StateSchema>` */ }
pub struct HandleSetup { pub of: HandleOf, pub view: View }
impl StatsColumn {
    /// Reads the spec of modifier `id` of the match `view` reads.
    pub(crate) fn with_spec<R>(view: &View, id: ModifierId, read: impl FnOnce(&ModifierSpec) -> R) -> R;
}
pub struct ModifierSpec { /* as now, but */ pub state: StateSchema }
pub enum StatsRefusal { /* as now, and */ StacksAboveMax }
```
A handle holds the id and the view; its modifier's limit and state schema come from the one book. Invariants: the
setter of `m.stacks` refuses a value above `spec.max_stacks`; `Modifiers`' `SimComponent::check` refuses an instance
whose stacks pass it, so a snapshot is held to the limit too.

##### `ModifierBook` (R7)
`capabilities/stats/src/modifier_book.rs`
```rust
#[derive(Resource, Debug, Clone)]
#[component(immutable)]
pub struct ModifierBook(Arc<ModifierTables>);
#[derive(Debug)]
struct ModifierTables {
    entries: Box<[ModifierEntry]>,
    names: Arc<Names<ModifierId>>,          // shared with `MatchNames`, its second owner
    appliers: Names<ApplierParam>,
}
impl ModifierBook { pub fn same(&self, other: &Self) -> bool; }   // one `Arc::ptr_eq`
```
One allocation, as `ParamBook(Arc<ParamTables>)` and `ItemBook(Arc<ItemTables>)` are.

##### `HeldModifierAdds`, the one route of an add (R4)
`capabilities/stats/src/modifier_adds.rs`, `capabilities/stats/src/lib.rs`
```rust
#[derive(Resource, Default)]
pub(crate) struct HeldModifierAdds(Option<SystemState<ModifierAdds<'static, 'static>>>);
impl Scratch for HeldModifierAdds { /* installed: Some(default) for every role, is_clear: true */ }
// `ModifierAdds::carriers` filters by (Without<Dead>, Allow<Unpredicted>, Allow<Disabled>)
impl Stats {
    /// Adds `add` to its target: the one route, from a call's effect, a spawn's hook and a research.
    pub(crate) fn add_modifier(world: &mut World, add: ModifierAdd);
}
```
`Stats::add_modifier` takes the resource by `World::resource_scope` and calls `HeldModifierAdds::add`; `StatsCall`
holds no `adds`. Invariant: which carriers take an add is one query filter.

##### `UpgradeTest` (R3)
`capabilities/stats/src/type_upgrades.rs`
```rust
pub struct TypeUpgrade { pub test: UpgradeTest, pub conflicts: Box<[ModifierId]>, pub when: Option<Filter>,
                         pub modifier: ModifierId }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpgradeTest {
    /// It holds one of these at least; of none, never met, as the data reads today.
    Any(Box<[ModifierId]>),
    /// It holds each of these.
    All(Box<[ModifierId]>),
    /// Its life is at most this share of its maximum, a unit of no life never: a type's `hurt`.
    LifeAtMost(Share),
}
```
`UpgradeData` and the package format stay; `entry.all` picks `All` or `Any` where the book is built, and
`TypeUpgrades::reads_life` is any `LifeAtMost`.

##### `Revisits` (R4)
`capabilities/stats/src/player_grants.rs`
```rust
// `Revisits` gains `players`, the `changed_players` query both `want` systems declare today.
impl Revisits<'_, '_> {
    /// Fills `changed` with the players whose modifiers changed and `again`, sorted, with the units that
    /// lost their owner or came back to life, since this reader's last run.
    pub(crate) fn read_into(&mut self, changed: &mut Vec<PlayerSlot>, again: &mut Vec<Entity>);
}
```

##### A sale (R4, R2)
`capabilities/items/src/shopping.rs`, `capabilities/items/src/shop.rs`, `capabilities/items/src/shop_data.rs`
```rust
impl Shopping<'_, '_> {
    /// What selling `stack` at `shop` gives back; none for an item that costs in a resource the shop does
    /// not take. An item with uses spent gives nothing back; the others give the shop's share of their cost.
    pub fn sale(&self, shop: &Shop, stack: ItemStack) -> Option<i64>;
}
impl Shop {
    /// Whether it buys back an item of `cost`: each amount is of its resource.
    pub(crate) fn takes(&self, cost: &[ResourceAmount]) -> bool;
}
pub struct Shop { /* as now, but */ reach: Distance }
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopData { /* as now, but */ pub reach: Distance }   // campfire_math::Distance, a length from 0
```
`sale` is the twin of `purchase`: a trade's rule is a function of `Shopping`, and `TradeOrders::trade_items` only pays
and moves. It counts `stack.count` whole items, less one when `stack.uses` is below the item's `uses`.

##### `CastReads`, `ChannelRead` (R4)
`capabilities/abilities/src/cast_reads.rs` (new), `capabilities/abilities/src/channels.rs`
```rust
/// What the checks of a cast read of its caster, from a query item or from the world.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CastReads<'a> {
    pub(crate) slots: &'a ActionSlots,
    pub(crate) caster: Caster<'a>,
    pub(crate) lives: bool,
    pub(crate) pools: PoolMeters<'a>,
    pub(crate) resources: Option<&'a PlayerResources>,
    pub(crate) cooldowns: Option<&'a PlayerCooldowns>,
}
impl<'a> CastReads<'a> {
    /// Whether it lives no more, or its tags or motion keep it from the action in `slot`.
    pub(crate) fn blocked(&self, slot: Option<ActionSlot>, book: &ActionBook) -> bool;
    /// The checks of its cast at `aim` in tick `now`, at `rank`.
    pub(crate) fn check<'b, R, L>(self, book: &'b ActionBook, now: Tick, aim: SlotAim, rank: CheckRank,
        relation: R, living: L) -> ActionCheck<'b, 'a, R, L, PoolMeters<'a>>;
}
/// What a channel's step reads before it writes.
struct ChannelRead { blocked: bool, tick: Ticks }
impl ChannelRead {
    fn of(book: &ActionBook, slots: &ActionSlots, progress: &ActionProgress, caster: Caster<'_>) -> Self;
    /// Cuts the channel when blocked, then steps it at `now`.
    fn step(self, now: Tick, progress: &mut ActionProgress, dues: &mut ProgressDues<'_>) -> ChannelStep;
}
```
The four systems of the casts each fill a `CastReads`, and the two of the channels a `ChannelRead`; the server and a
predicting client then differ only in how they hold the unit and in the source of `relation` and `living`.

##### A started cast's rank (R4, R2)
`capabilities/core/actions/src/action_call.rs`, `capabilities/core/actions/src/action_slots/slot_times.rs`
```rust
pub struct StartedOrder { pub resolves_at: Tick, pub start: ActionStart, pub rank: Rank }
/// The rank a check reads an action's values at: the slot's, as a start checks, or a started cast's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckRank { Slots, Started(Rank) }
pub struct ActionCheck<'b, 'a, R, L, P> { /* as now, and */ pub rank: CheckRank }
```
A cast has one rank from its start to its end, as `ChannelCall { call, action, rank }` gives a channel.

##### `ToggledOn` (R2)
`capabilities/abilities/src/toggles.rs`
```rust
/// The units that held a toggle on as the last run of the toggles ended. Derived, never state.
#[derive(Resource, Debug, Default)]
pub(crate) struct ToggledOn { units: Vec<Entity> }   // `Cache`: installed empty, `clear` empties it
```

#### Combat, projectiles and interaction

##### Stages, StageIndex (R1 R2)
`capabilities/combat/src/weapon/mod.rs`
```rust
pub(crate) struct Stages(Box<[StreakStage]>);
// derives Copy, PartialOrd, Ord, Serialize, Deserialize, serde(transparent)
pub(crate) struct StageIndex(u8);
impl Stages {
    pub(crate) const MOST: usize = 256;
    pub(crate) fn new(stages: impl IntoIterator<Item = StreakStage>) -> Result<Self, CombatDataError>;
    pub(crate) const fn first(&self) -> StageIndex;
    pub(crate) fn next(&self, at: StageIndex) -> Option<StageIndex>;
    pub(crate) fn get(&self, at: StageIndex) -> &StreakStage;
    pub(crate) fn holds(&self, at: StageIndex) -> bool;
}
pub struct Streak { pub(crate) coast: Ticks, pub(crate) stages: Stages, pub(crate) fall: Option<StreakFall> }
// capabilities/combat/src/shot_streak/mod.rs
enum Heat { Cold, Stage(StageIndex), Fallen }
```
A streak's stages and the index of one. Invariants: 1 to 256 stages, shots strictly growing, held by `Stages::new`, the
only constructor, which returns `CombatDataError::Stages`; a `StageIndex` from `first` or `next` indexes its `Stages`;
a decoded one is held by `ShotStreak::check` through `holds`. `Heat::stage` and its `expect` go; the encoding stays one
byte.

##### Riders, FirePoint, Boarding (R1 R2 R4)
`capabilities/interaction/src/riders.rs`, `capabilities/interaction/src/fire_point.rs`,
`capabilities/interaction/src/boarding.rs`
```rust
// derives Component, Default, Serialize, Deserialize, component(on_insert = DueIndex::<Self>::pushed)
pub struct Riders { riders: Vec<Rider>, next_exit: Tick, held_from: Option<HeldFrom> }
// derives Copy, Serialize, Deserialize
pub struct Rider { pub id: StableId, pub room: u32, pub leaves: bool, pub point: Option<FirePoint> }
// derives Copy, PartialOrd, Ord, Serialize, Deserialize, serde(transparent)
pub struct FirePoint(u8);
impl FirePoint {
    pub(crate) fn new(at: usize) -> Option<Self>;      // none past 255
    pub(crate) const fn index(self) -> usize;
}
impl Riders {
    /// Lets out each rider `leaves` selects, in their order; whether any leaves.
    pub(crate) fn let_out_each(&mut self, leaves: impl FnMut(StableId) -> bool) -> bool;
    pub(crate) fn any_leaves(&self) -> bool;
    // take, aim, let_out, evacuate, leave, empty, exit_due: unchanged
}
// derives Component, Default, Serialize, Deserialize
pub(crate) struct Boarding { boarders: Vec<Boarder>, lands: bool }
impl Boarding {
    pub(crate) fn board(&mut self, unit: StableId);
    pub(crate) fn wait(&mut self, unit: StableId);
    pub(crate) fn boarders_mut(&mut self) -> &mut Vec<Boarder>;
    pub(crate) const fn is_empty(&self) -> bool;
    pub(crate) const fn lands(&self) -> bool;
    pub(crate) const fn set_lands(&mut self, lands: bool);
}
```
`Riders` is who rides, in order; `Boarding` is who comes to the container and whether it lands for them. `Riders::check`
holds, each as its own test: every rider's `Riding` names this container; each id once; each `point` below
`spec.fire.points().len()` and held once; the rooms, summed in `u64`, at most `spec.capacity`; `held_from` only with a
rider. The three sites that index a type's points take `FirePoint::index`. `Boarding::check` holds each boarder once.
`Boarding` is `DataKind::Server` and `NotSent`, as `RecentAttackers` is, and a part of every unit of a type with
`EnterSpec`, declared beside `Riders`.

##### InProgress::Attack (R1 R2)
`capabilities/core/actions/src/in_progress.rs`, `capabilities/core/actions/src/action_slots/action_progress/mod.rs`
```rust
pub enum InProgress {
    Attack { slot: u8, target: StableId, started: Tick, resolves_at: Tick },
    // Order, Charge, Channel, WindDown unchanged
}
impl InProgress { pub const fn started(&self) -> Option<Tick>; }
impl ActionProgress {
    pub fn schedule_attack(&mut self, slot: u8, started: Tick, resolves_at: Tick, dues: &mut ProgressDues<'_>);
}
```
An attack under way holds the tick it began. Invariant `started <= resolves_at`, asserted by `schedule_attack` and
tested by `ActionProgress::fits`, which no longer compares `resolves_at` with the windup of the slot's present rank.

##### ProjectileData, FlightData (R2 R3 R4)
`capabilities/projectiles/src/projectile_data.rs`
```rust
pub struct ProjectileData { speed: Num, width: Num, hits: ProjectileHits, flight: FlightData }
// derives Copy
pub enum FlightData { Line(StraightData), Homing(StraightData), Curve(CurveData), Steered(SteerData) }
// derives Copy, Default
pub struct StraightData { pub range: Option<Num>, pub stop_on_hit: bool, pub once_per_cast: bool, pub gravity: Option<Num> }
impl ProjectileData {
    pub fn new(speed: Num, width: Num, hits: ProjectileHits, flight: FlightData) -> Result<Self, ProjectileDataError>;
    pub const fn flight(&self) -> &FlightData;        // and speed, width, hits, each a `const fn`
    pub const fn kind(&self) -> ProjectileFlight;      // today's `flight()`
}
```
A projectile type's section. Invariants: speed above 0, width within the bound the decode holds today, a straight range
at least 0, a steer's launch speed at most the speed, each held by `new`, the one way in: the fields are private and
`ProjectileDataBuilder` goes. One flight, held by the enum. `Deserialize` reads today's flat keys and returns today's
errors for a mix of them; `Serialize` writes the same keys.

##### FlightState (R2 R3)
`capabilities/projectiles/src/flight_state.rs`
```rust
// derives Component, Copy, Serialize, Deserialize
pub enum FlightState { Homing(HomingState), Line(LineState), Curve(CurveState), Steered(SteeredState) }
pub struct HomingState { pub(crate) flown: Num, pub(crate) lost: bool }
pub struct LineState { pub(crate) flown: Num }
pub struct CurveState { pub(crate) flown: Num, pub(crate) steps: u32, pub(crate) end: Vec3 }
pub struct SteeredState { pub(crate) flown: Num, pub(crate) steps: u32, pub(crate) speed: Num,
                          pub(crate) heading: Heading, pub(crate) lost: bool }
// each: #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
impl FlightState {
    pub(crate) fn of(flight: &Flight, spec: &ProjectileSpec) -> Self;
    pub const fn flown(self) -> Num;
    /// Loses the unit a homing flight homes on or a steered one tracks; nothing for a line or a curve.
    pub(crate) fn lose_target(&mut self);
}
```
What changes as a projectile flies, one case for each case of `Flight`. A line that lost a unit cannot be built;
`check` has one arm for each pair and refuses a pair of two kinds. `fly_to` and `disjoint` go.

##### Weapon, PerRank, RangeBonus book (R3 R4)
`capabilities/combat/src/weapon/mod.rs`, `capabilities/combat/src/per_rank.rs`,
`capabilities/combat/src/combat_books.rs`
```rust
pub struct Weapon {
    pub(crate) rate: Rate,
    pub(crate) damage: WeaponDamage,
    pub kind: DamageKind,
    pub(crate) delivery: WeaponDelivery,
    pub(crate) prefers: Option<Filter>,
    pub(crate) clip: Option<PerRank<ClipRule>>,
    pub pitch: Option<Pitch>,
    pub streak: Option<Streak>,
    pub(crate) pre_attack: Option<PreAttackRule>,
    pub(crate) aim: Option<Num>,
}
pub enum Rate { Stat(StatId), Period { ticks: PerRank<Ticks>, bonus: Option<BonusStats> } }
pub enum WeaponDamage { Stat(StatId), Amount { amounts: PerRank<Num>, bonus: Option<BonusStats> } }
pub enum WeaponDelivery { Instant, Slow(Speed), Projectile { splash: Option<Splash>, scatter: Option<Scatter> } }
impl Weapon {
    pub fn splash(&self) -> Option<&Splash>;
    pub fn scatter(&self) -> Option<&Scatter>;
    pub const fn is_slow(&self) -> bool;
    // period, delay, damage, outer_amount, estimate, prefers, clip, clip_shots, has_clip: signatures unchanged
}
pub struct PerRank<T>(Box<[T]>);
impl<T> PerRank<T> {
    pub(crate) fn try_new<E>(ranks: usize, at: impl FnMut(Rank) -> Result<T, E>) -> Result<Self, E>;
    pub fn at(&self, rank: Rank) -> &T;
}
impl RangeBonus { pub fn book(cx: &BookCx<'_>) -> Result<ById<ActionId, RangeBonus>, BookError>; }
```
What makes an attack a weapon. The enums hold: a rate bonus only beside an own period, a damage bonus only beside an
own amount, a speed only with no projectile, a splash or a scatter only with one. `PerRank` holds one value for each
rank of its action, at least one; `WeaponNames::at_ranks` calls `try_new` and maps its error as today.
`PreAttackRule::ticks` and `OuterRing::amounts` become `PerRank`. `Weapon` loses `range_bonus`; the book of range
bonuses reads `AttackData` as the weapons' book does. Two rules stay rules, as they cross cases: an outer ring needs
`Amount`, and a scatter a delivery that flies to a point.

##### ArmorBook (R7)
`capabilities/combat/src/armor_book.rs`, `capabilities/combat/src/armor.rs`, `capabilities/combat/src/type_armor.rs`
```rust
// derives Resource
pub struct ArmorBook { kinds: usize, shares: Box<[Num]>, types: ById<UnitType, TypeArmor> }
impl Book for ArmorBook { /* as `CombatBook` */ }
// derives Copy
pub struct ArmorId(u16);
// derives Copy
pub struct Armor<'a>(&'a [Num]);                      // one row: `take` and `spares` as today
pub struct TypeArmor { pub armor: Option<ArmorId>, pub armors: Box<[TaggedArmor]> }
pub struct TaggedArmor { pub when: Filter, pub armor: ArmorId }
impl ArmorBook {
    pub fn build(cx: &BookCx<'_>) -> Result<Self, BookError>;
    pub fn of(&self, unit_type: UnitType, tags: TagSet) -> Option<Armor<'_>>;
    pub(crate) fn of_unit<'w>(world: &'w World, entity: Entity) -> Option<Armor<'w>>;
}
```
The mode's armors as one table, a row of `kinds` shares for each armor, and each type's armors as rows of it. An
`ArmorId` is made by `build` alone and indexes its own book. It replaces `Armor(Arc<[Num]>)` and the
`ById<UnitType, TypeArmor>` resource.

#### Navigation, vision, areas and airfields

##### ForcedStep (R1, R2)
`capabilities/core/units/src/forced_step.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "Num", into = "Num")]
pub struct ForcedStep(Num);
impl ForcedStep {
    pub const fn new(step: Num) -> Option<Self>;
    /// `speed` meters a second at `rate`, to nearest even; `None` when that is no step.
    pub fn of_speed(speed: Num, rate: MatchRate) -> Option<Self>;
    pub const fn get(self) -> Num;
}
impl TryFrom<Num> for ForcedStep { type Error = NotForcedStep; }
// ForcedMove: Dash { to: DashTo, step: ForcedStep }, Exit { to: Vec3, step: ForcedStep, through: StableId }
```
The meters a tick a dash or an exit carries its unit. Invariant: above 0 and at most `2 × Vec3::BOUND`, by `new`,
which decode goes through; `ForcedMove::check` loses its `step > Num::ZERO && within(step)` clauses.

##### AirfieldSpec, RunwaySpec (R1)
`capabilities/airfields/src/airfield_spec.rs`
```rust
pub struct AirfieldSpec { pub places: Box<[AirfieldPlace]>, pub runways: Box<[RunwaySpec]>, pub approach_height: Num, pub heal: Option<Num> }
pub struct RunwaySpec { pub start: FramePoint, pub end: FramePoint, pub approach: FramePoint }
impl AirfieldSpec {
    pub(crate) fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError>;
    /// `places` is the count of the type's production places.
    pub fn of(data: &AirfieldData, places: usize) -> Result<Self, AirfieldDataError>;
}
impl PerId<UnitType> for AirfieldSpec { const SCRIPTS_ONLY: bool = false; }
// SortieSpec { pause: Ticks, acceleration: ForcedStep, taxi_step: ForcedStep, idle, stranded }; Sortie::Roll { step: ForcedStep }
```
The airfield a tick reads; `AirfieldData` stays the section's text and loses `book` and `PerId`. Invariant: a
runway's approach, `end + (end − start) × past`, is a `FramePoint`, by `FramePoint::new` in `of`, which gives
`AirfieldDataError::Approach` for `None` and for an overflow of `Vec3::checked_mul` or `checked_add`.
`SortieSpec::book` gives `Acceleration` and the new `AirfieldDataError::TaxiSpeed` where `ForcedStep` is `None`.

##### SpawnBatch (R5)
`capabilities/core/units/src/spawner.rs`, `capabilities/core/units/src/spawn_callbacks.rs`
```rust
pub(crate) type SpawnCallback = fn(&mut World, &[Entity]);
impl SpawnCallbacks { pub fn run(world: &mut World, entities: &[Entity]); }

pub struct SpawnBatch<'w> { world: &'w mut World, spawned: Vec<Entity> }
impl SpawnBatch<'_> {
    /// Spawns `at` with `parts`; its callbacks run as the batch ends.
    pub fn unit(&mut self, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) -> Entity;
    pub fn world(&mut self) -> &mut World;
}
impl Spawner {
    /// Runs `fill`, then each capability's callback once over the units it spawned, in the order spawned.
    pub fn spawn_all<R>(world: &mut World, fill: impl FnOnce(&mut SpawnBatch<'_>) -> R) -> R;
    pub fn spawn(world: &mut World, at: SpawnAt, parts: impl Bundle<Effect: NoBundleEffect>) -> Entity;
}
```
The batch is the base operation and `spawn` the batch of one. Invariant: every unit of a batch gets its callbacks,
by the closure's scope: `spawn_all` makes the only `SpawnBatch` and runs the callbacks after `fill` returns.

##### BodyGrid::visit_along, Visited (R5, R6)
`sim/geometry/src/body_grid/mod.rs`
```rust
/// What a visit cost: the rows of cells it searched and the bodies it called `visit` with.
#[must_use]
pub struct Visited { pub broke: bool, pub rows: u32, pub bodies: u32 }
impl<K: Copy, I: Copy + Into<u64>> BodyGrid<K, I> {
    pub fn visit_along(&self, from: Vec3, to: Vec3, reach: Num, visit: impl FnMut(&Indexed<K, I>) -> ControlFlow<()>) -> Visited;
    pub fn len(&self) -> usize;
}
```
Visits, each once, a superset of the bodies whose bound comes within `reach` of the segment on the ground plane. At
each level, with cell `c`, widest bound `w` and `g = reach + w`: for each row `r` from the row of `min(z) − g` to
the row of `max(z) + g`, the part of the segment whose `z` lies in `[r·c − g, (r + 1)·c + g]` gives an `x` span,
its ends by `Rounding::Floor` and `Rounding::Ceiling` divisions in `i128`, outward; the columns of that span grown
by `g` are searched in the row's run as `visit` searches a row. A segment of no `z` extent is one span. The pass
over a level's bodies that `visit` takes when rows outnumber them stays, filtered by the same spans. Invariant: the
superset, by the outward rounding and the cross-check test.

##### BodyIndex over BodyGrid (R4)
`capabilities/navigation/src/body_index/mod.rs`
```rust
#[derive(Resource, Debug, Default)]
pub(crate) struct BodyIndex { grid: BodyGrid<Layer, StableId>, bodies: Vec<IndexedBody>, removed: Vec<IndexedBody>, added: Vec<IndexedBody>, filled: bool }
#[must_use]
pub(crate) struct LineTest { pub(crate) blocked: bool, pub(crate) work: u32 }
impl BodyIndex {
    pub(crate) fn update(&mut self, bodies: &[IndexedBody]) -> bool;
    pub(crate) fn near(&self, layer: Layer, point: Vec3, reach: Num, visit: impl FnMut(&IndexedBody));
    pub(crate) fn any_near(&self, layer: Layer, point: Vec3, reach: Num, hit: impl FnMut(&IndexedBody) -> bool) -> bool;
    pub(crate) fn blocks(&self, segment: Segment, walker: Walker) -> LineTest;
    pub(crate) fn blocks_where(&self, segment: Segment, walker: Walker, counts: impl Fn(&IndexedBody) -> bool) -> LineTest;
    pub(crate) fn added_blocks(&self, segment: Segment, walker: Walker) -> bool;
    // is_filled, removed, added, len: as today
}
impl From<IndexedBody> for Indexed<Layer, StableId> {}
impl From<&Indexed<Layer, StableId>> for IndexedBody {}
```
The bodies that stand, by stable id, with what the last update added and removed. `update` keeps its diff and calls
`grid.rebuild` when the diff is not empty. `near` and `any_near` are `grid.visit_near` filtered by `key == layer`;
`blocks_where` is `grid.visit_along` with `work = rows + bodies`. `BucketKey`, `Entry`, `Square`, `Buckets`,
`LayerLevel`, `meeting`, `new(widest)` and `sibling` go; `Steering` holds two `BodyIndex::default()`.

##### RouteBudget, Scan (R6, R7)
`capabilities/navigation/src/route_budget.rs`, `capabilities/navigation/src/route_planner/mod.rs`
```rust
#[derive(Resource, Debug)]
pub(crate) struct RouteBudget { limit: u64, spent: u64 }
impl RouteBudget {
    pub(crate) const fn new(limit: u64) -> Self;
    pub(crate) const fn begin_tick(&mut self);
    pub(crate) const fn is_spent(&self) -> bool;
    pub(crate) const fn count(&mut self, work: u32);
}
#[must_use]
pub(crate) struct Scan<T> { pub(crate) found: T, pub(crate) work: u32 }
impl RoutePlanner {   // no `limit`, no `spent`, no `count`, no `is_spent`
    pub(crate) fn plan(&mut self, walkable: Walkable<'_>, start: Vec3, goal: Vec3, waypoints: &mut Vec<Vec3>) -> Planned;
    pub(crate) fn sees(&self, walkable: Walkable<'_>, segment: Segment) -> Scan<bool>;
    pub(crate) fn nearest_open(&self, walkable: Walkable<'_>, point: Vec3) -> Scan<Option<usize>>;
    pub(crate) fn stand_at(&self, walkable: Walkable<'_>, position: Vec3) -> Scan<Option<Vec3>>;
    pub(crate) fn yield_place(&mut self, walkable: Walkable<'_>, friend: IndexedBody, to: Vec3, passage: Passage<'_>) -> Scan<Option<Vec3>>;
}
```
The tick's limit of route work and what was spent. Invariant: only a holder of `ResMut<RouteBudget>` spends, by the
borrow; no scan's work is dropped, by `#[must_use]`, an error at the gate. `Planned` keeps its `work`.

##### Other, Collider (R2, R3)
`capabilities/navigation/src/collider/mod.rs`
```rust
pub(crate) enum Other<'a> { Walker(&'a mut Collider), Fixed(&'a IndexedBody) }
impl Collider {       // fields as today, without `movable`, with `radius: Num` in place of `shape: Shape`
    pub(crate) fn near(&self, other: Placed, space: Num) -> bool;
    /// Parts it from `other`; whether either moved.
    pub(crate) fn part(&mut self, other: Other<'_>) -> bool;
}
```
A walker's circle in the collide stage. Invariant: a collider is a walker, by the type: `fixed`, `movable` and the
panic of `radius()` for a box go, and a body that stands is `Other::Fixed` alone.

##### Reveals with a most, RefusedReveals (R6)
`capabilities/vision/src/reveals.rs`, `capabilities/vision/src/refused_reveals.rs`
```rust
impl Reveals {
    pub const MOST: usize = 4096;
    pub fn push(&mut self, reveal: Reveal) -> Result<(), TooManyReveals>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("more reveals under way than a match holds")]
pub struct TooManyReveals;
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefusedReveals(usize);   // get, set; impl Report, as `UnpartedPairs`
```
Invariant: at most `MOST` reveals, by `push`, the one way in, and by `Reveals::check` for a restored list.

##### SearchFlood (R5)
`capabilities/navigation/src/navigation_column.rs`
```rust
enum Point { #[default] Untested, Walled, Room, Enclosed }
struct SearchFlood { steps: i64, points: Vec<Point>, stack: Vec<[i64; 2]>, visited: Vec<[i64; 2]> }
impl SearchFlood {
    fn begin(&mut self, grid: GridSearch);
    /// Whether `position` has room and connects, room by room, to the search's edge.
    fn connects(&mut self, grid: GridSearch, position: Vec3, room: impl Fn(Vec3) -> bool) -> bool;
    fn has_room(&self, grid: GridSearch, position: Vec3) -> bool;
}
// NavigationColumn gains `flood: RefCell<SearchFlood>`
```
`room_near` is `grid.nearest(|at| flood.connects(grid, at, &room))`, else `grid.nearest(|at| flood.has_room(grid,
at))`. `connects` walks depth first from the point, testing `room` as it pops a point, once a point, and ends at
the first point of the edge; a walk that ends without one marks its `visited` points `Enclosed`. Invariant: `room`
runs at most once a point a call, by `points`.

##### SortieInputs, Home, SortieStep (R9)
`capabilities/airfields/src/sortie.rs`
```rust
pub(crate) struct SortieInputs { pub now: Tick, pub at: Vec3, pub moving: bool, pub aims: bool, pub going: Option<Vec3>, pub empty: bool,
    pub idled: bool, pub idle_since: Option<Tick>, pub move_step: Option<ForcedStep>, pub reload: Ticks, pub home: Home }
pub(crate) enum Home {
    Field { prep: Vec3, parked: Vec3, parked_facing: Facing, start: Vec3, end: Vec3, approach: Vec3, approach_height: Num,
            climb: Num, landing: Option<ForcedStep>, runway_free: bool },
    /// No airfield lives for it.
    Gone,
    /// Its producer lives and has no runways.
    NoRunways,
}
pub(crate) struct Taxi { pub to: Vec3, pub step: ForcedStep }
pub(crate) enum RunwayAsk { Take, Release }
pub(crate) struct SortieStep { pub next: Sortie, pub runway: Option<RunwayAsk>, pub dash: Option<Taxi>, pub facing: Option<Facing>,
    pub goal: Option<FlightGoal>, pub route_to: Option<Vec3>, pub drop_target: bool }
impl Sortie { pub(crate) fn next(self, spec: &SortieSpec, inputs: &SortieInputs) -> SortieStep; }
```
The sortie's transition over plain values; `Sorties::step` reads the inputs, calls it and applies the step.
`runway_free` is `Runways::holder` being none or this unit; `landing` is the least speed's step, or `move_step`
with no wings. A transition that needs a step it does not have keeps its state. The reload of clips stays in
`Sorties::step`, as it writes combat's part.

#### Production, progression and orders

##### LeaveCallbacks, Leaving, UnitsWorld (R4)
`capabilities/core/units/src/leave_callbacks.rs`, `capabilities/core/units/src/units_world.rs`
```rust
/// Why a unit stops standing for its player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    /// It leaves the match for good, after a death or with none: its despawn follows in the same call.
    Match,
    /// Its owner changes: it still holds the owner it leaves, and the write follows in the same call.
    Owner,
}
/// What a capability above the core does to the units of a batch as they leave, while each holds every part.
pub(crate) type LeaveCallback = fn(&mut World, &[Entity], Leaving);
#[derive(Resource, Debug, Default)]
pub struct LeaveCallbacks(CallbackTable<LeaveCallback, { Capability::ALL.len() }>);
impl Callbacks for LeaveCallbacks {
    type Key = Capability;
    type Callback = LeaveCallback;
    fn capability(capability: Capability) -> Option<Capability>;          // Some(capability)
    fn register(&mut self, capability: Capability, callback: LeaveCallback);
}
impl LeaveCallbacks {
    /// Runs each capability's callback on `entities`, in the capabilities' order; none for no entity.
    pub(crate) fn run(world: &mut World, entities: &[Entity], leaving: Leaving);
}
pub trait UnitsWorld {      // its six methods of today, and:
    /// Runs the leave callbacks on `entities` with `Leaving::Match`, then despawns each; one already gone is left.
    fn remove_units(&mut self, entities: &[Entity]);
    /// Runs the leave callbacks on `&[entity]` with `Leaving::Owner`, then writes `team` and `owner`, none for no
    /// player.
    fn change_side(&mut self, entity: Entity, owner: Option<Owner>, team: Team);
}
```
The one way units go or change their player, in a match that computes its state. The batch is the base operation, as
the spawn's contract takes one: a tick's decays and a lifespan pass hand their whole batch, a sale and an owner change
a batch of one, and the loop sits inside each callback. A callback runs before any despawn or write of its batch,
once, in `Capability`'s order (the table and `run`), and meets an entity already gone as one with no parts; no other
code despawns a unit or writes `Owner` after its spawn (a test of `rules`). `units` declares
`d.calls::<LeaveCallbacks>()`.

##### TrainQueue, Production, MadeAt (R4)
`capabilities/production/src/train_queue.rs`, `production.rs`, `made_at.rs`
```rust
impl TrainQueue {
    /// Empties it, its head's times with it, its unit no longer due in `dues`: what its entries paid, in order.
    pub(crate) fn take_paid(&mut self, dues: &mut UnitDues<'_, Self>) -> Vec<ResourceAmount>;
}
impl Production {
    /// Production's `LeaveCallback`, for each of `entities` in order. Either way the unit's owner gains what its
    /// queue paid. With `Leaving::Match` also: its kept spawns fall, its spawner loses it as a spawn that died, and
    /// the place it was made at is free.
    pub(crate) fn leave(world: &mut World, entities: &[Entity], leaving: Leaving);
}
impl MadeAt {
    /// Frees its place of `unit` in `held`, and the place's door at `now`; whether the unit held it.
    pub(crate) fn release(self, unit: StableId, held: &mut HeldPlaces, doors: Option<&mut Doors>, now: Tick) -> bool;
}
```
`PlayerResources::refund` keeps one caller, the cancel; every other way out of a queue is `take_paid` and
`PlayerResources::gain`. `KeptSpawns::fall` and `lost` are unchanged and idempotent, so a unit that died and then
decays runs them twice with no effect. `MadeAt::release` serves `Trains::free_places` and `leave`.

##### QueuedSpec (R3)
`capabilities/production/src/queued_spec.rs`
```rust
/// What an action a queue holds makes, resolved at the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedSpec { Train(TrainSpec), Research(ResearchSpec) }
impl PerId<ActionId> for QueuedSpec { const SCRIPTS_ONLY: bool = false; }
impl QueuedSpec {
    /// One entry for each action with a `train` or a `research` section, from one walk of `LoadedAction::all`.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<ActionId, Self>, BookError>;
    pub const fn train(self) -> Option<TrainSpec>;
    pub const fn research(self) -> Option<ResearchSpec>;
    pub const fn takes_place(self) -> bool;        // a train made at a place of its producer
}
```
Replaces the books `ById<ActionId, TrainSpec>` and `ById<ActionId, ResearchSpec>`; `TrainSpec::of` and
`ResearchSpec::of` stay as its two arms, their `book` functions go. An action a queue may hold has exactly one entry
and every reader matches on it; `TrainQueue::check` asks `book.get(action).is_some()`.

##### TrainExit (R9)
`capabilities/production/src/train_exit.rs`
```rust
/// A trained unit's way out of its producer; it holds the associated functions `Trains` holds for it today.
#[derive(Debug)]
pub(crate) struct TrainExit;    // leave, leave_at, exit_spawn, bud_spawn, send_on, rally_point: signatures unchanged
```
`Trains` keeps the start and the finish of a train; `KeptSpawns` calls `TrainExit` for a spawn's way out.

##### Doors, HeldPlaces, SlowedKinds (R1 R6)
`capabilities/production/src/doors.rs`, `held_places.rs`, `power_speed/mod.rs`
```rust
impl Doors { pub(crate) fn pass(&mut self, place: u8, now: Tick, times: DoorTimes) -> Option<Tick>; }
impl HeldPlaces { pub(crate) fn release(&mut self, place: u8, unit: StableId) -> bool; }
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct SlowedKinds { train: bool, research: bool, build: bool }
```
`pass` returns `Some(open_at)` only when `open_at > now`, so a queue is never due again in the tick it asks.
`release` reads by `get_mut` and is `false` for a place its producer lacks. `SlowedKinds` casts no discriminant.

##### Tracks (R1)
`capabilities/progression/src/track_book.rs`, `error.rs`
```rust
struct Tracks {     // names, thresholds, starts, holders, level: unchanged; `points` goes for:
    /// Each track's points from level 1 through each level, track after track, as `points` lay.
    points_through: Vec<u32>,
    /// The points level 1 of every player track gives, in all; none when no player track gives a point.
    player_start_points: Option<u32>,
}
impl TrackBook {
    pub fn points_to(&self, track: TrackId, level: Level) -> u32;       // one index
    pub fn gives_points(&self, track: TrackId) -> bool;                 // its last total is above 0
    pub fn player_start_points(&self) -> Option<u32>;
}
pub enum TrackError {   // the cases of today, and:
    PointsTooMany(DeclaredName),    // the track's points, summed over its levels, pass a `u32`
    PlayerPointsTooMany,            // the points of every player track, summed, pass a `u32`
    ListedTwice(DeclaredName),      // a unit type lists the track twice
}
```
`TrackBook::new` builds the totals with `checked_add`, so `Points::gain` and `PlayerPoints::gain` cannot overflow:
a unit gains at most its `level` track's total, a player at most the sum over the player tracks.

##### PerkBook, TrackModifierBook, SupplyCostBook (R7)
`capabilities/progression/src/perk_book/mod.rs`, `track_modifier_book.rs`,
`capabilities/production/src/supply_cost_book.rs`
```rust
pub struct PerkBook { names: Arc<Names<PerkId>>, perks: Box<[Perk]> }
pub struct TrackModifierBook(Box<[Box<[ModifierId]>]>);
pub struct SupplyCostBook { types: ById<UnitType, SupplyData>, trains: Box<[u32]> }
```
Each is an immutable resource with one owner, the world; no method changes but `SupplyCostBook::same`, which goes.

##### GivenOrder (R4)
`capabilities/orders/src/unit_order.rs`
```rust
/// An order a unit took now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GivenOrder { entity: Entity, order: UnitOrder, kind: OrderKind }
impl UnitOrder {
    /// As today; none for an order the unit holds until its wind-down ends.
    pub(crate) fn give(self, unit: OrderedUnitItem<'_, '_>, bounds: &Bounds, now: Tick,
        dues: &mut OrderDues<'_>) -> Option<GivenOrder>;
}
impl GivenOrder {
    /// Marks a reset's unit `Resetting`, then triggers `UnitOrdered { entity, order: kind }`.
    pub(crate) fn announce(self, world: &mut World);
}
```
Its fields are private, so `announce` is the one place that builds `UnitOrdered` and inserts `Resetting`.

##### AttackMove (R3)
`capabilities/orders/src/attack_move.rs`
```rust
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttackMove {
    #[default]
    None,
    Walking { goal: Vec3 },     // it walks to `goal`, its scan looking on the way
    Stopped { goal: Vec3 },     // its scan stopped its walk to `goal` to attack
}
```
`to`, `goal` and `stop` keep their signatures; `stop` turns `Walking` into `Stopped` and changes no other state. A
stop with no goal cannot be built or restored. `NONE` goes for `AttackMove::None`.

##### DroppedOrders and the causes (R4)
`capabilities/core/players/src/dropped_orders.rs`; the causes in `capabilities/orders/src/order_drop_cause.rs`,
`capabilities/production/src/production_drop_cause.rs`, `capabilities/progression/src/progression_drop_cause.rs`
```rust
/// The orders of one capability that the tick `tick` dropped, in input order, the drops of one order together.
#[derive(Resource, Debug)]
pub struct DroppedOrders<C: Copy + Send + Sync + 'static> {
    tick: Tick,
    entries: Vec<DroppedOrder<C>>,
    open: Option<OpenOrder>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DroppedOrder<C> {
    pub player_slot: PlayerSlot, pub number: u32, pub unit: Option<StableId>, pub cause: C, pub untaken: bool,
}
#[derive(Debug, Clone, Copy)]
struct OpenOrder { player_slot: PlayerSlot, number: u32, first: usize, taken: bool }
impl<C: Copy + Send + Sync + 'static> DroppedOrders<C> {
    pub const fn tick(&self) -> Tick;
    pub fn iter(&self) -> slice::Iter<'_, DroppedOrder<C>>;
    pub fn untaken(&self) -> impl Iterator<Item = &DroppedOrder<C>>;
    pub fn start(&mut self, tick: Tick);                              // empties it; no order is open
    pub fn open(&mut self, player_slot: PlayerSlot, number: u32);     // closes the order before it
    pub fn refuse(&mut self, unit: Option<StableId>, cause: C);
    pub fn take(&mut self);                                           // a unit, or the player, took the open order
    pub fn close(&mut self);                                          // an order no one took marks its drops untaken
}
impl<C: Copy + Send + Sync + 'static> Default for DroppedOrders<C>;
impl<C: Copy + Send + Sync + 'static> Report for DroppedOrders<C>;   // installed for every role

pub enum OrderDropCause { NoUnit, NoWalker, NoWeapon, Hidden, SlotKind, NoBuild, Unusable }   // unchanged
pub enum ProductionDropCause { NoUnit, NoEntry, NoSite, NoRoom, NoRally, Hidden, NoSale }
pub enum ProgressionDropCause { NoUnit, NotLearnable, NoPerk, PerkRefused }
impl<R: OrderRefs> ProductionDirective<R> { pub const fn is_servers(&self) -> bool; }   // Rally and Sell
```
One report per directive type, each declared by its module with `d.report`. Production's causes: no unit its player
controls; a cancel of a train to no queue or a place past its end; a cancel of a build to no living site; a cancel
whose refund would pass the most an amount holds; a rally to a unit that keeps none; a rally to a unit its player's
vision group does not see; a sale of a type with none, a site, a sold or a dead unit. Progression's: no unit its
player controls that learns; no such slot, no point or a level short; a perk the mode lacks; `PerkBook::learn_cost`
gives none. The entries are bounded by the tick's commands times their units, which the input's bound holds. Each
order a system opens takes or refuses at least once before the next opens (the `debug_assert!` of `close`, kept).

##### ProductionColumn (R4 R5 R7)
`capabilities/production/src/production_column.rs`
```rust
pub struct ProductionColumn {
    rows: KeptRows<ProductionRows>,
    /// Each player's supply and power as the view read the match, by slot; none in a mode that counts none.
    supply: Option<Vec<PlayerSupply>>,
    power: Option<Vec<PlayerPower>>,
    players: Option<(WorldId, QueryState<(&'static Player, Option<&'static PlayerSupply>, Option<&'static PlayerPower>)>)>,
    queued: ById<ActionId, QueuedSpec>,
}
struct ProductionRow { owner: Option<PlayerSlot>, load: u32, site: Option<Num>, queue: Range<u32>, node: Option<u32> }
struct ProductionRows { rows: Vec<ProductionRow>, queued: Vec<ActionId> }
impl ProductionColumn {
    pub(crate) fn supply(view: &View, player_slot: PlayerSlot) -> Option<PlayerSupply>;
}
```
The row's `counted`, the per-player `sums`, `riding`, `riders`, `costs`, `rules`, `count_riders` and `ReadSupply` go.
`Holdings` is the one counter; the column copies what it wrote, as it copies the power.

##### RetaliateData, ModeRetaliationData, ExperienceTo (R1 R3)
`capabilities/orders/src/retaliate_data.rs`, `mode_retaliation_data.rs`,
`capabilities/progression/src/experience_data.rs`
```rust
pub struct RetaliateData { pub leash: Distance, pub reach: Distance }
pub struct ModeRetaliationData { pub aggressors: FilterData, pub distance: Distance, pub radius: Distance, pub chase_ms: u64 }
pub enum ExperienceTo { Killer { killer: FilterData }, Player { killer: FilterData }, Near { radius: Distance, filter: FilterData } }
```
`Distance` is `campfire_math::Distance`, whose `Deserialize` refuses a negative where the text enters. The two patches,
the resolved `Retaliate` and `RetaliationRule` and the book's `To::Near` hold it too; `RetaliationError::Negative` goes.

#### The mode and the capabilities facade

##### Firing, Timers (R1, R2)
`capabilities/mode/src/timers.rs`
```rust
/// Which timer a call runs for: its number among all the match set. Not state: it lives for one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Firing(u64);

impl Timer {
    pub const fn firing(&self) -> Firing;                 // its `seq`
}

impl Timers {
    pub fn due(&self, now: Tick) -> Option<&Timer>;       // unchanged
    /// Ends the timer `firing` names while it is still set, and sets it again when it repeats; nothing when
    /// its own call cancelled it.
    pub fn fire(&mut self, firing: Firing);
}
```
`fire` ends the timer a call ran, never the timer that happens to be last. Invariant: a timer still set when its
call returns is the last of `timers`, since a call can only add timers due at `now` or later, which `insert` puts
before those due with it; `fire` pops when `timers.last()` has the `seq` of `firing`, and otherwise holds
`debug_assert!` that no timer has it. `seq` is unique because `next_seq` only grows, so a timer the call cancelled
and set again is another timer. The serialized form of `Timers` and `Timer` does not change.

##### BountyShare::of_cost, Num::mul_int_ceil (R1)
`capabilities/mode/src/bounty_share.rs`, `sim/math/src/num/mod.rs`
```rust
impl Num {
    /// `⌈self × rhs⌉` as a whole number, exact: the product of 64 bits by 64 bits fits 128.
    pub const fn mul_int_ceil(self, rhs: i64) -> i128;
}
impl BountyShare {
    /// The share of `cost`, rounded up, at most `i64::MAX`.
    pub(crate) const fn of_cost(self, cost: u32) -> i64;  // i64::try_from(self.0.mul_int_ceil(cost)), else i64::MAX
}
```
The one place a share meets a cost. Invariant: a share above 0 and a cost above 0 never pay 0; the `i128` product
cannot overflow, and the clamp is the only narrowing. `Bounty::payments` calls it in place of `checked_mul_int`.

##### VictoryHolders (R2)
`capabilities/mode/src/victory.rs`
```rust
pub struct VictoryHolders(Vec<PlayerSlot>);               // field unchanged

impl VictoryHolders {
    /// The holders `player_slots` list; none unless they ascend, each once.
    fn new(player_slots: Vec<PlayerSlot>) -> Option<Self>;
}
impl Victory {
    /// The player slots of `holding`, which is sorted: each slot once, whatever teams its units are on.
    fn holders(holding: &[Holding]) -> impl Iterator<Item = PlayerSlot> + Clone + '_;   // chunk_by on the slot
}
```
`VictoryHolders::new` is the one check of the order, used by `Deserialize` and by `Victory::start`; `follow`, which
refills in place, compares and extends from `Victory::holders` and ends with a `debug_assert!` of the same order.
What is built is what decodes.

##### ProbeRole, SpawnedUnit, the mode's test seams (R2, R3)
`capabilities/mode/src/lib.rs`, in `mod internals`
```rust
/// The role a probe's call runs in, with the mode's action or modifier whose call it is.
#[derive(Debug, Clone, Copy)]
pub enum ProbeRole<'a> { Mode, Ai, Bot, Action(&'a str), Modifier(&'a str) }

/// A unit as the mode's start left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnedUnit { pub id: u64, pub position: Vec3, pub team: usize, pub walks_from: Option<PathEnd> }

impl Mode {
    pub fn pick(world: &mut World, player_slot: u32, choice: &str, option: &str) -> Entity;
    pub fn field(world: &World, name: &str) -> StateValue;                       // unchanged
    pub fn spawned_units(world: &World) -> Vec<SpawnedUnit>;                     // was placed_units
    pub fn probe_as(world: &mut World, source: &str, role: ProbeRole<'_>, actor: StableId, id: StableId)
        -> Result<ScriptValue, CallError>;
}
```
`tracked_state` goes; its three callers map their four names over `Mode::field`. No name of a test package is left
in the crate: the enum carries the action and the modifier that `probe_as` looked up as `"strike"` and `"blessing"`.

##### PlayerState::spawned, ModeState::spawned (R4)
`capabilities/mode/src/player_state.rs`, `capabilities/mode/src/mode_state.rs`
```rust
impl<S: PlayerAudience> PlayerState<S> {
    /// The class's fields at their first values, as a player's entity spawns with them.
    pub(crate) fn spawned(at: &KindSpawn<'_, Player>) -> Option<Self>;
}
impl<S: ModeAudience> ModeState<S> {
    pub(crate) fn spawned(at: &KindSpawn<'_, MatchEntity>) -> Option<Self>;
}
```
`Mode::declare` names them, `d.part::<Player, PlayerState<AudienceNone>>(PlayerState::spawned)`, the two classes of
the mode then the four of a player in one run of six lines.

##### mode_schema::refresh (R5)
`capabilities/mode/src/mode_schema.rs`
```rust
/// Makes `kept` the values of `stored`, in place: each kept value takes its stored one by `StateValue::clone_from`.
pub(crate) fn refresh<'a>(kept: &mut Vec<StateValue>, stored: impl IntoIterator<Item = &'a StateValue>);
```
The one way a call's working copy follows the store. `PlayerStates::refresh` replaces `read` and calls it for the
players' fields; `StateSchema::merge_state` and `split_state` call it for the mode's. Each kept value is copied by
`StateValue::clone_from` of `capabilities/core/script/src/scripts/state_value.rs`, which reuses the `String` or the
`Vec<T>` it replaces; the mode holds no copy method of its own and compares nothing first. A copy longer than the
store is truncated, and one shorter grows by `clone`. Invariant: after it, `kept` equals `stored`, and a text or a
list that fits the buffer it replaces allocates nothing.

##### ignored! (R4)
`capabilities/core/declarations/src/declarations.rs`
```rust
/// The empty bodies of the declarations a consumer does not read, each named by its method.
#[macro_export]
macro_rules! ignored {
    ($($method:ident),+ $(,)?) => { $($crate::ignored_method!($method);)+ };
}
#[doc(hidden)]
#[macro_export]
macro_rules! ignored_method {
    (book) => { fn book<B: $crate::Book>(&mut self, _: $crate::BuildFn<B>) {} };
    (require) => { fn require<H: ::campfire_sim::SimComponent, C: ::campfire_sim::SimComponent>(&mut self) {} };
    // … one arm for each of the 45 methods of `StateTypes`, `KindVisitor`, `OwnResources` and `Declarations`
}
```
`Declarations` and its three supertraits keep every method and gain no default. A consumer writes the methods it
reads and one `ignored!(…)` in each impl block for the rest, so a new method still fails to compile in all ten
until each names it or reads it. The table of arms is held complete by a test type in the same file that
implements the four traits by `ignored!` alone.

##### PackageTree, TreeDir::index_at (R5, R7)
`test/test-packages/src/package_tree.rs`, `session/package-disk/src/tree_dir.rs`
```rust
#[derive(Debug, Clone)]
pub struct PackageTree { mode: TestMode, files: BTreeMap<PathBuf, Vec<u8>> }

impl PackageTree {
    pub fn of(mode: TestMode) -> Self;                                    // the tree's one read, indexes as on disk
    pub fn text(&self, file: &str) -> &str;
    pub fn edit_all<'a>(&mut self, edits: impl IntoIterator<Item = (&'a str, Edit<'a>)>) -> &mut Self;
    pub fn edit(&mut self, file: &str, edit: Edit<'_>) -> &mut Self;      // edit_all of one
    pub fn put(&mut self, file: &str, bytes: Vec<u8>) -> &mut Self;
    pub fn players_and_saves(&mut self, players: &PlayersData, saves: &SavesData) -> &mut Self;
    pub fn dir(&self, root: &str) -> TreeDir;
    pub fn load(&self) -> Result<ModePackages, LoadError>;
    pub fn packages(&self) -> ModePackages;
}
impl TreeDir {
    /// The index of the package at `root` among `files`.
    pub fn index_at(files: &BTreeMap<PathBuf, Vec<u8>>, root: &Path) -> Result<EncodedIndex, IndexError>;
    pub fn index_files(&self) -> Result<EncodedIndex, IndexError>;        // index_at of its tree and root
    pub fn reindexed(files: BTreeMap<PathBuf, Vec<u8>>) -> BTreeMap<PathBuf, Vec<u8>>;   // through index_at
}
```
Invariant: each package's index in `files` is the index of its files. `of` takes the disk's, which
`cargo xtask test` writes before the tests; `edit_all` and `put`, the only writers, write the index of each
directory above a changed file that holds a manifest, once a call. The `OnceLock` and the cached `Arc` go; `dir`
builds the `Arc` that `TreeDir` owns.

#### The session: protocol, host, runner, bots, console

##### Input counts: `InputSeq`, `InputRules` (R1, R2, R4)
`session/protocol/src/input_seq.rs`, `session/protocol/src/input_rules.rs`
```rust
/// An input's place in its player's chain, and the count of the inputs before it. At most `LIMIT`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct InputSeq(u64);
impl InputSeq {
    pub const ZERO: Self;
    pub const LIMIT: Self;                               // 1 << 62, the value of Tick::LIMIT
    pub const fn new(seq: u64) -> Option<Self>;          // None past LIMIT
    pub const fn get(self) -> u64;
    pub const fn next(self) -> Self;                     // plus(1)
    pub const fn plus(self, count: u64) -> Self;         // checked: a logic error past u64
    pub const fn since(self, earlier: Self) -> Option<u64>;
}
impl<'de> Deserialize<'de> for InputSeq;                 // through `new`, as Tick's
impl InputRules {
    /// The max per tick for each tick up to the max lead past `next`; saturates, and then bounds nothing.
    pub const fn most_inputs_by(self, next: Tick) -> u64;
    pub const fn window(self) -> u64;                    // most_inputs_by(Tick::ZERO)
}
```
`InputSeq` is the type of every `seq`, `first` and `next_seq` of `protocol` and `host`: `InputChain`, `StampCount`,
`DurableHead`, `Receipt`, `ChainHead`, `InputAck`, `SentInputs`, `KnownCommanded`, `ChainHistory`. Invariant: a
decoded seq is at most 2^62, held by the checked `Deserialize`, so the inputs a 4 GiB file or a session's messages
add never pass `u64`. Signed bytes and events write `get()`, unchanged. `InputRules` is the one home of the product
that `SessionLog::record`, `CheckedCarry` and the client's send each wrote for themselves.

##### `SegmentCount` (R1, R2)
`session/protocol/src/seed_chain/segment_count.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SegmentCount(NonZeroU32);
impl SegmentCount {
    pub const MAX: Self;                                 // 1,024
    pub const fn new(len: NonZeroU32) -> Option<Self>;   // None past MAX
    pub const fn get(self) -> u32;
}
impl<'de> Deserialize<'de> for SegmentCount;             // through `new`
pub struct SeedChain { root: ServerSeed, len: SegmentCount }          // seed_chain/mod.rs, derives Deserialize
impl SeedChain { pub const fn new(root: [u8; 32], len: SegmentCount) -> Self; }
```
Invariant: a chain has 1 to 1,024 segments however it was made; `SeedChain::MAX_LEN` and the constructor's assert go.

##### `SessionTimes` (R1, R2)
`session/host/src/session_times.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTimes { grace_s: u32, restore_window_s: u32 }
impl SessionTimes {
    pub const DEFAULT_GRACE_S: u32 = 60;
    pub const DEFAULT_RESTORE_WINDOW_S: u32 = 120;
    pub const DEFAULT: Self;
    pub const fn new(grace_s: u32, restore_window_s: u32) -> Self;
    pub const fn grace(self) -> Duration;                // and `restore_window`
    pub const fn patience(self) -> Duration;             // their sum, at most 2^33 − 2 s
}
```
Invariant: no value a server sends or a host types overflows a sum with a clock; the field type holds it.

##### Published seed and deferred checks (R4)
`session/protocol/src/session_log/journal_shape.rs`, `session/runner/src/session/mod.rs`,
`session/protocol/src/session_log/signature_checks.rs`
```rust
impl JournalShape { pub fn last_segment(&self) -> u32; }                      // segments.len() − 1
impl Session { pub fn seed_for(&self, shape: &JournalShape) -> &ServerSeed; } // replaces last_seed()
struct DeferredChecks { messages: Vec<u8>, checks: Vec<DeferredCheck>, boundaries: VecDeque<usize>, record: u64,
                        /// The journal record of the latest checkpoint record taken: the base's own.
                        base_record: Option<u64> }
impl SignatureChecks { pub(super) fn load(&mut self); }
```
Invariants: a published file reveals the seed of the last segment its shape holds, as no caller names a segment;
`record_checkpoint` sets `base_record` to the record it runs at, and `load` keeps that record's checks and drops
every other check and boundary, so `finish` always checks the base.

##### `LogRoom` (R2, R4)
`session/protocol/src/session_log/file.rs`
```rust
/// The bytes the log's file holds as `encode` writes them now, and the most it may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct LogRoom { file_len: u64, most: u64 }
impl LogRoom {
    pub(super) fn of_start(start_len: u64, most: u64) -> Self;        // tag, header, an empty log's six bytes
    pub(super) const fn file_len(self) -> u64;
    pub(super) const fn entry_len(record_len: u64, since_sealed: u32) -> u64;
    pub(super) fn took_entry(&mut self, entry_len: u64);
    pub(super) fn took_tick(&mut self, ticks_of_segment: u64);
    pub(super) fn began_segment(&mut self, number: u32);
    pub(super) fn took_checkpoint(&mut self, record_len: u64);        // and `took_result`
    pub(super) fn started_at(&mut self, segment: u32, record_len: u64);
    pub(super) fn took_seed(&mut self, seed_len: u64);
}
```
`SessionLog.room` and `Boundary.room` replace the two `file_len`; a load assigns the boundary's back. Invariant:
`file_len == encode().len()`, by one step per element of the layout beside the function that writes it; each step
ends on `assert!(file_len <= most)`, and `decode_within` first refuses bytes past its bound, `LogError::PastFileBound`.

##### `LogEntries` tick index (R6)
`session/protocol/src/session_log/log_entries.rs`
```rust
pub(super) struct LogEntries { /* inputs, payloads, packets, server, entries, delegations as now */
    tick_ends: PagedVec<TickEnd>,   // each sealed tick whose entries end past those of the tick before it
    sealed: u32,                    // how many ticks are sealed from `first_tick` on
    first_tick: u64 }
#[derive(Debug, Clone, Copy)]
struct TickEnd { tick: u32 /* since first_tick */, end: u32 }
pub(super) struct EntriesAt { /* as now */ ticks: u32 /* sealed */, tick_ends: u32 }
impl LogEntries {
    pub(super) fn seal(&mut self, end: u32);                 // pushes only when `end` passes `sealed_end()`
    pub(super) fn tick_end(&self, tick: Tick) -> u32;        // the last TickEnd at or before `tick`; 0 with none
    pub(super) fn tick_ends(&self) -> impl Iterator<Item = (Tick, u32)> + '_;   // every sealed tick, as now
}
impl<T> PagedVec<T> { pub(crate) fn partition_point(&self, pred: impl FnMut(&T) -> bool) -> usize; }
```
Invariant: `tick_ends.len() <= entries.len()`, and each entry holds a 64-byte signature of the file. `start_at`
sets `sealed = 1` and pushes nothing; `forget_before` keeps the last `TickEnd` before the boundary.

##### `JournalFrames`, `JournalRecords` (R4)
`session/protocol/src/session_log/journal/journal_frames.rs`
```rust
#[derive(Debug)] pub struct JournalFrames;                   // TAG and `stream`, the one reader of the framing
#[cfg(feature = "internals")]
pub struct JournalRecords { records: Vec<Vec<u8>>, whole: u64 }     // a test's reading, made through `stream`
impl JournalRecords { pub fn read(bytes: &[u8]) -> Result<Self, NotJournal>;
                      pub fn iter(&self) -> impl Iterator<Item = &[u8]>;  pub const fn whole(&self) -> u64; }
```

##### Host single owners: `ConsoleStdio`, `BotDriver` (R4, R6, R7)
`session/host/src/console/console_stdio.rs`, `session/host/src/server/bot_driver.rs`
```rust
pub struct ConsoleStdio { lines: Mutex<Receiver<Vec<u8>>>, ended: bool, seen: Arc<Mutex<LogSeen>>, _reader: Worker }
impl ConsoleStdio {
    pub const MAX_LINE_LEN: usize = 1 << 16;     // a request is one line of a few JSON fields
    pub const LINES_MAX: usize = 64;             // queued lines; 4 MiB at most with MAX_LINE_LEN
    pub fn take(&mut self, requests: &mut Vec<Request>);     // `lines.get_mut()`, never a lock
    pub const fn is_ended(&self) -> bool;
    fn read_lines(input: impl BufRead, queue: &SyncSender<Vec<u8>>);   // the reader thread's whole loop
}
pub struct BotDriver { plan: ServerBots, bots: TickBots, followed: usize }
```
Invariants: the queue is `mpsc::sync_channel(LINES_MAX)`, whose full queue blocks the reader and so the pipe; a
line past `MAX_LINE_LEN` is skipped to its newline and logged. The driver reads the takeover script and the books
from `plan`, their one holder, and `load` moves the plan.

##### Applied ticks and the refusal's event (R3, R8)
`session/protocol/src/session_log/input_schedule.rs`, `session/host/src/messages/input_ack.rs`,
`session/host/src/events/input_message_refused.rs`
```rust
impl InputSchedule {
    pub(super) fn applied(&self, stamp: Tick, next: Tick) -> Option<Tick>;       // None past the max lead
    pub(super) fn schedule(&mut self, entries: &LogEntries, index: u32, next: Tick) -> Tick;
}
impl SessionLog { pub fn record<'a, I>(&mut self, packet: PlayerPacket<I>, applied: &mut Vec<Tick>,
                                       journal: Option<&mut Journal>) -> Result<(), InputError>; }
pub struct InputAck { pub first: InputSeq, pub applied: Vec<Tick> }              // Deserialize: ticks in order
enum Landing { Expected, Applied }                                               // host/src/client/sent_inputs
pub struct InputMessageRefused { pub player_slot: PlayerSlot, pub next_tick: Tick,
                                 #[serde(deserialize_with = "LogLine::json")] pub error: InputError }
```
Invariant: every logged input applies, as `admits` refuses a stamp past the lead; `Applied`, `Landing::Never` and
the event `InputNeverApplied` go. `InputError` derives `Serialize, Deserialize` as `JoinError` does.

#### Networking. Wire: `net-bytes`, `net-core`, `net-payload`, `net-emulator`, `net-packets`

```rust
// network/net-bytes/src/var_int/mod.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VarInt(u64);
pub struct VarIntRange;                                   // the one error: a value past 2^62 - 1
impl From<u32> for VarInt { .. }
impl TryFrom<u64> for VarInt { type Error = VarIntRange; .. }
impl TryFrom<usize> for VarInt { type Error = VarIntRange; .. }
impl VarInt { pub const MAX: Self; pub const fn get(self) -> u64; pub const fn encoded_len(self) -> usize; }
// network/net-bytes/src/writer/mod.rs
pub trait WriteInteger { fn write_varint(&mut self, value: VarInt); /* write_u8/u16/u32 kept; write_u64 goes */ }
```
A `VarInt` holds a value its encoding has room for; the conversion is the one check, in every build, so
`write_varint` cannot write a tag over a value's top bits.

```rust
// network/net-bytes/src/byte_arena/mod.rs
enum Current { Empty, Chunk(BytesMut), Oversize { view: BytesMut, chunk: Option<BytesMut> } }
pub struct ByteArena { current: Current, spares: Vec<BytesMut>, chunk_len: usize, max_spares: usize, allocations: u64 }
```
`Current` replaces `current: BytesMut` + `chunked: bool`: an oversize view grows in its own allocation while the
chunk it interrupted waits in `chunk`, and "no chunk yet" is `Empty` alone. `ByteArena::with_capacity`,
`into_written`, `Writer::with_capacity`, `Writer::into_bytes`, `Reader::read_u64` go (bench needs move behind
`internals`).

```rust
// network/net-core/src/net_tick.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct NetTick(u32);                                   // field private; no Deref, no From<u32>
impl NetTick { pub const fn new(tick: u32) -> Self; pub const fn get(self) -> u32; pub const fn offset(self, by: i32) -> Self; }
impl Add<u32> for NetTick; impl Sub<u32> for NetTick; impl AddAssign<u32> for NetTick; impl SubAssign<u32> for NetTick;
impl Sub for NetTick { type Output = i32; }                // all saturating, as today
// network/net-core/src/instant.rs
impl Instant { pub const fn from_millis(millis: u64) -> Self; }     // replaces six copies of the tests' `at`
```

```rust
// network/net-emulator/src/wire_clock.rs                          replaces wire: TimeSource + origin + driven_now
#[derive(Debug, Clone, Copy)]
pub(crate) enum WireClock { Os(OsInstant), Driven(Instant) }
impl WireClock {
    pub(crate) fn new(source: TimeSource) -> Self;
    pub(crate) fn now(&self) -> Instant;
    pub(crate) fn set(&mut self, now: Instant);            // panics on `Os`: the one misuse, checked by the type
}
// network/net-emulator/src/probability.rs
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probability(Num);
impl Probability { pub const NEVER: Self; pub fn new(value: Num) -> Self; /* asserts 0 <= value <= 1 in every build */ }
// network/net-emulator/src/link_model.rs: loss, duplication, reorder fields become `Probability`; fields private,
// the `with_*` builders the one way in.
// network/net-emulator/src/link_conditioner.rs
pub enum Admitted { Dropped, Queued, Duplicated }
pub struct LinkConditioner<P> { run: LinkModelRun, in_flight: ReadyBuffer<Instant, P> }
impl<P: Clone> LinkConditioner<P> {
    pub fn condition(&mut self, model: &LinkModel, packet: P, bytes: usize, now: Instant) -> Admitted;
    pub fn pop_due(&mut self, now: Instant) -> Option<P>;
}
// network/net-emulator/src/emulated_direction.rs
pub(crate) struct EmulatedDirection { queue: LinkConditioner<Bytes>, phases: Vec<Phase>, counts: DirectionCounts, base: LinkModel }
// network/net-emulator/src/duplex_model.rs
impl DuplexModel { pub fn with_seed(self, seed: Seed) -> Self; }    // each direction takes `seed.split()`
```
Wire time is `Instant` through the whole crate (`Phase.start: Instant`, `EmulatedNetwork::send(.., now: Instant)`).

```rust
// network/net-emulator/src/seed.rs                                the lowest crate of every stream a test run seeds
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
// network/net-packets/src/packet_session_setup.rs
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
// network/net-packets/src/path_state.rs
pub(crate) struct PathState { pub(crate) rtt: RttEstimator, pub(crate) reno: NewReno }
// network/net-packets/src/new_reno/mod.rs
impl NewReno {
    /// Set at the end of each `take_over`: the frame left a datagram of room unused.
    pub(crate) const fn set_app_limited(&mut self, app_limited: bool);
    /// One call for each acknowledged packet, as today; it reads the flag, and no longer the bytes in flight.
    pub(crate) fn on_acked(&mut self, bytes: usize, sent_at: Instant);
}
// network/net-packets/src/sent_packets/mod.rs
impl SentPackets {
    pub(crate) fn on_ack(&mut self, ack: Ack, now: Instant, path: &mut PathState, fates: &mut Vec<PayloadFate>) -> AckReport;
    /// Numbers from the oldest unsettled payload to `next`: a payload is sent only while this is under `WINDOW`.
    pub(crate) fn payload_span(&self, next: PacketNumber) -> u64;
    pub(crate) fn on_sent(&mut self, sent: Sent);          // Sent { number, bytes, at, token, counted: bool }: a path challenge is not counted
}
// network/net-packets/src/packet_session/mod.rs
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
// network/net-packets/src/endpoint_core/mod.rs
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
// network/net-packets/src/establish.rs
pub trait Establish {
    /// Ends every establishment in flight; none reports `Established` or `failed` after it. No default.
    fn abandon(&mut self, now: Instant, out: &mut Establishing);
    /* receive, poll, next_deadline, ended as today */
}
```

```rust
// network/net-packets/src/datagram_io.rs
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
// network/net-packets/src/emulated_wires.rs
pub struct EmulatedWires { ends: Vec<EmulatedIo>, by_peer: HashMap<SocketAddr, usize>, arena: ByteArena, handle: EmulatedWiresHandle, local: SocketAddr }
#[derive(Debug, Clone)]
pub struct EmulatedWiresHandle { added: Arc<Mutex<Vec<EmulatedIo>>>, signal: Arc<Signal> }
impl EmulatedWiresHandle { pub fn add(&self, wire: EmulatedIo); }   // queues the wire and wakes; `receive` takes the queue first
// network/net-socket/src/udp_io.rs
pub struct UdpIo { port: UdpPort, local: SocketAddr, reads: Reads, events: Events, joined: Vec<u8> }   // no mutex
```

```rust
// network/net-packets/src/endpoint_runtime/mod.rs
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

#### Networking. Establishment, socket, endpoint, port map: `net-udp`, `net-socket`, `net-endpoint`, `net-link`, `net-connection`, `net-port-map`

```rust
// network/net-udp/src/secure_establishment/mod.rs
/// The 1-RTT seal of a finished handshake; none unless it negotiated ChaCha20-Poly1305.
pub(crate) fn seal(tls: &Connection, keys: Keys) -> Option<RustlsSeal>;
// network/net-udp/src/secure_establishment/handshake_transport.rs
struct HandshakeTransport { id: [u8; ID_LEN], tls: Connection, received: [CryptoStream; 2], sent: [CryptoSend; 2], number: u16 }
impl HandshakeTransport {
    fn read(&mut self, space: Space, offset: u32, data: &[u8]) -> Result<bool, Alert>;      // false: nothing new
    fn write(&mut self, keys: Option<&Keys>, padding: Padding, out: &mut Vec<Bytes>) -> Option<KeyChange>;
    fn alert(&self) -> Bytes;                              // TLS's alert, else AlertDescription::InternalError
}
// network/net-udp/src/secure_establishment/server_side.rs
enum ServerPhase { Hello, Flight { datagrams: Vec<Bytes>, handshake: Keys, one_rtt: Keys, resend: ResendTimer } }
struct Pending { transport: HandshakeTransport, phase: ServerPhase, started: Instant, early: EarlyDatagrams, /* address, ids */ }
struct PendingHandshakes { by_client: BTreeMap<PendingKey, Pending>, by_id: BTreeMap<ConnectionId, PendingKey>, timers: BTreeSet<(Instant, PendingKey)> }
impl PendingHandshakes { fn insert(&mut self, key: PendingKey, pending: Pending); fn take(&mut self, key: PendingKey) -> Option<Pending>;
                         fn due(&mut self, now: Instant) -> Option<PendingKey>; fn drain(&mut self) -> impl Iterator<Item = Pending>; fn len(&self) -> usize; }
struct ResetBudget { second: Instant, sent: u32 }
pub(crate) struct ServerSide { admission: Admission, pending: PendingHandshakes, resets: ResetBudget, accepting: bool, /* config, secrets */ }
// network/net-udp/src/secure_establishment/client_side.rs
enum ClientPhase { Hello { token: Option<[u8; TOKEN_LEN]>, resend: ResendTimer }, Retried { token: [u8; TOKEN_LEN], resend: ResendTimer },
                   ServerHello, Handshake { keys: Keys } }
struct Attempt { transport: HandshakeTransport, phase: ClientPhase, started: Instant }
// network/net-udp/src/admission/mod.rs
pub(crate) struct Admission { setup: AdmissionSetup, addresses: Buckets, sites: Buckets,
                              holders: BTreeMap<ConnectionId, IpAddr>, counts: BTreeMap<AddressKey, u32> }
impl Admission {
    pub(crate) const fn new(setup: AdmissionSetup) -> Self;        // buckets count from Instant::ZERO
    pub(crate) fn admit(&mut self, ip: IpAddr, now: Instant) -> bool;
    pub(crate) fn hold(&mut self, id: ConnectionId, ip: IpAddr); pub(crate) fn release(&mut self, id: ConnectionId);
    pub(crate) fn holds(&self, id: ConnectionId) -> bool;
}
// network/net-udp/src/server_trust.rs
pub enum Trust { Pinned(PinnedKey), WebPki(ServerName<'static>) }  // parsed once, where the text enters
```
A phase holds what only it has, so `Flight` without keys, `Hello` with 1-RTT keys and `Retried` without a token
cannot be built, and the server's resend timer exists only while a flight does. `PendingHandshakes` is the one
writer of its three indexes. `Admission` is the one owner of who holds what; `ServerSide` no longer lends it its
counts through a closure. One `Arc<CryptoProvider>` is built by the identity or the trust and passed by reference.

```rust
// network/net-link/src/server.rs
#[derive(Component, Default, Debug, Reflect)]
pub struct Server;                                         // the app's marker; stays while no link exists
#[derive(Component, Debug, Reflect)]
#[relationship_target(relationship = LinkOf, linked_spawn)]
pub struct Links(Vec<Entity>);                             // Bevy removes it with the last link
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Reflect)]
#[relationship(relationship_target = Links)]
pub struct LinkOf { #[relationship] pub server: Entity }
// network/net-link/src/link_state.rs, network/net-connection/src/connection_state.rs
/// `on_insert` of each state of the set `S`: removes every other state of the set.
fn exclusive<S: Bundle>(world: DeferredWorld<'_>, context: HookContext);
// net-connection: ConnectionPlugin (every link: Linking -> Connecting, Linked -> Connected, Unlinked -> Disconnected,
//   Disconnect -> Disconnecting, and the `Last` system that unlinks a Disconnecting link of either side),
//   ClientPlugin (Connect), ServerPlugin (Start, Stop, despawn of a Disconnected ClientOf).
// network/net-endpoint/src/endpoint/mod.rs
enum Driver<Io: DatagramIo> { Frame(Pass<Io>), Thread(Worker) }
#[derive(Component, Debug)]
pub struct Endpoint<Io: DatagramIo> { runtime: Arc<EndpointRuntime<Io, Entity>>, driver: Option<Driver<Io>> }
impl<Io: DatagramIo> Endpoint<Io> { pub fn handle(&self) -> &Io::Handle; }
struct EndpointHost<'w, 's, 'a> { endpoint: Entity, client: bool, links: &'a mut Query<'w, 's, &'static mut Link>, commands: &'a mut Commands<'w, 's>, runtime: Weak<dyn ClosePacketSession> }
impl Host<Entity> for EndpointHost<'_, '_, '_> { .. }      // linked: spawns the LinkOf with RemoteId(PeerId::Session(key.id)); moved: writes RemoteAddress
// network/net-core/src/peer_id.rs: PeerId gains `Session(u64)`, the endpoint's never-reused id of a packet session.
```
`Driver::Frame` holds the pass while the frame runs it: on a driven clock for good, on the OS's until the first frame,
when `Endpoint::drive` moves it to its thread. `driver` is `None` only inside that move (`Option::take`, std's form of
a move out of a borrowed field), so "not yet driven" and "driven by the frame" are one state, and the pass has one
place to be. The markers stay the one state (11-net-stack/connection.md, One state per marker, in parallel for each
layer); what changes is who inserts them and one hook for their exclusion. `Server` no longer doubles as the
relationship target, so `LinkOf`'s hand-written `Relationship`, `set_risky` and `on_discard` go.

```rust
// network/net-port-map/src/port_mapper/mod.rs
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
// network/net-port-map/src/pcp_map/mod.rs
pub(crate) struct PcpReply { pub nonce: MapNonce, pub internal_port: u16, pub result: PcpResult }   // every result echoes its request
pub(crate) enum PcpResult { Granted(Granted), Refused(ResultCode), NatPmpOnly }
// network/net-port-map/src/control_schema/mod.rs
struct Action { name: String, inputs: Vec<String> }
pub(crate) struct ControlSchema(Vec<Action>);
// network/net-port-map/src/turn_wait.rs (was listening.rs): TurnWait watches SSDP's port and 224.0.0.1:5350, and reads at most one batch a wait.
```

#### Networking. Channels, transport, messages: `net-channels`, `net-transport`, `net-messages`

```rust
// network/net-channels/src/receive_budget.rs
/// Bytes the budget was charged for; only `ReceiveBudget` makes one, and a stored thing holds its own.
#[derive(Debug)]
pub(crate) struct Charge(usize);
impl ReceiveBudget {
    pub(crate) fn reserve(&mut self, reservation: Reservation, bytes: usize) -> Option<Charge>;
    pub(crate) fn release(&mut self, charge: Charge);
    /// One slot of a `BTreeMap<K, V>` with its share of the nodes: the one formula for `GapStore` and the partials.
    pub(crate) const fn slot<K, V>() -> usize;
}
// network/net-channels/src/fragment_receiver/mod.rs
pub(crate) enum Completed { Slice(Bytes), Owned(Bytes) }          // only a `Slice` pins a packet's chunk, so only it is copied past a packet
pub(crate) enum FragmentOutcome { Pending, Complete { tick: NetTick, message: Completed, charge: Charge }, OverBudget }
pub enum ReceiveError { /* as today */ InvalidFragmentCount { fragments: u32 } }   // a count under 2: no honest sender splits into one
enum PartialExpiry { Never, Since(Instant) }                       // kept while now.saturating_duration_since(received) < DISCARD_AFTER
// network/net-channels/src/gap_store.rs
impl GapStore<ChannelMessage> { pub(crate) fn insert(&mut self, entry: ChannelMessage, charge: Charge); }   // takes a charge, never a budget
```
A completion or a stored entry without a `Charge` cannot be built, so no caller assumes a callee charged.

```rust
// network/net-channels/src/channels/mod.rs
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
// network/net-channels/src/channels/send_side.rs
pub(crate) struct Heartbeat { interval: Duration, last_sent: Option<Instant> }
pub(crate) struct SendSide { staged: Vec<StagedMessage>, senders: ChannelSlots<ChannelSender>, candidate_order: CandidateOrder, packet_builder: PacketBuilder,
                             sent: UnsettledPackets, tick_encoder: TickEncoder, heartbeat: Heartbeat, refused: Option<SendRefusal>,
                             queued: usize }               // running total: the staged bytes and each `QueuedMessage::cost`
impl SendSide { fn settle(&mut self, fates: impl Iterator<Item = PayloadFate>);
                fn flush(&mut self, queues: &mut PacketSessionQueues, gate: SendGate, at: TickInstant, now: Instant); }
// network/net-channels/src/channels/receive_side.rs
struct ParsedPart { channel: NetId, part: Part, needed: usize }    // Part: a whole message or a fragment, a slice of the packet
pub(crate) struct ReceiveSide { receivers: ChannelSlots<ChannelReceiver>, tick_decoder: TickDecoder, budget: ReceiveBudget,
                                parsed: Vec<ParsedPart> }  // scratch, cleared a packet
impl ReceiveSide {
    /// Parses `packet` into `parsed`, sums what it would hold, then stores all of it or none.
    fn read_packet(&mut self, kind: PayloadKind, packet: Bytes) -> Result<PacketOutcome, ReceiveError>;
}
// network/net-channels/src/queued_message.rs
impl QueuedMessage { /// Its bytes and its entry: what both budgets count.
                     pub(crate) const fn cost(&self) -> usize; }
// network/net-channels/src/wire.rs: SEND_WINDOW, LONG_TICK_MARK, SHORT_TICK_WINDOW, below the send and the receive modules.
```
`staged_len`, `send_mut`, `fragment_len`, `send_gate`, `set_send_gate` go. `staged` stays (11-net-stack/transport.md,
A link's `Channels` queue its sends in a `Vec`, in the `Transport` component): it is where a message waits whole, in
call order, until the flush knows the packet's room, so the fragment size is computed in `SendSide::flush` from the
`max_payload` read there, and a part past it is refused by an `assert!` in every build.

```rust
// network/net-transport/src/transport/mod.rs
#[derive(Component, Debug)]
pub struct Transport { channels: Channels, check: Option<ProtocolCheck> }      // private fields, no Deref
impl Transport {
    pub fn send<C: Channel>(&mut self, registry: &ChannelRegistry, bytes: Bytes, priority: f32);
    pub fn send_on(&mut self, channel: NetId, bytes: Bytes, priority: f32);   // Replicon's ids
    pub fn receiver_mut(&mut self, channel: NetId) -> Option<&mut ChannelReceiver>;
    pub fn refused(&self) -> Option<SendRefusal>;
    pub(crate) const fn gate(&self) -> SendGate;           // Waiting -> Only(ProtocolChannel::ID); Passed | None -> Open
}
// network/net-core/src/type_mapper.rs
pub struct Registered<K, V> { pub type_id: K, pub name: &'static str, pub value: V }
pub struct TypeMapper<K: RegisteredType, V> { entries: Vec<Registered<K, V>>, ids: HashMap<K, NetId> }
impl<K: RegisteredType, V> TypeMapper<K, V> {
    pub fn add<T: 'static>(&mut self, value: V) -> NetId;
    pub fn id<T: 'static>(&self) -> Option<NetId>;
    pub fn get(&self, id: NetId) -> &Registered<K, V>;     // panics on an id that is not the registry's
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (NetId, &Registered<K, V>)>;
}
// network/net-transport/src/channel_registry/mod.rs
pub struct ChannelRegistry { channels: TypeMapper<ChannelTypeId, RegisteredChannel>, seal: RegistrySeal }
impl ChannelRegistry { /// receive_budget + Σ ordered (max_message_len + fragment_len + slot): what a peer can make a link hold;
                       /// asserted against `HELD_MAX` at the seal.
                       pub fn held_max(&self) -> usize; }
```
The one record of the protocol check is `Transport.check`; the gate is derived from it at each flush.

```rust
// network/net-messages/src/message_registry/mod.rs
pub enum Delivery { Buffered, Triggered }                  // a message or an event: a property of the type
struct MessageCodec<M> { write: fn(&M, &mut Writer, &SendMapView<'_>), read: fn(&mut Reader, &ReceiveMapView<'_, '_, '_>) -> Result<M, MessageError> }
pub(crate) struct ErasedCodec { codec: Box<dyn Any + Send + Sync>, maps_entities: bool }
struct RegisteredMessage { delivery: Delivery, codec: ErasedCodec, directions: LinkDirections, receive: ReceiveFns }
pub struct MessageRegistry { messages: TypeMapper<MessageTypeId, RegisteredMessage>, seal: RegistrySeal }     // no Clone
// network/net-messages/src/message_sender.rs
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
// network/net-messages/src/link_entities.rs
#[derive(Component, Debug, Default)]
pub struct LinkEntities(RemoteEntityMap);                  // private; insert and the two views are its methods
// network/net-messages/src/receive_map_view.rs
pub enum ReceiveMapView<'a, 'w, 's> { Trusted { .. }, Checked { link: Entity, replicated: &'a Query<'w, 's, (), With<Replicated>> } }
```
`MessageReceiver<M>` stays a component, and `add_direction` makes it a required component of the receiving side as it
makes nothing of the sending side: a link spawns with every receiver it will hold. A caller that holds the world and
no system runs one that takes the param, through `run_system_cached_with`, as the stack's observers do
(`network/net-replication/src/replication_target.rs:128`); an observer takes the param as a system does.
`EventSender`, `QueuedSender`, `SendQueue`, `MultiMessageSender` (it becomes `MessageSender`), `LinkMessages`,
`EntityCheck`, `WireEntity`, `ErasedSerializeFns`, `TypedSerializeFns`, `receive_component_ids` and its `Arc` go.

#### Networking. Replication: `net-replication`, `net-despawns`

```rust
// network/net-replication/src/any_replicated.rs
/// Every replicated entity, a disabled one among them: the filter of each query the crate runs over them.
pub(crate) type AnyReplicated = (With<Replicated>, Allow<Disabled>);
// network/net-replication/src/to_senders.rs                       replaces detached_bit.rs and its three observers
/// On every replicated entity, a required component of `Replicated`: visible to a link exactly while the link
/// holds its `ReplicationSender`.
#[derive(Component, Default)]
#[component(immutable)]
struct ToSenders;
// network/net-replication/src/replication_sender.rs
#[derive(Component, Debug, Default)]
#[component(immutable)]                                    // `VisibilityFilter::ClientComponent` asks for it; a unit has nothing to mutate
pub struct ReplicationSender;
impl VisibilityFilter for ToSenders {
    type ClientComponent = ReplicationSender; type Scope = Entity;
    const LIFETIME: ScopeLifetime = ScopeLifetime::WhileVisible;
    fn is_visible(&self, _link: Entity, sender: Option<&ReplicationSender>) -> bool;
}
// network/net-replication/src/component_scope.rs                  the one place a Replicon scope is built from a component set
pub struct ComponentScope(/* Replicon's scope of the listed components */);
impl ComponentScope { pub fn of<B: Bundle>(world: &mut World) -> Self; }
/// The scopes the stack's own plugins take of Replicon's 32; a test of the built server pins it.
pub const STACK_FILTER_SCOPES: usize = 3;                  // Replicate, PredictionTarget, ToSenders; each opt-in plugin adds its own
// network/net-replication/src/confirmed_tick_map/mod.rs
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmedTickFaults { pub invalid_userdata: u64, pub unmapped_confirms: u64 }   // what the map's observers count
// network/net-replication/src/receive_faults.rs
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
// network/net-replication/src/delayed_despawn.rs
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayedDespawn { tick: NetTick, message_tick: RepliconTick }
impl DelayedDespawn { /// A `ConfirmHistory` newer than the despawn's own message: the server showed the entity again.
                      pub fn is_revoked_by(&self, confirmed: &ConfirmHistory) -> bool; }
// network/net-replication/src/pre_spawned_receiver.rs
impl PreSpawnedReceiver { pub(crate) fn expire_all(&mut self, commands: &mut Commands<'_, '_>); }
// network/net-replication/src/deferred_entity_commands/mod.rs
impl DeferredEntityCommands { /// The last op of each component on each entity wins; earlier ones are dropped unapplied.
                              pub fn apply_to(&mut self, world: &mut World); }
// network/net-replication/src/rule_installs.rs                    the pair three registries hold today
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

#### Networking. Time and sync: `net-timeline`, `net-sync`

```rust
// network/net-sync/src/sync_setup.rs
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
// network/net-sync/src/sync_controller.rs                         replaces sync_hysteresis.rs, timeline_sync.rs, sync_sample.rs
#[derive(Debug)]
pub struct SyncController { consecutive_errors: u8, previous_error_sign: bool, relative_speed: f32, is_synced: bool }
impl SyncController {
    /// The first sample after a reset resyncs; `error` is now − objective.
    pub fn correct(&mut self, setup: &SyncSetup, deficit: Deficit, error: TickSpan) -> SyncAdjustment;
    pub const fn relative_speed(&self) -> f32; pub const fn is_synced(&self) -> bool; pub fn reset(&mut self);
}
// network/net-sync/src/remote_timeline.rs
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
// network/net-sync/src/local_timeline_sync/mod.rs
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

#### Networking. Interpolation: `net-interpolation`, `net-frame-interpolation`

```rust
// network/net-interpolation/src/interpolation_setup.rs
#[derive(Resource, Clone, Copy, Debug, Reflect)]
pub struct InterpolationSetup { min_delay: Duration, send_interval_ratio: f32, sync: SyncSetup }
impl InterpolationSetup {
    /// Panics unless `send_interval_ratio` is finite and not negative. The default ratio is 2.0.
    pub fn new(min_delay: Duration, send_interval_ratio: f32, sync: SyncSetup) -> Self;
    /// `max(max(send_interval, one tick) * ratio, min_delay)`, in ticks.
    pub(crate) fn delay(&self, send_interval: Duration, rate: TickRate) -> TickSpan;
}
// network/net-interpolation/src/interpolation_timeline/mod.rs
#[derive(Resource, Debug)]
pub struct InterpolationTimeline { now: TickInstant, remote_send_interval: Option<Duration>, controller: SyncController }
// objective = remote.newest_data(estimate, rate) − (setup.delay(interval, rate) + setup.sync.jitter_margin_span(jitter, rate));
// no objective, and no sync, while `remote_send_interval` is `None`.
// network/net-interpolation/src/interpolation_rule.rs
pub struct InterpolationRule<S> { work: RuleWork<S>, priority: Option<usize> }
enum RuleWork<S> { Apply(InterpolationFn<S>), HistoryOnly, Disabled }
impl<S> InterpolationRule<S> {
    pub fn with<M>(f: impl IntoLerpFn<S, M>) -> Self; pub fn with_cx<M>(f: impl IntoCxLerpFn<S, M>) -> Self;
    pub fn linear() -> Self where S: Component + Ease + Clone;
    pub const fn history_only() -> Self; pub const fn disabled() -> Self; pub const fn priority(self, priority: usize) -> Self;
}
// network/net-interpolation/src/interpolation_fn.rs
pub struct InterpolationFn<S> { erased: Box<dyn Any + Send + Sync>, shape: PhantomData<fn(S)> }   // no Clone
// network/net-interpolation/src/member_mode.rs
pub(crate) struct HistoryFns { replication: ReplicationKind, install_history: fn(&mut App), register_markers: fn(&mut App) }
// network/net-frame-interpolation/src/archetype_set.rs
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
// network/net-frame-interpolation/src/frame_source.rs
pub struct FrameSource { samples: Box<dyn Any + Send + Sync>, component_id: ComponentId }        // no Clone
```
Each crate keeps its own rule type, registry, resolution and systems (layering.md refuses one registry); what
they share is these four pieces and `RuleInstalls`. Both resolutions are a method of the holders
(`InterpolationHolders::refresh`, `FrameHolders::refresh`). `InterpolationFns`, `InterpolationPipeline`,
`InterpolationState`, `MemberHistoryFns` and `ConfirmedHistoryFns` (one record, `HistoryFns`) go.

#### Networking. Prediction: `net-prediction` (and `Rollback` in `net-timeline`)

```rust
// network/net-timeline/src/rollback.rs
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rollback { to: NetTick }                        // field private
impl Rollback {
    /// `None` when `to` is after `now` or more than `max_ticks` before it.
    pub fn within(to: NetTick, now: NetTick, max_ticks: u16) -> Option<Self>;
    pub const fn tick(&self) -> NetTick;
}
// network/net-prediction/src/rollback_check.rs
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
// network/net-prediction/src/rollback_check_state.rs
#[derive(Resource, Debug, Default)]
pub struct RollbackCheckState { last_processed: Option<NetTick>, forced: Option<(NetTick, RollbackKind)> }   // what outlives the frame, nothing else
// network/net-prediction/src/replay_spawns.rs
#[derive(Resource, Debug, Default)]
pub(crate) struct ReplaySpawns { despawn: Vec<(NetTick, Entity)>, protected: Vec<(NetTick, Entity)> }       // both shift with the local timeline
// network/net-prediction/src/locally_predicted.rs
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocallyPredicted {
    /// Spawned by the simulation: a rollback to before its tick despawns it, and the replay spawns it again.
    /// Panics when added outside `FixedMain`, as a receiver's pre-spawn does.
    Replayed,
    /// A one-off spawn: rollbacks leave it alone for this many ticks.
    Protected { ticks: u8 },
}
// network/net-prediction/src/prediction_registry/mod.rs
struct PredictionFns { correction: Correction, mismatch: Box<dyn Any + Send + Sync> }
enum Correction { None, Custom, Stack(Box<dyn Any + Send + Sync>) }                // no Clone on the three
// network/net-prediction/src/prediction_history/mod.rs: clear, clear_until_tick, add_state, add, shift, clear_after_tick become
// pub(crate); `get` is renamed `get_at_or_before`; `update` cuts the front of each history it grows, and
// `prune_predicted` goes; `restore` (today's `prepare_rollback<C>`) lives here.
// network/net-prediction/src/tick_period_history/mod.rs
impl TickPeriodHistory { /// The period tick ran with, or `fallback` for a tick before the first recorded: the one fallback of rewind and replay.
                         pub(crate) fn period_or(&self, tick: NetTick, fallback: Duration) -> Duration; }
```
A rollback exists only inside its window, so the replay asserts `rollback.tick() <= now` and no caller can shift
the timeline forward or replay without bound. The check's decision is a function of nine plain values, tested as a
table on no app; the three stage systems gather `CheckInputs` and apply the `Decision`. `RollbackScan`'s ten fields,
`RollbackCheckState.rollback_kind` and `forced_rollback_tick` / `forced_rollback_kind` go. A component predicted on
a server-held entity seeds `Removed` in both histories at its `Add`, so absence is a state the scan compares and
the restore applies.

#### Networking. Session glue: `net` (with the `host` types it moves or changes, in `session/host`)

```rust
// network/net/src/sim_server/seat.rs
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
// network/net/src/sim_server/server_session.rs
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
// network/net/src/sim_server/admission.rs                          replaces Door::take_joins, Lobby::take_joins, ReplayDoor::take_joins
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
// session/host/src/match_clock.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MatchClock { start: NetTick, first: Tick }
pub struct MatchClockRange;                                // `first + u32::MAX` does not fit a `Tick`
impl MatchClock { pub fn new(start: NetTick, first: Tick) -> Result<Self, MatchClockRange>;
                  /// The clock whose next sim tick is `next` at the local timeline's tick: the one rebuild of begin, restore and load.
                  pub fn rebase(now: NetTick, next: Tick) -> Self; }
impl<'de> Deserialize<'de> for MatchClock { /* through `new` */ }
// session/host/src/messages/offer.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionOffer { pub terms: SessionTerms, pub times: SessionTimes, pub challenge: ConnectChallenge }
// network/net/src/sim_server/offering.rs
pub(crate) struct Offering { offer: SessionOffer, clock: /* as today */, entropy: /* as today */, verifier: /* as today */ }
// offer(link): self.offer.challenge = challenge; sender.send::<SessionOffer, MatchChannel>(&self.offer, [link]);
// network/net/src/local_pace.rs
/// The frame's bound at `rate`: `FRAME_MOST` ticks. The one source of `Time<Virtual>::max_delta`, on the server and the client.
pub(crate) fn frame_most(rate: TickRate) -> Duration;
// network/net/src/sim_server/data_filter/mod.rs
#[derive(Resource)]
struct FilterKinds(Vec<FilterKind>);                       // the filtered kinds, for the four observers that follow an entity's owner and team
struct FilterKind { filter: ComponentId, settle: fn(&mut EntityWorldMut<'_>, &Visibility) }
impl<K: FilteredKind> DataFilter<K> { /// Writes the filter its entity's owner and team give now, unless it holds that one.
                                      fn settle(entity: &mut EntityWorldMut<'_>, visibility: &Visibility); }   // DataFilter<K>: PartialEq
// network/net/src/sim_client/pending_orders.rs
pub struct PendingOrders { queue: VecDeque<Pending>, max: usize }   // `max`: what the server takes in a second, `terms.inputs.max_per_tick` × the
                                                                    // rate, set by `JoinState::start`; a push past it drops the oldest and logs once
#[derive(SystemParam)]
pub(crate) struct OrderSend<'w> { /* the seven resources `send_orders` reads */ }
// network/net/src/local/local_server/mod.rs
impl LocalServer { /// The server's app and its link, unstarted: a test updates the app itself on a driven time source.
                   pub fn app(setup: LocalServerSetup) -> Result<(App, LocalLink), LocalServerError>;
                   pub fn start(setup: LocalServerSetup) -> Result<Self, LocalServerError>; }   // `app`, then the thread
```
`MatchClock` is the one source of the sim tick on both ends: the server's `run_sim_tick` writes `SimTick` from it,
as the client does, and the `debug_assert_eq!` that held two sources together goes. A replay's end is
`ReplayMatch.ended`, which pauses `Time<Virtual>` once where `Paced::apply` reads it.

#### Networking. Facade and test support: `net-stack`, `net-stepper`, `test/net-harness`, each crate's `fixtures`

```rust
// network/net-stepper/src/layer.rs                                replaces the `Stack` trait and its seven delegating implementations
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
// network/net-stack/src/fixtures/full_stack/mod.rs
pub struct FullStack;                                      // `Layer` over `layers::shared/client/server`, with `SyncPace::Production`
```
A stack is a flat ordered list, so no layer runs twice, no `is_plugin_added` guard or `insert_if_new` is needed,
and the order a test runs its plugins in is the order written. `client_link`, `server_link`, the stepper's
observer and its clone of the stack go.

```rust
// network/net-stepper/src/stepper/mod.rs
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
// test/net-harness/src/in_process_match/mod.rs
impl InProcessMatch { pub fn of_mode(setup: InProcessSetup, packages: Arc<ModePackages>) -> Self; }
// test/net-harness/src/in_process_match/in_process_setup.rs
pub struct InProcessSetup { bots: Vec<OrderScript>, takeover: Vec<OrderScript>, visibility: HostVisibility, /* as today */ }   // parsed by the setters
// network/net-stack/src/scenario/faults.rs
pub(crate) struct Faults { /* as today */ mtu: Option<usize>, drift_ppm: Option<i32>, stall: Option<Outage> }
impl Faults { pub(crate) fn from_seed(seed: Seed) -> Self; }
// network/net-stack/src/scenario/tests.rs
/// The seed's report: its failures, or its panic's text, with its faults and the line that replays it.
fn broken_seed(seed: u64) -> Option<String>;               // catch_unwind around `Scenario::swarm(seed).run()`
```

#### The client's view

##### Grid clips (R6)
`apps/client/src/view/minimap/mod.rs`, `apps/client/src/view/ground_heights.rs`
```rust
impl Frame {
    /// The part of the segment `from`..`to` within a grid of `side` cells, as its two end cells; none when it misses.
    fn clip(self, side: usize, from: Vec2, to: Vec2) -> Option<[[usize; 2]; 2]>;
}
/// Bresenham between two cells of the grid: at most `2 * side` steps.
fn line(texels: &mut [u8], side: usize, from: [usize; 2], to: [usize; 2], color: [u8; 3]);

impl GroundHeights {
    /// Where the ray meets the ground; none for a ray that does not fall. At most `columns + rows + 4` cells.
    pub(crate) fn hit(&self, origin: Vec3, direction: Vec3) -> Option<Vec3>;
}
```
`Frame::clip` is the one conversion of a ground segment to cells: Liang-Barsky on the grid's rectangle in floats, then
`cell_of`; `cells_at` and every `i64` cell go. `line` takes cells of the grid, so its bound is a fact of its types, and
a `debug_assert!` counts the steps. `hit` walks the grid's cells and the eight strips and corners past its edges, each
strip and corner one plane, as a point off the grid takes its nearest sample's height: a ray is monotone in `x` and
`z`, so it crosses at most `columns + rows + 4` of them, asserted in every build.

##### LookScenes (R3 R7)
`apps/client/src/view/unit_looks/look_scenes.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)] pub(crate) struct SceneId(u16);
/// A name's place in its scene's list, below `NodeMask::MOST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(crate) struct NodeAt(u8);
#[derive(Debug)] struct LookScene { path: AssetPath<'static>, names: Vec<Box<str>> }
#[derive(Resource, Debug, Default)] pub(crate) struct LookScenes { scenes: Vec<LookScene>, by_path: HashMap<AssetPath<'static>, SceneId> }

impl LookScenes {
    pub(super) fn scene(&mut self, path: AssetPath<'static>) -> SceneId;
    /// The place of `name` in the scene's list, added when new; none, logged, past `NodeMask::MOST` names.
    pub(super) fn node(&mut self, scene: SceneId, name: &str) -> Option<NodeAt>;
    pub(super) fn mask(&mut self, scene: SceneId, names: &[String]) -> NodeMask;
    pub(crate) fn path(&self, scene: SceneId) -> &AssetPath<'static>;
    pub(crate) fn names(&self, scene: SceneId) -> &[Box<str>];
    pub(crate) fn place(&self, scene: SceneId, name: &str) -> Option<NodeAt>;
}
```
Each model file the looks draw, once, with every node name any state, upgrade, round, barrel, flash, bone or turret
of any look names in it. A name's place never moves: the list only grows, and only through the `pub(super)` methods,
which `LookModel::all` alone calls, in the two `Startup` systems `load_looks` and `place_objects`, chained. `NodeAt`
fits the 256 bits of `NodeMask`; `place` is a linear search of at most 256 names, used once a node as a model is
dressed.

##### LookModel, LookNodes, StateBarrels (R3 R7)
`apps/client/src/view/unit_looks/look_model.rs`
```rust
#[derive(Debug, Clone, PartialEq)] pub(crate) struct LookModel {
    pub(crate) scene: SceneId,
    pub(crate) scale: f32,
    hide: NodeMask,
    /// The node it stands at, of the scene of the first model of its list.
    pub(crate) bone: Option<NodeAt>,
    turret: TurretAt,
    upgrades: Box<[ModelUpgrade]>,
    rounds: Box<[ClipNodes]>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub(crate) struct TurretAt { pub(crate) angle: Option<NodeAt>, pub(crate) pitch: Option<NodeAt> }
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)] pub(crate) struct LookNodes { pub(crate) scene: SceneId, pub(crate) hide: NodeMask, pub(crate) turret: TurretAt }
#[derive(Debug, Clone, PartialEq, Eq)] pub(crate) struct StateBarrels { pub(crate) slot: u8, pub(crate) model: u8, pub(crate) barrels: Box<[BarrelAt]> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(crate) struct BarrelAt { pub(crate) bone: Option<NodeAt>, pub(crate) flash: Option<FlashAt> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(crate) struct FlashAt { pub(crate) node: NodeAt, pub(crate) time: Duration }
/// In `look_states/mod.rs`: a slot's barrels of the state shown, and the spawned model whose nodes they name.
pub(crate) struct SlotBarrels<'l> { pub(crate) barrels: &'l [BarrelAt], pub(crate) model: Option<Entity> }
pub(crate) struct ModelSpawn<'a> {
    pub(crate) scenes: &'a LookScenes, pub(crate) loaded: &'a mut ModelScenes, pub(crate) assets: &'a AssetServer,
}

impl LookModel {
    pub(crate) fn all(source: ModelSource<'_>, models: &[ClientModel], scenes: &mut LookScenes) -> Vec<Self>;
    pub(crate) fn bundle(&self, spawn: &mut ModelSpawn<'_>, paint: Paint) -> impl Bundle;
    pub(crate) fn held_nodes(&self, held: u64, lacks: &[u16]) -> LookNodes;
    /// Whether `other` is the same spawned model: its scene, scale, bone and turret places.
    pub(crate) fn same_model(&self, other: &Self) -> bool;
}
impl StateBarrels {
    fn all(bones: &[FireBone], models: &[LookModel], scenes: &mut LookScenes) -> Box<[Self]>;
}
```
A model of a state by places in its scene's names; no `Arc` and no string. `StateModels::fire_bones` becomes
`barrels: Box<[StateBarrels]>`, each barrel's names placed in the scene of `models[model]`. `same_model` replaces
`same_scene` and compares the turret places too, so what `dress` finds for a model holds for the model's life.
`ModelUpgrade`, `ClipNodes`, `ModelSource`, `TurretNames` are unchanged; `NodeNames` goes.

##### Dressed, NamedNodes, AtBone, TurretNodes (R3 R5 R7)
`apps/client/src/view/unit_models/dressed.rs`, `apps/client/src/view/unit_models/at_bone.rs`,
`apps/client/src/view/unit_models/turret_nodes.rs`
```rust
#[derive(Component, Debug, Clone, PartialEq, Eq)] #[require(ClipHidden)] pub(crate) struct Dressed {
    pub(crate) hidden: Vec<Entity>,
    pub(crate) pivots: Option<ModelPivots>,
    nodes: NamedNodes,
    hides: NodeMask,
}
/// The spawned nodes of each name of the model's scene: `nodes[starts[at]..starts[at + 1]]` for the name at `at`.
#[derive(Debug, Clone, PartialEq, Eq)] struct NamedNodes { nodes: Vec<Entity>, starts: Vec<u32> }
#[derive(Component, Debug, Clone, Copy, PartialEq)] pub(crate) struct AtBone { host: Entity, bone: NodeAt, scale: f32, node: BoneNode }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] enum BoneNode { Waiting, At(Entity), Missing }
/// On the model whose scene holds the nodes, not on its drawing's root.
#[derive(Component, Debug, Clone, Copy, PartialEq)] pub(crate) struct TurretNodes { angle: Option<TurretNode>, pitch: Option<TurretNode> }

impl Dressed { pub(crate) fn nodes_at(&self, at: NodeAt) -> &[Entity]; }
impl NamedNodes {
    fn of(names: usize, placed: &mut [(NodeAt, Entity)]) -> Self;
    fn at(&self, at: NodeAt) -> &[Entity];
    fn of_mask(&self, mask: NodeMask) -> impl Iterator<Item = Entity> + '_;
}
impl AtBone { pub(crate) fn new(host: Entity, bone: NodeAt, scale: f32) -> Self; }
impl UnitModelsPlugin {
    fn dress(ready: On<'_, '_, WorldInstanceReady>, models: Query<'_, '_, (&LookNodes, &Paint, Option<&Replaces>)>,
        (scenes, colors): (Res<'_, LookScenes>, Res<'_, MatchColors>),
        (children, names, tags): (Query<'_, '_, &Children>, Query<'_, '_, &Name>, Query<'_, '_, &mut MeshTag>),
        transforms: Query<'_, '_, &Transform>, commands: Commands<'_, '_>);
    fn redress(models: Query<'_, '_, (&LookNodes, &mut Dressed), Changed<LookNodes>>,
        visibilities: Query<'_, '_, &mut Visibility>);
    fn turn_turrets(models: Query<'_, '_, (&ChildOf, &mut TurretNodes)>, roots: Query<'_, '_, &DrawingOf>,
        aims: Query<'_, '_, &TurretAim, Allow<Unpredicted>>, nodes: Query<'_, '_, &mut Transform>);
}
```
`Dressed.nodes` is written once, by `dress`, in its one walk of the spawned scene; `starts` holds one more entry than
the scene's names at that time, and a place past it reads as no node. `redress` flips the `Visibility` of the nodes of
`hides.changed(look_nodes.hide)` in place: no command, no walk, no allocation. `Redress`, `NamedNodes::names`,
`NamedNodes::reads` and `Dressing`'s name compares go. `AtBone` finds its node as `Dressed::nodes_at(bone).first()`
of its host; a kept model keeps its `AtBone` while its host is kept. `TurretNodes` despawns with its model, so no
root names a node that is gone. `ModelPivots`, `PivotMeshes`, `TurretNode` are unchanged; `ModelTree` keeps `pivots`.

##### The effects' resources (R2 R4 R9)
`apps/client/src/view/effects/mod.rs`, `apps/client/src/view/effects/effect_plays/mod.rs`,
`apps/client/src/view/effects/drawing_follows.rs`, `apps/client/src/view/effects/death_plays.rs`,
`apps/client/src/view/effects/effect_steps.rs`
```rust
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)] pub(crate) enum EffectSystems { Load, Play }      // Play: run_if(resource_exists::<EffectBook>)

#[derive(Resource, Debug, Default)] pub(crate) struct EffectPlays { types: Vec<Option<TypePlays>>, actions: Vec<Option<ActionPlays>>, track_textures: Vec<PackagePath> }
#[derive(Debug, Clone, Default, PartialEq)] pub(crate) struct TypePlays {
    pub(crate) death: Option<DeathPlays>, pub(crate) fall: Option<FallPlay>, pub(crate) tread: Option<TreadPlay>,
    pub(crate) chassis: Option<ChassisPlay>, pub(crate) end: Option<ListId>, pub(crate) trail: Option<SystemId>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)] pub(crate) struct ActionPlays { pub(crate) fire: Option<ListId>, pub(crate) hit: Option<ListId>, pub(crate) fire_sound: Option<SoundId> }
impl EffectPlays {
    pub(crate) fn of(sources: PlaySources<'_>) -> Self;
    pub(crate) fn of_type(&self, unit_type: UnitType) -> Option<&TypePlays>;
    pub(crate) fn of_action(&self, action: ActionId) -> Option<ActionPlays>;
    pub(crate) fn deaths_mut(&mut self) -> impl Iterator<Item = (UnitType, &mut DeathPlays)>;
    pub(crate) fn track_textures(&self) -> &[PackagePath];
}

/// The systems that follow a drawing: each projectile's trail, and each system an effect started on its object.
#[derive(Resource, Debug, Default)] pub(crate) struct DrawingFollows { flights: Vec<Flight>, followers: Vec<Follower> }
#[derive(Debug)] struct Flight { root: Entity, unit_type: UnitType, trail: Option<SystemKey>, at: Affine3A }
#[derive(Debug)] struct Follower { system: SystemKey, root: Entity }
#[derive(Resource, Debug, Default)] pub(crate) struct DeathsUnderWay(Vec<DeathUnderWay>);
#[derive(Resource, Debug)] pub(crate) struct EffectSteps { owed: StepClock, physics: WreckGround }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(crate) enum Placed { Moved, Gone }
impl ParticleRun { pub(crate) fn place(&mut self, key: SystemKey, placement: Affine3A) -> Placed; }
```
`MatchEffects` goes. `EffectBook`, `ParticleRun`, `WreckRun`, `FallRun`, `TreadRun`, `ChassisRun` and `TrackRun`
each derive `Resource` and are inserted by `EffectsPlugin::load` together or not at all; every system that reads one
is in `EffectSystems::Play`, so none takes an `Option`. A root in a run's list is a handle: the pass that moves the
entry each frame finds the root gone and drops it. `Follower` is dropped too when `place` answers `Gone`, so the
list is bounded by the systems alive. `EffectPlays` is dense by `NameId::index` of `UnitType` and of `ActionId`, as
`UnitLooks::looks` is; its only constructor is `of`.

##### FireSeen, SeenShots (R4 R7)
`apps/client/src/view/effects/fire_seen/mod.rs`
```rust
#[derive(Component, Debug, Default)] pub(crate) struct FireSeen {
    ready: Vec<Tick>,
    fired: Vec<Option<Tick>>,
    pub(crate) turns: SlotTurns,
    pub(crate) launches: SlotTurns,
}
#[derive(Resource, Debug, Default)] pub(crate) struct SeenShots { seen: Vec<ShotSeen>, fired: Vec<FiredShot> }
/// A shot as its drawing fires it: the model whose nodes its barrel names, and the barrel its slot turned to.
#[derive(Debug, Clone, Copy)] pub(crate) struct FiredShot { pub(crate) shot: ShotSeen, pub(crate) root: Entity, pub(crate) model: Entity, pub(crate) barrel: Option<BarrelAt> }

impl FireSeen {
    pub(crate) fn new(times: &SlotTimes) -> Self;
    pub(crate) fn fired(&self, slot: u8) -> Option<Tick>;
    fn see(&mut self, timed: TimedUnit<'_>, sight: Sight, shots: &mut SeenShots);
    fn fire(shots: ResMut<'_, SeenShots>, looks: Res<'_, UnitLooks>, states: Query<'_, '_, &LookStates>, /* … */);
}
impl SeenShots { pub(crate) fn fired(&self) -> &[FiredShot]; }
impl AttackParts<'_> { pub(crate) fn slot(&self, seen: &FireSeen, slot: u8) -> SlotAttack; }
```
The one detector of a shot. `see` sets `fired[slot]` exactly where it pushes a `ShotSeen`, under `Sight::Plays`, so a
shot's effect and its look's `Firing` phase name one tick. `FireSeen` is in the bundle `ViewPlugin::draw_new` spawns
for a unit that holds `SlotTimes`; nothing inserts it later. `FireSeen::fire` runs in every mode: it drains `seen`,
turns each shot's slot to its barrel once, shows the flash and triggers `ShotSeen`; `fired` holds the frame's shots
for `EffectsPlugin::play_fires`. `SlotShots` and `LookStates::shots` go.

##### ParticleRun ranks and between-step places (R5)
`apps/client/src/view/effects/particle_run/mod.rs`
```rust
#[derive(Resource, Debug)] pub(crate) struct ParticleRun {
    rng: ViewDice,
    systems: Vec<SystemSlot>,
    order: Vec<u32>,
    free_systems: Vec<u32>,
    particles: Vec<Particle>,
    free_particles: Vec<u32>,
    alive: u32,
    /// The ranked particles alive, one list a rank of the book, the oldest first.
    ranks: Vec<RankList>,
    attached: Vec<SystemKey>,
    made: u64,
    now: u64,
    heard: Vec<HeardAt>,
}
#[derive(Debug, Clone, Copy, Default)] struct RankList { oldest: Option<u32>, newest: Option<u32> }
pub(crate) struct Particle {
    // every field it holds today, and:
    older: Option<u32>,
    newer: Option<u32>,
    /// Its place before its last step; its place for a particle made in that step.
    pub(crate) before: Vec3,
}
impl ParticleRun { pub(crate) fn new(seed: u64, ranks: usize) -> Self; }
impl EffectBook { pub(crate) fn ranks(&self) -> usize; }      // its highest rank + 1, at most 256
impl ParticleQuads {
    pub(crate) fn build(&mut self, book: &EffectBook, run: &ParticleRun, view: ViewAxes, fraction: f32);
    pub(crate) fn group_mut(&mut self, group: GroupId) -> &mut GroupQuads;
}
```
`make_particle` links a ranked particle at `newest` of its rank; `kill` unlinks it; past the cap the particle that
goes is `oldest` of the first non-empty list below the new rank: at most 255 lists read, no particle scanned.
Invariant, checked by a `debug_assert!` in `kill`: a particle is in a list exactly while it is alive and ranked.
`WreckPiece` and `Falling` gain the same `before`; `build` and their `transform(fraction)` draw between the two.

##### GroupMesh (R3 R5)
`apps/client/src/view/effects/group_mesh.rs`
```rust
#[derive(Debug)] pub(crate) struct GroupMesh { material: Handle<FileMaterial>, kind: GroupKind, drawn: GroupDrawn }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub(crate) enum GroupKind { Particles, Marks }
#[derive(Debug)] enum GroupDrawn { Unmade, Shown(DrawnGroup), Hidden(DrawnGroup) }
#[derive(Debug)] struct DrawnGroup { mesh: Handle<Mesh>, entity: Entity }
#[derive(Resource, Debug)] pub(crate) struct ParticleMeshes { quads: ParticleQuads, meshes: Vec<GroupMesh> }
#[derive(Resource, Debug)] pub(crate) struct TrackMeshes(Vec<GroupMesh>);

impl GroupMesh {
    pub(crate) fn new(material: Handle<FileMaterial>, kind: GroupKind) -> Self;
    /// Swaps the buffers of `quads` with its mesh's, so `quads` holds the last frame's to fill again.
    pub(crate) fn show(&mut self, quads: &mut GroupQuads, meshes: &mut Assets<Mesh>, commands: &mut Commands<'_, '_>);
}
```
`show` exchanges each of the four vectors by `mem::swap` with the mesh's attribute, where today it copies; a group of
`Particles` also writes `Aabb::enclosing` of its positions to its entity, which holds `NoAutoAabb` and not
`NoFrustumCulling`. `GroupDrawn` replaces `Option<DrawnGroup>` beside `shown: bool`, whose fourth state, shown and
not made, had no meaning. `GroupQuads` is unchanged.

##### Clips that hold, marks that fade (R5)
`apps/client/src/view/look_states/draw_show.rs`, `apps/client/src/view/tag_marks/mod.rs`
```rust
/// Whether a draw's clip moves: `Settling` for the one frame its last pose is applied in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)] enum ClipRun { Moving, Settling, Held }
impl DrawShow { pub(crate) fn moves(&self) -> bool; }       // its clip not `Held`, or a rise under way

#[derive(Resource, Debug, Default)] pub(crate) struct TagMarks { marks: Vec<ResolvedMark>, fading: Vec<Entity>, fades: Vec<f32> }
```
`DrawShow` holds a `ClipRun` beside its clip, set by `start_clip` and `advance`. `LookStatesPlugin::play` skips a
root none of whose draws `moves` before it reads any other component; a clip that reached `Held` has its
animation stopped, so `animate_targets` passes its targets by. `TagMarks::fades` holds `marks.len()` values for each
root of `fading`, in its order; `MarkFades` goes.

##### Playlist (R5)
`apps/client/src/view/sounds/playlist.rs`
```rust
/// The music's tracks in their order, each asked for at its first play and kept for the match.
#[derive(Debug)] pub(crate) struct Playlist { tracks: Box<[TrackLoad]> }
#[derive(Debug)] struct TrackLoad { path: PackagePath, handle: Option<Handle<AudioSource>> }
impl Playlist {
    pub(crate) fn of(tracks: &[PackagePath]) -> Self;
    /// The count of tracks; 0 for a mode with no music, which the music's pass skips as it does today.
    pub(crate) fn len(&self) -> usize;
    /// The handle of `track`, which is below `len`; its load is asked for the first time it is.
    pub(crate) fn handle(&mut self, track: usize, assets: &AssetServer) -> Handle<AudioSource>;
}
struct MatchSounds {
    // files, picks, mix, voices, track, started, dice: unchanged; the effects' files load as the match starts
    playlist: Option<Playlist>,
}
```
`handle` is the one place a track's load is asked for; a handle once made is kept for the match, so no track is read
twice and one never played is never read. The effects' `files` stay as they are, asked for as the match starts, so
an effect plays in the frame that asks for it.

##### PackageAssets (R7)
`apps/client/src/view/package_source/mod.rs`, `apps/client/src/view/client_data/mod.rs`
```rust
#[derive(Debug)] pub(crate) struct PackageAssets { packages: Vec<Arc<PackageReader>>, models: Semaphore }
struct HeldReader<'a> { bytes: VecReader, permit: Option<SemaphoreGuard<'a>> }
pub(crate) struct ClientLoad { /* every field it holds today, and: */ pub(crate) terrain_image: Option<TerrainImage> }
```
One reader a source: not `Clone`, the semaphore owned plainly, a read's permit borrowed from it for the reader's life.
Each package's reader is the `Arc` its `Package` holds, cloned once at the source's making: the one shared owner kept.
`ClientLoad::read` composes the terrain's image, so every start-up read of a package is in that one function.

#### The client's UI and the small apps

##### Takes, AimedCommand, PointCommand (R4)
`apps/client/src/orders/takes.rs`, `apps/client/src/command_panel/aimed_command.rs`, `command_panel/mod.rs`
```rust
// orders/takes.rs, moved out of orders/mod.rs unchanged but for its visibility
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes { Unit, Point, Nothing }
impl Takes {
    pub(crate) const fn of(aim: Option<&Aim>) -> Self;
    pub(crate) fn target(self, under: Option<StableId>, point: Option<SimVec3>) -> ActionTarget;
}

// command_panel/aimed_command.rs
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AimedCommand {
    /// The next left click on the ground gives its point.
    Point(PointCommand),
    /// The next left click on a unit other than `unit` gives the cast of `slot` its target.
    Unit { unit: StableId, slot: u8 },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PointCommand { AttackMove, Rally, Cast { unit: StableId, slot: u8 } }
impl PointCommand {
    /// Today's `AimedCommand::order`, unchanged.
    pub(super) fn order(self, to: GroundPoint, at: Vec3, selection: &Selection) -> Option<Order>;
}
impl AimedCommand {
    /// The aim of a cast that takes `takes`; none for one that takes nothing, which orders at once.
    pub(super) const fn cast(unit: StableId, slot: u8, takes: Takes) -> Option<Self>;
}

// command_panel/mod.rs, in button.rs once the panel is split
enum Making { Train, Build(UnitType), Research(ResearchSpec), Cast(Takes) }
impl Making { fn cast(action: &Action, tags: TagSet) -> Option<Self>; }   // was cast(when, tags)
```
One rule says what a cast's target is, for the cast keys and the panel's buttons. The variant of `AimedCommand` is
the kind of click it waits for, so no command can meet a click of the other kind.

##### GameClient, GameCommand, GameProcess, LineReader, EventRing, GameLimits (R1, R6, R7)
`apps/mcp/src/game_client.rs`, `game_process.rs`, `line_reader.rs`, `event_ring.rs`, `game_limits.rs`, `games.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub(crate) struct GameHandle(u32);                         // game_handle.rs; replaces every bare u32 handle

#[derive(Debug, Clone, Copy)]
pub(crate) struct GameLimits {
    pub(crate) opening_wait: Duration,   // 30 s
    pub(crate) patience: Duration,       // 5 s, today's Games::PATIENCE
    pub(crate) pending: usize,           // 64 calls a game has not answered
    pub(crate) line_len: usize,          // 16 MiB, estimated from a screenshot's PNG in base64
}
impl GameLimits { pub(crate) const DEFAULT: Self; }

#[derive(Debug, Clone)]
pub(crate) struct GameClient { commands: mpsc::Sender<GameCommand> }       // capacity 16
impl GameClient {
    pub(crate) async fn start(binary: &Path, args: &[OsString], limits: GameLimits) -> Result<StartedGame, GameFailure>;
    pub(crate) async fn ask(&self, ask: ConsoleAsk) -> Result<Reply, GameFailure>;
    pub(crate) async fn ask_until(&self, ask: ConsoleAsk, cancelled: impl Future<Output = ()>) -> Result<Reply, GameFailure>;
    pub(crate) async fn events(&self, filter: EventFilter) -> Vec<ConsoleEvent>;
    pub(crate) async fn stop(&self) -> GameEnd;
}
#[derive(Debug)]
enum GameCommand {
    Ask { ask: ConsoleAsk, asked: oneshot::Sender<Result<Asked, GameFailure>> },
    Cancel(RequestId),
    Events { filter: EventFilter, events: oneshot::Sender<Vec<ConsoleEvent>> },
    Stop { end: oneshot::Sender<GameEnd> },
}
#[derive(Debug)]
struct Asked { id: RequestId, reply: oneshot::Receiver<Result<Reply, GameFailure>> }
#[derive(Debug, Clone)]
pub(crate) struct GameEnd { pub(crate) status: ProcessExit, pub(crate) errors: String }

/// A game's process and all of its state, owned by the one task `GameClient::start` spawns.
#[derive(Debug)]
struct GameProcess {
    child: Child,                                   // kill_on_drop
    input: Option<ChildStdin>,                      // none once a stop closed it or a write failed
    output: Option<LineReader<ChildStdout>>,        // none once it ended
    errors: Option<LineReader<ChildStderr>>,
    commands: mpsc::Receiver<GameCommand>,
    limits: GameLimits,
    next: u64,
    pending: BTreeMap<RequestId, oneshot::Sender<Result<Reply, GameFailure>>>,
    events: EventRing,
    stderr_tail: VecDeque<String>,                  // STDERR_TAIL = 20 lines
    stopping: Option<Stopping>,
}
#[derive(Debug)]
struct Stopping { kill_at: Instant, ends: Vec<oneshot::Sender<GameEnd>> }
impl GameProcess { async fn run(self, opened: oneshot::Sender<ConsoleOpening>); }

/// Lines of a pipe as bytes, cancel safe: the part of a line read so far stays in `line`.
#[derive(Debug)]
pub(crate) struct LineReader<R> { reader: BufReader<R>, line: Vec<u8>, line_len: usize }
#[derive(Debug, Error)]
pub(crate) enum LineError { #[error("the pipe does not read")] Read(#[from] io::Error), #[error("a line passed {limit} bytes")] TooLong { limit: usize } }
impl<R: AsyncRead + Unpin> LineReader<R> {
    pub(crate) fn new(pipe: R, line_len: usize) -> Self;
    /// The next line without its end; none at the pipe's end.
    pub(crate) async fn next(&mut self) -> Result<Option<Vec<u8>>, LineError>;
}

#[derive(Debug, Default)]
pub(crate) struct EventRing { events: VecDeque<ConsoleEvent> }
impl EventRing {
    pub(crate) const EVENTS: usize = 4096;
    pub(crate) const LAST_ERRORS: usize = 5;
    pub(crate) fn push(&mut self, event: ConsoleEvent);                       // drops the oldest at EVENTS
    pub(crate) fn latest(&self, filter: &EventFilter) -> Vec<ConsoleEvent>;   // today's GameProcess::events
    pub(crate) fn last_errors(&self) -> String;
}

#[derive(Debug)]
pub(crate) struct Games { source: PathBuf, target: PathBuf, own: Option<OwnBinary>, limits: GameLimits, table: std::sync::Mutex<GameTable> }
#[derive(Debug)]
struct GameTable { next: GameHandle, games: BTreeMap<GameHandle, GameClient> }   // at most GAMES = 16
```
`GameFailure` gains `NoOpening { waited: Duration }`, `Busy { waiting: usize }`, `NoInput`,
`TooManyGames { games: Vec<GameHandle> }` and `BuildTime { waited: Duration }`; `ProcessExit::Running` goes. A stop
closes the input, waits `limits.patience`, then kills; `GameClient::start` stops a game whose opening does not come
within `limits.opening_wait`, or that ends first, and gives `NoOpening` or `Exited`. Invariants, each held by `run` being the only
code that touches the process: the loop ends only when `child.wait()` answers, so a kill is honoured until the exit;
after the exit the task answers `Ask` with `Exited`, `Events` from the ring and `Stop` with the end, and ends when
its last client drops; `pending` never passes `limits.pending`; a line never passes `limits.line_len`.

##### WindowKeeps, ClientEnd, ClientPackages (R3, R7)
`apps/client/src/client_module.rs`, `apps/client/src/connection.rs`, `apps/client/src/client_packages.rs`
```rust
#[derive(Debug)]
pub(crate) enum WindowKeeps {
    Nothing,
    Remote { data: ClientLayout },
    Local { data: ClientLayout, pace: Arc<Pace> },
}
impl WindowKeeps {
    pub(crate) const fn data(&self) -> Option<&ClientLayout>;
    pub(crate) const fn pace(&self) -> Option<&Arc<Pace>>;
}
#[derive(Debug)]
pub(crate) enum ClientEnd { Bot, Window { keeps: WindowKeeps, mode_dir: PathBuf, camera: Option<ReportCamera> } }
struct WindowCx<'a> { packages: &'a Arc<ModePackages>, mode_dir: &'a Path, keeps: &'a WindowKeeps, camera: Option<&'a ReportCamera> }
impl Connection { pub(crate) fn keeps(&self) -> WindowKeeps; }           // replaces Connection::pace
#[derive(Resource, Debug)]
pub(crate) struct ClientPackages { pub(crate) packages: Arc<ModePackages>, pub(crate) texts: Texts }
```
A window keeps one of three things, and the enum is the only way to say which. `ClientModule::joins` reads
`keeps.pace().is_some()` and `keeps.data().is_some()`, and `ClientModule::add` takes the same accessor's value, so
the two `expect`s that remain can fail only if two lines of one `impl` disagree.

##### CommandLine of the client (R2, R3)
`apps/client/src/command_line/mod.rs`
```rust
#[derive(Debug, Parser)]
#[command(version)]
pub(crate) struct CommandLine { #[command(subcommand)] play: Play }
#[derive(Debug, clap::Subcommand)]
enum Play { /// Joins a session on a server
            Join(Join),
            /// Plays the mode alone on a local server, a thread of the client's process
            Local(Local),
            /// Opens a report the client wrote
            Report(Report) }
#[derive(Debug, clap::Args)]
struct Player {                                   // flattened into Join and Local
    #[arg(long, value_name = "ORDERS FILE", conflicts_with = "spectate")] bot: Option<PathBuf>,
    #[arg(long, value_name = "KEY FILE")] key: Option<PathBuf>,
    #[arg(long)] spectate: bool,
    #[arg(long, value_name = "NAME")] map: Option<MapName>,
    #[arg(long, value_name = "STREAMS")] console: Option<ConsoleArg>,
}
#[derive(Debug, clap::Args)]
struct Join {
    #[command(flatten)] player: Player,
    #[arg(long, value_name = "DIRECTORY")] data: Option<PathBuf>,
    #[arg(long, value_name = "TEAM", requires = "spectate", value_parser = CommandLine::team)] watch: Vec<DeclaredName>,
    mode: PathBuf,
    #[arg(value_parser = CommandLine::server_address)] address: SocketAddr,
    tls_key: TlsKey, server_key: XOnlyPublicKey, tick_hz: NonZeroU32,
}
#[derive(Debug, clap::Args)]
struct Local {
    #[command(flatten)] player: Player,
    #[arg(long, value_name = "DIRECTORY")] data: PathBuf,
    #[arg(long = "server-bot", value_parser = PlayerSlotBotArg::mode)] server_bots: Vec<PlayerSlotBotArg>,
    #[arg(long = "server-orders", value_parser = PlayerSlotBotArg::orders)] server_orders: Vec<PlayerSlotBotArg>,
    #[arg(long = "option")] options: Vec<OptionValue>,
    #[arg(long = "pick")] player_slot_picks: Vec<PlayerSlotPick>,
    mode: PathBuf,
}
#[derive(Debug, clap::Args)]
struct Report { #[arg(long, value_name = "DIRECTORY")] data: Option<PathBuf>, report: PathBuf }
```
Each job's struct holds exactly what the job needs, so `TryFrom<CommandLine> for Args` is one `match` with no
`expect`; `Args`, `PlayedServer`, `RoleArg` and `ArgsError` stay. Two attributes remain, each inside one job.

##### BarFill, BarLook, PowerTiles, Laid, Clicked (R3, R5)
`apps/client/src/power_bar/mod.rs`, `apps/client/src/perk_panel/mod.rs`, `apps/client/src/selecting.rs`
```rust
#[derive(Component, Debug)] struct BarFill { shown: PowerState }
#[derive(Resource, Debug)]  struct BarLook { bar: PowerBar, tiles: PowerTiles }
#[derive(Debug)]            struct PowerTiles { enough: Handle<Image>, near: Handle<Image>, short: Handle<Image> }
impl PowerTiles { const fn of(&self, state: PowerState) -> &Handle<Image>; }
/// The panel's rows are laid; `PerkPanelPlugin::lay` inserts it, and runs only without it.
#[derive(Resource, Debug)]  struct Laid;
#[derive(Debug, Clone, Copy, PartialEq, Eq)] struct Clicked { unit: StableId, at: Duration }
#[derive(Resource, Debug, Default)] struct LastClick(Option<Clicked>);
```
The fill remembers the state it shows, which is what a change is measured against.

#### The importer's file formats

##### FrameCount, AnimationHeader, FrameKeys, LinearTrack (R1, R6)
`apps/import/src/zero_hour/format/w3d/w3d_animation/mod.rs`, `apps/import/src/zero_hour/animation_import/linear_track.rs`
```rust
/// The frames of an animation, 1 to `MOST`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FrameCount(NonZeroU32);
impl FrameCount {
    /// A raw channel names a frame in 16 bits, and below 2^24 each frame is an exact `f32`.
    pub(crate) const MOST: u32 = 1 << 16;
    pub(crate) fn new(frames: u32) -> Result<Self, W3dError>;      // 0 => Timing, > MOST => Frames(frames)
    pub(crate) const fn get(self) -> u32;
    pub(crate) const fn last(self) -> u32;                          // get() - 1
}

struct AnimationHeader { name: String, hierarchy: String, frames: FrameCount, rate: NonZeroU32 }
impl AnimationHeader {
    fn read(fields: &mut W3dFields<'_>, flavor: HeaderFlavor) -> Result<Self, W3dError>;   // Raw | Compressed
}

pub(crate) struct W3dAnimation {
    pub(crate) name: String, pub(crate) hierarchy: String,
    pub(crate) frames: FrameCount, pub(crate) rate: NonZeroU32,
    pub(crate) pivots: BTreeMap<usize, PivotChannels>,
}
pub(crate) struct FrameKeys { first: u32, count: u32, values: Vec<f32> }   // values.len() == count * width

impl MotionKeys {
    /// The frames a linear track needs for it, rising, none past `frames.last()`: of raw keys the frame before
    /// its first, each of its own, and the frame after its last; of timed keys their own.
    pub(crate) fn key_frames(&self, frames: FrameCount) -> Vec<u32>;
}
impl VisibilityChannel {
    /// As now, computed from its bits and its default by ranges: no walk of `0..frames`.
    pub(crate) fn hidden_runs(&self, frames: FrameCount) -> Vec<[u32; 2]>;
}

// linear_track.rs
/// The keys of one linear track: its first, its last, and each between that differs from a neighbour.
pub(crate) struct LinearTrack<const N: usize> { pub(crate) frames: Vec<u32>, pub(crate) values: Vec<[f32; N]> }
impl<const N: usize> LinearTrack<N> {
    /// `keys` in rising frames, at least one. A key equal in every bit to the key before it and to the key
    /// after it is left out.
    pub(crate) fn of(keys: impl Iterator<Item = (u32, [f32; N])>) -> Self;
}
```
The frame count is made in one place and nothing allocates or loops by it. Invariants: `1 <= frames <= MOST` by
`FrameCount::new`, the only constructor; `W3dAnimation::named` and `check_timing` go, the header being read whole;
a channel's key frames are at most `count + 2`, and `count` is tied to the floats the cursor gave; a track never
holds a key a line through its neighbours gives.

##### ModuleClass (R3, R4)
`apps/import/src/zero_hour/format/ini/object_ini/module_class.rs`
```rust
/// The class a `Behavior` line of an object names, of those the import reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModuleClass {
    SupplyWarehouseDock, SupplyCenterDock, OclUpdate, Spawn, AutoDeposit,
    OclSpecialPower, AutoHeal,
    Upgrade(UpgradeClass),
    Physics, Lifetime, PropagandaTower, GrantUpgradeCreate, VeterancyGainCreate,
    Contain(ContainClass),
    Death(DeathClass),
    DumbProjectile, Missile,
    Ai(AiClass),
    Production, ProductionExit(ExitClass), ParkingPlace,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum AiClass { SupplyTruck, Worker, Chinook, HackInternet, Jet, AssaultTransport, Other }
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum UpgradeClass { Armor, WeaponSet, WeaponBonus, MaxHealth, PowerPlant, Radar, ModelCondition,
                               SubObjects, ObjectCreation, PassengersFire, CommandSet, Other }
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum DeathClass { SlowDeath, JetSlowDeath, HelicopterSlowDeath, FxListDie }
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum ExitClass { Default, Queue, SupplyCenter }

impl ModuleClass {
    /// The class `token` names, of either case: its exact name in `NAMED`, else `Ai(Other)` for a name that
    /// ends in `aiupdate` or `aiupdateinterface`, else `Upgrade(Other)` for one that ends in `upgrade`.
    pub(crate) fn of(token: &str) -> Option<Self>;
    /// Whether it is an AI module: every `Ai`, and not `Missile`, as `FightData::ai` reads today.
    pub(crate) const fn is_ai(self) -> bool;
    const NAMED: &[(&str, Self)];     // every class with a fixed name, lowercase, each once
}
```
The closed set of behavior classes and each one's facts. `ContainClass` stays in `ini_contain.rs` and loses its own
`NAMED`. Invariants: a class has one meaning, as `of` is the only reader of the token and a test holds that no name
of `NAMED` repeats; `FightData::ai` is set from `is_ai()` where `Reading` opens the module, not inside one parser.
Each module constructor takes its variant: `IniSupply::open(&mut self, class: ModuleClass) -> Option<SupplyModule>`,
`IniPowers::open`, `IniBuild::open`, `IniUpgradeModule::new(class: UpgradeClass, token: &str)`,
`IniContain::new(class: ContainClass)`, `IniDeath::new(class: DeathClass)`, `IniFall::new(kind: FallKind)`,
`FightData::open_behavior(&mut self, class: ModuleClass) -> Option<FightBlock>`; none compares a string.

##### Stated sizes (R1, R6)
`apps/import/src/zero_hour/format/ref_pack/mod.rs`, `.../map/map_file/mod.rs`, `.../big/big_archive.rs`, `.../map/map_object.rs`
```rust
/// The `len` bytes `stream` unpacks to; refused at the first byte past `len`, and when its header says another.
pub(crate) fn decode(stream: &[u8], len: usize) -> Result<Vec<u8>, RefPackError>;
pub enum RefPackError { Short, BeforeStart, TooLong(usize), TooShort { written: usize, len: usize },
                        Header { stated: usize, len: usize } }

impl ZeroHourMap { pub(crate) const MOST_UNPACKED_BYTES: usize = 64 << 20; }
pub enum MapReadError { /* as now */ Unpacked { len: usize } }

impl BigArchive { pub(crate) const MOST_HEADER_BYTES: usize = 16 << 20; }
pub enum ArchiveError { NotBig, Short, EntryPastEnd(String), NotAscii, Header { len: u32 } }

impl MapObject { const MOST_TURNS: f32 = 32.0; }   // normalized: None for |angle| > MOST_TURNS * 2π
```
Each number a file states is checked against a named constant before it sizes an allocation or a loop.
Invariants: `decode` reserves `len` once and never writes past it; `unpack` refuses `len > MOST_UNPACKED_BYTES`
before either unpacker runs; `BigArchive::read` reads the entry list once, `read_at(HEADER, header_len - HEADER)`,
of at most `MOST_HEADER_BYTES`; `normalized` runs at most 32 steps.

##### WeaponSlot, BonusCondition, BonusField, IniLine::listed, IniList, latin_1 (R3, R4)
`apps/import/src/zero_hour/format/ini/weapon_slot.rs`, `.../ini/weapon_bonus.rs`, `.../ini/ini_text.rs`, `.../format/latin_1.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]
pub(crate) enum WeaponSlot { Primary, Secondary, Tertiary }
impl WeaponSlot {
    pub(crate) fn of(name: &str) -> Option<Self>;        // either case
    pub(crate) const fn index(self) -> usize;
    pub(crate) const fn name(self) -> &'static str;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum BonusCondition { Garrisoned, Horde, ContinuousFireMean, ContinuousFireFast, Nationalism,
    PlayerUpgrade, DroneSpotting, DemoralizedObsolete, Enthusiastic, Veteran, Elite, Hero, BattleplanBombardment,
    BattleplanHoldTheLine, BattleplanSearchAndDestroy, Subliminal, SoloHumanEasy, SoloHumanNormal, SoloHumanHard,
    SoloAiEasy, SoloAiNormal, SoloAiHard, TargetFaerieFire, Fanaticism, FrenzyOne, FrenzyTwo, FrenzyThree }
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumAll)]
pub(crate) enum BonusField { Damage, Radius, Range, RateOfFire, PreAttack }
pub(crate) struct WeaponBonusLine { pub(crate) condition: BonusCondition, pub(crate) field: BonusField, pub(crate) value: f32 }

impl<'a> IniLine<'a> {
    /// Its value as one of `names`, of either case, with no copy; `NotListed` for another.
    pub(crate) fn listed<T: Copy>(&self, names: &[(&str, T)]) -> Result<T, IniError>;
    /// Its value; none for `NONE` of either case.
    pub(crate) fn named(&self) -> Result<Option<&'a str>, IniError>;
}
/// A list of a file of lists: its head, `<word> <name>`, and its nuggets, each a head word and its fields.
pub(crate) struct IniList<'a> { pub(crate) head: IniLine<'a>, pub(crate) nuggets: Vec<IniBlock<'a>> }
impl<'a> IniLines<'a> {
    /// The lists of head word `kind`. A line inside a nugget for which `inner` holds opens a block whose head
    /// and `End` are dropped and whose lines stay the nugget's fields.
    pub(crate) fn lists(&'a self, kind: &str, inner: fn(&IniLine<'_>) -> bool)
        -> impl Iterator<Item = Result<IniList<'a>, IniError>>;
}

// latin_1.rs
/// `bytes` as the game reads its one-byte text: each byte the character of its code.
pub(crate) fn latin_1(bytes: &[u8]) -> String;
```
One enum for each closed set of names and one lookup for all of them. Invariants: a slot array is
`[T; WeaponSlot::ALL.len()]` and `SLOTS: [&str; 3]` and `WeaponSet::SLOTS` go; a bonus constant cannot drift from
its name, as `BONUS_CONDITIONS`, `BONUS_FIELDS` and the eight index constants go; `StrayEnd`, `Unclosed`, `NoName`
and `NotBlock` of a list file are raised by `lists` alone; `MapObject::template` is a `String` made once by
`latin_1`, so `ObjectIni::object` goes and `RoadsIni::road` takes `&str`.

##### SrcBlend, DestBlend, PrimaryGradient, DetailColor, W3dError by case (R3, R2)
`apps/import/src/zero_hour/format/w3d/w3d_mesh/shader.rs`, `apps/import/src/zero_hour/format/w3d/error.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SrcBlend { Zero, One, SrcAlpha, OneMinusSrcAlpha, Other(u8) }                         // 0..=3
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestBlend { Zero, One, SrcColor, OneMinusSrcColor, SrcAlpha, OneMinusSrcAlpha, Other(u8) }   // 0..=5
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimaryGradient { Disable, Modulate, Add, Other(u8) }                                 // 0..=2
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailColor { Disable, Detail, Scale, InvScale, Add, Other(u8) }                      // 0..=4
impl SrcBlend { pub(crate) const fn of(code: u8) -> Self; }        // and the three others alike

pub(crate) struct Shader {
    pub(crate) depth_write: bool, pub(crate) dest_blend: DestBlend, pub(crate) primary_gradient: PrimaryGradient,
    pub(crate) detail_color: DetailColor, pub(crate) src_blend: SrcBlend, pub(crate) alpha_test: bool,
    pub(crate) texturing: bool,
}
pub(crate) struct Stage { pub(crate) textures: Option<Indexing>, pub(crate) coordinates: Vec<[f32; 2]> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W3dPart { MeshHeader, MaterialPass, TextureName, Ids, VertexMaterialInfo, EmitterHeader,
                   HierarchyHeader, HlodHeader, AnimationHeader }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum W3dList { Positions, Normals, Triangles, Influences, Colors, Coordinates, MaterialIds, ShaderIds,
                   TextureIds, Opacities, PivotParents, PivotPoses, ChannelKeys }
pub enum W3dError {
    Short, Missing(W3dPart), Index { list: W3dList, index: u32 }, Counts(W3dList), NotFinite(W3dList),
    ChannelEnds { first: u16, last: u16 }, Frames(u32),
    /* Levels, LodArrays, Geometry, Stages, Timing, Channel, Flavor, Step, TimeCodes, TimedVisibility as now */
}
impl<'a> W3dChunks<'a> { pub(crate) fn first_of(self, id: u32, part: W3dPart) -> Result<W3dChunk<'a>, W3dError>; }
impl<'a> W3dFields<'a> { pub(crate) fn records<const N: usize>(&mut self) -> Result<&'a [[u8; N]], W3dError>; }
```
A shader's codes are typed where they are read, and an error names its chunk or list. Invariants: a source code
cannot be compared with a destination code, the types differing, and the ten `u8` constants of `w3d_mesh/mod.rs`
go; an unknown code survives as `Other` for the loss line; a stage with no texture ids is `None`, not texture 0;
`records` borrows, so a list is copied once, by the reader that maps it.

##### GlbBuilder, Terrain (R2)
`apps/import/src/gltf/glb_builder/mod.rs`, `apps/import/src/zero_hour/format/map/terrain/mod.rs`
```rust
pub(crate) struct GlbBuilder { document: Root, runs: Vec<ViewRun>, textures: Vec<PushedTexture> }
impl GlbBuilder {
    pub(crate) fn node(&mut self, node: Node) -> Index<Node>;
    pub(crate) fn mesh(&mut self, mesh: Mesh) -> Index<Mesh>;
    pub(crate) fn skin(&mut self, skin: Skin) -> Index<Skin>;
    pub(crate) const fn document(&self) -> &Root;
}
pub enum TerrainError { /* as now */ EdgeClassWidth(usize), ClassTiles(usize), CliffUvNotFinite(usize) }
```
The builder alone writes its document, and a `Terrain` holds every fact its users index by. Invariants: one run for
each buffer view, by privacy, and `encode` asserts it with `assert_eq!` once a file; a class's `tiles` is its
`width` squared, an edge class's width is within `MOST_CLASS_WIDTH`, a cliff's corners are finite, by `Terrain::new`.

#### The importer's conversion

A file is named where the batch that creates it puts it; the last batch moves it into the directory LAYOUT gives.

##### Outcomes of one object's part (R1, R2)
`apps/import/src/zero_hour/model_writer.rs`, `apps/import/src/zero_hour/bone_drop_cause.rs`,
`apps/import/src/zero_hour/wreck_import/mod.rs`
```rust
/// What an object's draw modules give its unit look.
enum UnitDraws { Drawn(Vec<LookDraw>), NoModel, Dropped(StateDropCause) }

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum BoneDropCause { /** A bone times its object's scale is past the unit frame's bound. */ Bound }

impl ModelWriter<'_> {
    fn unit_draws(&mut self, object: &IniObject, flags: &LookFlags) -> Result<UnitDraws, ZeroHourError>;
    fn bones(&mut self, draws: &[DrawModule], scale: ModelScale, parking: Option<IniParking>)
        -> Result<Result<ModelRest, BoneDropCause>, ZeroHourError>;
    fn carried_models(&mut self, rules: &ZeroHourRules, object: &IniObject)
        -> Result<Result<Vec<(ClientModel, CarriedLook)>, BoneDropCause>, ZeroHourError>;
}
fn unit_offset(at: Vec3) -> Result<UnitOffset, BoneDropCause>;
fn barrel_data(barrel: ModelBarrel, scale: ModelScale) -> Result<BarrelData, BoneDropCause>;
impl WreckImport<'_> {     // `written` and `converted` become its fields
    fn throw(&mut self, object: &IniObject) -> Result<Result<DeathLook, EffectDropCause>, ZeroHourError>;
}
```
The outer error stops the import and travels by `?`; the inner one drops the object's part and must be matched, so
the compiler shows each place a per-object fault could leave. `ZeroHourError::StateNumber` and
`ZeroHourError::Wreck` are deleted, and no look function raises `ModelError::Bound`.

##### `WeaponKey`, `FiredProjectile` (R4, R2, R9)
`apps/import/src/zero_hour/combat_import/converted_weapon.rs`, below `mod.rs` and `imported_weapon.rs`, with
`ConvertedWeapon`, `DamageBonus`, `Stages`, `StageModifier`'s successor and the constants both files read
```rust
/// All that decides a weapon action: its id and its content are functions of this alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct WeaponKey<'a> {
    pub(super) weapon: &'a str,
    pub(super) form: WeaponForm<'a>,
    /// The slot's `PreferredAgainst`; none for no line and for a kind of no tag, the loss `Unpreferred`.
    pub(super) prefers: Option<PreferredKinds>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WeaponForm<'a> { Gated(WeaponGate), Carried(&'a CarriedWeapons) }
impl WeaponKey<'_> {
    /// `weapon_<name>`, the gate's or the carrier's suffix, then `vs_` and a letter for each preferred kind,
    /// in the order `i`, `v`, `s`, `a`.
    pub(super) fn id(&self) -> Result<DeclaredName, WeaponDropCause>;          // LongName
    pub(super) fn when(&self, names: &RulesNames) -> Option<TagFilterData>;
    pub(super) fn prefers(&self, names: &RulesNames) -> Option<TagFilterData>;
}
impl ImportedWeapon {
    pub(crate) fn of<'r>(key: &WeaponKey<'_>, ini: &'r IniWeapon, rules: &'r ZeroHourRules)
        -> Result<ConvertedWeapon<'r>, WeaponDropCause>;
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FiredProjectile<'r> {
    pub(crate) object: &'r IniObject,
    pub(crate) projectile: ProjectileData,
    pub(crate) fx: ProjectileFx<'r>,
}
/// The weapon's `ProjectileDetonationFX` and `ProjectileExhaust`, which its projectile's type plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProjectileFx<'r> { pub(crate) hit: Option<&'r str>, pub(crate) trail: Option<&'r str> }
impl FiredProjectile<'_> { pub(crate) fn alike(&self, other: &Self) -> bool; }   // object's name, flight and fx
```
No caller sets a field of a converted weapon after `ImportedWeapon::of`, so two holders of one id built one value
and the insert asserts it. A projectile type has one look: `name_projectiles` groups by `alike`, and
`EffectsImport::action_looks` sets a type's `end` and `trail` at its first weapon and asserts the next one's equal.

##### `ButtonPlan`, `PlannedType`, `ButtonMade` (R2, R7)
`apps/import/src/zero_hour/production_import/button_plan.rs`
```rust
/// A type converted from reads alone, not yet a type of the import.
pub(crate) struct PlannedType<'r> { pub(crate) object: &'r IniObject, pub(crate) name: TypeName, pub(crate) imported: ImportedType }
impl<'r> PlannedType<'r> { pub(crate) fn of(object: &'r IniObject, rules: &'r ZeroHourRules) -> Result<Self, TypeError>; }

/// A train or build button checked whole: building it changed nothing of the import.
pub(super) struct ButtonPlan<'r> {
    making: Making, button: NamedButton<'r>, id: DeclaredName,
    made: PlannedType<'r>, requires: Vec<Vec<PlannedType<'r>>>, modifiers: Vec<DeclaredName>,
    sciences: Vec<&'r str>, /* and `section`, `windup_ms`, `cost` with the types of today's locals */
}
impl<'r> ButtonPlan<'r> {
    pub(super) fn of(rules: &'r ZeroHourRules, producer: &NamedObject<'r>, button: NamedButton<'r>, points: ExitPoints)
        -> Result<Self, ButtonDropCause>;
}
pub(super) struct ButtonMade<'r> {
    /// The action the button added to its producer's commands; none when it added none.
    pub(super) action: Option<DeclaredName>,
    pub(super) units: Vec<NamedObject<'r>>,
}
impl<'r> ProductionNames<'r> {
    /// Claims the planned type and queues a fresh one as a producer: the one way a type enters.
    pub(crate) fn admit(&mut self, planned: PlannedType<'r>) -> Result<NamedType<'_, 'r>, NameClash>;
}
```
`ProductionImport::button` builds the plan, and only a plan that is `Ok` reaches `admit`, `texts` and the
additions, so a dropped button leaves nothing. `unit_type(object, rules)` stays as `PlannedType::of` then `admit`.
`ImportedType::of` runs once for each type. A clash at `admit` is the import's error, no longer the drop `NoType`.

##### `LossLog` (R4)
`apps/import/src/zero_hour/loss_log.rs`
```rust
#[derive(Debug, Default)]
pub(crate) struct LossLog { losses: Vec<ImportLoss>, seen: BTreeSet<ImportLoss> }
impl LossLog {
    /// Writes `loss` down where it happens, once however often it is dropped.
    pub(crate) fn drop(&mut self, loss: impl Into<ImportLoss>);
    pub(crate) fn finish(self) -> Vec<ImportLoss>;
}
impl<C> Dropped<C> { pub(crate) fn of(name: &str, cause: C) -> Self; }
// `From<Dropped<C>> for ImportLoss` for each cause that has a variant, and `From<SkippedModel>`, `From<DroppedStates>`.
// `ImportLoss` gains `PartialOrd, Ord` and two variants:
//     Bones(Dropped<BoneDropCause>),
//     UpgradeModule { object: String, class: String, cause: UpgradeDropCause },   // `class`: the INI's own token
```
One log, owned by `Stores`; a stage holds no `dropped` field and `GameWrite::write` has no merge. `Losses<C>` is
deleted. The order of `Imported::losses` is the order of the work, as its doc says.

##### `ImportedModifier`, `Modifiers`, `Stores` (R4, R2)
`apps/import/src/zero_hour/modifiers.rs`, `apps/import/src/zero_hour/stores.rs`
```rust
/// A modifier as the mode's data writes it: the fields of `ModifierData` the import gives, each left out when empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct ImportedModifier {
    pub(crate) stats: BTreeMap<Stat, ImportedStat>, pub(crate) tags: Vec<DeclaredName>,
    pub(crate) held_sources: Option<HeldSources>, pub(crate) aura: Option<PropagandaAura>,
    pub(crate) affects: Option<FilterData>,
}
/// A stat's change: an amount added, written bare, or a percent, `{ pct }`; `veterancy_import`'s `Change`, moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportedStat { Add(Number), Pct(Number) }      // `Serialize` by hand, as today; `From<Number>` gives `Add`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierSource { WeaponStage, Upgrade, UpgradeEffect, Level, Science, Garrison, Hurt, SecondLife, Propaganda, Shortage }

#[derive(Debug, Default)]
pub(crate) struct Modifiers { by_name: BTreeMap<DeclaredName, (ModifierSource, ImportedModifier)> }
impl Modifiers {
    /// A second modifier of one name is the import's error, at the stage that adds it.
    pub(crate) fn insert(&mut self, from: ModifierSource, name: DeclaredName, modifier: ImportedModifier)
        -> Result<(), ModifierClash>;
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&DeclaredName, &ImportedModifier)>;
}
pub struct ModifierClash { pub name: DeclaredName, pub first: ModifierSource, pub second: ModifierSource }

/// What every stage writes besides its own result; a local of `GameWrite::write`.
pub(crate) struct Stores {
    pub(crate) names: NameBook, pub(crate) additions: Additions,
    pub(crate) modifiers: Modifiers, pub(crate) losses: LossLog,
}
```
The nine `*Modifier` structs are deleted. A stage's entry is
`XImport::of(rules: &'r ZeroHourRules, names: N, stores: &mut Stores) -> Result<Self, ZeroHourError>`, where `N`
is the type names in the typestate of the stage's place: `&mut ProductionNames<'r>`, `&mut ProjectileNames<'r>`,
or `&ProjectileNames<'r>` for a stage that reads the types.

##### `Names`, `NameBook` (R4, R3)
`apps/import/src/zero_hour/name_book.rs`
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameKind { Armor, Upgrade, Science, Weapon, System, List, Sound }

/// One namespace of the install: each original name with the name it converts to, claimed once.
#[derive(Debug)]
pub(crate) struct Names { kind: NameKind, converted: BTreeMap<String, ImportName>, taken: BTreeMap<ImportName, String> }
impl Names {
    /// The name `original` converts to; the import's error when another original of the kind gave the same.
    pub(crate) fn claim(&mut self, original: &str) -> Result<&ImportName, NameClash>;
}
pub struct NameClash { pub kind: NameKind, pub first: String, pub second: String }

#[derive(Debug)]
pub(crate) struct NameBook { pub(crate) armors: Names, pub(crate) upgrades: Names, pub(crate) sciences: Names,
    pub(crate) weapons: Names, pub(crate) systems: Names, pub(crate) lists: Names, pub(crate) sounds: Names }
impl NameBook {
    /// Claims every armor and upgrade of `rules`, which the import converts whole; a name of the other kinds is
    /// claimed where a stage first names it, as an unused weapon or sound is checked by no stage today.
    pub(crate) fn of(rules: &ZeroHourRules) -> Result<Self, NameClash>;
}
```
`claim` is the conversion and the check in one call, so no stage can convert a name of these kinds and skip the
check; the length check stays with `ImportName::declared`, `id` and `suffixed`, whose failure is the stage's drop, by
09-zero-hour.md, *A name too long is refused, not cut*. `ZeroHourError` loses `ArmorName`, `UpgradeName` and
`WeaponName`. Unit types keep their typestate chain, maps, textures and archives their checks: their keys are
other types.

##### `ImportedType`, `EndState` (R3)
`apps/import/src/zero_hour/imported_type/mod.rs`, `apps/import/src/zero_hour/road_buffer/junctions.rs`
```rust
pub(crate) enum ImportedType { Unit(Box<UnitType>), Leader(LeaderType), Projectile(ProjectileData) }
pub(crate) struct UnitType { /* today's fields of `ImportedType` less `leads` and `projectile` */ }
pub(crate) struct LeaderType { tags: Option<TypeTagsData> }

/// What a road's end is among the ends that meet at its point.
enum EndState { Ends(u32), Met, Three, Four }
```
A leader with a weapon and a projectile with a body cannot be built; `leads()` and `is_projectile()` become one
`match` at each of their eight readers.

##### `ConvertedModels` and the typed walks (R4, R6, R9)
`apps/import/src/zero_hour/converted_models.rs`, `session/client-files/src/client_units/mod.rs`,
`session/client-files/src/effects_file/mod.rs`
```rust
/// Each model and animation the looks converted, held until the write: the one owner of the encoded files.
/// Its bound is the install's: one entry for each render object and animation an object names.
#[derive(Debug, Default)]
pub(crate) struct ConvertedModels { models: BTreeMap<PackagePath, ConvertedModel>, animations: BTreeMap<PackagePath, Vec<u8>> }
pub(crate) enum ConvertedFile { Model(ConvertedModel), Animation(Vec<u8>) }
impl ConvertedModels {
    pub(crate) fn hold(&mut self, path: PackagePath, file: ConvertedFile);
    /// The file at `path`, which leaves; none for a path it never held or gave already.
    pub(crate) fn take(&mut self, path: &PackagePath) -> Option<ConvertedFile>;
}
impl ClientUnits { /** Each model, animation and wreck model its looks name. */ pub fn files(&self) -> impl Iterator<Item = &PackagePath>; }
impl EffectsFile { pub fn files(&self) -> impl Iterator<Item = &PackagePath>; }
```
It replaces `Converter::models` and `animations`, `ModelReport`'s copies and `ConvertedFiles`. Each walk
destructures its structs with no `..`, so a new field does not compile until the walk decides on it.

##### `WrittenPackage`, `KeptSource`, `WrittenPackages` (R5)
`session/package-disk/src/package_writer/mod.rs`, `session/package-disk/src/package_writer/kept_source.rs`,
`apps/import/src/zero_hour/mod.rs`
```rust
#[derive(Debug)]
pub struct WrittenPackage { pub fingerprint: PackageFingerprint, pub source: Arc<KeptSource> }
/// The files of a written package a load reads, as the writer wrote them.
#[derive(Debug)]
pub struct KeptSource { index: Vec<u8>, files: BTreeMap<PackagePath, Vec<u8>> }
impl PackageSource for KeptSource { /* `read` of a path it did not keep: `ContentError::Missing` */ }
impl PackageWriter {
    pub fn finish(self) -> Result<WrittenPackage, WriteError>;
    /// `PackageFiles::reads(path)` or a file under `map`: what `ModeRead` and `ModePackages::on_map` read.
    fn kept(path: &PackagePath) -> bool;
}
/// The two packages an import wrote, found by fingerprint.
struct WrittenPackages<'a> { rules: &'a WrittenPackage, game: &'a WrittenPackage }
impl PackageFinder for WrittenPackages<'_> { /* `PackageFiles::read(Arc::clone(&package.source))` */ }
```
`write` copies the bytes of a kept path as it writes them. A kept rule that misses a file the load reads fails
every import at its load check with `Missing`, which each fixture import of the default tests runs.

#### The rules tests, the checks and the workspace

##### ProcessGroup, Process::spawn, RunVerifier, RunnerSpeed (R4, R6)
`source/checks/lan-check/src/process_group.rs`, `process.rs`, `main.rs`, `lan_match.rs`
```rust
impl ProcessGroup {                                     // fields unchanged: running, replaced
    /// Ends `old` and starts `child` as `new`. `old`'s own outcome is recorded when it had exited
    /// by itself, `ProcessOutcome::Stopped` only when the group killed it.
    pub(crate) fn replace(&mut self, old: Process, new: Process,
        child: impl FnOnce() -> Result<Child, CheckError>) -> Result<(), CheckError>;
    pub(crate) fn wait(&mut self, deadline: Instant) -> Result<BTreeMap<Process, ProcessOutcome>, CheckError>;
}
impl Process {
    /// Starts `command` in `dir`: `CAMPFIRE_LOG` its JSON log, stdin and stdout null, stderr its
    /// text log `<stem>.log`. The one way a process of the check starts.
    pub(crate) fn spawn(self, dir: &Path, command: &mut Command) -> Result<Child, CheckError>;
}
struct RunVerifier<'a> { executable: &'a Path, dir: &'a Path, deadline: Duration }
impl RunnerSpeed {
    pub(crate) const fn of(ci: bool) -> Self;           // `CI` set, whatever its value
    pub(crate) const fn deadline(self) -> Duration;
}
```
`replace` holds "`Stopped` means the check ended it" by asking `try_wait` before `kill`. No `Child` lives outside a
`ProcessGroup`, so each wait has the run's deadline and `Drop` stops what still runs. `start` of `lan_match.rs`
keeps the two log-filter variables and calls `Process::spawn`.

##### Lanes::lockfile (R8)
`source/checks/xtask/src/lanes/mod.rs`
```rust
impl Lanes {
    /// CI's first step of `check` and `gate`, named `lock`: `git diff --exit-code -- Cargo.lock`, run in
    /// `source/`. None on a local run, where cargo may write the lockfile.
    fn lockfile(&self) -> Option<BuildStep>;
}
```
The step fails when the `cargo run` that started the xtask rewrote a stale lockfile, and prints what changed.

##### Workspace, ClippyFiles (R4, R5)
`test/rules/src/workspace.rs`
```rust
pub(crate) struct Workspace {
    crates: Vec<Crate>,
    root: WorkspaceManifest,               // source/Cargo.toml
    cargo_config: CargoConfig,             // source/.cargo/config.toml
    clippy: ClippyFiles,
    sources: OnceLock<Vec<SourceFile>>,    // every .rs, as today
    texts: OnceLock<Vec<SourceFile>>,      // every md, toml, rhai, yml, txt of the repository, raw text
}
impl Workspace {
    pub(crate) fn read() -> Self;
    pub(crate) const fn root(&self) -> &WorkspaceManifest;
    pub(crate) const fn cargo_config(&self) -> &CargoConfig;
    pub(crate) const fn clippy(&self) -> &ClippyFiles;
    pub(crate) fn texts(&self) -> &[SourceFile];
    /// The union of `view` over the sources of each crate, in the crates' order.
    pub(crate) fn named_by_crate(&self, view: fn(&NamedCrates) -> &BTreeSet<String>) -> Vec<BTreeSet<&str>>;
}
pub(crate) struct ClippyFiles {
    pub(crate) workspace: String,              // the text of source/clippy.toml
    /// Every other `clippy.toml` and `.clippy.toml`: `source/.clippy.toml`, and each in a directory
    /// the crate walk passed, by its path under `source/`, with its text.
    pub(crate) own: BTreeMap<String, String>,
}
pub(crate) const FILE_LEN: usize = 1 << 20;    // the one bound; MAX_LEN, DOC_LEN and CLIPPY_LEN go
```
A rule takes `&Workspace` and opens no file. `ClippyFiles::own` is filled by the walk that finds each `Cargo.toml`,
so a file in any directory between `source/` and a crate is found. `WorkspaceManifest` and `CargoConfig` are unchanged.

##### TargetDependencies, REFUSED_FEATURES (R8)
`test/rules/src/manifest.rs`, `test/rules/src/manifests.rs`
```rust
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct TargetDependencies {
    #[serde(default)] dependencies: BTreeMap<String, CargoDependency>,
    #[serde(default)] dev_dependencies: BTreeMap<String, CargoDependency>,
}
/// A feature no member's manifest turns on: the dependency, the feature, and why.
const REFUSED_FEATURES: [(&str, &str, &str); 1] = [("serde", "rc", "a shared pointer is never serialized")];
pub(crate) fn no_manifest_turns_on_a_refused_feature(workspace: &Workspace);
```
`CargoManifest::dev_dependencies` chains each target's, as `dependencies` already does. A target table of any other
name fails to read, as a top-level `[build-dependencies]` does today.

##### NamedCrates (R4)
`test/rules/src/named_crates.rs`
```rust
/// The crates a file names, by view: the first segment of each path of two segments or more that
/// `NamedPath::of` gives.
#[derive(Debug, Default)]
pub(crate) struct NamedCrates {
    pub(crate) code: BTreeSet<String>,
    pub(crate) production: BTreeSet<String>,
    pub(crate) library: BTreeSet<String>,
}
impl NamedCrates {
    pub(crate) fn of(text: &ParsedCode<'_>, production: Option<&ParsedCode<'_>>, library: Option<&ParsedCode<'_>>) -> Self;
    pub(crate) fn names(view: &BTreeSet<String>, package: &str) -> bool;   // `-` read as `_`
}
```
A field of `FileFindings`. It replaces `names_crate`, a substring match a string literal satisfies, and
`Workspace::code_by_crate`, which builds four copies of the workspace's code.

##### DeclaredTrait, ErrorBindings (R8)
`test/rules/src/world.rs`, `test/rules/src/errors.rs`
```rust
pub(crate) struct DeclaredTrait { line: usize, name: String }
pub(crate) fn declared_traits(text: &ParsedCode<'_>) -> Vec<DeclaredTrait>;       // syn: every trait, gated or not
pub(crate) fn crate_trait_names(text: &ParsedCode<'_>) -> Vec<(usize, String)>;   // tokens: each `<Name>WorldCrate`

/// One for each `fn` body that binds an error under a name other than `error`.
pub(crate) struct ErrorBindings {
    /// The identifier of each `Err(<ident>)` pattern, and the one parameter of each closure given to
    /// `map_err`, `or_else`, `unwrap_or_else` or `inspect_err`; `error` and `_` names left out.
    names: BTreeSet<String>,
    lines: Range<usize>,                                                           // the body's lines
}
pub(crate) fn error_bindings(file: &SourceFile, text: &ParsedCode<'_>) -> Vec<ErrorBindings>;
fn writes_alone(line: &str, name: &str) -> bool;                                  // today's match, the name a parameter
```
Three fields of `FileFindings`: `traits`, `crate_trait_names`, `error_bindings`.

##### Titles, DocLink (R8)
`test/rules/src/citations.rs`
```rust
struct Titles {
    titles: Vec<String>, unclosed: Vec<String>, uncitable: Vec<String>,   // as today
    anchors: BTreeSet<String>,   // of each heading; a second heading of one text takes `-1`, a third `-2`
}
/// Lowercase, each character that is no letter, digit, space, `-` or `_` removed, each space a `-`.
fn anchor(heading: &str) -> String;
struct DocLink<'a> { path: &'a str, anchor: Option<&'a str> }   // an empty path is the document itself
fn relative_links(text: &str) -> Vec<DocLink<'_>>;
const SKIPPED_DIRS: [&str; 3];   // today's three by path from the repository's root, `target` as `source/target`
```

##### ExecutableName (R4)
`base/platform/src/executable_name.rs`
```rust
#[derive(Debug)]
pub struct ExecutableName;
impl ExecutableName {
    /// `stem` with the OS's suffix of an executable: `stem.exe` on Windows, `stem` elsewhere.
    pub fn of(stem: &str) -> String;
}
```
The one place that names `std::env::consts`; the xtask, the LAN check and `mcp` call it.

##### MatchPlay (R7)
`source/checks/zero-hour-check/src/match_play.rs`
```rust
pub(crate) struct MatchPlay<'p> { /* as today, but */ books: &'p Books }
impl MatchPlay<'_> {
    /// Plays `steps` in the match `session` starts, ends it, and gives what they measured: their
    /// failure first, then the end's.
    pub(crate) fn play<T>(session: &FixedSession, tools: PlayTools,
        steps: impl FnOnce(&mut MatchPlay<'_>, &ModePackages) -> Result<T, CheckFailure>) -> Result<T, CheckFailure>;
}
```

### Ownership graph

One tree a root. `owns` is by value, `Box` or a collection. Each area's table lists every shared-ownership case of
the current code with its verdict.

#### The deterministic core and the test harness

```
World of a match (one thread; a StateCopy's world on the checkpoint thread is a second, separate one)
├── owns Schedules ── SimUpdate (strict, one thread)
├── owns StateRegistry ── entries: Vec<Entry> (function pointers, Clone), foreign: Vec<ForeignCheck>
├── owns CopyQueries (while tracked) ── one cached query for each component type
├── owns EntityIndex ── BTreeMap<StableId, Entity>; a handle is a StableId, a stale one is `None` from `get`
├── owns IdAllocator, SimTick, MatchRate, TickInputs, UnreadCommands
├── owns SimRng ── seed, tick; debug builds: Mutex<HashSet<(RngStream, u64)>> (kept)
├── owns DueIndex<P> for each timed process ── heap: Vec<Due>, places: Vec<u32>
└── owns SearchOrder ── GridOrder (moved out of the global)
    └── borrowed by GridSearch::nearest for one call: from Res<SearchOrder> in production's BuildPlaces,
        from the mode's script call frame in NavigationColumn::room_near

StateRegistry::combine / snapshot (one call)
└── owns scratch: Vec<(StableId, Entity)> ── borrowed by each Entry::encode in turn

Test process (nextest: one test, one process)
├── CountingAllocator (the global allocator; statics forced by GlobalAlloc)
├── owns FixedSession ── ModePackages, SessionTerms, SeedChain
└── owns FixedMatch ── Match (the World above), InputChain and Signer for each slot, LogCheck
    ├── MatchRecord ── ReplayRecord ── CopyCheck ── StateCopy (second World); HashTrail
    │               └─ Golden ── GoldenUnits
    ├── Golden alone, in a test that compares a golden and checks no copy
    └── ArchetypeWatch ── shared Arc<Mutex<SpawnMoves>> with its observer in the World (kept)
```

| Location | What | Verdict |
| --- | --- | --- |
| `sim/sim/src/sim_rng.rs:22`, `:48` | `Mutex<HashSet<(RngStream, u64)>>`, debug builds only | Kept: `open` takes `&self` so drawing systems share `Res<SimRng>`; a `Resource` is `Sync`; the set is a check, cleared each tick, never iterated. |
| `sim/geometry/src/grid_search.rs:2`, `:11`, `:59` | `static ORDER: LazyLock<..>` and `prepare` | Replaced by the owned `GridOrder` in `SearchOrder`. |
| `test/harness/src/fixed_session/mod.rs:3`, `:212` | `Some(Arc::new(TestKey::server_signer()))` | Kept here: the field's type is `session/runner`'s; the harness only fills it. |
| `test/harness/src/archetype_watch.rs:5`, `:35`, `:71` | `Arc<Mutex<SpawnMoves>>` of the watch and its observer | Kept: an observer's closure is `'static`, and a resource would put a test's state in the match's world. |
| `test/harness/benches/allocations.rs:6`, `test/measure/tests/alloc/main.rs:15` | `static ALLOCATOR` | Kept: `#[global_allocator]` is a static. |
| `test/measure/src/counting_allocator.rs:11` to `:13`, `:41` to `:56` | atomics, `static TRACES`, three `thread_local!` cells | Kept: a global allocator gets no state of its caller; the file says so at its head. |
| `test/measure/tests/alloc/main.rs:8`, `:9`, `:70` to `:72` | `Arc<AtomicBool>` `go` and `running` | Kept: two flags shared with a `'static` worker that must not allocate inside the window. |

#### Files, packages and the base crates

```
main of a binary
├─ owns LogOutputs
│  ├─ owns LogFile ─ owns StreamWriter ─ owns Worker(Job::Log)                      ║ thread: Job::Log
│  │     └─ shared Arc<StreamShared>: the writer, its worker, the subscriber's LogLines, the panic hook's sender
│  │        (bytes: bounded by `bound` plus one line; at the bound a line is counted as lost)
│  └─ owns LogTap ─ shared Arc<OnceLock<TakeRecord>> with the tap's layer and its filter in the subscriber
├─ owns StopSignals ─ shared Arc<AtomicBool> with the OS's handler
├─ owns ModeRead ─ shared Arc<ModeBase> with each ModePackages it makes
│     └─ ModeBase owns mode: Package and dependencies: Vec<Dependent>, each Package holding
│        shared Arc<PackageReader> with the client's PackageAssets                  ║ threads: Bevy's asset tasks
│        └─ PackageReader owns Box<dyn PackageSource> and `elsewhere`, shares Arc<FileIndex> with PackageStore
├─ owns ModePackages (the client: Arc<ModePackages>, held by ClientPackages too)
│     └─ owns list_ids, bot_scripts, map_name, map, heights; shared load_books: Arc<Books> with each match
│        ModeParts borrows base, map and heights from on_map's locals or from &ModePackages, for one call
└─ owns the app's world
   ├─ SessionJournal owns AppendWriter ─ owns Worker(Job::Journal), joined or left ║ thread: Job::Journal
   │     └─ shared Arc<AppendShared> with JournalWatch(AppendWatch)
   │        (pending: bounded by MAX_BEHIND, at the bound AppendError::Behind; a write: HUNG_SYNC, AppendError::Hung)
   ├─ ReceiptWriter owns LatestWriter ─ owns Worker(Job::Receipts), shared Arc<LatestShared> (one slot, newest wins)
   └─ CheckpointThread owns Exchange ─ owns Worker(Job::Checkpoints)
         └─ channel: two sync_channel(1), one job out and one back; a second send waits for the first's answer
```

| Location | What | Verdict |
| --- | --- | --- |
| `base/threads/src/worker_lock.rs` | the `Mutex` wrapper | Kept: the one home of the poison rule |
| `base/threads/src/failure.rs` | `Failure<E>(WorkerLock<Option<E>>)` | Deleted: the failure is a field of each worker's one locked state |
| `base/threads/src/latest_writer/mod.rs` | `Arc<LatestShared>`, one `WorkerLock<Latest>` | Kept: holder and worker both write it; it is already one lock |
| `base/threads/src/exchange/mod.rs` | two `sync_channel(1)`, `WorkerLock<Receiver>` | Kept: bounded; the lock is reached by `get_mut` alone and only makes the type `Sync` |
| `base/threads/src/parallel/mod.rs` | an atomic next index | Kept: scoped threads share one counter |
| `base/threads/src/{latest_writer,parallel,worker}/tests.rs` | test gates and captures | Kept |
| `base/store/src/stream_writer/mod.rs`, `stream_sender.rs` | `Arc<StreamShared>`, `Failure`, two condvars | `Arc` kept: writer, worker and the subscriber's sender; `Failure` moves into `StreamState`; `emptied` becomes `written` |
| `base/store/src/append_writer/mod.rs` | `Arc<AppendShared>`, `Failure`, three `WorkerLock`s, `AtomicU64` | `Arc` and `durable` kept; `failure`, `slow`, `running` and `pending` become one `WorkerLock<AppendState>` |
| `base/store/src/append_writer/append_watch.rs` | `Arc<AppendShared>` | Kept: the watch is the frame's reader |
| `base/store/src/{stream_writer,append_writer}/tests.rs` | stand-in files' gates | Kept |
| `base/codec/src/struct_fields.rs` | a `Cell` out of a by-value `Deserializer` | Kept: serde's `Deserializer` is taken by value |
| `base/platform/src/stop_signals.rs`, `unix.rs`, `windows.rs` | `Arc<AtomicBool>`, a static on Windows | Kept: forced by the signal handler, which has no user data |
| `base/log/src/json_layer.rs`, `log_record/tests.rs` | the test capture's statics and `Arc`s | Kept: tracing has one subscriber a process; behind `internals` |
| `base/logging/src/log_tap/mod.rs`, `tests.rs` | `Arc<OnceLock<TakeRecord>>` | Kept: the console starts what two closures in the subscriber read |
| `session/package-disk/src/tree_dir.rs`, `package_dir/tests.rs` | a test tree's `Arc` | Kept: a package and its dependencies read one tree |
| `session/package-disk/src/package_store.rs` | `Arc<FileIndex>`, `Arc::new(PackageDir)` | Index kept: held from the scan to a find; the source becomes a `Box` |
| `session/package-format/src/package_reader.rs` | three `Arc`s, `Clone` | One `Arc<PackageReader>` held by `Package`; inside, only the index is shared |
| `session/package-format/src/package_files.rs`, `package_place.rs` | `Arc<dyn PackageSource>`, `Arc::new(self.clone())` | `Box<dyn PackageSource>` |
| `session/package/src/locale_file.rs`, `texts.rs` | `Arc<FluentResource>` | Kept: one parsed resource in several languages' bundles, never serialized |
| `session/package/src/mode_packages/mode_read.rs` | `OnceLock<Arc<ModeBase>>` | `base: Arc<ModeBase>`, built in `at` and `found` |
| `session/package/src/mode_packages/mod.rs` | `Arc<ModeBase>`, `OnceLock<Arc<Books>>` | `Arc<ModeBase>` kept: one read, several maps; `load_books: Arc<Books>`, kept shared as each match clones it |
| `session/client-files/src/error.rs`, `terrain_file/mod.rs` | `Cell`, a variant of `TerrainFileError` | Not shared ownership |

#### The script host and the declarations

```
World of a match                                      (one thread; no non-send resource leaves it)
├─ owns View = Rc<ViewFields>                         shared: Ctx, each handle a call hands out
│  ├─ owns names: RefCell<ViewNames>                  owns a copy of MatchNames, whose tables are shared Arcs
│  ├─ owns rows, targets, filters: RefCell each
│  ├─ owns members: RefCell<BTreeMap<Box<str>, ScriptText>>
│  └─ shared CallMeter = Rc<MeterCells>               holders: ViewFields, ScriptHost, the progress callback
├─ owns Ctx = Rc<CtxShared>                           shared: the engine's default tag, each call's first argument
│  ├─ owns frame: RefCell<Frame>                      borrowed by a native function for its body, never across a call
│  └─ shared View
├─ owns ScriptHost                                    built by Ctx::host, after View and Ctx
│  ├─ owns Engine
│  │  ├─ owns default tag: Dynamic of Ctx             shared Ctx
│  │  └─ owns progress callback                       shared CallMeter
│  ├─ owns scripts: Vec<AST>                          handle ScriptId: index, never removed; a stale one panics on index
│  ├─ shared CallMeter
│  └─ shared printed: Rc<RefCell<ScriptPrints>>       holders: ScriptHost, the engine's print and debug callbacks
├─ owns MatchNames                                    shared Arc<Names<I>> with the book that built each table
├─ owns books: StateSchema
│  └─ owns decls: Box<[StateDecl]>                    each owns initial: StateValue, members: Box<[Box<str>]>
└─ owns UnitState<S>, the mode's and a modifier's state
   └─ owns values: Vec<StateValue>                    each owns its String or Vec

Package load
├─ owns manifest ── owns ScriptLimits                 Copy
└─ ScriptFacts::read borrows ScriptHost and ScriptApi for the call
   └─ owns FunctionScopes and the parts: Vec<ScriptFacts>, dropped as it returns the appended facts
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/core/script/src/scripts/state_value.rs:1,25,27,29-32,80,81,88` | `Arc<str>` and `Arc<[T]>` in a serialized enum | replaced: `String` and `Vec<T>` |
| `capabilities/core/script/src/scripts/state_decl/mod.rs:2,24,45,47,49-52,62,69,76` | `members: Arc<[Arc<str>]>`, `Arc::from` defaults | replaced: `Box<[Box<str>]>`, owned defaults |
| `capabilities/core/script/src/scripts/state_decl/tests.rs:43,154,159,163,167,182,202` | the same values in expectations | follow the two rows above |
| `capabilities/core/script/src/scripts/view/mod.rs:1,3,54,90` | `View(Rc<ViewFields>)` | kept: each handle a script holds is `'static + Clone` and reads the view, so no borrow can serve it |
| `capabilities/core/script/src/scripts/view/mod.rs:60,62-64,66,70,92-96,98` | `RefCell` and `Cell` fields of the view | kept: filled at a batch's start and within calls through the shared view, on one thread |
| `capabilities/core/script/src/scripts/view/mod.rs:4,76,82,101,106,110,114` | `members: RefCell<Vec<MemberTexts>>` found by `Arc::ptr_eq` | replaced: `RefCell<BTreeMap<Box<str>, ScriptText>>` found by text |
| `capabilities/core/script/src/scripts/ctx.rs:1,2,22,27,39,40` | `Ctx(Rc<CtxShared>)`, `frame: RefCell<Frame>` | kept: the value every hook receives and the engine's tag holds; native functions reach the frame through it |
| `capabilities/core/script/src/scripts/arg_ctx.rs:1,13,19` | `OnceCell<Ctx>` of a call's arguments | kept: read once from the tag for the arguments of one native call |
| `capabilities/core/script/src/script_host/call_charge.rs:1,2,8` | `CallCharge(Rc<Cell<u64>>)` | replaced: a cell of `CallMeter` |
| `capabilities/core/script/src/script_host/mod.rs:1,3,79,93,95,98,163,165-167,169` | `progress: Rc<CallProgress>`, its cells, `charge: RefCell<CallCharge>` | replaced: one `CallMeter`; shared because the engine's callback is `'static` |
| `capabilities/core/script/src/script_host/mod.rs:82,147,149` | `printed: Rc<RefCell<ScriptPrints>>` | kept: shared with two `'static` engine callbacks |
| `capabilities/core/script/src/scripts/ctx_fn.rs:2,222,223,280,281,344,345` | `Rc::new(self)` to register a function's raw and integer forms | kept: once per member at the binding, two `'static` closures of one function |
| `capabilities/core/script/src/script_host/bench.rs:3,27,37,38,44,82` | `Rc<()>` standing in for a view | kept in the untagged cases; the tagged cases hold a real `Ctx` |
| `capabilities/core/script/src/script_host/tests.rs:274,333` | `Bag(Rc<RefCell<Vec<…>>>)` | kept: a test's script value with shared writes |
| `capabilities/core/script/src/scripts/view/view_names/tests.rs:2,16,32` | `Arc::new(Names…)` given to `set_table` | kept: follows `MatchNames` |
| `capabilities/core/declarations/src/by_id.rs:4,21,66,126,135,144` | `entries: Arc<[Option<T>]>` | kept: an immutable book a view column holds beside its resource; never serialized |
| `capabilities/core/declarations/src/book_cx/mod.rs:2,88,89,477,478` | `phase: Cell<Phase>`, `value: OnceCell<Box<dyn Any + Send + Sync>>` | kept: cells memoised through `&self` while builders borrow the context, at the load, on one thread |
| `capabilities/core/declarations/src/book_cx/mod.rs:5,28,44,162,236,324,331,402,410,422,426,442,443` | `Arc<Names<I>>` | kept: one immutable table held by its book and by `MatchNames`; never serialized |
| `capabilities/core/declarations/src/section/mod.rs:2,116`, `capabilities/core/declarations/src/section/section_readers/mod.rs:3,35`, `capabilities/core/declarations/src/section/section_readers/tests.rs:95,96,114,115` | `Arc<<S as ListedSet>::Value>` | kept: an immutable trait object inside a section, which is `Clone` |
| `capabilities/core/declarations/src/spawn_parts.rs:15,23,27` | `SpawnParts(SyncCell<SpawnScratch>)` | kept: a resource is `Sync`, and the scratch is reached by `&mut` alone |
| `capabilities/core/names/src/kind_names.rs:3,17,77,102,116`, `capabilities/core/names/src/match_names.rs:1,23,25,32,75,80,93,94`, `capabilities/core/names/src/tag_names.rs:1,9,22,28,34`, `capabilities/core/names/src/teams.rs:1,13,42,47` | `Arc<Names<I>>`, `Arc<Teams>`, `Arc<NameTable<Scalar>>` | kept: immutable tables shared by the books, the match's names and the view's copy of them; never serialized |

#### Units, players and visibility

```text
World (one thread, the sim's; no edge below crosses a thread)
├─ owns resources, books, immutable after the load
│  ├─ UnitTypeBook ── shared Arc<Names<UnitType>>, Arc<NameTable<Scalar>>, TagNames ──┐ read-only
│  ├─ ResourceBook ── shared Arc<Names<ResourceId>> ─────────────────────────────────┤
│  ├─ MatchNames (crate names) ◄──────────────────────────────────────────────────────┘ one table each
│  ├─ TagBook, TypeOriginBook, ScriptBook, MapBook
│  ├─ ById<UnitType, Variations> owns each type's bodies and their bound
│  ├─ ById<UnitType, BodyForm | Life | MoveStep | TurnStep | AccelStep>
│  ├─ UnitStateBook ── shared Arc<[StateSchema]> ──► UnitsColumn (in the View)
│  └─ WallBook ── shared Arc<[Wall]>, Arc<[Bounds]> ──► NavigationColumn (in the View)
├─ owns resources, derived (`Cache`: cleared by a load in place)
│  ├─ ViewReader owns its sources, its queries, `observed`, `before`, `removed`
│  │  └─ borrows the View's rows (`&mut ViewRows`, for one `read`) and the World (for one `read_rows`)
│  └─ UnitTracker<GridUnits>, UnitGrid, DueIndex<Lifespan>
├─ owns resources, scratch, empty between ticks: TickSelects, DeliveryQueue, Deaths, NewUnitStates
├─ owns resources, set at install: SpawnCallbacks, Deliverers, EntityKinds
├─ owns non-send View (crate script): the rows and the columns scripts read
├─ owns observers: one per component of `ViewReader::observed`, and `disabled`, `enabled`
└─ owns entities (state)
   ├─ match: StableId::MATCH, MatchEntity, Relations
   ├─ player per slot: StableId::of_player, Player, Team, PlayerResources, CommandedUnits, OutOfPlay
   └─ unit: UnitEntity + BodyUnit | DeliveryEntity, StableId, Position, UnitType, Team, Owner?, UnitTags, …

handles
├─ StableId ──► EntityIndex: a stale id finds no entity and its reader takes `None`
│  (`OrderedUnits`, `PlayerUnits::listed`, `ViewReader::read_rows`, `DeliverySpawner::spawn`)
├─ PlayerSlot ──► StableId::of_player ──► EntityIndex: `PlayerRows::of_player_slot` returns `None`
├─ UnitType ──► ById<UnitType, _>: resolved at the load; a restore's check refuses a type the match lacks
└─ SpawnAt.side.owner ──► the teams of MatchNames: `SpawnAt::spawn` asserts it, a restore checks it

borrows
├─ TickCommand.units: &[StableId] from TickSelects or CommandedUnits, for one `apply` call of `for_each`
└─ SpawnAt: Copy, moved into `spawn`, or into the command a delivery queues
```

No type of the four crates that is written to a snapshot or the wire holds a shared pointer.

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/core/units/src/unit_type_book.rs:17,20,33,34,65,67` | `types: Arc<Names<UnitType>>`, `params: Arc<NameTable<Scalar>>`, their parameters, their clones into `MatchNames` | Kept: immutable tables one load numbers and `MatchNames` reads, by 02-engine-core.md, *The match's names are a plain resource*; `Book::share(&self)` hands each on, so the book holds both |
| `capabilities/core/units/src/unit_type_book.rs:51` | `types() -> &Arc<Names<UnitType>>` | Replaced: returns `&Names<UnitType>`; no caller clones the pointer |
| `capabilities/core/units/src/unit_types.rs:36,40,70,72,176,186-192,209,265,266` | the draft's `types` and `params`, its accessors, the clones the load resolves names by | Kept at the load: the draft shares the table the load numbered, and is the one holder while `build` adds |
| `capabilities/core/units/src/unit_types.rs:87` | `Arc::make_mut(&mut self.types)` in `load` | Replaced: `load` moves behind `internals`; only a test's draft copies |
| `capabilities/core/units/src/unit_types.rs:116` | `Arc::make_mut(&mut self.params)` in `add` | Kept: in `build` the draft is the one holder, so nothing is copied |
| `capabilities/core/units/src/unit_types.rs:322,336,337` | `internals`: `into_book` | Kept: test scaffolding, see DROPPED |
| `capabilities/core/units/src/wall_book.rs:18,19,52` | `walls: Arc<[Wall]>`, `bounds: Arc<[Bounds]>`, `same` by `Arc::ptr_eq` | Kept: the view's column holds a copy scripts read while the world is borrowed mutably; `ptr_eq` tells a new book from the held one, the pointer's identity by intent |
| `capabilities/core/units/src/unit_state_book.rs:15,38,49` | `UnitStateBook(Arc<[StateSchema]>)`, `same`, the empty book | Kept: the same pattern, held by `UnitsColumn` |
| `capabilities/core/units/src/script_book/mod.rs:16` | `api: Arc<[Hook]>` | Kept: a test's `compile_hooked` pushes a script after the install and reads it; see DROPPED |
| `capabilities/core/players/src/resource_book.rs:14,32,36,37,45` | `ResourceBook(pub Arc<Names<ResourceId>>)`, its one allocation, its clones | Kept: shared with `MatchNames` by the same decision; `items` and `mode` read the table through the field at the load |

#### Actions and value types

```
World of one match, on the sim's thread; no thread boundary in the partition
├─ owns ActionBook (immutable resource) ── shared Arc<ActionTable> with ActionsColumn's clone
│    ActionTable owns actions, named, named_ids; shares names: Arc<Names<ActionId>> with MatchNames
├─ owns EffectListBook (immutable resource) ── Arc<EffectLists>, the load's fact the other holder until it drops
│    EffectLists owns effects (each `does: Arc<dyn ListedSpec>`, one holder), runs, launches
├─ owns SlotKindBook ── shared Arc<SlotKinds> with ActionsColumn; SlotKinds shares names with MatchNames
├─ owns DueIndex<Resolves | ChannelSteps | AttackTargets | OrderSteps | Charges> (resources)
│    ProgressDues<'_> borrows the first four from the world for one unit's change
├─ unit entity owns ActionSlots, SlotTimes, ActionProgress (by value)
│    SlotsMut borrows the three from one query item, for a change of the slots
│    ActionProgress holds handles: slot indexes into the unit's ActionSlots (moved by SlotsMut, checked by `fits`
│    on restore) and StableId of the aimed unit (looked up each use; a gone unit drops the aim)
├─ player entity owns PlayerCooldowns
│    Cooldowns<'_> borrows the unit's SlotTimes and its player's PlayerCooldowns for one commit, cool-down or cut
└─ match entity owns Relations (pairs; roots derived, not serialized)

load: BookCx owns the ActionLoad fact { book: ActionBook, effects: EffectListBook } until the load ends;
      ActionData owns keys and lists, and shares its trait objects (Arc<dyn KindSection>, Arc<dyn DeliverySection>,
      Arc<dyn ListedEffect>) with every clone of its section
script view (non-send): ActionsColumn owns rows and clones of ActionBook and Arc<SlotKinds>
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/core/actions/src/action_book.rs:21,25,32,111,128,138` | `Arc<[Action]>`, `Arc<[NamedActions]>`, an `Arc<[ActionId]>` for each name, two `ptr_eq` | Replaced: one `Arc<ActionTable>` with boxes and runs inside; `actions_named` gives `&[ActionId]`; one `ptr_eq`. |
| `capabilities/core/actions/src/action_book.rs:2,23,112,132,177` | `names: Arc<Names<ActionId>>` | Kept: the book and `MatchNames` hold it with independent lifetimes by 02-engine-core.md, *The match's names are a plain resource*. |
| `capabilities/core/actions/src/effect_list_book.rs:2,33,34,35` | three `Arc`s of the lists | Replaced: one `Arc<EffectLists>`. The one pointer is kept: the load's fact and the resource both hold the lists while the load runs. |
| `capabilities/core/actions/src/effect_list_book.rs:49`; `capabilities/core/actions/src/listed_effect/mod.rs:4,51`; `capabilities/core/actions/src/listed_effect/effect_data.rs:150`; `capabilities/core/actions/src/spawn_effect_data.rs:92,93`; `capabilities/core/actions/src/kind_section/mod.rs:3,35`; `capabilities/core/actions/src/kind_section/tests.rs:40` | `Arc<dyn ListedSpec>` in an effect and from `resolve` / `resolves` | Kept, see DROPPED: one holder, but a `Box` needs a cloning method in eleven implementors for the seam that reopens a book, to save 16 bytes an effect (estimated) and no allocation. |
| `capabilities/core/actions/src/listed_effect/effect_data.rs:1,20,61`; `capabilities/core/actions/src/spawn_effect_data.rs:1,48,49`; `capabilities/core/actions/src/action_data.rs:5,48,51,728,816,829`; `capabilities/core/actions/src/kind_section/tests.rs:1,52,53` | `Arc<dyn ListedEffect>`, `Arc<dyn KindSection>`, `Arc<dyn DeliverySection>` in package data | Kept: `Listed::into_listed` fixes `Arc<Set::Value>` and `Section: Clone` clones the table that holds them (`capabilities/core/declarations/src/section/mod.rs:18,116`); immutable, never serialized. |
| `capabilities/core/actions/src/slot_kinds.rs:2,20,51,61`; `capabilities/core/actions/src/slot_kind_book.rs:25,26,35` | `names: Arc<Names<SlotKind>>` | Kept, as the action names. `SlotKinds` only deserializes, through `try_from`, so no pointer is serialized. |
| `capabilities/core/actions/src/slot_kind_book.rs:1,15,21`; `capabilities/core/actions/src/actions_column.rs:2,35,75,76` | `Arc<SlotKinds>` in the book and the view's column, `ptr_eq` to refresh | Kept: a script call reads no world, so the column keeps its own handle, by 02-engine-core.md, *Only a script handle is non-send*; `ptr_eq` is sound as a book is immutable. |

No serialized type of either crate holds a shared pointer; `values` has no shared ownership at all.

#### Stats, items and abilities

```
World (one thread: the sim's)
├─ ModifierBook ── shared Arc<ModifierTables>            also: StatsColumn of the script view, a purge that holds the world
│    └─ ModifierTables owns entries, appliers; shared Arc<Names<ModifierId>> with MatchNames
├─ StatBook, PoolBook ── shared Arc<Names<..>> with MatchNames
├─ ParamBook ── shared Arc<ParamTables>                  also: StatsCall of the call frame
├─ ItemBook ── shared Arc<ItemTables>                    also: Items::spend_use while it holds the world
├─ Grants owns grants, runs                              UnitRun borrows &mut Grants for one unit's pushes
├─ HeldModifierAdds owns the one SystemState<ModifierAdds>   taken by resource_scope for one add
├─ ToggledOn owns units: Vec<Entity>                     handle: a stale Entity fails the query's get and is dropped
├─ LiveCarriers, ModifierCarriers, ShopIndex, the DueIndexes: caches, as now
├─ unit entity
│    ├─ Modifiers owns instances, ends, shares           CarriedMut borrows it and ModifierClocks for one change
│    ├─ ModifierClocks owns clocks, state
│    ├─ UnitStats (derived by Refresh from Modifiers, Level, the books)
│    └─ Pools, Life, Level, Inventory
└─ script host (non-send)
     └─ Frame owns StatsCall { params, handles, spare }
          └─ ModifierHandle ── shared Rc<RefCell<HandleData>> with the script's values, for one call
               └─ HandleData: handle (ModifierId into ModifierBook, read through its View)
```
| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/abilities/src/channels.rs:175,265,282` | `Self::channel(…)` | No shared ownership: a function's name. |
| `capabilities/abilities/src/cast_data.rs:1,38,50,51` | `Arc<dyn ListedSpec>`, `Arc<dyn KindSection>` | Kept: the signatures of `actions`' `Listed` and `KindSection`, whose book and whose sections both hold the value. |
| `capabilities/stats/src/{restore,purge,modifier}_effect_data.rs`, 5 lines each | `Arc<dyn ListedEffect>`, `Arc<dyn ListedSpec>` | Kept, the same contract. |
| `capabilities/items/src/item_book.rs:2,24,90` | `ItemBook(Arc<ItemTables>)` | Kept: an immutable resource a write clones to hold beside `&mut World`. |
| `capabilities/stats/src/param_book.rs:2,26,55,62` | `ParamBook(Arc<ParamTables>)` | Kept: the world and the non-send call frame both read it; `same` tells a new book. |
| `capabilities/stats/src/param_book.rs:241,254,264,275` | `Arc::make_mut` under `internals` | Kept: a test's fixture alone writes a book. |
| `capabilities/stats/src/mode_pools_data.rs:2,41,53`, `pool_book.rs:2,22,43,97,114` | `Arc<Names<PoolId>>` | Kept: the book and `MatchNames` both own the table. |
| `capabilities/stats/src/stat_book.rs:3,27,65,322,323,331` | `Arc<Names<StatId>>` | Kept, as the pools'. |
| `capabilities/stats/src/modifier_book.rs:38,164,185,419,420,428` | `Arc<Names<ModifierId>>` | Kept, as the pools'. |
| `capabilities/stats/src/modifier_book.rs:1,36,40,163,165,179-181` | `Arc<[ModifierEntry]>`, `Arc<Names<ApplierParam>>`, three `ptr_eq` | Replaced by `ModifierBook(Arc<ModifierTables>)`. |
| `capabilities/stats/src/modifier_spec.rs:3,41,160`, `modifier_book.rs:434,506` | `ModifierSpec.state: Arc<StateSchema>` | Replaced by a plain `StateSchema`: the book is its one owner. |
| `capabilities/stats/src/stats_column.rs:2,359,404,427`, `modifier_handle.rs:3,30,53` | the schema's `Arc` cloned into each handle | Replaced by `StatsColumn::with_spec` through the handle's view. |
| `capabilities/stats/src/modifier_handle.rs:1,2,17,95` | `ModifierHandle(Rc<RefCell<HandleData>>)` | Kept: a Rhai value is `Clone + 'static`, a script's copies of one handle must see one another's writes, and the frame commits them after the call. Never serialized or sent. |
| `capabilities/stats/src/modifier_handle.rs:81,110` | `Rc::get_mut`, `Rc::strong_count == 1` | Kept: the test that no script holds a spare handle before the frame fills it again; the count is read as a fact only there. |

#### Combat, projectiles and interaction

```
match World (one thread: the sim's)
├─ owns books, immutable after load
│  ├─ ById<ActionId, Weapon>, ById<ActionId, RangeBonus>, ArmorBook, CombatBook
│  ├─ DamageKindBook ── shared (Arc<Names<DamageKind>>) with MatchNames
│  ├─ ById<UnitType, ProjectileSpec>
│  └─ ById<UnitType, EnterSpec | UseSpec | UseSlot | RiderSize>
├─ owns state resources: PassQueue, NextDamage, HeldHits, StruckUnits
├─ owns caches: DueIndex<AttackTargets | TurretAim | Respawn | Riders>, Homers (from Projectile, by its hooks)
├─ owns scratch, empty between ticks: Volley, StreakShots, DamageHits, ProjectileLaunches, DamageScratch
└─ owns entities
   ├─ unit ── owns ClipShots, ShotStreak, TurretAim, RecentAttackers, ActionProgress
   │    ├─ ShotStreak ── handle StageIndex into its weapon's Stages; a stale one fails ShotStreak::check
   │    ├─ ActionProgress ── handle StableId of the attack's target; Targets::enemy returns None
   │    └─ RecentAttackers ── handle StableId per attacker; dropped at the next record, skipped by readers
   ├─ container ── owns Riders, Boarding
   │    ├─ Riders ── handle StableId per rider; put_out returns None, carry and arm skip
   │    │         ── handle FirePoint into its type's FireSpec; a stale one fails Riders::check
   │    └─ Boarding ── handle StableId per boarder; dropped by Containers::land
   ├─ rider ── owns Riding ── handle StableId of its container; Riding::check, Interaction::riders_are_held
   └─ projectile ── owns Projectile, FlightState
        └─ Projectile ── handle StableId of source and target; Homers ends the flight, a gone source kills with no killer
PassQueue, HeldHits ── handle StableId of Damage::target and source; DamagePass::damageable returns None, HeldHits::drop_died
ById<UnitType, TypeArmor> inside ArmorBook ── handle ArmorId into ArmorBook::shares; made by ArmorBook::build alone
systems borrow books and parts for one run; DamagePass::drain borrows the World for the pass
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/combat/src/damage_kind_book.rs:11-24`, `capabilities/combat/src/combat_books.rs:61-73` | `Arc<Names<DamageKind>>` held by the book and by `MatchNames` | kept: the load hands the table out as an `Arc` and both holders are resources of no fixed drop order; immutable, never serialized |
| `capabilities/combat/src/armor.rs:16` | `Armor(Arc<[Num]>)` shared by the types of one armor | replaced by `ArmorBook` and `ArmorId` |
| `capabilities/combat/src/attack_data.rs:243-256`, `capabilities/combat/src/damage_effect_data.rs:43-122`, `capabilities/combat/src/heal_effect_data.rs:41-93` | `Arc<dyn ListedSpec>`, `Arc<dyn KindSection>`, `Arc<dyn ListedEffect>` | kept here: the return types of traits of `core/actions` and `core/declarations` |
| `capabilities/projectiles/src/projectile_delivery_data.rs:100-101` | `Arc<dyn DeliverySection>` | kept here, the same |
| `capabilities/interaction/src/enter_action_data.rs:51-64`, `capabilities/interaction/src/use_action_data.rs:59-72` | `Arc<dyn ListedSpec>`, `Arc<dyn KindSection>` | kept here, the same |
| `capabilities/capabilities/tests/projectiles/deliveries.rs`, `capabilities/capabilities/tests/abilities/weapons.rs`, `capabilities/capabilities/tests/interaction/mod.rs`, `capabilities/capabilities/tests/interaction/riding.rs` | test data built as the same `Arc<dyn …>` | follows the traits |

No serialized type of the three crates holds an `Rc` or an `Arc`.

#### Navigation, vision, areas and airfields

```
World (one sim thread; nothing of these crates crosses a thread)
├─ books, immutable after the load
│  ├─ NavigationBook ─ owns Paths ─ shared Arc<Names<PathId>> with MatchNames
│  ├─ VisionBook ─ owns VisionGrid
│  └─ ById<UnitType, AirfieldSpec> ─ owns RunwaySpec; ById<UnitType, SortieSpec>
├─ caches, rebuilt from state
│  ├─ BodyIndex ─ owns BodyGrid<Layer, StableId>, bodies, added, removed
│  ├─ PathingGrid ─ borrows &BodyIndex for the scope of `update`
│  ├─ RoutePlanner ─ owns the A* scratch; borrows Walkable<'_> for one call
│  ├─ RouteBudget ─ owns limit, spent; borrowed ResMut by each spending system for its run
│  ├─ Steering, a Local of the steer system ─ owns two BodyIndex and one BodyGrid<Layer, StableId>
│  └─ Fog ─ owns its counted maps
├─ state: Reveals, at most Reveals::MOST
├─ reports: StalledWalkers, UnpartedPairs, RefusedReveals
├─ script view ─ owns NavigationColumn ─ owns RefCell<StandingBodies>, RefCell<SearchFlood>
└─ entities
   └─ unit ─ owns Route, ForcedMove (step: ForcedStep), Sortie, Runways, Sight, SeenBy
             handle: MadeAt.producer, a StableId through EntityIndex; a stale one reads None, and the jet has no home
SpawnBatch<'w> ─ borrows &mut World for the scope of Spawner::spawn_all's closure; owns the list of what it spawned
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/navigation/src/route_planner/mod.rs:2`, `:59`, `:241` | `spent: AtomicU64` | Replaced by `RouteBudget`'s plain `u64`, taken `ResMut`; no thread boundary exists. |
| `capabilities/navigation/src/navigation_book.rs:1`, `:28-29` | `Arc::new(names.clone())` | Replaced by `paths.shared_names()`, the `Arc` the book holds. |
| `capabilities/navigation/src/navigation_column.rs:1`, `:32` | `standing: RefCell<StandingBodies>` | Kept, and `flood: RefCell<SearchFlood>` joins it: `ViewColumn`'s readers take `&self`, and the grid is built only when a call asks for room; a fill in `begin` would build it every tick. The two cells are apart, as `room` borrows `standing` while the flood is borrowed. |
| `capabilities/navigation/src/paths.rs:2`, `:15`, `:45`, `:58-59` | `names: Arc<Names<PathId>>` | Kept: one immutable table read by the book in the world and by `MatchNames` outside it; not serialized. |
| `capabilities/navigation/src/navigation_books.rs:1`, `:38`, `:51` | `Arc<Names<Layer>>` | Kept: the shape the declarations' name builders take; immutable. |
| `capabilities/navigation/src/move_effect_data.rs:1`, `:136-137`, `:215`, `:227`; `capabilities/areas/src/land_effect_data.rs:1`, `:66-67`, `:110`, `:113`; `capabilities/areas/src/area_delivery_data.rs:1`, `:44-45` | `Arc<dyn ListedEffect>`, `Arc<dyn ListedSpec>`, `Arc<dyn DeliverySection>` | Kept: the return types the listing traits of `actions` fix; none is serialized. |
| `capabilities/navigation/src/broadphase.rs:29`, `:39`, `:88`, `:161`, `:163`, `:185` | a struct named `Cell` | Not shared ownership: a type's name. |
| `capabilities/navigation/src/fliers.rs:277`, `:288`, `:316`; `capabilities/navigation/src/route_planner/tests.rs:1`, `:544`, `:590`; `capabilities/navigation/src/zero_hour/zero_hour_mover/tests.rs:1`, `:401`, `:423` | `RefCell`, `Cell` in tests | Kept: a closure passed as `Fn` records its calls. |

#### Production, progression and orders

```
World (one match, one thread; no thread boundary in the part)
├─ owns books, immutable, built once at the load
│  ├─ ById<ActionId, QueuedSpec>                    one Arc'd table; the script column holds a clone (shared, kept)
│  ├─ SupplyCostBook { types: ById<..>, trains: Box<[u32]> }
│  ├─ TrackBook(Arc<Tracks>)                        shared, kept: cloned by LevelUps as the split borrow
│  │    └─ names: Arc<Names<TrackId>>               shared with MatchNames, kept
│  ├─ PerkBook { names: Arc<Names<PerkId>> (shared with MatchNames, kept), perks: Box<[Perk]> }
│  └─ TrackModifierBook(Box<[Box<[ModifierId]>]>)
├─ owns LeaveCallbacks                              fn pointers by Capability, registered at the install; each
│                                                   borrows the caller's slice of entities for one call
├─ owns reports, not state: DroppedOrders<OrderDropCause | ProductionDropCause | ProgressionDropCause>
├─ owns player entity
│  ├─ PlayerResources       borrowed mutably by the cancel (refund), by Production::leave and the sale (gain)
│  ├─ PlayerSupply, PlayerPower                     written from Holdings as the tick ends; copied by the column
│  └─ PlayerExperience, PlayerPoints, PlayerPerks
├─ owns unit entity         despawned by UnitsWorld::remove_units alone
│  ├─ Owner                 written after the spawn by UnitsWorld::change_side alone
│  ├─ TrainQueue { entries, head, paid }            owns the money its entries paid until take_paid or a cancel
│  ├─ HeldPlaces            handle: StableId of the unit at each place, resolved through EntityIndex
│  ├─ MadeAt                handle: StableId of its producer and a place, read by `get`; a stale one is a no-op
│  ├─ KeptSpawns, LivingSpawns, SpawnOf             handles: StableId; a stale one is a no-op in `lost` and `fall`
│  └─ Experience, Points, HeldOrder, AttackMove
└─ script engine owns ProductionColumn              borrows the World for `begin`; keeps copies past the borrow
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/production/src/{train,research,build,gather}_data.rs`, `capabilities/progression/src/xp_effect_data.rs:1,42,43,91,92` | `Arc<dyn KindSection>`, `Arc<dyn ListedSpec>`, `Arc<dyn ListedEffect>` | Kept: the signature of `actions`' traits for a mixed set of sections. Not serialized. |
| `capabilities/production/src/gatherer.rs:201,215` | `Arc::new(Names…)` in a test | Kept: `MatchNames::set_table` takes an `Arc`. |
| `capabilities/production/src/supply_cost_book.rs:18,20,51,59` | `Arc<ById<..>>`, `Arc<[u32]>`, `Arc::ptr_eq` as "same load" | `ById<..>`, one `Arc` already, and `Box<[u32]>`; `same` goes with the column's copy. |
| `capabilities/production/src/production_column.rs:55,175` | clone of `ById<ActionId, TrainSpec>` | Kept as a clone of `ById<ActionId, QueuedSpec>`: the view reads names after its borrow of the world ends. |
| `capabilities/progression/src/track_book.rs:23,100` | `TrackBook(Arc<Tracks>)` | Kept: `level_ups.rs:49,95,133` read it while they write the same world. |
| `capabilities/progression/src/track_book.rs:29,50,99,104,182`, `perk_book/mod.rs:29,61,178,188`, `progression_books.rs:38-44` | names tables | Kept: `MatchNames` holds the same table, with its own lifetime. |
| `capabilities/progression/src/perk_book/mod.rs:24,176`, `track_modifier_book.rs:22,26` | `PerkBook(Arc<Perks>)`, `Arc<[Box<[ModifierId]>]>` | Plain: no clone of either exists. |

No serialized type of the part holds an `Rc` or an `Arc`.

#### The mode and the capabilities facade

```
World (one match)
├─ owns Timers                      resource; Firing is a copy of a timer's seq, alive for one call of run_timers
├─ owns VictoryHolders              resource; built only through Victory::holders, decoded through VictoryHolders::new
├─ owns BountyBook, Choices, ModeQueue, UnansweredPlayerSlotEvents
├─ owns MatchMode ── shared Arc<ModeSpec>          immutable after Mode::load
│     ModeSpec owns schema, choices, roster; shares Arc<Teams>, Arc<Names<TimerId>>, Arc<Names<ChoiceId>> with MatchNames
├─ owns Player entities ── PlayerState<S> ×4, BountyShare, OutOfPlay
├─ owns the match entity ── ModeState<S> ×2, MatchEnd
└─ owns the non-send Frame (the scripts' thread, never sent)
     └─ owns ModeCall
          ├─ shared Arc<ModeSpec>   the same value as MatchMode's
          ├─ owns ModeScript ── owns GameMap(Rc<MapFields>) ── owns Box<[Marker]>, each Marker(Rc<MarkerInfo>)
          ├─ owns state, none, all: Vec<StateValue>     working copies, refreshed by mode_schema::refresh
          └─ owns PlayerStates { values, written }       borrows &World for the scope of begin_batch and commit
Bot driver (outside the sim)
└─ owns BotCall ── shared Arc<[(DeclaredName, ModeParam)]>, the mode's params, compared by pointer as a cache key
A package test (one process a test)
└─ owns PackageTree (the base, read once)
     └─ a case: owns a clone of the base, edited ── owns TreeDir ── shared Arc<BTreeMap<PathBuf, Vec<u8>>>
        fails_each: Parallel::map borrows &[Flaw] and &PackageTree across its worker threads for the call
Release
└─ ReleaseCatalog                   one immutable value in a LazyLock, built from Release::modules, borrowed 'static
```

| Location | What | Verdict |
| --- | --- | --- |
| `capabilities/mode/src/match_mode.rs:2,11`, `mode_call.rs:1,28,121,149,150`, `calls.rs:2,23,48,49`, `lib.rs:8,435,437,438` | `Arc<ModeSpec>` in the `MatchMode` resource, the `ModeCall` frame extension and the `Calls` scope | Kept: a resource and a non-send frame each outlive any borrow of the other, and the value is immutable and large. |
| `capabilities/mode/src/mode_ctx.rs:1,12,16,19,26,30,34` | Three getters that clone the `Arc<ModeSpec>` | Kept: the frame is read through a guard, so no reference can leave it; the count is two atomic operations an API call. |
| `capabilities/mode/src/mode_spec.rs:1,24,27,101,103`, `choice_specs.rs:4,18,37,59`, `mode_map/mod.rs:1,171,178`, `lib.rs:402,421,422,423`, `game_map.rs:3,26,79,86` | Name tables as `Arc<Names<I>>`, `Arc<Teams>`, shared with `MatchNames` | Kept: `MatchNames` holds every table by `Arc` for lookups of any module while the spec reads the same table; immutable. |
| `capabilities/mode/src/game_map.rs:2,18,76`, `marker.rs:1,9,23` | `GameMap(Rc<MapFields>)`, `Marker(Rc<MarkerInfo>)` | Kept: a Rhai value must be `Clone` and each `ctx.map` read hands one out; immutable, one thread, never serialized. |
| `capabilities/capabilities/src/release/release_catalog.rs:3,32` | `static CATALOG: LazyLock<ReleaseCatalog>` | Kept: an immutable cache computed from the one module list, never written after its walk. |
| `capabilities/capabilities/src/books/package_content/mod.rs:51,57,63` | `static NONE` empty sections | Kept: immutable empties behind three accessors with about twenty callers; a `BTreeMap` cannot be promoted from a constant. |
| `capabilities/capabilities/src/bot/bot_call.rs:1,22,55,56,59` | `Arc<[(DeclaredName, ModeParam)]>` compared by `Arc::ptr_eq` | Kept: the pointer is a cache key only. `BotCall` holds the `Arc`, so an equal pointer is the same immutable value, and an unequal one costs a conversion, never a wrong value. |
| `capabilities/capabilities/src/match_probe/mod.rs:3,250` | `Option<&Arc<Names<UnitType>>>` parameter | Kept: a borrow of the table as `MatchNames` hands it; nothing is counted. |
| `capabilities/capabilities/src/release/match.rs:73,151`, and in the same `src`: `fixtures/units.rs`, `fixtures/stats.rs`, `fixtures/actions.rs`, `bench/casts.rs:2,121` | `Arc::new` and `Arc::clone` into books and `MatchNames` | Kept: the receiving types' fields, declared in the crates below. |
| `capabilities/capabilities/src/books/package_content/tests.rs`; under `capabilities/capabilities/tests/`: `abilities/`, `areas.rs`, `interaction/`, `items.rs`, `projectiles/deliveries.rs`, `stats/`; `test/test-packages/tests/mode_package/mod.rs:5,449,466,526` | `Arc<dyn ListedEffect>`, `Arc<dyn DeliverySection>`, `Arc<dyn KindSection>` built in tests | Kept: the field types of `ActionData` and `EffectData`, declared in the actions crate. |
| `capabilities/capabilities/tests/abilities/timing.rs` | The word `channel(` | Not shared ownership: an ability's channel in a test's name and script. |
| `capabilities/capabilities/tests/alloc/main.rs:24` | `static GLOBAL` allocator | Kept: the language forces a global allocator to be a static; it is the allocation audit's counter. |
| `test/test-packages/src/package_tree.rs:4,28,59,87,119,127,128,204` | `indexed: OnceLock<Arc<BTreeMap<…>>>` | The `OnceLock` goes: an edit writes its package's index, so nothing is cached behind `&self`. The `Arc` built in `dir` stays: `PackagePlace` is `Clone + 'static` and `TreeDir` owns its tree by `Arc`. |
| `test/test-packages/tests/mode_package/data.rs:31`, `map.rs:28`, `action.rs:27`, `script.rs:23`, `stat.rs:32` | `static *_FLAWS: &[Flaw]` | Kept: immutable tables of constants. |

#### The session: protocol, host, runner, bots, console

```
Server app (main thread)
├─ Session (Resource) owns SessionLog { LogEntries, InputSchedule, Segments { Boundary { room } }, SignatureChecks,
│  │                                    room: LogRoom }, ServerSeeds, SessionRole::Server
│  └─ SessionRole::Server { signer: shared Arc<Signer> (kept), journal: Option<Journal> }
│       Journal owns Box<dyn RecordSink> ── channel ──► [journal thread] SessionJournal owns the AppendFile
├─ JournalWatch (Resource) reads the journal thread's durable count and failure
├─ Checkpoints (Resource) owns CheckpointThread ── channel ──► [snapshot thread] owns the base delta, SnapshotDir
├─ Reports (Resource) owns asked: Vec<ReportKey>, pending: Vec<PendingReport { key, records, bytes, shape }>
│     a due report borrows Session for the frame: seed_for(&shape)
├─ BotDriver (Resource) owns plan: ServerBots { player_slots, takeover, books: shared Arc<Books> (kept) }, TickBots
├─ MatchConsole (Resource) owns Mutex<ConsoleQueues> (kept); shared Arc<Pace>, Arc<Mutex<LogSeen>> (kept)
├─ ConsoleStdio (Resource) owns Receiver ◄── bounded channel, LINES_MAX, a full queue blocks the sender
│     ◄── [stdin thread] owns the line buffer, at most MAX_LINE_LEN
└─ ServerDir (Resource) owns the directory's lock and ServerLayout

Client app (main thread)
├─ JoinState (Resource) owns Joining { main: shared Arc<Signer>, server, role, packages: shared Arc<ModePackages> }
│     and Step { Member { session, delegation, times: SessionTimes, receipt }, InputChain, ChainHistory }
├─ PlayerSigner (Resource) owns the session key's Signer, taken once from SessionSigner as the plugin builds
├─ SentInputs, KnownCommanded, ReceivedTick, TickRun (Resources)
└─ ReceiptWriter (Resource) ── latest-value slot ──► [receipts thread] shared Arc<ClientDir>

Verifier
└─ Replay owns Match (World) owns Session { SessionRole::Verifier, SessionLog decoded from the file }
```

| Location | What | Verdict |
| --- | --- | --- |
| `session/protocol/src/signer.rs:2,31,109,169` | `drawn: AtomicU64` | Kept: a `Signer` signs through `&self` behind an `Arc` on several threads |
| `session/protocol/src/session_log/journal/tests.rs:3,14,26` | `MemorySink(Arc<Mutex<Written>>)` | Kept: a test reads what the sink it boxed into the journal took |
| `session/runner/src/session/{session_source.rs,mod.rs}`, `session/host/src/server/{session_dir/mod.rs,server_setup.rs}`, `session/host/src/client/join_state/mod.rs:108` | `Arc<Signer>` | Kept by 08-sessions.md, *A key has one owner*: the session, the offering and the receipts sign |
| `session/host/src/client/join_state/mod.rs:111,732-753` | `Arc<ModePackages>` | Kept: immutable, large, also held by the client's match |
| `session/host/src/messages/offer.rs:14` | `terms: Arc<SessionTerms>`, serialized | Replaced by `terms: SessionTerms` in *Server session state* |
| `session/host/src/client/session_signer.rs:9` | `Mutex<Option<Signer>>` | Kept: `Plugin::build` takes `&self`, so the plugin hands its key over through a take-once cell |
| `session/host/src/client/receipt_writer.rs:25`, `sim_client_world.rs:14,18` | `Arc<ClientDir>` | Kept: a thread boundary, and the worker's writes must not outlive the directory's lock |
| `session/host/src/console/console_stdio.rs:58` | `mpsc::channel` | Replaced by `sync_channel(LINES_MAX)` |
| `session/host/src/console/console_stdio.rs:30,86` | `Mutex<Receiver<…>>` | Kept as the std `Sync` wrapper of a receiver, read by `get_mut` under `&mut self`, never locked |
| `session/host/src/console/console_stdio.rs:31,87` | `ended: AtomicBool` | Replaced by `bool` under `&mut self` |
| `session/host/src/console/console_stdio.rs:32,50`, `match_console/mod.rs:39` | `Arc<Mutex<LogSeen>>` | Kept: the log's tap writes it from whichever thread logs |
| `session/host/src/console/match_console/mod.rs:38`, `session/host/src/pace.rs:12-56` | `Arc<Pace>` of two atomics | Kept: the client's thread and its local server's thread read it each frame |
| `session/host/src/console/match_console/mod.rs:40,90` | `Mutex<ConsoleQueues>` | Kept: it lets `answer` stay a system of `&World`, which 08-sessions.md, *A read changes nothing* asks |
| `session/host/src/unix_clock.rs:9,27-35` | `Manual(Arc<AtomicU64>)`, `internals` only | Kept: a test sets the clock a server on another thread reads |
| `session/host/src/server/server_bots/mod.rs:21` | `books: Arc<Books>` | Kept: immutable, large, shared with the packages and each run's match |
| `session/host/src/server/bot_driver.rs:40` | a second `Arc<Books>` | Replaced: read from `plan.books` |
| `session/bots/src/loaded.rs:39`, `bot_script/bot_names.rs:145` | `ActionName(Arc<[ActionId]>)` | Kept: the action book's own list, held by a `'static` resource |
| `session/bots/src/thinking_bot/mod.rs:25` | `params: Arc<[…]>` | Kept: handed to the script call's `'static` extension at each think with no copy |

#### Networking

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
over the networking crates' `src` and `tests`: 314 lines. No `Rc`, `RefCell`, `RwLock`, `static mut` or
`thread_local!` exists in them.

| Where | What | Verdict |
| --- | --- | --- |
| `network/net-packets/src/endpoint_runtime/mod.rs:22` | `Mutex<EndpointCore<C>>` | Kept: the frame and the IO thread both mutate the sessions (11-net-stack/packet-session.md, One endpoint core and one pass for each IO). |
| `network/net-packets/src/endpoint_runtime/mod.rs:26` | `host_wake: OnceLock<Arc<Signal>>` | Replaced: a parameter of `EndpointRuntime::run`. |
| `network/net-endpoint/src/endpoint/mod.rs:53`, `network/net-packets/src/fixtures/plain_host.rs:29,66-68,79` | `Arc<EndpointRuntime<Io, C>>` | Kept: the thread outlives any borrow of a component. |
| `network/net-endpoint/src/packet_session_link.rs:18` | `Weak<dyn ClosePacketSession>` | Kept: a non-generic hook reaches a generic owner, and a link that outlives its endpoint closes nothing. |
| `network/net-endpoint/src/frame_wake.rs:11`, `network/net-packets/src/signal.rs:9-10` | `FrameWake(Arc<Signal>)`, `Mutex<bool>` + `Condvar` | Kept: the IO threads signal the frame; the flag-and-condvar keeps a raise that comes before the wait. |
| `network/net-packets/src/emulated_wires.rs:23` | `wires: Mutex<Wires>` | Replaced: the wires are the pass's own; the host hands a new wire through `EmulatedWiresHandle.added`, the one mutex left. |
| `emulated_wires.rs:26` | `arenas: Mutex<ByteArena>` | Replaced: a field of `EmulatedWires`, owned by the pass. |
| `emulated_wires.rs:27,61`, `network/net-emulator/src/emulated_network/mod.rs:47` | `Arc<Signal>` as a `Waker` in each link | Kept: two apps with independent lifetimes; `Waker` keeps `net-emulator` free of `net-packets`. |
| `network/net-emulator/src/emulated_network/mod.rs:30` | `Arc<Mutex<EmulatedNetworkState>>` | Kept: both apps' IOs and the harness hold the wire, on two threads under the OS clock. |
| `bytes::Bytes` / `BytesMut` views of `ByteArena` chunks, and in `StagedMessage`, `ChannelMessage`, `ProtocolHashes` | reference-counted slices | Kept: immutable after the split (11-net-stack/transport.md, What a channel holds past a packet is a copy, charged with its entry). |
| `network/net-socket/src/udp_io.rs:38,39,41` | `Mutex<Reads>`, `Mutex<Events>`, `Mutex<Vec<u8>>` | Replaced: plain fields of `UdpIo`, owned by the pass. |
| `network/net-socket/src/udp_port.rs:47` | `Wake::pending: AtomicBool` | Kept: the frame sets it, the IO thread clears it; it moves into `UdpIo`'s `Handle`. |
| `network/net-udp/src/secure_establishment/server_side.rs:57`, `client_side.rs:32`, `raw_key_signer.rs:28`, `tls_provider.rs:31`, `certificate_chain.rs:12`, `server_trust.rs:65,81`, `server_identity.rs:68-79` | `Arc<ServerConfig>`, `Arc<ClientConfig>`, `Arc<dyn SigningKey>`, `Arc<CertifiedKey>`, `Arc<dyn ServerCertVerifier>`, the resolver and session storage | Kept: rustls's API takes each by `Arc`. None is serialized. |
| `network/net-udp/src/tls_provider.rs:14` | `Arc<CryptoProvider>` built at four call sites | Kept as rustls requires; built once and passed by reference. |
| `network/net-port-map/src/port_map/mod.rs:25`, `listening.rs:28` | `Arc<ThreadStop>` (`AtomicBool` + the poller) | Kept: the drop raises the flag and notifies the poller the thread waits on. |
| `network/net-port-map/src/gateway/mod.rs:36`, `network/net-port-map/src/upnp_gateway/mod.rs:64,84,94,146,236,341`, `network/net-port-map/src/port_mapper/mod.rs:194-417` | `&AtomicBool` through eleven signatures | Replaced: `Turn.stop`. |
| `network/net-port-map/src/gateway/mod.rs:125` | a local `AtomicBool::new(false)` | Replaced: `Mapper::delete` takes no flag. |
| `network/net-connection/src/peer_set.rs:13` | `PeerSet(Arc<[PeerId]>)` | Kept (11-net-stack/transport.md, A network target holds its peers in one sorted, shared list); `Reflect` opaque, not serialized. |
| `network/net-messages/src/serialize_fns.rs:19,167,199` | `Arc<dyn Any + Send + Sync>` | Replaced: `ErasedCodec { codec: Box<..> }`; one holder, and the `Clone` it served has no caller. |
| `network/net-messages/src/message_registry/mod.rs:135,303`, `network/net-messages/src/message_plugin/mod.rs:195` | `Arc<[ComponentId]>` | Replaced: receivers are required components, so no disconnect command needs their list. |
| `network/net-messages/src/message_registry/tests.rs:212` | `&Cell<u32>` | Kept: one test's counter. |
| `network/net-replication/src/confirmed_tick_map/mod.rs:50` | `unmapped_messages: AtomicU64` | Replaced: `ReceiveFaults` in Replicon's global storage, which a write function borrows mutably through its `WriteCtx`. |
| `network/net-replication/src/deferred_entity_commands/mod.rs:189` | `SpareBuffers(SyncCell<Vec<..>>)` | Kept: one owner; the cell only makes the resource `Sync`. |
| `network/net-replication/src/deferred_entity_commands/tests.rs:18` | `Counted(Arc<AtomicUsize>)` | Kept: a test's drop counter. |
| `network/net-prediction/src/prediction_registry/mod.rs:30,38,51,147,182` | two `Arc<dyn Any + Send + Sync>` | Replaced: `Box`; one holder each. |
| `network/net-interpolation/src/interpolation_fn.rs:18,26,46` | `Arc<dyn Any + Send + Sync>` around a `Box<dyn Fn>` | Replaced: `Box`. |
| `network/net-frame-interpolation/src/frame_source.rs:20,48` | `Arc<dyn Any + Send + Sync>` around a fn pointer | Replaced: `Box`; the install reads the typed pointer by reference. |
| `network/net-interpolation/src/interpolation_holders.rs:15`, `network/net-frame-interpolation/src/frame_holders.rs:12` | two `static NOWHERE: ArchetypeSet` | Replaced by one `ArchetypeSet::EMPTY` const. |
| `network/net-interpolation/src/pending_diffs.rs:50` | a local `OnceCell` | Kept: single owner, never escapes its closure. |
| `network/net-interpolation/src/interpolate/tests.rs:63-64` | two `static AtomicUsize` call counters | Replaced: the test asserts the lerps' values. |
| `network/net/src/sim_server/offering.rs:52,238,281`, `session/host/src/messages/offer.rs:14` | `Arc<SessionTerms>`, **serialized** through serde's `rc` | Replaced: `SessionOffer { terms: SessionTerms }`, owned by `Offering` and sent by reference. |
| `network/net/src/local_pace.rs:22,34`, `network/net/src/local/local_server/mod.rs:60`, `network/net/src/sim_server/server_app_setup.rs:64`, `pending_replay.rs:29,35` | `Arc<Pace>` (two atomics) | Kept: two apps on two threads read one pace each frame (08-sessions.md, The pace sets the tick rate). Its third writer, `ReplayEnd`, goes. |
| `network/net/src/local/local_server/mod.rs:45,145,152`, `network/net/src/sim_server/server_app_setup.rs:63,72` | `Arc<AtomicBool>` stop | Kept: a one-way flag across a thread boundary that `Drop` sets. |
| `network/net/src/local/local_server/mod.rs:66`, `network/net/src/sim_server/server_app_setup.rs:66,113,137` | `Arc<Mutex<LogSeen>>` | Kept: the console's log reader and the server thread; taken once a console request. |
| `network/net/src/sim_client/mod.rs:104,323`, `network/net/src/local/local_server/mod.rs:117`, `network/net/src/sim_server/server_match.rs:127` | `Arc<Signer>` | Kept: a key is shared, never copied. |
| `network/net/src/sim_client/mod.rs:113,326`, `network/net/src/sim_server/lobby/mod.rs:48,67`, `pending_restore.rs:25,37`, `pending_replay.rs:26`, `network/net/src/local/local_server/mod.rs:56,181-258` | `Arc<ModePackages>` | Kept: megabytes, immutable, read by two threads. |
| `network/net/src/sim_client/mod.rs:118,333` | `Arc<ClientDir>` | Kept: crosses to the receipt writer's thread. |
| `network/net-stepper/src/fixed_run.rs:11` | `Mutex<Option<Run>>` in a resource | Replaced: `SyncCell`; nothing is shared. |
| `network/net-stepper/src/stepper/mod.rs:495-496` | `Arc<Mutex<Option<R>>>` out-slot of `client_fixed_update` | Kept: the `'static` closure and its caller, for one frame. |
| `network/net-stepper/src/stepper/tests.rs:130,149,155` | `Arc<Mutex<Vec<AppId>>>` | Kept: a test's order recorder across three apps. |
| `test/net-harness/src/in_process_match/mod.rs:94-469`, `match_stack.rs:27-104`, `test/net-harness/tests/restore.rs:136`, `test/net-harness/tests/checkpoints.rs:109` | `Arc<ModePackages>`, `Arc<Pace>`, `Arc<Signer>`, `UnixClock::Manual(Arc<AtomicU64>)`, `keep_receipts(Arc::new(..))` | Kept: production's own shared types, and a test clock every end reads. |
| `network/net-stack/tests/alloc/main.rs:10` | `static GLOBAL: CountingAllocator` | Kept: `#[global_allocator]` forces it. |
| `test/net-harness/src/in_process_match/bench.rs:36` | `static PICKS_3V3` | Replaced: a `const`. |

#### The client's view

```
App
├─ ClientLoad                      owns terrain_image, files; dropped in PostStartup
├─ AssetServer ─ AssetSource       owns PackageAssets (moved in once, at the source's build)
│     ├─ packages                  shared: Arc<PackageReader> a package, with the mode's Package.files (kept)   [IO task pool]
│     └─ HeldReader<'a>            borrows PackageAssets.models for one read            [IO task pool]
├─ LookScenes                      owns LookScene (path, names); grows in Startup only
├─ UnitLooks ─ LookDraws ─ DrawStates ─ StateModels ─ Shown
│     ├─ LookModel                 owns upgrades, rounds; handle SceneId into LookScenes, NodeAt into its names
│     └─ StateBarrels ─ BarrelAt   handle NodeAt into the names of models[model]'s scene
├─ ModelScenes                     shared: Handle<WorldAsset> a path, Bevy's (kept)
├─ EffectBook, EffectPlays         owned, read-only after Startup (death_keeps writes DeathPlays.kept once)
├─ ParticleRun                     owns particles, systems, ranks; SystemKey = slot + generation, a stale one answers Gone
├─ WreckRun, FallRun, TreadRun, ChassisRun, TrackRun     each owns its entries; root: handle, dropped by its pass
├─ DrawingFollows                  owns Flight, Follower; root: handle, system: SystemKey
├─ DeathsUnderWay, EffectSteps, SeenShots, SeenDeaths, MuzzleFlashes
├─ ParticleMeshes, TrackMeshes ─ GroupMesh ─ GroupDrawn   shared: Handle<Mesh>, Handle<FileMaterial>, Bevy's (kept)
├─ MatchSounds ─ Playlist          shared: Handle<AudioSource>, Bevy's (kept)
├─ TagMarks                        owns fading (root: handle, dropped by fade), fades
└─ entities
   unit ──Drawing──▶ root { DrawingOf, Glide, LookStates, FireSeen }        spawned whole by draw_new
                      └─ model { WorldAssetRoot, LookNodes, Paint, Dressed, ClipHidden, TurretNodes?, AtBone? }
                           ├─ Dressed.nodes: handles to its scene's nodes, its descendants; despawn with it
                           └─ AtBone.host: handle to a sibling model; a host gone leaves it for its draw to remove
```

| Location | What | Verdict |
| --- | --- | --- |
| `apps/client/src/view/terrain_view.rs:42` | `Arc::clone` of `ClientPackages.packages` | Remove: `draw` reads no package once `ClientLoad::read` composes the image |
| `apps/client/src/view/package_source/mod.rs:38,66` | `models: Arc<Semaphore>`, `Clone` | Remove: plain `Semaphore`, `SemaphoreGuard<'a>` |
| `apps/client/src/view/package_source/mod.rs:105` | `AssetReaderError::Io(Arc<io::Error>)` | Keep: Bevy's error type fixes it |
| `apps/client/src/view/package_source/mod.rs`, target | `packages: Vec<Arc<PackageReader>>`, each cloned from its `Package`'s `files` | Keep: two holders, the mode's `Package` on the frame thread and the asset source on the IO task pool, and the source is `'static` in Bevy's `AssetServer`, so neither can borrow from the other |
| `apps/client/src/view/package_source/tests.rs:151-195` | a test loader's `Arc<AtomicUsize>`; `Arc::clone(&source.models)` | Keep the counter, a loader is `'static`; the semaphore's clone goes, the test asserts the counter's peak |
| `apps/client/src/view/client_data/mod.rs:89` | `ClientFilesPlugin { packages: Arc<ModePackages> }` | Keep: the `Arc` the match's `ClientPackages` holds; a plugin is `'static` |
| `apps/client/src/view/unit_looks/mod.rs:226-294,926-930` | `LookModel.bone`, `upgrades`, `rounds`, `NodeNames`, `LookNodes.names`, `turret`, `turret_pitch` | Remove: `NodeAt`, owned boxes, `LookScenes` |
| `apps/client/src/view/unit_models/mod.rs:69,86,665-691,797` | `AtBone.bone`, `NamedNodes.names`, `Arc::ptr_eq` | Remove: `NodeAt`; identity as "same list" is what sends every state change down the slow path |
| `apps/client/src/view/look_states/draw_show.rs:392,409` | `Arc::clone(bone)` | Remove with `AtBone.bone` |
| `apps/client/src/view/unit_looks/mod.rs:946`, `apps/client/src/view/unit_models/tests.rs:590,608` | test helpers building the above | Follow the types |
| `Handle<…>` clones in `ModelScenes`, `LookClips`, `MatchSounds`, `Palette`, `GroupMesh` | Bevy's asset handles | Keep: one keeper each; none is serialized |

#### The client's UI and the small apps

```
campfire-mcp, one thread
main
└─ shared Arc<Games>: main and each clone of GameTools that rmcp makes for a request
   └─ owns std Mutex<GameTable>, never held across an await
      └─ owns BTreeMap<GameHandle, GameClient>     handle: a removed handle is no key, GameFailure::UnknownHandle
         └─ GameClient owns mpsc::Sender<GameCommand>
            channel, capacity 16; at the bound the caller's send waits
            ════ task boundary ════
            GameProcess, owned by its task
            ├─ owns Child, ChildStdin, LineReader<ChildStdout>, LineReader<ChildStderr>
            ├─ owns pending: one oneshot::Sender for each call; at limits.pending an Ask is answered Busy
            ├─ owns EventRing: at EVENTS the oldest event goes
            └─ owns Stopping: the kill's time and the oneshot of each caller that waits for the end

campfire-client
launch
├─ shared Arc<ModePackages>: SimClientPlugin, ClientPackages, the local server's thread
├─ shared Arc<Signer>: the main key, by 08-sessions.md, *A key has one owner*
├─ owns ConsoleStdio, opened before the load, moved into the App
├─ owns Connection
│  └─ Local owns LocalServer ════ thread boundary ════ shared Arc<Pace>, Arc<ClientDir>, Arc<Mutex<LogSeen>>
└─ owns App
   ├─ owns ClientPackages { packages, texts: Texts }
   ├─ owns WindowKeeps' parts, cloned into LocalKeysPlugin and ReportPlugin as their plugins are added
   ├─ owns AimedCommand while State<InputMode> is Aim
   └─ owns BarLook { bar, tiles }; the fill's entity owns BarFill { shown }
```

| Location | What | Verdict |
| --- | --- | --- |
| `apps/client/src/client_packages.rs:10,16,19`, `lib.rs:101,137`, `connection.rs:45,98,105`, `client_module.rs:125,245,323` | `Arc<ModePackages>` | Kept: the app and the local server's thread read one loaded mode. |
| `apps/client/src/client_packages.rs:11,20` | `Arc<Texts>` | Plain `Texts`: made once, read by borrow, never cloned. |
| `apps/client/src/local_keys.rs:21,26,30`, `connection.rs:34,102,108,174` | `Arc<Pace>` | Kept: both threads set and read it, by 08-sessions.md, *The pace sets the tick rate*. |
| `apps/client/src/client_module.rs:113,127,307`, `connection.rs:137` | `Option<Arc<Pace>>` beside `Option<ClientLayout>` | `WindowKeeps::Local { data, pace }`. |
| `apps/client/src/connection.rs:29,33,97,115,121,124,145,146` | `Arc<ClientDir>` | Kept: the connection and `SimClientPlugin` hold the locked directory. |
| `apps/client/src/connection.rs:46,100,111` | `Arc<Mutex<LogSeen>>` | Kept: the log's tap writes it from any thread. |
| `apps/client/src/lib.rs:109` | `Arc<Signer>` | Kept, by 08-sessions.md, *A key has one owner*. |
| `apps/client/src/client_module.rs:448,449`, `test_app.rs:88,90`, `hud/tests.rs:33`, `command_panel/tests.rs:321` | fixtures | Kept: they build what production holds. |
| `apps/server/src/main.rs:96` | `Arc<KeyFile>` | Kept: the socket's links and the session sign with it. |
| `apps/server/src/opening/mod.rs:66,216` | `Arc::new(setup.packages)` | Kept: net's openings take the mode shared. |
| `apps/mcp/src/main.rs:53,55`, `game_tools/mod.rs:38,177` | `Arc<Games>` | Kept: rmcp clones the handler, and `main` stops the games after it. |
| `apps/mcp/src/game_tools/mod.rs:169` | `Arc<JsonObject>` | Kept: `Tool::new` takes it so. |
| `apps/mcp/src/games.rs:29,30,71,72,104,117,120` | `tokio::sync::Mutex<BTreeMap<u32, Arc<GameProcess>>>`, `AtomicU32` | `std::sync::Mutex<GameTable>` of `GameClient`s, the counter inside. |
| `apps/mcp/src/game_process.rs:31-35,96-115,236,237` | tokio `Mutex` on the input, `Arc<Mutex<GameState>>`, `Arc<Notify>`, `Mutex<Option<oneshot::Sender>>`, `AtomicU64` | Fields of `GameProcess`, owned by its task. |
| `apps/mcp/src/game_process.rs:96,137` | `oneshot` of the opening and of a reply | Kept: one answer to one waiter. |

#### The importer's file formats

```
Install                                   (outside this part) owns each archive's InputRanges and its BigArchive
└─ BigArchive                             owns Vec<BigEntry>; borrows &InputRanges for the call of read
entry bytes: Vec<u8>                      owned by the converter's caller, one read a file; every reader borrows them
├─ ZeroHourMap::read                      borrows the packed bytes for the call
│   ├─ Cow<[u8]> unpacked                 owns at most MOST_UNPACKED_BYTES, dropped when read returns
│   └─ ZeroHourMap                        owns MapHeights, Terrain, Vec<MapObject { template: String, .. }>, Lighting
├─ W3dFile::read                          borrows for the call; W3dFile owns its Hierarchy, Hlod, W3dMesh, W3dAnimation
│   └─ W3dChunks, W3dFields, ByteCursor   borrow the bytes, own nothing; records borrows from the bytes
├─ TextureFile<'a>::read                  Dds borrows its blocks from the bytes; Tga owns its RGBA
├─ WavFile<'a>::read                      borrows its data chunk; decode returns an owned Vec<i16>
└─ *Ini::read(&mut self, bytes)           each table owns its entries; IniText and IniLines live for the call
    └─ ObjectFiles -> finish -> ObjectIni owns Vec<IniObject>; handle ObjectId: index into it, made only by the
                                          table, never removed, so none is stale
AnimationBuilder<'a>                      (consumer) borrows &'a W3dAnimation; owns its GlbBuilder until build returns it
GlbBuilder                                owns document: Root, runs, textures
├─ MeshGeometry                           owns its merged vertices; borrows &mut GlbBuilder for the call of write
└─ ModelBounds::of                        borrows &Root from GlbBuilder::document for the call
no thread boundary inside the part: each reader runs on its caller's thread with bytes that thread owns
```

| Location | What | Verdict |
| --- | --- | --- |
| `apps/import/src/zero_hour/format/`, `apps/import/src/gltf/`, `apps/import/src/texture/` | no `Rc`, `Arc`, `RefCell`, `Mutex`, static, thread-local or channel | Nothing to replace: the word `channel` in `w3d/w3d_animation/` names a W3D animation channel. |

#### The importer's conversion

```
main
└─ ZeroHour                         owns Install, &'static GameVersion
   └─ Install                       owns Vec<Archive>, BTreeMap<ArchivePath, Located>
      └─ hashed()                   ── thread boundary ── &Install borrowed by the workers of Parallel::map_job
                                    for the call; each returns its HashedArchive by value; no channel
ZeroHour::write (stack)
├─ rules: WrittenPackage            owns its fingerprint; shared Arc<KeptSource>
├─ game: ZeroHourRules              owned; borrowed for 'r by GameWrite and every stage
├─ GameWrite<'r>                    borrows &Install and &ZeroHourRules for 'r; owns PackageWriter
│  └─ write() locals
│     ├─ Stores                     owns NameBook, Additions, Modifiers, LossLog; lent &mut to one stage at a time
│     ├─ ModelWriter<'r>            owns ModelAssets, the parsed W3D files, both dropped as look_units ends;
│     │                             borrows &mut ConvertedModels and &mut Stores for look_units
│     ├─ ConvertedModels            owned from look_units to write_models; each file moved out by take()
│     ├─ ImportNames ─▶ ProductionNames ─▶ ProjectileNames ─▶ ImportedTypes      moved, typestate
│     ├─ ImportedLooks, WrittenMaps, SkirmishStart, each stage's result           owned; borrowed by ModeImport
│     └─ ClientUnits, EffectsFile   owned; borrowed by write_models for files()
├─ written: GameWritten             owns the game's WrittenPackage, the maps, the roads, Vec<ImportLoss>
└─ WrittenPackages<'_>              borrows both WrittenPackage for the load check
   └─ ModeRead                      owns each package's PackageFiles, which holds its Arc<KeptSource>
```
| Location | What | Verdict |
| --- | --- | --- |
| `apps/import/src` production code | no `Rc`, `Arc`, `RefCell`, `Cell`, `Mutex`, `static mut` or `thread_local!` | nothing to replace |
| `session/package-disk/src/package_writer/mod.rs` (new) | `Arc<KeptSource>` | kept: `PackageFiles::read` takes its source as `Arc<dyn PackageSource>` and the reader keeps it for reads on demand |
| `apps/import/src/zero_hour/tests.rs:2`, `:549` | `Arc::new(ProjectileDeliveryData::one(..))` | test only: the expected value of the engine's `ActionData::delivery`; the importer shares nothing |
| `apps/import/src/zero_hour/sound_import/tests.rs:1`, `:78` | `RefCell` | test only, kept: two closures of one test record into one list; the closures are the stage's seam to the install and the writer |
| `apps/import/Cargo.toml:93` | serde's `rc` feature | nothing in this crate serializes through a pointer; removed with the other 43 in *Serde without rc* |

#### The rules tests, the checks and the workspace

```
campfire-rules: the_workspace_keeps_every_rule            (one thread reads, 53 rules on campfire-threads workers)
└─ Workspace                                     owns; each rule borrows &Workspace for its run
   ├─ crates: Vec<Crate>                         owns each CargoManifest
   ├─ root: WorkspaceManifest                    owns
   ├─ cargo_config: CargoConfig                  owns
   ├─ clippy: ClippyFiles                        owns the texts
   ├─ sources: OnceLock<Vec<SourceFile>>         owns, filled by the first rule that asks
   │  └─ SourceFile: text, analysis, production, library, findings: OnceLock<FileFindings>
   │     └─ FileFindings: + named: NamedCrates, traits, crate_trait_names, error_bindings
   └─ texts: OnceLock<Vec<SourceFile>>           owns, filled by the first document rule

campfire-lan-check: main
├─ LanMatch<'a>                                  borrows Binaries, the run's directory, the scripts, for the play
│  └─ ProcessGroup                               owns every Child of the match; Drop stops them
└─ RunVerifier<'a>                               borrows the executable and the directory for one verify
   └─ ProcessGroup                               owns the verifier's Child for that verify

campfire-zero-hour-check: a play
└─ FixedSession                                  owns ModePackages
   └─ MatchPlay<'p>                              owns FixedMatch, TickBots, DuePayloads;
                                                 borrows &'p Books and ReplayRecord<'p> from the session's packages
```

| Location | What | Verdict |
| --- | --- | --- |
| `test/rules/src/source_file.rs:3, 60-65, 83-86` | `OnceLock` of `analysis`, `production`, `library`, `findings` | Kept: each a result computed once from the file's one text and read by parallel rules; not serialized. |
| `test/rules/src/workspace.rs:3, 272, 316` | `OnceLock<Vec<SourceFile>>` | Kept: one owner, filled on first use, as half the rules read manifests alone; `texts` takes the same form. |
| `test/rules/src/parsed_code.rs:1, 16-18, 27-29` | `OnceCell` of `tokens`, `file`, `paths` | Kept: a parse on demand behind the text prefilters, on one thread, within one pass. |
| `test/rules/src/allowlist.rs:1, 10, 17` | `Cell<bool>` marks of used entries | Kept: local to one rule on one thread; `unused()` is what fails a stale exception. |
| `test/rules/src/bans.rs:893-917` | `thread_local!` | No state: the words stand in sample strings of the exemption rule's test. |
| `source/checks/zero-hour-check/src/match_play.rs:2, 98, 278` | `books: Arc<Books>` | Replaced by `&'p Books`: the play already borrows its packages for `'p`. |

### Call graph

One tree an entry point, through the target's functions.

#### The deterministic core and the test harness

```
SimWorld::step(&mut World)
└─ World::run_schedule(SimUpdate)
   ├─ SimSystems::{Inputs .. Vision}
   │  ├─ SimRng::open(stream, id) -> Rng
   │  │  ├─ Rng::below(NonZeroU64) -> u64
   │  │  └─ Rng::pick(NonZeroUsize) -> usize
   │  ├─ Variation::draw(&World, StableId, UnitType) -> Option<Variation>      NonZeroU64::new(count)?
   │  ├─ Metric::order(Placed, Distance, Placed) -> Ordering
   │  ├─ Placed::comes_closer(Vec3, Vec3, Distance) -> bool
   │  │  └─ Approach::of -> Approach::point_order(u128, u128) -> Ordering      at a path's ends
   │  ├─ Vec3::step_toward(Vec3, Num) -> Vec3                                  asserts step ≥ 0 in every build
   │  ├─ DueIndex<P>::push(Tick, StableId, Entity)                             asserts a real entity in every build
   │  └─ BuildPlaces::nearest(PlaceSearch) -> Option<GroundPoint>
   │     └─ GridSearch::nearest(&GridOrder, passes) -> Option<Vec3>
   └─ script call `room_near`:
      NavigationColumn::room_near(&View, &GridOrder, RoomSearch, &[IndexedBody]) -> Option<Vec3>
      └─ GridSearch::nearest(&GridOrder, passes) -> Option<Vec3>

World built for a match
└─ SearchOrder::new() -> SearchOrder                                           [alloc] once: 51,433 steps sorted

Load of a package
├─ Distance: Deserialize -> Distance::try_from(Num)                            ! NegativeDistance, as serde's error
└─ script argument: <Distance as ScriptArg>::take(Num, ctx) -> Checked<Distance>   ! ApiError::NegativeRadius

SimWorld::state_hash(&World) -> StateHash
└─ StateRegistry::combine(&World, Option<&mut Vec<TypeHash>>) -> StateHash     [alloc] one scratch a call
   └─ for each Entry: encode(&World, &mut Vec<(StableId, Entity)>, &mut dyn Sink)
      ├─ holders below entities / SPARSE_DIVISOR: archetypes that hold C -> scratch -> sort by id -> encode
      └─ else: EntityIndex::iter × World::get::<C>

harness
├─ FixedSession::start() -> FixedMatch                                         [I/O] the packages, once a process
├─ MatchRecord::tick(&mut Match)
│  ├─ ReplayRecord::tick -> CopyCheck::check: StateCopy::follow, hash_by_type of the copy and of the match
│  └─ Golden::record(&Match, StateHash)
├─ Golden::record(&Match, Match::state_hash())                                 a golden with no copy
└─ ReplayRecord::assert_segments_replay(&SessionLog, &[Vec<u8>])               each segment on a free core
```

#### Files, packages and the base crates

```
ModePackages::at(place: &impl PackagePlace, map: Option<&MapName>) -> ModePackages            ! LoadError
├─ ModeRead::at(place) -> ModeRead                                                             ! LoadError
│  ├─ PackagePlace::files(&self) -> PackageFiles                                               ! ContentError
│  │  └─ PackageFiles::read(Box<dyn PackageSource>)
│  │     ├─ PackageSource::read_index() -> Vec<u8>            [I/O] one bounded read           ! ContentError
│  │     ├─ FileIndex::decode(&[u8]) -> FileIndex                                              ! ContentError
│  │     ├─ PackageReader::open(Arc<FileIndex>, Box<dyn PackageSource>) -> PackageReader       ! ContentError
│  │     │  └─ PackageSource::holds(index path, then index.paths()) -> Vec<bool>
│  │     │                                                    [I/O] each directory listed once ! ContentError
│  │     └─ PackageReader::read_row(path, row) -> Vec<u8>     [I/O] manifest, data, scripts, locale ! ContentError
│  ├─ the same for place.join(&DependencyPath), once a dependency
│  └─ ModeBase::read(PackageFiles, ModeManifest, Vec<(PackageName, PackageFiles)>) -> ModeBase ! LoadError
│     ├─ ModeBase::holder(&[Dependent], &ScriptSource) -> PackageIndex, per list script and bot ! LoadProblem
│     └─ PackageFiles::into_reader() -> PackageReader, the eager bytes dropped
└─ ModeRead::on(map) -> ModePackages                                                           ! LoadError
   └─ ModePackages::on_map(Arc<ModeBase>, map)
      ├─ PackageReader::read_data, read_binary                [I/O] the map and its heights    ! ContentError
      ├─ LoadCheck::run(ModeParts) -> Books                                                    ! LoadError
      │  ├─ ModeParts::book_input(rate, engine_tags) -> BookInput
      │  └─ Release::checked_books(&BookInput, checks) -> Books                                ! CheckedBooksError
      └─ ModeBase::script_id(holder, path) -> ScriptId, per list script and bot
ModePackages::books(rate) -> Books
└─ self.parts().book_input(rate, engine_tags), then Release::books(&BookInput)

an event on any thread                                                      a log line, per event
└─ LineWriter::write(&[u8]) -> usize
   └─ StreamSender::put(&[u8])            one lock, one extend; full: state.lost += 1; no wait, no [alloc] once grown
[thread Job::Log] StreamShared::write(file)
├─ takes state.bytes and state.lost under the lock; state.writing = true
├─ Write::write_all, Write::flush         [I/O]                             ! StreamError, kept in state.failure
├─ state.writing = false; written.notify_all()
└─ lost(count), when count > 0 -> LinesLost { lines }.log()
a panic on any thread
└─ PanicLog's hook(&PanicHookInfo)
   ├─ Panicked { message, at, thread }.log()
   ├─ StreamSender::drain(PanicLog::DRAIN) -> bool
   └─ the hook std held before
ConsoleStdio::open -> LogTap::start(take) -> tracing::callsite::rebuild_interest_cache()

AppendWatch::take_failure() -> Option<AppendError>                          the journal, per frame
└─ AppendShared::check_hung(Instant::now())            one lock
drop(AppendWriter)
├─ state.pending.closing = true; wake.notify_all()
├─ Worker::leave(), when state.pending.stopped and state.running.is_some()
└─ Worker::drop: joins, unless left

DurableFile::write(path, bytes), SecretFile::create_new, SecretFile::replace                  ! DurableError
├─ DurableFile::write_beside(path, suffix, bytes) -> Temporary
│  ├─ DurableFile::create_temporary(path, suffix) -> (File, Temporary)      [I/O]              ! DurableError
│  └─ File::write_all(bytes), File::sync_all()                              [I/O]              ! DurableError
└─ DurableFile::name(Temporary, path)                  [I/O] rename, sync_dir                  ! DurableError

InputFile::open(path) -> Opened                                                                ! ReadError
└─ NoFollow::open(path) -> NoFollowOpen                [I/O] Unix: open, fstat                 ! io::Error
```

#### The script host and the declarations

```
A script writes state: `unit.state.mark = value`                                      hot: a call
UnitStateAccess::set(&self, ctx: &Ctx, name: &str, value: &ScriptValue) -> Checked<()>
└─ StateSchema::take(&self, field: StateField, value: &ScriptValue) -> Checked<StateValue>     ! Box<EvalAltResult>
   └─ StateDecl::take(&self, value: &ScriptValue) -> Checked<StateValue>                       ! Box<EvalAltResult>
      ├─ an enum: ScriptValue::as_engine(&self) -> &Dynamic, the text's place among `members`
      └─ StateValue::from_value(kind: StateType, value: &ScriptValue) -> Checked<Self>         ! Box<EvalAltResult>
         └─ StateValue::of_kind(kind: StateType, value: &ScriptValue) -> Option<Self>
            └─ ScriptValue::as_engine(&self) -> &Dynamic       [alloc] one buffer for a text or a list, none else

A script reads state: `ctx.state.phase`                                               hot: a call
StateSchema::read(&self, field: StateField, value: &StateValue, view: &View) -> ScriptValue
└─ StateDecl::read(&self, value: &StateValue, view: &View) -> ScriptValue
   ├─ StateDecl::member(&self, at: u8) -> &str
   ├─ View::member_text(&self, member: &str) -> ScriptText     [alloc] at the first read of a text, none after
   └─ StateValue::to_value(&self, view: &View) -> ScriptValue  [alloc] for a text or a list

A call copies state into what it keeps                                                hot: a call
UnitsCall::commit(&mut self, world: &mut World)
└─ UnitsColumn::write(view: &View, row: usize, field: StateField, value: &StateValue)
   └─ StateValue::clone_from(&mut self, source: &Self)         no allocation once a buffer has grown
ModifierHandle::new(spare: Option<Self>, setup: HandleSetup, state: impl IntoIterator<Item = &StateValue>) -> Self
└─ StateValue::clone_from(&mut self, source: &Self)            over the fields a spare handle holds

A match installs its script resources                                                 once
View::new(rate: MatchRate, visibility: Visibility, read: fn(&mut World)) -> View
Ctx::new(view: View) -> Ctx
Ctx::host(&self, per_call: NonZeroU64) -> ScriptHost
├─ View::meter(&self) -> &CallMeter
└─ ScriptHost::metered(per_call: NonZeroU64, meter: CallMeter) -> ScriptHost

A hook runs                                                                           hot: a call
ScriptHost::call(&mut self, budget: &mut Budget, script: ScriptId, hook: &str, args: impl FuncArgs)
    -> Result<Dynamic, ScriptError>                                                   ! ScriptError
├─ CallMeter::start(&self, allowed: u64)
├─ the engine's call                                           [alloc] Rhai's state of a call and its copy of the tag
│  ├─ progress callback: CallMeter::count(&self, operations: u64), CallMeter::spent(&self) -> u64,
│  │  CallMeter::allowed(&self) -> u64
│  └─ a list of the view: TargetIndex::find(&mut self, rows: &ViewRows, query: TargetQuery<'_>,
│     (seen, meter): (impl Fn(&ViewColumns, usize) -> bool, &CallMeter)) -> &[usize]
│     └─ CallMeter::charge(&self, steps: u64)
└─ Budget::spend(&mut self, min(CallMeter::spent(&self), per_call))

A package's script is checked at the load                                             once a script
ScriptFacts::read(host: &ScriptHost, source: &str, api: &ScriptApi) -> Result<ScriptFacts, CompileError>
├─ ScriptHost::parse(&self, source: &str) -> Result<AST, CompileError>                ! CompileError
└─ ScriptFacts::of(ast: &AST, api: &ScriptApi) -> ScriptFacts
   ├─ FunctionScopes::of(ast: &AST, api: &ScriptApi) -> FunctionScopes
   ├─ walk 1: FunctionScopes::place(&self, path: &[ASTNode<'_>]) -> usize, FunctionScopes::at_mut(&mut self, place: usize)
   ├─ walk 2: FunctionScopes::place, FunctionScopes::at(&self, place: usize) -> &FunctionScope, the part of that place reads
   └─ ScriptFacts::append(&mut self, part: ScriptFacts), each part in the order of the scopes

A manifest is read                                                                    [I/O] by the caller, once
serde ─ ScriptLimitsData (derived, unknown keys refused)
└─ ScriptLimits::try_from(data: ScriptLimitsData) -> Result<ScriptLimits, LimitsError>  ! LimitsError
   └─ ScriptLimits::new(data: ScriptLimitsData) -> Result<ScriptLimits, LimitsError>    ! LimitsError
```

#### Units, players and visibility

```text
Spawner::spawn(world, at: SpawnAt, parts) -> Entity                       [per spawn]
├─ SpawnAt::spawn::<BodyUnit, B>(at, world, BodyUnit, parts) -> Entity
│  ├─ assert MatchNames::has_allegiance(at.side)
│  ├─ UnitStates::initial(book, unit_type)                                [alloc: the unit's state values]
│  ├─ NewUnitStates::take(id, &mut states)
│  ├─ TagBook::is_avatar(unit_type) -> bool
│  ├─ Variation::draw(world, id, unit_type) -> Option<Variation>
│  └─ World::spawn_empty + SpawnParts::give                               one move between archetypes
│     └─ hook TagBook::give_tags -> TagBook::unit_tags, TagBook::is_avatar
└─ SpawnCallbacks::run(world, &[entity])                               the batch of one, as navigation's SpawnBatch declares it
DeliverySpawner::spawn(delivery: NewDelivery, make) -> Option<StableId>   None when the source is gone
└─ Commands::queue(move |world| SpawnAt::spawn::<DeliveryEntity, B>(at, world, DeliveryEntity, parts))

View::read -> ViewReader::read(world)                                     [before each script phase; hot]
└─ read_into(world, rows)
   ├─ read_rows(world, rows, Fill::Changed)
   │  ├─ begin_read(world, rows, fill) -> Fill
   │  ├─ touch(world, rows.units(), fill)                                 sorts `removed` and `touched`
   │  ├─ mem::swap(rows.units_mut(), &mut self.before)
   │  └─ per touched unit: CoreSource::row, FillRow::fill | keep          no alloc once the buffers have grown
   ├─ with debug assertions: read_rows(world, rows, Fill::Every), assert rows.units() == before
   └─ before.clear()
ViewReader::read_plain(world) -> read_rows(world, rows, Fill::Changed), before.clear()      [internals]
observers part_removed | disabled | enabled -> removed.push(id) unless removed.last() == Some(&id)
ViewReader::add_source(world, fill)                                       [install]
└─ observe_removals(world, components) -> one Observer per component not in `observed`

load: Variations::book(cx) -> Result<ById<UnitType, Variations>, BookError>        ! BookError
└─ per type: Variations::new(bodies) -> Result<Variations, UnitTypeError>          ! UnitTypeError
   └─ fold BodyShape::covering(bound, body) -> Option<BodyShape>
Units::bodies(cx) -> Variations::bound() -> BodyForm                               a field read

capability systems: TickCommands::<A>::for_each(apply)                    [per tick]
└─ apply(TickCommand) -> OrderedUnits::controlled(&order) | for_each_mut(&order, apply)
   └─ carriers(index, leaders, unit, named) -> named.binary_search(spawn)
bots: BotView::listed -> PlayerUnits::listed(slot, ids, out)              [per bot order]
└─ per id: EntityIndex::get(id) -> Query::get(entity) -> out.push(id); then out.dedup()

UnitsSystems::End: UnitTicks::end_lifespans                               [per tick; installed by `cx.server`]
restore: Player::check(world, entity) -> MatchNames::plays_for(slot, team)
```

#### Actions and value types

```
commit of a resolved action (abilities, combat, production; once an action)
  Cooldowns::of(&mut SlotTimes, Option<&mut PlayerCooldowns>).commit(SlotCommit)
  exclusive code: Cooldowns::with(&mut World, Entity, |&ActionSlots, Cooldowns| …) -> Option<R>

toggle turned off (abilities, Casts::start_casts)
  Cooldowns::of(…).cool_down(slot, action.cooldown_holder.kept(id), ready_at)

script effect AbilitiesEffect::CutCooldown (at a call's end)
  Cooldowns::with(world, entity, |slots, cooldowns| cooldowns.cut(slots, &ActionBook, SlotSelect, Cut, now))
  ├─ Cut::of(at, now) -> Tick                          for each picked slot's ready tick and next charge
  └─ PlayerCooldowns::cut(ActionId, Cut, now)          once for each picked action its player keeps

order and start of a cast (orders, then abilities, each tick an order waits)
  ActionProgress::order(slot, ActionTarget, &mut ProgressDues)
  ActionProgress::ordered(&ActionSlots, &ActionBook, ActionKind) -> Option<SlotAim>
  SlotTimes::start(ActionCheck, Option<StartFrom>) -> Option<StartChecked>
  └─ CheckedAction::clamp(from, shape, &Targets)       one bisection, at most 64 reach tests
  ActionProgress::approach()  |  ActionProgress::begin(&CheckedAction, Vec3, Tick, Ticks, &mut ProgressDues)
  ActionProgress::release(Tick, &mut ProgressDues)     of a charge under way

aim (combat, orders)
  ActionProgress::set_attack_target(Option<AttackTarget>, &mut ProgressDues)
  ActionProgress::set_turret_target(Option<StableId>, &mut ProgressDues)
  ActionProgress::choose_weapon(Option<u8>)  ·  ActionProgress::begin_pre_attack(slot, done_at)

channel step (abilities, at a channel's tick)
  ActionProgress::step_channel(Tick, &ActionBook, &mut ProgressDues) -> ChannelStep

effect list of a resolve, a hit or an end
  EffectListBook::queue(&World, ListCall, &Ctx) ! CallError
  └─ EffectListBook::of(ListsOf) -> &[EffectSpec] → ListedSpec::queue(ListedAt, &mut Frame, &View) ! CallError

slots change (mode grant, items)
  SlotsMutItem::grant(SlotKind, &[ActionId], Option<Rank>)     asserts the limit
  ActionSlots::first_of(SlotKind) -> Option<u8>  →  SlotsMutItem::fill(u8, Option<ActionId>, &mut ProgressDues)

load (once a match)
  ActionLoad::build(&BookCx) ! BookError
  ├─ ActionParts::of(&ActionData, PackageIndex, u8, MatchRate, &ActionNames) ! ActionError
  ├─ ActionBookBuilder::load(&ScriptBook, PackageAction) -> ActionId
  └─ EffectListBuilder::push(ActionId, &ActionData, EffectNames) ! ActionError
  ActionBookBuilder::build() -> ActionBook  ·  EffectListBuilder::build() -> EffectListBook
  ActionLoad::book(&BookCx) ! BookError  ·  ActionLoad::effects(&BookCx) ! BookError       one Arc clone each

restore (the state registry's check of each component)
  Projectile::check(&World, Entity) -> bool            asks EffectListBook::has_launch for a carried launch
```

No call of the partition does I/O, and none allocates on a tick's path: `Holds::hold_charges` keeps its three scratch
vectors in `Local`s.

#### Stats, items and abilities

```
a stage that holds modifiers
├─ ActionPassives::want | TypePassive::want | PlayerGrants::want | UpgradeGrants::want | ItemHolds::want_items
│    ├─ Revisits::read_into(&mut changed, &mut again)                 (the two players' sources)
│    └─ Grants::of(entity, id) -> UnitRun; UnitRun::push(Grant)       folds by (modifier, from, hold)
├─ GrantPass::run
│    ├─ Grant::change(&Modifiers, StableId) -> Option<GrantChange>
│    ├─ Apply(rank) | Rank(rank) → ModifierBook::application(at, adding) → CarriedMut::apply(application)
│    ├─ Join    → CarriedMut::join(modifier, from, hold)
│    └─ Release → CarriedMut::release(modifier, from, hold)
├─ HeldPass::run
│    ├─ CarriedMut::release_held(kept)
│    └─ each held entry: kept by Hold::Held → nothing; an instance → CarriedMut::join(.., Hold::Held);
│       none → CarriedMut::add(&book, at, adding)
└─ Refresh::run: visits empty after LiveCarriers::join_sources → return; else LiveCarriers::forget, the refresh

ctx.add_modifier(unit, id[, ms]) -> Checked<ModifierHandle>           ! ApiError, StatsRefusal
└─ StatsColumn::check_way ! StatsRefusal → StatsColumn::applied_handle -> ModifierHandle → Frame::queue
m.stacks = n -> Checked<()>                                           ! StatsRefusal::{NegativeStacks, StacksAboveMax}
└─ StatsColumn::with_spec(view, id, |spec| spec.max_stacks)
Frame::apply(world)
├─ StatsEffect::Add    → Stats::add_modifier(world, add) → World::resource_scope → HeldModifierAdds::add
│                        → CarriedMut::add → Modifiers::apply
├─ StatsEffect::Remove → CarriedMut::with_unit(world, carrier, |carried| carried.remove(id, source))
├─ StatsEffect::Purge  → CarriedMut::with_unit(world, carrier, |carried| carried.purge(..))
└─ commit AfterEffects → CarriedMut::with_unit(world, carrier, |carried| carried.write(id, source, stacks, state, now))
Stats::apply_unending(world, target, id, source) → Stats::add_modifier(world, add)

TradeOrders::trade_items, each order, each unit
├─ Swap → Inventory::swap_with(from, to, carrier)                     reads no resources, notes nothing
├─ Buy  → Shopping::serving -> Option<&Shop> → Shopping::purchase -> Option<Purchase>
│         → PlayerResources::add → Inventory::complete → Inventory::follow
└─ Sell → Shopping::serving -> Option<&Shop> → Shopping::sale(shop, stack) -> Option<i64>
          → PlayerResources::add → Inventory::take → Inventory::follow
          an order that fails a check is dropped: items.md, *Orders in input order*

Casts::start_casts   → CastReads::blocked; CastReads::check(.., CheckRank::Slots, ..) → SlotTimes::start
                       → ActionProgress::begin (records the checked rank)
Casts::collect_casts → CastReads::blocked → Due<CastDue>
Casts::resolve_casts → Casts::resolve → Casts::prepare → CastReads::check(.., CheckRank::Started(rank), ..)
                       → SlotTimes::start -> Option<StartChecked> → ScriptBatch::answer   ! CallError, recorded
                       → ActionProgress::complete_cast → SlotTimes::commit(SlotCommit::cast(..))
Casts::predict_casts → CastReads::blocked; CastReads::check(.., CheckRank::Started(rank), ..) → the same commit
Channeling::run | Channeling::predict_channels → ChannelRead::of → ChannelRead::step -> ChannelStep
Toggles::run_toggles(.., ResMut<ToggledOn>)
```
No call here does I/O; the passes fill buffers they keep.

#### Combat, projectiles and interaction

```
load
├─ WeaponNames::weapon(&AttackData) -> Weapon                      ! BookError
│  ├─ rule(&AttackData)                                            ! CombatDataError
│  ├─ at_ranks(at) ── PerRank::try_new(ranks, at) -> PerRank<T>    ! CombatDataError
│  └─ streak(&StreakData) -> Streak ── Stages::new(stages)         ! CombatDataError
├─ RangeBonus::book(cx) -> ById<ActionId, RangeBonus>              ! BookError
├─ ArmorBook::build(cx) -> ArmorBook                               ! BookError
├─ ProjectileData::deserialize ── ProjectileData::new(speed, width, hits, flight)   ! ProjectileDataError
├─ ProjectileSpec::of(&ProjectileData, tags, rate) -> ProjectileSpec               ! UnknownName
└─ Interaction::rule(cx) ── enter_rule(cx, package, &EnterData)    ! EnterError
tick, server
├─ Act      Attacks::start_attacks ── one LazyCell<RangeFit> for each attacker
│            └─ ActionProgress::schedule_attack(slot, now, now.after(windup), dues)
├─ Act      Containers::land(Landers: (&StableId, &Riders, &mut Boarding, &Position, &mut FlightGoal, &UnitType))
│            └─ Boarding::boarders_mut().retain_mut(…), Riders::any_leaves() -> bool, Boarding::set_lands(bool)
├─ Move     Flying::fly ── TickFlights::fly(targets, aloft) -> bool, one match of (Flight, FlightState)
│            ├─ homing(targets, aloft, target, &mut HomingState) -> bool
│            ├─ line(targets, aloft, Line, aimed, &mut LineState) -> bool
│            ├─ curve(targets, aloft, CurveFlight, &mut CurveState) -> bool
│            ├─ steered(targets, aloft, SteeredFlight, &mut SteeredState) -> bool
│            └─ end_on(fired, targets, struck: StableId, hit: Hit) ── reach(fired, Reached::Hit(struck), hit),
│                 reach(fired, Reached::End, Hit { position: the struck unit's center, ..hit })
├─ Hit      Attacks::take_hits ── UnitsNear::visit_near(point, splash.reach(), …) ── PassQueue::push_damage(damage, now)
│           Attacks::strike ── InProgress::started() -> Option<Tick> ── times.commit(SlotCommit { ready_at, .. }, None)
└─ Resolve  DamagePass::drain
             ├─ damageable(world, id) -> Option<Entity>
             ├─ armored(world, entity, damage) ── ArmorBook::of_unit(world, entity) -> Option<Armor<'_>>
             └─ deal(world, damage, scratch) -> Landed
                 └─ World::resource_scope::<EntityIndex, _> ── RecentAttackers::record(source, now, &index, kept)
order (observer)
├─ UseOrders::ordered ── Using::entry ── Boarding::board(id)
├─ Containers::ordered ── Riders::let_out_each(|rider| …) -> bool ── UnitDues::push
└─ InteractionEffect::Enter ── Riders::enter(world, rider, container) -> bool ── Boarding::wait | Riders::take
restore
└─ SimComponent::check of Riders, Boarding, FlightState, ShotStreak; ActionProgress::fits   (each returns bool, none panics)
```

No call of the three crates does I/O, and none of the calls of a tick above allocates.

#### Navigation, vision, areas and airfields

```
load
AirfieldSpec::book(cx) -> ById<UnitType, AirfieldSpec>                 ! BookError
└─ AirfieldSpec::of(&AirfieldData, places) -> AirfieldSpec             ! AirfieldDataError
SortieSpec::book(cx) -> ById<UnitType, SortieSpec>                     ! BookError
└─ ForcedStep::of_speed(taxi_speed, rate), ForcedStep::new(acceleration a tick) -> Option<ForcedStep>

match start
Mode::start(world)
└─ Spawner::spawn_all(world, |batch| each placed: batch.unit(at, parts)) -> ()
   └─ SpawnCallbacks::run(world, &[Entity])                            each capability's hook once
      └─ Navigation::make_room(world, &[Entity])
         ├─ run StaticTrackingRun                                      once: one take, BodyIndex::update, PathingGrid::update
         └─ RoomMaking::make_room(In<Vec<Entity>>) -> ()               BodyIndex::any_near; RoutePlanner::stand_at -> Scan

tick, Move
RoutePlanner::begin(ResMut<RouteBudget>) -> RouteBudget::begin_tick()
Routing::plan_routes(…, ResMut<RoutePlanner>, ResMut<RouteBudget>)
└─ RouteAsks::plan -> RoutePlanner::plan(walkable, start, goal, &mut waypoints) -> Planned; budget.count(planned.work)
   └─ Walkable::blocks_counting(segment, &mut work) -> bool
      ├─ BodyIndex::blocks(segment, walker) -> LineTest                work += rows + bodies
      │  └─ BodyGrid::visit_along(from, to, reach, visit) -> Visited
      └─ Clearance::is_walled(segment, crowd, &mut work) -> bool
   RouteAsks: RoutePlanner::sees(walkable, segment) -> Scan<bool>; budget.count(scan.work)
Steerings::steer(…, ResMut<RoutePlanner>, ResMut<RouteBudget>)
├─ Steering::steer(…) -> a short route while !budget.is_spent()
└─ each aside, by (id, by): if budget.is_spent() { break }
   └─ RoutePlanner::yield_place(walkable, friend, to, passage) -> Scan<Option<Vec3>>; budget.count(scan.work)
ForcedMoves, Fliers, NavigationEffect: RoutePlanner::stand_at / nearest_open -> Scan; budget.count(scan.work)

tick, Collide
Collisions::collide(…)
├─ Ordered::sort(walkers' Keyed) -> &[Keyed]; colliders filled through units.get(entity)
├─ Broadphase::contacts(&[Collider], &BodyIndex) -> &[Contact]         BodyIndex::near; Collider::near(Placed, space) -> bool
└─ up to 8 passes: Collider::part(Other::Walker(&mut other) | Other::Fixed(&body)) -> bool

tick, Vision, a server
Seeing::see(…, ResMut<RefusedReveals>)
└─ each unit: Fog::seen_by -> the teams and its cell; a neutral body in the fog: one pass of the players for that cell
VisionEffect::apply(world, frame)
└─ Reveals::push(reveal) -> ()                                         ! TooManyReveals: RefusedReveals += 1

tick, airfields
Sorties::step(…)
├─ reads SortieInputs, a new home taken by production's `Rehome` as today
├─ Sortie::next(self, &SortieSpec, &SortieInputs) -> SortieStep
└─ applies it: Runways::take / release, ForcedMove::Dash, FlightGoal, Destination::route_to

script
room_near(view, search, spawning) -> Option<Vec3>
└─ GridSearch::nearest(|at| SearchFlood::connects(grid, at, room)) -> Option<Vec3>
```

#### Production, progression and orders

```
combat Dying::decay(world) / units UnitTicks::end_lifespans(world)     exclusive; the tick's batch in a kept buffer
└─ UnitsWorld::remove_units(&batch)
Sales::end_sales / ProductionOrders (a build's cancel) / GatherLoop::despawn_empty_nodes
/ interaction Containers::called_out
└─ commands.queue(|world| world.remove_units(&[entity]))
     └─ UnitsWorld::remove_units(entities: &[Entity])
          ├─ LeaveCallbacks::run(world, entities, Leaving::Match)
          │    └─ Production::leave(world, entities, Leaving::Match)     per entity, in the slice's order:
          │         ├─ TrainQueue::take_paid(dues) -> Vec<ResourceAmount>  → PlayerResources::gain each
          │         ├─ KeptSpawns::fall(world, entity)
          │         ├─ KeptSpawns::lost(world, spawner, id, now, None)     for a unit with SpawnOf
          │         └─ MadeAt::release(unit, held, doors, now) -> bool
          └─ despawn each
interaction Entering::enter / Containers::emptied
└─ UnitsWorld::change_side(entity, owner, team)
     ├─ LeaveCallbacks::run(world, &[entity], Leaving::Owner) → Production::leave → take_paid → gain
     └─ insert team; insert or remove Owner

Orders::check_orders::<S>   (Inputs)
├─ UnitOrders::release_held        per due unit: UnitOrder::give -> Option<GivenOrder>
│                                  → commands.queue(|world| given.announce(world))
├─ UnitOrders::check_player_orders DroppedOrders<OrderDropCause>::start, then per order: open
│                                  OrdersDirective -> Result<UnitOrder, OrderDropCause>: Ok → queue, take; Err → refuse
└─ UnitOrders::apply_player_orders per queued: UnitOrder::give -> Option<GivenOrder> → queued announce
OrdersEffect::apply(world, frame)  UnitOrder::give -> Option<GivenOrder> → GivenOrder::announce(world)
     announce: insert Resetting for a reset; trigger UnitOrdered → ProductionOrders::ordered, interaction's observers

ProductionOrders::apply::<S>   (Inputs; the one walk of TickCommands<ProductionDirective>)
DroppedOrders<ProductionDropCause>::start, then per order: open; per controlled unit -> Result<(), ProductionDropCause>
├─ CancelTrain { place } → TrainQueue::paid(place) → PlayerResources::refund -> bool → TrainQueue::remove
├─ CancelBuild           → BuildSpec::refund → PlayerResources::refund -> bool → queued remove_units
├─ Rally { target }      → Rally::set_if_neq                    (skipped where S::PREDICTS)
└─ Sell                  → TrainQueue::take_paid → gain; Sold   (skipped where S::PREDICTS)
LearnOrders::learn::<F>   (Inputs; the one walk of TickCommands<ProgressionDirective>)
DroppedOrders<ProgressionDropCause>::start, then per order: open
├─ Learn { slot }     → per unit: Learning::learnable -> bool → Points::spend; ActionSlots::learn
└─ LearnPerk { perk } → PerkBook::learn_cost -> Option<u32> → PlayerPoints::spend; PlayerPerks::add
                        (skipped where F::PREDICTS)

Trains::start_trains::<F> → per ordered unit: ById<ActionId, QueuedSpec>::get → match
├─ Train(spec)    → ProductionBooks::admits -> TrainAdmission
└─ Research(spec) → ResearchCheck::refuses -> bool;   then Payer::pay → TrainQueue::push
Trains::finish_trains(world) → per due producer, while TrainQueue::done(now): match QueuedSpec
├─ Train(spec)    → HeldPlaces::free -> Option<u8>; Doors::pass -> Option<Tick>; TrainExit::leave [alloc: one entity]
└─ Research(spec) → Trains::give(world, entity, producer, spec)

ViewColumn::begin for ProductionColumn → one query of the players: copies PlayerSupply and PlayerPower; false
ProductionColumn::queue(unit) → the row's ActionIds → QueuedSpec::train → unit type names; a research is skipped
TrackBook::new(tracks) -> Result<TrackBook, TrackError>   ! PointsTooMany, PlayerPointsTooMany
LevelUps::grant / grant_player → Experience::add → TrackBook::points_to (index) → Points::gain / PlayerPoints::gain
```
No call of the part does I/O. The paths above allocate only where marked.

#### The mode and the capabilities facade

```
ModeHooks::run_timers(world: &mut World)                         each tick, Mode stage
├─ Timers::due(now) -> Option<&Timer>                            none: return before any batch
└─ Calls::scope(world, now, |call|)
   └─ while Timers::due(now) -> Some(timer):  firing = timer.firing(); copy script, name, data
      ├─ call.answer_in::<OnTimer>(script, args) -> ControlFlow<()>      Break: the mode's budget is spent, the timer stays
      │    the call's effects apply inside it: Timers::set, Timers::cancel
      └─ Timers::fire(firing)                                    no timer but the call's own ends
ModeHooks::fire_timers(timers: ResMut<Timers>, tick: Res<SimTick>)       a mode of no on_timer
└─ while Timers::due(now).map(Timer::firing) -> Some(firing):  Timers::fire(firing)

Bounty::pay(world: &mut World, payments: Local<Vec<Payment>>)    each tick with deaths
└─ Bounty::payments(&World, &mut Vec<Payment>)
   ├─ Pays::Amount(amount) -> i64::from(amount)
   └─ Pays::Cost(cost) -> BountyShare::of_cost(cost) -> i64      Num::mul_int_ceil -> i128, clamped
└─ PlayerResources::gain(resource, amount)                       stops at i64::MAX

Victory::follow(world: &mut World, …)                            each tick of a mode with a victory
├─ Victory::count(world, units, counts, &mut Vec<Holding>)       sorted by slot, then team
├─ Victory::holders(&holding) -> impl Iterator<Item = PlayerSlot>        compared with VictoryHolders, then extended in place
└─ debug_assert!: the holders ascend, each once
<VictoryHolders as Deserialize>::deserialize -> VictoryHolders::new(Vec<PlayerSlot>) -> Option<Self>   ! D::Error

ModeCall::begin_batch(&mut self, world: &World)                  each script batch
└─ PlayerStates::refresh(world, &schema.players, players)
   └─ mode_schema::refresh(&mut values, stored)                  StateValue::clone_from for each value;
                                                                 [alloc] only where a text or list outgrows its buffer
ModeCall::begin(&mut self, world: &World, start: &CallStart) -> Result<(), CallError>
└─ StateSchema::merge_state(none, all, &mut state) -> mode_schema::refresh -> StateValue::clone_from
ModeCall::commit(&mut self, world: &mut World)
├─ PlayerStates::commit(world, &schema.players)
└─ StateSchema::split_state(&state, &mut none, &mut all) -> mode_schema::refresh -> StateValue::clone_from,
   then World::commit_mode_fields ×2

Release::modules(v: &mut impl ModuleVisitor)                     the one list, unchanged
└─ M::declare(d: &mut D)                                         D writes what it reads and ignored!(…) for the rest

fails_each(flaws: &[Flaw], load: impl Fn(&[(&'static str, Edit<'static>)]) -> Result<ModePackages, LoadError> + Sync)
└─ Parallel::map(flaws.len(), |at|)
   └─ load(edits)                                                the table's loader closes over its base tree,
      │                                                          which the test read once: PackageTree::of  [I/O]
      ├─ base.clone()                                            a copy in memory, no read
      ├─ PackageTree::edit_all(edits) -> &mut Self               TreeDir::index_at for each package it reached  ! IndexError, unwrapped
      └─ PackageTree::load(&self) -> Result<ModePackages, LoadError>
```

#### The session: protocol, host, runner, bots, console

```
run_session_tick(world)                                     per tick; no state cloned, hashed or serialized
├─ BotDriver::drive(world)
│  ├─ follow_controllers(&Session, tick)                    reads plan.takeover; clones its script once a leave
│  └─ TickBots::play(world, tick, &BotNames(&plan.books), &mut BotServer) -> TickThinks
│     └─ BotServer::send -> Session::serve_bot ! BotInputDrop
├─ SessionLog::seal_tick(journal) -> impl Iterator<PlayerInput>
│  ├─ LogRoom::took_tick(ticks_of_segment)
│  └─ LogEntries::seal(end)                                 pushes a TickEnd only for a tick with entries
├─ world.run_schedule(SimUpdate)
└─ Checkpoints::begin(world) -> bool                        LogRoom::began_segment        [I/O on the snapshot thread]
SessionDir::publish_reports(world)                          last in the frame
├─ Reports::mark(next, journal)                             clones the shape once a report
└─ for due { dir, bytes, shape }: publish_into(data, id, JournalBound { &shape, bytes },
                                               session.seed_for(&shape), file) ! SessionPublishError      [I/O]

Session::record(packet, &mut applied) -> SessionLog::record(packet, &mut Vec<Tick>, journal) ! InputError
├─ StampCount::add(stamp, max) ! StampError                 total: InputSeq
├─ total > InputRules::most_inputs_by(next), or !InputSchedule::admits(..)   => InputError::AheadOfTime
├─ LogRoom::entry_len, has_room                             => InputError::LogFull
├─ SignatureChecks::verifies                                => InputError::BadSignature
└─ LogRoom::took_entry, InputSchedule::schedule -> Tick; then InputAck::fill(first: InputSeq, &[Tick])

SessionDir::restore(data) ! RestoreError
├─ SessionPrivate::decode(bytes) ! TaggedError              SegmentCount refuses a length past 1,024        [I/O]
├─ JournalFrames::stream(file, |record| JournalReplay::apply(record) ! JournalReplayError)                  [I/O]
│  └─ SignatureChecks::{at_record, begin_checkpoint, record_checkpoint, load}
└─ JournalReplay::finish() ! JournalReplayError             the base's record and what follows its boundary

SessionLog::decode(bytes) ! LogError                        PastFileBound first; for a start at a checkpoint:
└─ CheckedCarry::new(&record, cx) ! CarryFlaw               total.get() > rules.most_inputs_by(record.tick)

client  JoinState::start(MatchStart, Hosting) -> StartEffect       ChainHead.next_seq: InputSeq, checked as it decoded
        send_orders: room from InputRules::window()                saturating
        SentInputs::acknowledge(first: InputSeq, &[Tick]) ! InputAckRefused
        JoinState::retry(now, random) -> Retry                      bounded by SessionTimes::patience()
console [stdin thread] ConsoleStdio::read_lines(stdin, &queue)      blocks at LINES_MAX
        ConsoleStdio::take(&mut self, &mut requests) -> MatchConsole::push -> MatchConsole::answer(&World)
        -> MatchConsole::take_replies -> ConsoleStdio::send                                                [I/O]
```

#### Networking

One tree an entry point, through the target's functions.

```
IO thread: EndpointRuntime::run(&self, origin: OsInstant, pass: Pass<Io>, host_wake: &Signal)     network/net-packets/endpoint_runtime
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

#### The client's view

```
start
ClientFilesPlugin::build → ClientLoad::read(&ModePackages) -> ClientFiles                    [I/O] each file's error logged
    └─ TerrainImage::compose(texture, files) -> TerrainImage                                 [I/O]
ClientModule::build → AssetSourceBuilder::new(move || Box::new(source.take().expect(..)))    PackageAssets moved in
Startup: UnitModelsPlugin::load_looks → UnitLooks::of(types, &load, &mut LookScenes) → LookDraws::load → DrawStates::load
             → LookModel::all(source, models, &mut LookScenes) → LookScenes::{scene, node, mask}
             → StateBarrels::all(bones, models, &mut LookScenes)
         UnitModelsPlugin::place_objects → LookModel::all(..) → LookModel::bundle(&mut ModelSpawn, paint)
         EffectsPlugin::load (EffectSystems::Load) → EffectBook::new, EffectPlays::of, ParticleRun::new(SEED, book.ranks())
         TerrainViewPlugin::draw(load.terrain_image.take()) → MinimapGround::of → TerrainMeshes::of
SoundsPlugin::music, once the player's picks are known → Playlist::of(tracks) -> Playlist     no track asked for

asset read                                                                                    [IO task pool]
PackageAssets::read(&'a self, path) -> HeldReader<'a>              ! AssetReaderError
    ├─ self.models.acquire().await -> SemaphoreGuard<'a>           a model file only
    └─ PackageAssets::read_bytes(path) -> Vec<u8>                  [I/O] ! AssetReaderError

tick (FixedPostUpdate)
FireSeen::see_predicted → FireSeen::see(timed, Sight, &mut SeenShots)        sets fired[slot], pushes ShotSeen

frame (Update)
ViewPlugin::draw_new → LookStates::new, FireSeen::new(times), LookModel::bundle
observer UnitModelsPlugin::dress(WorldInstanceReady)                         one walk of the scene
    ├─ LookScenes::place(scene, name) -> Option<NodeAt>            a node
    ├─ NamedNodes::of(names, &mut placed) -> NamedNodes            [alloc] once a model
    └─ TurretNodes onto the model, MeshTag written in place
UnitModelsPlugin::redress(Changed<LookNodes>) → NodeMask::changed → NamedNodes::at(at) -> &[Entity]
UnitModelsPlugin::follow_bones → Dressed::nodes_at(bone) -> &[Entity]        while BoneNode::Waiting
LookStatesPlugin::pick → AttackParts::slot(&FireSeen, slot) -> SlotAttack → DrawShow::request → ShowCx::swap
LookStatesPlugin::play → DrawShow::moves() -> bool → DrawShow::advance -> ClipStep → AnimationPlayer::{seek_to, stop}
TagMarksPlugin::fade(Changed<UnitTags>, TagMarks.fading) → TagMarks::step(&mut fades, tags, seconds)
FireSeen::see_received → FireSeen::fire → LookStates::barrels(&looks, slot) -> Option<SlotBarrels>
    → SlotTurns::turn(slot, barrels) -> usize → MuzzleFlashes::show(nodes: &[Entity], until, &mut visibilities)
EffectSystems::Play
    play_fires(SeenShots::fired()) → EffectPlays::of_action(action) → Dressed::nodes_at(bone) → ParticleRun::play
    play_deaths(DeathsUnderWay) → EffectPlays::of_type(unit_type) → FallRun::start, ParticleRun::play, WreckRun::throw_one
    fly, follow(DrawingFollows) → ParticleRun::place(key, placement) -> Placed → ParticleRun::destroy
    drive → TreadRun::drive, TrackRun::lay
    step(EffectSteps) → StepClock::take → ChassisRun::step, ParticleRun::step → make_particle → RankList, WreckRun::step, FallRun::step
    draw(ParticleMeshes, TrackMeshes) → ParticleQuads::build(book, run, view, fraction) → GroupMesh::show(&mut quads, ..)
        → TrackRun::build → GroupMesh::show
SoundsPlugin::listen(camera changed) → GroundHeights::hit(origin, direction) -> Option<Vec3>
SoundsPlugin::music → Playlist::handle(track, &assets) -> Handle<AudioSource>                 load asked at a track's first play
MinimapView::draw → view_corners → Frame::clip(side, from, to) -> Option<[[usize; 2]; 2]> → line(texels, side, from, to, color)
```

#### The client's UI and the small apps

```
campfire-mcp: GameTools::call_tool(request, context) -> Result<CallToolResponse, ErrorData>
└─ GameTools::call(name, arguments, cancelled) -> Result<CallOutput, GameFailure>
   ├─ game_start: Games::start(kind, args, profile) -> Result<Launched, GameFailure>
   │  ├─ Games::build(profile) ! Cargo | Build | BuildTime          [I/O] cargo, each line logged as it comes
   │  └─ Games::launch(binary, args) ! TooManyGames | Spawn | NoOpening | Exited | Fingerprint
   │     └─ GameClient::start(binary, args, limits)                 [I/O] spawns the game and its task
   │        └─ task: GameProcess::run(opened)                       select: output line | error line | command | exit | kill_at
   ├─ game_stop: Games::stop(handle) -> Result<GameStopped, GameFailure> → GameClient::stop() -> GameEnd
   ├─ game_events: Games::get(handle) → GameClient::events(filter) -> Vec<ConsoleEvent>
   ├─ sim_status, sim_units, sim_pace, view_*: GameClient::ask(ask) ! Exited | Refused | Busy | NoInput
   └─ sim_run: GameClient::ask_until(Run { to: params.to, .. }, cancelled) ! Cancelled | …   one request, no status first
main: Games::stop_all()      a JoinSet of GameClient::stop, joined

campfire-client: launch(tap) -> Result<ExitCode, ClientLaunchError>
├─ Logging::command_line → Args::try_from(line) ! ArgsError          [I/O] a report's facts and log
├─ ConsoleStdio::open(GameRole::Client, tap)                         [I/O] the opening line
├─ ModePackages::at ! LoadError → OrderFile::read → main_key ! KeyFileError → RoleArg::resolve ! UnknownTeam
├─ Connection::open ! ClientLaunchError → Connection::keeps() -> WindowKeeps
├─ ClientEnd::add(app, packages) → ClientModule::of(&keeps, capabilities) → ClientModule::add(app, &cx)
└─ App::run, each frame
   ├─ PreUpdate CommandPanelPlugin::press_keys → Presses::press → Button::pressed(unit, selection, angle) -> Option<Pressed>
   │     Making::Cast(Takes::Nothing) → Pressed::Order; else Pressed::Aim(AimedCommand::cast(unit, slot, takes))
   ├─ Update OrdersPlugin::cast → Takes::of(aim).target(under, point) -> ActionTarget
   ├─ Update CommandPanelPlugin::aim: AimedCommand::Point(c) → c.order(to, at, selection); Unit → Pointer::unit_under
   ├─ Update PerkPanelPlugin::lay (until Laid) | PerkPanelPlugin::show → EngineText::write(message, args, out)
   └─ Update PowerBarPlugin::show → BarDraw::of(bar, power, widths) → PowerTiles::of(state)      no load, no path

campfire-verifier: main
├─ Show: show_file(path, BufWriter<StdoutLock>) ! ShowError → show_log → write_entries(format_args!, entries, out)
└─ Report: replay_report(report, probe, out) ! ReportReplayError
```

#### The importer's file formats

```
BigArchive::read(file: &InputRanges) -> BigArchive                         ! BigReadError
├─ file.read_at(0, HEADER)                                          [I/O]  ! PathError<ReadError>
├─ header_len in HEADER..=min(MOST_HEADER_BYTES, file.len())               ! ArchiveError::{Short, Header}
└─ file.read_at(HEADER, header_len - HEADER)                        [I/O]  ! PathError<ReadError>
   └─ each entry: offset, size, NUL-ended ASCII path                       ! ArchiveError::{Short, NotAscii, EntryPastEnd}

ZeroHourMap::read(packed: &[u8]) -> ZeroHourMap                            ! MapReadError
├─ unpack(packed) -> Cow<[u8]>                                             ! MapReadError::{Unpacked, PackedSize, Packing}
│   ├─ ref_pack::decode(stream, len) -> Vec<u8>                            ! RefPackError
│   └─ decompress_to_vec_zlib_with_limit(stream, len)                      ! MapReadError::Zlib
├─ terrain(chunk, &heights) -> TerrainFields, then Terrain::new(fields, columns)   ! TerrainError
└─ MapObject::read -> MapObject { template: latin_1(bytes), .. }
MapObject::placement(&self) -> Option<ObjectPlace>                         normalized: at most 32 steps

W3dFile::read(bytes: &[u8]) -> W3dFile                                     ! W3dError
├─ W3dMesh::read(body)                                                     ! W3dError::{Missing(part), Counts(list), Index, NotFinite(list)}
│   ├─ W3dFields::records::<N>() -> &[[u8; N]]
│   └─ shaders -> Vec<Shader>  (SrcBlend::of, DestBlend::of, PrimaryGradient::of, DetailColor::of)
└─ W3dAnimation::read(chunk)                                               ! W3dError
    ├─ AnimationHeader::read(fields, flavor) -> FrameCount::new            ! W3dError::{Frames, Timing}
    └─ channels -> FrameKeys { first, count, values }                      ! W3dError::{Channel, ChannelEnds, NotFinite}

AnimationBuilder::build(self, hierarchy: &Hierarchy) -> GlbBuilder         (consumer, infallible)
├─ moves / turns: MotionKeys::key_frames(frames) of each channel, with 0 and frames.last()
│   └─ LinearTrack::of(frame, pose at frame) -> track(LinearTrack, target)
└─ VisibilityChannel::hidden_runs(frames)

ObjectFiles::read(&mut self, bytes: &[u8])                                 ! IniError
└─ Reading::line(word, at) -> match on the open ReadBlock
    └─ Reading::behavior(class: ModuleClass, at): fight.ai |= class.is_ai(), then the one constructor of class
FightData::unconverted_sets(&self) -> usize                                a filter's count, no subtraction
FxListIni::read / CreationListIni::read(&mut self, bytes: &[u8])           ! IniError
└─ IniLines::lists(kind, inner) -> IniList, then each nugget block by the reader's own table

GlbBuilder::{node, mesh, skin}(..) -> Index<_>;  GlbBuilder::encode(self) -> Vec<u8>   asserts runs == views
```

#### The importer's conversion

```
main
├─ ZeroHour::open(root: &Path) -> ZeroHour                                        ! ZeroHourError
│  ├─ Install::open(root)                                [I/O] each archive's directory
│  ├─ Install::hashed(&self) -> Vec<HashedArchive>       [I/O] every byte once, one archive a worker
│  └─ GameVersion::identify(&hashed, known) -> &'static GameVersion
└─ ZeroHour::write(&self, out: &Path) -> Imported                                 ! ZeroHourError
   ├─ write_rules(dir) -> WrittenPackage                 [I/O] 4 embedded files
   ├─ ZeroHourRules::read(&install) -> ZeroHourRules     [I/O] each INI kind and the CSF once
   ├─ GameWrite::write(self) -> GameWritten                                       ! ZeroHourError
   │  ├─ NameBook::of(rules) -> NameBook                                          ! NameClash
   │  ├─ write_settings()                                [I/O]
   │  ├─ look_units(&mut Stores, &mut ConvertedModels) -> Looked<'r>              [I/O] each W3D once
   │  │  └─ ModelWriter::units(rules, &mut ImportNames, &LookFlags, &mut Stores) -> ImportedLooks
   │  │     ├─ unit_draws(object, flags) -> UnitDraws          Dropped ─▶ LossLog::drop
   │  │     ├─ bones(draws, scale, parking) -> Result<ModelRest, BoneDropCause>   Err ─▶ LossLog::drop
   │  │     └─ WreckImport::throw(object) -> Result<DeathLook, EffectDropCause>   Err ─▶ LossLog::drop
   │  ├─ write_maps(&mut ImportNames, &objects, &mut LossLog) -> WrittenMaps      [I/O] one map resident
   │  ├─ ProductionImport::of(rules, &mut ProductionNames, &mut Stores) -> Self
   │  │  └─ button(cx, producer, name) -> ButtonMade                              ! NameClash
   │  │     ├─ ButtonPlan::of(rules, producer, button, points) -> ButtonPlan      Err(ButtonDropCause) ─▶ drop
   │  │     └─ ProductionNames::admit(PlannedType) -> NamedType                   ! NameClash
   │  ├─ CombatImport::of(rules, &mut ProjectileNames, &mut Stores) -> Self
   │  │  ├─ WeaponKey::id() -> DeclaredName                    Err(WeaponDropCause) ─▶ drop
   │  │  ├─ ImportedWeapon::of(&key, ini, rules) -> ConvertedWeapon               Err(WeaponDropCause) ─▶ drop
   │  │  ├─ Names::claim(original) -> &ImportName                                 ! NameClash
   │  │  └─ Modifiers::insert(WeaponStage, name, modifier)                        ! ModifierClash
   │  ├─ UpgradeImport::of, PropagandaImport::of, EnergyImport::of, VeterancyImport::of,
   │  │  ScienceImport::of, ContainImport::of               each (rules, &ProjectileNames, &mut Stores) -> Self
   │  ├─ ProjectileNames::close() -> ImportedTypes
   │  ├─ write_effects(..) -> WrittenEffects                [I/O] each sound read, decoded, written
   │  │  ├─ EffectsImport::action_looks(..)                 a projectile type's look set once
   │  │  └─ EffectsImport::finish(sounds) -> EffectsFile                          ! EffectsError
   │  ├─ writer.write(ClientUnits::path(), ..)              [I/O]
   │  ├─ write_models(units.files().chain(effects.files()), ConvertedModels) -> BTreeSet<ArchivePath>   [I/O]
   │  │  └─ ConvertedModels::take(path) -> Option<ConvertedFile>
   │  ├─ write_textures(files, &maps.textures)              [I/O] one texture resident
   │  ├─ write_mode(ModeImport, units, texts)               [I/O] actions merged by one checked insert
   │  ├─ PackageWriter::finish() -> WrittenPackage                                ! WriteError
   │  └─ LossLog::finish() -> Vec<ImportLoss>
   └─ ModeRead::found(&WrittenPackages, game.fingerprint, &[rules.fingerprint]) -> ModeRead   ! StoreError
      └─ ModeRead::on(Some(map)) for each map               no read: KeptSource   ! LoadError ─▶ ZeroHourError::Load
```

#### The rules tests, the checks and the workspace

```
campfire-lan-check <root> | verify <dir>
└─ main
   ├─ RunnerSpeed::of(env::var_os("CI").is_some()) -> RunnerSpeed          one read, for play and verify
   ├─ play(dir, speed) -> Verdict ! CheckError
   │  └─ LanMatch::play -> Played ! CheckError
   │     ├─ start(dir, process, &mut Command) -> Child ! CheckError        filter variables, then
   │     │  └─ Process::spawn(dir, &mut Command) -> Child ! CheckError     [I/O] text log, spawn
   │     ├─ ProcessGroup::replace(old, new, child) ! CheckError            try_wait, then kill only what runs
   │     └─ ProcessGroup::wait(deadline) -> BTreeMap<Process, ProcessOutcome> ! CheckError
   └─ RunVerifier::verify(session, written, &mut Verdict) ! CheckError
      ├─ Process::spawn(dir, &mut Command) -> Child ! CheckError
      ├─ ProcessGroup::start(replayer, child)
      └─ ProcessGroup::wait(Instant::now() + deadline) ! CheckError        Overran at the deadline

cargo xtask gate, where CI is set
└─ Lanes::gate(cross) -> Vec<BuildStep>
   ├─ Lanes::lockfile() -> Option<BuildStep>                               first step: git diff --exit-code
   └─ fmt, lint, ship, tests, lan-build, lan, benches                      as today
└─ StepRunner::run(steps) -> ExitStatus ! CheckError                       every step runs, one line each

the_workspace_keeps_every_rule
├─ Workspace::read() -> Workspace                                          [I/O] one walk: manifests, clippy files,
│                                                                          root manifest, cargo config
├─ Workspace::sources() -> &[SourceFile]                                   [I/O] once
│  └─ SourceFile::findings() -> &FileFindings                              one ParsedCode of the text for
│                                                                          Analysis::of and FileFindings::of
├─ Workspace::texts() -> &[SourceFile]                                     [I/O] once, for both citation rules
└─ rule(&Workspace)                                                        no file opened

bench::run(&mut Criterion)
├─ DirEntries::read(packages) ! PathError<ReadError>                       Missing: skipped()
└─ ModePackages::at(game, map) ! LoadError                                 any error: panic with its ErrorReport
```

### Module layout

#### The deterministic core and the test harness

- `sim/math/src/distance.rs` is new and holds `Distance`, `NegativeDistance` and their test;
  `capabilities/core/values/src/distance.rs` is deleted with its `mod` and `pub use` lines.
- `capabilities/core/script/src/scripts/script_radius.rs` becomes `distance_arg.rs`, the `ScriptArg` impl alone.
- `sim/math/src/cases.rs` is new, `#[cfg(test)]`; the eight `const CASES` and `sim/math/proptest-regressions/` go.
- `sim/geometry/src/grid_order.rs` is new and holds `GridOrder` with `order`, `square` and `by_angle` moved from
  `grid_search.rs`, which keeps `GridSearch` and `GridReach`.
- `capabilities/navigation/src/search_order.rs` is new and holds `SearchOrder`.
- `sim/sim/src/state_registry/` splits by operation, each file an `impl StateRegistry` block and the free functions it
  alone calls: `mod.rs` keeps the type, `hash`, `hash_by_type`, `snapshot`, `digest`, `combine`, `fold` and the
  `encode_*` functions; `entry.rs` takes `Entry`, `Decode` and the three constructors; `restore.rs` takes `restore`,
  `put_in`, `check`, `read_section`, `split_len`, `take`, the `decode_*`, `check_*` and `holders_*` functions;
  `delta.rs` takes `track`, `track_again`, `changes`, `apply`, `mark_changed`, `Copying`, `Pass`, and the `copy_*`,
  `apply_*`, `mark_*` and `watch_*` functions. `entry.rs` names functions of the three others; none of them names
  another, so the files read apart.
- `source/crates/sim/schedule/` moves to `source/crates/base/schedule/`; the crate's name and its users' imports stay.
- `test/harness/tests/runner/proving_match/` gains a `scripted_match` module; `joins.rs` holds two tests;
  `test/harness/src/moba_3v3/mod.rs` loses the farm and may gain `Moba3v3::quick_pick`.
- Module dependencies: `math` names nothing of the engine above `common`; `geometry` names `math`; `sim` names
  `math`, `codec`, `common`, `schedule`; navigation names `geometry`. No cycle is added.

#### Files, packages and the base crates

- `session/package/src/mode_packages/mode_parts.rs`: new, `ModeParts` and `book_input`. `mode_base.rs`: `ModeBase`
  with `holder`, `script_id`, `mode`, `packages`, `listed_in`, `book_packages`. `mod.rs`: `ModePackages`, its public
  walks delegating to the base. `load_check.rs` names `ModeParts` and `ModeBase` and no longer `ModePackages`, so the
  cycle between `mod.rs` and `load_check.rs` goes: `mod.rs` → `load_check.rs` → `mode_parts.rs` → `mode_base.rs`.
- `session/package-disk/src/package_dir/mod.rs`: `PackageDir::path_of(root: &Path, names: &str) -> PathBuf`, the one
  join of a package path onto a root; `package_writer/mod.rs` and `tree_dir.rs` call it.
- `base/threads/src/failure.rs`: deleted. `base/threads/src/internals`: gains `Spin::until(what: &str, done: impl
  Fn() -> bool)`, a test's bounded wait.
- `base/logging/src/panic_log.rs`: new, `PanicLog`, `Panicked`. `log_file.rs`: `LogFile`, `LogLines`, `LineWriter`,
  `LinesLost`. `logging.rs`: `Logging`, `LogOutputs`, `LogFilters`.
- `base/platform/src/linux.rs`, `macos.rs`: new, the debug split of each; `unix.rs` keeps what both share and picks
  one by `cfg_attr(target_os, path)`, the one place a Unix system is chosen.
- `base/common/src/content_hasher.rs`: `ContentHasher`, the streaming SHA-256, moved from
  `session/package-format/src/content_hash.rs`, which keeps `ContentHash`; `package-format` drops `sha2`.
- No crate boundary moves, and the crates of the partition keep their order: `common` → `platform`, `threads` →
  `store` → `logging`, `package-disk`; `codec` → `log`, `package-format` → `package`.

#### The script host and the declarations

- `capabilities/core/script/src/scripts/state_value.rs`: `StateValue`, its `Clone`, its conversions.
- `capabilities/core/script/src/scripts/state_decl/mod.rs`: `StateDecl`, `StateDefault`, `DeclFields`, `StateDeclError`,
  the two conversions. `capabilities/core/script/src/scripts/state_decl/state_field_decl.rs`: `StateFieldDecl`,
  `Audience`, `FieldDeclFields`, the two conversions.
- `capabilities/core/script/src/scripts/script_value/mod.rs`: gains `ScriptValue::as_engine`.
- `capabilities/core/script/src/scripts/script_limits.rs`: `ScriptLimits`, `ScriptLimitsData`, `LimitsError`.
- `capabilities/core/script/src/scripts/script_facts.rs` becomes `capabilities/core/script/src/scripts/script_facts/`:
  `capabilities/core/script/src/scripts/script_facts/mod.rs` holds `ScriptFacts`, the seven records it hands out,
  `ChainHead`, `of`, `append`, the `read_*` methods and `rebound`;
  `capabilities/core/script/src/scripts/script_facts/function_scopes.rs` holds `FunctionScope` and `FunctionScopes`;
  `capabilities/core/script/src/scripts/script_facts/walk.rs` holds `Walk`, `Returned`, `Link`, `chain_links`,
  `ctx_use`, `own_function` and the expression readers `variable`, `property`, `data_name`, `strings`, `string`.
- `capabilities/core/script/src/script_host/call_meter.rs`: `CallMeter`, `MeterCells`;
  `capabilities/core/script/src/script_host/call_charge.rs` is deleted.
  `capabilities/core/script/src/script_host/mod.rs`: `ScriptHost` without `CallProgress`.
- `capabilities/core/script/src/scripts/bench.rs`, new, behind `internals`: the cases of a tagged host;
  `capabilities/core/script/src/lib.rs`'s `bench::run` calls it after `script_host::bench::script`.
- `capabilities/core/script/src/scripts/member_decl.rs`: `MemberDecl` with `args`.

Dependencies, no cycle: in `script`, `scripts` imports `script_host` and `script_host` imports nothing of `scripts`, as
today; `capabilities/core/script/src/scripts/script_facts/mod.rs` imports `walk` and `function_scopes`, `walk` imports
`function_scopes`, and `function_scopes` imports neither. Between crates nothing changes: `units`, `mode` and `stats`
import `script`.

#### Units, players and visibility

The first seven batches change the files their `Files` lines name; `capabilities/core/units/src/unit_core.rs` is
deleted, its spawn now `SpawnAt::spawn` beside its type. The last batch gives `units` folders. Each file keeps its
name and content, each folder's module file holds only `pub(crate) mod` lines, and the crate root keeps every
`pub use`, so no other crate changes:

```text
capabilities/core/units/src/
├─ lib.rs, units.rs, units_world.rs, units_rules.rs, unit_ticks.rs, error.rs
├─ kind/        unit_entity/, entity_kinds, entity_filters, owner, avatar, dead, leader, firing_rider, seeing_rider
├─ spawn/       spawn_at, spawner, spawn, spawn_callbacks, new_unit_states/, spawn_point, spawn_of, variation,
│               variations
├─ types/       unit_types, unit_type_book, unit_type_core, type_origin_book, tag_book/, tag_data, declared_tags,
│               unit_steps
├─ state/       unit_state, unit_states, unit_state_book, unit_state_access, state_write
├─ script/      scripts, script_book/, view_reader, row_source, row_marks, source_reads, units_column, units_api,
│               units_call, hit_handle
├─ map/         map_book, map_space, map_point, ground/, ground_data, ground_point, height_grid, wall_book, wall,
│               layer, open_cell_run
├─ bodies/      body/, body_form, body_shape, collision_data, facing/
├─ index/       unit_tracker, unit_grid, due, deaths, died, living_spawns, player_units
└─ contracts/   destination, walk/, arrived_short, forced_move, flight_goal, leaving, at_work, unfinished,
                teleported, unit_ordered, order_refs, build_target, riders_called_out, level_raised, track_levels,
                needed_level, pool_id, pool_cost, pool_purse, stat_id, life, meter, lifespan, seen_by, status_tags,
                on_wings, move_step, turn_step, accel_step, damage_hits
```

Module dependencies: `players`, `visibility` and `deliveries` have no cycle, and `units` has none in production
code. Three remain in test builds, none tying two subjects: `unit_state`, `unit_state_book` and `unit_states`, by a
test's edge, all in `state/`; `unit_types` and `unit_type_book`, by the `internals` helpers, both in `types/`;
`units` and `scripts`, by an `internals` helper. `contracts`, `map`, `bodies` and `kind` hold the value types the
other folders read; `index` and `script` read all of them; the module's own file declares and installs.

#### Actions and value types

- `capabilities/core/actions/src/cooldowns.rs`, new: `Cooldowns`, `SlotCommit`, `SlotSelect`, `Cut`.
  `capabilities/core/actions/src/action_slots/slot_times.rs` keeps `SlotTimes`, `SlotTime`, `SlotCharges` and the start
  step's `ActionCheck`, `StartFrom`, `StartChecked`.
- `capabilities/core/actions/src/action_slots/slots_mut.rs`, new: `SlotsMut`. The parent module then uses none of its
  children, and the cycle of six modules is gone: `slots_mut` uses `action_slots`, `slot_times`, `action_progress` and
  `progress_dues`; each of those uses `action_slots` and none uses `slots_mut`.
- `capabilities/core/actions/src/action_slots/action_progress/aiming.rs`, new: `Aiming`, `AimedAt`.
  `capabilities/core/actions/src/action_slots/action_progress/tests.rs`, new: the table of transitions.
- `capabilities/core/actions/src/action_keys.rs`, new: `ActionKeys` with the types of its fields, `Toggle`,
  `ChannelData`, `ChannelPaysData`, `ChargesData`, `ChargeUpData`, `ActionPassiveData`.
  `capabilities/core/actions/src/action_data/mod.rs` keeps `ActionData`, its reader and its rules, and
  `capabilities/core/actions/src/action_data/tests.rs` takes its test mod.
- `values`: no file moves, and no cycle.

#### Stats, items and abilities

- `capabilities/stats/src`: `modifiers/mod.rs` gains `join`; `carried_mut.rs` `join` and `with_unit`; `grants.rs` the
  folding `push`; `stats_column.rs` `with_spec`; `modifier_book.rs` holds `ModifierTables`; `modifier_adds.rs` the
  resource `HeldModifierAdds`; `type_upgrades.rs` `UpgradeTest`; `player_grants.rs` `Revisits::read_into`.
- `capabilities/stats/src/lib.rs` keeps the module's list and sets, `declare`, `install`, and of the world's operations
  `apply_unending`, `restore`, `add_modifier` and `modifier_has_way`; `purge`, `remove_modifier` and `write_handle` go,
  their callers calling `CarriedMut::with_unit`. `stats_call.rs` loses `adds`.
- `capabilities/items/src/item_books.rs` goes: `inventory_slots` moves to `inventory.rs` as an associated function of
  `Inventory`, `resources` to `item_book.rs` as one of `ItemBook`. `shopping.rs` gains `sale`.
- `capabilities/abilities/src/cast_reads.rs` is new, with `CastReads`; `channels.rs` gains `ChannelRead`, `toggles.rs`
  `ToggledOn`.
- Modules: `stats_effect`, `stats_call`, `type_passive` and `player_modifiers` still name the crate root, for
  `Stats::add_modifier`, and `casts`, `channels` and `toggles` for `Abilities::second` and `Abilities::target`: a
  module's unit type is the home of its operations by the project's rule, and no cycle ties two modules other than
  through that root.

#### Combat, projectiles and interaction

- `capabilities/combat/src/weapon/mod.rs`: `Weapon`, `Rate`, `WeaponDamage`, `WeaponDelivery`, `Stages`, `StageIndex`,
  `Streak`, `Splash`, `Scatter`, `Pitch`, `ClipRule`, `PreAttackRule`. `per_rank.rs`, new: `PerRank`.
- `capabilities/combat/src/armor_book.rs`, new: `ArmorBook`, `ArmorId`. `armor.rs` keeps `Armor<'a>` and `ArmorShare`;
  `type_armor.rs` keeps `TypeArmor` and `TaggedArmor`, and its `book` and `of_unit` move to `ArmorBook`.
- `capabilities/combat/src/attacks/mod.rs`: `Attacks`, `collect_attacks`, `attack_events`; `attacks/choosing.rs`:
  `choose_weapons`; `attacks/starting.rs`: `start_attacks`; `attacks/striking.rs`: `strike`, `wielded`,
  `pay_attack_toggles`; `attacks/hits.rs`: `land_held`, `take_hits`, `SplashRing`.
- `capabilities/combat/src/lib.rs`: modules, `pub use`s, `Combat`, `CombatSystems`, the `Module` impl, and one gated
  `pub mod internals` of `pub use`s; each helper sits in a gated `internals` at the end of the file of the type it
  builds.
- `capabilities/projectiles/src/projectile_data.rs`: `ProjectileData`, `FlightData`, `StraightData` beside its
  `CurveData`, `SteerData` and `ProjectileHits`. `flight_state.rs`: `FlightState` and its four structs. `flights.rs`:
  `TickFlights::{fly, homing, line, curve, steered, end_on, met, reach}`.
- `capabilities/interaction/src/boarding.rs`, new: `Boarding`, `Boarder`. `fire_point.rs`, new: `FirePoint`.
  `riders.rs`: `Riders`, `Rider`, `HeldFrom`. `enter_spec.rs`: `EnterSpecBuilder` in a gated `internals`.
- `capabilities/core/actions/src/in_progress.rs`: `InProgress::Attack` with `started`.

Dependencies: none of combat, projectiles and interaction names another; each names the crates below it as today.
Inside combat, `attacks/*` name `weapon`, `armor_book`, `pass_queue` and `held_hits`, never the reverse, and
`armor_book` names `armor` and `type_armor`; no cycle, and no module reaches through the crate root.

#### Navigation, vision, areas and airfields

- `capabilities/core/units/src/forced_step.rs`, new: `ForcedStep`, `NotForcedStep`.
  `capabilities/core/units/src/spawner.rs`: `Spawner`, `SpawnBatch`.
- `capabilities/airfields/src/airfield_spec.rs`, new: `AirfieldSpec`, `RunwaySpec`.
  `capabilities/airfields/src/sortie.rs`: `Sortie` with `next` and `lift`, `SortieInputs`, `Home`, `Taxi`,
  `RunwayAsk`, `SortieStep`. `capabilities/airfields/src/sorties.rs`: `Sorties` with `park`, `step`, `free_runways`,
  `kill_held`, `upkeep`; `approach` goes.
- `sim/geometry/src/body_grid/mod.rs`: `BodyGrid`, `Indexed`, `Visited`.
- `capabilities/navigation/src/route_budget.rs`, new: `RouteBudget`.
  `capabilities/navigation/src/route_planner/mod.rs`: the A*, `smooth`, `Scan`;
  `capabilities/navigation/src/route_planner/scans.rs`, new: `nearest_open`, `nearest_open_where`,
  `spiral_open_where`, `stand_at`; `capabilities/navigation/src/route_planner/yield_place.rs`, new: `yield_place`.
- `capabilities/navigation/src/walking.rs`: `Walking` with `forget_dead`, `move_units`, `step`, `keep_in_bounds`;
  `capabilities/navigation/src/steerings.rs`, new: `Steerings` with `price_crowds`, `steer`;
  `capabilities/navigation/src/collisions.rs`, new: `Collisions` with `collide`, `stand_clear`. Their sets and
  order in the module's `install` do not change.
- `capabilities/vision/src/refused_reveals.rs`, new: `RefusedReveals`.
- Navigation's modules stay a chain with no cycle: `regions`, `terrain`, `segment`, `progress` ← `body_index` ←
  `crowd_costs` ← `pathing_grid` ← `route_budget`, `route_planner` ← `steering`, `route_asks` ← `routing`,
  `steerings`, `collisions`, `walking`. `geometry` gains no dependency; `units` already depends on `sim`.

#### Production, progression and orders

- `capabilities/core/units/src/leave_callbacks.rs`: `Leaving`, `LeaveCallback`, `LeaveCallbacks`; `units_world.rs`
  gains `remove_units` and `change_side`. `capabilities/core/players/src/dropped_orders.rs`: `DroppedOrders<C>`,
  `DroppedOrder<C>`, `OpenOrder`; each cause in the file its DATA entry names.
- `capabilities/production/src/production.rs`: the unit type `Production`, its tags, `slots`, `leave` and its `Module`
  implementation; `lib.rs` keeps the module list, the sets and the re-exports, and each helper of its `internals` moves
  into a gated `internals` module at the end of the file of the type it reaches into. The nine modules that name
  `crate::Production` name `crate::production::Production`, which cuts the cycle through the root.
- `capabilities/production/src/` in four directories beside the shared files: `queue/` (`train_queue`, `queue_pace`,
  `queued_spec`, `train_spec`, `research_spec`, `trains`, `train_exit`, `research_check`, `held_places`, `made_at`,
  `doors`, `doors_data`, `rally`, `rally_target`, `kept_spawns`, `spawn_spec`), `construction/` (today's directory with
  `site`, `builder`, `build_*`, `placement*`, `completed_sites`, `sales`, `sold`, `sell_data`), `gathering/`
  (`gather_loop/`, `gatherer`, `node*`, `gather_*`, `drop_off_data`), `counts/` (`holdings`, `supply*`,
  `player_supply`, `power*`, `player_power`).
- `trains.rs` keeps `Trains::start_trains`, `finish_trains`, `free_places` and `give`; `train_exit.rs` holds
  `ExitSpawn`, `TrainPoints` and the unit type `TrainExit` with the associated functions `Trains` holds today for a
  unit's way out: `leave`, `leave_at`, `exit_spawn`, `bud_spawn`, `send_on`, `rally_point`; `research_check.rs` holds
  `ResearchCheck`.
- `capabilities/progression/src/tracks/`: `track_book`, `track_modifier_book`, `track_data/`, `track_set`,
  `type_tracks`, `type_tracks_data`. `capabilities/capabilities/tests/orders/mod.rs` splits by subject into
  `think.rs`, `walks.rs`, `groups.rs` and `player_orders.rs`, beside `acquire.rs` and `retaliation.rs`.
- Dependencies: `queue`, `construction` and `gathering` each use `counts` and the shared books; of the three only
  `construction` uses another, `queue::kept_spawns`, to send a completed site's spawns. No module names the crate
  root. `orders`, `production` and `progression` reach one another only through `units` and `players`.

#### The mode and the capabilities facade

- `capabilities/mode/src/timers.rs`: `Timers`, `Timer`, `TimerStart`, and now `Firing`. `mode_hooks.rs` changes in
  `run_timers` and `fire_timers` only.
- `capabilities/mode/src/bounty_share.rs` gains `of_cost`; `bounty_book.rs` loses the multiply.
  `sim/math/src/num/mod.rs` gains `mul_int_ceil` beside `checked_mul_int`.
- `capabilities/mode/src/victory.rs`: `VictoryHolders::new`, `Victory::holders`.
- `capabilities/mode/src/lib.rs`: the six `spawned` parts in a row in `Mode::declare`; in `internals`, `ProbeRole`
  and `SpawnedUnit` above the helpers that use them, `tracked_state` gone. `player_state.rs` and `mode_state.rs`
  gain `spawned`.
- `capabilities/mode/src/mode_schema.rs` gains `refresh`; `player_states.rs` renames `read` to `refresh`.
- `capabilities/core/declarations/src/declarations.rs`: the trait, `ignored!`, `ignored_method!` and the test type
  that holds the table. The ten consumers keep their files: `capabilities/capabilities/src/release/state_only.rs`,
  `kinds_only.rs`, `state_clear.rs`, `predicted_parts.rs`, `resource_audit.rs`, `api_binder.rs`,
  `release_catalog.rs`, `installer.rs`, `books/book_cells.rs`, `release/tests/declaration_audit.rs`.
- `test/test-packages/src/package_tree.rs`: `PackageTree` without its lock; `tests/moba.rs`: `tree()`, the base of
  the 3v3, and `edited(base, edits)`; `tests/flaws.rs` unchanged in signature.
- `session/package-disk/src/tree_dir.rs`: `index_at`, with `index_files` and `reindexed` through it.

No file moves and no module is added. The changes add no `use` edge between modules of a crate but
`player_states.rs` and `mode_state.rs` to `mode_schema.rs`, which both name already; the module graph of the `mode`
crate was not built, so no statement on its existing cycles is made.

#### The session: protocol, host, runner, bots, console

- `session/protocol/src/input_seq.rs`: `InputSeq`. `session/protocol/src/seed_chain/segment_count.rs`: `SegmentCount`.
- `session/protocol/src/session_log/wire.rs`: `at`, `offset`, `len`, `varint_len`, `put`, `take`, moved from the root.
  `paged_bytes`, `log_entries`, `segments` and `journal_shape` import it, not their parent, which cuts the cycle of
  ten modules through `session_log/mod.rs`; the edges left, `journal` and `log_replay` to `SessionLog`, are their
  subject.
- `session/protocol/src/session_log/mod.rs` keeps the struct, its constructor and its queries. Its `impl SessionLog`
  blocks move by job, as `file.rs`, `publish.rs` and `journal_records.rs` already hold theirs: `packets.rs` (`record`,
  `change_of`), `server_entries.rs` (`ServerServe`, `record_server`, `serve`, `serving`, `take_server`),
  `checkpoints.rs` (`begin_checkpoint`, `record_checkpoint`, `serve_checkpoint`, `take_checkpoint`, `load`),
  `result.rs` (`record_result`, `serve_result`, `take_result`), `seal.rs` (`seal_tick`, `seal`); `checked_carry.rs`
  takes `carry`, `check_carry`, `take_carry` and `start_at_checkpoint`; `file.rs` takes `LogRoom`, `has_room`, `kept`.
  `applied.rs` is deleted with `Applied`.
- `session/bots/src/bot_sink.rs`: `BotSink`. `session/bots/src/bot_buffers.rs`: `BotBuffers`, `OrderScratch`.
  `bot_script/mod.rs` keeps `BotScript`, `BotOrder`, `BotUnits`.
- No new edge between crates: `host` and `net` read `InputSeq` and `InputRules` from `protocol`, below both.

#### Networking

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

#### The client's view

| File | Holds |
| --- | --- |
| `apps/client/src/view/mod.rs` | the module list, `ViewPlugin::build` |
| `apps/client/src/view/view_systems.rs` | `ViewSystems`, `DrawSystems` |
| `apps/client/src/view/unit_drawings/mod.rs` | `draw_new`, `mourn`, `lean`, `step`, `follow`, `glide`, `hide`, `unhide`, `Figure`, `Turns`, `ground`, `yaw`, `lean_toward` |
| `apps/client/src/view/shot_drawings.rs`, `apps/client/src/view/palette.rs`, `apps/client/src/view/match_end.rs` | `draw_shots`, `head_shots`, `Heading`, `SHOT_HEIGHT`, `SHOT_RADIUS`; `Palette`; `Standing`, `Ground`, `show_end`, `set_scene` |
| `apps/client/src/view/unit_looks/mod.rs`, `apps/client/src/view/unit_looks/look_scenes.rs`, `apps/client/src/view/unit_looks/look_model.rs` | `UnitLooks` and its draws; `LookScenes`; `LookModel`, `LookNodes`, `StateBarrels` |
| `apps/client/src/view/unit_models/mod.rs`, `apps/client/src/view/unit_models/dressed.rs`, `apps/client/src/view/unit_models/at_bone.rs`, `apps/client/src/view/unit_models/turret_nodes.rs` | the plugin and its systems; `Dressed`, `NamedNodes`; `AtBone`; `TurretNodes` |
| `apps/client/src/view/look_states/slot_attack.rs` | `AttackParts`, `SlotAttack`, `ClipLack`, from `apps/client/src/view/slot_shots/`, which goes |
| `apps/client/src/view/effects/mod.rs` | `EffectsPlugin`, `EffectSystems`, `load` |
| `apps/client/src/view/effects/fire_plays.rs`, `apps/client/src/view/effects/death_plays.rs`, `apps/client/src/view/effects/drawing_follows.rs`, `apps/client/src/view/effects/drives.rs`, `apps/client/src/view/effects/effect_steps.rs`, `apps/client/src/view/effects/group_mesh.rs` | `play_fires`; `play_deaths`, `DeathsUnderWay`; `fly`, `follow`, `DrawingFollows`; `drive`; `step`, `EffectSteps`; `draw`, `GroupMesh`, `ParticleMeshes`, `TrackMeshes` |
| `apps/client/src/view/sounds/playlist.rs` | `Playlist` |
| a bench file beside `minimap`, `unit_models`, `look_states`, `particle_run`, `particle_quads`, as each batch names it | the five benches, behind `internals` |

Dependencies after the change: `apps/client/src/view/mod.rs` imports its children and no child imports it; the sets'
and the palette's files import nothing of the view; `unit_looks` imports `node_mask`; `unit_models` imports
`unit_looks`; `look_states` imports `unit_looks`, `unit_models`, `effects::fire_seen`; `effects` imports `unit_looks`,
`unit_models`, `look_states`; `sounds` imports `effects`. `apps/client/src/view/effects/death_keeps.rs` orders by
`EffectSystems::Load`, not by a function of its parent. No cycle.

#### The client's UI and the small apps

- `apps/mcp/src/`: `game_handle.rs` `GameHandle`; `game_limits.rs` `GameLimits`; `game_client.rs` `GameClient`,
  `GameCommand`, `Asked`, `StartedGame`; `game_process.rs` `GameProcess`, `Stopping`, `GameEnd`; `line_reader.rs`
  `LineReader`, `LineError`; `event_ring.rs` `EventRing`, `EventFilter`; `games.rs` `Games`, `GameTable`,
  `OwnBinary`, `Launched`, `GameStopped`. `game_tools` reads `games` and `game_client`; `game_client` reads
  `game_process`; nothing reads upward.
- `apps/client/src/orders/takes.rs`: `Takes`. `command_panel` already reads `orders`; `orders` reads nothing of it.
- `apps/client/src/command_panel/`: `mod.rs` the plugin, its components, query aliases and systems; `shown.rs`
  `Shown` with `fill`, `spawn_cells`, `order`, and `cell_node`, `spawn_face`; `button.rs` `Button`, `Does`,
  `Making`, `MakingBooks`, `PanelUnit`, `ButtonValue`, `ButtonTip`, `Pressed`, `head_percent`, `site_percent`;
  `presses.rs` `Presses`. `show` stays one system: its halves share the frame's `remade` fact.
- `apps/client/src/hud/`: `mod.rs` `HudPlugin`, its schedule, `set_palette`, `shows_selected`, `marks_hits`,
  `HudPalette`, `Allegiance`; `gauged.rs` `Gauged`, `GaugeStand`, `GaugeFill`, `GaugeScratch`, `SlotRows`,
  `Ranked` and the systems `Gauged::take_down_torn`, `regauge`, `reside`, `add`, `show_selected`, `face_camera`,
  `fill`; `level_badges.rs` `LevelBadges`, `BadgeMaterial`, `LevelBadge`, `badge_uv` and `LevelBadges::load`,
  `fit`, `show`; `unit_ring.rs` `UnitRing`, `Marks`, `RingKey`, the ring constants and `UnitRing::mark_hits`,
  `widen`, `mark`; `marked_units.rs` `MarkedUnits` and `MarkedUnits::mark_selected`. Each file reads `mod.rs` for
  the palette alone; `mod.rs` names each file's systems in the one chain, in today's order.

#### The importer's file formats

- `apps/import/src/zero_hour/format/w3d/w3d_animation/mod.rs`: `FrameCount`, `AnimationHeader`, `W3dAnimation`, the
  key types. `apps/import/src/zero_hour/animation_import/linear_track.rs` (new): `LinearTrack`.
- `apps/import/src/zero_hour/format/ini/object_ini/module_class.rs` (new): `ModuleClass`, `AiClass`,
  `UpgradeClass`, `DeathClass`, `ExitClass`. `object_reading.rs`: `Reading::line` keeps the match on the open
  block and each arm's body becomes a method (`object_line`, `behavior`, `supply_line`, `fight_line`, and so on).
- `apps/import/src/zero_hour/format/ini/weapon_slot.rs` (new): `WeaponSlot`.
  `apps/import/src/zero_hour/format/latin_1.rs` (new): `latin_1`.
- `apps/import/src/zero_hour/format/w3d/w3d_mesh/shader.rs` (new): `Shader` and its four enums;
  `w3d_mesh/material_pass.rs` (new): `MaterialPass`, `Stage`, `Indexing`; `w3d_mesh/mod.rs` keeps `W3dMesh`,
  `VertexMaterial`, `Texture`.
- `apps/import/src/zero_hour/format/wav/error.rs` (new): `WavError`, moved from
  `apps/import/src/zero_hour/format/error.rs`, each other format holding its own.
- Dependencies stay as they are: `format/` on `store`, `common`, `client-files`, `mode`; `gltf/` and `texture/` on
  nothing of `zero_hour/`; `object_ini/module_class.rs` on `ini_contain.rs` for `ContainClass` and on no reader. No
  cycle is added.

#### The importer's conversion

New files, each under `apps/import/src/zero_hour/`: `bone_drop_cause.rs`, `loss_log.rs`, `modifiers.rs`, `stores.rs`,
`name_book.rs`, `converted_models.rs`, the `converted_weapon.rs` of `combat_import` and the `button_plan.rs` of
`production_import`; and `session/package-disk/src/package_writer/kept_source.rs`. The last batch gives
`apps/import/src/zero_hour/` its directories, by the order the work flows:
```
zero_hour/
  mod.rs, error.rs          ZeroHour, Imported, WrittenPackages; ZeroHourError and its parts
  install/                  Install, Archive, GameVersion, ArchivePath, ArtPaths
  rules/                    ZeroHourRules, RulesNames, NameBook, ImportName, TypeName
  loss/                     LossLog, ImportLoss, Dropped, the *DropCause files, DroppedRoads, DroppedStates
  types/                    ImportNames and its typestates, ImportedType, UnitTypes, Additions, Modifiers, Stores
  looks/                    unit_looks.rs (UnitLooks, was ModelWriter), variation_look.rs, model_rest.rs (bones, fire
                            points, carried models), converted_models.rs, model_converter.rs, model_assets.rs,
                            model_import/, animation_import/, model_nodes/, draw_sets.rs, look_flags/,
                            carried_look.rs, wreck_import/, chassis_import/
  map/                      map_import/, terrain_atlas/, terrain_cells/, cliff_walls.rs,
                            roads/ (map_roads, road_buffer/, road_mesh, road_decals, convex_clip)
  stages/                   production_import/ (mod.rs the walk, buttons.rs, button_plan.rs, powers.rs,
                            researches.rs, supply_import.rs), combat_import/, upgrade_import/, propaganda_import/,
                            energy_import/, veterancy_import/, science_import/, contain_import/, mover_import/,
                            second_life_import/, skirmish_start/
  client/                   effects_import/, sound_import/, panel_import/, camera_import/, press_import/
  write/                    game_write/ (the stage order alone), texture_write.rs, rules_package/
  format/                   unchanged here
```
Dependencies run one way: `format` and `install` below `rules`, `loss` and `types`; those below `looks`, `map`,
`stages` and `client`; `write` above all. No stage imports another stage's module but through the result its
caller hands it, and in `combat_import` both `mod.rs` and `imported_weapon.rs` read `converted_weapon.rs`, which
reads neither. `pose/` and `quaternion.rs` stay at the crate root: they name no game.

#### The rules tests, the checks and the workspace

- `source/checks/lan-check/src/process.rs` gains `Process::spawn`; `lan_match.rs` keeps `start` as the two filter
  variables over it; `main.rs` reads `CI` once. No new module, no new edge: `process` already names `CheckError`.
- `source/checks/xtask/src/lanes/mod.rs` gains `lockfile`; `gate` and the CI form of `check` start with it.
- `test/rules/src/workspace.rs` holds `Workspace`, `ClippyFiles`, `FILE_LEN`; `named_crates.rs` is new and depends on
  `parsed_code` and `named_path` alone; `source_file.rs` loses `names_crate`; `manifests.rs`, `bans.rs` and
  `citations.rs` read through `Workspace` and import no `InputFile`; `nextest_filters.rs` keeps its one read.
- `base/platform/src/executable_name.rs` is new, published from the crate root as the other entities are.
- Module dependencies stay one way: `rules/*` over `workspace` over `source_file` over `file_findings` over the
  scanners; no rule module names another but through `FileFindings`.

### Agreement

The areas were drawn apart and describe one design. Where two of them meet, one declares and the other refers:

- **`Distance`** is declared once, in `sim/math` (the deterministic core), in meters, with one checked constructor.
  Units' `MoveStep`, the shop's `reach` and the retaliation's lengths wrap it; `TurnStep` and `AccelStep`, which
  are not lengths, and navigation's `ForcedStep`, which refuses 0, keep a checked number of their own. Each batch
  that uses it follows *Distance in math*.
- **`StateValue` and `StateDecl`** are declared by the script host. The mode's working copies follow them through
  `StateValue::clone_from`, in the mode's batch; serde's `rc` leaves all 44 manifests in one batch, *Serde without
  rc*, after that batch and after *Server session state*, which takes the `Arc` out of `SessionOffer`.
- **The spawn and the leave of a unit** are two contracts of `units` with one shape, a batch:
  `SpawnCallback = fn(&mut World, &[Entity])`, declared by navigation, and
  `LeaveCallback = fn(&mut World, &[Entity], Leaving)`, declared by production. Units' `SpawnAt::spawn` is what
  `SpawnBatch::unit` calls; the two batches that edit `spawner.rs` take either order.
- **`ActionProgress`** is declared by the actions; the batches of stats and combat that change a cast's and an
  attack's start follow its batch.
- **`PackageReader`** is declared by the files and has no `Clone`; `Package` holds it in the one `Arc` this
  proposal adds a reader for, the client's `PackageAssets`, across the asset pool's threads.
- **`ExecutableName`** is the platform's one answer to a binary's file name, declared by the checks; the xtask,
  the LAN check and the MCP server call it.
- **The animation's frame bound** is declared by the importer's formats and read by its conversion; the
  conversion plans nothing of the formats' types.
- **An input's window** is one function of `InputRules` in the session's protocol, called by the log, the
  carry's check and the networking crate's client.
- **A session's offer** is networking's `SessionOffer { terms, times, challenge }`, which owns its `SessionTerms`;
  the session declares what it carries: `SessionTimes` as two `u32` of seconds, read as a `Duration` through
  `grace()` and `restore_window()`, and each seq as an `InputSeq`.
- **An input past the lead** has one rule on both ends: the session's log refuses its packet with `AheadOfTime`,
  which ends the link, and networking's client holds such an input back
  (`network/net/src/sim_client/mod.rs:805-815`), which keeps an honest client linked. *Early inputs are refused*
  brings that hold's comment to the rule. `PendingOrders`' most, a second of the server's intake, bounds what
  waits on the client, and `InputRules::window` what the server may hold: two counts of two queues.
- **The two files** that four batches edit by line, `network/net/src/sim_client/mod.rs` and
  `network/net/src/sim_server/mod.rs`, are split by *Session files and edges* after *Checked counts*, *Server
  messages and client state* and *Early inputs are refused*.
- **`Seed` and `SplitMix64`** do not meet: networking's `Seed` is new, in `net-emulator`, and takes the next word
  of the `SplitMix64` of `sim/math` as it is; the core's *Checked draws and lengths* changes `below` alone.
- **serde's `rc`** has one batch for the workspace's 44 manifests, *Serde without rc*; no other batch touches the
  feature, as Cargo keeps it on for every crate while one manifest asks for it.

Every type a graph names is declared in its area's data structures or kept as the code has it, and each owner edge
is a field of the declaration above it. A borrow that crosses a system is a `Res` or a `Query` of that system; the
two that last longer are `SpawnBatch<'w>`, which holds the world for the closure `Spawner::spawn_all` runs, and
`HeldReader<'a>`, which holds a permit of `PackageAssets` for one read.

Within networking:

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

Each decision is the choice, the options refused and why, and its source, by area. A source the review did not
open is marked *unverified*. When a batch lands, each lasting decision moves into the document of the system it
governs, as the batch's own item says.

#### The deterministic core and the test harness

- **One length type and it lives in math.** `Distance` moves from `campfire_values` to `campfire_math` with the
  constructor it has, `new(Num) -> Option<Self>`, as `Radius::new` in `sim/geometry/src/radius/mod.rs` has; serde reads
  through `TryFrom<Num>`, as `Radius` does, with the same bytes and the same error text. Refused: a `Result`
  constructor, which every one of its callers would turn back into an `Option`; a re-export from `values`, a second
  name for one type; a `Hash` or arithmetic on it, which no caller needs. Source: Rust API Guidelines, C-NEWTYPE and
  C-VALIDATE, *unverified*; `Radius` in the same workspace.
- **A script's radius is a Distance.** `ScriptRadius` is deleted and `ScriptArg` is implemented for `Distance`, with the
  type name `Num` and the refusal `ApiError::NegativeRadius` it has today, so the script API's reference does not
  change. Refused: a wrapper that holds a `Distance`, a third name for one rule.
- **A type for a number from outside and an assert for one the sim computes.** A range, height, growth or
  draw's bound from data or a script is a type. A step of speed times time, a tick count, a wide axis, a cell's row
  and an entity are computed by the caller, so `Vec3::checked_step_toward`, `TickRate::duration_of`, `Direction::of`,
  `CellKey::new` and `DueIndex::push` check with `assert!` in every build. Refused: `Distance` for a tick count, the
  wrong unit; `debug_assert!`, which a release drops while it checks overflow. Source: 02-engine-core.md, *A
  release checks overflow*.
- **A draw's bound is NonZero.** `below` takes `NonZeroU64` and `pick` `NonZeroUsize`. Refused: a release `assert!`,
  which aborts a match on a package's empty list; a result of 0 for a bound of 0, an index into nothing. Source: std's
  `NonZero`, *unverified*; `rand`'s `random_range` panics on an empty range in every build, *unverified*.
- **A path's ends are compared by squares.** The code changes and the document stands: 07-determinism-core.md, *Exact
  where it fits* gives a test between two points as exact, and a path's end is a point. Refused: the rounded root at
  the ends, kept for continuity with the middle, whose measure is already within a bit by its own rule.
- **The search order is a resource of the match.** Navigation's module declares `SearchOrder`; production and the
  mode's script call borrow it. Refused: the global with a release assert that it was prepared, which keeps state with
  no owner; a `const` table, a sort of 51,433 steps in the compiler on every build of `geometry`; a field of
  `NavigationBook`, whose `Default` the mode builds as a stand-in and would then sort.
- **The proving mode's golden play is its scripted match.** It moves into a module named `scripted_match`, where the
  lane's and the 3v3's are, as 02-engine-core.md, *One scripted match for each mode* says; its twin in reverse query
  order records a `Golden` alone. Refused: one test of both plays, a longer test in one process.
- **Property tests run a fixed seed.** One `config()` with `RngSeed::Fixed` and no persistence. Refused: a fresh seed
  each run, whose failure does not repeat on another platform; proptest's regression file, written with the standard
  library's file calls outside `store`. Source:
  `$CARGO_HOME/registry/src/<index>/proptest-1.12.0/src/test_runner/config.rs:197`, `:275`, `:433`.
- **The registry keeps its table of functions.** The file splits by operation and `Entry` stays a struct of function
  pointers. Refused: a `trait StateType` behind `Box<dyn>`, which costs `StateRegistry` the `Clone` its tests and its
  `reopened` builder use, for a grouping the split gives.
- **A sparse state type hashes from its holders.** 02-engine-core.md, *Each state type walks the
  entity index* refused the sorted query on a world where every unit holds every type; the release registers 111
  component types, most held by few entities. The walk stays for a dense type and a type below the measured share
  gathers and sorts its holders, with the same bytes. It costs one `Vec` a hash, at a checkpoint or a result. The
  bench decides: with no gain on the 3v3 the item ends at the bench and the decision gains its second measurement.
  Alternatives: the walk alone, at no cost; a cached sorted query for each type, which needs `&mut World` in a hash.
- **The 3v3's scripted match ends after its skirmish.** It plays 4,000 ticks and three checkpoints
  of 1,000, and the farm's rule, a hero of level 6 learns its ultimate and spends each point, stays with the showcase,
  which reaches it from a setup, as 02-engine-core.md, *A rule's case starts from its setup* asks. Estimated from the
  tick count: 22.4 s to under 6 s. It gives up 11,200 ticks of a long match under the per-tick copy check in
  `cargo xtask test`; the LAN check and `cargo zero-hour --record` keep long matches. Alternatives: the full match
  with only the cheaper hash, whose gain is not measured; the full match as a check on request beside the LAN check.
- **A negative range reaches nothing.** Geometry takes a `Distance`, so a caller that holds a
  computed `Num`, as a stat's value, converts it, and on `None` takes the branch of `Ordering::Greater`: out of reach,
  and never too near. A release build today runs the reach test on the negative number unchecked. Alternatives: clamp
  to 0, so a unit of negative range still reaches what it touches, which costs one `unwrap_or(Distance::ZERO)` at the
  same sites; an early `Greater` inside `Metric::order`, no caller changed, which leaves the sign in a comment. Source:
  04-capabilities/00-overview.md, *One reach rule*.

#### Files, packages and the base crates

- **A mode is built from its parts.** `ModePackages` is constructed once, after its check, from locals; what the check
  reads is `ModeParts`, a borrow of the parts that exist. Refused: filling `listed` before `LoadCheck::run` and
  keeping the `OnceLock`, which mends the case and leaves the half-made value constructible. Source: Rust API
  Guidelines, C-CTOR and C-VALIDATE, *unverified*; the structural rules in `docs/design/02-engine-core.md` hold that
  the load refuses everything a match can refuse.
- **A listed script's package is resolved by its check.** `ModeBase::read` keeps the `PackageIndex` its check of
  `ScriptPackage` finds. Refused: resolving the `ScriptId` there too, which would report a missing script before the
  rules of the data that `LoadCheck::run` orders first by its own comment.
- **One listing for each open of a directory.** The index's own name joins the one `holds` call. Refused: a lazy
  `holds(path)` at each read with the listings behind a lock, which moves a missing asset's error from the open to its
  read, a change package authors see, and adds a lock, for a cost the planned archive slice removes from shipped
  packages by reading an archive's central directory once; dropping the exact-name check, against
  `03-game-scripting.md`, *Package paths are the same on every OS*.
- **A package has one reader, shared whole.** `Package` holds `Arc<PackageReader>` and the client's asset source
  clones that `Arc`. No single owner can exist: Bevy's asset source is `'static` and read on its task threads while
  the world holds the packages. Refused: three `Arc`s inside a `Clone` reader, three counts for one sharing.
- **A fallible lookup returns a result of an option.** `Result<Option<T>, E>`, so `?` reaches the error. Source: std's
  `Option::transpose`, `rusqlite::OptionalExtension::optional`, both *unverified*. Refused: `Option<Result<T, E>>`,
  right only for an iterator's items.
- **A worker's state is one lock.** Failure, flags and buffer change together under one `WorkerLock`, as
  `LatestWriter` already holds them. Refused: a lock a datum, whose order `check_hung` has to keep.
- **A deadline's time is a parameter.** `check_hung(now)` and `note_sync(took)` take the time, so a test states an
  exact instant. Refused: a clock of `fn() -> Instant` in `AppendBounds`, a second source of time; tests that sleep.
- **The tap's start rebuilds the interest cache.** Source:
  `$CARGO_HOME/registry/src/<index>/tracing-core-0.1.36/src/callsite.rs:222`, which
  `tracing-subscriber-0.3.23/src/reload.rs:319` calls on each change of a filter. Refused: `dynamic_filter_fn`
  (`tracing-subscriber-0.3.23/src/filter/filter_fn.rs:175`), whose interest is `sometimes` for every callsite, a
  filter call an event for the whole run with no tap.
- **A panic is a log event.** A hook chained before std's logs `Panicked` and drains the file for at most two
  seconds, since the release profile aborts and loses up to the buffer's megabyte. Source: `std::panic::take_hook`
  and `set_hook`; the `tracing-panic` crate does the same with a dependency, both *unverified*. Refused: that
  dependency, for a hook of ten lines.
- **A log line names its spans once.** `with_current_span(false)`: `LogLine` reads `spans`, and nothing reads `span`.
- **A secret is written with no buffer.** Source: `BufWriter` copies a piece smaller than its buffer and frees the
  buffer unzeroed, std's documentation, *unverified*; `02-engine-core.md`, *Secret files*.
- **The no-follow open answers the kind.** `NoFollowOpen` carries file, link or not a file, so each OS makes only the
  calls it needs with one result. Refused: the `lstat` before every open on Unix, where `O_NONBLOCK` already keeps a
  pipe from waiting.
- **A user's descriptor is built once a process.** A `OnceLock` static in `windows.rs`: the process token does not
  change. Refused: a descriptor passed down from each caller of `UserOnly`, which widens every signature of `store`.
- **The specification states the path grammar.** `05-protocol-spec.md`, *A package is its index* takes the rules of
  `PackagePath::parse`, since third parties write indexes from it.
- **A full log buffer drops lines and counts them.** `put` never waits, a full buffer
  counts the line, and the worker logs `LinesLost` when room returns; cost: lines are lost while a disk stalls, and
  the file shows a gap line. As `tracing-appender`'s `NonBlocking`, lossy by default with a counter, and spdlog's
  `overrun_oldest`, both *unverified*. Alternatives: wait up to a bound, then fail the stream and drop, as the journal
  does with `HUNG_SYNC`, cost: the tick thread waits that bound once; wait with no bound, as today and as
  `tracing-appender` with `lossy(false)`, cost: a stalled log disk stops every thread that logs and reports nothing,
  against `08-sessions.md`, *A disk that stops is a journal that fails*.
- **A stopped journal leaves its worker.** The drop of a stopped `AppendWriter` whose
  worker is inside a write does not join it, so the exit code reaches the supervisor; this narrows "and joined" of
  `02-engine-core.md`, *Every thread is a job of one list*. Alternatives: keep the join, cost: a server that failed
  as hung exits only when the disk answers; `process::exit` in the fault's handler, cost: no drop runs and the log
  file loses its buffer.
- **Secrets compare through `subtle`.** `subtle` 2.6.1 as a dependency of `common`,
  already in the lock file under rustls; `$CARGO_HOME/registry/src/<index>/subtle-2.6.1/src/lib.rs:262` the trait,
  `:289` the slice's fold, `:224-232` its barrier, a volatile read. Alternatives with no dependency: compare
  `blake3::hash` of each side, whose `Hash` compares in constant time (`blake3-1.8.9/src/lib.rs:355-361`), cost: two
  hashes a comparison, estimated 100 ns, on each datagram `network/net-packets/src/stateless_reset/mod.rs:16`
  checks; or keep the fold and withdraw the promise in its doc, cost: `hint::black_box` guarantees nothing by its own
  documentation, *unverified*.

#### The script host and the declarations

- **Script state owns its texts and lists.** A `StateValue` holds a `String` or a `Vec`, and a `StateDecl` its members
  in boxes, so what a snapshot, a hash and a client hold is what the type says. Refused: `Arc` payloads with serde's
  `rc` feature, which writes a copy for each holder and reads each holder its own, so the sharing the type states is
  gone after one round trip; a `ScriptText` payload, which is non-send and no component can hold, as 02-engine-core.md,
  *Only a script handle is non-send* decides. Source:
  `$CARGO_HOME/registry/src/<index>/serde_core-1.0.229/src/ser/impls.rs:509-512`.
- **A state value copies into the buffer it replaces.** `StateValue` implements `Clone::clone_from` by hand, and each
  place that copies state every call copies into values it keeps, so the copy the `Arc` made cheap allocates only when a
  text or a list outgrows its buffer; what it costs is the copy of the bytes. Refused: `Box<str>` and `Box<[T]>`
  payloads, which have no buffer to reuse; the derived `Clone`, whose `clone_from` assigns a fresh clone; a second copy
  method beside `Clone`, which `clone_from_slice` would not call. Source:
  `$RUSTUP_HOME/toolchains/<toolchain>/lib/rustlib/src/rust/library/core/src/clone.rs:240-242`,
  `$RUSTUP_HOME/toolchains/<toolchain>/lib/rustlib/src/rust/library/core/src/option.rs:2286-2291` and
  `$RUSTUP_HOME/toolchains/<toolchain>/lib/rustlib/src/rust/library/alloc/src/string.rs:2434-2439`.
- **A state write reads the script's value in place.** The conversion reads a list, a text and a handle through the
  engine's by-reference readers. Refused: `value.clone()` before each `into_list` and `try_cast`, which copies the
  script's list and boxes each handle twice (estimated from the engine's value layout); taking the value by value down
  the chain, which a timer's data cannot do, as it tries each type in turn and a list half converted cannot be given
  back. Source: `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/types/dynamic.rs:1808,2543,2588` and
  `:98,846-850,1408`.
- **An enum's member text is found by its text.** The view keeps one script text for each member text. Refused: the
  declaration's pointer as the key, under which a declaration read again is a new enum and the cache keeps the old one
  alive with no bound; a match-wide table of enums by id, which every book that owns a schema would have to number
  before serde reads its declarations. Source: 03-game-scripting.md, *An enum field holds one of its members*.
- **A type with a rule reads through its data's twin.** `StateDecl`, `StateFieldDecl` and `ScriptLimits` derive serde
  with `try_from` and `into`. Refused: a hand-written `Serialize` and `Deserialize` pair for each, which repeats the
  field list twice and keeps the check inside the reader, where no other constructor meets it. Cost: `into` clones the
  value it writes, at a package's write only. Source:
  `$CARGO_HOME/registry/src/<index>/serde_derive-1.0.229/src/internals/attr.rs:459-466`,
  `$CARGO_HOME/registry/src/<index>/serde_derive-1.0.229/src/de.rs:439`.
- **Script limits are built checked.** `ScriptLimits::new` takes the manifest's four numbers as `ScriptLimitsData` and
  is the only way to a `ScriptLimits`. Refused: public fields with the check in `Deserialize` alone, which eleven
  literals pass by; four numbers of one type as positional parameters, which a swapped pair passes. Source: Rust API
  Guidelines, C-VALIDATE and C-CTOR, https://rust-lang.github.io/api-guidelines/ (*unverified*).
- **The facts of a script go scope by scope, in source order.** Each scope's facts are read into a part of their own and
  appended in the order the bodies start, a closure's after its enclosing function's. Refused: the walk's own order,
  which is the order of Rhai's function table, a hash map whose hasher differs with the target's features; a walk of
  each body apart, which needs `ScriptFuncPayload`, a type the engine does not export; a position on each of the seven
  public records, to sort by; turning anonymous functions off, which changes the script language for a defect of the
  check. Source: `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/ast/ast.rs:674,788-814`,
  `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/module/mod.rs:654`,
  `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/func/hashing.rs:57-60`,
  `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/lib.rs:296`,
  `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/ast/stmt.rs:377-392`.
- **A match's host is made by its ctx.** `Ctx::host` builds the host on the view's meter and tags it in one step.
  Refused: a host built alone, then tagged, then given the view's counter through a `RefCell`, under which a tagged host
  can count on a meter no list charges; the meter as a parameter of every `ScriptHost::new`, which twenty callers with
  no view would pass for nothing. Source: 02-engine-core.md, *A list costs a step a row*;
  `$CARGO_HOME/registry/src/<index>/rhai-1.27.0/src/api/events.rs:244-248`, whose callback is `'static`.
- **A member's argument kinds are one value.** `MemberDecl` holds `args: ArgKinds`. Refused: two loose arrays with a
  pair of converters between them and the type that already names them. Source:
  `capabilities/core/script/src/scripts/member_decl.rs:53-56`.

#### Units, players and visibility

- **A read takes the stale rows from the view.** `touch` receives the rows the view holds as a parameter, and the
  reader's own row buffer is scratch that is empty between reads, so both builds hold one state. Refused: a swap
  before `touch`, which fixes the order and keeps a field whose meaning depends on the moment; clearing the view's
  rows in `Cache::clear`, which fixes the load and leaves every other full read on the wrong rows. Source:
  02-engine-core.md, *The view refills what changed*, whose check read stays.
- **A removal is observed once and recorded once.** The reader keeps the component ids it observes and spawns no
  second observer for one; an observer skips an id equal to the last pushed, which a despawn's burst always is.
  Refused: one observer on `StableId` alone, which misses a part removed from a unit that stays. Source: the same
  decision, whose observers stay.
- **A spawn names its side whole and the spawn checks it.** `SpawnAt` carries one `Allegiance` and is the one spawn
  value; `spawn` asserts the pair against the match's teams in every build. Refused: private fields on `Allegiance`
  with a checked constructor, as `values` lies below `names`, which holds the teams, and a snapshot's pair is
  checked at the restore either way; an assert over two free fields, which keeps two types. Source:
  10-replication-audiences.md, *A unit's owner is a player of its team*; 02-engine-core.md, *A unit spawns in one
  write*; the Rust API Guidelines, C-VALIDATE, *unverified*.
- **A player's team is checked against the teams.** `Player::check` holds `plays_for(slot, team)`, as `Owner::check`
  does, so the names stay the one source and the entity's `Team` is a checked copy. Refused: dropping the
  component, which vision's queries read per player each tick.
- **A system that calls no script installs by `server`.** `end_lifespans` computes state and runs wherever the match
  computes it. Source: `InstallCx::scripted`, whose doc names systems that call scripts.
- **A meter's add and take are total.** Both clamp to 0 and the maximum for an amount of either sign. Refused: a
  non-negative parameter type, which moves the same check to five crates' callers; a release assert, which crashes
  where a right answer exists. Source: std's `Ord::clamp` and `i64::saturating_add`, total in the same way.
- **A cost, a payment and a maximum assert in every build.** `PoolCost::new`, `PlayerResources::pay` and `gain`, and
  `Meter::set_max` have no right answer for a breach, and each check is one comparison an amount.
- **A command's units are read through `OrderedUnits`.** The slice is `pub(crate)`, so the owner check and the leader
  rule cannot be skipped; no caller outside `players` reads it today. Refused: an accessor, which reopens the hole.
- **A bot's listed units are looked up.** `listed` resolves each id through `EntityIndex`; `typed` and `owned` stay
  scans. Refused: an index of units by owner now, which is state to keep in step and no bench of bots asks for.
- **A step that is a length holds `Distance`, and the others share its form.** `MoveStep` is meters walked in one
  tick and wraps `campfire_math::Distance`; `TurnStep`, in degrees, and `AccelStep`, a gain of the step a tick,
  keep their own number, checked by `new` and read by `serde(try_from)`. Refused: `Distance` under all three, which
  puts degrees in a type of meters, as a quantity carries its unit; the hand-written `Deserialize`, a second form
  beside the one `Distance` sets.
- **`units` groups its modules by subject.** Folders, no new crate. Source: 02-engine-core.md, *Contracts through
  `units`*, which keeps the contract parts in this crate; `bevy_ecs` groups the same way, as
  `$CARGO_HOME/registry/src/<index>/bevy_ecs-0.20.1/src/system/function_system.rs` shows for `system`.
- **The type's body is the least body that holds its variations.** `Variations::new` computes one
  body every variation fits: of circles the widest, else a box of the greatest width and depth, at the tallest
  height. This changes the letter of 00-overview.md, *The type's body bounds its variations*, which reads "the
  largest of its variations": today's pick by bounding radius takes a box 20 by 2 over a box 12 by 12, which does
  not fit it. Cost: a room may be refused that the drawn variation alone would fit. Alternatives: refuse at the load
  a type none of whose variations holds the others, which keeps the sentence and makes each importer repair unlike
  footprints and record the loss, where Zero Hour's build variations are objects each with its own geometry; keep
  the pick by radius, which keeps the bug. Source: GeneralsX, `ThingFactory::newObject`, which draws the variation
  as the object is made; what the reference game judges a placement by is *unverified*.

#### Actions and value types

- **One writer of cooldowns.** `Cooldowns` holds the unit's times and its player's, and every ready tick is set through
  it. Refused: a `player` parameter on `SlotTimes::cut` and `cool_down` beside `commit`'s, three signatures each caller
  must remember to fill, which is how two went missing.
- **A wrong transition panics.** `approach`, `begin`, `schedule` and `release` panic in every build when the state they
  change is not under way. Refused: handles that prove the state, as std's `hash_map::OccupiedEntry` (*unverified*),
  since the one loop that starts casts also ends and interrupts the same progress in each branch and would drop and
  retake the handle; a `Result` of a wrong state, an error for a logic error. Source: the project's rule that a misused
  public API fails the same way in every build.
- **A unit has one aim.** `Aiming` holds the aimed unit as an attack target or a turret target, with the weapon and the
  pre-attack against it. Refused: the four options with a restore check of their three rules. Source: combat.md, *A
  turret has its own target*, which gives the attack target precedence, the enum's two variants.
- **A channel keeps its wind-down.** `InProgress::Channel::wind_down` stays a copy of its rule's, which the restore
  check holds equal: `UnitOrder::give` reads it with no book in hand. Refused: reading it from the book, which threads
  the book through every order.
- **A launch past the book is refused at the restore.** A projectile's check asks `has_launch`, as an area's does, and
  `of` then panics by name on a breach. Refused: an empty list for an unknown launch, which would run no effect and say
  nothing.
- **The slot limit is the type's.** `ActionSlots::new` and `insert` assert 256 in every build, and the mode's refusal
  stays the one place data can exceed it. Refused: `Result<_, SlotsFull>` from a grant, an error for a logic error; a
  `SlotIndex` newtype, see DROPPED.
- **A book is one pointer.** `ActionBook` and `EffectListBook` each wrap one `Arc` of a plain table. Refused: an `Arc` a
  field, whose identity needs every field compared. Source: 02-engine-core.md, *A book is an immutable resource*.
- **One bisection clamps a point.** The circle's arm uses the box's search. Refused: a cap on the linear walk, whose
  right value rests on the rounding of `Vec3::step_toward`. Source: 00-overview.md, *One reach rule*.
- **A cut reaches the holder of the cooldown.** A cut of an action its player keeps shortens the
  player's shared time, once a call, as well as the unit's slot, and a toggle turned off cools on its holder. Refused:
  refusing `ctx.cut_cooldown` of a player-kept action with an `AbilitiesRefusal`, which costs each package a branch on
  who keeps a cooldown; leaving the cut a silent no-op, the present state, which a script cannot detect. Source:
  actions.md, *A power's cooldown may be its player's*, whose precedents share one timer among a player's buildings;
  actions.md, *A cut never ends a wait early*, which holds for both times.
- **An action's passive is one table.** `passive = { modifier = "…", while_ready = true }` replaces
  `passive_modifier` and `passive_while_ready`, as `channel`, `charges` and `charge_up` of the same table are tables. It
  changes five test packages and the generated script API reference. Refused: a rule `WhileReadyAlone` beside
  `HoldAlone`, which keeps the format and costs five lines, but leaves the pair writable apart and
  `PipelineField::follows` its special case.

#### Stats, items and abilities

- **A hold joins by an operation of its own.** `Modifiers::join` adds the hold to the lifetime and nothing else, and
  both passes call it. Refused: an `Application` whose `reapply` each caller sets to `Ignore`, which the held pass did
  not, and which reads params and builds shares to drop them. Source: stats.md, *The holds of an instance agree on its
  rank*.
- **A run of grants holds a key once.** `UnitRun::push` folds a second grant of one modifier, source and hold, the
  higher rank standing; `Option<Rank>` orders `None` first, as `core::option::Option`'s `Ord` does. Refused: a rule of
  the item data against an action with a passive, which bars content to suit a pass; a fold in `ActionPassives::want`
  alone, which leaves the next source free to break the pass's assumption.
- **A book is one shared allocation, and a handle reaches it by id.** `ModifierBook` is one `Arc` of its tables, as the
  param and item books are, a name table alone keeping its own for `MatchNames`; a script's handle holds the modifier's
  id and the view and reads the limit and the state schema from the book. Refused: an `Arc` a field, whose `same`
  compares three pointers that never differ; an `Arc<StateSchema>` in each spec and handle, a second owner of package
  data for a value one lookup gives.
- **An upgrade's test is one of three cases.** `UpgradeTest::{Any, All, LifeAtMost}` replaces the `all` flag and the
  optional share; the data's keys stay. Refused: refusing an entry of no trigger at the load, a new rule of the package
  format, not needed to remove the flag. Source: stats.md, *A hurt type may hold a modifier*, which stays.
- **A shop's reach is a distance.** `ShopData.reach` and `Shop.reach` are `Distance`, whose own decode refuses a
  negative length, and `ShopData` derives its decode. Refused: the hand-written decode over a private copy of the five
  fields. `Level` derives its decode too: serde's `NonZeroU32` refuses 0,
  `$CARGO_HOME/registry/src/<index>/serde_core-1.0.229/src/de/impls.rs:429`, the zero case at `:173`.
- **The server and a prediction share a cast's checks.** `CastReads` and `ChannelRead` are filled by each side and hold
  the rule once; the units with a toggle on are a declared cache, `ToggledOn`, cleared with the others by a load in
  place. Refused: one system for both sides, which would give a client the script host's batch; the `Local`, right only
  because a restore marks every `SlotTimes` changed.
- **What a sale refunds.** A shop buys back only an item whose every cost is in its
  resource, the order dropped otherwise, and an item with uses spent gives nothing back while the unused items under it
  give their share. Alternatives for the resource: keep today's sale, which takes the stack and pays 0. For the uses: a
  part by the uses left, `floor(cost × left / uses)` before the share, which rounds twice against items.md, *A sale
  returns an exact share*; the whole price, today's, which lets a player use two of three charges and sell for the share
  of all three. Dota 2 and League of Legends sell a consumable back at a fixed share of its price (*unverified*).
- **A cast keeps the rank it started with.** A started cast records its rank, and its resolve checks,
  pays, cools down and calls its script at that rank, as a channel runs "at the action and rank it began with".
  Alternative: the slot's rank at the resolve, today's, under which a rank learned in the windup gives the cast the new
  rank's cost and cooldown after the old rank's windup, and stops it unpaid when the new cost is beyond its pools; it
  costs nothing and needs only its sentence in actions.md. The choice adds a field to a state type,
  `StartedOrder`, so a snapshot's layout changes.
- **One route adds a modifier, and it reaches a disabled carrier.** Every add goes through
  `HeldModifierAdds`, whose query allows `Disabled`, so a rider takes a modifier a script or a research adds, and its
  timers wait as interaction.md, *A rider's timers wait and catch up* has them. Alternatives: the one route skips a
  disabled carrier, as a script's add is read to do today, which drops a buff cast on a unit the tick it boards; the two
  routes stay, which keeps the difference. Source:
  `$CARGO_HOME/registry/src/<index>/bevy_ecs-0.20.1/src/entity_disabling.rs:136,175`, a query skips `Disabled` unless it
  allows it; `World::resource_scope`, `src/world/mod.rs:2876`.
- **A script's write of stacks is refused above the limit.** `m.stacks = n` with `n` above the
  modifier's `max_stacks` fails the call with `StatsRefusal::StacksAboveMax`, as a negative one fails with
  `NegativeStacks`. Alternatives: clamp to the limit, which hides a script's error and lets it read back a value it did
  not write; leave it unbounded and say in stats.md that the limit binds applications alone, which costs nothing and
  keeps a per-stack stat open to any count. Source: the same setter's refusal of a negative count,
  `capabilities/stats/src/modifier_handle.rs:145-148`.

#### Combat, projectiles and interaction

- **A snapshot's riders are checked whole.** `Riders::check` tests every field the passes index or add by, the fire
  point and the rooms among them. Refused: bounds checks at the three indexing sites, which leave the flawed state
  in the match. Source: 07-determinism-core.md, *A snapshot is what the hash reads*.
- **An attack under way holds its start.** `InProgress::Attack` carries `started`, and the strike makes the weapon
  ready from it. Refused: the start derived from the slot's rank, which a learn changes under way; an attack that a
  learn interrupts, which changes play to repair arithmetic; the weapon's rank held instead, as `InProgress::Channel`
  holds its own at `capabilities/core/actions/src/in_progress.rs:38-46`, which would also fix a swing's damage at its
  old rank, against combat.md, *The chosen weapon is the attack's*. The owner's copy of `ActionProgress` and the
  snapshot grow by one tick for each attack under way; both ends are of one build.
- **A flight that ends on a unit ends at its center.** A homing, a curve and a steered flight deliver their end at
  the center of the unit they struck, so a splash always holds that unit, whatever the flight's height or width, and
  an `on_end` effect runs there. Refused: the contact point, from which a flier above the radius, or a unit struck
  by a projectile wider than the radius, takes nothing; a splash that adds the struck unit beside its radius, a
  second rule. Source: Zero Hour's `WeaponTemplate::dealDamageInternal`, which takes its victim's position in place
  of the point it was given, `GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Weapon.cpp:1360-1365` of GeneralsX;
  combat.md, *An attack may splash*.
- **A projectile's data holds one flight.** `ProjectileData` is its speed, width, hits and a `FlightData`, as
  `FlightSpec` at `capabilities/projectiles/src/projectile_spec.rs:28-33` already is; the keys of the section do not
  change, as actions.md, *A steer is a section like the curve* refuses one `flight` key. Refused: the builder over
  flags, whose `build` must refuse what the enum cannot say; public fields, which pass by `build`.
- **One state case for each flight.** `FlightState` has the four cases of `Flight`, and `fly` matches the pair once.
  Refused: one component for both, which would send the state of each tick with the launch; the shared `Flown`
  case, which lets a line lose a unit.
- **A weapon's bonus lives in the case it scales.** `Rate::Period` and `WeaponDamage::Amount` hold their bonus, and
  the delivery is one enum. Refused: a builder that checks fifteen fields together, which keeps the illegal weapon
  in the type. Source: combat.md, *A weapon's own period may speed up by a stat*; combat.md, *One bonus scales both
  rings*.
- **One table of armors.** `ArmorBook` owns every share and hands out borrowed rows. Refused: an `Arc<[Num]>` for
  each armor, shared ownership where the book is the one owner; a copy of the shares in each unit type.
- **Boarders are a part of their own.** `Boarding` holds who comes to a container and whether it lands, server data
  never sent; `Riders` changes only as a rider enters, leaves or moves. Refused: one part written through
  `bypass_change_detection` with a change flag kept by hand; a part only on fliers, for which interaction would
  name navigation's `flight` section.
- **A streak has at most 256 stages.** The load refuses more with `CombatDataError::Stages`, and a
  stage's index stays one byte of state. Alternatives: a `u16` index, which moves the limit to 65,536 and widens the
  snapshot for no weapon that exists; a clamp to the last stage, which hides a package's error. Source: a checked
  newtype made where the value enters, as the repository's own `Share`, `Radius` and `Heading`, and the Rust API
  Guidelines' C-NEWTYPE and C-VALIDATE, *unverified*.
- **A mode may bound how long a strike is remembered.** `[combat] attackers_ms`, at least the
  assist window: `RecentAttackers::record` drops older strikes, and `unit.recent_attackers(ms)` fails for a longer
  window; absent, all stays as today. Alternatives: no bound but the attackers' lives, an estimated 16 bytes for
  each pair of unit and attacker in every snapshot, 960 KB for 300 attackers on each of 200 buildings; a cap on the
  count, which drops an assist by a rule no mode can state.

#### Navigation, vision, areas and airfields

- **A forced step is a type.** `ForcedStep` is the one check of a dash's and an exit's step, for its three
  producers and the restore. Refused: `Distance`, which admits 0, the value that never ends a dash; a check in
  `SortieSpec::book` alone, which leaves the next producer free to dash at 0. Source: Rust API Guidelines,
  C-NEWTYPE and C-VALIDATE, https://rust-lang.github.io/api-guidelines/type-safety.html.
- **The static index is geometry's body grid.** `BodyIndex` keeps its diff and rebuilds a
  `BodyGrid<Layer, StableId>` when its bodies change: `atomic/body_grid/rebuild` is 16.1 µs for 1,000 bodies in
  `docs/research/cell-levels.md`. Every caller tests each visited body exactly or folds a set, so the grid's wider
  candidates and its order change no result. Refused: a delta applied inside the grid, a second way to build it
  for a gain no measurement shows; `Broadphase` as a pair visit of the grid, which would copy whole bodies where
  it sorts 16-byte entries, and it shares `CellKey` and `CellLevels` already. Source: 00-overview.md, *Spatial
  indexes in levels by size*.
- **A line test walks its rows.** `BodyGrid::visit_along` searches, row by row, the columns the swept segment
  covers, so its cost follows the segment's length, and returns what it visited. Refused: the bounding square,
  whose cost is an area; a walk cell by cell, as a row's span is one search of a sorted run. Source:
  `Grid::touches_columns`, the same walk by column for the walls, `sim/geometry/src/grid/mod.rs:479-533`; Amanatides
  and Woo, A Fast Voxel Traversal Algorithm for Ray Tracing, Eurographics 1987, *unverified*.
- **`SeenBy` is derived for every unit.** vision.md, *A stage that costs what changed* covers the counted maps, not
  this pass. A still unit costs about 70 ns with its sight, `integration/fog/still` at 0.070 ms for 1,000 units in
  `docs/research/math-performance.md`; a skip under cells that did not flip adds a fact to keep true for each
  change of a team, a tag, a body or a relation. Only the scan of the players for each viewer goes.
- **The pricing and the steering each read a walker's stance.** `price_crowds` and `steer` both ask
  `Self::walks` and `Self::firm` and whether `Hemmed` holds (`capabilities/navigation/src/walking.rs:165-185`,
  `:419-441`); the rules are already those two functions, and each pass reads them into a row of its own shape.
  Refused: a `Stance` struct and a parameter struct to carry three calls between two closures, an abstraction
  whose inlining reads simpler.
- **A room search walks out from the point.** The nearest point with room is walked to the search's edge depth
  first, about its steps on open ground, where the flood tested the whole disc. The answer is the same point, as
  whether two points connect does not depend on the walk's order. Source: navigation.md, *A room near a point
  connects*.
- **An airfield's numbers are checked at the load.** The load computes each runway's approach and
  refuses a section whose approach is no point of the frame or whose taxi speed gives no step, where both load
  today. Alternatives: clamp the approach to the world's bound, which lands a jet where its package did not say; a
  tighter range for `past` alone, which leaves the product checked each tick. Source: `Radius`, checked where its
  text enters, `sim/geometry/src/radius/mod.rs:11-24`; `FramePoint::new`,
  `capabilities/production/src/frame_point/mod.rs:13-18`.
- **A batch spawns, then reacts.** `Spawner::spawn_all` spawns its units and then runs each
  capability's callback once over all of them, so the static index and the pathing grid take a map's placed bodies
  in one update. A placed walker is put clear of every placed body, and a callback of a placed unit sees all of
  them, where each saw only those placed before it: start positions on a map with overlapping placements may move.
  02-engine-core.md, *Spawn reactions run on the spawner's path* gains the batch. Alternatives: a flag that skips
  room making for placed bodies, a second route to a spawn; a delta of the tracker in place of its take, which
  loses what its mark covers and no change tick shows, `capabilities/core/units/src/unit_tracker.rs:25-31`. Source:
  the scoped form of `std::thread::scope`, whose closure bounds the work and whose end finishes it, *unverified*.
- **Every line test and step aside counts as route work.** Spenders take `ResMut<RouteBudget>`, a
  line test adds the rows and bodies it visited, and once the tick's work is spent the remaining steps aside wait
  for the next tick, as routes do; navigation.md, *One work limit for every route* stands, and a scan that must
  answer at once still runs whole. Under load a route or a step aside comes a tick later than today.
  Alternatives: count the asides and never stop them, which leaves a tick's cost with no bound; raise the limit by
  the new work, which the planned route budget decides. Refused: the atomic, a counter any `&self` moves.
- **The reveals have a most.** A match holds at most 4,096 reveals under way; one past it is not kept
  and counts in `RefusedReveals`. Alternatives: fail the script call, which needs the count in the script view and
  a new error of the script API; end the oldest reveal early, which changes what a team sees with no trace.

#### Production, progression and orders

- **A removal runs its callbacks on the remover's path.** `UnitsWorld::remove_units` and `change_side` run a table of
  callbacks by capability over a batch, the mirror of `SpawnCallbacks` in
  `capabilities/core/units/src/spawn_callbacks.rs:9-39` and of the batch form the spawn's contract takes.
  Refused: an observer of Bevy's `Despawn` or a component's `on_remove`, which fire at a client's replication, a
  rollback and a match's teardown, the reason 02-engine-core.md, *Spawn reactions run on the spawner's path* refuses
  them for a spawn; an entity event as `RidersCalledOut`, whose observers take no `&mut World`
  (`bevy_ecs-0.20.1/src/observer/distributed_storage.rs:474`) and run in no stated order.
- **What a queue holds is one book of a sum type.** `ById<ActionId, QueuedSpec>` replaces the two books that readers
  probed in turn, and `unit.queue` lists the trains' unit types and skips a research, as
  `docs/design/06-script-api-reference.md` already says. Refused: the resolved spec stored in `Queued`, a copy of
  package data in state; the action's kind read from `ActionBook` before the spec, two lookups for one fact.
- **A door that opens at once lets its unit through.** `Doors::pass` answers `None` when the door it opened is open at
  `now`. Refused: a load error for times of 0, which refuses a door that data may mean. Source: `OpenedDoor::phase`
  at `capabilities/production/src/doors.rs:48-59`, which already calls a door open in the tick its `left` names.
- **A restore's check states what the code expects.** `HeldPlaces::release` takes any place; `PlayerExperience` and
  `Experience` check that they hold their tracks whole and the points part beside them; a queue's and a site's `paid`
  equal the book's cost. Refused: `paid` dropped for a read of the book at a cancel, which contradicts production.md,
  *A train pays at once* and would refund a later cost. Source: 02-engine-core.md, *A hook skips a restore's rules*.
- **A track's points are totals checked at the load.** The book holds running totals built with `checked_add`, the
  std's answer to a sum of untrusted values, so a read is an index. Refused: a `u64` total, which moves the bound to
  `Points` and its wire form; saturation, which gives a level fewer points than its data says.
- **An order is announced where it is given.** `UnitOrder::give` returns a `GivenOrder` whose `announce` marks a reset
  and triggers the event. Refused: an `OrderKind::Reset` observed by `orders`, a variant in `units` that only `orders`
  reads; the mark as the reset is ordered, which marks a unit whose held order may still be replaced. Source:
  control.md, *A given order is an event*.
- **Dropped orders are one report for each directive, in players.** `DroppedOrders<C>` is generic over the cause its
  capability defines. Refused: one report with an erased cause, which loses the enum; the report inside
  `TickCommands` with the cause an associated type of `CapabilityDirective`, which no caller could forget but forces
  causes on `items`' trades, outside this part, in the same change.
- **One system applies a capability's orders.** Production's three systems and progression's two become one each,
  generic over the role's form, so two orders of a tick apply in input order and the report starts once. Refused: the
  systems kept apart with a shared report, whose `start` then hangs on the systems' order. Source:
  `capabilities/orders/src/unit_orders.rs:79-219`, which checks every directive in one walk.
- **A length that is never negative is a `Distance`.** Retaliation's leash, reach, distance and radius and an
  experience share's radius decode as `Distance`. Refused: `Num` with a rule in each book, five checks of one fact.
  Source: `capabilities/core/values/src/distance.rs:5-25`, which production's placement rules already use.
- **A book that nothing clones is owned.** `PerkBook`, `TrackModifierBook` and `SupplyCostBook` hold their tables
  plainly. Refused: an `Arc` for a clone that may come, which no reader makes.
- **A script reads the supply its player holds.** `supply_used` and the cap come from `PlayerSupply`, as
  the tick before ended, as power does; today the column counts the rows and the riders again at each read.
  Alternatives: the row sums kept with a debug check against `Holdings`, three counters of one rule; a refresh of
  `PlayerSupply` before each view, a count per read. Source: production.md, *The count runs as each tick ends*.
- **A queue's money follows its producer out.** A producer that leaves the match for good, by its
  corpse's decay, a lifespan's end or a sale, and one whose owner changes, gives its owner back what every queued entry
  paid, up to the most an amount holds; a dead producer that may live again keeps its queue until it goes. Today the
  money goes with the corpse, and a new owner's cancel takes the old owner's. Alternatives: the refund at the death, as
  the reference does, which empties the queue of a unit that respawns and changes the rule that a dead producer's queue
  waits; the payer kept with each entry, a byte an entry in the snapshot and on the wire, which leaves the new owner
  making units the old one paid for; no change, which loses the money. Source: the reference's
  `ProductionUpdate::onDie` and `Object::defect`, which cancel and refund the whole queue; games.md, *A gain stops at
  the most an amount holds*; production.md, *No refund is lost* stays the cancel's rule, which a player can repeat.
- **A worker delivers what it carries before it gathers another resource.** A load keeps its resource;
  an order to a node of another one first sets out for a drop-off. Today the order drops the load
  (`capabilities/production/src/gather_loop/gather_view.rs:525-533`), which no decision records. Alternatives: the
  load dropped at the order, today's and as StarCraft II does, *unverified*, written down as its decision; a gather
  order refused while the worker carries another resource.

#### The mode and the capabilities facade

- **A timer fires by its own number.** `Timers::fire` takes the `Firing` read before the call and ends that timer
  alone. Refused: taking the timer out of the list before its call, which needs a way back for a call that finds
  the budget spent and a record of a cancel that came while it was out; firing before the call, which sets a
  repeating timer again though the budget then leaves it unanswered. Source: a key returned by the insert and used
  for the removal is how tokio-util's `DelayQueue` names an entry, *unverified*.
- **A bounty's share of a cost saturates.** The product is exact in `i128` and stops at `i64::MAX`, as
  04-capabilities/games.md, *A gain stops at the most an amount holds* asks of a bounty. Refused: an upper bound on
  `set_bounty_share`, which leaves the multiply able to fail for a share the mode's data sets;
  `Num::saturating_from_bits` then `ceil`, which stops at `Num::MAX`, 2^39, far below what an amount holds. Source:
  `sim/math/src/num/mod.rs:167`, whose saturating constructors take `i128` bits the same way; std's
  `i64::saturating_mul`.
- **The holders are listed once a player slot.** The list is built from runs of one slot, so no state of the units
  can build a list its own decoder refuses. Refused: a `debug_assert!` that a slot's units share a team, which
  states a rule of other modules in this one. Source: `slice::chunk_by` of std.
- **A probe's role carries its names.** `ProbeRole::Action(name)` and `ProbeRole::Modifier(name)` replace a
  `ScriptRole` and two names of the hooks package inside the crate. Refused: two more `&str` parameters, which
  three of five roles would pass empty. Source: the Rust API Guidelines, C-CUSTOM-TYPE, *unverified*.
- **A working copy is refreshed in place.** A call's copy of the players' and the mode's state takes each stored
  value by `StateValue::clone_from`, which reuses the buffer it replaces, so a refresh allocates only for a text or
  a list that outgrew its buffer. Refused: a compare before each copy, or a copy method of the mode's own, a second
  route beside the value's `clone_from`; change ticks of the state components, `DetectChanges::last_changed` of
  `bevy_ecs-0.20.1/src/change_detection/traits.rs:80`, since two writes of one world tick share a tick and Bevy
  clamps old ticks; no copy at all, since a script call cannot borrow the world its batch holds. Source:
  `Clone::clone_from` of std, whose contract is the reuse of the target's resources, as `String` and `Vec<T>`
  implement it.
- **An edit writes its package's index.** `PackageTree` holds indexes that match its files at every moment, so
  `dir` and `load` take `&self` with no lock, and a test reads its tree once and clones it for each case. Refused:
  a borrowed overlay over the base, since `PackagePlace` is `Clone + 'static`
  (`session/package-format/src/package_place.rs:12`) and a package's files hold their place by `Arc`; a
  process-wide tree in a `static`, which nextest's process a test makes useless.
- **The shipped creep AI's target order has a case of its own.** The orders tests of the facade keep their frozen
  scripts, which need no vision, as tests of the API; the order the package ships is held by a package match with
  each value of `avatars_first`, as 02-engine-core.md, *A rule's case starts from its setup* places it. Refused:
  loading the package's scripts in the facade's tests, whose matches bind no vision API.
- **A consumer names the declarations it ignores.** Each of the ten consumers writes the methods it
  reads and one `ignored!(…)` list for the rest; the traits stay as they are, with no default, so the check of the
  Structural rules table of `docs/design/02-engine-core.md` holds unchanged, and 326 empty bodies with their
  imports become ten lists. It adds two exported macros to `declarations`. Alternatives: the traits split by
  concern into books, script, world and schedule, with a consumer implementing only the concerns it reads, which
  narrows the recorded check, as a consumer no longer sees a new method of a concern it skipped, and leaves about
  110 empty bodies, since five of the ten consumers read across concerns (estimated from what each reads); the
  code as it is, where a new kind of declaration is an edit of ten files, nine of them a rote `{}`. Refused
  outright: default methods, the form of syn's `Visit` and serde's `Visitor`, *unverified*, which the recorded
  check excludes.

#### The session: protocol, host, runner, bots, console

- **The input window has one formula.** `InputRules` computes the most inputs by a tick and the window, saturating.
  Refused: the three copies, of which the client's multiplies unchecked. Source:
  `session/protocol/src/session_log/mod.rs:659-664`, `checked_carry.rs:70-75`.
- **A seed chain's length is checked as it decodes.** `SegmentCount` holds 1 to 1,024, so a corrupt private record
  is refused before a hash. Refused: a check in `SessionDir::restore`, a rule at one of the type's users.
- **A published log asks its seed by its shape.** `Session::seed_for(&shape)` reads the segment from the shape the
  file is written from. Refused: a segment stored in `PendingReport` beside the shape, a second copy of one fact.
- **A load keeps the check of the record it goes back to.** A load goes back to the latest checkpoint recorded,
  the restore's base, whose own signature 08-sessions.md, *A restore trusts its journal before its base* checks.
- **The file's length is counted beside its layout.** `LogRoom` lives in `file.rs` with one step for each element
  `encode` writes, and each step asserts the bound in every build. Refused: the length taken from an encode, a pass
  over the log for each entry.
- **The log indexes only the ticks that hold entries.** An empty tick costs no memory, so a decoded log's index is
  under an eighth of its entries' bytes; a tick with entries costs 8 bytes where it cost 4, and a lookup is a binary
  search. Refused: a lower file bound, which refuses an honest session of weeks; the dense index, 16 GiB for a
  hostile 4 GiB file (estimated). Source: the sparse offset index of a Kafka log segment, *unverified*.
- **One reader of a journal's frames.** `JournalFrames::stream` is the only parser; tests read through it by
  `JournalRecords`, behind `internals`. Refused: the slice iterator kept behind `internals`, a second parser.
- **The console's input is bounded by its pipe.** A bounded channel blocks the reader, and so the pipe's writer,
  at 64 lines of at most 64 KiB. Refused: dropping lines at the bound, which loses a request without a reply.
  Source: `std::sync::mpsc::sync_channel`, `BufRead::skip_until`, *unverified*.
- **A seq is a bounded count.** A seq decodes only up to 2^62, as a `Tick` does, so no count a
  file or a message carries overflows by what follows it, and the specification states the bound. Refused: a
  checked addition at each of the nine users, the present shape, which missed the carry one short of `u64::MAX`.
  Cost: a file whose seq passes 2^62, which no session reaches, no longer decodes. Source:
  `base/common/src/tick.rs:20,44-52`.
- **An input refusal's event carries its case.** `InputMessageRefused.error` is the `InputError`,
  logged as JSON as `JoinRefused` logs its own; the line's text changes from prose to the case's name.
  Alternative: the text kept, and a test that waits for one refusal compares prose.
- **An input stamped past the lead is refused.** The specification says both that such an input
  is logged and never applied, line 151, and that every logged input applies, line 152; the code does the first.
  The target is the second: the packet is refused with `AheadOfTime`, which ends the link, and the tags of the log
  and the journal move on. An honest client already holds such an input
  (`network/net/src/sim_client/mod.rs:805-815`), so only a broken client meets the refusal. Alternative: keep the
  code and correct line 152; cost: a state through four types for an input no honest client sends, and a logged
  input that does nothing. Source: 05-protocol-spec.md, *A late input applies at the next tick*, which cites
  Factorio's server.
- **The session's times are whole seconds in 32 bits.** `SessionTimes` holds two `u32` of seconds,
  so no sum with a clock overflows; the offer's bytes change, and `--grace` and `--restore-window` take at most
  2^32 − 1 s. Alternatives: `Duration`s with a checked `Deserialize` and a most of a day, which also bounds how long
  a server keeps a client retrying and refuses a host a restore window of days; the same with a most of 2^32 s, a
  check the narrower field makes needless. Source: `serde_core-1.0.229/src/de/impls.rs:2187-2196` refuses only an
  overflow of the nanoseconds.

#### Networking

- **The sender keeps its payloads inside the window.** A payload is sent only while the numbers from the oldest
  unsettled payload to the next are fewer than 64, so one ACK can name every payload a receiver's frame holds.
  Cost: 64 packets (76.8 kB) a round trip, about 660 kB/s at an RTT of 100 ms and a 60 Hz receiver. Refused: an
  advertised receive room as QUIC's `MAX_DATA` (RFC 9000 §4), which bounds the receiver's memory but not what one
  64-bit ACK can name; ACK ranges, which packet-session.md already refuses, and which is the option to reopen if a
  measured bulk transfer needs more.
- **Whether the sender was limited is a fact of the send.** `set_app_limited` at the end of each `take_over`, read by
  `on_acked` for each acknowledged packet. Refused: the test inside `on_acked`, which reads the bytes in flight as one
  ACK lowers them; one summed event an ACK, which neither RFC 9002's `OnPacketAcked` nor quinn does, and which would
  have to split an ACK that crosses the slow start threshold. Source: [RFC
  9002](https://www.rfc-editor.org/rfc/rfc9002) §7.8 ("When bytes in flight is smaller than the congestion window and
  sending is not pacing limited, the congestion window is underutilized") and Appendix B.5 (`if
  (IsAppOrFlowControlLimited()) return`, for each packet); quinn-proto, whose `poll_transmit` sets `self.app_limited =
  buf.is_empty() && !congestion_blocked` and whose acknowledgement of each packet passes it to `congestion.on_ack`
  ([connection/mod.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/connection/mod.rs)).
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
- **The mapping's nonce is the mapper's, and the epoch is read.** Source: [RFC
  6887](https://www.rfc-editor.org/rfc/rfc6887) §11.3 (in the Simple Threat Model a request whose nonce differs from a
  live mapping's "MUST be rejected with a NOT_AUTHORIZED error"), §11.4 (a reply is matched by protocol, internal port
  and nonce), §14.1.3 (the client listens on 224.0.0.1:5350 and maps again on an epoch that went back). How many
  routers enforce the nonce is *unverified*.
- **The UPnP agent takes no proxy.** `Agent::config_builder().proxy(None)`: ureq's default is
  `Proxy::try_from_env()` (`ureq-3.6.0/src/config.rs:1073`, the setter at `:557`).
- **A packet is admitted whole, and a charge travels with what it paid for.** Refused: a check at each store, which
  is today's four call sites and their one omission. Practice the design already cites for its budget:
  GameNetworkingSockets' `RecvBufferSize`, ENet's `maximumWaitingData`, QUIC's connection flow control; that each
  refuses a unit whole is *unverified*.
- **One send route, at the call.** Chosen in review. `MessageSender` is a system param that serializes when called and
  stages the bytes in the link's `Transport`, in call order, for one link or many: today's `MultiMessageSender`, the
  batch, with the single link its special case. It replaces transport.md's "A queued message keeps its channel's type
  until the flush", whose "A sender is a component, with no registry when it queues" no longer holds; transport.md's
  "A link's `Channels` queue its sends in a `Vec`" stays, and that `Vec` is where a message waits for the flush.
  Refused: typed senders with a stamp from a per-link counter, which makes each send borrow two components, merges
  every queue a link each frame and keeps the second route; order within one type only, which is bevy_replicon's,
  where a type is bound to one channel (`bevy_replicon-0.45.11/src/shared/message/client_message.rs:40`), and which
  lets a new type on a shared channel break an order silently. That ENet and GameNetworkingSockets queue on the
  connection at the call is *unverified*.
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
- **The remote estimate steps past a threshold and slews inside it.** The threshold is `max(step, 4 × jitter)`, `step`
  two ticks by default: a sample farther than four times the measured jitter is not noise. Refused: the EMA alone,
  which trails a standing server by nine to forty-nine sample intervals; a threshold in ticks alone, which noise
  passes at a high tick rate on a link with jitter; a pause of the estimate with `Time<Virtual>`, which is exact for a
  local match and wrong for a client that pauses beside a server that runs. Source: [RFC
  5905](https://www.rfc-editor.org/rfc/rfc5905) §5 (the clock is adjusted gradually "if the adjustment is less than a
  designated threshold", and set "if above the threshold") and §11.2.3 ("STEP means the offset is … greater than the
  step threshold … the clock is stepped to the correct offset"); [RFC 6298](https://www.rfc-editor.org/rfc/rfc6298)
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
  which no bound names. Source: [Rust API Guidelines,
  C-DEREF](https://rust-lang.github.io/api-guidelines/predictability.html). layering.md's "The link estimator and the
  timeline controller stay in `net-sync`" is kept.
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
- **A stream's seed is drawn from its parent's, and a seed is spent once.** `Seed::split` gives a child the next word
  of a SplitMix64 at the parent, so children are points the output function scatters over the one cycle of 2^64
  states: two streams of L draws overlap with a chance near 2L / 2^64. `Seed` has no `Clone` and no arithmetic.
  Refused: `seed + i` and `seed ^ k` on a generator whose state is its seed; a second gamma for each child, as Java's
  `SplittableRandom` keeps, which the project's `SplitMix64`, pinned to the reference words, has no place for. Source:
  the Rand book, which recommends a seed made from "a smaller key plus a stream counter" only "with cryptographic
  PRNGs" ([Parallel RNGs](https://rust-random.github.io/book/guide-parallel.html)); Java's `SplittableRandom::split`,
  which "constructs and returns a new SplittableRandom instance that shares no mutable state with the current
  instance" ([javadoc](https://docs.oracle.com/en/java/javase/21/docs/api/java.base/java/util/SplittableRandom.html)).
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

#### The client's view

- **A scene's node names are resolved at the looks' load.** One name list a model file, in `LookScenes`; every mask,
  bone, barrel, flash and turret of a look is a place in it. Refused: a list a state compared by content, which keeps
  strings and `Arc`s on the path of every state change; one table of every name of every scene, whose ids pass the
  256 bits of `NodeMask`; ranges into runs of `UnitLooks` for a model's upgrades and rounds, which a client object's
  models, built outside `UnitLooks`, could not index. Source: the game resolves a state's bones and sub-objects to
  indices once, `../GeneralsX/Core/GameEngineDevice/Source/W3DDevice/GameClient/Drawable/Draw/W3DModelDraw.cpp:571-592`;
  the repository's Direction, "A name is resolved once".
- **A turret's nodes belong to the model that holds them.** `TurretNodes` is a component of the model, written as it
  is dressed. Refused: one pair on the drawing's root, which the model dressed last overwrites and a replaced model
  leaves dangling.
- **Each run of the effects is a resource, and a root in its list is a handle.** The pass that moves an entry each
  frame is the one that finds its root gone. Refused: a component on the root with an `on_remove` hook, which moves a
  root spawned whole to a second archetype a frame later, needs the book and the run together where a hook's world
  lends one resource at a time (`bevy_ecs-0.20.1/src/world/deferred_world.rs:484`, no `resource_scope`), and turns the
  runs' tests, which need no app, into app tests; one resource with public fields, which keeps the single mutable
  borrow. Source: 02-engine-core.md, *A client module list*, "no system takes a part of a capability the mode lacks
  as an `Option`".
- **One detector of a shot.** `FireSeen` holds the tick a slot last fired, set where a `ShotSeen` is pushed; the
  look's phase reads it. Refused: a second rise detector a frame, `SlotShots`, which stamps a shot a rollback moved a
  second time. Source: 02-engine-core.md, *A shot plays in its tick's first prediction*.
- **The cap evicts from a list a rank.** Intrusive `older` and `newer` links in `Particle`, a head and a tail a rank.
  Refused: a heap by rank and age, which the death of an arbitrary particle cannot update in place; the scan of every
  slot. Source: the game keeps `m_allParticlesHead[priority]` and `m_allParticlesTail[priority]`,
  `../GeneralsX/Core/GameEngine/Source/GameClient/System/ParticleSys.cpp:3134-3135,3484`.
- **A group's quads are swapped into its mesh.** `mem::swap` of each buffer, so a frame copies nothing and allocates
  nothing of its own; the clone Bevy's extraction makes stays (`bevy_render-0.20.1/src/render_asset.rs:349-364`).
  Refused: a render-world-only mesh inserted anew each frame, which trades the clone for allocations of its own and
  rests on inserting an asset again under a live handle, *unverified*.
- **A held clip is posed once and stopped.** `animate_targets` evaluates every target of a player with an active
  animation each frame and passes a clip node with none (`bevy_animation-0.20.1/src/lib.rs:1097-1113,1217-1270`), and
  `AnimationPlayer::stop` leaves the pose as written (`:888-891`). Refused: a list of the moving roots beside
  `LookStates`, a second record of what each `DrawShow` already knows.
- **Textures of models and effects live in the render world alone.** `load_materials` and the image loader's usage
  are `RENDER_WORLD`, as the terrain's image and meshes are; meshes stay in both, which the pointer's triangle test
  reads. Source: `bevy_gltf-0.20.1/src/loader/mod.rs:229-231,1228-1262`;
  02-engine-core.md, *A unit is picked by its drawn triangles*.
- **One reader a package source.** The builder moves the reader out of an `Option`; Bevy calls it once a build
  (`bevy_asset-0.20.1/src/io/source.rs:175`), and a reader may borrow the source (`bevy_asset-0.20.1/src/io/mod.rs:217`,
  `async-lock-3.5.0/src/semaphore.rs:93`). Refused: `Clone` and `Arc<Semaphore>` for a second reader nothing builds.
  Source: 02-engine-core.md, *At most four glTF loads at a time*.
- **A segment is clipped before it becomes cells.** Liang-Barsky on the grid's rectangle, then Bresenham between two
  cells; the height grid is walked from its entry to its exit with one plane a region past its edge. Refused: clamping
  each end's cell, which `cells_at` promises and which bends the outline's slope. Source: Liang and Barsky, "A New
  Concept and Method for Line Clipping", 1984; Amanatides and Woo, "A Fast Voxel Traversal Algorithm for Ray Tracing",
  1987, both *unverified*.
- **A particle group sorts by its cloud's centre.** Each group's entity carries the bounds of its
  quads, so the transparent phase orders it against a unit's blended parts by where its particles are
  (`bevy_pbr-0.20.1/src/render/mesh.rs:1026-1031`, `bevy_core_pipeline-0.20.1/src/core_3d/mod.rs:441-449`).
  Alternatives: every particle after every model by a stated depth bias: one fixed order, and smoke behind a glass
  part draws over it; one mesh of all groups sorted a particle: exact, and needs a texture array or an atlas the
  material does not have. Today every group sorts at the world's origin. Source:
  02-engine-core.md, *The ground's overlays draw first of the blended meshes*, which refuses a bias on the particles
  to keep them ordered against a unit's blended parts.
- **Particles, wreck pieces and falls are drawn between their last two steps.** Each keeps its
  place before its last step and is drawn at the step clock's fraction between the two, as a chassis already is: at
  120 frames a second they move every frame, one step late, for 12 bytes a particle and a build of the quads every
  frame a particle lives. Alternatives: drawn at the stepped place as today and as the game, which steps and draws 30
  times a second: three frames of four hold still beside units that glide, and the quads are built only in a frame
  that stepped or whose view turned; extrapolated by the velocity: no latency, and a bounce and a damped stop
  overshoot. Source: `ChassisRun::turns`; 02-engine-core.md, *A system steps as its file says* fixes when a system
  steps, not when it is drawn.
- **The effects load as the match starts, a track at its first play.** A sound effect's files are asked for as the
  match starts, as today, so an effect plays in the frame that asks for it; a music track is asked for when it
  first plays and stays, so a track never played is never read and none is read twice. A track's first bar starts
  some frames late, as Bevy's output waits for the source (`bevy_audio-0.20.1/src/audio_output.rs:95,110`), which
  music does not show. Refused: every file at its first play, under which the first shot of a weapon type sounds
  after its muzzle flash; everything at the start, as today, about 80 MB for a playlist of 20 tracks of 4 MB
  (estimated) held for the match; a track dropped once it played, two tracks in RAM and each read again every round
  of the playlist. Why: data read often stays in RAM, and large data read rarely loads on demand.

#### The client's UI and the small apps

- **A game is one task.** The process, its pipes, its pending calls and its events belong to one spawned task, and
  callers hold a channel's sender. Refused: `Arc<Mutex<_>>` beside a reader task, whose split state let the
  output's end stand for the exit; `Rc<RefCell<_>>` on a `LocalSet`, which rmcp's `Send + Sync` handler cannot
  hold. Source: tokio's tutorial, *Channels*, "spawn a dedicated task to manage the resource", *unverified* here;
  `$CARGO_HOME/registry/src/<index>/tokio-1.54.1/src/sync/mutex.rs:26-32` prefers the standard mutex where no
  guard crosses an await, which is the table's case.
- **A game's output is read as bytes.** A line that is not UTF-8 is logged as a stray line, as the game's own
  reader takes its input (`session/host/src/console/console_stdio.rs:58-60`). `LineReader` stands on `fill_buf`
  and `consume`, cancel safe by
  `$CARGO_HOME/registry/src/<index>/tokio-1.54.1/src/io/util/async_buf_read_ext.rs:270-274`.
  Refused: `lines()`, whose `InvalidData` (`…/tokio-1.54.1/src/io/util/read_line.rs:77-83`) ended the reader.
- **A game's standard error is piped and copied.** The MCP server copies each line to its own standard error and
  keeps the last 20, which a failure names when the console sent no error, so a refused command line reaches the
  caller. The log still stays on standard error, as 02-engine-core.md, *A game's console is its standard streams*
  says. Refused: inherited, under which the commonest failure of `game_start` has no text.
- **The game counts a run's ticks.** `sim_run` sends `RunTo::Ticks` as it reads; the game makes it a tick as the
  run starts (`session/host/src/console/match_console/mod.rs:336-341`). Refused: the MCP server's own sum, a second
  route that overflowed.
- **The client opens its console before its load.** As the server does, so 02-engine-core.md, *A game's end
  answers its calls* holds for both. Refused: after the load, which hides a mode that does not load.
- **A window keeps one of three things.** `WindowKeeps` carries the data of its case. Refused: two `Option`s,
  whose fourth combination panics in the report's plugin.
- **The power bar's fill remembers its state.** Refused: the rectangle as the sign of a change, equal across
  tiles in separate textures.
- **A cast button aims as its action takes.** A button of a cast that takes nothing orders at once,
  one that takes a point aims at the ground, one that takes a unit aims at a unit, by the `Takes` the cast keys
  use. This widens 02-engine-core.md, *The command panel shows casts*, whose "aimed at the ground" holds for point
  casts only. Refused: every cast aimed at the ground, which `Action::start_target` refuses for a unit's cast
  (`capabilities/core/actions/src/action.rs:132-141`); a unit cast hidden from the panel, which leaves the action
  to the keys alone. Source: Zero Hour's command buttons carry `NEED_TARGET_POS`, `NEED_TARGET_ENEMY_OBJECT`,
  `NEED_TARGET_ALLY_OBJECT` and `NEED_TARGET_NEUTRAL_OBJECT`, and a button with none fires at once.
- **The client's jobs are subcommands.** `campfire-client join | local | report`; the join line the
  server prints and the MCP server's instructions follow. Alternatives: keep the flags, at no cost to anyone who
  types the line today, with the parse held by nine attributes and two `expect`s; or keep the flags and add the
  subcommands as a second spelling, which is two routes. Source: clap's derive, a subcommand enum for a program's
  jobs, as the verifier (`apps/verifier/src/command_line/mod.rs:16-51`), cargo and git.

#### The importer's file formats

- **An animation's frame count is a checked type.** `FrameCount` holds 1 to 65,536, and no reader or converter
  sizes anything by it. Refused: a check in the converter alone, as the next user of the count repeats it; no bound
  with the loops removed, as `frame / rate` is no longer exact past 2^24 and a count the format cannot key is no
  animation. Source: W3D's raw channel holds `FirstFrame` and `LastFrame` in 16 bits, read beside `NumFrames` in
  `../GeneralsX/Generals/Code/Libraries/Source/WWVegas/WW3D2/hrawanim.cpp` lines 228 and 464.
- **A track holds the keys a line needs.** A key equal in every bit to both its neighbours is not written, and
  every track keeps its first and its last frame, so each clip still plays its animation's length. Refused: a
  tolerance, which changes what plays; one key for a constant track, which shortens the clip Bevy plays. Source:
  glTF 2.0, a sampler of linear interpolation is exact between equal keys; gltfpack removes such keys by default,
  *unverified*.
- **A behavior's class is parsed once.** `ModuleClass::of` is the only reader of the class token, and the suffix
  rules for AI and upgrade modules live in it. Refused: reordering the present chain so that combat sees a
  gatherer's module first, which fixes one order and leaves the next overlap to the next reader. Source: the game
  registers each module class once by name, in
  `../GeneralsX/GeneralsMD/Code/GameEngine/Source/Common/Thing/ModuleFactory.cpp`, *unverified* beyond the file's
  presence.
- **A closed set of INI names is an enum with one lookup.** `IniLine::listed` over a `const` table, as
  `particle_system_ini.rs` already does privately. Refused: `EnumAll` with a `name()` for every small enum, as
  `DamageType` has, where a two-column table states the same in fewer lines; `DamageType` keeps its form, its
  `name()` being used to write names out.
- **The list files share their walk and the others keep their own.** `IniLines::lists` serves `FXList.ini` and
  `ObjectCreationList.ini`. Refused: one tree reader for every nested file, as an object's block opens by rules
  that depend on the block it is in (`ObjectFiles::opens`) and `AIData.ini` is one file of its own grammar, so the
  tree would take a predicate as complex as the two stacks it replaces.
- **W3D's shader codes are four enums.** Source: `W3DSHADER_SRCBLENDFUNC_*`, `W3DSHADER_DESTBLENDFUNC_*`,
  `W3DSHADER_PRIGRADIENT_*` and `W3DSHADER_DETAILCOLORFUNC_*` are four enumerations of different numbering,
  `../GeneralsX/GeneralsMD/Code/Libraries/Source/WWVegas/WW3D2/w3d_file.h` lines 786 to 830. Refused: prefixed
  `u8` constants, which still compare with each other. Variants past those the converter reads are `Other`.
- **The GLB builder's document is private.** Refused: keeping the field and adding a release assert alone, which
  finds a foreign buffer view only when a file is written. Source: Rust API Guidelines, C-STRUCT-PRIVATE.
- **A size a file states has a named bound.** A map unpacks to at most 64 MiB, an archive's entry
  list is at most 16 MiB, a map object's angle at most 32 turns; past each, that file or object is refused with its
  own error. Derivations: the install's 150 packed maps are 46 MiB together; 16 MiB is 59,000 entries of the
  game's longest path, 260 bytes, where the install holds about 25,000 files in all; the game's own writers keep
  an angle within one turn. Alternatives: measure the install's largest unpacked map first and set the bound to
  four times it, which costs one run of the Zero Hour check before the batch; keep the file's own size as the
  bound, which costs nothing and leaves a 16 MiB map able to ask for 4 GiB. Source:
  `miniz_oxide::inflate::decompress_to_vec_zlib_with_limit`, which the zlib arm already calls, is this contract.
- **A stage with no texture ids draws no texture.** The reader gives `None` for a stage with no
  `TEXTURE_IDS` unless it is the first stage of the first pass and the mesh holds a texture, as the game installs
  its defaults for pass 0 alone, `WW3D2/meshmdlio.cpp` at "Install the default materials to use in the absence of
  an array". A detail stage that drew texture 0 then draws none. Alternative: keep texture 0 and record the
  difference as a loss of the import, which costs nothing and keeps a picture the game does not draw. The
  defaults of materials and shaders stay index 0 in every pass.

#### The importer's conversion

- **A per-object fault is the inner result.** A function that can drop its object's part returns
  `Result<Result<T, XDropCause>, ZeroHourError>`, and one of three outcomes an enum. Refused: a variant of the
  fatal enum caught two frames up, today's form, which one of two callers forgot. Refused: sub-enums that split
  the fatal enum by level, which rename some fifty variants for no caller that tells the levels apart. Source:
  the nested result of [sled's error handling](https://sled.rs/errors.html), *unverified*; 09-zero-hour.md,
  *A fault of one object drops its part*.
- **A projectile type has one look.** A weapon's hit effect and exhaust join what makes two projectiles alike, so
  weapons whose shells look different get types of their own, as those of different flight do. Refused: the last
  weapon's look, today's result, which depends on name order.
- **A button is checked whole before it declares.** A plan built from reads, then one commit. Refused: undoing a
  declared type on a late drop, which needs a second path through the names. Source: the parse step of
  [Parse, don't validate](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/), *unverified*.
- **One log of losses, written where the loss happens.** Refused: a `Losses<C>` in each stage merged by a list of
  fields, today's form, where a stage left out of the merge loses its losses and nothing fails. Source:
  09-zero-hour.md, *The stages give a type's sections to one store*; rustc lends one `DiagCtxt` to every pass,
  *unverified*.
- **One modifier type on the write side.** `ImportedModifier` in the importer. Refused: `Serialize` on the
  engine's `ModifierData`, the form the importer uses for `AttackData` and `TrainData`: `StatChange`, `AuraData`,
  `Reapply` and `IntervalRevival` only read (`capabilities/stats/src/stat_change.rs:10`,
  `capabilities/stats/src/modifier_data.rs:130`, `:152`, `capabilities/stats/src/interval_revival.rs:8`), so their
  write side would be engine code with one caller.
- **Stages share one entry shape and no trait.** The stages are a fixed order with different results, so a trait
  would add dispatch for no caller. The looks' helpers, `WreckImport`, `ChassisImport`, `SoundImport` and the
  panel, keep their closures, which are their tests' seam, and write to the same `LossLog`.
- **A name is claimed once.** `Names::claim` converts and checks. Refused: a table built whole at the read for
  every kind, which fails an install on two unused sounds that fold to one name, where it imports today. Source:
  the Direction of AGENTS.md, "A name is resolved once".
- **Actions merge by one checked insert.** The five sources of the mode's actions go through one function that
  asserts a new id in every build. Refused: an `Actions` store beside `Modifiers`, as stages read each other's
  actions by their types, and each kind's prefix already makes a clash a logic error.
- **The written core files are the load check's source.** The writer keeps what a load reads and the check loads
  by fingerprint through `ModeRead::found`, the route a client's store takes
  (`session/package/src/mode_packages/mode_read.rs:56-89`), which also checks both fingerprints. Refused: a second
  `PackagePlace` in memory, which must resolve `..` itself and name a directory nothing reads.
- **Files to write are named by type.** The format's owner walks its own fields. Refused: the scan of every
  string of two files serialized again, where a model named by another type writes no file.
- **The fixture import's fingerprint is pinned.** A pinned file holds it and `CAMPFIRE_BLESS=1` writes it, so each
  OS's ordinary test run shows 09-zero-hour.md, *One reproducible package*, and a batch shows whether it changed
  the bytes. Refused: the golden file of the Zero Hour check alone, which needs the install.
- **A weapon action's id holds all that decides it.** The id takes the slot's preference as it
  takes the gate and the carrier, `weapon_cannon_vs_i`, so one weapon held with two preferences is two actions.
  This renames the actions of every slot with a `PreferredAgainst`, which a package that patches the import sees.
  Alternative: the preference on the holder's weapon slot, where the game keeps it
  (`GeneralsMD/Code/GameEngine/Source/GameLogic/Object/WeaponSet.cpp`, the `PreferredAgainst` field of the weapon
  set), which changes the engine's `AttackData` and the decision *The import converts what the choice and the
  answer read*. Alternative: the kinds' full names in the id, which drops a weapon whose name passes some 20 bytes.
- **The converted models stay in memory until the write.** A look reads its model's top, the
  bound of the built positions (`apps/import/src/zero_hour/model_writer.rs:1003-1023`,
  `apps/import/src/gltf/model_bounds.rs:38`), and the looks must exist before the type set closes, so each model
  is built before the import knows whether it is written. The target keeps the one build and the
  hold, about 0.33 GiB for most of the run and 0.7 GiB at the end of the looks (estimated), under one owner with
  a stated bound, and amends *The stages give a type's sections to one store*, whose text says each stage's data
  drops as it ends. Alternative: build each written model a second time at the write and hold none, a peak near
  0.37 GiB for about 1.9 times the model building (estimated: 89 % of the model bytes are written). Alternative:
  split the builder into a measuring and an encoding pass, a second route to the bounds. Alternative: looks made
  on demand after the types close, which changes the loss *A look is a unit type's* counts and six readers of the
  looks' additions.

#### The rules tests, the checks and the workspace

- **The lockfile is checked inside the gate.** In CI the gate's first step compares `Cargo.lock` with the commit, so
  the check holds whatever the workflow's line says. Refused: `cargo --locked xtask gate` in the workflow alone, a
  spelling whose omission passes, which 02-engine-core.md, *CI is read from `CI`* refuses for the format; `--locked`
  in the alias, which refuses a local run after a manifest edit. Source: cargo writes the lockfile on any command
  without `--locked` (the cargo book, `Cargo.lock` and `--locked`, *unverified*).
- **Each binary the workflow starts reads `CI` by presence.** The xtask and the LAN check, whose `verify` the
  cross-verify job starts by itself, each take `env::var_os("CI").is_some()`, the predicate of the decision.
  Refused: a flag the xtask passes, which the workflow's own `verify` line would have to spell.
- **A replaced process keeps its own end.** `replace` records what `try_wait` finds and kills only a process that
  runs. Source: std `library/std/src/process.rs`, the doc of `Child::kill`: "If the child has already exited,
  `Ok(())` is returned", so a kill cannot tell a crash from a stop.
- **The document rules read the working tree.** They read every text file under the repository's root but the
  skipped directories, a new file before its commit among them, so a local run is at least as strict as CI's.
  Refused: `git ls-files` in a test, a process and a second route for a tree with no `.git`; an ignore-file parser,
  a dependency for two patterns.
- **An error is found by what binds it.** The rule reads the names a function binds from `Err(..)` and from the
  closures of the error combinators, and looks for those names written alone. Refused: one name for every such
  binding, which renames some 130 bindings, a search's `Err(at)` among them; types, which no syntax test resolves.
- **The clock's types are the wall-clock ban.** A crate a match runs on names neither `Instant` nor `SystemTime`
  in any path, an import included, so no alias reaches `now`. Refused: clippy's `disallowed-methods`, the canonical
  form, which resolves a call to its definition: clippy reads the nearest `clippy.toml` alone, so each crate of the
  sim's closure would need a generated file (clippy's configuration lookup, *unverified*).
- **A root re-export is the crate's outside name.** Production code names a sibling module's item by its module
  path, never by the root's `pub use`, so the cycle rule sees every edge. Refused: resolving root names in the cycle
  rule, a second reader of `pub use` for a form no file uses.
- **An OS constant of std is the platform crate's.** `std::env::consts` and the path separator constants are named
  in `platform` alone, behind `ExecutableName`. Refused: the constants where they are used, as cargo itself joins
  `EXE_SUFFIX` (*unverified*): the project's rule is that one crate differs by OS, and a constant whose value
  differs is such a difference.
- **A heading link is checked by GitHub's anchor.** Lowercase, punctuation removed, spaces to hyphens, a repeat
  numbered. Source: GitHub Docs, Basic writing and formatting syntax, Section links (*unverified*). Refused: a
  Markdown crate, which 02-engine-core.md, *A citation's title is its bold lead, whole* already refuses.

# Part 2: Plan

125 batches, 574 items, one commit a batch: the items that change the same code, with their tests, leaving
`cargo xtask gate` passing. An item gives its location, its defect and its target shape, named as the proposal
names it; an item marked **Bug** adds the test that shows it before the change. Whoever addresses an item deletes
it, and a batch with no item left is deleted with its heading. A batch's `Removes` names its root causes by number.

The order is the one to run them in:

- **A batch follows every batch it needs,** named in its `Needs`: one that declares a type it uses, and, for a
  batch that moves or splits files, every batch that edits those files by line.
- **The suite's longest test first.** The 3v3's scripted match is 22.4 s of the suite's 26.0 s, and every later
  batch pays for the run.
- **Then by what a batch ends.** A batch with a bug re-read for this document goes before one with a traced bug,
  then one with a suspected bug, then the rest; a batch that only moves files goes last. Within each, the batch
  with more bugs goes first. A batch is as urgent as the most urgent batch that waits for it, so a type a bug fix
  needs comes just before that fix.
- **Then lower layers first,** in the order of the proposal's areas, so a change below is in place before its
  users are touched.

Line numbers are those of the code at `116fc2461`. A batch refreshes its own as it starts; where an earlier batch
split a file, the item's function names find the place.

A batch that changes a format, a snapshot, the wire or a log's tag writes its pinned files again in the same
commit. The Zero Hour check's golden file changes with the importer's batches that change bytes or losses, and
writing it again needs the game's install.

## Batch 1: Harness matches pay for what they check

Area: The deterministic core and the test harness. Removes: R5, R8.

Files: `test/harness/tests/runner/`, `test/harness/src/{moba_3v3/mod.rs, golden/mod.rs, bench/}`,
`sim/sim/src/state_registry/mod.rs`, `docs/design/02-engine-core.md`
Needs: nothing
The harness's suite takes 26.0 s of a bound of 30 s; each test plays the ticks and loads its rule needs, for whoever
waits on `cargo xtask test`.
- [ ] `test/harness/tests/runner/match_3v3/mod.rs:43`, `:305` to `:319`; `test/harness/src/moba_3v3/mod.rs:192`,
  `:206` to `:213`. The scripted match plays 15,200 ticks, 22.4 s in a shared run, and 12,000 of them farm to level 6
  for `assert_farm`, a rule the showcase's setup reaches in its tick 21. Target: `TICKS = 4_000`, `SEGMENTS = 4`,
  `log.segment() == 3`; `FARM_END`, the farm's and its learns' stamps, and `assert_farm` at
  `match_3v3/showcase.rs:140` are deleted; the golden `3v3` is blessed; 02-engine-core.md, *A match's replay test
  replays its segments* drops "its play of 15 s" for the new measure. Test: the match's own asserts of the start,
  the skirmish, the camp, the gold and the learning hold unchanged.
- [ ] `test/harness/tests/runner/proving_match/mod.rs:219`, `:358`. The proving mode's golden play of 600 ticks sits
  outside a `scripted_match` module, 1.58 s, and its twin pays two hashes by type and a delta each tick to compare one
  golden, 1.15 s. Target: the first moves into `proving_match::scripted_match`; the twin holds a `Golden`, public,
  and records `game.state_hash()`. Test: both compare the golden `proving` unchanged.
- [ ] `test/harness/tests/runner/joins.rs:31` to `:63`. One test loads the 3v3 three times and plays 3,700 ticks,
  1.78 s; the first match only names Veil's type. Target: two tests, a joiner of an open slot and a taker of a bot's,
  each one load and 1,251 ticks, Veil's type read from the packages' unit names. Test: the asserts as they are.
- [ ] `test/harness/tests/runner/late_rules.rs:21`; `test/harness/tests/runner/match_3v3/showcase.rs:162`. One match
  each, 1.47 s and 1.09 s in a shared run, which the nextest configuration's own note puts at over 2.6 times a run
  alone; the first plays 1,200 ticks of an empty pick before its first rule. Target: each is timed alone; the late
  rules' test, when over 1 s there, starts from `Moba3v3::quick_pick()`, the 3v3 with the showcase's edit of
  `params.pick_ms` to 1000, and each tick number of its asserts and comments falls by 1,180, as its timers start at
  the pick's end. Test: the asserts as they are, at the moved ticks.
- [ ] `test/harness/tests/runner/resume.rs:83` to `:110`. Each resume replays its segment in turn, 1.77 s and 1.19 s.
  Target: `Checkpointed::check` maps its checkpoints through the `Parallel::map` that
  `ReplayRecord::assert_segments_replay` uses, so the three resumes run on the cores the run leaves. Test: the
  asserts as they are.
- [ ] `sim/sim/src/state_registry/mod.rs:655` to `:673`. A hash costs held types times entities lookups, estimated
  30,000 for 500 entities and 60 held types, and every recorded match pays it twice a tick. Target: first the bench
  `integration/state_hash/3v3_wave`, the 3v3 at tick 2,800, with the walk and the holders' route as two functions in
  one build; then *State hash by holders* with the measured share, and `docs/research/state-hash-walk.md` and the
  decision gain the result. Test: `hash_by_type` by each route is equal on `varied_world` and on each tick of the
  proving match.
- [ ] `test/harness/src/bench/allocations.rs:123`. The doc cites "the architecture review's decision D30", a number
  of no document. Target: the sentence ends at "started", citing 02-engine-core.md, *No allocation on a hot path*.
  Test: the `rules` test of citations passes.

## Batch 2: Bounds on streaks, riders and payloads

Area: Combat, projectiles and interaction. Removes: R1, R2, R8.

Files: `capabilities/combat/src/{weapon/mod.rs,weapon/tests.rs,weapon_names.rs}`,
`capabilities/combat/src/shot_streak/{mod.rs,tests.rs}`,
`capabilities/interaction/src/{riders.rs,fire_point.rs,containers.rs,interaction_rules.rs,lib.rs}`,
`capabilities/capabilities/tests/interaction/riding.rs`, `docs/design/04-capabilities/combat.md`
Needs: nothing
Four values of a package or a snapshot that abort the server or the load; first, as each is a crash.
- [ ] `capabilities/combat/src/shot_streak/mod.rs:118-119`, `:283-285`,
  `capabilities/combat/src/weapon_names.rs:227-233`. **Bug, verified.** `Heat::stage` is
  `u8::try_from(at).expect("a streak's stages fit u8")` and the load checks the stages' order, not their count: a
  weapon of 257 stages aborts the server at the shot that reaches its last stage. Target: `Stages`, `StageIndex`;
  `WeaponNames::streak` calls `Stages::new`, and the stage test leaves `rule`. Test: in `weapon/tests.rs`, 256
  stages build, and 257, none, and two of equal shots each return `CombatDataError::Stages`; in
  `shot_streak/tests.rs`, a streak of 256 stages of shots 1 to 256 is at index 255 after its 256th shot and after
  its 257th. The decision joins combat.md beside *A shot streak gives a stage's modifier*.
- [ ] `capabilities/interaction/src/riders.rs:80-82`, `:256-258`. **Bug, verified.** `check` ends with
  `self.room() <= spec.capacity`, a `u32` sum of decoded rooms: two riders of room `u32::MAX` overflow inside the
  restore's check, which aborts under `overflow-checks`. Target: `Riders::check` as DATA states it. Test: beside
  `capabilities/capabilities/tests/interaction/riding.rs:271`, `Release::refusal_into` returns a refusal for a
  container with two riders of room `u32::MAX`, with one rider twice, with a rider whose `Riding` names another
  container, and with `held_from` and no rider.
- [ ] `capabilities/interaction/src/riders.rs:236-259`, `capabilities/interaction/src/containers.rs:141`, `:341-343`,
  `:399`. **Bug.** `check` never reads `Rider::point`, and `rider_at`, `carry` and `aim` index the type's points by
  it: a restored rider of `point = Some(0)` in a container of no points panics at the first `carry`. Target:
  `FirePoint` and the point tests of `Riders::check`; the three sites index by `FirePoint::index`, and `take`
  makes one by `FirePoint::new`. Test: the same fixture refuses a point in a container of `FireSpec::None`, a point
  equal to the count of points, and one point held by two riders.
- [ ] `capabilities/interaction/src/interaction_rules.rs:138-147`. **Bug, verified.** `room += u64::from(each) *
  u64::from(payload.count)` overflows on two entries of size and count `u32::MAX`, and the load aborts where the
  rule returns `EnterError::Payload`. Target: inside the loop, `room = room.checked_add(u64::from(each) *
  u64::from(payload.count)).filter(|&room| room <= u64::from(capacity)).ok_or(EnterError::Payload)?`. Test: a
  payload of exactly the capacity loads, one more returns `Payload`, and two entries of `u32::MAX` by `u32::MAX`
  return `Payload`.

## Batch 3: The queue's closed set and production's restored state

Area: Production, progression and orders. Removes: R1, R2, R3, R6, R9.

Files: `capabilities/production/src/{queued_spec,train_spec,research_spec,trains,train_exit,research_check}.rs`,
`capabilities/production/src/{production_books,held_places,production_column,supply_cost_book,lib,doors}.rs`,
`capabilities/production/src/{made_at,train_queue,site,kept_spawns}.rs`, `power_speed/{mod,tests}.rs`,
`gather_loop/{mod,gather_view}.rs`, `capabilities/capabilities/tests/{production/*.rs,scripts/script_facts.rs}`
Needs: nothing
Ends three panics a script, a package and a snapshot reach in a server, and the lookups that tell a queue's kinds
apart; second, as each is a crash of the match.
- [ ] `capabilities/production/src/production_column.rs:219`, `:347-351`. **Bug, verified.** `fill_row` copies every
  queued action and `queue` resolves each with `column.trains.get(action).expect("a queue holds trains")`, while a
  queue holds researches too (`trains.rs:72`): the first read of `unit.queue` on a producer with a research panics.
  Target: the column's `queued: ById<ActionId, QueuedSpec>`; `queue` maps `QueuedSpec::train` and skips a research.
  Test: in `script_facts.rs` beside `:192`, a queue of a grunt's train, a research and a grunt's train reads
  `["grunt", "grunt"]`.
- [ ] `capabilities/production/src/trains.rs:308-348`, `:401-405`, `:771-777`, `held_places.rs:44`, `:51`,
  `production_books.rs:26-27`, `lib.rs:285-286`. A queue's two kinds are told apart by which of two books answers,
  with two `expect`s for the other. Target: `QueuedSpec` and its book, matched by `finish_trains`, `Trains::give`,
  `HeldPlaces::admits`, `ResearchCheck`, `SupplyCostBook::new` and `TrainQueue::check`; `trains.rs` splits as LAYOUT
  says. Test: `QueuedSpec::book` over a train, a research and a cast gives `Train`, `Research` and no entry;
  `TrainQueue::check` is false for an entry whose action is the cast.
- [ ] `capabilities/production/src/doors.rs:116-130`. **Bug, verified.** `pass` on a closed door always returns
  `Some(door.open_at)`; with an opening time of 0 that is `now`, the queue is due again next tick, and with open and
  closing times that sum to at most 1 tick the door is closed by then and opens again, for ever; `doors_data.rs:11-16`
  and the importer take zeros. Target: `Doors::pass` of DATA. Test: on a closed door with all three times
  `Ticks::ZERO`, `pass(0, Tick::new(5), times)` is `None` and the door's `left` is `Tick::new(5)`; with an opening of
  2 ticks it is `Some(Tick::new(7))`; a producer of such doors spawns a train of no time in the tick it is ordered.
- [ ] `capabilities/production/src/made_at.rs:60`, `held_places.rs:75-76`. **Bug, verified.** `MadeAt::check` accepts
  any place and `release` indexes `self.0[usize::from(place)]`, so a snapshot's unit of a place its producer lacks
  panics the match as it dies. Target: `HeldPlaces::release` by `get_mut`. Test: for two places, `release(2, unit)`
  is `false` and both stay; a restored unit with `MadeAt { place: 9 }` of that producer dies and the match runs on.
- [ ] `capabilities/production/src/train_queue.rs:232-235`, `site.rs:164-168`. `paid` is a copy of
  `action.resource_cost(rank)` that the check holds only to a known resource and an amount from 0, so a snapshot's
  cancel refunds what it likes. Target: `TrainQueue::check` compares each entry's run, and `Site::check` its `paid`,
  with the book's cost at the entry's rank. Test: with a cost of 30 gold, a queue whose entry paid `[gold 1]` fails
  the check and one that paid `[gold 30]` passes; the same two for a site.
- [ ] `capabilities/production/src/trains.rs:131`. **(suspected)** The research check's `Query<Queues>` has no
  `Allow<Disabled>`, unlike `OwnedUnits.queues` at `holdings.rs:89`, so a research queued by a producer that rides
  would be queued twice; no type that rides and researches is known. First the test: a producer with a queued player
  research becomes a rider; a second producer's order of that research queues nothing and pays nothing. Target: the
  filter of `holdings.rs:89` on that query.
- [ ] `capabilities/production/src/gather_loop/gather_view.rs:525-533`,
  `capabilities/production/src/gather_loop/mod.rs:117-118`. A worker that carries one resource and is ordered to a
  node of another loses its load at the order: `resolve` keeps a load only of the ordered gather's resource and
  the loop writes what `resolve` kept. No test shows it and no decision records it. Target, by *A worker delivers
  what it carries before it gathers another resource*: `resolve` keeps every load and gives
  `GatherStep::ToDropOff { drop_off: None }` for it, whose drop-off is sought by the load's own resource, as
  `gather_view.rs:307` and `:433` already ask. Test: a worker with a gold and a wood gather that carries 3 gold is
  ordered to a wood node; its player's gold rises by 3 before the first wood.
- [ ] `capabilities/production/src/gather_loop/mod.rs:393-413`, `capabilities/production/src/gatherer.rs:142`.
  **(suspected)** `collect` adds to the carried amount under the gather's resource, and only a `debug_assert_eq!`
  holds that the load is of that resource; the restore check bounds the load's resource index alone, so a
  snapshot of a worker at a node with a load of another resource would turn one resource into another in a
  release. First the test: such a snapshot, restored and stepped. Target, if it does: `GatherView::step` gives

  `Step::Deliver` for a load of another resource before a take.
- [ ] `capabilities/production/src/power_speed/mod.rs:50`, `:63`, `power_speed/tests.rs:7`. A set of three kinds is a
  `u8` built with `1 << kind as u8`, and the test's fixture is named `zero_hour`, a game's name in a capability.
  Target: `SlowedKinds`; the fixture is named `halved_when_short`. Test: the existing ones pass.

## Batch 4: Checked counts

Area: The session: protocol, host, runner, bots, console. Removes: R1, R2, R4.

Files: `session/protocol/src/{input_seq.rs,input_rules.rs,input_chain/,stamp_count/,receipt/,seed_chain/}`,
`session/protocol/src/session_log/{checked_carry.rs,mod.rs,durable_head.rs,file.rs}`,
`session/host/src/{messages,client}/`, `network/net/src/{sim_client,sim_server}/`, `docs/design/05-protocol-spec.md`,
`docs/design/08-sessions.md`
Needs: nothing
It stops a hostile file from aborting a verifier and a hostile server from aborting a client; first, as the other
batches build on its types.
- [ ] `session/protocol/src/session_log/checked_carry.rs:70-75,96`. **Bug, verified.** A carry at tick 2^62 with
  `max_per_tick >= 4` saturates `most` to `u64::MAX`, so `stamps.total = u64::MAX - 1` passes; the next packet of two
  inputs overflows `self.total += 1` at `session/protocol/src/stamp_count/mod.rs:34` before any signature check, and
  the release profile aborts. Target: `InputSeq` in `StampCount.total` and `InputChain.next_seq`; the check is
  `total.get() > rules.most_inputs_by(record.tick)`, and the case `== u64::MAX` goes. Test: `new(1 << 62)` is
  `Some`, `new((1 << 62) + 1)` is `None`, and postcard of `(1 << 62) + 1` fails to decode; in
  `session_log/tests/segments.rs` a file that starts at a checkpoint of tick 2^62 with `total = (1 << 62) + 1` is
  refused as `LogError::Malformed`, and one with `total = 1 << 62` takes a packet of two inputs.
- [ ] `session/protocol/src/session_log/mod.rs:659-664`, `network/net/src/sim_client/mod.rs:845`. **Bug.** The
  client computes `(lead.get() + 1) * u64::from(max_per_tick)` unchecked from the offered terms, whose `max_lead`
  decodes up to 2^62 and which `JoinState::fits` does not bound: `max_lead = 2^62` with `max_per_tick = 4` aborts
  the client in its first `send_orders`. Target: `InputRules::most_inputs_by` and `window` at the three sites.
  Test: `InputRules::LAN.window() == 124` (31 ticks of 4), `LAN.most_inputs_by(Tick::new(10)) == 164`, and
  `window()` of `max_lead = 1 << 62`, `max_per_tick = 4` is `u64::MAX`.
- [ ] `session/protocol/src/seed_chain/mod.rs:12-33,44-46`. **Bug, verified.** `SeedChain` derives `Deserialize`
  past its constructor's assert of 1,024, and the private record has no checksum, so a corrupt length makes
  `SessionDir::restore` hash up to 2^32 − 2 times, 7 to 20 minutes (estimated), before it answers
  `OtherSeedChain`. Target: `SegmentCount`, and `SegmentCount::MAX` at `session/protocol/src/session_log/file.rs:123`
  and `network/net/src/sim_server/lobby/mod.rs:123`. Test: `session_private/tests.rs`: a record of length 1,025,
  and of `u32::MAX`, fails to decode; 1,024 decodes.
- [ ] `session/host/src/messages/match_start.rs:35-40`, `session/host/src/client/join_state/mod.rs:457-471,623`.
  **Bug.** `ChainHead.next_seq` is a bare `u64` from the server: `u64::MAX` reaches `InputChain::resume`, and the
  client's first input panics at `session/protocol/src/input_chain/mod.rs:86`. Target: `InputSeq` in every seq of
  `host`; `InputAck`'s decode keeps its check of the ticks' order and drops the one of the seqs. Test: a
  `MatchStart` with `Held(ChainHead { next_seq: (1 << 62) + 1, .. })` fails to decode, and one at `1 << 62` starts
  a chain whose next input has seq `1 << 62`.
- [ ] `docs/design/05-protocol-spec.md:146-147`, `docs/design/08-sessions.md:13`. The specification gives a seq no
  bound, and the decision names the panic at `u64::MAX` as fixed. Target: *Chain* states the bound of 2^62 and that
  a reader refuses a larger seq; *A log takes a carry only once checked* names the bounded type.

## Batch 5: Port map

Area: Networking. Removes: R3, R10.

Files: `network/net-port-map/src/{port_mapper,gateway,upnp_gateway,pcp_map,nat_pmp_map,control_schema,port_map}`,
`listening.rs` → `turn_wait.rs`, their tests and fakes; `docs/design/11-net-stack/port-map.md`
Needs: nothing
- [ ] `network/net-port-map/src/upnp_gateway/mod.rs:99-103`. **Bug, verified.** The agent keeps ureq's default proxy,
  which reads `HTTP_PROXY` / `ALL_PROXY`, so the description, the schema and every SOAP action for the LAN router go
  to the proxy: UPnP fails where it would map, and the host's LAN address and port leave the LAN. Target:
  `.proxy(None)`. Test: the agent's config holds no proxy with `HTTP_PROXY` set.
- [ ] `network/net-port-map/src/port_mapper/mod.rs:208-210,294-297`,
  `network/net-port-map/src/port_mapper/tests.rs:106-140`. **Bug, verified.** A failed renewal drops the gateway with
  its nonce and asks again with a new one, which RFC 6887 §11.3 refuses (`NOT_AUTHORIZED`) while the old mapping
  lives: "no router mapped the port" is logged over a live mapping, `end` deletes nothing, and a UPnP fallback
  announces a second port. Target: `PortMapper.nonce`. Test: the fake gateway keeps its nonce and refuses another;
  `a_renewal_the_gateway_refuses…` asserts `[first, first, first]`.
- [ ] `network/net-port-map/src/pcp_map/mod.rs`, `nat_pmp_map.rs:13`,
  `network/net-port-map/src/port_mapper/mod.rs:266`, `listening.rs`. **Bug.** The epoch is in the header and read by
  nothing, and no socket listens on 224.0.0.1:5350 (RFC 6887 §14.1.3): a router that started again maps nothing for up
  to 75 minutes, with nothing logged. Target: `Mapping.epoch`, `PortMapper::hear_gateway`, `TurnWait` on a second
  port. Test: the fake announces a lower epoch; a turn runs at once.
- [ ] `network/net-port-map/src/gateway/mod.rs:163-176`. (suspected) A `Refused` or `NatPmpOnly` reply is taken
  unmatched, and the socket is not read empty before a request, so the second answer of a slow gateway is read as the
  answer of the next renewal. Target: `PcpReply { nonce, internal_port, result }` matched on every result; `exchange`
  drains before its first send.
- [ ] `network/net-port-map/src/gateway/mod.rs:62,110,123-131`,
  `network/net-port-map/src/upnp_gateway/mod.rs:143,197,213`,
  `network/net-port-map/src/port_mapper/mod.rs:270-277,388-432`. `map`, `address` and `delete` have three signatures
  on two siblings, `stop: &AtomicBool` passes through eleven signatures, `Gateway::delete` builds a dummy flag,
  `nat_pmp_only: bool` sits beside a nonce NAT-PMP does not use. Target: `Mapper`, `Turn`.
- [ ] `network/net-port-map/src/port_mapper/mod.rs:195,295`: the default gateway is read twice a turn. Target:
  `Turn.gateway`.
- [ ] `listening.rs:106-115`. (suspected) `TurnWait::hear` reads until `WouldBlock` with no count. Target: one batch
  a wait.
- [ ] `network/net-port-map/src/control_schema/mod.rs:8`: `Vec<(String, Vec<String>)>`. Target: `Action`.
- [ ] `network/net-port-map/src/port_map/tests.rs:31-42,103-113`, `network/net-port-map/src/gateway/tests.rs:141-145`,
  `network/net-socket/src/server_socket/tests.rs:16,43-52,90-99`: assertions of 200–800 ms of wall clock. Target: each
  wait blocks on the fake's `Condvar` under a hang guard of seconds; the assertion is the order of events.
- [ ] `network/net-socket/src/udp_port.rs:34,55-59,95-99`: `PollMode::Oneshot` is taken only where `supports_level()` is
  false, which no supported platform returns. Target: `PollMode::Level`, `assert!(poller.supports_level())` in
  `bind`, no `mode` field.
- [ ] `docs/design/11-net-stack/port-map.md`: add the decisions *The mapping's nonce is the mapper's, and the epoch
  is read* and *The UPnP agent takes no proxy* of this proposal.

## Batch 6: The LAN check ends every process it starts

Area: The rules tests, the checks and the workspace. Removes: R4, R6.

Files: `source/checks/lan-check/src/process_group.rs`, `process.rs`, `lan_match.rs`, `main.rs`
Needs: nothing
A crash or a hang of a process the check starts is reported as what it is; first, as it is the gate's own verdict.
- [ ] `source/checks/lan-check/src/process_group.rs:54-66, 145-151`. **Bug, verified.** `replace` kills `old`, drops
  the status `wait` gives and records `ProcessOutcome::Stopped`; `Child::kill` succeeds on a process that already
  exited, so a server or a bot that crashed before its replacement is reported as stopped as planned. Target:
  `ProcessGroup::replace` as DATA has it: `try_wait` first, its `ProcessOutcome::of(status)` recorded when it gives
  one, else `kill` and `Stopped`. Test: in `a_group_stops_what_still_runs_and_leaves_what_ended`, start
  `sleeper(false)` as `Process::Server`, loop `try_wait` until it is `Some`, `replace` it by `sleeper(true)`, then
  `wait(Instant::now() + POLL)` gives `(Server, Succeeded)` and `(ServerAgain, Overran)`; the case of a running
  process stays `Stopped`.
- [ ] `source/checks/lan-check/src/main.rs:258-280`, `lan_match.rs:378-391`. **Bug, verified.** The verifier runs by
  `Command::status()` with stdout and stderr null: a verifier that hangs holds the `lan` step until the CI job's
  limit of 90 or 150 minutes, and a panic's message is lost. Target: `Process::spawn` holds what `start` does but the
  two filter variables; `RunVerifier` gains `deadline` and runs the verifier through a `ProcessGroup` of its own,
  `wait(Instant::now() + deadline)`, its outcome to `Verdict::process`; `verify_run` and `play` give it
  `speed.deadline()`. Test: in a `TestDir`, `Process::Verifier.spawn(dir, &mut command)` of this test binary with
  `--exact process_group::tests::sleeps_when_asked` succeeds and leaves the text log `<stem>.log` in `dir`; the
  group's wait at a deadline is held by the existing `Overran` case.
- [ ] `source/checks/lan-check/src/lan_match.rs:98-107`, `main.rs:148`. **Bug.** The LAN check takes the CI speed only
  for `CI == "true"`, the xtask for `CI` set: with `CI=1` the gate runs as CI and the match keeps the 30 s deadline in
  place of 180 s. Target: `RunnerSpeed::of(ci: bool)`, read once in `main` and given to `play` and `verify_run`.
  Test: `a_ci_runner_scales_the_deadline` over `(false, Local, 30)` and `(true, Ci, 180)`.

## Batch 7: Airfield data checked at the load

Area: Navigation, vision, areas and airfields. Removes: R1, R2.

Files: `capabilities/core/units/src/{forced_step.rs,forced_move.rs,lib.rs}`,
`capabilities/airfields/src/{airfield_spec.rs,airfield_data.rs,sortie_data.rs,sortie.rs,sorties.rs,error.rs,lib.rs}`,
`capabilities/navigation/src/{navigation_effect.rs,forced_moves.rs}`, `capabilities/production/src/trains.rs`,
`docs/design/04-capabilities/airfields.md`
Needs: nothing
A package's airfield can no longer stop the server or hold a runway for ever; first, as it holds the bugs.
- [ ] `capabilities/airfields/src/airfield_data.rs:86-87`, `capabilities/airfields/src/sorties.rs:345`, `:607-612`.
  **Bug, verified.** `past`, a share of the runway's length, is checked against `Vec3::BOUND`, and the tick's
  product is `expect("a runway past its end lies within the world")`: a runway from `[-1048576, 0]` to
  `[1048576, 0]` with `past = 1048576` panics each tick a unit of a sortie has that home, and a 100 m runway with
  `past = 20000` stores a `Destination` outside the world's bound, which fails its restore check. Target:
  `AirfieldSpec`, `RunwaySpec`; `Sorties::step` places `runway.approach`. Test: in
  `capabilities/airfields/src/airfield_spec/tests.rs`, `of` with start `[0, 0]`, end `[10, 0]`, `past = 0.5` gives
  approach `[15, 0]`; each case above gives `Err(Approach)`; a place naming runway 1 of one gives `Err(Runway)`,
  three places for two gives `Err(Places)`, `heal = 0` gives `Err(Heal)`.
- [ ] `capabilities/airfields/src/sortie_data.rs:101`, `:124-127`; `capabilities/core/units/src/forced_move.rs:112-123`.
  **Bug, verified.** `taxi_speed` is never checked: at 0 a jet's dash to its prep point never ends
  (`capabilities/core/units/src/forced_move.rs:66-77`), it keeps the runway it took at `Waiting`, and its
  `Dash { step: 0 }` fails the restore check. The roll and the landing take `MoveStep`, which may be 0, into the
  same dash (`capabilities/airfields/src/sorties.rs:361-367`, `:478`, `:490`). Target: `ForcedStep` in
  `ForcedMove`, `SortieSpec` and `Sortie::Roll`; the producers at
  `capabilities/navigation/src/navigation_effect.rs:61-64` and `capabilities/production/src/trains.rs:573-574`
  build it; `Pause`, `Roll` and `Approach` keep their state on a tick with no step. Test: `ForcedStep::new` of `0`,
  `-1` and one bit past `2 × BOUND` is `None`, of one bit and of `2 × BOUND` is `Some`; `SortieSpec::book` with
  `taxi_speed = 0` and `-3` gives `TaxiSpeed`, with `acceleration = 0` gives `Acceleration`; a snapshot whose dash
  has step 0 fails to decode.
- [ ] `capabilities/airfields/src/sorties.rs:399-405`. **(suspected)** The landing's sink is
  `checked_mul_div(landing, along, …).expect("a height over a distance fits")` with `along` only above 0: a height
  and a landing step near their bounds over an `along` of one bit pass a `Num`. First the test: `Approach` at
  height 2²⁰ with a landing step of 2¹⁰, one bit from the runway's end, steps with no panic. Target:
  `.unwrap_or(Vec3::BOUND)`, the cap the next line applies.
- [ ] `docs/design/04-capabilities/airfields.md`. Add *An airfield's numbers are checked at the load*. No test.

## Batch 8: Receive budget and the two sides of `Channels`

Area: Networking. Removes: R2, R9.

Files:
`network/net-channels/src/{channels,channel_receiver,fragment_receiver,gap_store,receive_budget,queued_message,channel_sender,reliable_send_state,tick_encoder,tick_decoder,channel_setup}`,
new `channels/{send_side,receive_side}.rs`, `wire.rs`; `network/net-transport/src/channel_registry`; their tests;
`docs/design/11-net-stack/transport.md`
Needs: nothing
- [ ] `network/net-channels/src/fragment_receiver/mod.rs:305-311`,
  `network/net-channels/src/channel_receiver/mod.rs:247-258,397-406`, `receive_budget.rs:54-57`. **Bug, verified.** A
  "fragmented" message of one fragment completes before any charge, and its caller stores every completion under
  `Reservation::Head`, which never refuses: a linked peer that sends ids `pending + 1 ..= pending + 16,383` and never
  `pending` makes one ordered channel hold 16,383 × (1,024 + 142) B = 19.1 MB against a budget of 1 MiB, about 61 MB a
  link over the three channels a client that has not joined may send on. Target: `ReceiveError::InvalidFragmentCount`,
  `Charge`, `FragmentOutcome::Complete { charge }`, `GapStore::insert(entry, charge)`. Tests:
  `network/net-channels/src/fragment_receiver/tests.rs:229` asserts the error; a one-fragment flood leaves `held() <=
  held_max()`.
- [ ] `network/net-channels/src/channels/mod.rs:104-106,139-141,510-512`. **Bug, verified.** `OverBudget` returns from
  inside the loop over a packet's messages, after its prefix reached the channels; the packet is not accepted, so its
  duplicate is read again and an unreliable unordered batch in that prefix is delivered twice, where testing.md
  promises at-most-once. Target: `ReceiveSide::read_packet`, parse then admit all or none. Test: a packet of an
  unreliable batch then a reliable message over the budget, delivered twice; the batch arrives once, after room is
  made.
- [ ] `network/net-channels/src/channels/mod.rs:446-449`, `reliable_send_state.rs:135`,
  `network/net-channels/src/channel_sender/mod.rs:312`, `queued_message.rs:32-37`. The send budget counts payload
  bytes and no entry: 1 MiB of 1-byte reliable messages is 1,048,576 entries of about 90 B, about 90 MiB a link, and a
  0-byte message is never refused. Target: `QueuedMessage::cost` in every `queued` counter. Test: 1-byte messages are
  refused at `SEND_BUDGET / cost`.
- [ ] `network/net-channels/src/channel_receiver/mod.rs:239-243`,
  `network/net-channels/src/fragment_receiver/mod.rs:31`, `gap_store.rs:57-61`. The real receive bound is the budget
  plus one `Head` an ordered channel (2.5 MiB a link on the server today, stated nowhere), and `PARTIAL_COST` counts
  one map entry where `GapStore::SLOT` counts three. Target: `ChannelRegistry::held_max` asserted at the seal;
  `ReceiveBudget::slot`. Test: a `Head` partial on two ordered channels at once stays under `held_max`.
- [ ] `network/net-channels/src/channel_receiver/mod.rs:397-401`,
  `network/net-channels/src/fragment_receiver/mod.rs:286-290`. A reassembled message behind a gap is copied whole
  again (up to 512 KiB of `memcpy` and a second allocation) though it pins no packet. Target: `Completed::{Slice,
  Owned}`.
- [ ] `network/net-channels/src/channel_receiver/mod.rs:164-165`,
  `network/net-channels/src/fragment_receiver/mod.rs:81`. **Bug, edge.** A partial received at `Instant::ZERO` is
  dropped by the next update, 3 s early (`saturating_sub` leaves `ZERO`, and the test is `received > cleanup_time`).
  Target: `PartialExpiry::Since` compared by age. Test: a fragment at `ZERO`, an update at 1 s, the partial is held.
- [ ] `network/net-channels/src/channel_receiver/mod.rs:336-342`,
  `network/net-channels/src/channel_sender/mod.rs:299-302`, `reliable_send_state.rs:151-157`. (suspected; no
  production channel is sequenced) A sequenced receiver clears a complete message at the first fragment of a newer one
  that may never complete, and the two sequenced senders disagree on a fragmented message a packet started. Target:
  `ready` is replaced when the newer message completes; the reliable sender keeps a started message as the unreliable
  one does. Tests: both cases.
- [ ] `network/net-channels/src/channels/mod.rs:152-201,483-570,583-714`. `Channels` is 20 fields in a 932-line file,
  16 read by the send path and 4 by the receive path; `receive` advances timers, reads packets and settles the fates
  of the sent; the heartbeat packet repeats the token, send and record steps inline. Target: `SendSide`,
  `ReceiveSide`, `Heartbeat`, one file a side.
- [ ] `network/net-channels/src/channels/mod.rs:172,290-292,583`,
  `network/net-channels/src/packet_builder/mod.rs:149-153,195-199`,
  `network/net-transport/src/transport/mod.rs:33-45,58`. `fragment_len` is cached beside the `max_payload` it derives
  from, kept right by a contract in a comment of net-endpoint, and an oversize part is a `debug_assert!`. Target: the
  size computed in `SendSide::flush`; `assert!` in the packet builder. One test of the size replaces
  `the_fragment_len_follows_the_packet_sessions_largest_payload` in net-channels, net-transport and
  `network/net-replication/src/server_replicon_plugin/tests.rs:27`.
- [ ] `network/net-channels/src/channels/mod.rs:236-243,404-410,437-461`,
  `network/net-channels/src/channel_sender/mod.rs:327`. Each message sent and each packet read sums every channel.
  Target: `SendSide.queued`, `ReceiveBudget`'s own total.
- [ ] `network/net-channels/src/channel_receiver/mod.rs:22`, `network/net-channels/src/tick_decoder/mod.rs:5`. The
  receive side imports wire constants from the send side's modules. Target: `wire.rs`.
- [ ] `channel_setup.rs:71-73`, `network/net-transport/src/channel_registry/mod.rs:172-177`. (suspected) The channel
  hash holds `send_frequency`, `priority` and `retry_unsent_messages`, which only the sender reads, and omits whether
  a channel is gated, so a gated send reads as `UnknownChannel`, a violation, where the hash would say mismatch.
  Target: the hash holds what the wire depends on (mode, sizes, is-gated), as api.md states the criterion.
- [ ] `network/net-channels/src/channels/tests.rs:605`. The mutation test pins `[3006, 3138]`, two counts a seed
  produced, asserts nothing else, and keeps one receiver across 6,144 mutations without reading what it holds. Target:
  `assert!(held <= held_max)` after each mutation; the counts go.
- [ ] `network/net-channels/src/channel_receiver/tests.rs:8`, `network/net-channels/src/channel_sender/tests.rs:8`,
  `network/net-channels/src/channels/tests.rs:87-163`: each module declares its channels and fourteen tests begin with
  `Channels::default()` and `add_channel_*`. Target: one fixture, `LinkedChannels { sender, receiver, queues, ordered,
  unordered }`.
- [ ] `network/net-channels/src/channels/mod.rs:740-741`, `packet_buffer_pool.rs:61-66`,
  `network/net-channels/src/channel_sender/mod.rs:53`: `reset` drops the capacity of `candidate_order` and
  `packet_builder` where it clears every other field; a comparison of capacities that only skips an empty list; a doc
  that names an error no flush stops on. Target: cleared in place; deleted; corrected.

## Batch 9: Animation frames and keys

Area: The importer's file formats. Removes: R1, R6.

Files: `apps/import/src/zero_hour/format/w3d/w3d_animation/mod.rs`, `.../w3d_animation/tests.rs`, `apps/import/src/zero_hour/format/w3d/error.rs`, `apps/import/src/zero_hour/animation_import/mod.rs`, `.../animation_import/linear_track.rs`, `.../animation_import/tests.rs`, `apps/import/src/zero_hour/model_assets.rs`, `docs/design/model-meshes.md`, `.notes/ISSUES.md`
Needs: nothing
A W3D file of a hundred bytes no longer ends an import; first, as it is the one fault that takes the machine down.
- [ ] `apps/import/src/zero_hour/format/w3d/w3d_animation/mod.rs:105-111`, `:160-165`, `:205-228`. **Bug,
  verified.** `animation.frames = header.cursor.u32()?` is checked only against 0, and `named` builds an animation
  of 0 frames and rate 0 that two readers then fill. Target: `AnimationHeader::read` and `FrameCount`;
  `W3dAnimation::named` and `check_timing` go. Test: in `w3d_animation/tests.rs`, a raw header of 65,537 frames
  gives `Err(W3dError::Frames(65_537))`, of `0xFFFF_FFFF` the same with its count, of 65,536 reads, of 0 frames or
  rate 0 gives `Err(W3dError::Timing)`; the same four for a compressed header.
- [ ] `apps/import/src/zero_hour/format/w3d/w3d_animation/mod.rs:268-279`, `:352-361`. **Bug, verified.**
  `Self::Frames(_) => (0..=last).collect()` gives a raw channel a key at every frame of the animation, and
  `hidden_runs` walks `0..frames`: 16 GiB and 2^32 steps for a stated count of `0xFFFF_FFFF`. Target: `FrameKeys`
  with `count`, `MotionKeys::key_frames(FrameCount)`, `hidden_runs(FrameCount)` by ranges. Test: an animation of
  65,536 frames with one X channel of first 2 and one value gives `key_frames == [1, 2, 3]`; of first 0 and three
  values over 3 frames gives `[0, 1, 2]`; a visibility channel of first 10, three bits shown, hidden, shown, over
  100 frames gives `[[11, 12]]` with default shown and `[[0, 10], [11, 12], [13, 100]]` with default hidden.
- [ ] `apps/import/src/zero_hour/animation_import/mod.rs:118-123`, `:148-200`. **Bug, verified.** `moves` pours
  `keys.key_frames(frames)` into a `BTreeSet` and samples every frame; `turns` the same. This is also the open
  item of `.notes/ISSUES.md` that begins "**Import.** An animation file holds a key for every frame of a channel
  that does not change". Target: `moves` and `turns` sample at the channels' key frames with 0 and
  `frames.last()`, pass the samples through `LinearTrack::of`, and `track` takes the `LinearTrack`; `frames - 1`
  becomes `frames.last()` here and in `AnimationEnds::of`. Test: in `animation_import/tests.rs`, 10 frames at rate
  30, pivot 1 with an X channel of first 0 and ten values of 5.0 writes a move track of times `[0.0, 0.3]`; an X
  channel of first 0 and values `[0, 0, 1, 1, 1, 2]` writes frames `[0, 1, 2, 4, 5, 6, 9]`; in `linear_track.rs`,
  keys `a a a a b` at frames 0 to 4 keep frames `[0, 3, 4]`, one key keeps itself, and a key of `-0.0` between
  two of `0.0` is kept.
- [ ] `docs/design/model-meshes.md`, the bullet "The JSON and the animations stay as they are"; `.notes/ISSUES.md`.
  The document says the animations stay as they are and the issue log holds them. Target: the bullet names the
  JSON alone; a bullet "A track holds the keys a line needs" joins the document with its refusals as DECISIONS
  gives them; the issue's item is deleted. Test: the `rules` test of citations passes.

## Batch 10: The MCP server's game task

Area: The client's UI and the small apps. Removes: R1, R4, R6, R7, R8.

Files: `apps/mcp/src/*`, `docs/design/02-engine-core.md`
Needs: nothing
The MCP server neither aborts nor hangs on what a game or a caller sends, and says why a game did not start.
- [ ] `apps/mcp/src/game_tools/mod.rs:251-258`. **Bug, verified.** `ran + ticks` is unchecked; `release-dev`
  inherits `overflow-checks = true` and `panic = "abort"` (`source/Cargo.toml:285-293`), so a count of `u64::MAX`
  aborts the server, and the sum repeats what the game does. Target: `ConsoleAsk::Run(RunAsk { to: params.to, .. })`.
  Test: a fake game that answers a run of `RunTo::Ticks(n)` with `Ran(Reached)` at tick `n` and panics on any other
  request; `sim_run` of `{"to":{"ticks":18446744073709551615}}` gives
  `"paused after tick 18446744073709551615: it ran its tick"`, not failed.
- [ ] `apps/mcp/src/game_process.rs:239-279`, `:186-198`. **Bug.** A read error ends the reader while the game
  lives, tokio returning one for a line that is not UTF-8; the pipe then fills, the game blocks in its log, and the
  kill is polled only inside the loop that ended, so `game_stop` never returns. Target: `GameProcess::run` over
  `LineReader`. Test: a fake game that writes its opening, then the bytes `ff fe 0a`, then answers as
  `fake_game_that_strays`: `sim_status` gives the stray game's text. A fake game that ignores its input's end:
  `GameClient::stop` under `patience` of 50 ms returns a status that is `NoCode` or `Code(1)`.
- [ ] `apps/mcp/src/game_process.rs:90`, `:117-120`. **Bug.** A game that exits before its opening gives
  `Exited` with no text, as its reason went to the inherited standard error. Target: `stderr(Stdio::piped())`,
  each line copied to this process's standard error and kept in `stderr_tail`; `GameEnd::errors` is
  `EventRing::last_errors`, or the tail when that is empty. Test: a fake game that writes `error: no such mode`
  to standard error and exits with 2: `Games::launch` gives `Exited { status: Code(2), errors }` with `errors`
  equal to that line.
- [ ] `apps/mcp/src/game_process.rs:30-36`, `games.rs:28-30`. Five primitives share a game's state on a runtime
  of one thread, and the table's lock and counter are apart. Target: `GameClient`, `GameCommand`, `GameProcess`,
  `GameTable`, `GameHandle`; `ProcessExit::Running` deleted. Test: `EventRing`: after `EVENTS + 1` pushes it holds
  `EVENTS` and not the first; `latest` of level `Warn`, target `a`, `since_tick` 5 and limit 2 over a table of
  eight events gives exactly the two newest that pass, oldest first. `ask_until` with a ready `cancelled` on a fake
  game that holds a run gives `Cancelled`, and the game's next status names the cancelled id as its tick.
- [ ] `apps/mcp/src/game_process.rs:117`, `:144`, `:239`, `games.rs:103`, `:153-157`, `:162-168`. **(suspected)**
  The opening's wait, the pending calls, a line's length, the table and the build have no bound, and `stop_all`
  waits for each game in turn. Target, the tests first: a fake game that never opens gives
  `NoOpening { waited }` under `opening_wait` of 50 ms; with `pending` of 2, the third of three joined calls of a
  silent game gives `Busy { waiting: 2 }`; with `line_len` of 1024, a line of 2,000 bytes ends the game and the
  next call's `Exited` names `a line passed 1024 bytes`. Then `GameLimits`, `GAMES`, `Games::build` with
  `kill_on_drop(true)`, its lines logged through two `LineReader`s as they come, its last `BUILD_TAIL` kept, and
  `BUILD_WAIT` of 30 minutes; `stop_all` through a `JoinSet`.
- [ ] `docs/design/02-engine-core.md`, Console. Target: the bullets *A game is one task*, *A game's output is read
  as bytes*, *A game's standard error is piped and copied*; *A game's end answers its calls* gains the standard
  error's tail. Test: none, a document.

## Batch 11: A mode's timers, bounty and holders hold against scripts and data

Area: The mode and the capabilities facade. Removes: R1, R2.

Files: `capabilities/mode/src/timers.rs`, `mode_hooks.rs`, `bounty_share.rs`, `bounty_book.rs`, `victory.rs`,
`sim/math/src/num/mod.rs`, `session/runner/tests/mode/start.rs`, `match_end.rs`
Needs: nothing
Stops a package script from crashing or corrupting the sim; first, as its first item is the one verified bug.
- [ ] `capabilities/mode/src/mode_hooks.rs:191-203`, `capabilities/mode/src/timers.rs:87-101`. **Bug, verified.**
  `run_timers` runs a due timer's `on_timer`, whose effects apply inside the call, then `Timers::fire()` pops the
  last timer. A script that calls `ctx.cancel_timer(name)` for the running timer removed it already, so `fire()`
  pops another timer, dropped unanswered or set again though never due, or panics on
  `expect("a timer fires once due")` when none is left. Target: `Firing`, `Timer::firing`, `Timers::fire(firing)`;
  `fire_timers` passes each due timer's own `Firing`. Test: a unit test of `Timers` beside it, with A set at tick
  0 `after` 3 ticks `every` 3 and B `after` 30 ticks once: at tick 3, `due` is A; after `cancel` of A then
  `fire(firing of A)`, `due(Tick 3)` is none and `due(Tick 30)` is B; with A alone, the same steps leave no timer
  and do not panic; `cancel` of A, a new `set` of A at tick 3 and `fire(old firing)` leave one A due at tick 6;
  with no cancel, `fire` leaves A due at tick 6. In `start.rs`, a mode whose `on_match_start` calls
  `ctx.every("tick", 100)` and `ctx.after("late", 1000)` and whose `on_timer` counts `tick` and cancels it at the
  third, both names declared by the mode: at 30 ticks a second `tick` runs three times, 3 ticks apart, and never
  after its cancel, and `late` runs once, 30 ticks after the start's call, by the ticks the neighbouring timer
  test derives.
- [ ] `capabilities/mode/src/bounty_book.rs:173`, `capabilities/mode/src/mode_api.rs:888-896`. **Bug.**
  `share.checked_mul_int(i64::from(cost)).map(Num::ceil)` is `None` once `share × cost` passes 2^39, and the death
  then pays nothing; `set_bounty_share` bounds the share only below. 04-capabilities/games.md, *A gain stops at the
  most an amount holds* refuses a gain lost whole. Target: `BountyShare::of_cost`, `Num::mul_int_ceil`. Test: a
  unit test of `of_cost`: share 0.5 of cost 3 is 2; share 600 of cost 1,000,000,000 is 600,000,000,000, where the
  code pays nothing today; `Num::MAX` of `u32::MAX` is `i64::MAX`; share 0 of any cost is 0. `mul_int_ceil` joins
  the nearby test of `checked_mul_int` with −0.5 × 3 = −1 and `Num::MAX` × `i64::MAX` exact in `i128`.
- [ ] `capabilities/mode/src/victory.rs:104-106,111-127,156-161,199-204`. **(suspected)** `count` dedups by player
  slot and team, and the holders are its slots, so a slot with living units of the tag on two teams is listed
  twice, a list `Deserialize` refuses; no path that gives one owner two teams was found, as a spawn and a
  container's change of side set both together. First step, the test, in
  `session/runner/tests/mode/match_end.rs`: a match with a `[victory]` in which slot 0 owns two living units of
  the counted tag, spawned by the units fixture `Spawn::of(…).team(…).owner(…)` on teams 0 and 1; after
  `Victory::start`,
  `VictoryHolders` is `[0]` and decodes again from its own bytes, where today it is `[0, 0]` and does not. Target:
  `Victory::holders`, `VictoryHolders::new`.

## Batch 12: Cooldowns through one writer

Area: Actions and value types. Removes: R4, R2.

Files: `capabilities/core/actions/src/cooldowns.rs`, `capabilities/core/actions/src/action_slots/slot_times.rs`,
`capabilities/core/actions/src/player_cooldowns.rs`, `capabilities/core/actions/src/cooldown_holder.rs`,
`capabilities/core/actions/src/lib.rs`, `capabilities/abilities/src/casts.rs`,
`capabilities/abilities/src/abilities_effect.rs`, `capabilities/combat/src/attacks.rs`,
`capabilities/production/src/trains.rs`, `capabilities/production/src/construction/mod.rs`,
`docs/design/04-capabilities/actions.md`
Needs: nothing
A cooldown cut and a toggle's cooldown reach the player that keeps the cooldown; first, as it is the one defect of the
partition a player meets in a normal match.
- [ ] `capabilities/core/actions/src/action_slots/slot_times.rs:422-432`. **Bug, verified.** `cut` writes
  `time.ready_at` only, while the start check at `:257` also needs `now >= player.ready_at(id)` and `PlayerCooldowns`
  has no cut: `ctx.cut_cooldown` and `reduce_cooldowns` change nothing for an action with `cooldown_holder = "player"`.
  Target: `Cooldowns::cut`, `PlayerCooldowns::cut`; `capabilities/abilities/src/abilities_effect.rs:40-44` calls it
  through `Cooldowns::with` and clones the book only in the arms that read it. Test: in the tests of `Cooldowns`, slots
  `[K, U, K]` of one kind, `K` player-kept, each ready at tick 30, the player's `K` at 30: `cut(…,
  SlotSelect::Kind(kind), Cut::By(10 ticks), now = 5)` leaves the slots at `[20, 20, 20]` and the player's `K` at 20,
  not 10; with `player: None` the slots alone. In `capabilities/capabilities/tests/abilities/timing.rs:852`, after the
  first unit's cast at tick 0 a cut of 15 ticks on it leaves `ready_at(power) == Tick::new(15)`, and the second unit
  casts at tick 15 and not at 14.
- [ ] `capabilities/abilities/src/casts.rs:183`. **Bug.** A toggle turned off calls `times.cool_down(aim.slot, …)`, the
  unit's slot alone; a cast takes every pipeline field, so a toggle its player keeps lets the player's other units start
  it at once. Target: `Cooldowns::cool_down` with `CooldownHolder::kept`. Test: in the tests of `Cooldowns`,
  `cool_down(0, Some(K), Tick 40)` sets slot 0 and the player's `K` to 40; `cool_down(1, None, Tick 40)` leaves the
  player's.
- [ ] `capabilities/core/actions/src/action_slots/slot_times.rs:189-217`. `commit` is the one holder-aware writer,
  beside two that are not. Target: `Cooldowns::commit`; the six callers
  (`capabilities/abilities/src/casts.rs:409,461,466`, `capabilities/combat/src/attacks.rs:765`,
  `capabilities/production/src/trains.rs:249`, `capabilities/production/src/construction/mod.rs:237`) build a
  `Cooldowns`, and the two-arm match at `capabilities/abilities/src/casts.rs:454-467` becomes one `Cooldowns::with`.
  Test: the existing `a_commit_spends_its_cooldown_a_charge_and_turns_its_toggle_on` moves beside `Cooldowns`, its
  values unchanged.
- [ ] `docs/design/04-capabilities/actions.md`, section Cooldown cuts. The document does not say what a cut does to a
  cooldown its player keeps. Target: one bullet, the decision *A cut reaches the holder of the cooldown*.

## Batch 13: Progression's totals and restored state

Area: Production, progression and orders. Removes: R1, R7.

Files: `capabilities/progression/src/{track_book,error,points,player_points,player_experience,experience}.rs`,
`capabilities/progression/src/{type_tracks,perk_book/mod,track_modifier_book}.rs`,
`capabilities/capabilities/tests/progression.rs`
Needs: nothing
Ends two panics a package and a snapshot reach in the first level-up; third, as only a mode of tracks meets them.
- [ ] `capabilities/progression/src/track_book.rs:141-148`, `:69-79`, `player_points.rs:30-33`. **Bug, verified.**
  A track's `points` are summed at run time with `.expect("a track's points fit u32")` and no load checks the sum:
  `points = [4294967295, 1]` loads and the first unit to reach level 2 panics the match; `PlayerPoints::at_start`
  sums with `Iterator::sum`. Target: the `Tracks` and `TrackError` of DATA. Test: `[u32::MAX, 1]` gives
  `Err(PointsTooMany(name))`; `[u32::MAX - 1, 1]` loads with `points_to(track, level 2) == u32::MAX`; `[2, 0, 3]`
  gives 2, 2 and 5; player tracks of `[u32::MAX]` and `[1]` give `Err(PlayerPointsTooMany)`.
- [ ] `capabilities/progression/src/player_experience.rs:31-39`, `experience.rs:110-119`, `level_ups.rs:70-73`,
  `:96-106`. **Bug.** `PlayerExperience::check` tests each track it holds and not that it holds every player track,
  and nothing checks that a unit of the `level` track of points has `Points`: the next grant runs
  `.expect("a unit given experience has the track")` or the `expect` of the points. Target: `PlayerExperience::check`
  requires exactly `TrackBook::player_tracks()`, and `PlayerPoints` beside it exactly when `player_start_points` is
  some; `Experience::check` requires its type's `TrackSet`, and `Points` beside it exactly when `Points::at_spawn`
  gives one. Test: in a mode of one player track, a `PlayerExperience` of no track and one of the track twice fail,
  one of the track once passes; a unit of the `level` track of points restored without `Points` fails.
- [ ] `capabilities/progression/src/type_tracks.rs:111-166`. A type that lists a track twice loads, and of two
  `levels` the one that counts is whichever `sort_unstable_by_key` leaves first. Target: `TrackError::ListedTwice`
  from the walk at `:114`. Test: a type whose `tracks` name `veterancy` twice gives `Err(ListedTwice("veterancy"))`.
- [ ] `capabilities/progression/src/perk_book/mod.rs:24`, `track_modifier_book.rs:22`. Two immutable resources wrap
  their tables in an `Arc` no code clones. Target: the plain forms of DATA. Test: none, a refactor.

## Batch 14: Report seed and restore checks

Area: The session: protocol, host, runner, bots, console. Removes: R4, R8.

Files: `session/protocol/src/session_log/{journal_shape.rs,signature_checks.rs}`, `session/runner/src/session/mod.rs`,
`session/host/src/server/{session_dir/mod.rs,reports.rs}`, `network/net/src/sim_server/sim_server_world/mod.rs`
Needs: nothing
It makes a report's log open and a restore check its base; second, as both are bugs of shipped paths.
- [ ] `session/host/src/server/session_dir/mod.rs:302-319`. **Bug, verified.** A report's shape is cloned at its
  mark and its seed read at the later frame it is due in by `Session::last_seed()`; a checkpoint that begins between
  the two publishes segments `0..=k` with `s_(k+1)`, and the file fails to decode with `LogError::WrongSeed`.
  Target: `Session::seed_for(&shape)` at the three publishers (`:307`, `:543`,
  `network/net/src/sim_server/sim_server_world/mod.rs:188`); `last_seed` is deleted. Test: through `Reports::mark`
  and `due`, which the test of `session/host/src/server/reports.rs:152` never calls: a session marks a report,
  begins and records a checkpoint, and the report is not due until `durable` reaches its records; the published
  file then decodes, its `segment()` is 0 and its seed is `seeds.seed(0)`.
- [ ] `session/protocol/src/session_log/signature_checks.rs:118-128`. **Bug.** `load` replaces every kept check
  with none, the base checkpoint record's own among them, so a journal with a `LOADED` record after its latest
  checkpoint restores without checking that record's signature. Target: `DeferredChecks.base_record`. Test:
  `session_log/tests/journal.rs`: a journal of a header, ticks, a begin, its record with one bit of the signature
  flipped, then `LOADED`, gives `JournalReplayError::BadSignature` of that record's index; with the true signature
  it replays.
- [ ] `session/host/src/server/session_dir/mod.rs:186-260`. The restore's error cases have no test in the crate.
  Target: one table test on a `TestDir`. Test: a private record that does not decode gives `RestoreError::Private`,
  a journal cut mid-frame restores the frames before the cut, a journal of other terms gives `OtherSession`, a
  private record of another chain gives `OtherSeedChain`.

## Batch 15: Object INI module classes

Area: The importer's file formats. Removes: R1, R3, R4, R9.

Files: `apps/import/src/zero_hour/format/ini/object_ini/` (`module_class.rs`, `object_reading.rs`, `fight_data.rs`, `ini_supply.rs`, `ini_power.rs`, `ini_build.rs`, `ini_upgrade_module.rs`, `ini_contain.rs`, `ini_death.rs`, `ini_fall.rs`, `mod.rs`, `tests.rs`)
Needs: nothing
Valid INI text no longer aborts the import and an object's AI is read whatever module gives it; second, as both
faults are reached by a mod's data.
- [ ] `apps/import/src/zero_hour/format/ini/object_ini/fight_data.rs:573-586`. **Bug, verified.** The count is
  `unconverted(weapons) + unconverted(armors) - second_lives`; when the `SECOND_LIFE` set is also the starting
  pick of `chosen`, it is taken out twice, and `0 + 0 - 1` aborts under the release profile's overflow checks.
  Caller: `apps/import/src/zero_hour/upgrade_import/mod.rs:145`. Target: the count of the sets that `chosen` does
  not name and, of armor sets, that are not of `SECOND_LIFE` alone, by one filter over each list. Test: in
  `object_ini/tests.rs`, an object whose one armor set is `Conditions = SECOND_LIFE` gives 0; `SECOND_LIFE` then
  `PLAYER_UPGRADE` gives 0; no condition, `SECOND_LIFE` and `VETERAN` gives 1.
- [ ] `apps/import/src/zero_hour/format/ini/object_ini/object_reading.rs:513-593`,
  `.../object_ini/fight_data.rs:345-362`, `.../object_ini/ini_supply.rs:100-140`. **Bug.** `supply.module` takes
  `SupplyTruckAIUpdate`, `WorkerAIUpdate`, `ChinookAIUpdate` and `HackInternetAIUpdate` before `fight.open`, the
  one place that sets `ai`, so `FightData::ai` is false for an object of those modules and
  `apps/import/src/zero_hour/imported_type/mod.rs:394` gives it no `retaliate`. Target: `ModuleClass`;
  `Reading::behavior` sets `fight.ai` from `is_ai()` and opens the supply block and the AI fields as the
  `ReadBlock::Supply` arm does today; a class that opens no block of its own, as `SupplyCenterDock` and
  `OclUpdate`, and a token `of` does not read fall to `object_field` as now. Test: one object of each of the
  four classes, of `JetAIUpdate`, of `AIUpdateInterface`, of `MissileAIUpdate` and of no AI module give `ai` of
  true six times, then false twice.
- [ ] `apps/import/src/zero_hour/format/ini/object_ini/object_reading.rs:214-621` and each `module(class: &str)`
  of the directory. One function of 400 lines offers the class token to eight parsers in turn, two of which
  lowercase it again. Target: `ModuleClass::of` called once in `Reading::line`; the constructors of DATA;
  `UpgradeEffect::Other(String)` keeps its token, given by the caller; one method for each arm. Test: every name
  of `ModuleClass::NAMED` is lowercase and unique and reads back to its class in upper case; `FooAIUpdate` reads
  `Ai(AiClass::Other)`, `FooUpgrade` reads `Upgrade(UpgradeClass::Other)`, `Foo` reads `None`; the directory's
  present tests pass unchanged.

## Batch 16: Workers bound their waits

Area: Files, packages and the base crates. Removes: R6, R7, R4, R8.

Files: `base/store/src/stream_writer/{mod.rs,stream_sender.rs,tests.rs}`, `base/store/src/append_writer/{mod.rs,
append_watch.rs,tests.rs}`, `base/threads/src/{worker/mod.rs,failure.rs,lib.rs,latest_writer/tests.rs,
worker/tests.rs}`, `base/logging/src/{log_file.rs,logging.rs}`, `docs/design/02-engine-core.md`
Needs: nothing
A stalled disk must cost a server its log lines or its journal, never its tick thread or its exit.
- [ ] `base/store/src/stream_writer/mod.rs:113-116`, `base/logging/src/log_file.rs:52`. **Bug, verified.** `put`
  waits with no bound while 1 MiB is held, so a stalled log disk stops every thread that logs, the tick thread among
  them, against the doc at `log_file.rs:9-10`. Target: `StreamSender::put`, `StreamState.lost`, `LinesLost`. Test:
  with a gated stand-in file and `bound` 8, `put` of 8 bytes then 3 more pieces returns at once on the test's thread;
  after the gate opens the file holds the first 8 bytes and the `lost` callback received 3, once.
- [ ] `base/store/src/append_writer/mod.rs:280-287`. **(suspected).** A writer stopped as `Hung` drops its `Worker`,
  whose drop joins the thread still inside the `sync_data`, so the exit with `ExitStatus::Storage` waits for the disk.
  First step, the test: a stand-in file whose sync holds a gate, `check_hung(running + hung_after)` gives
  `AppendError::Hung`, and the writer's drop returns while the gate is closed; today it does not. Target:
  `Worker::leave`, `AppendWriter`'s drop. Test: the same, and a writer that is not stopped still joins.
- [ ] `base/store/src/append_writer/mod.rs:43-54`, `base/store/src/stream_writer/mod.rs:147`. A worker's failure has
  three homes: its own lock in `Failure`, set outside the state lock in the stream and under it in the journal, and a
  field in `LatestWriter`. Target: `AppendState`, `StreamState`; `base/threads/src/failure.rs` deleted. Test: the
  existing failure cases, unchanged in what they expect.
- [ ] `base/store/src/append_writer/tests.rs:110-196`. Two tests sleep 150 ms and 300 ms against bounds of 100 ms
  and 200 ms and fail when the test's thread is descheduled that long. Target: `check_hung(now)`,
  `note_sync(took)`. Test: `check_hung(running + hung_after - 1 ns)` keeps no failure and `running + hung_after`
  gives `Hung`; `note_sync(slow_after)` keeps no `SlowSync` and `slow_after + 1 ns` keeps one of that duration; no
  sleep.
- [ ] `base/store/src/append_writer/tests.rs:72,132,145`, `stream_writer/tests.rs:51,83,102,150`,
  `base/threads/src/latest_writer/tests.rs:20,27,38`, `worker/tests.rs:24`. Eleven loops spin on `yield_now` with no
  bound, so a worker that never settles hangs its test with no message. Target: `AppendWatch::wait_settled`,
  `StreamSender::drain`, and `Spin::until` for the rest. Test: each loop's wait names what it waits for.
- [ ] `docs/design/02-engine-core.md:253`. *Every thread is a job of one list* says every worker is joined and none
  waits for the disk. Target: the bullet names the two cases this batch decides, a stopped journal's worker and the
  log's lost lines. Test: the citation test of `rules`.

## Batch 17: Rollback

Area: Networking. Removes: R2, R3, R8, R9.

Files: `network/net-timeline/src/rollback.rs`,
`network/net-prediction/src/{rollback_plugin,rollback_scan,rollback_check_state,rollback_systems,rollback_setup,locally_predicted,prediction_history,history_receive,tick_period_history,prediction_plugin,prediction_registration,prediction_gate,correction_policy,timeline_switch_plugin,correction,prediction_marker_plugin,prediction_setup,fixtures/steps.rs}`,
new `rollback_check.rs`, `replay_spawns.rs`, `rollback_replay.rs`; `docs/design/11-net-stack/replication.md`
Needs: nothing
- [ ] `network/net-timeline/src/rollback.rs:11`,
  `network/net-prediction/src/rollback_plugin/mod.rs:326-327,361,417-418`,
  `network/net-prediction/src/fixtures/steps.rs:50-52`. **Bug, verified.** `Rollback(pub NetTick)` is a public
  resource with no check: a tick after the present makes `run_rollback` shift `LocalTimeline` forward and replay
  nothing, for good (the crate's own `a_skip_despawn_entity_joins_rollback_after_its_spawn` does it and passes on an
  unrelated assertion), and `Rollback(NetTick(0))` at tick 100,000 runs `FixedMain` 100,000 times in one frame.
  Target: `Rollback::within`, `assert!(rollback.tick() <= now)` in the replay; `trigger_state_rollback` goes through
  the constructor. Tests: `within` at `now + 1`, `now`, `now − max`, `now − max − 1`; the test above asks for a tick
  in the window.
- [ ] `rollback_scan.rs:152-157`, `network/net-prediction/src/rollback_plugin/mod.rs:208-227,284-294`,
  `history_receive.rs:151-178`, `network/net-prediction/src/prediction_history/mod.rs:302-325`. **Bug, by trace.** A
  predicted insert the server never makes gets an empty `PredictionHistory<C>` and no `ConfirmedHistory<C>`, so it is
  never compared and a rollback leaves it: the component stays on the client for good. Target: `Removed` seeded in
  both histories at `Add<C>` on a predicted, server-held entity. Test: an insert at tick 105 the server refuses is
  removed by the scan's rollback; `a_rollback_keeps_an_insert_that_has_no_confirmed_history` keeps only the case of a
  component no network replicates.
- [ ] `network/net-prediction/src/rollback_plugin/mod.rs:772-788`, `rollback_check_state.rs:55-58`,
  `network/net-prediction/src/rollback_plugin/tests/pre_spawned.rs:244-315`. (suspected, traced) A matched pre-spawn
  stays on the replay list; a rollback to before its tick despawns the client's copy of a server entity, Replicon
  drops the mapping, and the replayed pre-spawn cannot match a spawn already consumed: the entity never returns on
  this client. Target: a match takes the entity off `ReplaySpawns`; the copy the replay spawns is expired by
  `expire_unmatched`, scheduled after the replay (the decision *A matched pre-spawn is the server's entity*). Test:
  the pinning test stops removing `PreSpawned` by hand, asserts `client_copy(0, server_pre_spawn)` after the rollback,
  and asserts that one entity holds the hash at the frame's end.
- [ ] `locally_predicted.rs`, `network/net-prediction/src/rollback_plugin/mod.rs:235-250,284-294`. `LocallyPredicted {
  skip_despawn: bool, enable_rollback_after: u8 }` has a third outcome it does not name: one spawned outside
  `FixedMain` is neither despawned nor protected, keeps its live value through a rollback and is simulated again (a
  projectile at 3 ends at 8). Target: `LocallyPredicted::{Replayed, Protected}`; `Replayed` outside `FixedMain`
  panics.
- [ ] `network/net-prediction/src/tick_period_history/mod.rs:32-34`,
  `network/net-prediction/src/rollback_plugin/mod.rs:375-379`. (suspected) The rewind takes nothing off for a tick
  with no recorded period while the replay advances it by the current period, so `Time<Fixed>` runs up to five periods
  ahead during a replay inside an app's first ticks. Target: `TickPeriodHistory::period_or`.
- [ ] `rollback_scan.rs:24-44`, `rollback_check_state.rs:35-61`,
  `network/net-prediction/src/rollback_plugin/mod.rs:427,502-503,711-714,753`. The check's state is ten fields of
  options and flags across three resources; each stage `expect`s what the stage before should have set, and the kind
  is stored twice. Target: `RollbackCheck`, `RollbackRequest`, `RollbackCheckState` of two fields.
- [ ] `network/net-prediction/src/rollback_plugin/mod.rs:476-715`,
  `network/net-prediction/src/rollback_plugin/tests/mod.rs:239-285,724-1500`. The decision reads nine values through
  seven system parameters in three systems, so ten tests build a client and a server and then neutralize them with
  fake completions and reset resources. Target: `CheckInputs`, `RollbackCheck::decide`; the ten tests become one table
  of `(CheckInputs, Decision, last_processed)` on no app, and one stepper test keeps the wiring.
- [ ] `network/net-prediction/src/rollback_plugin/mod.rs:140-845` (848 lines, 13 systems, five responsibilities),
  `rollback_check_state.rs:23-62`. Target: `rollback_check.rs`, `replay_spawns.rs` (`ReplaySpawns` and its six
  systems, `finalize_local_despawns` among them), `rollback_replay.rs`, `prediction_history/restore`,
  `rollback_plugin.rs` with `build` alone.
- [ ] `network/net-prediction/src/prediction_history/mod.rs:209-221,233-250`, `prediction_plugin.rs:52-55,77-82`,
  `network/net-prediction/src/rollback_plugin/mod.rs:218-233`. `prune_predicted::<C>` visits every history each frame
  (8,000 binary searches a frame at 400 units and 10 components, about 0.1 ms, estimated) though a stale front is
  harmless; the restore clones each state twice. Target: the cut inside `update`; one clone. `prune_confirmed` stays
  (11-net-stack/replication.md, Each frame prunes every diff receiver to its history's front).
- [ ] `network/net-prediction/src/prediction_history/mod.rs:89-136`. Six mutators are `pub` with no caller outside the
  crate, and `add_state`'s order is a `debug_assert!`, so a release build's out-of-order `add` breaks every binary
  search silently; `get` is at-or-before where `ConfirmedHistory::get_state_at` is exact. Target: `pub(crate)`,
  `get_at_or_before`.
- [ ] `network/net-prediction/src/timeline_switch_plugin/tests.rs` (26 tests, no schedule ever runs),
  `network/net-prediction/src/correction/tests.rs:225`,
  `network/net-prediction/src/rollback_plugin/tests/mod.rs:357-360,1604-1617,1660-1663,1698-1701`,
  `network/net-prediction/src/rollback_plugin/tests/pre_spawned.rs`. No timeline switch runs in a schedule;
  `correct_custom` is exercised only by its panic; three rollback tests apply their expected state by hand before the
  rollback, so the restore's removal of a live component has no test; no rollback over an unmatched pre-spawn; one
  test asserts nothing. Target: one stepper test a switch direction; one for `correct_custom`; one over an unmatched
  pre-spawn; the three lose their manual writes; the last asserts no rollback ran.
- [ ] `network/net-prediction/src/rollback_plugin/tests/mod.rs:204` and the eight restore tests
  (`:291,340,476,522,597,1496,1652,1689`),
  `network/net-prediction/src/timeline_switch_plugin/tests.rs:466-513,694-725`,
  `network/net-prediction/src/prediction_marker_plugin/tests.rs:359`,
  `network/net-prediction/src/prediction_setup/tests.rs:23,34`. 24 of 34 tests start from a connected pair the
  assertions never read; the restores that assert one value are rows of one table on the bare `rollback_world`; two
  helpers differ in three lines; three tests sit in the wrong crate or test a dependency. Target: the table; one
  helper; `reinserting_replicate_creates_no_duplicate_entity` to net-replication; the `ServerMutateTicks` test
  deleted.
- [ ] `rollback_systems.rs:9-18`, `network/net-prediction/src/rollback_plugin/mod.rs:209-210,271,705-710`,
  `rollback_setup.rs:7,13`, `network/net-prediction/src/prediction_registry/mod.rs:94`,
  `rollback_check_state.rs:96-100`, `network/net-prediction/src/prediction_history/tests.rs:366-367,461-462`. Docs
  that describe code that moved. Target: corrected or deleted.
- [ ] `correction_policy.rs:57-69`, `prediction_registration.rs:62-109`,
  `network/net-prediction/src/prediction_gate/mod.rs:6`. Two names for one constructor; the same three
  `set_marker_fns` calls twice; a forwarder with one caller; a module directory for a three-line `const fn`. Target:
  `CorrectionPolicy::exponential` alone; `set_receive_fns<C>(app, history, initial)`; `PredictionSetup::predicts`.
- [ ] `docs/design/11-net-stack/replication.md`: add the decisions *A rollback is made inside its window, and the
  check's decision is a pure function*, *Absence is seeded in both histories…* and *A matched pre-spawn is the
  server's entity* of this proposal.

## Batch 18: Server session state

Area: Networking. Removes: R2, R3, R4, R7.

Files:
`network/net/src/sim_server/{mod,offering,door,replay_door,lobby,spectators,server_match,pending_restore,pending_replay,sim_server_world,receipts,server_console}`,
new `seat.rs`, `server_session.rs`, `admission.rs`;
`session/host/src/{server/player_link,server/player_slots,server/server_phase,match_clock,messages/offer}.rs`,
`docs/design/08-sessions.md`
Needs: nothing
(`SessionOffer` goes by reference through `MultiMessageSender` until *One send route for messages* renames it.)
- [ ] `session/host/src/match_clock.rs:63-66`, `session/host/src/client/join_state/mod.rs:433-503`,
  `base/common/src/tick.rs:31-33`, `network/net/src/sim_client/mod.rs:801`. **Bug, verified.** `MatchClock`
  derives `Deserialize` unchecked and `sim_tick` adds through `expect("tick numbers exhausted")`: a server that
  sends `MatchStart { clock: MatchClock { start: 0, first: Tick(u64::MAX) } }` aborts each client at its first fixed
  tick. Target: `MatchClock::new`, `Deserialize` through it; `JoinState::start` refuses a `player_slot` or `team`
  outside the answered terms with a `Loss` case. Tests: the clock at `u64::MAX − u32::MAX` and one past; a
  `MatchStart` with a slot outside the terms.
- [ ] `network/net/src/sim_server/offering.rs:62-82,104,150-171`, `door.rs:200,245,280,297`,
  `network/net/src/sim_server/lobby/mod.rs:349,405,419`, `replay_door.rs:138`,
  `network/net/src/sim_server/spectators/mod.rs:80,97`, `mod.rs:483`. A link's seat is seven components and two table
  entries, each transition removing its own subset, so states no document names are built (a failed player link keeps
  `Joined` and `Offered`; a refused link keeps `Offered`). Target: `Seat`, set through its `EntityCommand`;
  `Seat::derive` and `Seat::retire` write what follows, `Seat::tell` sends the start. Tests: each transition leaves
  exactly the components its seat implies; a link that despawns leaves no entry in `PlayerSlotLinks`.
- [ ] `network/net/src/sim_server/mod.rs:148-149,169-176,186-189,200-213,263-264,294-308,511-534`,
  `network/net/src/sim_server/sim_server_world/mod.rs:113-129,170`. The phase is a Bevy state plus fourteen optional
  resources, gated twice; an ended session is `Running` with a result in the log, so six systems carry
  `session_running` and `sim_tick_due` takes two `Option<Res<_>>`. Target: `ServerSession`.
- [ ] `network/net/src/sim_server/door.rs:82-100,372-412`, `network/net/src/sim_server/lobby/mod.rs:262-277,382-426`,
  `replay_door.rs:40-57,89-151`, `offering.rs:290-297`, `session/host/src/server/player_slots.rs:10`. The door exists
  three times behind a trait for a closed set, declared in `host` with every implementation in `net`. Target:
  `Admission`, `Places`.
- [ ] `network/net/src/sim_server/door.rs:270-287`, `network/net/src/sim_client/mod.rs:127,655-665`. `LeaveMatch` is
  read from placed players alone: a spectator's, a lobby player's or a replay viewer's is decoded and dropped; and
  only a bot sends it, so a player who closes the window holds the slot for the 60 s grace. Target: any seated link's
  `LeaveMatch` is answered (`Seat::Player` logs `Leave`, any other closes with `CloseCode::Left`); the window client's
  exit inserts `LeaveRequest` and waits a frame (the client's side is in the issue log). Test: a
  spectator's `LeaveMatch` closes its link.
- [ ] `network/net/src/sim_server/server_match.rs:38,116-209,216-252,280-332`, `pending_restore.rs:69-99`,
  `pending_replay.rs:42-73`. `ServerMatch` lives for one call; the clock's start is written three times,
  `Receipts::new` twice, the "gone from now" loop twice, and the two `run`s are one function around two begins.
  Target: `LiveMatch::begin`, `ReplayMatch::begin`, `ServerSession::open_waiting`, `LiveMatch::gone_from_now`,
  `MatchClock::rebase`.
- [ ] `network/net/src/sim_server/mod.rs:519-546`, `pending_replay.rs:76-99`. The sim tick has three sources held by a
  `debug_assert_eq!`, and a replay at its end runs `ReplayEnd::hold` each fixed step and each frame, forcing the
  shared `Pace` sixty times a second. Target: `SimTick` written from `MatchClock`; `ReplayMatch.ended`.
- [ ] `session/host/src/messages/offer.rs:12-17`, `network/net/src/sim_server/offering.rs:52,238,280-284`.
  `SessionOffer` serializes an `Arc<SessionTerms>` through serde's `rc` feature: the sharing the type states does
  not survive the wire. Target: `SessionOffer { terms: SessionTerms }`, `Offering.offer`; the feature leaves every manifest in *Serde
  without rc*.
- [ ] `network/net/src/sim_server/offering.rs:37-39,246-284`. (suspected) The offer is sent again every second on an
  ordered reliable channel, against a loss its comment names and the stack does not show. Target: first a stack test,
  "a message sent on a reliable channel of a `Connected` link arrives", with the packet arriving before the client's
  protocol check passes; if it holds, `Offered.sent`, `resends_at` and
  `an_unanswered_offer_goes_again_a_second_after_it_went` go; if it fails, the defect is the stack's and is fixed
  there.
- [ ] `network/net/src/sim_server/server_match.rs:250`: `FrameStart` inserted by `begin_replay` is never read (it goes
  with `LiveMatch.frame_start`). `apps/client/src/connection.rs`, `Connection::link`: its doc says a new link after
  each load; a load keeps the link.
- [ ] Gaps: `record_inputs` on `InputError::LogFull` (`mod.rs:445-447`); `ServerConsole::refuse_links` for a link
  that never joined. Target: a case each.
- [ ] `docs/design/08-sessions.md`: add the decisions *A link's seat and the server's phase are each one enum* and
  *What follows from a seat is written by its hooks, and told by an observer* of this proposal.

## Batch 19: Exact ends of an approach

Area: The deterministic core and the test harness. Removes: R8.

Files: `sim/geometry/src/approach.rs`, `sim/geometry/src/placed/mod.rs`, their tests
Needs: nothing
A hit test of a moving body misses what it passes within its reach; it is first as the one verified wrong result.
- [ ] `sim/geometry/src/approach.rs:50`, `:54`, `:74`, `:75`. **Bug, verified.** At a path's start and end the square
  distance goes through `nearest_root_cmp`, which orders the rounded root: `Less` only for `d² ≤ r² − r`. A path of
  `(10, 0, 0)` bits, a center at offset `(−2, 0, 2)` and a reach of 3 bits give `d² = 8`, `Equal`, so
  `Placed::comes_closer` is false though `√8 < 3`, against its contract at `sim/geometry/src/placed/mod.rs:29`.
  Target: `Approach::point_order` in `of` and `nearest_of` for `Stretch::Start` and `Stretch::End`. A golden that
  moves is blessed and named in the commit. Test: a table at each end for `r = 3` and `r = 2⁴⁰` with
  `d² ∈ {r² − r, r² − r + 1, r² − 1, r², r² + 1}`, expecting `Less`, `Less`, `Less`, `Equal`, `Greater`; the example
  above gives `comes_closer == true`; a path of no length agrees with `overlaps` for two circles.

## Batch 20: The mode is built whole

Area: Files, packages and the base crates. Removes: R7, R2, R4, R5, R8.

Files: `session/package/src/mode_packages/{mod.rs,mode_base.rs,mode_parts.rs,mode_read.rs,load_check.rs}`,
`session/package/src/{package.rs,package_view.rs}`, `session/package-format/src/{package_reader.rs,package_files.rs,
package_source.rs,package_place.rs,package_finder.rs}`, `session/package-disk/src/{package_dir/mod.rs,
package_store.rs,tree_dir.rs}`, `apps/client/src/view/package_source/mod.rs`,
`test/test-packages/tests/mode_package/stat.rs`
Needs: nothing
A load that passes a mode a match then refuses is the one defect here a player meets; the rest reshape the same path.
- [ ] `session/package/src/mode_packages/mod.rs:352-371`. **Bug, verified.** `on_map` runs `LoadCheck::run` on a
  value whose `listed` is still empty, so `book_input` (`mod.rs:215-243`) gives no `mode_scripts`, and
  `ModifierWays::rule` never checks a modifier a list script applies; the flaw shows in a match as
  `ParamProblem::Missing`. Target: `ModeParts`, `ModeBase.list_packages`, `ModePackages` built whole. Test: in
  `stat.rs`, a mode whose list script applies a modifier that reads a param only an action gives fails the load with
  the problem the case at `stat.rs:340-371` expects of a modifier's own script; in `session/package`,
  `ModeParts::book_input` of a mode listing its own script and one rules script gives `mode_scripts` of length 2,
  with packages `PackageIndex::MODE` and `PackageIndex::dependency(0)`.
- [ ] `session/package/src/mode_packages/mode_read.rs:18-25`. `base: OnceLock<Arc<ModeBase>>` guards a value every
  use builds, and `ModeRead` keeps each dependency's eager bytes for its life. Target: `ModeRead { base }`,
  `ModeBase::read` taking the files by value. Test: `ModeRead::at` of a mode whose rules package has a script that
  does not parse returns the `LoadError` that `on` returned before.
- [ ] `session/package-format/src/package_reader.rs:20-27`. Three `Arc`s and `Clone` serve one cloner,
  `apps/client/src/view/package_source/mod.rs:58`; `package_place.rs:22` allocates an `Arc` of a clone a read.
  Target: `PackageReader`, `PackageFiles` without `Clone`, `Package.files: Arc<PackageReader>`,
  `Box<dyn PackageSource>`. Test: none new; a pure change of ownership.
- [ ] `session/package-disk/src/package_dir/mod.rs:113-137`. `read_index` and `holds` each build a `Listings`, so an
  open lists the root twice, and `package_reader.rs:39` checks the answer's length by `debug_assert_eq!` before a
  `zip` that would mark a short answer's tail as held. Target: `PackageSource`, `PackageReader::open`. Test: in
  `package_dir/tests.rs`, a `TreeDir` that counts its listings gives 1 for the root and 1 for each directory after
  `files()`; a source answering one entry short panics, in every build; a root holding
  `PACKAGE.INDEX` alone still gives `Missing` at `package.index`.
- [ ] `session/package-format/src/package_finder.rs:10`. `find` returns `Option<Result<…>>`, which
  `mode_read.rs:108-128` threads by hand. Target: `PackageFinder`. Test: the cases of `package_store` tests, with
  `Ok(None)` for an unknown fingerprint and `Err(ContentError::Changed)` for a changed index.

## Batch 21: View reader reads the rows the view holds

Area: Units, players and visibility. Removes: R2, R5, R8.

Files: `capabilities/core/units/src/view_reader.rs`, `capabilities/capabilities/tests/units/mod.rs`,
`docs/design/02-engine-core.md`
Needs: nothing
Ends rows of units that are gone in a server's script view after a load in place; first, as it is the verified bug.
- [ ] `capabilities/core/units/src/view_reader.rs:213-236,269-287`. **Bug, verified.** `touch` runs before the swap
  at line 286, so `kept_units` holds the rows of the read before last, and a full read's pass over them (line 233)
  misses a unit that entered the view in the last read. After a load in place such a unit, when the save lacks it,
  keeps its row: a server's scripts read a unit that does not exist, and a verifier's fresh replay reads none.
  Builds with debug assertions hide it, as their check read leaves `kept_units` equal to the view. Target:
  `ViewReader::touch` with `held = rows.units()`, `Fill`, and line 218 reading `held.len()`. Test:
  `a_load_in_place_drops_the_rows_of_units_the_save_lacks`: in `units_match()` spawn `a`, `read_plain`, take a
  snapshot, spawn `b`, `read_plain`, `Release::clear`, restore the snapshot, `read_plain`; the ids of the view's
  `rows().units()` are `[a]` and `row(b)` is `None`.
- [ ] `capabilities/core/units/src/view_reader.rs:170-179`. The check read of a debug build rewrites `kept_units`,
  so the reader's state after a read differs by build, which is how the bug above passed every test. Target:
  `before`, cleared as `read_into` ends in every build; `ViewReader::read_plain`. Test: the case above, which fails
  on today's code only through `read_plain`.
- [ ] `capabilities/core/units/src/view_reader.rs:118-126,157-165,368-370,401-412`. `observe_removals` spawns an
  observer per component of each source with no look at those that stand, so `Life` and `UnitTags` have two, and
  every observer a despawned unit meets pushes the same id: estimated a dozen or more pushes a despawn. Target:
  `ViewReader::observed` and `observe_removals(&mut self, …)`, called inside the `resource_scope` of `add_source`
  and beside `CoreSource::new`; the three observers skip a repeat of the last id. Test: in `units_match()` despawn
  one unit; `ViewReader::pending_removals` is `[id]`.
- [ ] `docs/design/02-engine-core.md:293`. The decision says a debug build reads twice, and not what the second read
  may leave. Target: its sentence gains "and the second read leaves nothing a later read uses".

## Batch 22: Establishment

Area: Networking. Removes: R3, R4.

Files: `network/net-udp/src/secure_establishment/{mod,client_side,server_side,handshake_transport}.rs`,
`network/net-udp/src/admission`,
`network/net-udp/src/{tls_provider,server_trust,server_identity,certificate_chain,pinned_key_verifier}.rs`,
`network/net-packets/src/{establish,endpoint_core,plain_establishment}`, `network/net-endpoint/src/endpoint/mod.rs`
(`unlink`), `docs/design/11-net-stack/{udp,connection}.md`
Needs: nothing
- [ ] `network/net-udp/src/secure_establishment/client_side.rs:395-415` against `server_side.rs:567-570`. **Bug,
  verified.** The server refuses a handshake that did not negotiate ChaCha20-Poly1305; the client never asks, so a
  server that is not this code makes it seal with AES-128-GCM and no key update, the state udp.md "The AEAD is
  ChaCha20-Poly1305 only" refuses. Target: `secure_establishment::seal`, called by both sides. Test: a server whose
  provider lists AES first; the client fails with `handshake_failure`.
- [ ] `network/net-endpoint/src/endpoint/mod.rs:116-120`, `network/net-packets/src/endpoint_core/mod.rs:301-305`,
  `network/net-udp/src/secure_establishment/server_side.rs:359-362,398-446`. **Bug, verified.** `Unlink` only stops a
  server taking new `Initial`s: a client that disconnects while `Linking` ends `Connected`, and a handshake pending at
  a server's `Stop` spawns a `LinkOf` under the stopped server. Target: `Establish::abandon`, `EndpointCore::stop`
  (which reads the core's stored clock until *The pass owns the IO* gives it `now`). Tests: unlink a client while
  `Linking`, then deliver the server's flight (no `Linked`); stop a server with a handshake pending, then deliver its
  `Handshake` packet (no `LinkOf`).
- [ ] `server_side.rs:98-122`, `client_side.rs:47-81`. Keys, token and resend timer sit as options beside the phase
  enum; the server's timer runs in `Hello`, where it resends nothing, so a flight that completes after the first
  timer is resent once in the 5 s patience where one written at once is resent twice. Target: `ServerPhase`,
  `ClientPhase`. Test: a hello of two `Initial`s with one lost; the flight is resent at 1 s and 3 s after it was
  written.
- [ ] `server_side.rs:56-85,191-243,297-301,458-475`, `network/net-udp/src/admission/mod.rs:149-175`. The admission is
  answered across two types with the counts lent back through a closure, and `pending`, `pending_ids`, `timers` are
  three indexes kept in step by hand. Target: `Admission`, `PendingHandshakes`, `ResetBudget`.
- [ ] `server_side.rs:585-626,643-654`, `client_side.rs:333-393`. Both sides hold their own crypto streams, packet
  number and chunking of `write_hs`, and end in `map_or(80, ..)`. Target: `HandshakeTransport`.
- [ ] `server_trust.rs:25`, `tls_provider.rs:14-27` and its four call sites. `Trust::WebPki(String)` is validated,
  dropped and parsed again behind an `expect`; `tls_provider::get()` builds a provider and an `Arc` four times.
  Target: `Trust::WebPki(ServerName<'static>)`; one provider built by the identity or the trust.
- [ ] No test replays a Retry token after its handshake ended, or presents a token from another address through
  `ServerSide` (`address_token.rs:140` covers the key alone). Target: both, as rows of the token test.
- [ ] `docs/design/11-net-stack/udp.md`, `connection.md`: add the decisions *Both sides of a handshake end through
  one `seal`* and *An unlink abandons an establishment, by a trait method with no default* of this proposal.

## Batch 23: Seeds and the swarm

Area: Networking. Removes: R8.

Files: `network/net-emulator/src/{seed,duplex_model,link_model_run}`, `network/net-stepper/src/stepper/mod.rs:299`,
`network/net-stack/src/scenario/{mod,faults,tests,message_log,replication_workload}`
Needs: nothing
- [ ] `sim/math/src/rng/split_mix64.rs:14-19`, `network/net-emulator/src/duplex_model.rs:88-90`,
  `network/net-stepper/src/stepper/mod.rs:299`, `network/net-stack/src/scenario/faults.rs:46`. **Bug, verified.** The
  run's one seed becomes the faults' generator as it is, each link's by `+ i`, each direction's by `^
  0x9E37_79B9_7F4A_7C15`, on a generator whose state is its seed: for a link seed `s` with `s & C == 0` (0, 2, 8, 10
  among small seeds; the stepper's default is 0) the two directions are one draw apart on one sequence; the faults'
  six draws are client 0's first six; client 1 of seed `s` is client 0 of seed `s + 1`. Seven of the default twelve
  swarm seeds hold such a link. Target: `Seed` in `net-emulator`, `Seed::split` at every derivation; `SplitMix64` is
  not changed. Test: the first 64 draws of a link's two directions, of the faults, and of client 1 against client 0 of
  the next seed, share no value, for seeds 0 to 15.
- [ ] `network/net-stack/src/scenario/tests.rs:44-56`,
  `network/net-stack/src/scenario/mod.rs:118,142-145,171-175,214-264`. A swarm seed that panics is reported without
  its seed, its faults or its replay line: `Parallel::map` resumes the panic with its own message, and the scenario's
  lookups `unwrap`. Target: `broken_seed` with `catch_unwind`; the lookups push a failure (`try_client_of_entity`
  exists). Test: a scenario that asserts on seed 9 reports `CAMPFIRE_SWARM_SEED=9`.
- [ ] `network/net-stack/src/scenario/message_log.rs`, `faults.rs:10-17`,
  `network/net-stack/src/scenario/mod.rs:138-151,267`, `replication_workload.rs:45`. The swarm's workload cannot reach
  fragments (`SeqMessage` is five bytes, so `partial_fragments != 0` is true of nothing), the MTU fault, an unreliable
  delivery after the heal (the senders stop at the heal, so a sequenced channel latched shut would pass), prediction
  or interpolation under faults, drift or a stall, or a reconnection. It has room: 12 seeds run 0.206 s of a 1 s
  bound. Target: one message past a packet's budget on each reliable channel; a tail after the heal in which each
  unreliable channel delivers at least one message; one predicted and one interpolated entity whose confirmed values
  are compared; `Faults.{mtu, drift_ppm, stall}`.
- [ ] `network/net-stack/src/scenario/mod.rs:207-227,260-263`. `check_backlogs` names an end `"client"` or `"server"`
  and matches on the string with a `_` arm, beside a `LinkDirection` that says the same. Target: match on the
  direction.
- [ ] `network/net-stack/src/scenario/tests.rs:76-86`: `swarm_seeds(first, count)` has one caller, `(0, 12)`. Target:
  `swarm_seeds(count)`.
- [ ] `network/net-stack/src/layers/tests.rs:105,139`, `network/net-stack/src/scenario/tests.rs:145,208`,
  `network/net-stack/src/scenario/mod.rs:17-18`, `network/net-stack/src/scenario/wire_cost/mod.rs:29-33`. Four tests
  wrap their body in `LogCheck::scoped` while their `Stepper` holds the process's check; `#[cfg(test)] mod tests`
  inside a `#[cfg(test)]` module, twice; two doc lines for one constant. Target: deleted.

## Batch 24: Panels and bars by state

Area: The client's UI and the small apps. Removes: R3, R5.

Files: `apps/client/src/power_bar/mod.rs`, `power_bar/tests.rs`, `perk_panel/mod.rs`, `selecting.rs`, `engine_text.rs`
Needs: nothing
The power bar shows its state for every bar the format admits, and two panels stop per-frame work.
- [ ] `apps/client/src/power_bar/mod.rs:173-184`. **Bug, verified.** The fill's tile changes only when its
  rectangle differs, so three tiles in three textures of one rectangle never change. Target: `BarFill { shown }`,
  `BarLook { bar, tiles }`, the three handles loaded as the bar spawns; `show` takes no `AssetServer`. Test: a bar
  of three tiles of the rectangle `0, 0, 6, 6` and three handles reserved from `Assets<Image>`: at power enough,
  near and short, as the existing sweep's cases give those states, the fill's image is the first, second and third
  handle, and the first again at power enough.
- [ ] `apps/client/src/perk_panel/mod.rs:54-55`, `:121-152`. `Laid(bool)` is tested in the per-frame system, and
  `Option<Res<JoinState>>` is always `Some` beside `OwnPlayer`. Target: `PerkPanelPlugin::lay` under
  `run_if(not(resource_exists::<Laid>))`, `PerkPanelPlugin::show` under `run_if(resource_exists::<Laid>)`, and
  `Res<JoinState>`. Test: the existing panel test, with a frame before the pick is known: no row; after: the rows,
  once.
- [ ] `apps/client/src/selecting.rs:65`. A tuple of a unit and seconds in an `f64`. Target: `Clicked`, its time
  from `Time::elapsed`. Test: the existing double-click case, its window given as a `Duration`.
- [ ] `apps/client/src/engine_text.rs:106-125`. `format_pattern` builds a text that is then copied into `out`.
  Target: `self.bundle.write_pattern(out, pattern, given, &mut errors)`
  (`$CARGO_HOME/registry/src/<index>/fluent-bundle-0.16.0/src/bundle.rs:440-455`). The argument texts stay, an
  estimated five allocations a frame while the perk panel is open: Fluent's number type formats through `f64`.
  Test: the existing texts, unchanged.

## Batch 25: Replication on Replicon

Area: Networking. Removes: R2, R4.

Files:
`network/net-replication/src/{client_replicon_plugin,client_replication_plugin,server_replicon_plugin,server_send_plugin,app_filter_ext,detached_bit,visibility_bits,control_plugin,network_visibility_plugin,despawn,delayed_despawn,confirmed_tick_map,component_registration,hierarchy_send_plugin,hierarchy,interpolation_yield,controlled_by,inheritance_plugin,pre_spawned_plugin,pre_spawned_receiver,deferred_entity_commands,replication_target}`,
`network/net-interpolation/src/interpolation_plugin/mod.rs:77-89`,
`network/net/src/sim_server/data_filter/mod.rs:288`, `docs/design/11-net-stack/replication.md`,
`docs/design/10-replication-audiences.md`
Needs: nothing
- [ ] `network/net-replication/src/client_replicon_plugin/mod.rs:103-112`,
  `network/net-replication/src/confirmed_tick_map/mod.rs:262-264`,
  `network/net-replication/src/history_diff_receiver/mod.rs:166,197,203`. **Bug.** A component or a diff that does not
  decode returns `Err` to Replicon, which logs one `error!` and drops the rest of the message; the updates channel is
  reliable, so the client stays linked with a world that differs from the server's for good. The doc of
  `unlink_faulty_server` promises the unlink. Target: `ReceiveFaults` in Replicon's global storage, counted where the
  stack's write function returns the error, and read by `unlink_faulty_server` beside the map's own. Test: an update
  with a truncated component unlinks the server.
- [ ] `network/net-replication/src/despawn/mod.rs:25-27`,
  `network/net-interpolation/src/interpolation_plugin/mod.rs:77-89`. **Bug** (needs `Interpolated` entities, which no
  production caller makes yet). Replicon sends one despawn for a visibility loss and a real despawn; an entity hidden
  and shown again inside the interpolation delay is written into while its `DelayedDespawn` waits, then despawned, and
  stays invisible on that client until the next hide and show. Target: `DelayedDespawn.message_tick`, `is_revoked_by`;
  the system removes the component instead of the entity. Test: hide and show within the delay; the entity lives and
  takes its later mutations.
- [ ] `network/net-replication/src/server_replicon_plugin/mod.rs:145-191` (`:149`, `:168`), `:114-138`. **Bug.** The
  detach bit is a `VisibilityFilter` written by hand as three observers whose sweeps skip `Disabled` entities: a
  disabled rider is not hidden at a detach, and one hidden at the detach and disabled at the re-attach stays hidden
  for good. Target: `ToSenders`, with `ReplicationSender` immutable as Replicon's `ClientComponent` asks. Test: a
  disabled twin beside each entity of the detach tests.
- [ ] `hierarchy_send_plugin.rs:93-108,147`, `interpolation_yield.rs:32-47`, `controlled_by.rs:53-63`,
  `network/net-replication/src/client_replicon_plugin/mod.rs:225`,
  `network/net-replication/src/inheritance_plugin/mod.rs:160-178,249-250,269-270` (the last suspected). **Bug.**
  Queries that must act on every replicated entity have no `Allow<Disabled>`: a disabled child never gains
  `ReplicateLike` (the walk runs again only on `Changed<Children>`), a prediction target written on a disabled rider
  leaves the yield mirror stale, a `Link`-lifetime entity outlives its link, a disabled received entity survives a
  disconnect. Target: `AnyReplicated` in each. Tests: each server fixture spawns a disabled twin, as
  `network/net-replication/src/room_plugin/tests.rs:175-178` does.
- [ ] `app_filter_ext.rs:29-31` and its seven callers. `add_filter` works around `bevy_replicon` 0.45.2; the
  workspace pins 0.45.11, whose three observers read disabled entities (`bevy_replicon-0.45.11/src/server/visibility.rs:116,163,214`), and
  replication.md's own condition for the removal is met. Cost today: 84 extra observers on the server, each a second
  evaluation at every link admission. Target: `add_visibility_filter`; `app_filter_ext.rs` goes; replication.md, "A
  filter reads a disabled entity for every link" shrinks to its test.
- [ ] `network/net-replication/src/server_send_plugin/mod.rs:60-66`,
  `network/net-replication/src/control_plugin/mod.rs:13`, `visibility_bits.rs:60`, `detached_bit.rs:20`,
  `network/net-replication/src/room_plugin/mod.rs:53`, `network/net/src/sim_server/data_filter/mod.rs:77-122`.
  Replicon's 32 scopes are all taken, 10 by the stack and 22 by the sim's kinds, so the next kind or filter panics at
  server start; seven of the stack's ten serve features no app calls. `10-replication-audiences.md:8` states the bound
  as 32 kinds. Target: `STACK_FILTER_SCOPES`, the opt-in plugins out of `ServerReplicationPlugins`, a test of the
  built server that asserts the count; the document says "32 less the stack's own".
- [ ] `pre_spawned_plugin.rs:66-85,103`,
  `network/net-replication/src/client_replicon_plugin/mod.rs:145-147,225,238-243`, `pre_spawned_receiver.rs:56-68`.
  (the two leaks suspected) A pre-spawn made while a client has no link gets no expiry; the unmatched pre-spawns at a
  disconnect stay in the world; two observers run one cleanup. Target: the listing observer in
  `ClientReplicationPlugins`, `PreSpawnedReceiver::expire_all` at the disconnect, `cleanup_despawned_pre_spawn` goes.
- [ ] `network/net-replication/src/confirmed_tick_map/mod.rs:42-50,119-132`. The tick of the message in hand is stored
  in a 256-entry window and searched back at each write, with a `late` slot for the one case the window misses and an
  `AtomicU64` because the search runs under a shared borrow. Target: `ConfirmedTickMap.applying`; the unmapped count
  moves to `ReceiveFaults`.
- [ ] `network/net-replication/src/deferred_entity_commands/mod.rs:19-20,85-88,164-166`. (failure mode suspected) "At
  most one insertion of a component in each apply" is a sentence: two inserts of one component reach Bevy as one
  bundle with the component twice, which panics inside the flush, and insert-then-remove leaves the component. Target:
  `apply_to`, last op wins. Test: insert twice, insert then remove.
- [ ] `network/net-replication/src/client_replicon_plugin/mod.rs`, `client_replication_plugin.rs:24-27`,
  `client_replication_plugins.rs`. `ClientRepliconPlugin`, `ClientReplicationPlugin` and `ClientReplicationPlugins`
  differ by a letter group, and neither side's pair splits as the other's. Target: `ServerBridgePlugin` /
  `ClientBridgePlugin`, `ServerSendPlugin` / `ClientReceivePlugin`; `expire_unmatched_pre_spawns` scheduled by the
  plugin that defines it.
- [ ] `replication_target.rs:228-376`, `network/net-replication/src/hierarchy/tests.rs`,
  `network/net-replication/src/server_send_plugin/tests.rs`. Tests sit under modules they do not test (148 lines of
  tick tests under `ReplicationTarget`; 1,056 lines of plugin tests under 67 lines of rule functions). Target: each
  under the module it tests; the end-to-end cases in a module of their own name.
- [ ] `network/net-replication/src/client_replicon_plugin/tests.rs:17-90`. Two disconnect tests on one fixture, the
  first asserting the opposite of its name. Target: one test with both halves.
- [ ] `bench.rs:86-136`. The bench is one archetype, every entity visible to every client, so no cost this crate
  adds is measured. Target: a case with rooms and a predicted component. (Run only on request.)
- [ ] `docs/design/11-net-stack/replication.md`: add the decisions *Every "this link, this entity" gate is a
  Replicon filter…*, *The stack takes three of Replicon's 32 scopes…* and *A write function counts a peer's faults
  in Replicon's storage* of this proposal.

## Batch 26: Audiences

Area: Networking. Removes: R2, R4.

Files: `network/net/src/sim_server/{data_filter,spectators,viewer,kind_shows}`,
`network/net-replication/src/component_scope.rs`, `docs/design/10-replication-audiences.md`
Needs: Batch 18 (Server session state); Batch 25 (Replication on Replicon)
After *Replication on Replicon* (`add_filter` is gone, the scope count is pinned), *Server session state* (`Seat`).
- [ ] `network/net/src/sim_server/spectators/mod.rs:87-100`. **Bug, verified.** `choose_teams` inserts `Viewer`
  without comparing it with the one held; each insert re-enters the rooms and re-evaluates every filter, so a
  spectator that sends the teams it already watches each frame costs the server about E·(1 + F) evaluations and hash
  writes a frame (22,000 at E = 2,000, F = 10) for a 35-byte message. Target: `Seat`'s `EntityCommand`, which skips an
  equal seat. Test: the same `WatchTeams` twice; the second runs no filter.
- [ ] `network/net/src/sim_server/data_filter/mod.rs:287-378`. Each of the 22 kinds registers four observers of its
  own, 44 of them on `Insert<Owner>` or `Insert<Team>` of any entity, and a spawned entity's filter of each kind is
  written three times after it comes closed: 4·F·K evaluations a unit where 2·F·K is the least (320 against 160 at F =
  10, K = 8; 32,000 for a wave of 100). Target: `FilterKinds`, `DataFilter::settle`, four observers in all.
- [ ] `network/net/src/sim_server/data_filter/mod.rs:130-177`. `KindScope<K>::visibility_scope` builds Replicon scopes
  from Replicon's registry in the session's glue, the one use of Replicon outside `net-replication`, and walks the
  release's state list once a kind. Target: `ComponentScope` in `net-replication`; one walk that fills the 22 scopes
  by `C::KIND`.
- [ ] `network/net/src/sim_server/data_filter/mod.rs:50-55,77-122`, `docs/design/10-replication-audiences.md:8,11-28`.
  `register_kinds` asserts nothing of Replicon's bound, and the document's table lacks `riders`. Target: an
  `assert!` in `DataFilters::register` with both counts in its message (`kinds + STACK_FILTER_SCOPES + the opt-in
  plugins' <= 32`); the table gains `riders`.

## Batch 27: Packet session recovery

Area: Networking. Removes: R2, R10.

Files: `network/net-packets/src/{new_reno,sent_packets,packet_session,rtt_estimator,packet_session_setup,path_state}`,
`network/net-packets/src/endpoint_core/mod.rs` (`check_path`, `new`), their tests;
`docs/design/11-net-stack/packet-session.md`
Needs: nothing
- [ ] `network/net-packets/src/new_reno/mod.rs:56-71`, called per packet from
  `network/net-packets/src/sent_packets/mod.rs:171`. **Bug.** `on_acked` tests "window-limited" against the bytes in
  flight as they fall inside one ACK, so an ACK of ten 1,200-byte packets at a window of 12,000 grows it to 13,200
  where RFC 9002 §7.3.1 gives 24,000; slow start is linear in ACKs. Target: `NewReno::set_app_limited` at the end of
  `take_over`; `on_acked` reads it for each packet and no longer the bytes in flight. Test: ten packets, one ACK,
  window 24,000; the same with the frame app-limited, 12,000.
- [ ] `network/net-packets/src/packet_session/mod.rs:462-466`, `received_window.rs:19,95-104`,
  `network/net-payload/src/packet_session_queues.rs:70-82`, `network/net-channels/src/channels/mod.rs:629-650`.
  **Bug.** The receiver keeps the payloads of 64 numbers a frame; the sender bounds a frame by bytes alone, so the
  65th packet of a burst (a window past 78 kB, or three 60 Hz sender frames inside one 20 Hz receiver frame) is
  dropped unacknowledged, found lost, and halves the window. Target: `SentPackets::payload_span`, `room()` 0 at
  `WINDOW`. Test: a 100-packet send against a receiver that runs one frame; every fate is `Delivered`, the window
  never halves.
- [ ] `network/net-packets/src/endpoint_core/mod.rs:580-590`, `network/net-packets/src/packet_session/mod.rs:325-328`.
  **Bug.** A validated new path moves the address and keeps the old path's window and RTT (RFC 9000 §9.4 resets both
  unless only the port changed), and an unanswered `PathChallenge` to a candidate counts as a loss on the path that
  works. Target: `PathState`, `PacketSession::on_path_validated(same_host)`, `Sent.counted`. Test: extend
  `a_moved_peer_is_checked_under_loss_reorder_and_duplicates` with the RTT and window after a move to another host
  (initial values) and to another port (kept); an unanswered challenge leaves the window.
- [ ] `packet_session_setup.rs:9-17`, `network/net-packets/src/endpoint_core/mod.rs:202-205`,
  `network/net-packets/src/packet_session/mod.rs:540,584-601`. **Bug.** `keep_alive: Duration::ZERO` makes
  `pass_holding` loop for good in a release build (a `Ping` flood) and poisons the mutex in a debug build;
  `idle_timeout: Duration::MAX` panics in `Instant::add`. Target: `PacketSessionSetup::new`, a `const fn` that panics,
  private fields. Test: each bound builds, and the value one past it panics.
- [ ] `network/net-packets/src/packet_session/mod.rs:191-195,300-339`,
  `network/net-packets/src/sent_packets/mod.rs:93`. **Bug.** The packet-number reach binds payloads only; control
  packets walk past 2^15 against a peer that never acknowledges, and `SentPackets.packets` has no bound. Target: a
  control send past the reach ends the session with `UnlinkReason::ProtocolViolation`. Test: a peer that opens and
  never acks; the session ends at the reach and `packets` holds 2^15 entries at most.
- [ ] `network/net-packets/src/packet_session/mod.rs:239-247`. (suspected) `take_over` skips an accept it does not
  find with `continue`: a frame that broke the accept order has consumed a payload the session never acknowledges.
  Target: `debug_assert!` on the miss.
- [ ] `network/net-packets/src/packet_session/mod.rs:594-605`, `:511-513`. Two departures from RFC 9002 and RFC 9000
  the design does not state: the probe timer runs while the loss timer is set (RFC 9002 §6.2.1: "The PTO timer MUST
  NOT be set if a timer is set for time threshold loss detection"), and an ACK of a number never sent is dropped (RFC
  9000 §13.1 makes it a violation). Target: the probe timer armed only when no loss timer is;
  `UnlinkReason::ProtocolViolation` for an ACK past `next_number`. Tests: a pending loss timer leaves no probe
  deadline; an ACK of `next_number` ends the session.
- [ ] `rtt_estimator.rs:84,98-100`, `docs/design/11-net-stack/packet-session.md:145`. The 25 ms cap on a peer's ACK
  delay is a constant, though a peer acknowledges only what its frame accepted: against a peer whose frame is longer
  the smoothed RTT is long by the mean of `max(delay − 25 ms, 0)`, about 1 ms at 30 Hz, 6 ms at 20 Hz, 28 ms at
  10 Hz. Target: no code change; packet-session.md gains the decision *The ACK delay's cap is 25 ms* of this
  proposal.
- [ ] `network/net-packets/src/packet_session/tests.rs:282-316`. `an_accept_behind_the_window_is_skipped` passes 40
  `Ping`s over a 64-number window, so it runs the accepted branch; the `false` arm of `is_new` has no test. Target: 65
  `Ping`s, and the sender's fate is `Lost`.
- [ ] `network/net-packets/src/new_reno/tests.rs`, `network/net-packets/src/sent_packets/tests.rs`: recovery is driven
  one packet a call. Target: each growth and loss test also runs as one ACK of several packets (the two tests above
  are the first rows of that table).
- [ ] `docs/design/11-net-stack/packet-session.md`, "One window of 64 packets…": add the sender's bound as the
  decision *The sender keeps its payloads inside the window* of this proposal.

## Batch 28: A unit leaves by one door

Area: Production, progression and orders. Removes: R4.

Files: `capabilities/core/units/src/{leave_callbacks,units_world,units,lib,unit_ticks}.rs`,
`capabilities/combat/src/dying.rs`, `capabilities/interaction/src/{entering,containers}.rs`,
`capabilities/production/src/{lib,train_queue,sales,production_orders,kept_spawns,made_at,trains}.rs`,
`capabilities/production/src/gather_loop/mod.rs`, `test/rules/src/bans.rs`,
`capabilities/capabilities/tests/{production/*.rs,interaction/riding.rs}`,
`docs/design/04-capabilities/production.md`, `docs/design/02-engine-core.md`
Needs: nothing
Returns a player the money of a queue whose producer goes, and ends the rules that hang on a death alone; first, as
it is the part's one loss of a player's resources.
- [ ] `capabilities/core/units/src/unit_ticks.rs:41`, `capabilities/combat/src/dying.rs:120`,
  `capabilities/production/src/sales.rs:141`, `production_orders.rs:150`, `gather_loop/mod.rs:484`,
  `capabilities/interaction/src/containers.rs:656`. Six systems despawn a unit by `commands.entity(..).despawn()`
  and no capability hears of it. Target: `LeaveCallbacks` and `UnitsWorld::remove_units`. `Dying::decay` and
  `UnitTicks::end_lifespans` become exclusive systems that keep their buffers as `Local`s, as
  `KeptSpawns::follow_deaths` does at `kept_spawns.rs:63`, and hand the tick's batch as one slice, in their due order;
  the four others queue `world.remove_units(&[entity])`. Test: in `units_world.rs`, callbacks under
  `Capability::Stats` and `Capability::Production` record `(capability, leaving, the slice, whether each unit holds
  its StableId)`; `remove_units(&[a, b])` gives `[(Stats, Match, [a, b], true), (Production, Match, [a, b], true)]`
  and both are gone; `remove_units(&[])` runs no callback; a second `remove_units(&[a])` despawns nothing. In
  `test/rules/src/bans.rs`, beside the test of `RemovedComponents` at `:1016`, a test refuses `.despawn()` on entity
  commands in the capabilities' crates outside their tests.
- [ ] `capabilities/production/src/production_orders.rs:119-135`, `sales.rs:74-86`. **Bug.** A queue is refunded only
  by a cancel and a sale's start: a producer whose corpse decays or whose lifespan ends takes every paid entry with
  it, and a sale whose refund overflows stops and loses the entries left. Target: `TrainQueue::take_paid` and
  `Production::leave`, which loops over its slice, declared by
  `d.callback::<LeaveCallbacks>(Capability::Production, Production::leave)`; `start_sales` calls `take_paid` and
  `gain`. Test: a player of 100 queues two trains of 30 on a producer whose death despawns: 40; the producer dies:
  40 while the corpse stays; in the tick its decay removes it: 100. With a death that stays: 40, and both entries
  wait. Two producers of one player that decay in one tick with entries of 30 and 20: 50 back, from one call of the
  callback. A player of `i64::MAX - 10` whose producer goes with one entry of 30: `i64::MAX`. A sale at
  `i64::MAX - 10` with one entry of 30: an empty queue and `i64::MAX` as the sale starts.
- [ ] `capabilities/interaction/src/entering.rs:113-116`, `containers.rs:619-629`. **Bug.** Both write `Owner` and
  `Team` in place, so entries a player paid stay in a building it left, and the next holder's cancel is refunded them.
  Target: `UnitsWorld::change_side`, which runs the callbacks on a batch of one. Test: player 0's rider takes a free
  producer and player 0 queues a train of 30 from 100: 70; the rider leaves: player 0 holds 100 and the queue is
  empty; player 1's rider enters and cancels place 0: player 1's amount is unchanged.
- [ ] `capabilities/production/src/sales.rs:137-141`, `kept_spawns.rs:63-81`. **Bug.** `follow_deaths` alone runs
  `KeptSpawns::fall`, so a sold building's spawns stay, each a `SpawnOf` of a unit that is gone, against production.md,
  *A building may keep spawns*. Target: `Production::leave` with `Leaving::Match`. Test: a type with `spawns` of
  count 2 and a `sell`: in the tick its sale ends the building is gone and both spawns' life is 0; the next tick's
  deaths hold both.
- [ ] `capabilities/production/src/kept_spawns.rs:77-79`, `trains.rs:490-507`. **(suspected)** A kept spawn and a unit
  made at a place are followed by `Deaths` and `Added<Dead>` alone, so one that goes with no death, as at a lifespan's
  end, would never come back nor free its place; no type with both is known. First the test: a kept spawn with a
  lifespan of 5 ticks: in the tick it ends, its spawner's first return is that tick plus `replace`; a unit made at
  place 0 with a lifespan: `HeldPlaces::holder(0)` is `None` after it ends. Target: `Production::leave` calls
  `KeptSpawns::lost` and `MadeAt::release`.
- [ ] `docs/design/04-capabilities/production.md`, `docs/design/02-engine-core.md`. The design states no rule for a
  queue's money at a death or an owner change, and none for a removal's callbacks. Target: the first two bullets of
  DECISIONS; the sale's decision says its queue's refund is a gain. Test: the citations test of `rules` passes.

## Batch 29: Timelines and sync

Area: Networking. Removes: R10, R11.

Files: `network/net-timeline/src/{timeline,timeline_setup,network_timeline}.rs`, `network/net-sync/src/*`,
`network/net-interpolation/src/{interpolation_timeline,interpolation_timeline_plugin,interpolation_setup,interpolation_state}`,
`network/net-replication/src/hello_plugin/mod.rs:25,56-59`, `network/net/src/sim_client/mod.rs:805-815`,
`docs/design/11-net-stack/time.md`
Needs: nothing
- [ ] `network/net-sync/src/remote_timeline.rs:114-127,192-200,221-239`. **Bug** (estimate traced; the effect on a
  match not run). The estimate advances by real time and is corrected by an EMA alone (gain 1/10 to 1/50), so it
  follows a standing or jumped server with a lag of 9 to 49 sample intervals: a paused local match (every console
  match starts paused) leaves the client's estimate 0.9 s ahead at 100 Hz, read at the unpause as a step forward and
  then repeated backward resyncs. Target: `RemoteTimelineSetup.step`, `RemoteCorrection`, the threshold `max(step, 4 ×
  jitter)`. Tests: a remote held still for 20 samples stays within the threshold; a jump of 30 ticks is one `Stepped`;
  samples that scatter by three times the jitter step nothing.
- [ ] `network/net-interpolation/src/interpolation_timeline/mod.rs:47-55`. **Bug** (latent: no production code
  registers a delayed rule). The objective trails the server's present by `delay + margin` with no latency term, but
  the newest data is `RTT/2` older: at 30 Hz and 2 ms of jitter the buffer runs dry for part of each interval past an
  RTT of 96 ms and for all of it past 163 ms. Target: `RemoteTimeline::newest_data`. Test: the objective at RTT 0, 100
  and 200 ms; a history sampled through a link with latency always finds a successor.
- [ ] `network/net-replication/src/hello_plugin/mod.rs:25,56-59`,
  `network/net-interpolation/src/interpolation_setup.rs:49-52`, `interpolation_state.rs:18`,
  `network/net-interpolation/src/interpolation_timeline/mod.rs:104`. **Bug** (latent). The server's timer defaults to
  zero, sent as the interval; the client reads zero as an interval, as "no hello yet" and as "link reset", and the
  delay becomes 5 ms where updates arrive a tick or a frame apart. Target: `remote_send_interval: Option<Duration>`,
  `InterpolationSetup::delay` with `max(send_interval, one tick)`. Tests: `receive_sender_hello` at the default; no
  sync before the hello.
- [ ] `network/net-interpolation/src/interpolation_timeline_plugin.rs:68-134` against
  `network/net-sync/src/local_timeline_sync_plugin.rs:119-123`. The interpolation sync has no pause guard though its
  advance stops, so a paused timeline takes resyncs; it reads `Time<Real>` where time.md, "One clock per app" names
  `Clock`. Target: the run condition on `SyncSystems::Sync`; `Clock`. Test: both sync systems skipped while paused.
- [ ] `network/net-sync/src/local_timeline_sync_plugin.rs:62-80`. `Time<Virtual>`'s speed has two writers told apart by
  float equality (`ComposedSpeed`): an app that sets the speed the sync last wrote loses its write. Target: the sync
  is the one writer.
- [ ] `network/net-timeline/src/timeline.rs:14-18`, `network_timeline.rs:15-59`,
  `network/net-sync/src/timeline_sync.rs:22-113`, `sync_sample.rs`, `remote_timeline.rs:50-52`,
  `network/net-interpolation/src/interpolation_setup.rs:55-57`. `Timeline<T>`, `TimelineSetup`, `NetworkTimeline`,
  `TimelineSync` and `SyncSample` have no generic consumer (no bound names either trait); fields are reached through
  two `Deref` levels, and six trait methods exist so two default methods reach three fields both implementors declare
  alike. Target: `SyncController`, concrete `RemoteTimeline`, `InterpolationTimeline`, `LocalTimelineSync`.
- [ ] `network/net-sync/src/sync_setup.rs:13-37,43`, `network/net-interpolation/src/interpolation_setup.rs:37-50`.
  Public fields with rules nobody checks: a `speedup_factor` at or under 0.5 panics in
  `Time<Virtual>::set_relative_speed` frames later, a negative or NaN ratio in `Duration::mul_f32`; a field and a
  method both named `jitter_margin` in different units; two routes to one value. Target: `SyncSetup::new`,
  `SyncMargins`, `InterpolationSetup::new`. Tests: each refused value panics at the constructor.
- [ ] `network/net-sync/src/link_estimator.rs:76-85`: three arms where the first is what the last computes. Target: `if
  interval.is_zero() { ZERO } else { overrun % interval }`.
- [ ] `network/net-sync/src/local_timeline_sync/tests.rs`: the four-field `SyncSample` literal ten times (it goes with
  the type). No test runs `sync_timelines` or `sync_timeline` as a system: the pause skip, a frame without a packet,
  the reset on a topology change, the interpolation slew and resync. `RttEstimatorEwma`: no lasting rise through the
  clamp, no fall. Target: those cases, on the concrete types.
- [ ] `network/net-interpolation/src/interpolation_setup.rs:29`. The default ratio is 1.2: with one update lost the
  neighbours are two intervals apart, and the buffer is dry for 0.8 of an interval. Target: 2.0 (the decision *The
  interpolation delay is two send intervals*). Test: with every other update dropped, a history sampled at the
  objective finds a successor at each frame.
- [ ] `docs/design/11-net-stack/time.md`: add the decisions *The remote estimate steps past a threshold and slews
  inside it*, *The interpolation objective is anchored to the newest data* and *The interpolation delay is two send
  intervals* of this proposal.

## Batch 30: Identity before content in weapons and buttons

Area: The importer's conversion. Removes: R4, R2, R7, R9.

Files: `apps/import/src/zero_hour/combat_import/mod.rs`, `apps/import/src/zero_hour/combat_import/imported_weapon.rs`,
`apps/import/src/zero_hour/combat_import/converted_weapon.rs`, `apps/import/src/zero_hour/combat_import/tests.rs`,
`apps/import/src/zero_hour/combat_import/weapon_gate/mod.rs`, `apps/import/src/zero_hour/effects_import/mod.rs`,
`apps/import/src/zero_hour/production_import/mod.rs`, `apps/import/src/zero_hour/production_import/button_plan.rs`,
`apps/import/src/zero_hour/production_import/tests.rs`, `apps/import/src/zero_hour/import_names.rs`,
`docs/design/09-zero-hour.md`
Needs: nothing
It ends three cases where what a thing is called was decided before what it holds; apart from the first batch.
- [ ] `apps/import/src/zero_hour/combat_import/mod.rs:303-336`. **Bug.** An action's id is its weapon and gate,
  and its `prefers` comes from the holder's weapon set, so a second holder of the weapon with another
  `PreferredAgainst` differs and the import stops with `WeaponName`, the error of names that differ in case.
  Target: `WeaponKey`; the insert asserts an equal value. Test: `Gunship` and `Tank` both hold `Cannon`, the
  first with `PreferredAgainst = PRIMARY INFANTRY`: the import is `Ok` with `weapon_cannon_vs_i`, whose `prefers`
  is the filter of `infantry`, and `weapon_cannon`, of none; two holders of one preference share one action.
- [ ] `apps/import/src/zero_hour/effects_import/mod.rs:352-356`,
  `apps/import/src/zero_hour/combat_import/mod.rs:431-442`. **Bug.** Weapons of one `ProjectileObject` and equal
  flight share one unit type, and `action_looks` writes that type's `end` and `trail` once for each weapon, so
  the last weapon by name wins and one with no detonation effect clears another's. That an install holds such a
  pair is assumed. Target: `FiredProjectile::alike` with `ProjectileFx`. Test: `GunA` and `GunB` fire `Shell`
  with equal flight, `GunA` with `ProjectileDetonationFX = FX_A`, `GunB` with none: two types, `shell_guna` with
  `end` of `fx_a` and `shell_gunb` with none; with equal effects, the one type `shell`.
- [ ] `apps/import/src/zero_hour/combat_import/mod.rs:35`,
  `apps/import/src/zero_hour/combat_import/imported_weapon.rs:14-22`. The parent imports its child's
  `ImportedWeapon` and the child nine items of the parent. Target: `converted_weapon.rs` below both.
- [ ] `apps/import/src/zero_hour/production_import/mod.rs:404`, `:411`, `:418`, `:422-427`, `:378`. **Bug.**
  `button` declares the made type and its prerequisites, which also queues them as producers, and inserts the
  action's text, before the `LongName` checks that drop it; a dropped button so leaves unit types, their looks'
  models and a text with no action. `ImportedType::of` runs twice for the made type. Target: `ButtonPlan`, then
  `ProductionNames::admit`. Test: a `UnitBuild` button of an object with a name of 60 bytes, so `train_` and the
  name pass 64, and a prerequisite no other button names: one `Button` loss of `LongName`, neither object a unit
  type, and no text `action-train-…`.
- [ ] `apps/import/src/zero_hour/production_import/mod.rs:171-177`. The walk learns a button's action by the
  length of its producer's commands before and after the call. Target: `ButtonMade`. Test: a set that holds one
  button twice gives its action the first time and `None` the second.
- [ ] `docs/design/09-zero-hour.md`. *The import converts what the choice and the answer read* says nothing of
  two holders. Target: the decision *A weapon action's id holds all that decides it*.

## Batch 31: A fault of one object is a drop cause

Area: The importer's conversion. Removes: R1, R2, R6, R8.

Files: `apps/import/src/zero_hour/model_writer.rs`, `apps/import/src/zero_hour/error.rs`,
`apps/import/src/zero_hour/bone_drop_cause.rs`, `apps/import/src/zero_hour/import_loss.rs`,
`apps/import/src/zero_hour/tests.rs`, `apps/import/src/zero_hour/wreck_import/mod.rs`,
`apps/import/src/zero_hour/road_decals/mod.rs`, `apps/import/src/zero_hour/road_decals/tests.rs`,
`docs/design/09-zero-hour.md`
Needs: nothing
It keeps one bad object of a mod from stopping the import, and comes first with the pin the later batches rest on.
- [ ] `apps/import/src/zero_hour/tests.rs:218-233`. The test imports the fixture twice on one machine; nothing
  pins the bytes across OSes or a `libm` release. Target: the decision *The fixture import's fingerprint is
  pinned*. Test: after the two imports, `PinnedFile` (`base/store/src/pinned_file.rs`) at
  `apps/import/src/zero_hour/fixture.fingerprint` holds the fingerprints of `game` and of the rules package.
- [ ] `apps/import/src/zero_hour/model_writer.rs:280`, `:515`, `:233-247`. **Bug.** `units` catches
  `ZeroHourError::StateNumber` for an object's own draws, and `variation_look` lets it pass with `?`, so a stride,
  speed or rise of one build variation that no `Num` holds (`:551`, `:672`, `:709`) ends the import with an error
  that names no object. Target: `UnitDraws`; `variation_look` takes the parent's look on `Dropped`, as on
  `NoModel`. Test: an object of two variations, the second with a state whose stride no `Num` holds: the import is
  `Ok`, the second variation's draws equal the parent's, and the losses hold one `States` of that variation's
  name, `StateDropCause::Number` and its state count; the same for an object's own state, the first test of
  `Number`.
- [ ] `apps/import/src/zero_hour/model_writer.rs:270`, `:455`, `:819-827`, `:1123-1142`. **Bug.** A pivot or a
  barrel times its object's `Scale` past `UnitOffset`'s bound raises `ModelError::Bound`, which `units` passes
  on. Target: `bones` and `carried_models` return the inner `BoneDropCause`; the object keeps its look, and its
  bones or carried models are dropped as `ImportLoss::Bones`. Test: an object whose turret bone, times its
  `Scale`, passes `UnitOffset`'s bound: the import is `Ok`, the type has a look and no bones, the losses hold
  `Bones` of its name and `Bound`.
- [ ] `apps/import/src/zero_hour/wreck_import/mod.rs:92-130`, `apps/import/src/zero_hour/error.rs:137`, `:222`.
  `Wreck { name }` and `StateNumber` are variants of the public error that exist to be caught and turned into a
  drop, and `written` and `converted` pass through six functions as `&mut` parameters. Target: `throw` and what
  it calls return the inner `EffectDropCause`; both variants are deleted; the two values are fields. Test: the
  case of a wreck's number keeps its expected loss, `Effect` of the object's name and `Number`.
- [ ] `apps/import/src/zero_hour/model_writer.rs:568`, `:603`. The default state's `look_models` is built twice,
  once to test for a model and once among the kept states. Target: built once in `unit_draws`. No new test.
- [ ] `apps/import/src/zero_hour/road_decals/mod.rs:49`, `:100-110`. **(suspected)** `MOST_REPEATS` bounds each
  axis of a triangle's span, and the loop runs their product, up to 2³² clips for a road type of a tiny
  `RoadWidth` and a large `RoadWidthInTexture`. First step, the test: a triangle whose texture spans 301 by 301
  repeats is accepted today and clips 90,601 times. Target: `(span.x + 1.0) * (span.y + 1.0) <= MOST_REPEATS`.
  Test: 256 by 256 repeats give `Ok` and 65,536 fans; 301 by 301 give `Err(RoadDropCause::Repeats)`.
- [ ] `docs/design/09-zero-hour.md`. *A fault of one object drops its part* lists no bone. Target: a bone times
  its object's scale joins its examples.

## Batch 32: Action data that says what it means

Area: Actions and value types. Removes: R3, R4, R8.

Files: `capabilities/core/actions/src/action_keys.rs`, `capabilities/core/actions/src/action_data/mod.rs`,
`capabilities/core/actions/src/action_data/tests.rs`, `capabilities/core/actions/src/action_parts.rs`,
`capabilities/core/actions/src/pipeline_field.rs`, `capabilities/core/actions/src/kind_takes.rs`,
`capabilities/core/actions/src/error.rs`, `capabilities/core/actions/src/slot_kinds.rs`,
`capabilities/core/actions/src/action_ranks.rs`, `capabilities/combat/src/attack_data.rs`, the three kinds' data of
`capabilities/production/src/`, the four files of `capabilities/stats/src/` that name the keys, the five avatar files
under `source/packages/test/moba/heroes/`, `test/test-packages/tests/mode_package/action.rs`
Needs: nothing
A package's author is told what is wrong; apart from the state, so it stands alone.
- [ ] `capabilities/core/actions/src/action_data.rs:131-134`, `capabilities/core/actions/src/action_parts.rs:39-44`.
  **Bug.** `passive_while_ready = true` with no `passive_modifier` loads and does nothing: the flag is read only inside
  the modifier's `map`, and no rule checks the pair. Target: `ActionPassiveData`, `PipelineField::Passive`; the kinds
  that took `PassiveModifier` take `Passive`; the reference is generated again. Test: in
  `test/test-packages/tests/mode_package/action.rs`, `passive = { while_ready = true }` fails its read with the missing
  field `modifier`, `passive_while_ready = true` with the unknown field, and `passive = { modifier = "m", while_ready =
  true }` loads `Passive { while_ready: true, .. }`.
- [ ] `capabilities/core/actions/src/error.rs:38-40`, `capabilities/core/actions/src/action_parts.rs:63-66`. **Bug.** A
  delivery whose unit type has no aim reports "lacks the projectile section" whatever its form; areas fill the aims for
  their own types (`capabilities/areas/src/area_books.rs:21-27`). Target: `ActionProblem::NoDeliveryAim`; the doc of
  `ActionNames` speaks of delivery types. Test: same file, an action whose area delivery names a type with no `[area]`
  gives `NoDeliveryAim { unit_type, capability: Capability::Areas }`, and its text names that capability.
- [ ] `capabilities/core/actions/src/action_data.rs:82-280,812-936`. One file of 936 lines holds seven types and a test
  mod of 125. Target: the three files LAYOUT gives for them. Test: none, a move.
- [ ] `capabilities/core/actions/src/slot_kinds.rs:68-71`, `capabilities/core/actions/src/action_ranks.rs:90-93`.
  `slotted_ranks` gives `BTreeMap<&str, u8>` from `DeclaredName` keys, and its one caller parses each back with an
  `expect`. Target: it gives `BTreeMap<&'u DeclaredName, u8>` and the caller clones the name. Test: none, the load's
  tests cover it.

## Batch 33: A hold joins by its own operation

Area: Stats, items and abilities. Removes: R4, R2, R8.

Files: `capabilities/stats/src/{modifiers/mod.rs,modifiers/tests.rs,carried_mut.rs,grants.rs,grant_pass.rs,held_pass.rs}`,
`capabilities/capabilities/tests/{stats/mod.rs,items.rs}`
Needs: nothing
Stops an aura, an area or a second item from re-applying a modifier a unit holds; first, as the other batches build on
`CarriedMut`.
- [ ] `capabilities/stats/src/held_pass.rs:213-245`. **Bug.** An entry whose instance exists but is not kept by
  `Hold::Held` goes to `carried.add`, a full application with the modifier's own `reapply` (`modifier_book.rs:361-365`,
  `modifiers/mod.rs:171-197`): a `stack` modifier a cast applied gains a stack each time its unit enters its source's
  aura, a `refresh` one has its shield refilled and its rank replaced. Target: `CarriedMut::join(entry.modifier,
  entry.source, Hold::Held)` for an instance that exists, after the test of one unseen source; `add` only for none.
  Test: in `capabilities/stats/src/modifiers/tests.rs`,
  `a_hold_and_a_timed_application_of_one_instance_keep_both_lifetimes`: an instance applied with `Reapply::Stack`, 1
  armor, until tick 6, joined by `Hold::Held` keeps 1 stack and returns `Touched { stats: true, clocks: false }`, a
  second join `Touched::default()`; one applied with `Reapply::Refresh` and a shield spent to 20 of 100 keeps 20. In
  `capabilities/capabilities/tests/stats/mod.rs`,
  `an_aura_holds_its_modifier_on_the_units_it_selects_within_its_radius`: a unit given the aura's `stack` modifier from
  the aura's source walks in and out of the radius twice and holds 1 stack throughout.
- [ ] `capabilities/stats/src/grant_pass.rs:94-100`. The `Join` arm builds an application at the instance's rank,
  reading its params, to change one bit. Target: `carried.join(modifier, from, hold)`; the helper `hold` of
  `modifiers/tests.rs:46-66` calls `Modifiers::join`.
- [ ] `capabilities/stats/src/grants.rs:209-221`, `action_passives.rs:90-110`. **Bug.** `ActionPassives::want` pushes a
  grant for each slot, and the pass takes them in turn. Two copies of an item whose action has a `passive_while_ready`
  passive, one on cooldown, push `[None, Some(1)]` or `[Some(1), None]`: the passive is released and applied anew, or
  applied and released, at every stage while the copies differ, so its interval never fires and its carrier refreshes
  each stage. Assumed: no rule of the item data refuses such an action; `items_rules.rs:78-87` refuses the `use` kind
  alone. Target: `UnitRun::push` folds by key; `GrantPass::run` debug-asserts a run's keys differ. Test: in `grants.rs`,
  pushes of one key `[Some(1), None]`, `[None, Some(2)]`, `[Some(1), Some(2)]`, `[None, None]` leave one grant of rank
  `Some(1)`, `Some(2)`, `Some(2)`, `None`. In `capabilities/capabilities/tests/items.rs`,
  `an_active_keeps_its_cooldown_across_a_swap_and_a_carried_item_holds_its_modifier_once`: an item with such an action
  carried in two slots, one used: the passive's instance keeps its interval's next tick over three ticks, and goes once
  both cool down.
- [ ] `docs/design/04-capabilities/stats.md:28`. The decision speaks of grants alone. Target: *The holds of an instance
  agree on its rank* says a held modifier joins as a grant does.

## Batch 34: Bounded map geometry

Area: The client's view. Removes: R6, R8.

Files: `apps/client/src/view/minimap/mod.rs`, `apps/client/src/view/minimap/tests.rs`,
`apps/client/src/view/minimap/bench.rs`, `apps/client/src/view/ground_heights.rs`
Needs: nothing
Ends two frames of unbounded length for the player who orbits the camera near the horizon; first, as both are bugs
and touch nothing else.
- [ ] `apps/client/src/view/minimap/mod.rs:269-272,519-524,604-628`. **Bug.** `cells_at` says "clamped" and does not
  clamp, and `line` steps a cell at a time to its end with no clip. A view corner's ray is level at the pitch `atan(tan
  30° / aspect)`, 18.0° at 16:9, inside the orbit's 10° to 89°; `1e-5` rad past it a line is 600,000 cells and at the
  least `f32` slope 10¹¹, a frozen client (estimated); a debug build overflows `i64`. Target: `Frame::clip` and `line`
  over grid cells; `cells_at` goes. Test: in `apps/client/src/view/minimap/tests.rs`, `clip` of a segment from the
  grid's centre to a point 10⁹ m east ends at the cell `[side - 1, side / 2]`; a segment wholly outside gives none;
  `line` between opposite corners of a grid of 64 writes exactly 64 cells; an outline with one corner 10⁹ m away draws
  the same texels as the same outline cut by hand at the edge.
- [ ] `apps/client/src/view/ground_heights.rs:148-228`. **Bug.** `hit` walks one cell a step until the ray reaches
  the map's lowest height, inside the grid or far past it: `8 / ε` cells for a ray `ε` rad below level at 24 m, about
  27,000 at the median each frame the cursor rests on the row nearest the horizon and 8 million once in 600
  (estimated). The callers are `apps/client/src/view/sounds/mod.rs:260` and the pointer's ray under the cursor,
  `apps/client/src/pointer/mod.rs:92`, which this fix covers with no change there. Target: `GroundHeights::hit` as
  DATA gives it, the bound asserted. Test: in the file's tests, on a grid of 8 by 8, a ray with `direction.y = -1e-7`
  returns a point whose height is the nearest sample's and visits at most 20 cells; a ray that starts 1,000 m outside
  and crosses the grid hits where a march of 1 mm steps does, within 2 mm; a ray that never enters the box hits the
  plane of its strip in closed form.
- [ ] `apps/client/src/view/minimap/bench.rs`, new. The minimap's `draw` has no measurement. Target: bench
  `client/minimap/draw`, a 256-cell minimap with 500 units and an outline that leaves the grid on two sides.

## Batch 35: Script state owns its values

Area: The script host and the declarations. Removes: R7, R5, R6, R4.

Files: `capabilities/core/script/src/scripts/state_value.rs`, `capabilities/core/script/src/scripts/state_decl/mod.rs`,
`capabilities/core/script/src/scripts/state_decl/state_field_decl.rs`,
`capabilities/core/script/src/scripts/state_decl/tests.rs`, `capabilities/core/script/src/scripts/script_value/mod.rs`,
`capabilities/core/script/src/scripts/view/mod.rs`, `capabilities/stats/src/modifier_handle.rs`,
`capabilities/core/units/src/units_call.rs`, `capabilities/core/units/src/units_column.rs`,
`docs/design/02-engine-core.md`
Needs: nothing
It makes what a snapshot and a client hold of script state the value its type states, for every game; it stands first
because the mode's and the workspace's batches build on the new `StateValue`.
- [ ] `capabilities/core/script/src/scripts/state_value.rs:20-33`. Six variants hold `Arc<str>` or `Arc<[T]>` inside a
  type that derives `Serialize` and `Deserialize` and that `UnitState<S>` carries into the snapshot and onto the wire,
  so a write copies the payload for each holder and a read shares nothing. Target: `StateValue` with `String` and `Vec`
  payloads; the defaults at `capabilities/core/script/src/scripts/state_decl/mod.rs:45-76` and each test's constructor
  that names `Arc::from` become a `String`, a `vec!` or `.into()`, and those already `.into()` stand. Test: no golden
  moves, as the serialized form is the same; `capabilities/core/script/src/scripts/state_decl/tests.rs:182,202` expect
  `StateValue::IntList(vec![1, 2])` and `StateValue::TextList(Vec::new())`.
- [ ] `capabilities/core/script/src/scripts/state_value.rs:20`. The derived `Clone` gives a `clone_from` that drops the
  held buffer and allocates another, which an owned payload would pay at every copy. Target: the hand-written `Clone` of
  `StateValue`. Test: in `capabilities/core/script/src/scripts/state_decl/tests.rs`, a
  `StateValue::Text(String::with_capacity(16))` takes `StateValue::Text("wave".into())` by `clone_from` and holds
  `"wave"` at the pointer its buffer had before; an `Int(1)` that takes a `Text("a")` equals `Text("a")`; a `TextList`
  of two takes a list of one and holds that one.
- [ ] `capabilities/stats/src/modifier_handle.rs:87-88`, `capabilities/core/units/src/units_call.rs:36`,
  `capabilities/core/units/src/units_column.rs:169-175`. Two places copy state at each call: a spare modifier handle by
  `clear` and `extend(state.cloned())`, and a unit's write by a clone of the written value for the view's row. Each is a
  count with `Arc` and an allocation for each text and list with owned values (estimated from the code, not measured).
  Target: a spare modifier handle copies by `clone_from` over the fields it holds, then truncates or extends;
  `UnitsColumn::write` takes `&StateValue` and copies into the row's value by `clone_from`, and `UnitsCall::commit`
  passes `&write.value` before it moves the write to the unit; the mode's working copies follow in the mode's batch.
  Test: none new, as no value changes; the scripted matches hold each.
- [ ] `capabilities/core/script/src/scripts/state_value.rs:52-90`,
  `capabilities/core/script/src/scripts/state_decl/mod.rs:107-118`. `of_kind` clones the script's value at
  `:59,:63,:76,:81,:89`: a list of n unit handles copies its array and boxes each handle twice, 2n allocations dropped
  at once (estimated), at every write of a target list. Target: `ScriptValue::as_engine`, and `of_kind`, `num`, `text`,
  `items` and the enum arm of `StateDecl::take` reading through `Dynamic::as_int`, `as_bool`, `read_lock::<T>`,
  `as_immutable_string_ref` and `as_array_ref`; no signature outside the crate changes. Test: the sweep at
  `capabilities/core/script/src/scripts/state_decl/tests.rs:151-175` holds every conversion; add to it that a list of
  two units gives `UnitList` of their two ids in order and leaves the script's list with its two items.
- [ ] `capabilities/core/script/src/scripts/state_decl/mod.rs:24,136`,
  `capabilities/core/script/src/scripts/view/mod.rs:76-84,104-120`. The view finds an enum's texts by `Arc::ptr_eq` on
  its members: each declaration read or built again adds an entry no line removes, and the entry keeps the old members
  alive. Target: `members: Box<[Box<str>]>` in `StateDecl`, and `View::member_text(&self, member: &str)` over
  `RefCell<BTreeMap<Box<str>, ScriptText>>`. Test: after `capabilities/core/script/src/scripts/state_decl/tests.rs:199`,
  a second `StateDecl::enumeration` of the same members, built apart, reads member 1 as a text for which `same` holds
  with the first declaration's; it does not hold today.
- [ ] `capabilities/core/script/src/scripts/state_decl/mod.rs:148-221`,
  `capabilities/core/script/src/scripts/state_decl/state_field_decl.rs:35-77`. Two types write `Serialize` and
  `Deserialize` by hand around a twin struct and carry their refusals as strings made in the reader. Target:
  `StateDeclError`, `TryFrom<DeclFields> for StateDecl`, `From<StateDecl> for DeclFields`, and the same pair for
  `StateFieldDecl` over `FieldDeclFields`, each derived with `try_from` and `into`. Test: the texts at
  `capabilities/core/script/src/scripts/state_decl/tests.rs:139,141` hold; add that `StateDecl::try_from` of the type
  `int` with `values` of one member is `Err(StateDeclError::ValuesOfType(StateType::Int))`, and of the type `enum` with
  no `values` is `Err(StateDeclError::EnumWithoutValues)`.
- [ ] `docs/design/02-engine-core.md:288`. After *Declared script state*, the design holds no decision on what a state
  value owns, and the doc comment at `capabilities/core/script/src/scripts/state_value.rs:17-19` states a sharing no
  copy on disk or on a client has. Target: the bullets *Script state owns its texts and lists* and *A state value copies
  into the buffer it replaces* as DECISIONS gives them, and the comment says the value is owned. Test: the `rules` test
  of citations passes.

## Batch 36: Serde without rc

Area: The workspace. Removes: R7.

Files: the 44 `Cargo.toml` files of the workspace that give serde the `rc` feature, `.notes/ISSUES.md`
Needs: Batch 18 (Server session state); Batch 35 (Script state owns its values)
Once no serialized type holds a shared pointer, the switch that would hide the next one goes; one batch, as Cargo
unifies the feature on for every crate while one manifest asks for it.
- [ ] `capabilities/core/script/Cargo.toml:37`, `session/host/Cargo.toml:58`, `network/net/Cargo.toml:98` and the 41
  other manifests that write `serde = { workspace = true, features = ["derive", "rc", "std"] }`. The review found
  two serialized holders of a shared pointer, `StateValue` with `StateDecl` and `SessionOffer`; with both changed,
  `rc` serializes nothing, and while it is on a new `Arc` in a serialized type compiles, writes its value once for
  each holder and reads back unshared. Target: `rc` removed from each of the 44; a type that then fails to compile
  holds a shared pointer and is changed, never the feature restored. Test: none of its own;
  *Rules the manifests keep* adds the rule that fails on a manifest that names the feature.
- [ ] `.notes/ISSUES.md`, Research, the item that begins "**Workspace.** 37 manifests outside
  `source/crates/network` enable serde's `rc` feature". Target: deleted with the item above.

## Batch 37: Rules the manifests keep

Area: The rules tests, the checks and the workspace. Removes: R4, R5, R8.

Files: `test/rules/src/workspace.rs`, `manifest.rs`, `manifests.rs`, `bans.rs`, `every_rule.rs`
Needs: Batch 36 (Serde without rc)
Each manifest and configuration file is read once, by one walk that misses none.
- [ ] `test/rules/src/workspace.rs:270-320`, `manifests.rs:321, 852`, `bans.rs:683, 803`. `source/Cargo.toml` and
  `source/clippy.toml` are each read twice and `.cargo/config.toml` by its rule; three constants state one bound.
  Target: `Workspace` as DATA has it, `FILE_LEN` the one bound; each rule takes `workspace.root()`,
  `cargo_config()`, `clippy()`. Test: the rules pass unchanged.
- [ ] `test/rules/src/bans.rs:760-764, 818`. **Bug.** `crate_clippy` looks under `source/crates/<dir>` only, so a
  `clippy.toml` in a check's directory, in a group directory, or a `.clippy.toml` anywhere replaces the workspace's
  bans for the crates below it and no rule sees it. Target: `ClippyFiles::own`; the rule asserts its keys equal the
  owned files, and `crate_clippy` goes. Test: `Workspace::read` over a sample tree in a `TestDir` with
  `checks/a/clippy.toml` and `crates/g/.clippy.toml` gives both keys.
- [ ] `test/rules/src/manifest.rs:95-99, 211-216`. **Bug.** `TargetDependencies` reads `dependencies` alone and
  refuses no field, so `[target.'cfg(unix)'.dev-dependencies]` parses and is dropped: the dev-dependency rule, the
  test build and the unused-dependency rule never see it. Target: `TargetDependencies` as DATA has it. Test: a
  manifest with `[target.'cfg(unix)'.dev-dependencies]\nproptest.workspace = true` lists `proptest` in
  `dev_dependencies()`; one with `[target.'cfg(unix)'.build-dependencies]` fails to parse.
- [ ] `test/rules/src/manifests.rs`, beside `a_version_is_the_workspaces_and_a_feature_its_users`. No rule keeps
  serde's `rc` feature out once it is removed; the rule lands with that removal, as it fails while any manifest
  still turns the feature on. Target: `no_manifest_turns_on_a_refused_feature` over each crate's
  dependencies and dev-dependencies, an entry of `RULES`. Test: a sample `serde = { workspace = true, features =
  ["derive", "rc"] }` gives `"x: serde rc"`, and without `rc` gives none.

## Batch 38: Rules that read syntax

Area: The rules tests, the checks and the workspace. Removes: R4, R8.

Files: `test/rules/src/errors.rs`, `bans.rs`, `world.rs`, `cycles.rs`, `re_exports.rs`, `named_crates.rs`,
`source_file.rs`, `file_findings.rs`, `manifests.rs`, `test_homes.rs`, `source/checks/zero-hour-check/src/lib.rs`
Needs: Batch 37 (Rules the manifests keep)
Each rule a rename, an alias or a name in another crate slips past reads the tokens the crate already holds.
- [ ] `test/rules/src/errors.rs:25-41, 119-134`. **Bug.** `writes_alone` sees an error only under the name `error`.
  Three lines write one alone under `problem`: `apps/client/src/view/unit_models/mod.rs:526, 572` and
  `source/checks/zero-hour-check/src/lib.rs:79`. Target: `ErrorBindings`; `unreported` tests each line with `error`
  and the names of the bindings whose `lines` hold it; the three lines write `ErrorReport::of(&problem)`, and a
  binding that is no error and is written takes an entry of `ALONE` with its reason. Test: samples `Err(problem) =>
  error!(%problem, "x")` and `.map_err(|cause| warn!(error = %cause, "x"))` each give one line;
  `Err(at) => at` gives none.
- [ ] `test/rules/src/bans.rs:216, 605`. **(suspected)** `misplaced_exemptions` returns early on a file without the
  word `clippy` and reads two groups, so `#[allow(warnings)]` would silence a ban unseen. First: put
  `#[allow(warnings)]` over a banned call in a crate that is no proxy and run `cargo xtask check`; if clippy stays
  quiet the gap is real, and the line is taken out. Target: `GROUPS` gains `warnings`, and the prefilter tests for
  `allow(` or `expect(`. Test: `"#![allow(warnings)]\nfn f() {}"` at a path that is no proxy's root gives one
  finding.
- [ ] `test/rules/src/bans.rs:1090-1113`. **(suspected)** The wall-clock rule matches `Instant::now` as path text, so
  `use std::time::Instant as Clock; Clock::now()` passes; no crate of the sim or the capabilities names either type
  today. First: that sample, which gives none. Target: `WALL_CLOCK` is `["Instant", "SystemTime", "UNIX_EPOCH",
  "Real", "Virtual"]`, each matched as a whole segment of any path, an import's included. Test: the sample gives
  `["Instant"]`; `Duration::from_secs(1)` gives none.
- [ ] `test/rules/src/world.rs:117-141`. A free function that takes the world first passes when any file of any
  crate holds its bare name as a value, a local variable included. Target: `named_as_value` runs over the files of
  the function's crate and of each crate whose manifest depends on it. Test: two sample crates with no dependency
  between them, `a` declaring `pub fn step(world: &World)` and `b` holding `[x, step]`: `a.rs:1 step` is found;
  with `b` depending on `a` it is not.
- [ ] `test/rules/src/world.rs:147-178, 232-265`. `refused_traits` and `foreign_crate_traits` read lines of raw
  text, so each rule exempts `world.rs` by its path and `pub unsafe trait` is not read. Target: both read
  `FileFindings::traits` and `crate_trait_names`; the two `own` exemptions go. Test: `pub unsafe trait
  UnitsWorldTest {}` is found at line 1; a trait named in a string or a comment is not.
- [ ] `test/rules/src/source_file.rs:292-300`, `workspace.rs:371-382`, `manifests.rs:94, 660-718, 895`,
  `test_homes.rs:10-16`. `names_crate` is a substring match that `"campfire_x::"` in a string satisfies, and
  `code_by_crate` concatenates a view of the whole workspace four times, estimated 60 MB in passing. Target:
  `NamedCrates` and `Workspace::named_by_crate`; `names_crate` and `code_by_crate` go. Test: `use a_b::C;
  let s = "c_d::E"; e_f::g();` names `a_b` and `e_f`, not `c_d`; `other::a_b::C` does not name `a_b`.
- [ ] `test/rules/src/cycles.rs:139-146`, `re_exports.rs:8-69`. The cycle rule counts an edge only through
  `crate::<module>`, so a sibling's item named by the root's re-export makes none; no file does so today. Target:
  `PubUse` keeps each leaf name; a rule `no_module_names_a_sibling_by_the_roots_re_export`: no production path of a
  file other than the root starts `crate::<leaf>` for a leaf the root re-exports from a module of its crate. Test:
  root `pub use crate::a::A;` and `b.rs` with `use crate::A;` gives `b.rs`; `use crate::a::A;` gives none.
- [ ] `test/rules/src/source_file.rs:230, 238`, `bans.rs:1077-1079`. `findings` and `analysis` each lex the file's
  text, and the float-ban rule reads each crate's `src/lib.rs` from disk though the sources hold it. Target:
  `findings` builds one `ParsedCode` and fills `analysis` from it; the float ban takes the root from
  `workspace.sources_of(krate)`.

## Batch 39: Distance in math

Area: The deterministic core and the test harness. Removes: R2, R4.

Files: `sim/math/src/distance.rs`, `sim/math/src/lib.rs`, `capabilities/core/values/src/{distance.rs, lib.rs}`,
`capabilities/core/script/src/scripts/`, `capabilities/core/actions/src/`, `capabilities/combat/src/lib.rs`,
`capabilities/production/src/`, `capabilities/core/units/src/units_api.rs`, `capabilities/vision/src/vision_api.rs`,
`apps/import/src/zero_hour/`
Needs: nothing
One length type below every crate that measures; it stands early because later batches here and elsewhere take it.
- [ ] `capabilities/core/values/src/distance.rs:8`. Three types hold "a number from 0": this one, `ScriptRadius` and,
  bounded, `Radius`; `math` and `geometry` sit below it and state the rule in `debug_assert!`s. Target: `Distance` as
  DATA gives it, in `campfire_math`; the file and its two lines of `values/src/lib.rs:17`, `:68` are deleted; each of
  the 11 other files that name `campfire_values::Distance` imports `campfire_math::Distance`. Test:
  `a_distance_is_from_0` moves with it unchanged: `read(-1)` gives "a distance is a number from 0" and
  `read(1 << 40)` gives "1099511627776 is past what a number holds"; one case added,
  `Num::from(Distance::new(Num::EPSILON).unwrap())` is `Num::EPSILON`.
- [ ] `capabilities/core/script/src/scripts/script_radius.rs:12`. `ScriptRadius` is a second non-negative `Num`.
  Target: `impl ScriptArg for Distance` in `distance_arg.rs`, `take` and `take_int` as today's; the 12 lines of
  `view_api.rs`, `units_api.rs` and `vision_api.rs` name `Distance`; `lib.rs:69` loses the export. Test: the script
  API's reference is written again with no change; the existing refusal case of a negative radius still gives
  `ApiError::NegativeRadius`.

## Batch 40: Checked draws and lengths

Area: The deterministic core and the test harness. Removes: R1, R2, R6.

Files: `sim/math/src/{rng/, num/mod.rs, vec3/mod.rs, tick_rate/mod.rs, direction/mod.rs}`, `sim/geometry/src/`,
`sim/sim/src/{stable_id/mod.rs, due_index/mod.rs, match_rate/mod.rs}`, `sim/sim/tests/golden.rs`,
`test/measure/src/run_cost.rs`, `capabilities/core/units/src/variation.rs`, each caller of the changed signatures
Needs: Batch 39 (Distance in math)
What a release build drops becomes a type or a check in every build, for whoever ships a package with a bad number.
- [ ] `sim/math/src/rng/mod.rs:72`, `:105`; `sim/math/src/rng/split_mix64.rs:28`. **Bug.** `below` holds
  `bound != 0` by `debug_assert!`; a release build returns 0 for a bound of 0, and `pick(0)` an index into nothing.
  `Variation::draw` at `capabilities/core/units/src/variation.rs:43` passes a list's length. Target: the signatures
  of *Draws with a bound*; `Variation::draw` takes `NonZeroU64::new(count)?`, its doc's "none for a type of no
  variations"; the script API's `pick` builds its `NonZeroUsize` where it already refuses an empty list; each literal
  bound of the callers in `sim/geometry/src/kernel_scene.rs`, `sim/sim/src/state_registry/internals.rs`,
  `network/net-bytes`, `network/net-stack`, `network/net-emulator` and `apps/client/src/view/` is a named `const`.
  Test: `Variation::draw` of a type with an empty list is `None`; the draws of the golden in `sim/sim/tests/golden.rs`
  keep their digest.
- [ ] `sim/math/src/rng/mod.rs:94` to `:98`. `chance_ratio` has no caller but `rng/bench.rs:86` and
  `sim/sim/tests/golden.rs:153`. Target: deleted with both; the golden's digest moves and the commit says so.
- [ ] `sim/geometry/src/metric/mod.rs:61`, `:72`; `placed/mod.rs:33`; `volume/mod.rs:18`, `:39`, `:48`;
  `body_box/mod.rs:125`; `shape.rs:31`. A range, reach, height and growth are `Num`s with `debug_assert!(.. >= 0)`;
  a release build computes with the negative number. Target: the signatures of *Lengths of geometry*, the asserts
  deleted, `impl From<Radius> for Distance`; a caller passes the `Distance` it holds, and one that holds a computed
  `Num` converts as *A negative range reaches nothing* says. Test: `Metric::order` with `Distance::ZERO` between two
  touching circles is `Equal`; `Volume::new(base, Distance::ZERO).reaches(point, Distance::ZERO)` holds for a point of
  the base and not for one a bit above.
- [ ] `sim/geometry/src/cell_levels/mod.rs:38` to `:46`. The level is found by a loop whose only bound is the shift's
  overflow, and `reach.to_bits() * 2` aborts a release for a reach past 2⁶² bits. Target: the closed form of DATA,
  in `u128`, no loop and no assert. Test: for `base = MIN_BASE`, reaches of `−1`, `0`, `2²⁰`, `2²⁰ + 1`, `2²¹` bits
  give levels 0, 0, 0, 1, 1; `Num::MAX` gives 43; a sweep of 0 to 2³⁰ by 2¹⁷ + 1 equals the loop kept in the test.
- [ ] `sim/math/src/vec3/mod.rs:214`; `tick_rate/mod.rs:73`; `direction/mod.rs:35`; `num/mod.rs:124` to `:137`;
  `sim/geometry/src/cell_key.rs:22` to `:24`; `sim/sim/src/due_index/mod.rs:90`; `test/measure/src/run_cost.rs:19`.
  Seven contracts of public functions are `debug_assert!`s: in a release a negative step moves a unit away, `MIN.abs()`
  is negative, a row past its bits writes its neighbour's, and a placeholder entity grows `places` to about 2³²
  entries. Target: `assert!` in each, compound ones split; `Num::abs` matches on `i64::checked_abs` and panics on
  `None`, and `Num::checked_abs`, which has no caller, is deleted; `RunCost::of` takes `NonZeroU64`. Test: one
  `#[should_panic]` each with the assert's text for the step, the tick count, `MIN.abs()`, the row and the
  placeholder.
- [ ] `sim/sim/src/stable_id/mod.rs:69` to `:76`. **(suspected)** A second entity with a held `StableId` replaces the
  first in `EntityIndex`, and only a `debug_assert!` says so; `From<StableNumber>` at `:40` makes an id from a plain
  number. Whether a restore, a script or a replicated spawn can repeat an id is not established. First the test: two
  spawns with one id panic with "is already in use". Target: `assert!`.
- [ ] `sim/sim/src/match_rate/mod.rs:54` to `:68`, with `base/common/src/tick.rs` outside these crates.
  **(suspected)** `window` and `cut` return `Ticks::new(u64::MAX)`, a value `Ticks`' own `Deserialize` refuses past
  `LIMIT`, 2⁶², and `Tick::after` aborts on; `Tick::new` and `Ticks::new` take any `u64`. Whether a state type keeps
  such a value is not established. First the test: `MatchRate::window(u64::MAX)` and `cut(u64::MAX)`, encoded,
  decode again. Target: both return `Ticks::LIMIT`; the docs of `Tick::new` and `Ticks::new` name the two bounds, a
  stored value at most `LIMIT` and a sum of two at most `2 · LIMIT`.

## Batch 41: Script facts follow the script

Area: The script host and the declarations. Removes: R8, R4, R9.

Files: `capabilities/core/script/src/scripts/script_facts.rs` as
`capabilities/core/script/src/scripts/script_facts/mod.rs`,
`capabilities/core/script/src/scripts/script_facts/function_scopes.rs`,
`capabilities/core/script/src/scripts/script_facts/walk.rs`, `capabilities/capabilities/tests/scripts/script_facts.rs`
Needs: nothing
It makes the first problem a package load reports the same on every machine, for package authors; it stands second as
the partition's bug.
- [ ] `capabilities/core/script/src/scripts/script_facts.rs:154-244`. **Bug.** The lists documented at `:38,:40,:46` as
  "in the script's order" and `ctx_misuse`, "the first use" at `:55`, are filled in the order `AST::walk` visits the
  functions, which is the order of a hash map whose hasher depends on the target's AES feature; the load check reports
  the first entry of each, so one package names a different first problem on two machines. Every test keeps its facts in
  one function, so none sees it. Target: `ScriptFacts::of` reads each node into the part of `FunctionScopes::place` and
  appends the parts in order by `ScriptFacts::append`; the field docs say "each function's together, the functions by
  where their bodies start". Test: a script of the functions `h`, `g`, `f`, `e`, `d`, `c`, `b`, `a` in that order, each
  `fn x(ctx) { ctx.params.x; }` with its own name, gives `facts.params` equal to `["h", "g", "f", "e", "d", "c", "b",
  "a"]`; a script whose first function is `fn h(ctx) { let ctx = 1; }` and whose seven later ones are `fn x(ctx) { let
  kept = ctx; }` gives `ctx_misuse == Some(CtxMisuse::Bound)`.
- [ ] `capabilities/core/script/src/scripts/script_facts.rs:752-762`. **(suspected).** `Scopes::place` takes the first
  function, in the table's order, whose span holds a statement. The body of an expression closure has a span with no
  end, so no statement is ever inside it, and the body of a block closure lies inside its enclosing function's span:
  either way the statement is read with the enclosing hook's parameters, and a closure parameter named as a hook's is
  checked as that hook's names. First step, the test: `fn on_timer(ctx, name, data) { let a = |name| name == "wave"; let
  b = |name| { name == "dusk" }; }` gives `facts.compared == []`; today it is expected to hold `compared("name",
  TimerId::NAMES, "wave")`. Target: `FunctionScopes::place` as DATA gives it. Test: the case above, and the same hook
  with `if name == "wave" {}` after the two closures gives exactly that one compared name.
- [ ] `capabilities/core/script/src/scripts/script_facts.rs:1-816`. One file holds the facts and their records, the
  expression walk with its four private types, and the scopes: three responsibilities in 816 lines. Target: the three
  files of LAYOUT, each item moved whole. Test: none, a move.

## Batch 42: Gates and bounds

Area: Actions and value types. Removes: R1, R2, R6, R9.

Files: `capabilities/projectiles/src/projectile.rs`, `capabilities/core/actions/src/effect_list_book.rs`,
`capabilities/core/actions/src/checked_action.rs`, `capabilities/core/actions/src/action_slots/mod.rs`,
`capabilities/core/actions/src/action_slots/slots_mut.rs`, `capabilities/items/src/inventory.rs`,
`apps/client/src/orders/mod.rs`, `apps/client/src/inventory_bar.rs`, `capabilities/core/values/src/track_id.rs`,
`capabilities/core/values/src/relations.rs`, `capabilities/core/values/src/item_id.rs`
Needs: nothing
What a snapshot or a caller can hand the partition is refused where it enters, for a server that restores a match.
- [ ] `capabilities/projectiles/src/projectile.rs:261-266`. **Bug.** The restore check of `Payload::Action` binds
  `launch` to `..`, where an area's asks `has_launch` (`capabilities/areas/src/area.rs:99-103`); a snapshot's projectile
  of a launch past the book restores and panics at `capabilities/core/actions/src/effect_list_book.rs:177` on its first
  hit. Target: the check adds `launch.is_none_or(|launch| lists.has_launch(launch))`, with `EffectListBook` read as the
  area reads it; `of` takes the launch by `.get(…).expect("a launch the restore checked")`. Test: in
  `capabilities/capabilities/tests/projectiles/mod.rs`, `a_projectile_carries_the_launch_its_delivery_belongs_to`, a
  projectile of `LaunchId::nth(n)`, `n` the count of the book's launches, fails `check` and one of `None` passes.
- [ ] `capabilities/core/actions/src/action_slots/mod.rs:316-319`. **(suspected)** `first_of` gives 256 for a kind after
  the last slot of a unit of 256 slots and panics on `u8::try_from`; a caller that asks for a kind the full unit holds
  no slot of was not found. First the test: `ActionSlots::new` of 256 slots of kind 0, then
  `first_of(SlotKind::new(1))`. Target: `first_of -> Option<u8>`, `None` there, `Some(0)` for kind 0; the callers
  (`capabilities/items/src/inventory.rs:197,224,267`, `apps/client/src/orders/mod.rs:151`,
  `apps/client/src/inventory_bar.rs:113`) return or draw nothing on `None`.
- [ ] `capabilities/core/actions/src/action_slots/mod.rs:247-312,383`. `new`, `with_empty`, `with_granted` and `grant`
  check no limit; past it `indexed()` drops slots silently and `slots_added` panics. Target: the asserts of
  `ActionSlots::new` and `insert`. Test: a `with_granted` of one action onto 256 slots panics with the limit's message;
  onto 255 it holds 256 and `indexed().count() == 256`.
- [ ] `capabilities/core/actions/src/action_slots/mod.rs:22-24,361-407`. `SlotsMut` ties `action_slots` to its three
  children in a cycle. Target: `SlotsMut` in a file of its own, as LAYOUT gives it, with `insert`, `granted`,
  `set_action`, `swap` as `pub(super)` on `ActionSlots`. Test: none, a move.
- [ ] `capabilities/core/actions/src/checked_action.rs:79-85`. The circle's arm walks back 2^-24 m a turn with no bound,
  one exact reach test a turn. Target: the box's bisection for both shapes, the `match` on the shape gone. Test: in
  `capabilities/capabilities/tests/abilities/reach.rs`, a caster of a circle of radius 1 and one of a box of half-extent
  1 at the origin, range 5, a point at `(30, 0, 0)`: each clamps to exactly `(6, 0, 0)`; no golden of the Zero Hour
  check moves.
- [ ] `capabilities/core/values/src/track_id.rs:7-9`. `TrackId` derives `Deserialize` over any `u8`, while `at` and
  `new` assert below 32 and `TrackSet` shifts by it. Target: the checked `Deserialize`. Test: 31 reads, 32 fails with "a
  track is below 32".
- [ ] `capabilities/core/values/src/relations.rs:71`. `set` guards `of != other` with `debug_assert_ne!`; a release
  build stores a pair the type's own `Deserialize` refuses. Target: `assert_ne!`. Test: `set` of a default pair removes
  it, and `between` of a team with itself is `Friendly` with no pair held.
- [ ] `capabilities/core/values/src/item_id.rs:34`, `capabilities/core/actions/src/effect_list_book.rs:274`. The raw
  constructor behind `internals` is `new` on six ids and `nth` on `ItemId` and `LaunchId`; `index` is `self.0 as usize`
  on the ids of `u8` and `u16`, where `usize::from` is lossless. Target: `new` on both, 14 call sites renamed;
  `usize::from(self.0)` in `ModifierId`, `ResourceId`, `TrackId`, `Tag`, `DamageKind`, `UnitType`, `Team` and
  `SlotKind`. Test: none, a rename.

## Batch 43: The pass owns the IO

Area: Networking. Removes: R7.

Files:
`network/net-packets/src/{datagram_io,endpoint_runtime,endpoint_core,emulated_wires,close_packet_session,fixtures/plain_host}`,
`network/net-socket/src/udp_io.rs`, `network/net-endpoint/src/{endpoint,packet_session_link,frame_wake}`,
`network/net-emulator/src/{emulated_network,emulated_direction,link_conditioner,wire_clock}`,
`network/net/src/udp_links.rs`, the endpoint tests and benches, `docs/design/11-net-stack/packet-session.md`
Needs: Batch 22 (Establishment)
This batch carries out packet-session.md, "The IO thread sends, planned". After *Establishment* (it adds
`EndpointCore::stop`).
- [ ] `network/net-packets/src/datagram_io.rs:27-52`, `network/net-socket/src/udp_io.rs:35-42,99,129-160,173`,
  `network/net-packets/src/emulated_wires.rs:23-27,77-81`. `DatagramIo` is `&self` and `Sync` for a value one thread
  drives: `UdpIo` holds `Mutex<Reads>`, `Mutex<Events>`, `Mutex<Vec<u8>>`, `EmulatedWires` a `Mutex<ByteArena>`, and
  the frame's send and the IO thread's send wait on `joined` across every `sendmsg` of a batch (160 items at 2–5 µs,
  0.3–0.8 ms, estimated). Target: `DatagramIo` with `&mut self` and `type Handle: IoHandle`; `Pass<Io>` owns the
  IO; `UdpIo` and `EmulatedWires` hold no mutex but `EmulatedWiresHandle.added`.
- [ ] `network/net-packets/src/endpoint_core/mod.rs:75-87,178,232,270-276` and readers `:281,317,650,668,684,727`;
  setters `network/net-endpoint/src/endpoint/mod.rs:101,220,252,262-263`,
  `network/net-packets/src/fixtures/plain_host.rs:67,110,143,150`. The core stores a clock eight call sites set; on
  the OS clock `hand_over` and `take_over` read it once a link under the lock. Target: every `EndpointCore` entry
  takes `now`; `EndpointTime` goes.
- [ ] `network/net-packets/src/endpoint_runtime/mod.rs:26,43,49-51,85-88,131-137`,
  `network/net-endpoint/src/endpoint/mod.rs:253`. `host_wake: OnceLock<Arc<Signal>>` is set on the line before its
  only reader starts, and read under a second lock a hold. Target: `EndpointRuntime::run(origin, pass, host_wake)`,
  `HoldRest.host_due`.
- [ ] `network/net-packets/src/endpoint_core/mod.rs:102-109,549-560,622-630`. `Peer` holds its carry as `carrier:
  Option<C>`, `carried: bool`, `mtu: usize`, builds `(Some, true, 0)` for a client, and is right only because both
  hosts read the news before the hand-overs. Target: `Carry<C>`, `Peer.mtu` from the pass, `News::Linked.mtu`.
- [ ] `network/net-endpoint/src/endpoint/mod.rs:53-57,244-262`. The driver is an `Option` filled at the first frame,
  and the pass's scratch sits beside it whichever thread runs the pass. Target: `Driver::{Frame(Pass),
  Thread(Worker)}`.
- [ ] `network/net-packets/src/endpoint_core/mod.rs:36-40,66-70,206-215,441-453`, `establish.rs:82-91`. The routing
  mode is stated three times; an establishment with a path check that hands over `route: None` makes a session no
  datagram finds. Target: `Routes`.
- [ ] `network/net-packets/src/fixtures/plain_host.rs:147-226` against
  `network/net-endpoint/src/endpoint/mod.rs:126-244`. The frame's steps are written twice and already differ (the
  engine hands a new server link over at once). Target: `Host<C>`, `EndpointRuntime::frame_start` / `frame_end`;
  `PlainHost` and `EndpointHost` implement `Host` and hold no step of their own.
- [ ] `network/net-endpoint/src/endpoint/mod.rs:206-244`,
  `network/net-packets/src/endpoint_runtime/mod.rs:97-109,153-161`. The frame thread sends: a `sendmsg` a peer on the
  frame (1.5–3 ms of a 16.7 ms tick at a thousand clients, the design's own figure), and `close` allocates a `Vec` a
  call. Target: `frame_end` and `close` seal into the core's `outbound` and wake; the pass sends.
- [ ] `network/net-emulator/src/emulated_network/mod.rs:34-39,89-98,194-200`, `emulated_direction.rs:51,75,87-109`. The
  wire's time is three fields guarded by an `assert_eq!`, and a `Duration` in the API against an `Instant` inside,
  four conversions in one file. Target: `WireClock`, `Instant` throughout.
- [ ] `network/net-emulator/src/link_conditioner.rs:15-48`, `emulated_direction.rs:19-21,60-70,96-119`. Both wrap a
  `LinkModelRun` and a `ReadyBuffer` and repeat admit-push-copy and pop-due. Target: `EmulatedDirection.queue:
  LinkConditioner<Bytes>`, `Admitted`.
- [ ] `network/net-endpoint/src/endpoint/tests.rs:452-468`. `a_stalled_app_keeps_its_link` sleeps 400 ms and passes
  only if two threads were each scheduled within 200 ms. Target: both endpoints on a driven clock stepped past the
  idle timeout; `a_real_clock_runs_the_pass_on_a_thread` keeps the OS clock's case.
- [ ] `network/net-packets/src/endpoint_core/tests.rs:35-130,362-393`,
  `network/net-packets/src/endpoint_runtime/tests.rs:103-130`, and `Bound` in net-endpoint's tests: five test
  establishments spell six methods to vary one. Target: one scripted establishment in
  `network/net-packets/src/fixtures` (what `unknown` establishes, what `poll` establishes, whether it checks paths,
  the read cost).
- [ ] `docs/design/11-net-stack/packet-session.md`: "The IO thread sends, planned" becomes the decisions *The pass
  owns the IO*, *The endpoint core takes `now`* and *The frame holds the pass until a thread takes it* of this
  proposal.

## Batch 44: Link and connection lifecycle

Area: Networking. Removes: R3, R4.

Files: `network/net-link/src/{server,link_state}.rs`,
`network/net-connection/src/{client_connection_plugin,server_connection_plugin,client,connection_state}`,
`network/net-endpoint/src/endpoint/mod.rs` (`EndpointHost::linked`), `network/net-core/src/peer_id.rs`, callers of
`Server`'s link list, `docs/design/11-net-stack/connection.md`
Needs: Batch 43 (The pass owns the IO)
After *The pass owns the IO* (`Host::linked`, `Host::moved`), for its PeerId item alone.
- [ ] `network/net-connection/src/client_connection_plugin/mod.rs:82-94` against
  `network/net-connection/src/server_connection_plugin/mod.rs:166-186`. **Bug.** `Disconnect` on a `ClientOf` waits
  for `Last` "so that the packets sent this frame leave first"; on a `Client` it unlinks at once and
  `Unlinked::on_insert` clears the queues, so a client's last payloads of the frame never leave. `Disconnecting` is a
  state no code gives a client. Target: `ConnectionPlugin`'s one `Disconnect` observer and one `Last` system for both
  sides. Test: a client sends and disconnects in one frame; the server receives the message.
- [ ] `network/net-connection/src/client_connection_plugin/mod.rs:35-50`,
  `network/net-connection/src/server_connection_plugin/mod.rs:58-92,115-143`, `client.rs:16-27`,
  `network/net-link/src/server.rs:38-49`. A `LinkOf`'s lifecycle is driven by two plugins, one named for the other
  side; the first state comes by a hook, a hook plus a system, and an observer that inserts the same value again; link
  markers exclude each other in `on_insert`, connection markers in `on_add`. Target: `ConnectionPlugin`,
  `ClientPlugin`, `ServerPlugin`; `exclusive<S>`; one observer a layer for the first state.
- [ ] `network/net-link/src/server.rs:29-35,75-127`. `Server` is the marker and the relationship target, so `LinkOf`
  implements `Relationship` by hand through `set_risky` and `collection_mut_risky`, a copy of Bevy's hook less one
  line. Target: `Server`, `Links`, derived `LinkOf`.
- [ ] `network/net-connection/src/server_connection_plugin/mod.rs:125-141`,
  `network/net-endpoint/src/endpoint/mod.rs:164-169`. (suspected) A server link is named `PeerId::Address` of the
  address it first came from, which a NAT rebinding makes untrue and a second client behind the same NAT can repeat:
  `Connected::on_add` overwrites the first's `peer_map` entry. Target: `PeerId::Session`, `Host::moved` from
  `Peer.told`. Tests: two sessions from one address, two peers in the map; a validated move writes `RemoteAddress` at
  the next frame, once.
- [ ] `docs/design/11-net-stack/connection.md`: add the decisions *`Server` is a marker and `Links` the relationship
  target*, *The markers stay the one state; one hook excludes…* and *A move is not news* of this proposal.

## Batch 45: The log sees every event

Area: Files, packages and the base crates. Removes: R4, R8, R5.

Files: `base/logging/src/{logging.rs,log_tap/mod.rs,log_tap/tests.rs,panic_log.rs,lib.rs}`,
`base/log/src/json_layer.rs`
Needs: Batch 16 (Workers bound their waits)
What a console or a bug report reads of a run is complete: events before the tap, and the panic that ended it.
- [ ] `base/logging/src/logging.rs:87-91`. **Bug.** The tap's `filter_fn` answer is cached a callsite
  (`$CARGO_HOME/registry/src/<index>/tracing-subscriber-0.3.23/src/filter/filter_fn.rs:293-314`), so with no log
  file a callsite the terminal refuses and that fired before `LogTap::start` is never seen by the tap. Target:
  `LogTap::start`, `Logging::subscriber`. Test: through `Logging::subscriber` with no file, one `debug!` callsite of
  a target the file's filter passes, hit once before `start` and once after: the taker holds exactly 1 record.
- [ ] `base/logging/src/logging.rs:61-113`. No crate sets a panic hook (no `set_hook` or `take_hook` under
  `source`), and the release profile aborts, so a panic's message never reaches the JSON file and the worker's
  buffered lines are lost with it. Target: `PanicLog::install`, `Panicked`. Test: with a captured subscriber and a
  stand-in stream, a thread that panics with "boom" logs one `Panicked` whose `message` is "boom" and whose `thread`
  is the thread's name, and the stream holds its line when the hook returns.
- [ ] `base/log/src/json_layer.rs:17-18`. Each line carries its leaf span as `span` and again in `spans`, an estimated
  90 bytes a line of a server, formatted on the thread that logs. Target: `with_current_span(false)`. Test: a line
  logged in a span parses with one entry in `spans` and no key `span`.
- [ ] `base/logging/src/logging.rs:63-64`, `83-84`. Both filter variables are read and parsed twice, the second time
  to copy a filter that is not `Clone`. Target: `LogFilters`. Test: none new.

## Batch 46: Durable and secret writes

Area: Files, packages and the base crates. Removes: R2, R4, R8.

Files: `base/store/src/durable_file/{mod.rs,tests.rs}`, `base/store/src/secret_file/mod.rs`,
`base/common/src/secret.rs`, `base/common/Cargo.toml`
Needs: nothing
A key file is the one place where a stray copy or a timing leak is a security defect.
- [ ] `base/store/src/durable_file/mod.rs:128`. **Bug.** `SecretFile::create_new` and `replace` write through
  `BufWriter`, which copies a key into a heap buffer it frees unzeroed, against the read side's promise at
  `secret_file/mod.rs:27-30`. Target: `DurableFile::write_beside`, `create_temporary`. Test: `write_beside` into a
  stand-in file records exactly one `write_all` of the bytes given.
- [ ] `base/store/src/durable_file/mod.rs:42-61`. `write_with` and `write_case` repeat the rename, `named = true`
  and `sync_dir`. Target: `DurableFile::name`. Test: a stale `.part` beside an old file, as a crash between the
  temporary's sync and its rename leaves, is removed by the next write, and the old file reads whole before it.
- [ ] `base/common/src/secret.rs:28-36`. `PartialEq` promises a time that does not depend on the bytes and rests on
  `hint::black_box`. Target: `Secret` through `subtle::ConstantTimeEq`, `subtle` a dependency of `common`. Test:
  equal, differing in the first byte and differing in the last byte give `true`, `false`, `false`.

## Batch 47: Variations bound

Area: Units, players and visibility. Removes: R2, R8.

Files: `capabilities/core/units/src/variations.rs`, `capabilities/core/units/src/body_shape.rs`,
`capabilities/core/units/src/error.rs`, `capabilities/capabilities/tests/units/mod.rs`,
`apps/client/src/view/tests.rs`, `apps/client/src/view/unit_looks/tests.rs`,
`docs/design/04-capabilities/00-overview.md`
Needs: nothing
Gives a spawn's room and a build's footprint a body every drawn variation fits.
- [ ] `capabilities/core/units/src/variations.rs:37-45,51-79`. **Bug.** `bound` returns the variation of the greatest
  bounding radius, which need not hold the others: a box 20 by 2 wins over a box 12 by 12, a box 6 by 6 over a
  circle of radius 4. A script's spawn tests its room with that body (`capabilities/mode/src/mode_api.rs:680-690`),
  so a wider draw spawns into a neighbour or a wall; that shipped data holds such a pair is assumed. Target:
  `Variations::new`, `Variations::bound`, `BodyShape::covering`, `UnitTypeError::VariationBound`; `book` calls `new`
  and maps its error by `BookError::rule`; the two client tests build with `new`. Test, extending the variations
  test at `capabilities/capabilities/tests/units/mod.rs:774`: circles 1, 2, 3 give a circle of 3; boxes 20 by 2 and
  12 by 12 give a box 20 by 12; a box 6 by 6 and a circle of 4 give a box 8 by 8; heights 1 and 3 give 3; a circle
  of radius 2048 beside a box gives `Err(UnitTypeError::VariationBound)`, as a box 4096 by 4096 is past
  `BodyBox::MAX_DIAGONAL`; no body gives `VariationCount(0)`.
- [ ] `docs/design/04-capabilities/00-overview.md:104`. The decision reads "the largest of its variations, which
  every variation fits", which no variation need satisfy. Target: "the least body that holds each of its
  variations", with the pick by radius and the refusal at the load as its refused options.

## Batch 48: A handle reads its modifier's spec by id

Area: Stats, items and abilities. Removes: R1, R2, R7.

Files: `capabilities/stats/src/{modifier_handle.rs,stats_column.rs,modifier_spec.rs,modifier_book.rs,error.rs,modifiers/mod.rs,lib.rs}`,
`session/runner/tests/mode/modifiers.rs`, `capabilities/capabilities/tests/stats/{modifier_book,modifier_spec}.rs`
Needs: nothing
Holds a script's and a snapshot's stacks to the modifier's limit, and leaves package data one owner.
- [ ] `capabilities/stats/src/modifier_handle.rs:145-153`, `modifiers/mod.rs:245-273`. **Bug.** The setter of `m.stacks`
  refuses a negative value alone and `set_stacks` writes what it is given: `m.stacks = 99` on a modifier of `max_stacks
  = 5` counts each per-stack change 99 times. Assumed: the limit binds a script's write. Target: the setter reads
  `StatsColumn::with_spec(view, id, |spec| spec.max_stacks)` and fails with `StatsRefusal::StacksAboveMax`. Test: in
  `session/runner/tests/mode/modifiers.rs`, `a_mode_applies_a_modifier_writes_its_handle_and_sees_it_end`, with
  `blessing` given `max_stacks = 3`: `m.stacks = 3` holds 3, `m.stacks = 4` fails the call and the instance keeps its
  stacks; `m.stacks = 4294967296`, which `u32::try_from` refuses and the setter names `NegativeStacks` today, fails
  with `StacksAboveMax`.

- [ ] `capabilities/stats/src/modifiers/mod.rs`, `SimComponent::check`. The check does not bound an instance's stacks.
  Target: it refuses stacks above the spec's `max_stacks` of the world's `ModifierBook`. Test: in
  `session/runner/tests/mode/restore.rs`, a snapshot whose instance of a modifier of `max_stacks = 3` holds 4 stacks is
  refused.
- [ ] `capabilities/stats/src/modifier_spec.rs:41,160`, `stats_column.rs:359,404,427`, `modifier_handle.rs:30,53`. Each
  spec holds its schema by an `Arc` so that each handle can hold a clone, beside the view that reaches the book. Target:
  `ModifierSpec.state: StateSchema`, `HandleSetup { of, view }`, and the state's reads and writes of
  `modifier_handle.rs:160-190` through `with_spec`.
- [ ] `capabilities/stats/src/modifier_book.rs:36-40,163-165,179-181`. Three `Arc`s and three `ptr_eq` for one book.
  Target: `ModifierBook(Arc<ModifierTables>)`. Test: `capabilities/capabilities/tests/stats/modifier_book.rs`: a clone
  is `same`, a book built again from the same data is not.

## Batch 49: A sale has its rule

Area: Stats, items and abilities. Removes: R4, R2, R8.

Files: `capabilities/items/src/{shopping.rs,shop.rs,shop_data.rs,trade_orders.rs,inventory.rs,item_book.rs,item_books.rs,lib.rs}`,
`capabilities/capabilities/tests/items.rs`, `test/test-packages/tests/items.rs`, `docs/design/04-capabilities/items.md`
Needs: Batch 39 (Distance in math)
Stops a sale from taking an item for nothing and from refunding spent uses.
- [ ] `capabilities/items/src/trade_orders.rs:88-109`. **Bug.** `Sell` refunds `cost_in(shop.resource())`, 0 for an item
  of another resource, and takes the stack; it reads `count` and never `uses`. Assumed: neither is meant. Target:
  `Shopping::sale`, the order dropped on `None`. Test: in `capabilities/capabilities/tests/items.rs`,
  `a_hero_buys_and_sells_at_its_shop_for_exactly_the_price_and_the_share`: an item of 300 gold sold at a shop that takes
  wood stays in its slot and pays nothing; a stack of two three-use items of 150 at a share of 0.7, the top one used
  once, refunds 105; a single used one refunds 0 and leaves.
- [ ] `docs/design/04-capabilities/items.md`. No decision says what a shop buys back. Target: a bullet beside *A sale
  returns an exact share*: *What a sale refunds*, with its refused options.

- [ ] `capabilities/items/src/trade_orders.rs:51-69`. Each unit of each order reads its player's resources and notes its
  inventory before the directive is known, so a swap is dropped in a match with no resources. Target: the `Swap` arm
  first; the row and `inventory.note` after it. Test: in `capabilities/capabilities/tests/items.rs`, a swap in a match
  whose mode declares no resources moves the stacks.
- [ ] `capabilities/items/src/shop_data.rs:13-48`, `shop.rs:18,71-73`. A decode by hand to refuse a negative reach.
  Target: `reach: Distance` in both, the derive on `ShopData`, `serves` passing `self.reach.get()`. Test:
  `test/test-packages/tests/items.rs`, `every_flaw_of_the_items_fails_the_load_with_its_own_problem`: a reach of -1
  fails with the distance's message.
- [ ] `capabilities/items/src/item_books.rs`. `impl Items` in a file named after no type. Target: the file goes, as
  LAYOUT places its two functions.

## Batch 50: A flight and its state by kind

Area: Combat, projectiles and interaction. Removes: R2, R3, R4, R8.

Files: `capabilities/projectiles/src/{projectile_data.rs,projectile_spec.rs,projectile_books.rs,flight_state.rs}`,
`capabilities/projectiles/src/{flights.rs,flying.rs,launching.rs,lib.rs,error.rs,projectiles_effect.rs}`,
`apps/import/src/zero_hour/object_flight/mod.rs`, `capabilities/capabilities/tests/projectiles/*.rs`,
`docs/design/04-capabilities/actions.md`, `docs/design/04-capabilities/combat.md`
Needs: nothing
One wrong damage and the two types that let a flight be said wrongly; the launch check of
`capabilities/projectiles/src/projectile.rs:261` is not part of it.
- [ ] `capabilities/projectiles/src/flights.rs:188-208`, `:402-407`, `:526-530`,
  `capabilities/combat/src/attacks.rs:136-151`, `:182`. **Bug.** A homing flight keeps its launch height and ends
  at `moved`; a curve and a steered flight end at their sphere's point, up to half their width from the volume they
  met. The splash measures in space from that end, and the hit itself deals nothing: a flier above the radius, or a
  unit met by a projectile wider than the radius, takes no damage from the shot that struck it. Target:
  `TickFlights::end_on`, called by `homing`, `curve` and `steered` in place of their two `reach` calls; the end's
  position is `targets.map().position(volume.center())` of `targets.volume_of(struck)`, the hit's stays. Test: in
  `capabilities/capabilities/tests/projectiles/curves.rs` beside `:370`, a homing type of splash radius 5 fired from
  the ground at a unit 20 m up deals its amount to it and to a unit 4 m beside it in the air, and nothing to a unit
  on the ground under it; a shell of width 4 and splash radius 1 deals its amount to the unit it met.
- [ ] `capabilities/projectiles/src/projectile_data.rs:19-32`, `:174-204`, `:291-298`,
  `capabilities/projectiles/src/projectile_spec.rs:95-129`, `capabilities/projectiles/src/projectile_books.rs:32-38`,
  `:91-99`. The section is `homing`, `curve`, `steer` and three fields of a straight flight alone, all public, read
  back by tests of pairs of them; a literal passes by `build` to `expect("the decode bounds a projectile's width")`.
  Target: `ProjectileData`, `FlightData`, `StraightData`; the importer's sites at
  `apps/import/src/zero_hour/object_flight/mod.rs:72`, `:115`, `:178` call `new`. Test: the texts of the round trip
  at `capabilities/projectiles/src/projectile_data.rs:722-728` write back unchanged and each reads to its
  `FlightData` case; each mix of keys keeps its present error; `new` refuses a speed of 0.
- [ ] `capabilities/projectiles/src/flight_state.rs:88-101`, `:112-135`,
  `capabilities/projectiles/src/flights.rs:122-157`, `:351`, `:450`, `capabilities/projectiles/src/launching.rs:65-73`.
  Three state cases serve four flights, so a line that lost a unit can be built, and four `panic!`s guard the
  pairing; the arm `Homing | Line` of `take_shots` builds a homing flight for a line type. Target: `FlightState`
  with its four structs; `fly` matches `(flight, state)` once, with one `unreachable!` arm; `is_homing` becomes
  `homing`, `disjoint` becomes `lose_target`; the `Line` arm of `take_shots` panics as its neighbours do. Test:
  `a_restored_curve_holds_its_points_and_its_state_within_them` and the checks at
  `capabilities/capabilities/tests/projectiles/mod.rs:436-442` refuse each state of another kind than its flight.
- [ ] `capabilities/projectiles/src/error.rs:90-104`, `capabilities/projectiles/src/projectiles_effect.rs:26-32`.
  `ProjectilesRefusal::OtherFlight` tells a script's author that a curve flies at a unit and never names a steered
  type, where `launch` takes a unit or a point for both. Target: the message "a homing projectile flies at a unit,
  a curve or a steered one at a unit or a point, and a line projectile along a direction"; `Toward`'s doc names its
  three cases. Test: `a_script_launches_a_projectile_only_in_the_form_its_type_flies` compares the message.
- [ ] `docs/design/04-capabilities/combat.md`, `docs/design/04-capabilities/actions.md`. *An attack may splash* gains
  the end at the struck unit's center; *A steer is a section like the curve* gains that the type holds one flight.

## Batch 51: An order is announced where it is given

Area: Production, progression and orders. Removes: R3, R4.

Files: `capabilities/orders/src/{unit_order,unit_orders,orders_effect,attack_move,acquiring}.rs`,
`capabilities/capabilities/tests/orders/mod.rs`
Needs: nothing
Makes a reset hold whichever path gives it; after the crashes, as it is a wrong state and no loss.
- [ ] `capabilities/orders/src/orders_effect.rs:51-56`, `unit_order.rs:139-148`, `:203`, `unit_orders.rs:261-273`.
  **Bug.** `OrdersEffect::apply` inserts `Resetting` only when `give` returns an order; a reset given during a
  wind-down is held and returns none, and `release_held` later gives it with no mark, so the unit takes player orders
  on its way home and its pools never fill. Target: `GivenOrder` and `announce`, called by the three callers of
  `give`; the stale `expect` text at `:203` reads "a unit holds its spawn point". Test: beside
  `tests/orders/mod.rs:1339`, a unit whose channel winds down for 3 ticks is ordered `ctx.order_reset()`: no
  `Resetting` while the order is held; in the tick it is released the unit has `Resetting` and a player's move to it
  drops as `NoUnit`; on arrival its pools are full and the mark is gone.
- [ ] `capabilities/orders/src/attack_move.rs:22-25`, `:116-118`. `goal: Option<Vec3>` beside `stopped: bool` builds a
  stop with no goal, which a snapshot may restore and which compares unequal to `NONE`. Target: the enum of DATA; its
  encoding changes, so the pinned files are written again in this batch. Test: `walk_on` turns a standing
  `Stopped { goal }` into `Walking { goal }` with a walk to `goal`, and a standing `Walking { goal }` into `None`;
  each variant round-trips through the codec; `check` refuses a goal out of the world's bound.

## Batch 52: Server messages and client state

Area: The session: protocol, host, runner, bots, console. Removes: R1, R3, R4.

Files: `session/host/src/{session_times.rs,client/join_state/,events/input_message_refused.rs}`,
`session/protocol/src/session_log/error.rs`, `apps/server/src/command_line/mod.rs`,
`network/net/src/sim_server/{mod.rs,door.rs}`, `test/net-harness/tests/prototype.rs`
Needs: Batch 4 (Checked counts); Batch 18 (Server session state)
It closes the last crash a server's message causes in a client and removes dead client state; after the two
batches that edit `JoinState` and `messages/`.
- [ ] `session/host/src/session_times.rs:8-12`, `session/host/src/client/join_state/mod.rs:569-570`. **Bug.**
  `SessionTimes` derives `Deserialize` over two `Duration`s; a server's `grace` near `u64::MAX` s decodes, and after
  a lost link `JoinState::retry` panics on `times.grace + times.restore_window`, each frame's call. Target:
  `SessionTimes` of two `u32` of seconds; `--grace` and `--restore-window` are `u32`
  (`apps/server/src/command_line/mod.rs:48-52,101-104`). Test: `SessionTimes::new(u32::MAX, u32::MAX).patience()
  == Duration::from_secs(8_589_934_590)`; `retry` at `lost_at + 8_589_934_590 s` does not give up, and one second
  later gives `Retry::GiveUp`.
- [ ] `session/host/src/client/join_state/mod.rs:58-60,223,227-231,419-422`. `JoinState.player_slot_picks` is
  copied from each offer and read by no code but two assertions of `join_state/tests.rs:139,146`; it also outlives
  the session it came from. Target: the field, `player_slot_picks()` and the two assertions are deleted.
- [ ] `session/host/src/events/input_message_refused.rs:8-13`, `network/net/src/sim_server/mod.rs:438-442`.
  The event carries the rendered text of an `InputError`, where `JoinRefused` carries its enum. Target:
  `InputMessageRefused { error: InputError }`. Test: the event's round trip holds `InputError::BadSignature`, and
  `test/net-harness/tests/prototype.rs:195-196` compares the case.

## Batch 53: The client's start

Area: The client's UI and the small apps. Removes: R3, R4, R7.

Files: `apps/client/src/lib.rs`, `connection.rs`, `client_module.rs`, `client_packages.rs`, `apps/client/tests/console.rs`
Needs: nothing
A client that cannot start says why over its console, and a window's end cannot be built wrong.
- [ ] `apps/client/src/lib.rs:101-114`. **Bug.** The console opens after the mode's load, the bot's script, the
  key and the role, so each of their failures ends the client before its opening line; the server opens it first
  (`apps/server/src/main.rs:77-81`). Target: `ConsoleStdio::open` right after `Args::try_from`. Test:
  `tests/console.rs` starts `CARGO_BIN_EXE_campfire-client` with `--console stdio`, a local match and a mode
  directory that does not exist: the first line of its output is `Output::opening(GameRole::Client)`, a later line
  is an `Output::Event` of level `Error`, and its exit code is 1.
- [ ] `apps/client/src/client_module.rs:112-116`, `:263-267`, `:304-313`, `lib.rs:118-121`. `local` and `data`
  are two `Option`s for three cases; a pace with no data selects the report's plugin and panics in it. Target:
  `WindowKeeps` with its data, `Connection::keeps`, `WindowCx::keeps`; `Connection::pace` deleted. Test: the
  list's test takes each of the three `WindowKeeps`: `LocalKeys` joins `Local` alone, `Report` joins `Remote` and
  `Local`.
- [ ] `apps/client/src/client_packages.rs:8-21`. `Arc<Texts>` and `Clone` serve no second holder. Target:
  `texts: Texts`, no `Clone`. Test: none, a type change the build checks.

## Batch 54: Stated sizes

Area: The importer's file formats. Removes: R1, R6, R8.

Files: `apps/import/src/zero_hour/format/ref_pack/mod.rs`, `.../ref_pack/error.rs`, `.../map/map_file/mod.rs`, `.../map/map_file/tests.rs`, `.../map/error.rs`, `.../map/map_object.rs`, `.../big/big_archive.rs`, `.../big/error.rs`, `apps/import/src/zero_hour/install/tests.rs`, `docs/design/09-zero-hour.md`
Needs: nothing
A hostile map or archive cannot ask for gigabytes; third, as it needs a file of megabytes where the first needs a
hundred bytes.
- [ ] `apps/import/src/zero_hour/format/map/map_file/mod.rs:163-187`,
  `apps/import/src/zero_hour/format/ref_pack/mod.rs:13-84`. **Bug.** `b"EAR\0" => ref_pack::decode(stream)` has no
  limit but the stream's own header and the zlib arm's limit is the file's own `u32`; a 16 MiB stream of
  four-byte copies writes 4 GiB (estimated, 1,028 bytes a command) before `PackedSize` is compared. Target:
  `MOST_UNPACKED_BYTES`, `MapReadError::Unpacked`, `decode(stream, len)` with `RefPackError::Header`, one reserve
  of `len`. Test: a header size of `64 << 20` plus 1 gives `Err(MapReadError::Unpacked { len })` for both tags;
  `decode(&stream, 4)` of the present test's stream, whose header says 5, gives `Header { stated: 5, len: 4 }`;
  its present `TooLong(4)` and `TooShort { written: 5, len: 9 }` cases pass with `len` given as the header's.
- [ ] `apps/import/src/zero_hour/format/big/big_archive.rs:34-44`. The header is read twice and its length is
  bounded only by the archive's, so an archive may have itself read whole into memory. `ArchiveError::NotAscii` is
  asserted nowhere. Target: `MOST_HEADER_BYTES`, `ArchiveError::Header`, the list read once from `HEADER`. Test: in
  `install/tests.rs`, beside the three present cases, a header length of `16 << 20` plus 1 gives
  `ArchiveError::Header { len }` and a path of byte `0xE9` gives `ArchiveError::NotAscii`.
- [ ] `apps/import/src/zero_hour/format/map/map_object.rs:167-183`. `normalized` steps by one turn until a step
  no longer changes the bits: about 10^7 steps for an angle near 2^26 (estimated). Target: `MOST_TURNS`; `None`
  past it, as for an angle no turn moves. Test: `normalized(33.0 * 2π)` is `None`; `normalized(31.25 * 2π)` equals
  the 31 subtractions done in `f32`; the present cases pass.
- [ ] `docs/design/09-zero-hour.md`. No decision states the bounds. Target: a bullet "A size a file states has a
  named bound" with the three values and their derivations. Test: the `rules` test of citations passes.

## Batch 55: What the gate and CI hold

Area: The rules tests, the checks and the workspace. Removes: R8.

Files: `source/checks/xtask/src/lanes/mod.rs`, `lanes/tests.rs`, `source/rust-toolchain.toml`, `source/Cargo.toml`,
`docs/design/02-engine-core.md`, `AGENTS.md` at the repository's root
Needs: nothing
A stale lockfile and a broken document fail before they reach the main branch.
- [ ] `source/.cargo/config.toml:11`, `source/checks/xtask/src/lanes/mod.rs:64-71, 204-211`. **Bug.** The workflow
  runs `cargo xtask gate`; the alias's `cargo run` has no `--locked` and writes a stale `Cargo.lock` up to date before
  the xtask starts, so every inner `--locked` step passes and a manifest committed without its lockfile passes CI.
  Target: `Lanes::lockfile`, first in `gate` and in `check` where `ci`. Test: in `lanes/tests.rs`, CI's gate names
  start `["lock", "fmt", "lint", ...]`, the step's line is `git diff --exit-code -- Cargo.lock`, and a local gate
  holds no `lock`.
- [ ] `AGENTS.md`, Checks. Nothing runs the document rules for a change to documents or notes alone, so such a
  commit can break the gate, as two did. Target: one sentence after the table: a change to a document, a note or a
  manifest alone ends with `cargo xtask test the_workspace_keeps_every_rule`.
- [ ] `source/rust-toolchain.toml`. The pin is `beta-2026-10-14`, past the date 02-engine-core.md, *A dated beta
  until stable 1.100, planned* gives for the move, and no plan step holds it. Target: the channel becomes the stable
  1.100 release, the decision loses "planned" and its date, and until then `.notes/ISSUES.md`, Ready, holds:
  "**Toolchain.** `source/rust-toolchain.toml` pins a dated beta past the date the design gives for stable 1.100."
- [ ] `source/Cargo.toml:421-424`. `[workspace.lints.rustdoc]` sets lints only rustdoc runs, and
  02-engine-core.md, *No docs lane* says no task runs it. Target: the table is deleted.

## Batch 56: The Zero Hour check's bench and plays

Area: The rules tests, the checks and the workspace. Removes: R4, R7.

Files: `source/checks/zero-hour-check/src/bench.rs`, `match_play.rs`
Needs: nothing
A stale import fails the bench with its reason, and a play borrows what its session owns.
- [ ] `source/checks/zero-hour-check/src/bench.rs:103-113, 148-154`. **Bug.** `and_then(Result::ok)` turns every
  error of `ModePackages::at` into "no import", so an import that no longer loads ends the bench with no case and
  no error. Target: `DirEntries::read` of the packages' directory decides: `ReadError::Missing` calls `skipped()`,
  and any load error after it panics with `ErrorReport::of(&error)`, a bench binary's one way to fail. Test: a
  private `fn import_held(dir: &Path) -> bool` over a `TestDir`: false for no directory, true for an empty one.
- [ ] `source/checks/zero-hour-check/src/match_play.rs:2, 98, 278`. `books: Arc<Books>` counts a pointer the play
  already borrows. Target: `books: &'p Books`, from `packages.load_books()`; `use std::sync::Arc` goes.
- [ ] `source/checks/zero-hour-check/src/match_play.rs:200-223, 244-268`. `AgainstAmerica::play` and
  `BaseStarts::play` end in the same six lines, where the order of the two errors is the rule. Target:
  `MatchPlay::play`; `BaseStarts::play` gives it `|play, _| steps(play)`.

## Batch 57: Progress as one aim and strict transitions

Area: Actions and value types. Removes: R2, R3.

Files: the four files of `capabilities/core/actions/src/action_slots/action_progress/`,
`capabilities/combat/src/attacks.rs`, `capabilities/abilities/src/channels.rs`,
`capabilities/capabilities/tests/abilities/timing.rs`, `capabilities/capabilities/tests/combat/mod.rs`,
`sim/sim/src/state_registry/mod.rs`
Needs: Batch 42 (Gates and bounds)
The unit's action state cannot hold what its restore refuses, and a wrong transition is seen; after the gates, as both
rewrite `action_slots`.
- [ ] `capabilities/core/actions/src/action_slots/action_progress/mod.rs:42-49,453-538,735-749`. Four options carry one
  aim, and their three rules live in the restore check and two `debug_assert!`s, so a release build can store a turret
  target beside an attack target. Target: `Aiming`, `AimedAt`, `PreAttack` without `target`;
  `capabilities/combat/src/attacks.rs:507` compares the slot alone and `:527` passes no target;
  `StateRegistry::DATA_VERSION` rises by one, as the bytes of `actions.progress` change. Test: in the new test file,
  from each of no aim, `Attack(a)` and `Turret(a)`: `set_attack_target(Some(b))` clears weapon and pre-attack and
  cancels an attack in its windup; `set_attack_target(Some(a))` over `Turret(a)` keeps both; `set_turret_target(None)`
  over `Attack(a)` changes nothing; `set_turret_target(Some(b))` over `Attack(a)` panics.
- [ ] `capabilities/core/actions/src/action_slots/action_progress/mod.rs:96-205`. `schedule`, `approach`, `charge` and
  `release` do nothing in the wrong state, and `schedule` still makes the unit due. Target: the panics of
  `ActionProgress`; `charge` private. Test: `approach` with nothing under way panics; a charge from tick 10, full at 40,
  released at 25 starts with `charge == Some(Num::HALF)`, unreleased at 39 it stays a charge and at 40 it starts with
  `Some(Num::ONE)`; one from 10, full at 13, released at 11 gives `Num::from_bits(5_592_405)`.
- [ ] `capabilities/core/actions/src/action_slots/action_progress/mod.rs:360-395`,
  `capabilities/abilities/src/channels.rs:177,267,288-294`. The caller reads the rule's tick and hands it in. Target:
  `step_channel(now, book, dues)`; `Channeling::channel_tick` goes. Test: a channel with `next == ends == 5` stepped at
  5 ticks once and ends; a wind-down until 7 stepped at 6 stays and at 7 ends.
- [ ] `capabilities/core/actions/src/action_slots/action_progress/mod.rs:292-297`. **(suspected)** `cut` writes
  `self.interrupted` over a cut that waits; a second channel cut before the step of the same tick would lose the first
  `on_interrupt`. First the test, in `capabilities/capabilities/tests/abilities/timing.rs`: unit X channels A, in one
  tick takes an order of an instant channel B that damage cuts, and unit Y, of the higher id, resolves a cast that
  damages X; `on_interrupt` must run for A and for B. If it runs once: `interrupted` becomes two places, `cut` fills the
  first free and asserts one is, and `ChannelStep::interrupted` gives both in order, the bound being one cut from Inputs
  and one from the Cast set a tick.
- [ ] `capabilities/core/actions/src/action_slots/action_progress/mod.rs:549-613`. No test moves the four holders of a
  slot index. Test: with an order of slot 1, weapon 0, a pre-attack of slot 2 and a cut channel of slot 1,
  `slots_added(1, 2)` gives 3, 0, 4, 3; `slots_swapped(1, 2)` gives 2, 0, 1, 2; `slot_emptied(1)` ends the order and
  keeps the rest.

## Batch 58: An attack keeps its start

Area: Combat, projectiles and interaction. Removes: R1, R2.

Files: `capabilities/core/actions/src/in_progress.rs`,
`capabilities/core/actions/src/action_slots/action_progress/{mod.rs,progress_dues.rs}`,
`capabilities/combat/src/attacks.rs`, `capabilities/capabilities/src/match_probe/mod.rs`,
`capabilities/production/src/activity.rs`, `apps/client/src/view/slot_shots/mod.rs`,
`capabilities/capabilities/tests/combat/mod.rs`, `docs/design/04-capabilities/combat.md`
Needs: Batch 57 (Progress as one aim and strict transitions)
A wrong cooldown or an abort for a weapon learned during its windup; apart, as it changes a type of `core/actions`.
- [ ] `capabilities/combat/src/attacks.rs:541`, `:756`,
  `capabilities/core/actions/src/action_slots/action_progress/mod.rs:212-220`, `:678-686`. **Bug.** The start
  schedules by the windup of the rank then; the strike computes `resolves_at.get() - values.windup.get()` with the
  rank now, which `LearnOrders::learn_ranks` may have raised: the weapon is ready early or late by the difference,
  and the subtraction underflows in the first ticks of a match. The restore's test of `resolves_at` against the
  present windup refuses the same legal state. Target: `InProgress::Attack` with `started`; `strike` reads
  `InProgress::started`; `fits` tests `started <= resolves_at`; the other sites that match the variant add `..`.
  Test: a weapon of a 30-tick period and windups of 2 and 10 ticks by rank, begun at tick 0 and learned at tick 1,
  strikes at tick 2 and is ready at tick 30, where today it aborts; with windups of 10 and 2 it strikes at tick 10
  and is ready at tick 30, where today it is ready at tick 38; `every_combat_type_is_state_and_restores` refuses
  `started` past `resolves_at`.
- [ ] `docs/design/04-capabilities/combat.md`. *The chosen weapon is the attack's* gains that the attack keeps its
  start, with the options refused above.

## Batch 59: Restore and role checks

Area: Units, players and visibility. Removes: R4, R8.

Files: `capabilities/core/players/src/player.rs`, `capabilities/core/values/src/team.rs`,
`capabilities/core/units/src/units.rs`, `capabilities/capabilities/tests/players.rs`,
`capabilities/capabilities/tests/units/mod.rs`
Needs: nothing
Closes two holes a later module would inherit; each is one line once its test shows it.
- [ ] `capabilities/core/players/src/player.rs:44-48`. **(suspected).** A player's `Team` is state on its entity and a
  row of the names' teams; `Player::check` compares the id, the slot and the kind, and `Team::check` returns `true`,
  so a snapshot whose player holds another team passes, and vision fills that player's sight by the entity's team.
  First the test: in a match of two teams, insert the other team on the player of slot 0, take a snapshot, restore
  it into a fresh match; the restore must fail, naming `players.player`. Target: `Player::check` holds
  `world.get::<Team>(entity).is_some_and(|&team| names.plays_for(self.0, team))` in place of `has_player`; the
  comment at `capabilities/core/values/src/team.rs:60` names `players`, which declares the host.
- [ ] `capabilities/core/units/src/units.rs:216`. **(suspected).** `end_lifespans` is installed by `cx.scripted`, so a
  match of `Role::Rules` fills the due index and never ends a timed life; today only a script's effect gives one.
  First the test: `a_timed_life_ends_with_the_tick_before_its_end_also_after_a_restore` runs its `lived` over
  `units_match()` and over `Match::builder(&[]).role(Role::Rules)`, each expecting `[true, true, false, false]`.
  Target: `cx.server(UnitsSystems::End, UnitTicks::end_lifespans)`.

## Batch 60: One route adds a modifier

Area: Stats, items and abilities. Removes: R4, R9.

Files: `capabilities/stats/src/{modifier_adds.rs,stats_effect.rs,stats_call.rs,lib.rs,carried_mut.rs}`,
`capabilities/capabilities/tests/interaction/riding.rs`
Needs: Batch 33 (A hold joins by its own operation)
Gives a script's add and a research's add one rule of which units take it.
- [ ] `capabilities/stats/src/lib.rs:472-499`, `modifier_adds.rs:57-89`. **(suspected)** `Stats::add_modifier` tests
  `Dead` alone and allocates its shares; `HeldModifierAdds::add` queries `(Without<Dead>, Allow<Unpredicted>)`, which by
  Bevy's default filters skips a `Disabled` carrier. First step, the test that shows it: in
  `capabilities/capabilities/tests/interaction/riding.rs`, a rider given one modifier by `Stats::apply_unending` and
  another by a script's `ctx.add_modifier` holds both or neither. Target: `HeldModifierAdds` a scratch resource declared
  at `lib.rs:305-306`, its query allowing `Disabled`; `Stats::add_modifier` by `resource_scope`; `StatsEffect::apply_by`
  loses its `adds` parameter and `StatsCall` its field. Test: the rider holds both.
- [ ] `capabilities/stats/src/lib.rs:460-525`. `purge`, `remove_modifier` and `write_handle` each wrap `entity_of` and
  `CarriedMut::with`, in the crate root their callers are listed by. Target: `CarriedMut::with_unit`, called from
  `stats_effect.rs` and `stats_call.rs`; `purge` reads the book's tags through a clone of the one `Arc`.

## Batch 61: The server and a prediction share a cast

Area: Stats, items and abilities. Removes: R4, R2, R8.

Files: `capabilities/abilities/src/{cast_reads.rs,casts.rs,channels.rs,toggles.rs,lib.rs,abilities_api.rs,error.rs}`,
`capabilities/core/actions/src/{action_call.rs,in_progress.rs,action_slots/action_progress/mod.rs,action_slots/slot_times.rs}`,
`capabilities/capabilities/tests/abilities/{casts,timing}.rs`, `docs/design/04-capabilities/actions.md`
Needs: Batch 57 (Progress as one aim and strict transitions)
Keeps a client's predicted cast the server's; last, as it meets the combat part in `core/actions`, where a strike's
rank is recorded: the second of the two to land rebases on the first.
- [ ] `capabilities/abilities/src/casts.rs:188-206,386-405,556-576`, `channels.rs:165-185,255-274`. The checks of a cast
  are assembled three times and a channel's step twice. Target: `CastReads`, `ChannelRead`. Test: in
  `capabilities/capabilities/tests/abilities/casts.rs`, one table of casts (a stunned caster, a dead one, a cost beyond
  the pool, a target that died) run through a scripted match and through a match without scripts, each row with one
  expected progress and cooldown.
- [ ] `capabilities/abilities/src/casts.rs:231-232,576,453`. **(suspected)** A started cast records no rank, and its
  resolve reads the slot's: a rank learned in the windup gives the cast the new rank's cost, cooldown and script params.
  First step, the test that shows it: in `capabilities/capabilities/tests/abilities/timing.rs`, an ability of cooldowns
  10 s and 6 s and costs 50 and 80, started at rank 1, its rank learned in its windup, its caster holding 60 mana.
  Target: `StartedOrder.rank`, `CheckRank`; the test then expects the cast to resolve, 50 paid, ready 10 s after. Also a
  sentence in actions.md under the decision that holds a channel's rank.
- [ ] `capabilities/abilities/src/toggles.rs:47-51`. The units with a toggle on are kept in a `Local`. Target:
  `ToggledOn`, declared by `d.cache` in `lib.rs`. Test: the tests of the toggles in
  `capabilities/capabilities/tests/abilities/timing.rs` hold.
- [ ] `capabilities/abilities/src/abilities_api.rs:63-65`, `error.rs:20`. `add_charge(unit, id)` names an action `id`
  where `cut_cooldown(unit, action, ms)` names it `action`, and a comment says `ctx.charge` for `charged`. Target:
  `&["unit", "action"]`, which changes the generated reference and no call; the comment takes the name.

## Batch 62: Scene names resolved once

Area: The client's view. Removes: R3, R5, R7.

Files: `apps/client/src/view/unit_looks/`, `apps/client/src/view/unit_models/`, `apps/client/src/view/look_states/`,
`apps/client/src/view/effects/mod.rs`, `apps/client/src/view/effects/muzzle_flashes/mod.rs`,
`apps/client/src/view/shot_dress.rs`, `apps/client/src/build_preview.rs:210-211`
Needs: nothing
Removes the name walks, allocations and archetype moves a battle pays at every state change of every firing unit;
second, as the effects' batches read barrels by place.
- [ ] `apps/client/src/view/unit_looks/mod.rs:890-935`, `apps/client/src/view/look_states/draw_show.rs:379-388`,
  `apps/client/src/view/unit_models/mod.rs:415-452,690-692`. Each model of each state owns a name list, and "same list"
  is `Arc::ptr_eq`, so every kept model of every state change takes `Redress` on and off (two archetype moves), walks
  its whole scene comparing names, allocates three vectors and queues two commands a hidden node: hundreds of walks a
  second for 100 firing units (estimated). Target: `LookScenes`, `LookModel`, `LookNodes`, `Dressed`, `NamedNodes`,
  `redress` as DATA gives them; `ShowCx::swap` inserts `held_nodes` alone; the four callers of `bundle` pass a
  `ModelSpawn`. Test: replace the two `Redress` assertions (`apps/client/src/view/unit_models/tests.rs:175`,
  `apps/client/src/view/look_states/tests.rs:128`) by one: a kept model across two states of one scene that hide
  `["A"]` then `["B"]` keeps `Dressed.nodes` equal, and exactly the nodes of `A` and `B` change `Visibility`; two looks
  of one file share one `SceneId`; a 257th name of a scene is logged and masks nothing.
- [ ] `apps/client/src/view/effects/mod.rs:715-732`, `apps/client/src/view/effects/muzzle_flashes/mod.rs:44-70`,
  `apps/client/src/view/unit_models/mod.rs:373-384`, `apps/client/src/view/look_states/draw_show.rs:391-392`. Each shot
  walks its model's tree up to twice by name, and a kept model at a bone is given a new `AtBone` at each state change,
  which searches its host again. Target: `StateBarrels`, `BarrelAt`, `FlashAt`, `AtBone` as DATA gives them;
  `MuzzleFlashes::show(&mut self, nodes: &[Entity], until: Duration, visibilities: &mut Query<&mut Visibility>)`;
  `MatchEffects::bone`, both `open` scratch lists and `FlashParts` go. Test: a shot of a barrel whose bone and flash
  are places 3 and 5 of its scene plays at `nodes_at(3)[0]` and shows every node of `nodes_at(5)`; a kept model at a
  bone keeps `BoneNode::At` across a state change of a kept host.
- [ ] `apps/client/src/view/unit_models/mod.rs:340-353`, `apps/client/src/view/unit_looks/mod.rs:926-927`.
  **(suspected)** `dress` writes the root's whole `TurretNodes` from the model it dresses, so a look whose angle node
  is in one model and pitch node in another keeps the pair of the model dressed last, and a state that replaces the
  turret's model leaves the root naming despawned nodes. First step, the test, in the tests of `unit_models`: a look of
  two models, `Turret` in the first and `Barrel` in the second, and an aim of 90° and 10°: both nodes turn; then a
  state whose model holds neither: no `TurretNodes` remains. Target: `TurretNodes` on the model, `turn_turrets` as
  DATA gives it.
- [ ] `apps/client/src/view/unit_models/mod.rs:260-267,294-300,310-327,606`. `dress` walks the spawned scene three
  times and queues an `insert` of `MeshTag` a mesh, an archetype move each; `repaint` queues the same insert where the
  component already is. Target: `ExtrasHandler::on_spawn_mesh_and_material` gives each mesh node `MeshTag(0)` in the
  scene; `dress` is one `iter_descendants` that writes each tag through `Query<&mut MeshTag>`, places each name and
  targets each pivot; `repaint` writes through the same query. Test: a dressed model of three meshes holds its
  paint's tag on each with no `insert` queued for a mesh; a repaint changes the three tags in the same frame.
- [ ] `apps/client/src/view/unit_models/bench.rs`, new. Target: bench `client/unit_models/redress`, 300 dressed models
  of 40 named nodes, each given a new mask of 4 changed names.

## Batch 63: Effects as owned parts

Area: The client's view. Removes: R2, R4, R6, R7, R9.

Files: `apps/client/src/view/effects/`, `apps/client/src/view/slot_shots/`, which goes,
`apps/client/src/view/look_states/mod.rs`, `apps/client/src/view/sounds/mod.rs`, `apps/client/src/view/mod.rs`,
`apps/client/src/view/shot_stand_ins/mod.rs`, `docs/design/02-engine-core.md`
Needs: Batch 62 (Scene names resolved once)
Makes each run schedulable and testable apart and gives a shot one tick; before the particle batch, which changes the
run and the meshes this batch separates.
- [ ] `apps/client/src/view/effects/mod.rs:76-96,127-129,348,449,568,622,645,746,854`,
  `apps/client/src/view/sounds/mod.rs:284,336,410`. One resource of 16 fields holds nine runs, twelve systems take it
  as `Option<ResMut>` and return on none, against 02-engine-core.md, *A client module list*, and the deaths under way
  live in a system's `Local`. Target: the resources of DATA, `EffectSystems`, `EffectSteps`, `DeathsUnderWay`; the
  revive pass of `play_deaths` becomes `EffectsPlugin::redraw_revived`, outside the set, and `SeenDeaths` is dropped
  unplayed by a system `run_if(not(resource_exists::<EffectBook>))`; the sounds' `voice`, `play` and `mix` join a set
  with the same condition; `apps/client/src/view/effects/death_keeps.rs` takes `ResMut<EffectPlays>` and orders by
  `EffectSystems::Load`. Test: an app with no effects file runs a frame with a seen death and a seen shot: no panic,
  `SeenDeaths` empty, the flash shown.
- [ ] `apps/client/src/view/effects/mod.rs:622-640,710-712`. **(suspected)** A follower is dropped only when its
  root goes, so each system an effect attached to a unit stays listed after it ended, and the list `follow` walks
  each frame grows by every shot of a weapon whose fire attaches one. First step, the test: a root that plays a list
  of one attached system of 2 steps 100 times, 3 steps apart, holds 100 followers today and at most 1 after. Target:
  `ParticleRun::place -> Placed`, `DrawingFollows`.
- [ ] `apps/client/src/view/effects/fire_seen/mod.rs:36-40,153-166`,
  `apps/client/src/view/slot_shots/mod.rs:14-18,52-67`. Two detectors hold a slot's last ready tick with different
  rules, so after a rollback the effect and the `Firing` phase of one shot can name different ticks, and `FireSeen` is
  inserted on a root a moment after its spawn. Target: `FireSeen` with `fired`, `SeenShots`, `FiredShot`,
  `FireSeen::fire`, `AttackParts::slot(&FireSeen, ..)`; `draw_new` spawns it; 02-engine-core.md, *The client derives
  an attack's phase* says the shot's tick is the one `A shot plays in its tick's first prediction` takes. Test: a
  slot whose ready tick rises in tick 10 under `Sight::Plays` gives one `ShotSeen` and `fired(0) == Some(10)`; the
  same rise moved to tick 11 under `Sight::Holds` gives no shot and leaves `fired(0) == Some(10)`; a root spawned for
  a unit with two slots holds `FireSeen` in its spawn's archetype.
- [ ] `apps/client/src/view/effects/effect_plays/mod.rs:22-31`. Ten `BTreeMap`s by type or action are searched a
  shot, a death and a step, beside the dense tables the looks and voices use. Target: `EffectPlays`, `TypePlays`,
  `ActionPlays`. Test: the present `effect_plays` tests through `of_type` and `of_action`; a type of another package
  and an action past the table give none.
- [ ] `apps/client/src/view/effects/mod.rs`. No test runs a system of the effects. Target:
  `apps/client/src/view/effects/tests.rs`, new, a scripted frame on a book of two systems and one list: a seen shot
  plays its fire list at its barrel's node and adds one follower; a death plays its start list, and its end list once
  the unit is gone; a despawned projectile root ends its trail and plays its end list where it stood; after `draw` a
  group of 3 particles holds a mesh of 12 vertices and 18 indices.

## Batch 64: Particles within the frame

Area: The client's view. Removes: R5, R6, R8.

Files: `apps/client/src/view/effects/particle_run/`, `apps/client/src/view/effects/particle_quads/`,
`apps/client/src/view/effects/group_mesh.rs`, `apps/client/src/view/effects/wreck_run/mod.rs`,
`apps/client/src/view/effects/fall_run/mod.rs`, `apps/client/src/view/effects/effect_steps.rs`,
`docs/design/02-engine-core.md`
Needs: Batch 63 (Effects as owned parts)
Bounds the step at the cap and makes what the player sees of particles smooth and ordered; after the split, which
gives the run and the meshes their own files.
- [ ] `apps/client/src/view/effects/particle_run/mod.rs:500-511`. Past the cap each ranked particle made scans every
  slot: at Zero Hour's cap of 2,500 and 500 emissions a step, 1.25 million slot visits in the one frame that steps
  (estimated). Target: `RankList`, `Particle::{older, newer}`, `ParticleRun::new(seed, ranks)`. Test: at a cap of 6
  with ranks 0, 1, 2 holding two particles each, a new particle of rank 2 removes the oldest of rank 0, the next the
  second of rank 0, the next the oldest of rank 1; a new particle of rank 0 removes none and is not made past the
  cap; 1,000 random emissions and deaths evict the same particles as the scan, kept in the test as the oracle.
- [ ] `apps/client/src/view/effects/particle_run/bench.rs`, new. Target: bench `client/particle_run/step`, a run held
  at a cap of 2,500 that emits 500 particles of mixed ranks a step.
- [ ] `apps/client/src/view/effects/mod.rs:853-958`. Each frame `show` copies four buffers a group into its mesh, and
  `drawn: Option<DrawnGroup>` beside `shown: bool` holds one state too many: about 0.4 MB copied at the cap
  (estimated). Target: `GroupMesh::show` by swap, `GroupDrawn`. Test: after two frames of 3 then 5 particles the
  mesh holds 20 vertices, the scratch 12, and neither buffer's capacity grew in a third frame of 5; a group that
  empties is `Hidden` and shown again is `Shown` with the same entity.
- [ ] `apps/client/src/view/effects/mod.rs:821-832,862`, `apps/client/src/view/effects/particle_quads/mod.rs:49`.
  Particles, wreck pieces and falling aircraft are drawn at their last step's place, so at 120 frames a second they
  hold three frames and jump on the fourth beside units that move every frame. Target: `before` on `Particle`,
  `WreckPiece` and `Falling`, `ParticleQuads::build(.., fraction)`, the decision *Particles, wreck pieces and falls
  are drawn between their last two steps* added to `docs/design/02-engine-core.md` beside
  `A system steps as its file says`. Test: a particle that moved from `x = 0` to `x = 4` in its last step is drawn
  about `x = 1` at a fraction of 0.25 and about `x = 4` at 1; one made in the step is drawn at its place at any
  fraction; a wreck piece's transform at 0.5 is the midpoint.
- [ ] `apps/client/src/view/effects/mod.rs:893-896`. **(suspected)** A group's entity has no bounds, so the
  transparent phase sorts every group at the world's origin and a unit's blended part draws before or after all smoke
  by where the unit stands, not where the smoke is. First step: the test below, which fails today, and a look in the
  client at a blended model part inside smoke on each side of the map's origin. Target: `Aabb` and `NoAutoAabb` on a
  `Particles` group, written by `show`; the chosen order added to
  02-engine-core.md, *The ground's overlays draw first of the blended meshes*. Test: a group whose particles lie
  about `(100, 0, 50)` holds an `Aabb` whose centre is within its quads' box and whose half extents enclose every
  vertex; a `Marks` group holds `NoFrustumCulling` and no `Aabb`.
- [ ] `apps/client/src/view/effects/particle_quads/bench.rs`, new. Target: bench `client/particle_quads/build`, 2,500
  particles in 8 groups, half ground-aligned.
- [ ] `docs/design/02-engine-core.md`, A tread lays track marks. The decision says a track's mesh is "written in
  place as edges come and go"; `TrackRun::lay` fades every edge by its age each frame, so the mesh is rightly written
  each frame a track holds a visible edge. Target: the sentence reads "written in place each frame an edge fades".

## Batch 65: W3D mesh types

Area: The importer's file formats. Removes: R2, R3.

Files: `apps/import/src/zero_hour/format/w3d/` (`error.rs`, `w3d_chunks.rs`, `w3d_fields/mod.rs`, `w3d_file.rs`, `hierarchy.rs`, `hlod.rs`, `w3d_mesh/mod.rs`, `w3d_mesh/shader.rs`, `w3d_mesh/material_pass.rs`, `w3d_mesh/samples.rs`, `w3d_mesh/tests.rs`, `w3d_animation/mod.rs`); consumers `apps/import/src/zero_hour/model_import/w3d_material/mod.rs`, `.../model_import/samples.rs`, `.../model_import/tests.rs`, `apps/import/src/zero_hour/error.rs`, `apps/import/src/lib.rs`
Needs: Batch 9 (Animation frames and keys)
A dropped model's loss says which chunk or list failed, and a blend cannot be matched against the wrong enum;
after the animation batch, which adds `W3dError::Frames` to the same enum.
- [ ] `apps/import/src/zero_hour/format/w3d/w3d_mesh/mod.rs:27-40`, `:124-149`, `:345-360`. A shader's four codes
  are `u8`, and `SRC_ALPHA: u8 = 2` of the source enum stands beside `SRC_COLOR: u8 = 2` of the destination enum.
  Target: `SrcBlend`, `DestBlend`, `PrimaryGradient`, `DetailColor` in `shader.rs`; consumer
  `model_import/w3d_material/mod.rs:20-21`, `:105-106`, `:242-249`, `:284-288` matches on variants and its
  unknown-blend error carries the two enums; `model_import/samples.rs:117`. Test: `SrcBlend::of` of 0 to 3 gives
  the four variants and of 4 `Other(4)`; `DestBlend::of(4)` is `SrcAlpha` and of 6 `Other(6)`; a shader record
  with byte 7 of 2 and byte 3 of 5 reads `SrcAlpha` and `OneMinusSrcAlpha`.
- [ ] `apps/import/src/zero_hour/format/w3d/error.rs:9-22` and the fifteen places that return `Missing`, `Index`,
  `Counts` or `NotFinite` (`w3d_chunks.rs:32`, `w3d_mesh/mod.rs:211`, `:230`, `:275`, `:284`, `:294`, `:326`,
  `:409`, `:485`, `hierarchy.rs:71`, `:88`, `:102`, `hlod.rs:55`, `w3d_animation/mod.rs:367`, `:376`). Four
  variants stand for fifteen cases, and `W3dMesh::check` answers one `Index` for a vertex, a material, a shader
  and a texture id. Target: `W3dPart`, `W3dList`, the variants of DATA; `check` returns at the first list that
  fails with its list and index; `channel_frames` gives `ChannelEnds`. Consumers that only wrap or print the
  error, `apps/import/src/zero_hour/error.rs` and `apps/import/src/lib.rs`, re-export the two enums. Test: the
  present refusals of `w3d_mesh/tests.rs`, `hierarchy.rs`, `hlod.rs` and `w3d_file.rs` name their case, as
  `Err(W3dError::Index { list: W3dList::Triangles, index: 3 })` for a triangle of vertex 3 in a mesh of 3,
  `Err(W3dError::Missing(W3dPart::HlodHeader))` for `Hlod::read(&[])`, and
  `Err(W3dError::ChannelEnds { first: 2, last: 0 })` for the animation test's backwards channel.
- [ ] `apps/import/src/zero_hour/format/w3d/w3d_mesh/mod.rs:462`, checked at `:297-326`. **(suspected)** A stage
  with no `TEXTURE_IDS` reads as `Indexing::One(0)` in every pass and stage, where the game installs texture 0 for
  the first stage of the first pass alone and only when the mesh holds a texture; no shipped mesh that shows the
  difference is known. First step, the test: in `w3d_mesh/tests.rs`, a mesh of one texture whose first pass has a
  second stage with no id chunk reads today with the detail stage's `textures` of `One(0)`. Target:
  `Stage::textures: Option<Indexing>`, `None` there and for any stage of a mesh of no texture; `check` passes
  `None`; consumer `model_import/w3d_material/mod.rs` reads `None` as it reads a face of `Stage::NONE`. Test: the
  same mesh reads `detail.textures == None` and `stage.textures == Some(One(0))`; a mesh of no texture and one
  stage with no id chunk reads, where today it is `Err(Index)`.
- [ ] `apps/import/src/zero_hour/format/w3d/w3d_fields/mod.rs:40-42`. `records` is
  `self.cursor.rest_records::<N>()?.to_vec()`, a copy of each list that its caller maps and collects again.
  Target: `records` returns `&'a [[u8; N]]`. Test: none new; the mesh, hierarchy and hlod tests pass unchanged.
- [ ] `apps/import/src/zero_hour/format/error.rs`. `WavError` stands with the cursor's errors where each other
  format has an `error.rs`. Target: `apps/import/src/zero_hour/format/wav/error.rs`. Test: none new.

## Batch 66: Checked builders

Area: The importer's file formats. Removes: R2.

Files: `apps/import/src/gltf/glb_builder/mod.rs`, `.../glb_builder/tests.rs`, `apps/import/src/gltf/model_bounds.rs`, `apps/import/src/zero_hour/format/map/terrain/mod.rs`, `.../map/terrain/tests.rs`, `.../map/error.rs`; consumers `apps/import/src/zero_hour/pivot_nodes.rs`, `.../model_import/model_builder.rs`, `.../model_converter.rs`, `.../model_import/tests.rs`, `.../animation_import/tests.rs`
Needs: Batch 9 (Animation frames and keys)
Two types hold the facts their users rely on; last, as no known input breaks them today.
- [ ] `apps/import/src/gltf/glb_builder/mod.rs:17`, `:394-398`, `:522`. `pub(crate) document: Root` is pushed
  into from `pivot_nodes.rs:24` and `model_import/model_builder.rs:106`, `:149`, `:169`, `:323`, while one run for
  each buffer view is held by `debug_assert_eq!` alone. Target: the private field and `node`, `mesh`, `skin`,
  `document`; readers `model_builder.rs:124-132`, `model_converter.rs:95` and the tests take `document()`;
  `encode` asserts the runs with `assert_eq!`. Test: in `glb_builder/tests.rs`, `node`, `mesh` and `skin` return
  indices 0 then 1 and `document()` holds what was pushed.
- [ ] `apps/import/src/zero_hour/format/map/terrain/mod.rs:82-140`,
  `apps/import/src/zero_hour/format/map/map_file/mod.rs:377-389`. **(suspected)** `Terrain::new` does not check an
  edge class's width, that a class's `tiles` is its `width` squared, or that a cliff's corners are finite; the
  atlas writes `width` squared corners from `first_tile`
  (`apps/import/src/zero_hour/terrain_atlas/mod.rs:132-141`), so a class of fewer tiles would write over the next
  class's. First step, the test: in `terrain/tests.rs`, two classes, the first of width 2 and 3 tiles, are held
  by `Terrain::new` today. Target: `TerrainError::ClassTiles`, `EdgeClassWidth`, `CliffUvNotFinite`. Test: that
  terrain gives `Err(TerrainError::ClassTiles(0))`; an edge class of width 29 gives `EdgeClassWidth(0)`; a cliff
  with a corner of NaN gives `CliffUvNotFinite(0)`; `cargo zero-hour` still imports every map of the install, and
  a rule a shipped map breaks is not added, the reader's comment naming the map.

## Batch 67: OS constants behind platform

Area: The rules tests, the checks and the workspace. Removes: R4, R8.

Files: `test/rules/src/platform.rs`, `base/platform/src/executable_name.rs`, `base/platform/src/lib.rs`,
`source/checks/xtask/src/lanes/mod.rs`, `lanes/tests.rs`, `source/checks/lan-check/src/binaries/mod.rs`,
`source/checks/lan-check/Cargo.toml`, `apps/mcp/src/game_kind.rs`, `apps/mcp/src/game_tools/tests.rs`,
`apps/mcp/Cargo.toml`, `test/measure/src/alloc_trace/mod.rs`, `alloc_trace/tests.rs`
Needs: nothing
The platform rule sees every way std differs by OS; its rule item is last, after the code it would fail on.
- [ ] `base/platform/src/executable_name.rs`. Six files join `EXE_SUFFIX` to a name by hand. Target:
  `ExecutableName::of`. Test: `ExecutableName::of("a")` ends with `std::env::consts::EXE_SUFFIX` and starts with
  `a`, in `platform`'s own tests.
- [ ] `source/checks/xtask/src/lanes/mod.rs:1, 102, 132`, `lanes/tests.rs:1`,
  `source/checks/lan-check/src/binaries/mod.rs:2, 27`, `apps/mcp/src/game_kind.rs:1, 37`,
  `apps/mcp/src/game_tools/tests.rs:2, 172, 385, 389`. Target: each `format!("{name}{EXE_SUFFIX}")` is
  `ExecutableName::of(name)`, and each import of `EXE_SUFFIX` goes; the manifests of the LAN check and of `mcp` gain
  `campfire-platform`. Test: the existing tests of the three crates, their expected paths unchanged.
- [ ] `test/measure/src/alloc_trace/mod.rs:179-189`, `alloc_trace/tests.rs:2, 9`. `relative` replaces
  `path::MAIN_SEPARATOR` by `/` and trims `./` by hand. Target: the `Component::Normal` parts of
  `Path::new(relative)` joined by `/`, as `Workspace::read` joins a crate's path; the test builds its OS path with
  `Path::join`. Test: the existing cases, their expected values unchanged.
- [ ] `test/rules/src/platform.rs:9-40`. **(suspected)** `os_names` finds `cfg` words and paths through `std::os`,
  not `std::env::consts` or the separator constants. First: the sample `use std::env::consts::EXE_SUFFIX;`, which
  gives no line. Target: a path with the segments `env::consts`, or the leaf `MAIN_SEPARATOR` or
  `MAIN_SEPARATOR_STR`, is an OS name. Test: that sample and `path::MAIN_SEPARATOR` each give line 1; `consts::PI`
  gives none.

## Batch 68: An order script's ticks are read checked

Area: The workspace. Removes: R1.

Files: `session/bots/src/order_script/mod.rs`, `session/bots/src/order_script/tests.rs`
Needs: nothing
A bot's order script is a file, and its ticks enter through the one constructor that checks nothing.
- [ ] `session/bots/src/order_script/mod.rs:124,135,142`. **(suspected).** The script's file reads each `tick` and
  its `end` as a `u64` and builds them by `Tick::new`, which takes any value, while `Tick`'s own `Deserialize`
  (`base/common/src/tick.rs:44-52`) refuses one past `Tick::LIMIT` so that "no state holds one" and no sum of two
  overflows. A script's tick near `u64::MAX` is then held by the bots' driver; which sum it reaches was not traced.
  First step, the test: a script whose one order has `tick = 18446744073709551615` loads today; stepped by
  `TickBots`, it shows whether a `Tick::after` panics. Target: the private `File`, `Entry` and `InputEntry` hold
  `tick: Tick` and `end: Option<Tick>`, so the TOML read refuses the value as `OrderScriptError::Toml`, and the
  three `Tick::new` go; `OrderScriptError::Unordered` and `EndsEarly` keep their `u64` fields by `Tick::get`.
  Test: `tick = 4611686018427387904` (2⁶²) loads and `tick = 4611686018427387905` gives `OrderScriptError::Toml`.

## Batch 69: Session log room and layout

Area: The session: protocol, host, runner, bots, console. Removes: R2, R4, R6, R9.

Files: `session/protocol/src/session_log/` (every file), the tests of `protocol`,
`apps/verifier/tests/session_logs.rs`, `test/net-harness/tests/{checkpoints.rs,saves.rs}`
Needs: Batch 4 (Checked counts); Batch 14 (Report seed and restore checks)
It bounds what a decoded log costs a verifier and gives each job of the log one file; after the batches that fix
bugs in the same files.
- [ ] `session/protocol/src/session_log/mod.rs:347,418,459,984,1085,1191,1218,1276,1333`, `segments.rs:46,173`.
  The file's length is adjusted by varint arithmetic at nine sites away from the encoder and compared with it only
  by a `debug_assert_eq!`; its bound at a seal, a checkpoint, the seed and the result is a `debug_assert!`. Target:
  `LogRoom`. Test: `tests/format.rs`: a table takes one of each step, a start at a checkpoint and a load among them,
  and after each `encode(&mut out)` gives `out.len() == room.file_len()`.
- [ ] `session/protocol/src/session_log/file.rs:105-112`. `decode` takes bytes of any length and leaves the 4 GiB
  bound to its callers' reads; past it `offset` panics. Target: `LogError::PastFileBound` before the tag is read.
  Test: a header-only file of `n` bytes is refused within a bound of `n − 1` and decodes within `n`.
- [ ] `session/protocol/src/session_log/log_entries.rs:25-29,104-176,196-215`. A decoded log holds 4 bytes for
  each sealed tick, and an empty tick is one byte of the file with no signature: a hostile 4 GiB file costs a
  verifier 16 GiB of index (estimated). Target: the `TickEnd` index. Test: ticks sealed at ends 0, 0, 2, 2 hold one
  `TickEnd { tick: 2, end: 2 }`; `tick_end` gives 0, 0, 2, 2; `tick_range(Tick::new(2)) == 0..2`; 1,000,000 empty
  ticks hold no `TickEnd`; a truncate to the `EntriesAt` taken after tick 1 gives `next_tick() == Tick::new(2)`.
- [ ] `session/protocol/src/session_log/mod.rs:879,1009,1446-1480`, `paged_bytes.rs:1`, `log_entries.rs:10`,
  `segments.rs:9`, `journal_shape.rs:8`. The wire helpers live in the root, so four leaf containers import their
  parent; the root holds six jobs in 1,513 lines; the three signed records name their entry points by three
  schemes. Target: `wire.rs` and the files of LAYOUT; `record_*` for a signature checked, `serve_*` for one made
  here, a private `take_*` under both, so `log_server` becomes `take_server` and `record_checkpoint_in`
  `record_checkpoint`. Test: none, moves and renames.
- [ ] `session/protocol/src/session_log/journal/journal_frames.rs:29-58,146-163`. `JournalFrames::new`, `whole`
  and the `Iterator` are a second parser of the framing that only tests call. Target: `JournalFrames` as a unit
  type and `JournalRecords` behind `internals`, which the 14 test callers read through. Test:
  `journal/tests.rs:87-142` keeps its cases on `stream` alone: a short frame, a frame past `MAX_RECORD` and a
  failed hash each end the read at the same `whole`.

## Batch 70: Protocol specification

Area: The session: protocol, host, runner, bots, console. Removes: R8.

Files: `docs/design/05-protocol-spec.md`, `docs/design/08-sessions.md`,
`session/protocol/src/delegation/seed_contribution.rs`, `session/protocol/src/session_log/tests/format.rs`
Needs: Batch 4 (Checked counts); Batch 69 (Session log room and layout)
It lets a second implementation accept and refuse the files this one does; after the batches that settle the bounds.
- [ ] `docs/design/05-protocol-spec.md:114-115`. A file that starts at a checkpoint cannot be read without the log
  carry, of which the specification says only that it is the log's state. Target: the carry's byte layout, from
  `session/protocol/src/checkpoint/log_carry.rs`, and the rules `CheckedCarry` holds it to.
- [ ] `docs/design/05-protocol-spec.md:110,134-141,147`. The six server inputs have fields and no tag numbers, and
  the refusal rules and bounds are not stated: stamps never go back, the most inputs of a stamp and of a packet, the
  total by a tick, the spill's window, 4 GiB a file, 1,024 segments. Target: the table gains each input's tag as
  `session/protocol/src/server_input/mod.rs` encodes it, *Player inputs* a bullet *A reader refuses*, and *File*
  the two bounds. Test: `tests/format.rs` pins the first byte of each server input's encoding.
- [ ] `docs/design/05-protocol-spec.md:94,98,127`, `session/protocol/src/delegation/seed_contribution.rs:3`. The
  header block lists a protocol version, which only the tag carries; the terms' list omits the player slot picks,
  which the session id hashes; the seed is said to take every contribution, where the code takes those of the
  header's players and never a later join's. Target: the three corrected, and the comment says the header's players.
- [ ] `docs/design/08-sessions.md:61`. *A log file may start at a checkpoint* names no writer, and only tests and
  `test/harness/src/replay_record.rs:53` call `encode_from` with a later segment. Target: the decision marks the
  host's pruning that writes such a file as planned.

## Batch 71: Early inputs are refused

Area: The session: protocol, host, runner, bots, console. Removes: R3, R8.

Files: `docs/design/05-protocol-spec.md`, `session/protocol/src/session_log/`, `session/runner/src/session/mod.rs`,
`session/host/src/{messages/input_ack.rs,client/sent_inputs/,client/known_commanded/,events/}`,
`network/net/src/{sim_server,sim_client}/mod.rs`
Needs: Batch 4 (Checked counts); Batch 52 (Server messages and client state); Batch 69 (Session log room and layout); Batch 70 (Protocol specification)
It makes the specification and the code say one thing of an input stamped past the lead; last, as it moves the
tags of the log and the journal.
- [ ] `docs/design/05-protocol-spec.md:151-152`, `session/protocol/src/session_log/input_schedule.rs:49-104`.
  Line 151 logs and never applies an input the max lead ahead, line 152 refuses its packet so that every logged
  input applies, and the code does the first (`Applied::Early => true`). Target: the applied ticks of DATA: `admits`
  refuses a stamp past the lead, `record` gives `InputError::AheadOfTime`, line 151 loses its last clause, and the
  tags become `campfire/session-log/v14` and the next journal tag. Test: a packet stamped `next + max_lead + 1` is
  refused as `AheadOfTime` and leaves the log unchanged; one stamped `next + max_lead` applies at that tick.
- [ ] `session/host/src/messages/input_ack.rs:12-49`, `session/host/src/client/sent_inputs/mod.rs:36-44,155-170`,
  `session/host/src/client/known_commanded/mod.rs:55-80`, `network/net/src/sim_server/mod.rs:458-473`. The ack, the
  client's sent inputs, its known selection and the server's events each carry the case of an input that never
  applies. Target: `InputAck.applied: Vec<Tick>`, `Landing { Expected, Applied }`, `acknowledge(first, &[Tick])`,
  and the event `InputNeverApplied` deleted. Test: `input_ack.rs:59`'s table loses its `None` rows and keeps the
  refusal of ticks out of order.
- [ ] `network/net/src/sim_client/mod.rs:805-808`. The comment on the client's hold of an input past the lead says
  such an input "is logged as early and never applies". Target: the comment says the server refuses its packet and
  ends the link, so the orders wait for the server; the hold stays as it is.

## Batch 72: Session files and edges

Area: Networking. Removes: R2, R7, R8, R9.

Files: `network/net/src/sim_client/mod.rs` → `join_link.rs`, `pending_orders.rs`, `predicted_tick.rs`,
`received_tick.rs`, `client_reports.rs`; `network/net/src/sim_server/mod.rs` → `input_record.rs`, `sim_tick_run.rs`,
`journal_commands.rs`, `server_reports.rs`; `network/net/src/{local_pace,udp_links}.rs`,
`network/net/src/local/local_server`
Needs: Batch 4 (Checked counts); Batch 18 (Server session state); Batch 52 (Server messages and client state); Batch 71 (Early inputs are refused)
It splits the two files, so it follows every batch that edits them by line.
- [ ] `network/net/src/sim_client/mod.rs` (998 lines), `network/net/src/sim_server/mod.rs` (593 lines). Each holds six
  or seven responsibilities; a child reaches into its parent's private items (`use crate::sim_server::{FrameStart,
  SimServerPlugin, replayed}`), the crate's one cycle; `send_orders` takes fourteen parameters under an `expect`;
  about twenty systems are free functions where the project's rule makes them associated functions of their module's
  type. Target: the files above, each one type with its systems; `OrderSend`; `mod.rs` keeps the plugin's wiring.
- [ ] `network/net/src/sim_client/mod.rs:141,163,204-276,798-815`. (suspected) `PendingOrders(Vec<Pending>)` has no
  bound and fills while the client watches or waits to rejoin, so a rejoin sends orders issued up to three minutes
  before. Target: `PendingOrders` with its `max`; the UI's push systems in a set gated by `is_playing`. Tests: no
  order is pushed while the client watches; a push past `max` drops the oldest.
- [ ] `network/net/src/local_pace.rs:65-74`, `network/net/src/sim_server/server_match.rs:259-272`.
  `Time<Virtual>::max_delta` has two writers, one scaling the other's result in integer nanoseconds: on the client the
  bound is Bevy's 250 ms scaled (7.5 ticks at 30 Hz, and 250,000,000 → 124,999,995 → 249,999,997 over one round trip
  of speed), so it differs from the server's nine ticks. Target: `frame_most(rate)`, called at the begin, by
  `Paced::apply` and by the client plugin. Test: the bound after a change of speed and back, as an exact duration,
  equal on both ends.
- [ ] `network/net/src/local/local_server/tests.rs:46-51,131-147,185-221`, `mod.rs:104-160`,
  `network/net/src/udp_links.rs:71`. The local server's one test (0.76 s) sleeps 2 ms a frame under a 10 s wall-clock
  deadline, because `LocalServer::start` always spawns a thread on real time. Target: `LocalServer::app`; the play
  test steps it on a driven source; one short test keeps the thread, the stop flag and the drop.

## Batch 73: One store for what every stage writes

Area: The importer's conversion. Removes: R4, R2.

Files: `apps/import/src/zero_hour/loss_log.rs`, `apps/import/src/zero_hour/dropped.rs`,
`apps/import/src/zero_hour/import_loss.rs`, `apps/import/src/zero_hour/modifiers.rs`,
`apps/import/src/zero_hour/stores.rs`, `apps/import/src/zero_hour/mod.rs`,
`apps/import/src/zero_hour/game_write/mod.rs`, `apps/import/src/zero_hour/rules_package/mod.rs`, the `mod.rs` of each
stage beside them, `session/client-files/src/effects_file/mod.rs`,
`source/checks/zero-hour-check/src/import_check.rs`, `docs/design/09-zero-hour.md`
Needs: Batch 30 (Identity before content in weapons and buttons); Batch 31 (A fault of one object is a drop cause)
A new stage then cannot forget its losses, its modifiers' clash or its entry shape; it follows the two batches
whose stage code it rewrites.
- [ ] `apps/import/src/zero_hour/game_write/mod.rs:267-282`, `:362-367`, `:445-460`,
  `apps/import/src/zero_hour/dropped.rs`. A stage reports a loss by one of seven carriers, and `write` wraps them
  by twelve `extend` calls in an order that is not the stages', which `Imported`'s doc promises
  (`apps/import/src/zero_hour/mod.rs:106-108`); each `Losses` removes repeats alone. Target: `LossLog` in
  `Stores`; `Losses<C>` deleted. Test: `drop(a)`, `drop(b)`, `drop(a)` then `finish()` is `[a, b]`; the fixture
  import's losses name its looks' before its maps' before its buttons'.
- [ ] `apps/import/src/zero_hour/upgrade_import/mod.rs:158`. A dropped module's loss packs the object and the
  module's class into one name by `format!`. Target: `ImportLoss::UpgradeModule`. Test: the case of a dropped
  module expects its object, its class and its cause as three fields.
- [ ] `apps/import/src/zero_hour/combat_import/mod.rs:127`, `apps/import/src/zero_hour/upgrade_import/mod.rs:46`,
  `apps/import/src/zero_hour/contain_import/mod.rs:53`,
  `apps/import/src/zero_hour/production_import/power_cast.rs:43`,
  `apps/import/src/zero_hour/veterancy_import/mod.rs:53`, `apps/import/src/zero_hour/mover_import/mod.rs:56`,
  `apps/import/src/zero_hour/second_life_import/mod.rs:24`, `apps/import/src/zero_hour/energy_import/mod.rs:34`,
  `apps/import/src/zero_hour/propaganda_import/mod.rs:46`,
  `apps/import/src/zero_hour/rules_package/mod.rs:431-501`. Nine write-only structs repeat fields of
  `ModifierData`, and their clash is found last, after every other file is written, by a ten-way chain with a
  label string for each source. Target: `ImportedModifier` and `Modifiers`;
  a science's modifier is its power's, which `ScienceImport` inserts from production's, or an empty one. Test: an
  upgrade and a science of one name give `ModifierClash` of that name, `Upgrade` and `Science`;
  `ImportedModifier::default()` writes an empty table, and one of a tag alone writes `tags` alone.
- [ ] `apps/import/src/zero_hour/rules_package/mod.rs:233-240`, `:394-400`, `:475-494`. The actions of five
  sources merge by `collect`, where a second id replaces the first, under a `debug_assert!` that covers four of
  them. Target: the decision *Actions merge by one checked insert*. Test: two sources of one id panic with "an
  action id is one kind's".
- [ ] `apps/import/src/zero_hour/production_import/mod.rs:157`, `apps/import/src/zero_hour/combat_import/mod.rs:181`,
  `apps/import/src/zero_hour/upgrade_import/mod.rs:113`, `apps/import/src/zero_hour/propaganda_import/mod.rs:81`,
  `apps/import/src/zero_hour/energy_import/mod.rs:47`, `apps/import/src/zero_hour/veterancy_import/mod.rs:81`,
  `apps/import/src/zero_hour/contain_import/mod.rs:71`, `apps/import/src/zero_hour/science_import/mod.rs:92`.
  Eight stages do one job through six shapes: a context struct, loose arguments, a sources struct,
  `impl IntoIterator` once and `impl Iterator` four times for the types. Target: the entry of
  `Stores`; `ProductionCx` holds `rules`, `names` and `stores`. No new test.
- [ ] `apps/import/src/zero_hour/effects_import/mod.rs:186`, `apps/import/src/zero_hour/game_write/mod.rs:697`.
  The effects file takes a copy of the sounds known when it is built, and `add_sounds` adds all of them again
  later. Target: `EffectsImport::finish(self, sounds) -> Result<EffectsFile, EffectsError>` builds the file once;
  `EffectsFile::add_sounds` (`session/client-files/src/effects_file/mod.rs:112`), then with no caller, is deleted.
- [ ] `docs/design/09-zero-hour.md`. *The stages give a type's sections to one store* names the additions alone.
  Target: it names the losses and the modifiers too.

## Batch 74: A name is claimed once

Area: The importer's conversion. Removes: R4, R3, R8.

Files: `apps/import/src/zero_hour/name_book.rs`, `apps/import/src/zero_hour/error.rs`,
`apps/import/src/zero_hour/upgrade_tag.rs`, `apps/import/src/zero_hour/portable_structure.rs`,
`apps/import/src/zero_hour/import_name/mod.rs`, `apps/import/src/zero_hour/science_import/mod.rs`,
`apps/import/src/zero_hour/combat_import/mod.rs`, `apps/import/src/zero_hour/upgrade_import/mod.rs`,
`apps/import/src/zero_hour/propaganda_import/mod.rs`, `apps/import/src/zero_hour/effects_import/mod.rs`,
`apps/import/src/zero_hour/sound_import/mod.rs`, `apps/import/src/zero_hour/veterancy_import/mod.rs`,
`apps/import/src/zero_hour/production_import/mod.rs`, `docs/design/09-zero-hour.md`
Needs: Batch 73 (One store for what every stage writes)
It makes the clash of two folded names one check no stage can skip; `Stores` carries the book.
- [ ] `apps/import/src/zero_hour/science_import/mod.rs:156`. **(suspected)** `ScienceIni` keys its sciences by
  their exact names, and `if import.perks.contains_key(&perk) { continue; }` merges two that fold to one declared
  name into the first, where every other kind fails the import. First step, the test: sciences `SCIENCE_Red-Guard`
  and `SCIENCE_Red_Guard`, both needed, give one perk today. Target: `NameBook::sciences`. Test: the same input
  gives `NameClash` of `NameKind::Science` with both originals.
- [ ] `apps/import/src/zero_hour/combat_import/mod.rs:203`, `:335`,
  `apps/import/src/zero_hour/upgrade_import/mod.rs:127`, `:174`,
  `apps/import/src/zero_hour/effects_import/mod.rs:400`,
  `apps/import/src/zero_hour/sound_import/mod.rs:202`.
  Names of seven kinds are converted at some forty call sites of `ImportName::latin` and checked at six, by four
  error shapes; an upgrade's name is converted in four files. Target: `Names::claim`; `ArmorName`, `UpgradeName` and
  `WeaponName` leave `ZeroHourError`; the weapon insert, whose key now holds all that decides it, asserts. Test:
  for each `NameKind`, two originals that differ in case, and two that differ in `-` against `_`, give
  `NameClash` of that kind with both; one original claimed twice gives one name.
- [ ] `docs/design/09-zero-hour.md`. No decision says where a name is converted. Target: the decision *A name is
  claimed once*.

## Batch 75: An owned search order

Area: The deterministic core and the test harness. Removes: R7, R5.

Files: `sim/geometry/src/{grid_search.rs, grid_order.rs, lib.rs}`, `capabilities/navigation/src/{search_order.rs,
navigation_book.rs, navigation_column.rs, lib.rs}`, `capabilities/mode/src/mode_api.rs`,
`capabilities/production/src/build_places.rs`
Needs: nothing
No tick sorts the search table and no state is global; it stands apart as it crosses three capabilities.
- [ ] `sim/geometry/src/grid_search.rs:11`, `:58` to `:60`. A global `LazyLock` holds 51,433 steps, 206 KB estimated,
  sorted on first use; `navigation_book.rs:46` calls `prepare`, and a match with no navigation book that runs the
  script call of `mode_api.rs:738` sorts inside a tick. Target: `GridOrder` and `SearchOrder`; `nearest` takes the
  order; `NavigationColumn::room_near` gains `order: &GridOrder` before `search`; the mode's call frame carries the
  borrow beside its `bodies`; `BuildPlaces` gains `Res<SearchOrder>`; `prepare` and its call are deleted. Test: the
  global's test moves: `GridOrder::new().steps().len() == 51_433`, the first step `[0, 0]`; the flood test of
  `navigation_column.rs:320` passes an order it builds.

## Batch 76: Core housekeeping

Area: The deterministic core and the test harness. Removes: R9, R4, R8.

Files: `sim/sim/src/state_registry/`, `sim/geometry/src/polygon/mod.rs`, `sim/math/src/` test files,
`sim/schedule/` to `base/schedule/`, `source/Cargo.toml`
Needs: Batch 1 (Harness matches pay for what they check)
Structure with no change of behaviour; last, and after the batch that edits `state_registry/mod.rs`.
- [ ] `sim/sim/src/state_registry/mod.rs:1` to `:895`. One file holds the hash, the snapshot, the restore with its
  checks, the delta and the table of types. Target: the four files of LAYOUT; no item changes its body. Test: none
  added; the crate's tests pass.
- [ ] `sim/geometry/src/polygon/mod.rs:60` to `:91`. `holds_inside` tests every edge for the point, then `holds`
  walks them again, up to 4,096 edges twice. Target: `Side` and `side`. Test: on a square, its center is `Inside`, a
  corner and an edge's middle `Edge`, a point a bit outside `Outside`; `holds` and `holds_inside` agree with it.
- [ ] `sim/math/src/num/tests.rs:420`, `:545`, and the nine other `ProptestConfig::with_cases(CASES)`. Each run draws
  a new seed and a failure is written under the crate by proptest. Target: `cases::config()`; each case of
  `sim/math/proptest-regressions/vec3/tests.txt` becomes a written case of `vec3/tests.rs` and the folder is deleted.
  Test: the written cases; two runs draw the same inputs.
- [ ] `sim/schedule/src/schedule_ext/mod.rs:18`, `:27`. `make_strict` is public and has one caller, `strict`. Target:
  its body moves into `strict`. Test: the three tests of the crate pass.
- [ ] `source/crates/sim/schedule/`. The proxy sits under `sim/` and is used by `base/app-threads` and
  `network/net-stepper`; the five other proxies sit in `base/`. Target: the folder moves to `base/schedule/` with its
  path in `source/Cargo.toml`; its root's float lint states its own reason. Test: the `rules` tests of the layers pass.

## Batch 77: Disk paths and platform files

Area: Files, packages and the base crates. Removes: R5, R4, R9, R8.

Files: `session/package-disk/src/{package_dir/mod.rs,package_writer/mod.rs,tree_dir.rs}`,
`session/package-format/src/{file_index/mod.rs,content_hash.rs}`, `base/common/src/content_hasher.rs`,
`base/store/src/input_file/mod.rs`, `base/platform/src/{unix.rs,linux.rs,macos.rs,windows.rs,no_follow.rs,
shared_port/mod.rs}`, `docs/design/05-protocol-spec.md`
Needs: Batch 20 (The mode is built whole)
Each read and each written file costs the calls it needs and no more; it follows the batch that edits `package_dir`.
- [ ] `session/package-disk/src/package_dir/mod.rs:63-67`, `146-151`, `package_writer/mod.rs:49-52`,
  `tree_dir.rs:83-87`, `129-133`. One fold of a path's names onto a root is written five times, a `PathBuf` a name.
  Target: `PackageDir::path_of`, one buffer reserved for the path's length. Test: `path_of("root", "a/b/c.toml")` is
  `root/a/b/c.toml` by `Path::join` of each name.
- [ ] `session/package-format/src/file_index/mod.rs:198`. `check_paths` lowercases every prefix of every path, an
  estimated N·(d + 1) `String`s for N files at depth d. Target: a prefix equal to the previous path's prefix of the
  same length is skipped. Test: the existing case tests; an index of `a/b/x` and `a/b/y` still refuses `A/b/z`.
- [ ] `base/store/src/input_file/mod.rs:139-162`. Each read of a file makes `lstat`, `open`, `fstat`, one call more
  than the no-follow open needs on Unix. Target: `NoFollowOpen`. Test: per OS, a link gives `ReadError::Link`, a
  directory and a pipe `ReadError::NotFile`, a file its metadata.
- [ ] `base/platform/src/unix.rs:43-111`. The macOS debug split sits under `cfg(target_os)` inside the Unix file.
  Target: `linux.rs`, `macos.rs`. Test: none new.
- [ ] `base/platform/src/windows.rs:122-141`. Each created file opens the process token and parses an SDDL string,
  five Win32 calls, counted in the code, for each file an import writes. Target: `UserOnlyDescriptors`. Test: two
  files created in a row carry the same owner-only descriptor.
- [ ] `base/platform/src/shared_port/mod.rs`. `SharedPort` wraps its socket behind `socket()` while `DualStack::bind`
  returns the socket. Target: `SharedPort::bind` returning `UdpSocket`. Test: the existing bind tests.
- [ ] `docs/design/05-protocol-spec.md:25`. The specification's path grammar is narrower than `PackagePath::parse`,
  so a writer built from it makes indexes this reader refuses. Target: the bullet states the code's grammar:
  printable ASCII, none of `\ : * ? " < > |`, no name ending in a dot or a space, no Windows device name. Test: none.
- [ ] `session/package-format/src/content_hash.rs:24-31`. The streaming SHA-256 lives apart from `common`, which
  states it holds the hashers. Target: `common::ContentHasher`. Test: its digest of three pieces equals
  `ContentHash::of` of their concatenation.

## Batch 78: Checked ways in

Area: Files, packages and the base crates. Removes: R2, R4.

Files: `session/client-files/src/{ktx2_image.rs,texture_levels.rs,terrain_file/mod.rs,client_units/mod.rs,
effects_file/mod.rs,keys_file.rs}`, `base/codec/src/{toml_table/mod.rs,toml_value.rs}`,
`base/log/src/{log_line/mod.rs,log_record/mod.rs}`, and their callers in `apps/import`, `apps/client`,
`capabilities/core/declarations`, `session/host`
Needs: nothing
Wide and mechanical, so it goes last: each public way in fails the same way in every build and exists once.
- [ ] `session/client-files/src/ktx2_image.rs:41-46`, `texture_levels.rs:41`, `terrain_file/mod.rs:187-190`. Three
  public functions check their input by `debug_assert!` alone: a release build writes wrong offsets, returns a
  texture of no level, or wraps `columns - 1`. Target: `assert_eq!` in `encode`, `levels: NonZeroU32`,
  `checked_sub` in `TerrainQuads::fits`. Test: `fits(0, 5)` and `fits(5, 0)` are `false`; `encode` of a level one
  byte short panics.
- [ ] `session/client-files/src/client_units/mod.rs:36-73`. `new` checks three maps and `with_actions` adds a fourth
  unchecked. Target: `ClientUnitsFields`. Test: the cases of `new`, built from one fields value.
- [ ] `session/client-files/src/effects_file/mod.rs:54-147`. A file's validity is spread over `new`, `set_wrecks`,
  `set_treads` and `add_sounds`, which `Deserialize` and the importer call in order. Target: `EffectsFields`,
  `Deserialize` through it. Test: each refusal of the four functions, from `EffectsFile::new` alone.
- [ ] `base/codec/src/toml_table/mod.rs:25`, `base/log/src/log_line/mod.rs:42`, `log_record/mod.rs:99`. Three
  lookups return `Option<Result<…>>`. Target: `Result<Option<T>, E>`. Test: an absent key gives `Ok(None)`, a
  present key of the wrong type its error.
- [ ] `session/client-files/src/keys_file.rs:169-206`. A `keys!` macro declares `Key::ALL` and `Key::name`, which the
  derives `EnumAll` and `EnumIdents` already give. Target: the two derives. Test: `Key::ALL.len()` and each name, as
  the macro's tests state them.
- [ ] `session/client-files/src/texture_levels.rs:71-84`. `data` regrows a level at a time though the sum of the
  levels' lengths is known. Target: one `reserve_exact` before the loop. Test: none new.
- [ ] `base/codec/src/toml_value.rs:25-27`. `strings` carries the doc line of `read`, which has none. Target: the line
  moves to `read`. Test: none.

## Batch 79: Script limits are built checked

Area: The script host and the declarations. Removes: R2, R4.

Files: `capabilities/core/script/src/scripts/script_limits.rs`,
`capabilities/core/script/src/scripts/script_budgets.rs`, `capabilities/core/script/src/lib.rs`,
`capabilities/core/units/src/scripts.rs`, `session/package/src/mode_packages/mode_base.rs`,
`session/host/src/server/bot_driver.rs`, `apps/import/src/zero_hour/rules_package/mod.rs`,
`test/harness/src/bench/match_build.rs`, the test files of the second item
Needs: nothing
It makes "each budget holds a whole call" true of every `ScriptLimits`, for the importer and the tests as for a
manifest; it touches no file of the two batches before it.
- [ ] `capabilities/core/script/src/scripts/script_limits.rs:13-22,30-33,36-86,96-101`. The four fields are public and
  the rule its doc states is checked by the hand-written `Deserialize` alone, so a literal builds limits whose budget
  cannot hold a call its limit allows, which the doc says no limits do. Target: `ScriptLimits`, `ScriptLimitsData` and
  `LimitsError` as DATA gives them, `ROOMY` a `const` through `new`, `capabilities/core/script/src/lib.rs` exporting the
  two new names. Test: a unit test in the file: `new` of `per_call` 10 with `player` 10, `think` 10, `mode` 10 is `Ok`,
  and with each budget at 9 in turn is `Err(LimitsError::BudgetUnderCall)`, three cases;
  `test/test-packages/tests/mode_package/data.rs:264,273` hold unchanged.
- [ ] `apps/import/src/zero_hour/rules_package/mod.rs:171`, `session/runner/tests/mode/damage.rs:248`,
  `session/runner/tests/mode/rules_scripts.rs:122`, `session/runner/tests/mode/budgets.rs:23,62,115,205`,
  `capabilities/capabilities/src/release/tests/mod.rs:106,157`,
  `capabilities/capabilities/tests/abilities/timing.rs:636`, `capabilities/capabilities/tests/orders/mod.rs:1185`,
  `session/runner/tests/mode/mod.rs:321`. One production literal and ten test literals build the limits field by field,
  and one test destructures them. Target: each is `ScriptLimits::new(ScriptLimitsData { … })` with `expect` or `unwrap`,
  a literal that had `..ScriptLimits::ROOMY` has `..ScriptLimits::ROOMY.into()`, and the destructuring reads
  `ScriptLimitsData::from(limits)`; the readers at `capabilities/core/script/src/scripts/script_budgets.rs:26-36`,
  `capabilities/core/units/src/scripts.rs:68`, `session/package/src/mode_packages/mode_base.rs:59`,
  `session/host/src/server/bot_driver.rs:55`, `test/harness/src/bench/match_build.rs:27`,
  `capabilities/capabilities/tests/abilities/casts.rs:733` and
  `capabilities/capabilities/tests/abilities/timing.rs:637,686,695` call the accessors. Test: none new; every literal
  holds whole calls today, so each `unwrap` passes.

## Batch 80: A match's host is made by its ctx

Area: The script host and the declarations. Removes: R7, R8.

Files: `capabilities/core/script/src/script_host/mod.rs`, `capabilities/core/script/src/script_host/call_meter.rs`,
`capabilities/core/script/src/script_host/call_charge.rs`, `capabilities/core/script/src/script_host/tests.rs`,
`capabilities/core/script/src/scripts/ctx.rs`, `capabilities/core/script/src/scripts/view/mod.rs`,
`capabilities/core/script/src/scripts/view/target_index/mod.rs`,
`capabilities/core/script/src/scripts/view/target_index/tests.rs`, `capabilities/core/script/src/scripts/bench.rs`,
`capabilities/core/script/src/lib.rs`, `capabilities/core/units/src/scripts.rs`, `docs/design/02-engine-core.md`
Needs: Batch 35 (Script state owns its values); Batch 79 (Script limits are built checked)
It gives a call's count one owner shape and measures the host a match runs; it follows the two batches that edit
`capabilities/core/script/src/scripts/view/mod.rs` and `capabilities/core/units/src/scripts.rs`.
- [ ] `capabilities/core/script/src/script_host/mod.rs:79,89-107,163-178,193-195`,
  `capabilities/core/script/src/script_host/call_charge.rs:8`, `capabilities/core/script/src/scripts/ctx.rs:45-51`,
  `capabilities/core/script/src/scripts/view/mod.rs:74,100,122-125`. A call's count sits in two `Rc`s joined after
  construction: the host is built with an empty `RefCell<CallCharge>` and `Ctx::tag` swaps the view's counter in, so a
  host can be tagged and count nothing of its lists, and each progress callback borrows a cell to reach a cell. Target:
  `CallMeter`, `ScriptHost::metered`, `Ctx::host`, `View::meter`; `TargetIndex::find`, `visit` and `each_reached` take
  `&CallMeter`; `capabilities/core/units/src/scripts.rs:66-71` is `role.budgets().map(|setup|
  world.non_send::<Ctx>().host(setup.limits.per_call()))`. Test: in `capabilities/core/script/src/script_host/tests.rs`,
  a host of `ScriptHost::metered` with `per_call` 100 and a registered function that charges 60 steps on a clone of its
  meter: a hook that calls it twice and then binds a variable fails with the call limit, and a budget of 1000 has 900
  left, the call's limit and no more; `capabilities/core/script/src/scripts/view/target_index/tests.rs:128,197-200` read
  `meter.start(u64::MAX)` and `meter.spent()`.
- [ ] `capabilities/core/script/src/script_host/bench.rs:36-54`. The bench calls a host with no tag and an integer for
  `ctx`, so no case pays what each call of a match pays: the copy of the tag and a `Ctx` argument, two boxes each
  (estimated from the engine's value layout). Target: `capabilities/core/script/src/scripts/bench.rs` with the group
  `script_ctx` and the cases `call` and `handle`, the two of `script_host` on a host of `Ctx::host` with `(ctx.clone(),
  unit)` as arguments; ids `atomic/script_ctx/call` and `atomic/script_ctx/handle`. Test: none; `cargo benches --list`
  names both.
- [ ] `docs/design/02-engine-core.md:286`. After *A list costs a step a row*, the design does not say who owns a call's
  count or in what order the three script resources are built. Target: the bullet *A match's host is made by its ctx* as
  DECISIONS gives it. Test: the `rules` test of citations passes.

## Batch 81: A member's argument kinds are one field

Area: The script host and the declarations. Removes: R4.

Files: `capabilities/core/script/src/scripts/member_decl.rs`, `capabilities/core/script/src/scripts/script_api/mod.rs`,
`capabilities/core/script/src/scripts/script_api/api_member.rs`,
`capabilities/core/script/src/scripts/script_facts/mod.rs`, `capabilities/capabilities/tests/scripts/script_api.rs`
Needs: Batch 41 (Script facts follow the script)
It leaves one spelling of what a form's arguments name; it is last as the smallest, after the batch that moves a file it
edits.
- [ ] `capabilities/core/script/src/scripts/member_decl.rs:29-30,53-56,117-118,163-175`. `MemberDecl` holds `names` and
  `enums` as two fields beside `ArgKinds`, the struct of exactly those two, and converts between them with `with_args`
  and `args()`, so each reader picks a spelling. Target: `MemberDecl.args`;
  `capabilities/core/script/src/scripts/script_api/mod.rs:274-275` merges `held.decl.args.names` and `.enums`,
  `:278,:289` stand, `capabilities/core/script/src/scripts/script_api/api_member.rs:62,68` read `spec.args.names` and
  `spec.args.enums`, `capabilities/core/script/src/scripts/script_facts.rs:361` and
  `capabilities/capabilities/tests/scripts/script_api.rs:392,549` read `.args`. Test: none new, a rename the bindings'
  agreement assert at `capabilities/core/script/src/scripts/script_api/mod.rs:277-282` and the generated API reference
  hold.

## Batch 82: One spawn value

Area: Units, players and visibility. Removes: R2, R4.

Files: `capabilities/core/units/src/spawn_at.rs`, `capabilities/core/units/src/unit_core.rs`,
`capabilities/core/units/src/spawner.rs`, `capabilities/core/units/src/spawn.rs`,
`capabilities/core/units/src/tag_book/mod.rs`, `capabilities/core/units/src/lib.rs`,
`capabilities/core/deliveries/src/delivery_spawner.rs`, `capabilities/core/actions/src/spawn_effect_data.rs`,
`capabilities/mode/src/lib.rs`, `capabilities/mode/src/spawn_group.rs`, `capabilities/mode/src/mode_api.rs`,
`capabilities/production/src/trains.rs`, `capabilities/production/src/construction/mod.rs`,
`capabilities/interaction/src/containers.rs`, `capabilities/capabilities/src/bench/gather.rs`,
`capabilities/capabilities/tests/units/`, `docs/design/04-capabilities/00-overview.md`
Needs: nothing
Holds the rule that an owner plays for its team at every spawn; after the bugs, as seven crates call the signature.
- [ ] `capabilities/core/units/src/spawn_at.rs:14-40`, `capabilities/core/units/src/unit_core.rs:26-104`. `SpawnAt`
  and `UnitCore` are the same seven fields but the owner's type, and `Allegiance` is the pair a third time; the
  rule that an owner plays for its team is checked at one script call and at a restore, so a capability that takes
  the team from one unit and the owner from another spawns a pair only the next restore refuses. Target: `SpawnAt`
  with `side` and `SpawnAt::spawn`; `Spawner::place` and `DeliverySpawner::spawn` call it; each caller passes the
  `Allegiance` it holds or builds one from the two parts it read; `ModeRefusal::PlayerOffTeam` stays, as a script's
  input is an error; line 103 of 00-overview.md names `SpawnAt::spawn`. Test: a spawn of an owner of slot 0 on the
  other team panics with "a unit's owner plays for its team"; a fixture that spawned such a pair names the slot's
  own team.
- [ ] `capabilities/core/units/src/unit_core.rs:62-65`, `capabilities/core/units/src/tag_book/mod.rs:37-57`. The
  spawn builds a whole `UnitTags` to learn "is an avatar", and the hook of the same write builds it again and holds
  the rule a second time. Target: `TagBook::is_avatar`, as `self.own(unit_type).contains(Avatar::TAG.tag())`,
  called by both. Test, extending `capabilities/capabilities/tests/units/tag_book.rs`: a type tagged `avatar` gives
  `true`, a type of other tags `false`, a type the book was not given `false`.

## Batch 83: Value contracts

Area: Units, players and visibility. Removes: R2.

Files: `capabilities/core/units/src/meter.rs`, `capabilities/core/units/src/pool_cost.rs`,
`capabilities/core/units/src/unit_types.rs`, `capabilities/core/units/src/unit_type_book.rs`,
`capabilities/core/players/src/player_resources.rs`, `session/host/src/console/match_console/mod.rs`,
`capabilities/capabilities/src/match_probe/mod.rs`
Needs: nothing
Makes a caller's sign error the same in every build, for the five crates that hold a `Meter`.
- [ ] `capabilities/core/units/src/meter.rs:53-62,79-101`. `add` and `take` check "not negative" in debug only; in
  the builds that ship `add` of a negative skips the lower clamp and `take` of a negative the upper, so
  `0 <= current <= max` breaks and the next restore refuses the server's own snapshot. Target: `Meter::add` as
  `checked_add` then `clamp(0, max)`, an overflow giving `max`; `Meter::take` as `checked_sub` then the same;
  `set_max` asserts in every build. Test, in `a_meter_holds_0_to_its_positive_max`: from 5 of 10, `add(-3)` leaves
  2 and `add(-9)` leaves 0; from 5 of 10, `take(-3)` returns -3 and leaves 8, `take(-9)` returns -2 and leaves 10,
  `take(Num::MIN)` leaves 10; `set_max(Num::ZERO)` panics.
- [ ] `capabilities/core/units/src/pool_cost.rs:12-20`, `capabilities/core/players/src/player_resources.rs:53-57,
  74-80`. A negative cost, a pool named twice, a payment not afforded and a negative gain are checked in debug only,
  and each leaves a silent wrong amount where it ships. Target: `assert!` in each. Test: one `should_panic` case
  each, with "a cost is not negative", "a pool is named once", "the player affords the cost", "a gain is none or
  more".
- [ ] `capabilities/core/units/src/unit_types.rs:80-94`, `capabilities/core/units/src/unit_type_book.rs:51`.
  `UnitTypes::load` is public in every build, called only by tests, and copies the shared name table through
  `Arc::make_mut`; `UnitTypeBook::types` hands out the pointer where callers read the table. Target: `load` inside
  the file's `internals` module; `types() -> &Names<UnitType>`, and a caller that names the pointer's type follows.
  Test: none, as no behavior changes.

## Batch 84: Orders and lookups

Area: Units, players and visibility. Removes: R2, R5.

Files: `capabilities/core/players/src/tick_commands.rs`, `capabilities/core/players/src/ordered_units.rs`,
`capabilities/core/units/src/player_units.rs`, `capabilities/capabilities/tests/players.rs`
Needs: nothing
Holds an order's owner check by visibility, and ends two searches that grow with the match.
- [ ] `capabilities/core/players/src/tick_commands.rs:43`, `capabilities/core/players/src/ordered_units.rs:70-80`.
  `TickCommand::units` is public beside `OrderedUnits`, whose doc says no system forgets whose the units are;
  `carriers` searches the rising `named` slice linearly for each spawn of each leader. Target: `pub(crate) units`;
  `named.binary_search(spawn).is_err()`. Test: a leader `l` with living spawns `s1 < s2` and an order that names
  `[l, s1]` gives `controlled` the ids `[s2, s1]`.
- [ ] `capabilities/core/units/src/player_units.rs:83-97`. `listed` is given the ids it wants and scans every living
  owned unit, testing each by `binary_search`: with U units and n ids, U log n where n lookups answer. Target:
  `PlayerUnits::index` and `listed` as a lookup of each id, then `out.dedup()`. Test: units `a < b < c < d`, `a` and
  `d` of slot 0, `b` of slot 1, `c` of slot 0 and `Dead`; `listed` of slot 0 with `[a, b, c, d, d]` and the id of no
  unit gives `[a, d]`.

## Batch 85: Step types

Area: Units, players and visibility. Removes: R4.

Files: `capabilities/core/units/src/move_step.rs`, `capabilities/core/units/src/turn_step.rs`,
`capabilities/core/units/src/accel_step.rs`, `capabilities/core/units/src/error.rs`,
`capabilities/core/units/src/unit_steps.rs`
Needs: Batch 39 (Distance in math)
Leaves one form for a checked number that a snapshot holds; it waits for the type `MoveStep` wraps.
- [ ] `capabilities/core/units/src/move_step.rs:17-87`, `capabilities/core/units/src/turn_step.rs`,
  `capabilities/core/units/src/accel_step.rs`. Each writes `new`, `get`, a hand-made `Deserialize` that refuses a
  negative, and the same test of it. Target: `MoveStep(Distance)` with a derived, transparent `Deserialize`;
  `TurnStep` and `AccelStep` keep their `Num` and take `serde(try_from = "Num", into = "Num")` over `new`, with
  `NegativeStep` as the error; `new` and `get` keep their signatures in all three. Test: one table in
  `capabilities/core/units/src/unit_steps.rs` in place of the three: for each type, the bytes of `-Num::EPSILON`
  decode to `BinaryError::REFUSED`, those of `Num::ONE` to `new(Num::ONE)`, and `new(Num::ONE)` encodes to the
  bytes of `Num::ONE`.

## Batch 86: Books of one pointer

Area: Actions and value types. Removes: R7.

Files: `capabilities/core/actions/src/action_book.rs`, `capabilities/core/actions/src/effect_list_book.rs`,
`capabilities/core/actions/src/actions_column.rs`, `session/bots/src/bot_script/bot_names.rs`
Needs: Batch 42 (Gates and bounds)
Each book is one table behind one pointer; last, as nothing a player sees changes.
- [ ] `capabilities/core/actions/src/action_book.rs:21-32,100-140`. Three `Arc`s and one more for each name hold what
  one load made, and `same` compares two of them. Costs 16 bytes of counts and an allocation for each named action
  (estimated), and three atomic increments a clone. Target: `ActionBook(Arc<ActionTable>)`, `NamedRun`;
  `session/bots/src/bot_script/bot_names.rs:143-145` makes its own list with `Arc::from(actions)` and takes an empty
  slice as the unknown name; `reopen` becomes `Arc::unwrap_or_clone`. Test: beside `ActionBook`, a book of `strike` and
  `bolt` in package 0 and `strike` in package 1: `actions_named("strike")` is ids `[0, 2]`, `"bolt"` is `[1]`, `"none"`
  is empty; a clone is `same`, a book built again from the same actions is not.
- [ ] `capabilities/core/actions/src/effect_list_book.rs:33-35,256-267`. Three `Arc`s hold the lists of one load.
  Target: `EffectListBook(Arc<EffectLists>)`; `pushed` clones the table once. Test: the lists of the existing
  `test/test-packages/tests/uses.rs:407` read the same.

## Batch 87: The stats' small shapes

Area: Stats, items and abilities. Removes: R3, R4, R5, R8.

Files: `capabilities/stats/src/{type_upgrades.rs,upgrade_grants.rs,player_grants.rs,refresh.rs,level.rs,stats_api.rs,stats_effect.rs}`,
`docs/design/04-capabilities/stats.md`
Needs: nothing
Removes a flag, a repeated block and a walk that finds nothing; after the batches that change behaviour.
- [ ] `capabilities/stats/src/type_upgrades.rs:20-28,96-126`. An upgrade is `triggers`, an `all` flag and an optional
  `below`; a hurt is written as all of no trigger. Target: `UpgradeTest`. Test: the crate's
  `an_upgrade_is_met_by_any_trigger_or_all_by_no_conflict_and_by_its_tags` over the three cases, `Any` of none never
  met, `All` of none met.
- [ ] `capabilities/stats/src/player_grants.rs:68-78`, `upgrade_grants.rs:60-70`. The same block opens both systems.
  Target: `Revisits::read_into`.
- [ ] `capabilities/stats/src/refresh.rs:122-133`. `LiveCarriers::forget` searches, reads the index and the query for
  each live change at each of a tick's refreshes, with or without a visit; estimated 2,000 such reads a tick for 200
  carried live changes. Target: `if visits.is_empty() { return; }` after `join_sources`; a gone source or carrier is
  forgotten at the next refresh that visits a unit. Test: none; the refresh's tests hold its results.
- [ ] `capabilities/stats/src/level.rs:109-114`. A decode by hand of a `NonZeroU32`. Target: `#[derive(Deserialize)]`
  beside `Serialize`, both transparent. Test: the crate's decode of level 0 still fails.
- [ ] `docs/design/04-capabilities/stats.md:36`, `capabilities/stats/src/stats_api.rs:15`, `stats_effect.rs:47`. The
  decision refuses a hold for want of room in "the eight bits", and `HoldSet` is a `u16` of nine holds; two doc comments
  name `ctx.remove`, registered as `remove_modifier`. Target: the document keeps its other reason, the repeated pass,
  and the comments take the registered name. The code stands.

## Batch 88: A weapon by its cases

Area: Combat, projectiles and interaction. Removes: R3, R4, R7.

Files: `capabilities/combat/src/{weapon/mod.rs,weapon/tests.rs,per_rank.rs,weapon_names.rs,combat_books.rs,lib.rs}`,
`capabilities/combat/src/{armor_book.rs,armor.rs,type_armor.rs,attacks.rs,damage_pass.rs,combat_effect.rs,armed.rs}`
Needs: Batch 2 (Bounds on streaks, riders and payloads)
A weapon the load's rule refuses can no longer be built; after the first batch, which changes the same file.
- [ ] `capabilities/combat/src/weapon/mod.rs:25-41`, `capabilities/combat/src/weapon_names.rs:204-236`. Nine options
  whose legal pairs a rule lists, and five loose `Box<[T]>` by rank. Target: `Weapon`, `Rate`, `WeaponDamage`,
  `WeaponDelivery`, `PerRank`; `rule` keeps `Delivery`, `Scatter` and `OuterBesideStat`, and `Splash`, `Speed`,
  `RateBonus` and `DamageBonus` are returned where `WeaponNames::weapon` builds the case each belongs to. Test:
  `weapon/tests.rs` builds each case and keeps its exact periods and amounts; each of those four data is still
  refused with its `CombatDataError`.
- [ ] `capabilities/combat/src/combat_books.rs:139-149`, `capabilities/combat/src/lib.rs:267`. The range bonus has
  two homes, the weapon's field and the book cloned from it. Target: `RangeBonus::book` from `AttackData`;
  `Weapon::range_bonuses` and the field go. Test: the range-bonus cases of the scan and the chase pass unchanged.
- [ ] `capabilities/combat/src/armor.rs:16`, `capabilities/combat/src/type_armor.rs:19-53`,
  `capabilities/combat/src/lib.rs:288`. Each armor is an `Arc<[Num]>` cloned into every unit type that names it,
  where the book is its one owner. Target: `ArmorBook`; `armored`, `choose_weapons`, `CombatEffect` and
  `Weapon::estimate` take `Armor<'_>`. Test: the armor cases of `armor.rs` and of
  `capabilities/capabilities/tests/combat/mod.rs` pass unchanged; two types of one armor hold one `ArmorId`.

## Batch 89: Riders and boarders apart

Area: Combat, projectiles and interaction. Removes: R2, R4, R5.

Files: `capabilities/interaction/src/{riders.rs,boarding.rs,containers.rs,entering.rs,use_orders.rs}`,
`capabilities/interaction/src/{enter_spec.rs,lib.rs}`,
`capabilities/capabilities/tests/interaction/riding.rs`, `docs/design/04-capabilities/interaction.md`
Needs: Batch 2 (Bounds on streaks, riders and payloads)
A replicated part stops carrying the server's landing notes; after the first batch, which rewrites `Riders::check`.
- [ ] `capabilities/interaction/src/riders.rs:31-37`, `:170-207`, `capabilities/interaction/src/containers.rs:425-481`,
  `capabilities/interaction/src/use_orders.rs:42-51`. `boarders` and `lands` live in `Riders`, so `land` writes
  through `bypass_change_detection` and keeps `changed` by hand over six branches, so that the part is not sent
  each tick. Target: `Boarding`, declared as `Riders` is at `capabilities/interaction/src/lib.rs:185-187` but not
  timed; `land` writes it plainly, and a flier wants the ground when `!boarding.is_empty() || riders.any_leaves()`.
  Test: `a_flier_lands_for_its_riders_and_climbs_once_none_waits` also finds `Riders` unchanged, by its change
  tick, while a boarder walks to the flier; a restore keeps `Boarding`, and refuses one boarder twice. The decision
  joins interaction.md.
- [ ] `capabilities/interaction/src/containers.rs:200-208`. An attack order to an assault transport collects a
  `Vec<StableId>` to call `let_out` for each. Target: `Riders::let_out_each`. Test:
  `an_assault_transports_attack_lets_out_each_rider_above_its_share_of_life` passes unchanged.
- [ ] `capabilities/interaction/src/enter_spec.rs:79-97`, `:137-231`, `:289-305`. `EnterSpec::book` fills the struct
  by a literal and only tests use the builder, whose `build` asserts what `enter_rule` returns as an error.
  Target: `EnterSpecBuilder` in a gated `internals` of its file, its `debug_assert!` removed. Test: none new.

## Batch 90: The passes' repeated work

Area: Combat, projectiles and interaction. Removes: R5, R6.

Files: `capabilities/combat/src/{damage_pass.rs,attacks.rs,combat_column.rs,recent_attackers.rs,combat_api.rs}`,
`capabilities/combat/src/{combat_book/mod.rs,mode_combat_data.rs}`, `docs/design/04-capabilities/combat.md`
Needs: Batch 88 (A weapon by its cases)
Work done again for each damage, attacker or read, and one list with no bound; after the batch that edits the same
systems.
- [ ] `capabilities/combat/src/damage_pass.rs:81-91`, `:444-452`. The attacker's record builds and keeps a
  `SystemState` to borrow one resource and one part. Target: the record inside
  `World::resource_scope::<EntityIndex, _>`, as `:402` scopes `ModifierBook`, with `world.get_mut::<RecentAttackers>`,
  and `DamageScratch` without `records`. Test: `the_pass_deals_damage_in_its_order_and_credits_the_kill` passes
  unchanged.
- [ ] `capabilities/combat/src/attacks.rs:403-413`, `:446`, `:502`, `:537`. `held_fit()` runs at three sites: an
  attacker that aims its body runs the exact reach test twice a tick, three times with a pre-attack. Target:
  `let held_fit = std::cell::LazyCell::new(|| …)`, read as `*held_fit`. Test: none new; the pre-attack and aim
  cases pass unchanged.
- [ ] `capabilities/combat/src/combat_column.rs:33-40`, `:59-66`, `:123-128`. `begin` rebuilds a sorted `Vec` of the
  types that stay, from a book that cannot change. Target: the column holds `deaths: Option<ById<UnitType,
  OnDeath>>`, cloned as `lives` is, and `stays` tests `deaths.get(unit_type) == Some(&OnDeath::Stay)`. Test: the
  script's `stays` case passes unchanged.
- [ ] `capabilities/combat/src/recent_attackers.rs:30-39`. The list drops an attacker only once it is gone, so a
  unit that lives long keeps every living unit that ever struck it, in state. Target, once the decision *A mode may
  bound how long a strike is remembered* is taken: `CombatBook::attackers_kept: Option<Ticks>`,
  `record(source, tick, index, kept)`, which drops the strikes older than `kept`, and a `CombatRefusal` for a longer
  window. Test: with `attackers_ms = 1000` at 30 Hz, a strike of tick 0 is kept as another attacker records at tick
  30 and gone as one records at tick 31; `recent_attackers(1001)` fails; with no bound both stay as today.

## Batch 91: One spawn batch, one static take

Area: Navigation, vision, areas and airfields. Removes: R5.

Files: `capabilities/core/units/src/{spawner.rs,spawn_callbacks.rs}`, `capabilities/mode/src/lib.rs`,
`capabilities/navigation/src/{lib.rs,room_making.rs,bench.rs}`,
`capabilities/{production,progression,stats,interaction,airfields}/src/` for each one's spawn callback,
`capabilities/capabilities/tests/navigation/boxes.rs`, `docs/design/02-engine-core.md`
Needs: nothing
A map of thousands of placed bodies starts with one update of the static index, not one a body.
- [ ] `capabilities/mode/src/lib.rs:472-491`, `capabilities/navigation/src/room_making.rs:39-98`,
  `capabilities/navigation/src/static_tracking.rs:62-91`. Each placed body that stands runs the whole tracking
  system: every static body copied, sorted and diffed, each walker kind's grid updated, every walker read.
  Estimated for 3,000 placed bodies: 4.5 million body copies and 3,000 sorts. Target: `SpawnBatch`; `Mode::start`
  wraps its loop in `Spawner::spawn_all` and takes each id through `batch.world()`; the six callbacks take
  `&[Entity]`, five as a loop over today's body; `Navigation::make_room` runs `StaticTrackingRun` once when the
  slice holds a body that stands, and `RoomMaking::make_room` moves, in stable-id order, each walker that
  `BodyIndex::any_near` finds a body of the slice to overlap. Test: a batch of a walker at `(0, 0, 0)` and boxes of
  half edge 1 at `(0.5, 0, 0)` and `(-0.5, 0, 0)` leaves the walker outside both with `BodyIndex::len() == 2`; a
  unit a placed body's callback spawns stands clear of a body placed after it. A new bench case
  `integration/pathing_grid/start`: 3,000 scattered boxes in one batch.
- [ ] `docs/design/02-engine-core.md`. *Spawn reactions run on the spawner's path* gains: a batch's reactions run
  after its last unit stands, each capability's once over the batch. No test.

## Batch 92: Static index on the body grid, line tests by row

Area: Navigation, vision, areas and airfields. Removes: R4, R5, R6.

Files: `sim/geometry/src/body_grid/{mod.rs,tests.rs,bench.rs}`,
`capabilities/navigation/src/body_index/{mod.rs,tests.rs,bench.rs}`,
`capabilities/navigation/src/{broadphase.rs,walk_check.rs,lib.rs,bench.rs,forced_moves.rs,fliers.rs,routing.rs}`,
`capabilities/navigation/src/{steering,route_planner,pathing_grid,collider}/mod.rs`
Needs: nothing
A line across the map costs its length and counts as work; one leveled grid of bodies in place of two.
- [ ] `capabilities/navigation/src/body_index/mod.rs:361-438`,
  `capabilities/navigation/src/route_planner/mod.rs:186-197`. A line test asks for the square round its whole
  segment, so a diagonal tests every static body of the layer, and `blocks_counting` adds nothing for it: a
  plan's first test, each smoothing test and each party member's tests cost up to every body for no work.
  Estimated at 3,000 bodies: 0.1 ms a map-wide line. Target:
  `BodyGrid::visit_along`, `Visited`, `LineTest`; `blocks_counting` adds `LineTest::work`. Test: in
  `sim/geometry/src/body_grid/tests.rs`, for seeded segments over circles and boxes of three sizes `visit_along`
  visits every body a check of all finds within `reach`, each once; over 4,096 circles of radius 1 on a 64 × 64
  lattice of 4 m the diagonal from `(0, 0)` to `(256, 256)` at reach 1 visits at most 192 bodies; a segment of one
  point visits what `visit_near` visits. In `capabilities/capabilities/tests/navigation/routing.rs`, beside
  `routes_wait_past_the_limit_of_work_in_the_order_asked`: a line past 40 bodies spends at least 40 of the limit.
- [ ] `capabilities/navigation/src/body_index/mod.rs:27-110`, `:205-294`. `BodyIndex` is a second leveled grid: its
  own 128-bit key, a whole body copied into up to four buckets, a row search without the guard of
  `sim/geometry/src/body_grid/mod.rs:164-179`, and a merge of every entry at each change. Target: `BodyIndex` over
  `BodyGrid`. Test: `capabilities/navigation/src/body_index/tests.rs` keeps its cases,
  `a_search_meets_exactly_the_bodies_whose_buckets_it_covers` restated as: `near` meets every body whose shape
  comes within `reach`, by a check of all; a new case fills a second index with the same bodies in two updates and
  compares each `near` as a sorted set. The cases `atomic/body_index/*`, `atomic/steering/*` and
  `integration/collision/*` run before and after, from two worktrees.

## Batch 93: A route budget every spender holds

Area: Navigation, vision, areas and airfields. Removes: R6, R7.

Files: `capabilities/navigation/src/{route_budget.rs,lib.rs,walking.rs,routing.rs,route_asks.rs,fliers.rs,forced_moves.rs,room_making.rs,navigation_effect.rs,navigation_book.rs,route.rs}`,
`capabilities/navigation/src/route_planner/{mod.rs,tests.rs,bench.rs}`, `capabilities/navigation/src/steering/mod.rs`,
`capabilities/capabilities/tests/navigation/{routing.rs,steering.rs}`, `docs/design/04-capabilities/navigation.md`
Needs: Batch 92 (Static index on the body grid, line tests by row)
The tick's route work has one counter with named spenders, and the steps aside stop at it.
- [ ] `capabilities/navigation/src/route_planner/mod.rs:59`, `:261-268`; `capabilities/navigation/src/lib.rs:421-438`;
  `capabilities/navigation/src/fliers.rs:201`, `:212`. `spent: AtomicU64` lets any holder of `&RoutePlanner` move
  the tick's counter, so no signature names a spender. Target: `RouteBudget`, `Scan`; `open_cell_of` takes
  `ResMut<RouteBudget>`, and `Navigation::open_cell` takes `&mut World`. Test:
  `routes_wait_past_the_limit_of_work_in_the_order_asked` passes unchanged; `RouteBudget::new(32)` after
  `count(31)` is not spent, and after `count(1)` more is.
- [ ] `capabilities/navigation/src/walking.rs:311-372`. The loop over `asides` floods up to 33 × 33 cells a friend,
  twice when the first place does not lead on, with no check of the limit: estimated at most 2,178 cell tests a
  friend, the friends without bound. `asides.sort_by_key(|aside| aside.id)` leaves ties in push order, which
  nothing states. Target: `if budget.is_spent() { break; }` before each aside;
  `sort_unstable_by_key(|aside| (aside.id, aside.by))`. Test: in
  `capabilities/capabilities/tests/navigation/steering.rs`, on a grid of 16 × 2 cells, so a limit of 32, with two
  idle friends on a walker's way: the first steps aside in the tick the limit is met and the second in the next.
- [ ] `capabilities/navigation/src/navigation_book.rs:28-30`. `Arc::new(…names().clone())` makes a second copy of
  the path names. Target: `paths.shared_names()`. Test: `Arc::ptr_eq` of the builder's result and
  `paths.shared_names()`.
- [ ] `capabilities/navigation/src/route.rs:518-539`. A restored route's places are checked and their count is
  not, and each mover reads every leg each tick. Target: `Route::check` also holds `waypoints.len()` at most the
  pathing grid's cells, where the match has one. Test: a snapshot whose route holds 17 waypoints on a 4 × 4 grid
  fails its restore, and one of 16 passes.
- [ ] `docs/design/04-capabilities/navigation.md`. *One work limit for every route* gains the line tests' work and
  the steps aside. No test.

## Batch 94: Collision pairs of a walker and another

Area: Navigation, vision, areas and airfields. Removes: R2, R3, R5.

Files: `capabilities/navigation/src/collider/{mod.rs,contact.rs,tests.rs}`,
`capabilities/navigation/src/{broadphase.rs,walking.rs,routing.rs,static_tracking.rs,forced_moves.rs,fliers.rs}`,
`capabilities/capabilities/tests/navigation/mod.rs`
Needs: Batch 92 (Static index on the body grid, line tests by row)
The collide stage's struct says what it holds, and its order comes from sorted keys.
- [ ] `capabilities/navigation/src/collider/mod.rs:27-44`, `:259-278`, `:308-313`;
  `capabilities/navigation/src/broadphase.rs:65`, `:130-131`. `movable` is true for every collider of the stage and
  false only in `Collider::fixed`, a whole collider with `Entity::PLACEHOLDER` and a made-up weight, team and gait
  for a static body; `radius()` panics for the box it may hold. Target: `Other`, `Collider::part`,
  `Collider::near(Placed, space)`. Test: `capabilities/navigation/src/collider/tests.rs` keeps its expected pushes,
  each static case through `Other::Fixed`; a walker of radius 1 at `(0, 0, 0)` against a fixed box of half edge 1
  at `(1.5, 0, 0)` moves 0.5 along −x.
- [ ] `capabilities/navigation/src/walking.rs:790-835`. `colliders.sort_unstable_by_key(|collider| collider.id)`
  swaps structs of about 200 bytes each tick, estimated. Target: `Ordered::sort` of the walkers' `Keyed`, then
  `colliders.extend` through `units.get(entity)`, as `capabilities/navigation/src/walking.rs:204` orders the steer.
  Test: none new; the collision tests hold the order, and `integration/collision/*` runs before and after.
- [ ] `capabilities/navigation/src/routing.rs:60`, `:99-102`, and the queries like them. Parts that `MoveStep`
  requires (`capabilities/navigation/src/lib.rs:229-235`) are read as `Option` and unwrapped by twelve
  `expect("a walker carries …")`. Target: `&mut AsideDepth`, `&mut Hemmed`, `&BrakedStep` and `&Leaving` in the
  query data, the queries filtered `With<MoveStep>`. Test: in `capabilities/capabilities/tests/navigation/mod.rs`,
  a spawned unit of a type that walks holds `ArrivedAt`, `AsideDepth`, `Hemmed`, `BrakedStep` and `Leaving`.

## Batch 95: Bounded script calls and the neutral scan

Area: Navigation, vision, areas and airfields. Removes: R5, R6.

Files: `capabilities/vision/src/{reveals.rs,refused_reveals.rs,vision_effect.rs,seeing.rs,lib.rs}`,
`capabilities/vision/src/fog/mod.rs`, `capabilities/navigation/src/navigation_column.rs`,
`capabilities/capabilities/tests/vision.rs`, `docs/design/04-capabilities/vision.md`
Needs: nothing
What a script can grow or ask without limit gets its bound.
- [ ] `capabilities/vision/src/reveals.rs:14`, `:26-28`; `capabilities/vision/src/vision_effect.rs:22-35`.
  `Reveals` grows by one a `ctx.reveal` with no most, and each tick scans all of them. Target: `Reveals::MOST`,
  `RefusedReveals`, set to 0 as `Seeing::see` starts. Test: 4,097 reveals queued in one tick leave 4,096 under way
  and `RefusedReveals` at 1; a snapshot of 4,097 fails `Reveals::check`.
- [ ] `capabilities/vision/src/seeing.rs:101-111`. For each unit that does not walk, each neutral viewer scans the
  players' query, and the unit's cell is computed twice: estimated up to 192,000 query items a tick for 3,000
  bodies, 8 teams and 8 players. Target: one pass of the players a unit folds the teams whose `ExploredCells` hold
  its cell into a `TeamSet`, which filters `neutral[team]`; `Fog::seen_by` returns the cell with the teams. Test:
  `a_neutral_unit_that_does_not_walk_is_seen_by_a_neutral_team_where_it_explored` gains a second player of the
  viewing team that explored nothing: the unit is still seen.
- [ ] `capabilities/navigation/src/navigation_column.rs:237-285`. `SearchFlood::of` tests `room` at every point of
  the disc, about 51,000 at 128 steps, and allocates two grids and a queue a call. Target: `SearchFlood`. Test:
  `a_flood_reaches_the_rooms_that_connect_to_the_searchs_edge` keeps its expectations through `connects`; on open
  ground at 8 steps a counter in `room` reads at most 9 for the center; a center walled one step out does not
  connect, and a second `connects` of it tests no room.
- [ ] `docs/design/04-capabilities/vision.md`. Add *The reveals have a most*, and to *A stage that costs what
  changed* that each unit's `SeenBy` is derived each stage, with its measurement. No test.

## Batch 96: Files by job, the sortie's step as a function

Area: Navigation, vision, areas and airfields. Removes: R8, R9.

Files: `capabilities/navigation/src/{walking.rs,steerings.rs,collisions.rs,lib.rs}`,
`capabilities/navigation/src/route_planner/{mod.rs,scans.rs,yield_place.rs}`,
`capabilities/airfields/src/{sortie.rs,sorties.rs}`, `capabilities/airfields/src/sortie/tests.rs`
Needs: Batch 7 (Airfield data checked at the load); Batch 93 (A route budget every spender holds); Batch 94 (Collision pairs of a walker and another)
Last, as it moves the code the batches before it change.
- [ ] `capabilities/navigation/src/walking.rs`, 985 lines; `capabilities/navigation/src/route_planner/mod.rs`, 856.
  One file holds pricing, steering, the step, collision and the bounds; the other the A*, three scans, the flood
  of a step aside and smoothing. Target: the files of LAYOUT. Test: none new, a move.
- [ ] `capabilities/airfields/src/sorties.rs:205-505`. `Sorties::step` is 300 lines that rehome, strand and step
  fifteen states, tested only through whole matches; no test names a state. Target: `SortieInputs`, `Home`,
  `SortieStep`, `Sortie::next`. Test: a table in `capabilities/airfields/src/sortie/tests.rs`, a row a transition:
  `Parked` with an order gives `Waiting`; `Waiting` with `runway_free` gives `ToPrep`, `RunwayAsk::Take` and a
  `Taxi` to `prep` at the taxi step, and without it stays; `Pause { until: 5 }` stays at tick 4 and gives `Roll` at
  5, and stays with no `move_step`; `Roll` not moving gives `FLYING` and `RunwayAsk::Release`; `Home` with
  `Home::Gone` gives `Stranded { at }`; `Flying`, empty, with a field gives `Home` and `route_to` its approach.

## Batch 97: Every capability reports its dropped orders

Area: Production, progression and orders. Removes: R4.

Files: `capabilities/core/players/src/{dropped_orders,lib}.rs`,
`capabilities/orders/src/{dropped_orders,order_drop_cause,unit_orders,lib}.rs`,
`capabilities/production/src/{production_orders,production_drop_cause,production_directive,sales,lib}.rs`,
`capabilities/progression/src/{learn_orders,progression_drop_cause,lib}.rs`,
`source/checks/zero-hour-check/src/{match_play,pins}.rs`, `docs/design/04-capabilities/control.md`,
`capabilities/capabilities/tests/{orders/mod.rs,production/orders.rs,progression.rs}`
Needs: Batch 28 (A unit leaves by one door)
Gives a host and a check the drops of every capability's orders, and one order of application; after the removal
batch, which rewrites the sale and the cancel it merges.
- [ ] `capabilities/orders/src/dropped_orders.rs:12-146`. The report of dropped orders lives in `orders`, so the two
  other capabilities that take a player's orders cannot write one. Target: `DroppedOrders<C>` in `players`, with
  `take` in place of the count of queued orders; `orders` keeps `OrderDropCause` and declares
  `d.report::<DroppedOrders<OrderDropCause>>()`. Test: in `players`, with `C = u8`: `open(p0, 0)`, `refuse(None, 7)`,
  `open(p0, 1)`, `take()`, `refuse(Some(id), 9)`, `close()` gives the entries `(0, None, 7, untaken)` and
  `(1, Some(id), 9, taken)`, and `untaken()` yields the first alone.
- [ ] `capabilities/production/src/production_orders.rs:90-193`, `sales.rs:47-107`. Three systems each walk the
  tick's commands and skip the others' variants; their refusals are silent `return`s, and two directives of one tick
  apply in the systems' order. Target: `ProductionOrders::apply::<S: TeamSight>`, added by `cx.by_role`, which
  matches the directive once and calls one associated function per variant, each returning
  `Result<(), ProductionDropCause>` per unit; `ProductionDirective::is_servers` names `Rally` and `Sell`, which a
  predicting form skips before it opens. Test: `[Sell, CancelTrain { place: 0 }]` in one tick on a producer with one
  entry of 30: its player gains 30 once and the cancel drops as `NoEntry`; `CancelTrain { place: 5 }` on a queue of
  one: `NoEntry`; a cancel at `i64::MAX`: `NoRoom` and the entry stays; a rally to an unseen unit: `Hidden`; a sale
  of a site: `NoSale`; an order none of whose units its player controls: `(None, NoUnit)`, untaken.
- [ ] `capabilities/progression/src/learn_orders.rs:33-94`. Two systems walk the commands, and a failed learn leaves
  no trace. Target: `LearnOrders::learn::<F: RoleForm>`, added by `cx.by_role`, whose perk arm a predicting form
  skips. Test: a `Learn` by a unit with no point: `(Some(unit), NotLearnable)`; two `LearnPerk` of a perk of cost 1
  in one tick with 1 point: the first is learned and the second drops as `(None, PerkRefused)`; a perk the mode
  lacks: `NoPerk`.
- [ ] `capabilities/orders/src/unit_orders.rs:105-113`. A group's walk leaves out each unit that does not walk with
  no drop, though the report holds a drop for each unit that drops its order. Target:
  `refuse(Some(id), OrderDropCause::NoWalker)` for each. Test: a move to a walker and a building orders the walker
  and gives `(Some(building), NoWalker)`, taken.
- [ ] `docs/design/04-capabilities/control.md`. The design names no report of drops. Target: the two bullets of
  DECISIONS on the report and the one system. Test: the citations test of `rules` passes.

## Batch 98: Supply has one count

Area: Production, progression and orders. Removes: R4, R5, R7.

Files: `capabilities/production/src/{production_column,supply_cost_book,lib}.rs`,
`capabilities/capabilities/tests/production/supply.rs`, `docs/design/04-capabilities/production.md`
Needs: Batch 3 (The queue's closed set and production's restored state)
Leaves `Holdings` the one counter of supply; after the batch that changes the same column.
- [ ] `capabilities/production/src/production_column.rs:171-184`, `:245-260`, `:304-324`,
  `supply_cost_book.rs:18-20`, `:59`. Supply is counted by `Holdings`, written to `PlayerSupply`, and counted again
  by the script column from its rows and a scan of every rider at each view's `begin`, with a copy of the costs that
  `Arc::ptr_eq` tells from another load's; power on the same column is read from `PlayerPower`. Target: the
  `ProductionColumn` and the `SupplyCostBook` of DATA. Test: in a mode whose unit costs 2 and whose train costs 1, a
  script's `supply_used` in the tick after a train queues is 3 and equals `PlayerSupply::used()`; the rider's case
  keeps its numbers; a mode of no supply reads `()`.
- [ ] `docs/design/04-capabilities/production.md`. Its supply decisions say the script reads a count of its own.
  Target: the decision *A script reads the supply its player holds*. Test: the citations test of `rules` passes.

## Batch 99: Lengths are distances

Area: Production, progression and orders. Removes: R1, R3.

Files: `capabilities/orders/src/{retaliate_data,mode_retaliation_data,retaliate,retaliation_book,retaliating,error}.rs`,
`capabilities/progression/src/{experience_data,experience_book}.rs`
Needs: Batch 39 (Distance in math)
Refuses a negative length where its text enters; late, as it waits for the type's move.
- [ ] `capabilities/orders/src/retaliate.rs:38`, `retaliation_book.rs:49-50`, `retaliate_data.rs:12-23`,
  `mode_retaliation_data.rs:13-27`. Four lengths are `Num`s that two books refuse below 0 with
  `RetaliationError::Negative`. Target: `Distance` in the data, the patches and the resolved rules. Test: a
  `[retaliation]` with `distance = -1` fails to decode and names the field; `distance = 0` loads.
- [ ] `capabilities/progression/src/experience_data.rs:129-134`, `experience_book.rs:46`. A share's `radius` is a
  `Num` refused below 0 by a guard in its `Deserialize`. Target: `Near { radius: Distance, .. }`. Test:
  `radius = -1` fails to decode; `radius = 0` gives a share to the units that touch the point.

## Batch 100: Production and progression laid out by concept

Area: Production, progression and orders. Removes: R8, R9.

Files: every file of `capabilities/production/src/` and `capabilities/progression/src/` that moves,
`capabilities/capabilities/tests/orders/*.rs`
Needs: Batch 3 (The queue's closed set and production's restored state); Batch 13 (Progression's totals and restored state); Batch 28 (A unit leaves by one door); Batch 51 (An order is announced where it is given); Batch 97 (Every capability reports its dropped orders); Batch 98 (Supply has one count); Batch 99 (Lengths are distances)
Moves files only, so it stands last and conflicts with nothing.
- [ ] `capabilities/production/src/lib.rs` (698 lines, 240 of them test helpers) and its 77 flat modules. The root
  holds the module's type, which nine modules name back, and no directory shows the four concepts the design names.
  Target: LAYOUT's `production.rs`, the four directories and the helpers beside their types. Test: the cycles test
  of `rules` passes with no entry for the crate.
- [ ] `capabilities/progression/src/{track_book,track_modifier_book,track_set,type_tracks,type_tracks_data}.rs`,
  `track_data/`. Two books and four files of one table lie among thirty others. Target: `tracks/`. Test: none.
- [ ] `capabilities/capabilities/tests/orders/mod.rs` (1,905 lines, 24 tests). Target: the four files of LAYOUT.
  Test: the same 24 tests run under their new paths.

## Batch 101: The mode's test seams take their names

Area: The mode and the capabilities facade. Removes: R2, R3, R4.

Files: `capabilities/mode/src/lib.rs`, `player_state.rs`, `mode_state.rs`, `session/runner/tests/mode/start.rs`,
`unit_state.rs`, `inputs.rs`, `progression.rs`, `match_end.rs`, `roles.rs`
Needs: nothing
Takes one test package's names out of a capability crate; small, and apart from the rules batch so each reviews alone.
- [ ] `capabilities/mode/src/lib.rs:578-580,649-650,723-767`. `Mode::pick` holds the choice `"hero"`,
  `tracked_state` the fields `phase`, `seen`, `count`, `inputs`, and `probe_as` the action `"strike"` and the
  modifier `"blessing"`, all names of `source/packages/test/engine/modes/hooks`. Target: `Mode::pick` with its
  choice, `ProbeRole`, `tracked_state` deleted with its callers on `Mode::field`. Test: none new; the callers in
  `session/runner/tests/mode/` pass `"hero"`, `ProbeRole::Action("strike")` and `ProbeRole::Modifier("blessing")`
  and assert what they asserted.
- [ ] `capabilities/mode/src/lib.rs:668`. `placed_units` returns `Vec<(u64, Vec3, usize, Option<PathEnd>)>`, a
  tuple of four that its tests write and slice by position, under a name that is the map's `PlacedUnit`. Target:
  `SpawnedUnit`, `Mode::spawned_units`. Test: none new; `start.rs`, `inputs.rs` and `match_end.rs` compare the
  same values as `SpawnedUnit`s.
- [ ] `capabilities/mode/src/lib.rs:252-296`. Six closures repeat one body for the two classes of the mode's state
  and the four of a player's, the player's `All` class forty lines below the other three. Target:
  `ModeState::spawned`, `PlayerState::spawned`, declared in one run. Test: none, a refactor the declaration audit
  and the mode's tests already hold.

## Batch 102: A call's working state follows the store in place

Area: The mode and the capabilities facade. Removes: R5.

Files: `capabilities/mode/src/mode_schema.rs`, `player_states.rs`, `mode_call.rs`
Needs: Batch 35 (Script state owns its values)
Keeps a script batch from allocating for the state it copies, once a stored text or list is a `String` or a `Vec`.
- [ ] `capabilities/mode/src/player_states.rs` in `read`, `capabilities/mode/src/mode_call.rs:53-58`. Each script
  batch clears the copy of every player's every field and clones it again from the components, which drops each
  buffer and allocates it again: one allocation for each text and list field of each player, each batch. Target:
  `mode_schema::refresh`, `PlayerStates::refresh`, each kept value copied by `StateValue::clone_from` and by no
  other method. Test: a unit test of `refresh` in `mode_schema.rs`: a kept `[Text("abc"), Int(1)]` refreshed from
  `[Text("xyz"), Int(1)]` of another allocation equals it and keeps the pointer of its text's buffer, as
  `clone_from` reuses it; refreshed from a list of three it has three equal values, and from a list of one, one.
- [ ] `capabilities/mode/src/mode_schema.rs:67-101`, `capabilities/mode/src/mode_call.rs:72-78,96-99`.
  `merge_state` clears and clones every field of the mode's state at the start of each call of the mode's own
  script, and `split_state` each again at its commit. Target: both through `mode_schema::refresh`, so each field
  is copied by `StateValue::clone_from` into buffers that keep their length; `PlayerStates::commit` and
  `World::commit_mode_fields` already copy by `clone_from` and `clone_from_slice`. Test: the same unit test covers
  the function; an existing test of the mode's state in
  `session/runner/tests/mode/unit_state.rs` holds the behaviour, including that a failed call's writes are gone
  at the next call.

## Batch 103: A consumer names the declarations it ignores

Area: The mode and the capabilities facade. Removes: R4, R9.

Files: `capabilities/core/declarations/src/declarations.rs`, the ten consumer files of LAYOUT,
`docs/design/02-engine-core.md`
Needs: nothing
Makes a new kind of declaration one decision a consumer, not a signature a consumer.
- [ ] `capabilities/capabilities/src/release/state_only.rs:53-145` and the nine other consumers. Each implements
  all 45 methods of `Declarations` and its supertraits and leaves most empty: 326 of 450 bodies, with the imports
  their signatures need. Target: `ignored!`. Each consumer keeps the methods it reads: `StateOnly` the five of
  `StateTypes`; `KindsOnly` `kind`, `state`; `StateClear` `scratch`, `cache`, `report`, `removals`;
  `PredictedParts` `server_part`; `BookCells` `book`, `fact`, `names`, `extend`, `rule`; `ApiBinder` `module`,
  `section`, `listed`, `api`, `hook`, `plan_hook`; `ReleaseCatalog` `module`, `section`, `listed`, `sets`,
  `calls`, `callback`, `engine_tags`, `hook`, `plan_hook`; `DeclaredResources`, `Installer` and the audit as
  they read today. Test: in `declarations.rs`, a test type that implements the four traits with `ignored!` naming
  all 45 methods, so a method with no arm fails the build; the declaration audit and
  `a_unit_holds_only_parts_the_declarations_list` pass unchanged.
- [ ] `docs/design/02-engine-core.md`, Modules. Add the decision *A consumer names the declarations it ignores*
  with its refused options as DECISIONS gives them; the Structural rules row keeps its check.

## Batch 104: A package test reads its tree once

Area: The mode and the capabilities facade. Removes: R5, R7.

Files: `test/test-packages/src/package_tree.rs`, `test/test-packages/tests/moba.rs`, `flaws.rs`, `defaults.rs`,
`items.rs`, `uses.rs`, `rules.rs`, `mode_package/`, `session/package-disk/src/tree_dir.rs`
Needs: nothing
Cuts the package tests' disk reads and hashing to what a case changes; it grows in worth with each imported game.
- [ ] `session/package-disk/src/tree_dir.rs:34-49`. `reindexed` wraps the files in an `Arc` to index every
  package through a `TreeDir`, then unwraps it. Target: `TreeDir::index_at`, with `index_files` and `reindexed`
  through it. Test: the tests of `package_dir/tests.rs` that call `reindexed` pass unchanged.
- [ ] `test/test-packages/src/package_tree.rs:26-29,87,119,124-129`. `dir` clones every file and indexes every
  package of the tree after any edit, behind a `OnceLock`, though the disk's indexes are current and an edit
  reaches one package. Target: `PackageTree` with the invariant on its indexes. Test: in its unit tests, the lane
  tree with `heroes/walker/locale/en.ftl` edited has a `heroes/walker/package.index` that differs from the
  base's, a `modes/lane/package.index` equal to the base's, and loads.
- [ ] `test/test-packages/tests/moba.rs:26-39`, `flaws.rs:38-56`, and each `fails_each` call. Each of about 388
  flaws and 36 single cases reads the 162 files of the tree again: about 71,000 reads and 100 MB copied a run
  (estimated). Target: `moba::tree()` read once in a test and `edited(&base, edits)`; each table's loader is
  `|edits| base.clone().edit_all(edits.iter().copied()).load()`, with the uses' and entries' edits made to the
  base first. Test: the flaw tables and the single cases pass unchanged; 02-engine-core.md, *Package tests share
  one table of flaws* holds as written, the runner still taking its table's loader.

## Batch 105: Tests hold what the packages ship

Area: The mode and the capabilities facade. Removes: R8.

Files: `test/harness/tests/runner/lane_match.rs`, `capabilities/capabilities/tests/mod.rs`, `orders/mod.rs`,
`navigation/mod.rs`, `stats/mod.rs`, `items.rs`, `units/tag_book.rs`, `abilities/modifiers.rs`,
`stats/stats_call.rs`, `navigation/groups.rs`, `combat/mod.rs`
Needs: nothing
Closes the gap between the AI the tests pin and the AI the packages ship; last, as it changes tests alone.
- [ ] `capabilities/capabilities/tests/orders/mod.rs:49-172`,
  `source/packages/test/engine/ai/scripts/creep_ai.rhai`. The orders tests pin the target order of frozen copies
  of the AI scripts; the shipped `creep_ai.rhai` has since gained `avatars_first` and tries a structure before an
  avatar without it, and only the goldens hold that order. Target: a case of its own in `lane_match.rs`, outside
  `scripted_match`: the lane's mode script edited to spawn one west creep within its 6.0 of aggro range of the
  east tower and of an east hero, with no east creep near. Test: after the creep's first think its attack target
  is the tower with the data as shipped, `avatars_first = 0`, and the hero with
  `Edit::Replace("avatars_first = 0", "avatars_first = 1")` in `modes/lane/data/units.toml`.
- [ ] `capabilities/capabilities/tests/items.rs:259`, `stats/mod.rs:570,571,587,715,724`, `units/tag_book.rs:64`,
  `abilities/modifiers.rs:68`, `stats/stats_call.rs:50`, `navigation/groups.rs:108,242`,
  `combat/mod.rs:1053,1072,1278,1723`, `orders/mod.rs:1238`. Sixteen asserts join conditions with `&&`, so a
  failure does not say which half broke. Target: one assert a condition, each with the value it read.
- [ ] `capabilities/capabilities/tests/orders/mod.rs:49`, `navigation/mod.rs:25`, `stats/mod.rs:233`. `ONE` is
  defined twice and `name` once beside the shared helpers. Target: both in `tests/mod.rs`, once.

## Batch 106: Host single owners

Area: The session: protocol, host, runner, bots, console. Removes: R4, R6, R7, R9.

Files: `session/host/src/console/console_stdio.rs`, `session/host/src/server/bot_driver.rs`, `session/bots/src/`,
`network/net/src/sim_client/client_console.rs`, `network/net/src/sim_server/server_console.rs`
Needs: nothing
It bounds the console's memory against its parent process and gives the driver's bots one holder; independent.
- [ ] `session/host/src/console/console_stdio.rs:30-31,58-83,92-118`. The reader reads a line of any length into
  a `Vec` and queues it on an unbounded channel that the frame drains once a frame, so a parent that writes no
  newline, or writes faster than a frame, grows the game without limit; one system reads it, through a locked
  receiver and an atomic flag. Target: `ConsoleStdio`; its two callers take `ResMut`
  (`network/net/src/sim_client/client_console.rs:157`, `network/net/src/sim_server/server_console.rs:17`). Test:
  `read_lines` over `b"a\n"`, 70,000 bytes of `x`, `b"\nb\n"` queues `a` and `b` alone; with a channel of bound 1
  three lines arrive in order; the reader's end sets `is_ended()` after the last line is taken.
- [ ] `session/host/src/server/bot_driver.rs:30-75,141,151`. `BotDriver` holds the takeover script and the books
  twice, in `plan` and in fields of its own, and `new` and `load` clone the whole plan. Target: `BotDriver { plan,
  bots, followed }`; `new` clones only the scripts it plays, `load` removes the driver and moves its plan. Test:
  after `load` a leaver's slot still plays the takeover script from its leave's tick.
- [ ] `session/bots/src/bot_script/mod.rs:47-92`. The file holds the script, the sink trait and the step's buffers.
  Target: `bot_sink.rs` and `bot_buffers.rs`. Test: none, a move.

## Batch 107: One send route for messages

Area: Networking. Removes: R4, R11.

Files: `network/net-messages/src/*`, `network/net-transport/src/{transport,transport_plugin,protocol_check}`,
`network/net-core/src/type_mapper.rs`, `network/net-replication/src/component_registry.rs`, every caller of
`MessageSender`, `EventSender`, `MultiMessageSender` (`network/net/src/sim_server/*`, `network/net/src/sim_client/*`,
`source/crates/session`), `docs/design/11-net-stack/{transport,api}.md`
Needs: Batch 8 (Receive budget and the two sides of `Channels`)
- [ ] `network/net-messages/src/message_plugin/mod.rs:429-448`, `link_messages.rs:58-61`,
  `network/net-messages/src/multi_message_sender/mod.rs:114`, `send_queue.rs:70-76,97-121`. **Bug, by trace.** On one
  channel the wire order is not the call order: senders drain type by type in list order, and `MultiMessageSender`
  stages at the call while `MessageSender` waits for `PostUpdate`. `MatchChannel` (ordered reliable) carries seven
  types through one and `InputAck` through the other. Target: `MessageSender` the system param, the one route, staging
  at the call. Test: two types, and one type by what were the two routes, on one ordered channel in one frame arrive
  in call order.
- [ ] `send_queue.rs:19`, `network/net-channels/src/channels/mod.rs:185,859-867`. A message crosses three queues, the
  first a queue of its type, and tests and benches enter by `send_mut`, a route production never takes. Target: the
  typed `SendQueue<M>` goes, so a message is staged once and buffered once; the tests send through `Channels::send`
  and a flush.
- [ ] `message_sender.rs`, `event_sender.rs`, `send_queue.rs:63-67`. `EventSender` and `MessageSender` are one type
  twice, joined by a trait that exists for that; the multi sender differs from both in its writer, its direction
  check and what it does with a link that is not connected. Target: one `MessageSender`, `Delivery` on the type.
- [ ] `message_registration.rs:42-53`, `network/net-messages/src/message_receiver/mod.rs:73-87,105-113`,
  `network/net-messages/src/message_plugin/mod.rs:195-205`, `network/net-messages/src/message_registry/mod.rs:135`. A
  receiver is inserted by a boxed command at the first message of its type (an archetype move a type at an
  unpredictable frame, a second delivery path, an `Arc<[ComponentId]>` to remove them at disconnect). Target: the
  receiver a required component of the receiving side; disconnect clears through `message_clear_fn`.
  `a_direction_adds_the_senders_and_not_the_receivers` becomes "…adds the receivers".
- [ ] `network/net-transport/src/protocol_check.rs`, `network/net-transport/src/transport/mod.rs:59-61,77-80`,
  `network/net-transport/src/transport_plugin/mod.rs:72-73,124-127,158-160`,
  `network/net-channels/src/channels/mod.rs:192,262`. The protocol check is held twice (the component and
  `Channels.send_gate`), each transition writes both, and two observers each start it. Target: `Transport.check`,
  `Transport::gate`.
- [ ] `network/net-transport/src/transport/mod.rs:21-24`. `Transport(pub Channels)` with `DerefMut` hands `link`,
  `reset`, `open_send`, `set_heartbeat` to every app system that wants `send`. Target: `Transport`'s private fields
  and four methods.
- [ ] `serialize_fns.rs:17-22`, `app_message_ext.rs:54-55`, `app_event_ext.rs:47-48`. `Arc<dyn Any>` for a `Clone`
  no production code calls, and two fn pointers that are the same constant at both construction sites. Target:
  `MessageCodec<M>`, `ErasedCodec` over a `Box`; `MessageRegistry` and `ChannelRegistry` lose `Clone`.
- [ ] `network/net-transport/src/channel_registry/mod.rs:30-35,99-105,139-152,204-206`,
  `network/net-messages/src/message_registry/mod.rs:129-137,220-222,283`,
  `network/net-replication/src/component_registry.rs:18`. Each registry is two parallel arrays zipped by position, and
  `name()` answers `"Unknown"` for an id every caller took from the same registry. Target: `TypeMapper<K, V>`.
- [ ] `entity_check.rs:11-19`, `replicon_map_param.rs:49`. `dyn EntityCheck` has one implementation, in this crate,
  whose filter the doc says the crate cannot name. Target: `ReceiveMapView::Checked { replicated }`; the test spawns
  one entity with `Replicated` and one without.
- [ ] `link_messages.rs:20-33`. `LinkMessages` holds the endpoint lists, a `Writer` and a `pub` entity map. Target:
  `LinkEntities`.
- [ ] `wire_entity.rs`, `network/net-messages/src/message_receiver/mod.rs:35-45,61-63,114-128`,
  `remote_event.rs:30-32`, `network/net-messages/src/multi_message_sender/mod.rs:30-32`. Dead and stale: `WireEntity`
  has no caller; private accessors of a private field; `has_messages` beside `is_empty`; a `# Safety` section on a
  safe fn; a doc that says a release build drops what the code asserts; two traces for one event. Target: deleted or
  corrected.
- [ ] `network/net-messages/Cargo.toml:51`: `bevy_utils/debug` for five log lines where the same files use
  `core::any::type_name`. Target: `type_name`, the feature goes.
- [ ] `network/net-messages/src/message_plugin/tests.rs:60,101,176,256`: an `App` built by hand four times beside the
  `MessagesStack` stepper. Target: the stepper.
- [ ] `docs/design/11-net-stack/transport.md`: "A queued message keeps its channel's type until the flush" is
  replaced by the decision *One send route, at the call* of this proposal; "A link's `Channels` queue its sends in a
  `Vec`" stays. `api.md` gains *A receiver is a required component of its side*.

## Batch 108: The test stack and the stepper

Area: Networking. Removes: R4, R8.

Files: `network/net-stepper/src/{stack,stepper,connection_stack,app_schedule,stepper_setup}`, each
`fixtures/*_stack.rs` of `net-transport`, `net-messages`, `net-replication`, `net-sync`, `net-prediction`,
`net-interpolation`, `network/net-stack/src/fixtures/full_stack`, `network/net-stack/tests/alloc`,
`docs/design/11-net-stack/testing.md`
Needs: Batch 23 (Seeds and the swarm); Batch 43 (The pass owns the IO)
After *Seeds and the swarm* (`Stepper.seed: Seed`), *The pass owns the IO* (`PlainHost` is its `Host`).
- [ ] `network/net-stack/src/layers/mod.rs:37-74` against
  `network/net-prediction/src/fixtures/prediction_stack.rs:20-40`,
  `network/net-interpolation/src/fixtures/interpolation_stack.rs:22`,
  `network/net-stepper/src/connection_stack/mod.rs:16-32`, `network/net-stepper/src/stepper/mod.rs:166-179`. **Bug in
  the tests.** The stack is declared a second time by seven delegating fixtures, and the copies parted:
  `PredictionStack::add_server` lacks the `PredictionRegistryPlugin` production adds on both sides, so
  net-prediction's 146 tests run a server production never builds; the plugin order differs; link parts are inserted
  by hand where production requires them; a diamond needs 21 `is_plugin_added` guards, the form api.md refuses for
  production. Target: `Layer`, the `*Layer` types, stacks as tuples, link parts as required components.
- [ ] `network/net-sync/src/fixtures/sync_stack.rs:32-41`. Every full-stack test (the swarm, the canary, the outage
  test, all ten allocation audits) runs with the estimator's sample interval and the heartbeat at zero, ten times
  production's cadence at the stepper's 100 Hz: the `idle` audit measures a link that is never idle, and no fault that
  needs 100 ms between samples can occur. Target: `SyncPace`; `FullStack` takes `Production`.
- [ ] `network/net-stepper/src/stepper/mod.rs:126-128,146-148,433-437,514,529-531`. The server is `App::new()` and
  `Entity::PLACEHOLDER` until built and again once stopped, and every accessor answers in that state. Target:
  `ServerSlot`.
- [ ] `network/net-stepper/src/stepper/mod.rs:333-363`, `test/net-harness/src/in_process_match/mod.rs:215-229`,
  `match_stack.rs:123-127`, and about ten hand-written bounded loops (`prototype.rs:302-313,394-399`,
  `leak.rs:296-302`, the alloc audit's `replicate_to_client`). "Step until ready" has three forms with three bounds,
  one of them dead. Target: `Stepper::step_until`, `StepperSetup.ready_frames`; `MatchStack::is_ready` the one
  statement of a match's readiness.
- [ ] `network/net-stepper/src/stepper/mod.rs:535-542`, `test/net-harness/src/in_process_match/mod.rs:577-589`. Every
  step of every test reads `Instant::now()` twice an app and keeps a maximum that three benches read. Target: the
  bench times `Stepper::frame(app)` itself.
- [ ] `network/net-stepper/src/stepper/mod.rs:405,616-621,644-646`,
  `test/net-harness/src/in_process_match/mod.rs:77-81`. `Stepper::flush` and `Stepper::stack` have no caller;
  `start_server` is `pub` for two callers in its own file; `End` is `AppId` under a second name, 113 uses. Target:
  deleted; private; `AppId`.
- [ ] `network/net-stepper/src/connection_stack/tests.rs:20-93`. The connection layer's two tests run on a 70-line
  harness of their own, client and server in one world. Target: `Stepper::new(ConnectionLayer, ..)` with
  `stop_server`.
- [ ] `docs/design/11-net-stack/testing.md`: "Each layer's `internals` gives its stack on the one below" becomes
  the decision *A test stack is a flat list of layers* of this proposal, and gains *A stream's seed is drawn from
  its parent's, and a seed is spent once*.
- [ ] `network/net-stack/tests/alloc/fixtures/*`. The allocation audit has no rollback, no interpolated entity, no
  payload, fragment or entity in a message, no lost packet, one client; its budgets name sites by
  `bevy_replicon-0.45.11/src/…`, so a patch bump fails every audit. Target: fixtures for a forced misprediction every
  k ticks, an interpolated entity, a seeded lossy link and two clients; a site is a crate name and a path inside the
  crate.

## Batch 109: Rule registries and interpolation files

Area: Networking. Removes: R4, R9, R11.

Files:
`network/net-interpolation/src/{interpolation_rule,interpolation_fns,interpolation_fn,into_interpolation_fn,member_mode,confirmed_history_fns,interpolation_mode,registered_rule,interpolation_rule_component,interpolation_rule_id,rule_resolution,rule_building,interpolation_registry,interpolation_holders,interpolation_bundle,interpolate}`,
`network/net-frame-interpolation/src/{frame_registry,frame_holders,frame_source,frame_systems,frame_rule,archetype_set,app_frame_interpolation_ext}`,
`network/net-prediction/src/prediction_registry/mod.rs`, `network/net-replication/src/rule_installs.rs`
Needs: nothing
- [ ] `network/net-interpolation/src/registered_rule.rs:9,35-38,51-57`, `rule_building.rs:152`,
  `network/net-interpolation/src/interpolation_registry/mod.rs:28-34,50-56,130-170`, `interpolation_holders.rs:15`;
  `network/net-frame-interpolation/src/frame_registry/mod.rs:12,25-26,185-205`, `frame_holders.rs:12,58-60,74-112`,
  `app_frame_interpolation_ext.rs:42`; `network/net-prediction/src/prediction_registry/mod.rs`. The two rule
  registries write five mechanical pieces twice (the filter fn, the filter-state init, the archetype walk, the
  per-rule sets with a `static NOWHERE`, the deferred-install pair), the last a third time in prediction, and one
  resolution has two homes. Target: `RuleFilter`, `ArchetypeSet::EMPTY`, `RuleSets`, `NewArchetypes`, `RuleInstalls`;
  the refresh a method of each holders type.
- [ ] `interpolation_fns.rs:27-31,54-105`, `interpolation_rule.rs:12-15`, `rule_building.rs:136-140`,
  `network/net-interpolation/src/interpolation_bundle/mod.rs:142`. `InterpolationFns { interpolation: Option<_>,
  pipeline }` states one choice twice and both users `expect` what the type could give; three wrappers carry one rule.
  Target: `InterpolationRule<S>`, `RuleWork<S>`; `.interpolate(rule)`.
- [ ] `interpolation_fn.rs:16-19,43-50`, `network/net-frame-interpolation/src/frame_source.rs:17-21`,
  `app_frame_interpolation_ext.rs:51`, `network/net-prediction/src/prediction_registry/mod.rs:30,38,51,147,182`. Four
  `Arc<dyn Any + Send + Sync>` with one holder each. Target: `Box<dyn Any + Send + Sync>`, no `Clone`; the frame
  install reads `Option<(ComponentId, FrameSamplesFn<C>)>` from the registry by reference.
- [ ] The twelve files of one delayed rule (`interpolation_rule.rs` … `rule_building.rs`). Target: five files,
  as the module layout lists; `rule_building.rs`'s seven free functions become
  `InterpolationRegistry::build_component_rule` / `build_bundle_rule`.
- [ ] `network/net-interpolation/src/confirmed_history_fns.rs:93-132`,
  `network/net-frame-interpolation/src/frame_systems.rs:116-143`. (suspected; the bench was not run) Both pipelines
  visit entities whose inputs did not change: at 120 frames and 30 ticks a second three history passes of four are
  no-ops (3,000 visits a frame at E = 1,000, C = 3), and the visual write maps `(live, live)` each frame for an
  unframed entity. Target: the history system under a run condition on its two inputs; the unframed write a system
  over `Changed<C>`.
- [ ] `network/net-interpolation/src/interpolation_registry/mod.rs:256-261`: candidates sorted by priority for each new
  archetype. Target: rules kept in priority order at the seal.
- [ ] `network/net-interpolation/src/interpolate/tests.rs:63-64,187-283,801-802`,
  `network/net-interpolation/src/interpolation_registry/tests.rs:88,500`,
  `network/net-interpolation/src/fixtures/interpolation_stack.rs:64-87`. Five ways to build an interpolation test app;
  two `static AtomicUsize` call counters where the lerps' values already differ; `both_timelines_sync` asserts the
  predicate `Stepper::new` returned on. Target: one builder with its three options; the values asserted; the assertion
  deleted.

## Batch 110: Match tests

Area: Networking. Removes: R8.

Files: `test/net-harness/{src/in_process_match,tests/*}`
Needs: Batch 108 (The test stack and the stepper)
- [ ] `tests/{scenario,prototype,leak,spectators,checkpoints,receipts,auras}.rs`. Eighteen of 61 tests run past the
  1 s bound (2.35 s the slowest; the binary sums to 48.9 s), none of them a `scripted_match`: scenarios play 600
  ticks for a claim settled at tick 64; `checkpointed()` is built in three tests; a join burst builds two matches
  identical until the join; `receipts.rs:79,133` sleeps in polls. Target: each scenario cut to the tick of its last
  assertion; the three checkpoint continuations in one test from one fixture; the burst's second rate branched at the
  join; the polls on `step_until`.
- [ ] `test/net-harness/tests/scenario.rs` (`a_1v1_through_perfect_links` / `_delayed_links`; the stall test's end
  positions), `test/net-harness/tests/prototype.rs` (`a_dead_hero_stays…`), `test/net-harness/tests/leak.rs` (both).
  Pairs that run one script and one set of assertions over one parameter. Target: one table-driven test a pair, or the
  stricter case alone.
- [ ] `test/net-harness/src/in_process_match/mod.rs:153-164`. Each match reads its package tree from disk and wraps it
  in a new `Arc`: five reads in `prototype::server_and_replay…`, again at each `restart_server`. Target:
  `of_mode(setup, packages: Arc<ModePackages>)`.
- [ ] `test/net-harness/src/in_process_match/in_process_setup.rs:39-45`,
  `test/net-harness/src/in_process_match/mod.rs:347-362,475-480`. `bots`, `takeover` and `visibility` are `&'static
  str` parsed at each use. Target: the setters parse.
- [ ] `test/net-harness/src/in_process_match/bench.rs:36`: `static PICKS_3V3` with no need of an address. Target:
  `const`.

## Batch 111: Value types and dead API

Area: Networking. Removes: R2, R11.

Files: `network/net-bytes/src/{var_int,writer,reader,byte_arena}`, `network/net-core/src/{net_tick,instant}.rs`,
`network/net-emulator/src/{link_model,probability}.rs`, callers of `NetTick(..)`, `write_varint` and the tests' `at`
Needs: nothing
- [ ] `network/net-bytes/src/var_int/mod.rs:12-15`, `network/net-bytes/src/writer/mod.rs:91-96`. `VarInt::new` checks
  in debug builds only, and `write_varint(u64)` ORs the length tag over the value's top bits: in a release build `2^62
  + 2^40` is written and read back as `2^40` with no error. No caller passes such a value today; nine call sites state
  each value twice, once for `encoded_len` and once for the write. Target: `VarInt` with `From<u32>` and
  `TryFrom<u64>`; `write_varint(VarInt)`. Test: `2^62 − 1` round-trips; `2^62` is `VarIntRange`.
- [ ] `network/net-bytes/src/byte_arena/mod.rs:141-171`. `chunked == false` means "no chunk yet" and "the buffer is an
  oversize view's own allocation": a small view after an oversize one abandons its part-used chunk and allocates a
  spare and a chunk though a spare waits (8 KiB every second large message with `Writer`'s 4,096 B chunks), and
  `allocations` counts an oversize `reserve` whether or not it allocated. Target: `Current`. Test:
  `a_message_above_a_chunk_gets_its_own_allocation` asserts the allocation count across large-small alternations.
- [ ] `network/net-core/src/net_tick.rs:19-33,44-64`. `pub struct NetTick(pub u32)` with `From<u32>` and `Deref<Target =
  u32>`: three ways to the number, every `u32` method leaked (wrapping arithmetic among them, which the type exists
  to forbid), an uneven operator set; 62 non-test lines build `NetTick(expr)` outside the file. Target: `NetTick`
  with a private field, `new`, `get`, the closed operator set.
- [ ] `network/net-emulator/src/link_model.rs:17-45,86-90,98-101,121-124,215-226`. The builders `debug_assert!` that a
  `Num` is a probability while the same fields are `pub`. Target: `Probability`, private fields.
- [ ] `network/net-bytes/src/writer/mod.rs:32-36,59-61,85-88`,
  `network/net-bytes/src/byte_arena/mod.rs:48-52,135-137`, `network/net-bytes/src/reader/mod.rs:90-92`.
  `Writer::with_capacity`, `Writer::into_bytes`, `ByteArena::with_capacity`, `ByteArena::into_written`, `write_u64`,
  `read_u64` are called by tests and benches alone. Target: deleted, or behind `internals` where a bench needs one.
- [ ] `fn at(millis: u64) -> Instant` in six test modules of net-packets (`received_window.rs:196`,
  `network/net-packets/src/endpoint_core/tests.rs:22`, `network/net-packets/src/sent_packets/tests.rs:4`,
  `network/net-packets/src/bandwidth_limiter/tests.rs:5`, `network/net-packets/src/packet_session/tests.rs:10`,
  `network/net-packets/src/new_reno/tests.rs:15`); `network/net-packets/src/packet_session/tests.rs:57-64`,
  `outgoing(token, data)` with a dead parameter beside `OutgoingPayload::buffer`. Target: `Instant::from_millis`;
  `OutgoingPayload::buffer`.
- [ ] `network/net-stepper/src/fixed_run.rs:11`: `Mutex<Option<Run>>` only makes a `Send` closure `Sync`. Target:
  `bevy_platform`'s `SyncCell` through `resource_mut`.

## Batch 112: Passes that visit what moved

Area: The client's view. Removes: R5.

Files: `apps/client/src/view/look_states/`,
`apps/client/src/view/tag_marks/mod.rs`, `apps/client/src/view/sounds/mod.rs`
Needs: Batch 62 (Scene names resolved once); Batch 63 (Effects as owned parts)
Takes the per-frame cost of drawings at rest out of a large match; after the batches that rewrite the same systems.
- [ ] `apps/client/src/view/look_states/mod.rs:488-583`. `play` reads about six components of every drawn model
  every frame and seeks its clip whether or not the clock moved, and Bevy then evaluates every pivot's curve and
  propagates its tree: 6,000 evaluations a frame for 300 units of 20 pivots at rest (estimated). Target: `ClipRun`,
  `DrawShow::moves`; `advance` sets `Settling` in the frame a `Once` clip ends, a `Manual` clip is posed or its speed
  is 0, and `Held` with `AnimationPlayer::stop` in the next; `start_clip` plays again. Test: a `Once` clip of 1 s
  after 1.1 s holds no active animation, and three more frames leave its pivots' `Transform` change ticks where they
  were; a new state's clip plays from 0; a turret on a held model still turns.
- [ ] `apps/client/src/view/look_states/bench.rs`, new. Target: bench `client/look_states/pick_play`, 300 drawings,
  half attacking and half at rest on a held clip.
- [ ] `apps/client/src/view/tag_marks/mod.rs:85-125`. `fade` reads the tags of every drawn unit every frame, boxes a
  slice and moves the root's archetype as a mark starts and ends. Target: `TagMarks::{fading, fades}`; a unit joins
  from `Or<(Changed<UnitTags>, Added<Drawing>)>` when it holds a mark's tag and is not listed, and leaves by
  `swap_remove` of its root and its fades when every fade is 0 and it holds none, or its root is gone. Test: of 3
  drawn units one takes the tag: `fading` holds its root alone and its paint is tinted; the tag removed, the fade
  reaches 0 after the mark's time and `fading` is empty; a root despawned while fading leaves the list.
- [ ] `apps/client/src/view/sounds/mod.rs:250-273,346-351,422-424`. `listen` casts the listener's ray every frame
  though the camera stood, `play` builds its list of playing sounds before it knows a sound was heard, and `mix`
  sets every flat sink's volume every frame to a product fixed at its start. Target: `listen` returns unless the
  camera's `Ref<GlobalTransform>` changed; `play` returns first when nothing was heard; `mix`'s flat query is
  `Added<AudioSink>`. Test: two frames with a still camera leave `Hearing`'s change tick alone; a flat sound's sink
  holds `play.volume * volumes.flat` the frame after it starts.

## Batch 113: Loading and asset memory

Area: The client's view. Removes: R4, R5, R7.

Files: `apps/client/src/view/package_source/`, `apps/client/src/client_module.rs:288-294`,
`apps/client/src/view/client_data/mod.rs`, `apps/client/src/view/terrain_view.rs`,
`apps/client/src/view/model_scenes.rs`, `apps/client/src/view/effects/mod.rs`,
`apps/client/src/view/sounds/`, `docs/design/02-engine-core.md`
Needs: Batch 20 (The mode is built whole); Batch 63 (Effects as owned parts); Batch 112 (Passes that visit what moved)
Cuts the start's read burst and the texels and sound bytes held twice or never used; late, as it is independent of
the frame's cost and shares the sounds' file with the batch before.
- [ ] `apps/client/src/view/model_scenes.rs:28-33`, `apps/client/src/view/effects/mod.rs:283,300`. Every model and
  effect texture keeps its texels in the main world for the match, which nothing reads: tens to low hundreds of MB
  for an import of a few thousand compressed textures (estimated). Target: `settings.load_materials =
  RenderAssetUsages::RENDER_WORLD`; the effects' textures load `with_settings` of the same usage. Test: a model
  loaded through `ModelScenes::scene` in `test_app::assets` has its texture's `asset_usage` equal to `RENDER_WORLD`
  and its mesh's equal to `all()`.
- [ ] `apps/client/src/view/sounds/mod.rs:66,236-245,463-464`. Every track of the playlist is asked for as the match
  starts and held for the match, about 80 MB for 20 tracks of 4 MB (estimated), most of it tracks not yet playing.
  Target: `Playlist`; the effects' files load as today; the decision *The effects load as the match starts, a
  track at its first play* added beside 02-engine-core.md, *The client plays by Bevy's audio*. Test: a playlist of
  3 tracks asks for no track at load, holds one handle after its first track starts, the same handle when that
  track is asked for again, and three after a round; `Playlist::of(&[]).len()` is 0.

- [ ] `apps/client/src/view/package_source/mod.rs:36-39,112-124`, `apps/client/src/client_module.rs:288-294`.
  `PackageAssets` is `Clone` with an `Arc<Semaphore>` for a builder closure Bevy calls once. Target: `PackageAssets`
  over each package's `Arc<PackageReader>`,
  `HeldReader<'a>`; the closure in `apps/client/src/client_module.rs` and the one in the tests become
  `move || Box::new(source.take().expect("an asset source builds its reader once"))` over `Some(source)`. Test: the
  present test of four loads at a time asserts the peak its loader counts, 4 of 9 model files, with no reach into
  the semaphore; a texture read takes no permit while four models hold theirs.
- [ ] `apps/client/src/view/terrain_view.rs:41-43`, `apps/client/src/view/client_data/mod.rs:84-135`.
  `TerrainViewPlugin::draw` clones the packages' `Arc` to hold it across `resource_scope` and reads the terrain's
  source textures in `Startup`, the one start-up read outside `ClientLoad::read`. Target: `ClientLoad::terrain_image`
  composed by `read`; `draw` takes it and names no package. Test: `ClientLoad::read` of the test package with a
  terrain holds an image of the file's size, and of one without holds none; a `Startup` of the terrain view spawns
  the ground and one entity an overlay, which no test covers today.
- [ ] `apps/client/src/view/sounds/mod.rs:176-487`. No test runs a system of the sounds. Target: in the tests of
  `sounds`, two plays of a sound whose limit is 1 in two frames leave one `PlayingSound`; `voice` for a unit another
  player trained plays nothing; a positional sound past its range has volume 0.

## Batch 114: The view's root and its untested systems

Area: The client's view. Removes: R8, R9.

Files: `apps/client/src/view/mod.rs`, split as LAYOUT gives it, every file of the view that imports from it,
`apps/client/src/view/view_console.rs`, `apps/client/src/view/player_camera.rs`
Needs: Batch 34 (Bounded map geometry); Batch 62 (Scene names resolved once); Batch 63 (Effects as owned parts); Batch 64 (Particles within the frame); Batch 112 (Passes that visit what moved); Batch 113 (Loading and asset memory)
Ends the one cycle of the view and covers the systems only the client runs; last, as it moves files the others edit.
- [ ] `apps/client/src/view/mod.rs:102-230`. The root is 777 lines of a plugin, eleven systems, six types, two sets
  and three free functions, and eight of its children import from it: the view's one cycle. Target: the files of
  LAYOUT; the root's tests move with `unit_drawings`. Test: none new, a move; the present tests pass from their new
  modules.
- [ ] `apps/client/src/view/view_console.rs`. The console's answers have no test. Target: in a test module of the
  file, a `Units` region of two units answers the rectangle of their on-screen corners rounded out to whole pixels;
  an ask whose frame is late answers `ConsoleRefusal::NoFrame`.
- [ ] `apps/client/src/view/player_camera.rs:124-275`. `home`, `steer` and `place` have no test; only `CameraRig`'s
  arithmetic has. Target: in a test module of the file, `home` stands the rig over the own player's start once and
  not again after a steer; a press with the orbit's modifiers begins an orbit and one without them a pan; `place`
  gives the camera the rig's pose in the frame the rig changed.

## Batch 115: A cast takes what its action takes

Area: The client's UI and the small apps. Removes: R4.

Files: `apps/client/src/orders/mod.rs`, `orders/takes.rs`, `command_panel/aimed_command.rs`, `command_panel/mod.rs`, `command_panel/tests.rs`, `docs/design/02-engine-core.md`
Needs: nothing
A player's cast button works for every kind of target; first, as it is the one defect a player meets in play.
- [ ] `apps/client/src/command_panel/aimed_command.rs:33-36`, `command_panel/mod.rs:843-847`, `:942`. **Bug,
  verified.** Every cast button aims at the ground and sends `ActionTarget::Point`, which the sim refuses for an
  action aimed at a unit, and which an action of no aim does not need. Target: `Takes` in `orders/takes.rs`;
  `Making::Cast(Takes)` from `Making::cast(action, tags)`; `Button::pressed` gives `Pressed::Order` with
  `ActionTarget::None` for `Takes::Nothing`, else `Pressed::Aim(AimedCommand::cast(..))`; `CommandPanelPlugin::aim`
  matches `AimedCommand`: `Point(command)` as today, `Unit { unit, slot }` orders
  `OrdersDirective::Slot { slot, target: ActionTarget::Unit(id) }` at `pointer.unit_under(slice::from_ref(&unit))`
  and stays aiming on a click that meets none. Test: in `command_panel/tests.rs`, three cast buttons of one unit:
  no aim gives `Pressed::Order(Order::one(unit, Slot { slot, target: ActionTarget::None }))`; a unit's aim gives
  `Pressed::Aim(AimedCommand::Unit { unit, slot })`; a point's gives
  `Pressed::Aim(AimedCommand::Point(PointCommand::Cast { unit, slot }))`, and the three differ.
- [ ] `docs/design/02-engine-core.md`, *The command panel shows casts*. The text says each cast is aimed at the
  ground. Target: "aimed as its action takes: at once with no target, at the ground for a point, at a unit for a
  unit". Test: none, a document.

## Batch 116: The client's command line

Area: The client's UI and the small apps. Removes: R2, R3.

Files: `apps/client/src/command_line/mod.rs`, `command_line/tests.rs`, `apps/client/src/main.rs`, `apps/server/src/main.rs`, `apps/mcp/src/game_tools/mod.rs`, `apps/mcp/src/tool_params.rs`, `apps/mcp/src/game_kind.rs`, `source/checks/lan-check/src/lan_match.rs`, `docs/design/02-engine-core.md`
Needs: Batch 10 (The MCP server's game task); Batch 53 (The client's start)
What the client does is named once, by a subcommand; after the two batches that touch the same files.
- [ ] `apps/client/src/command_line/mod.rs:85-90`, `:102-103`, `:114`, `:160-164`, `:186`, `:229-234`,
  `:240-242`. A join is four positionals, a local match a flag, a report a subcommand; `local` is never read, and
  two `expect`s state what the attributes imply. Target: `CommandLine`, `Play`, `Player`, `Join`, `Local`,
  `Report`. Test: the sweep of `command_line/tests.rs` rewritten on the new lines: `join mode 10.0.0.2:4433 <tls>
  <key> 30` reads `PlayedServer::Remote`; `local --data d mode` reads `PlayedServer::Local`; `local mode` is
  `MissingRequiredArgument`; `join mode` is `MissingRequiredArgument`; `local --data d --watch west mode` is
  `UnknownArgument`; `mode` alone is `InvalidSubcommand`.
- [ ] `apps/server/src/main.rs:210-214`, `apps/mcp/src/game_tools/mod.rs:68-74`, `tool_params.rs:17-21`,
  `game_kind.rs:11`, `apps/client/src/main.rs:1-14`, `source/checks/lan-check/src/lan_match.rs:180-182`,
  `:342-348`. Each names or builds the old line. Target: `campfire-client join …` and `local --data <dir> <mode>`.
  Test: the LAN check, which starts both.
- [ ] `docs/design/02-engine-core.md`, beside *A binary's command line*. Target: the bullet *The client's jobs are
  subcommands*. Test: none, a document.

## Batch 117: The verifier's output and its slow test

Area: The client's UI and the small apps. Removes: R5, R8.

Files: `apps/verifier/src/main.rs`, `log_text/mod.rs`, `report_replay/mod.rs`, `apps/verifier/tests/session_logs.rs`
Needs: nothing
`show` writes a long log in few writes, and no test of the verifier passes its second.
- [ ] `apps/verifier/src/main.rs:47`, `log_text/mod.rs:18`, `:29`, `:64`. Each line is one write through the
  standard output's line buffer, 54,000 ticks for a match of 30 minutes at 30 ticks a second, and a title is
  formatted for each tick with no entry. Target: `BufWriter::new(io::stdout().lock())` in `main`, flushed there
  into `ShowError::Write`; `write_entries(title: fmt::Arguments<'_>, ..)`; `show_file` and `show_log` take
  `impl Write` over a non-generic inner function, as `replay_report` takes it. Test: the existing texts.
- [ ] `apps/verifier/tests/session_logs.rs:565-622`. The test plays the scripted 3v3 to tick 1900 and replays it,
  1.267 s measured, outside the one exempt module. Target: `Moba3v3::showcase()`, whose heroes learn from tick 21,
  played through tick 60 with the checkpoint at 40 as now; the ranks asserted are each hero's ultimate at 1 and
  six ranks in all. Estimated 0.1 s.

## Batch 118: INI closed sets and shared readers

Area: The importer's file formats. Removes: R3, R4, R8.

Files: `apps/import/src/zero_hour/format/ini/` (`ini_text.rs`, `weapon_slot.rs`, `weapon_bonus.rs`, `weapon_ini/mod.rs`, `game_data_ini/mod.rs`, `particle_system_ini.rs`, `command_button_ini.rs`, `locomotor_ini.rs`, `upgrade_ini.rs`, `fx_list_ini.rs`, `creation_list_ini.rs`, `roads_ini.rs`, `armor_ini.rs`, `player_template_ini.rs`, `object_ini/`), `apps/import/src/zero_hour/format/latin_1.rs`, `.../format/csf/string_table.rs`, `.../format/map/map_object.rs`; consumers `apps/import/src/zero_hour/combat_import/mod.rs`, `.../combat_import/weapon_gate/mod.rs`, `.../map_import/mod.rs`, `.../map_roads/mod.rs`
Needs: Batch 15 (Object INI module classes)
One lookup and one enum for each set of names the INI files hold; after the module classes, which rewrite the
same reader.
- [ ] `apps/import/src/zero_hour/format/ini/object_ini/mod.rs:68`, `.../object_ini/fight_data.rs:139-146`,
  `:496-518`, `.../object_ini/object_reading.rs:311`, `.../object_ini/draw_module.rs:288`. A weapon slot is its
  place in `SLOTS: [&str; 3]`, found by name in four places beside `WeaponSet::SLOTS`. Target: `WeaponSlot`;
  consumers `combat_import/mod.rs:260-320` and `combat_import/weapon_gate/mod.rs:56` take
  `WeaponSlot::ALL.len()` and `slot.index()`. Test: `WeaponSlot::of("SECONDARY")` is `Some(Secondary)`, of
  `"fourth"` is `None`, and `index` of `ALL` is 0, 1, 2.
- [ ] `apps/import/src/zero_hour/format/ini/weapon_bonus.rs:6-73`, `.../ini/weapon_ini/mod.rs:348-366`,
  `.../ini/game_data_ini/mod.rs:222-248`. A bonus line is two `usize` and readers do
  `condition.checked_sub(VETERAN).filter(|&level| level < 3)` against hand-counted constants. Target:
  `BonusCondition`, `BonusField`; arrays indexed by `field as usize` of `BonusField::ALL.len()`; a `match` on
  `Veteran | Elite | Hero` and on `ContinuousFireMean | ContinuousFireFast`. Test: each of the 27 names and the 5
  field names reads to its variant in lower case; the present weapon and game-data tests pass unchanged.
- [ ] `apps/import/src/zero_hour/format/ini/particle_system_ini.rs:338-346`, `.../ini/weapon_ini/mod.rs:139-147`,
  `.../ini/command_button_ini.rs:88-102`, `.../ini/locomotor_ini.rs:223-241`, `.../ini/upgrade_ini.rs:56-60`,
  `.../object_ini/ini_upgrade_module.rs:154-159`, `.../object_ini/ini_death.rs:126-130`,
  `.../object_ini/ini_experience.rs:49-54`. A name is turned to its enum eight ways, three of which allocate a
  copy a line, and `NONE` to absent by a closure in five files. Target: `IniLine::listed` and `IniLine::named`,
  each enum a `const NAMED` table; `Appearance` and `ButtonCommand` read `Other` for a name not listed, as now,
  and still fail on a line of no value.
  Test: in `ini_text.rs`, `listed` finds `b` of `[("a", 1), ("B", 2)]` for the value `b` and gives
  `NotListed { line }` for `c`; `named` gives `None` for `none` and `Some("X")` for `X`.
- [ ] `apps/import/src/zero_hour/format/ini/fx_list_ini.rs:56-133`, `.../ini/creation_list_ini.rs:65-149`. The
  two readers are one state machine written twice, each with a private `Open` enum that mirrors its nuggets.
  Target: `IniLines::lists`; `FxListIni::read` calls `lists("fxlist", |_| false)` and `CreationListIni::read`
  calls `lists("objectcreationlist", decal)`, each turning an `IniBlock` to its nugget by its own table; both
  `Open` enums go; an unknown field stays an error for a particle nugget and passed over for a creation, as now.
  Test: in `ini_text.rs`, a list with two nuggets and an inner block gives one `IniList` of two blocks, the inner
  block's field among its nugget's; a stray `End`, an unclosed list, a head with no name and a line outside a list
  give `StrayEnd`, `Unclosed`, `NoName` and `NotBlock` with their lines; both files' present tests pass unchanged.
- [ ] `apps/import/src/zero_hour/format/ini/ini_text.rs:85`, `.../ini/roads_ini.rs:96-99`,
  `.../ini/object_ini/mod.rs:213-218`, `apps/import/src/zero_hour/format/csf/string_table.rs:44`,
  `apps/import/src/zero_hour/format/map/map_object.rs`. One-byte text is turned to a `String` by the same
  expression in five places, and a map object's `template: Vec<u8>` again at each lookup. Target: `latin_1`;
  `MapObject::template: String`; `ObjectIni::object` goes for `named`, `RoadsIni::road(&self, name: &str)`;
  consumers `map_import/mod.rs:229`, `map_roads/mod.rs:69-74`, `:123`. Test: `latin_1(&[0x41, 0xE9])` is `"Aé"`.
- [ ] `apps/import/src/zero_hour/format/ini/armor_ini.rs:123`, `.../ini/player_template_ini.rs:197`, three in
  `.../ini/game_data_ini/tests.rs`, two in `.../ini/weapon_ini/tests.rs`. Seven assertions check `is_err()` where
  the case and its line are known. Target: each names its variant and line, as `roads_ini.rs:207` does. Test: the
  seven assertions, each as `assert_eq!(.., Err(IniError::NotListed { line }))` with the line its text gives.

## Batch 119: Types that state what the code knows

Area: The importer's conversion. Removes: R3, R4.

Files: `apps/import/src/zero_hour/imported_type/mod.rs` and its eight readers,
`apps/import/src/zero_hour/road_buffer/junctions.rs`, `apps/import/src/zero_hour/mover_import/mod.rs`,
`apps/import/src/zero_hour/production_import/mod.rs`, `apps/import/src/zero_hour/tests.rs`,
`apps/import/src/zero_hour/combat_import/tests.rs`, `apps/import/Cargo.toml`
Needs: Batch 73 (One store for what every stage writes)
Small changes to files the earlier batches rewrote, so they follow them.
- [ ] `apps/import/src/zero_hour/imported_type/mod.rs:64-97`, `:475-498`, `:664-687`, `:567`. One struct of some
  twenty options, `leads: bool` and `projectile` holds three kinds, two built by constructors that set every
  other field to `None`; a doc line of another field is glued to `places`' at `:567`. Target: `ImportedType` as
  an enum. Test: a leader's object converts to `Leader` and a projectile's to `Projectile`.
- [ ] `apps/import/src/zero_hour/road_buffer/junctions.rs:36-39`. `count: i32` of a road's end is also a mark,
  `MET = -2`, `THREE = -3`, `FOUR = -4`. Target: `EndState`. No new test.
- [ ] `apps/import/src/zero_hour/mover_import/mod.rs:106`. The damage threshold becomes a `Share` through its
  decimal text, where `apps/import/src/zero_hour/format/game_float/mod.rs:10` rounds the `f32` itself; 0.1 gives
  100,000,000 and 100,000,001 billionths. Target: `game_float::to_share`, the one conversion. Test: a threshold
  of 0.1 gives the `Share` of 100,000,001 billionths.
- [ ] `apps/import/src/zero_hour/production_import/mod.rs:421`, `:571`, `:634`. An action's message id is built
  by the same `format!` three times. Target: one function of the id.
- [ ] `apps/import/src/zero_hour/tests.rs:1797` and `apps/import/src/zero_hour/combat_import/tests.rs`.
  `every_rate()` exists twice, and `DeclaredName::new(..).unwrap()` as four functions and seventeen closures.
  Target: one of each in a `samples` module.

## Batch 120: The written files are named, held and kept by one owner each

Area: The importer's conversion. Removes: R4, R5, R6, R8.

Files: `apps/import/src/zero_hour/converted_models.rs`, `apps/import/src/zero_hour/model_converter.rs`,
`apps/import/src/zero_hour/model_writer.rs`, `apps/import/src/zero_hour/model_assets.rs`,
`apps/import/src/zero_hour/mod.rs`, `apps/import/src/zero_hour/game_write/mod.rs`,
`session/client-files/src/client_units/mod.rs`, `session/client-files/src/effects_file/mod.rs`,
`session/package-disk/src/package_writer/mod.rs`, `session/package-disk/src/package_writer/kept_source.rs`,
`session/package-disk/src/package_writer/tests.rs`, `docs/design/09-zero-hour.md`
Needs: Batch 73 (One store for what every stage writes)
It removes the second serialization and the read-back of every import, after the batch that rewrites the write.
- [ ] `apps/import/src/zero_hour/game_write/mod.rs:767-793`. `write_models` serializes `ClientUnits` and
  `EffectsFile` a second time and scans every string for one that parses as a path, so a file named by another
  type is not written and fails at the client's load. Target: `ClientUnits::files` and `EffectsFile::files`.
  Test: a units file of one model, one state animation and one wreck model gives those three paths; the pinned
  fingerprint does not move.
- [ ] `apps/import/src/zero_hour/model_converter.rs:44-50`, `apps/import/src/zero_hour/model_assets.rs:10-48`,
  `apps/import/src/zero_hour/game_write/mod.rs:333-378`. The encoded files pass through three bundles under two
  names, `Converter`'s public fields, `ModelReport` and `ConvertedFiles`, and neither they nor the parsed files
  state a bound; about 0.33 GiB stays for most of the run and 0.7 GiB at the end of the looks (estimated).
  Target: `ConvertedModels`, and the decision *The converted models stay in memory until the write*, once the
  user chose; `ModelAssets` states its bound, one entry for each stem asked. Test: `take` of a held path gives
  the file once and `None` after.
- [ ] `apps/import/src/zero_hour/mod.rs:157-170`. The load check reads the manifest, the data, the scripts and
  each of 150 maps' files back from the directory just written. Target: `WrittenPackage`, `KeptSource` and
  `ModeRead::found`; a `StoreError` other than `Load` is the importer's own fault and panics. Test, in
  `session/package-disk`: a writer of `manifest.toml`, `data/a.toml`, `map/m/map.toml` and `client/x.glb` gives
  a source that reads the first three as written and `Missing` for the fourth, and
  `PackageFiles::read(source)` has the writer's fingerprint; in the importer, the case of a package that does
  not load on a map keeps `ZeroHourError::Load` of that map.
- [ ] `docs/design/09-zero-hour.md`. Target: *The stages give a type's sections to one store* says the converted
  models stay until the write.

## Batch 121: Rules the documents keep

Area: The rules tests, the checks and the workspace. Removes: R5, R8.

Files: `test/rules/src/citations.rs`, `manifests.rs`, `workspace.rs`, `docs/design/02-engine-core.md`
Needs: Batch 37 (Rules the manifests keep)
A document's link to a heading, and the layer decision, say what the tests hold.
- [ ] `test/rules/src/citations.rs:196-230, 254, 319`, `manifests.rs:107-110`. `repository_texts()` walks and reads
  the repository's 321 text files, 2.6 MB, once for each citation rule, and a manifest rule reads
  `02-engine-core.md` again. Target: `Workspace::texts`, raw; the citation rule joins a Markdown file's lines where
  it scans, and `document` and the module-table rule take their text from `texts`.
- [ ] `test/rules/src/citations.rs:18, 196-230`. `SKIPPED_DIRS` skips a directory by its name at any depth, so a
  tracked `docs/target/` would go unread, and nothing ties the list to what git ignores, so a new ignored output
  directory fails a local run alone. Target: `SKIPPED_DIRS` by path from the root; the walk compares paths. Test:
  each line of the root `.gitignore` that starts with `/` is in `SKIPPED_DIRS`; a sample tree's `docs/target/a.md`
  is read.
- [ ] `test/rules/src/citations.rs:100-130, 280-296`. `AGENTS.md` asks that a note names another's part by a link to
  its heading, and `relative_links` drops the anchor, so a renamed heading breaks 136 links unseen. Target: `Titles`
  with `anchors`, `DocLink`, and `a_documents_link_names_a_file` fails on an anchor its target does not hold, the
  document's own for an empty path. Test: `anchor("Testing and diagnostics") == "testing-and-diagnostics"`,
  `anchor("A dated beta until stable 1.100, planned") == "a-dated-beta-until-stable-1100-planned"`; a link `a.md#one-title` to a document with that heading
  passes and `a.md#none` is listed.
- [ ] `docs/design/02-engine-core.md:101`. 02-engine-core.md, *Layers* says a layer is read from the manifests, that
  no two crates of one layer depend on each other, and refuses a hand-kept list; `layers.rs` holds `LAYERS` by
  directory with two exception lists and allows a dependency within a layer. Target: the decision states the code's
  rule: a crate requires only crates of its directory's layer or a lower one, the layers are the directories that
  `rules` lists, a crate in no layer fails, and the refused option is a layer derived from the manifests, which can
  only agree with what Cargo already allows.

## Batch 122: units in folders

Area: Units, players and visibility. Removes: R9.

Files: `capabilities/core/units/src/lib.rs`, every file of `capabilities/core/units/src/`
Needs: Batch 21 (View reader reads the rows the view holds); Batch 28 (A unit leaves by one door); Batch 47 (Variations bound); Batch 59 (Restore and role checks); Batch 82 (One spawn value); Batch 83 (Value contracts); Batch 84 (Orders and lookups); Batch 85 (Step types)
Shows which of 100 files are one subject; last, as it moves every file the other batches edit.
- [ ] `capabilities/core/units/src/lib.rs`. The crate root lists every module flat: kinds, the spawn, the type books,
  the script runtime, the map, the derived indexes and some thirty contract parts. Target: the folders of LAYOUT,
  each a module file of `pub(crate) mod` lines; `use crate::` paths follow; the root keeps each `pub use`. A file
  another batch adds to `units` goes into the folder of its subject. Test: none, a move alone.

## Batch 123: Combat's files

Area: Combat, projectiles and interaction. Removes: R9.

Files: `capabilities/combat/src/{lib.rs,attacks.rs,attacks/*.rs,armed.rs,pass_queue.rs,respawn.rs,weapon/mod.rs}`
Needs: Batch 58 (An attack keeps its start); Batch 88 (A weapon by its cases); Batch 90 (The passes' repeated work)
Moves only; last, so the batches before it edit the files as they stand.
- [ ] `capabilities/combat/src/lib.rs:394-959`. One `pub mod internals` of 565 lines holds every test helper of the
  crate. Target: each helper in a gated `internals` at the end of the file of the type it builds, and `lib.rs`
  re-exports them from one gated module. Test: none new.
- [ ] `capabilities/combat/src/attacks.rs:302-551` and the file's 884 lines. Eight systems in one file, one of 250
  lines. Target: `attacks/{mod,choosing,starting,striking,hits}.rs` as LAYOUT lists; `start_attacks` keeps its loop
  and calls `pre_attack`, `turned` and `started`, one for each of its three branches. Test: none new.
- [ ] `capabilities/combat/src/respawn.rs:20`. `impl Respawn {}` is empty. Target: deleted.

## Batch 124: Split the HUD and the command panel

Area: The client's UI and the small apps. Removes: R9.

Files: `apps/client/src/hud/*`, `apps/client/src/command_panel/*`
Needs: Batch 24 (Panels and bars by state); Batch 115 (A cast takes what its action takes)
Two files of 1,109 and 1,271 lines become one type a file; last, as it moves the code the other batches edit.
- [ ] `apps/client/src/hud/mod.rs`. Gauges, level badges, rings and the marked units are 14 systems of one unit
  type. Target: the files of LAYOUT, each system an associated function of its file's type, the chain's order
  unchanged. Test: the existing tests, moved with no change but the paths.
- [ ] `apps/client/src/command_panel/mod.rs`. Target: `shown.rs`, `button.rs`, `presses.rs` as LAYOUT gives
  them. Test: the existing tests.

## Batch 125: The directory says the order of work

Area: The importer's conversion. Removes: R9.

Files: every file of `apps/import/src/zero_hour/` beside `format/`, moved; `docs/design/` where a link names one
Needs: Batch 74 (A name is claimed once); Batch 119 (Types that state what the code knows); Batch 120 (The written files are named, held and kept by one owner each)
Moves and renames alone, last so no other batch edits a file that moves.
- [ ] `apps/import/src/zero_hour/model_writer.rs`, 1,173 lines. `ModelWriter` writes nothing and holds the
  model cache, unit looks, variation looks, object looks, bones, fire points, carried models and draw keys;
  `WrittenModel` is a model not written. Target: `unit_looks.rs`, `variation_look.rs` and `model_rest.rs` of `looks`;
  `ModelWriter` becomes `UnitLooks`, `WrittenModel` becomes `LookModel`.
- [ ] `apps/import/src/zero_hour/game_write/mod.rs`, 940 lines, and
  `apps/import/src/zero_hour/production_import/mod.rs`, 875 lines. The first holds the stage order, the texture
  conversion and the panel and effect writes; the second buttons, powers, researches and the walk. Target:
  `game_write` of `write` with the order alone, and `texture_write.rs`; `buttons.rs`, `powers.rs`, `researches.rs`.
- [ ] `apps/import/src/zero_hour/`. 85 entries lie in one directory beside `format/`, 13 of them one-enum cause
  files. Target: the directories of LAYOUT; each link of a design document to a moved file follows.
