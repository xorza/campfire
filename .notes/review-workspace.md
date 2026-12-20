# Review: the whole workspace

A review of `source/` by the review-modules method, made 2026-12-20 at `33b2dd42e`. It has three parts:

- **Part 1, the proposal:** the root causes across the workspace, every bug found, the shared-ownership verdicts, and the decisions that hold across parts.
- **Part 2, the plan:** the order in which the parts' batches go, the items no single part owns, and the decisions still open.
- **Part 3, the detail by part:** each part's findings, shape (data structures, ownership graph, call graph, module layout), decisions with their sources, and its batches as `[ ]` items. Whoever addresses an item deletes it.

## Part 1 — Proposal

### Scope and method

- **Fifteen parts, one reviewer each.** The parts were 01 base and sim, 02 core `actions`/`units`, 03 the rest of core, 04 `capabilities` and `mode`, 05 navigation, orders and areas, 06 combat, projectiles, abilities, items and stats, 07 production, airfields, progression, interaction and vision, 08 the session runtime, 09 packages, client files, mcp, verifier and server, 10 the upper network, 11 the lower network, 12 and 13 the importer's two halves, 14 the client, and 15 the test crates and checks. That covers about 850k lines.
- **Every crate's module graph was built from its `use crate::`/`super::` paths.** No production cycle exists. The few cycles found all pass through `internals`-gated code: `capabilities` `release` ↔ `fixtures`, `units` `spawning/spawn.rs` → `units`, `protocol` `seed_chain` ↔ `server_seeds` through a bench, and `net-port-map` `driven_net` ↔ `map_io` in tests. The crate layering holds: every `Cargo.toml` edge was checked against the layers, and the `rules` test passes.
- **Tests, measured:** `cargo xtask test` passed 4,170 tests in 13.6 s of wall time, inside the 30 s suite bound. Run alone with `--test-threads 1` in the test profile, these took longer than 1 s:

  | Test | Time alone |
  | --- | --- |
  | `campfire-vision fog::tests::a_counted_fog_sees_what_a_fog_built_afresh_each_tick_sees` | 1.14 s |
  | `campfire-harness proving_match::sweep::a_snapshot_of_drawn_values_restores_or_is_refused_and_never_panics` | 1.07 s |
  | `campfire-net-harness prototype::server_and_replay_agree_on_every_tick` | 1.03 s |
  | `campfire-net-harness scenario::a_stall_past_its_bound_drops_the_rest_and_the_clients_step_back_to_the_server` | 1.02 s |

  Two more, `leak::each_client_holds_exactly…` and `spectators::a_join_burst…`, sit at 0.99 s. The scripted matches are exempt from the bound.
- **Verdicts.** A bug is **CONFIRMED** when the path was read end to end, and **PLAUSIBLE** when one test or probe, named in its part, is still needed. A bug marked *lead-checked* below was read again during the merge.

### Health

Two things are sound everywhere they were checked: the formats and the math.

- Every parser of untrusted bytes read in this review checks its bounds and cannot panic on any input. That covers datagrams, the handshake, fragments, varints, PCP/NAT-PMP/HTTP/XML, the session log, Nostr events, package and KTX2 files, and BIG/CSF/RefPack/W3D/map chunks/WAV/MP3.
- The fixed-point math is exact, with no platform-dependent result.
- The pathfinder and the fog already follow established RTS practice: a grid A* with a region layer, as in 0 A.D. and HPA*, and counted fog.

The defects sit around these cores: in who may write what, in how deeply restored or package-set data is checked, in which thread waits on a disk, and in work redone whole each tick or frame. The review holds about 270 findings and 25 confirmed bugs, listed under [Bugs](#bugs).

### Root causes

Each root cause shows across several parts, and the target removes each one structurally rather than finding by finding.

1. **An invariant's owner has a public side door.** The route that keeps an invariant sits beside a public lower-level one that does not, and callers take the short one. Examples:
   - `HeldPlaces::release` is `pub` beside `ProducerPlaces::release`, which also lets the door close. All three airfields bugs follow from this (07).
   - `Unit::read` reads a row without naming its data kind (03).
   - `Declarations::hook` is a second route to record a hook (03).
   - A staggered turn reaches its due index both by an insert hook and by a direct push (05).
   - `PacketSessionQueues` has two drains and both layers' operations public (11).
   - Client files are checked three ways (09).
   - `CheckedTerms` and `OfferedTerms` have public fields (08).
   - `SlotKindBook.0` is read by three other crates (02).

   **Target:** the low-level mutator becomes `pub(crate)`, and another capability writes through the owner's contract (AGENTS.md Direction, "a capability asks another for its work through a contract below both"). A checked constructor becomes the only way in ([Rust API Guidelines C-STRUCT-PRIVATE](https://rust-lang.github.io/api-guidelines/future-proofing.html)).
2. **Data from a save, a package, a script or a peer is checked less deeply than the type it becomes, and a limit taken from data has no engine ceiling.** Examples:
   - `HeldOrder::check` checks only the slot (05).
   - `PlayerResources::check` admits negative amounts (03).
   - `ScriptMemory::check` admits view handles (03).
   - `ScriptLimits` has no upper bound (03).
   - The channel receivers' ready lists are not bounded by the channel's count (11).
   - `ChainHistory` (08) and mode `Timers` (04) have no bound.
   - The 256-slot grant is checked against a stale view (02).
   - INI reals may be NaN or infinite (13).
   - `ServerSide::connection_id` redraws without bound (11).

   **Target:** a restored part is checked by the same predicate its live counterpart relies on. Every queue, list and package-set limit states its bound, and reaching that bound is a handled case.
3. **Order is taken from storage or arrival instead of a stated key.** Examples:
   - Grant runs, auras and mines walk archetype or `Entity` order into queues that run scripts and take ids (06).
   - Replicon applies a frame's mutations newest first, and `ConfirmedHistory` and `TickBuffer` take them in that order (10).
   - A mode's order sends the first unit's resolved directive to its whole group (04).

   **Target:** `Ordered` everywhere the structural rule names (02-engine-core.md, Structural rules). The history keeps "the server sent S at T" apart from "S is unchanged through T". The archetype-shuffle test runs every scripted match, not only the goldens.
4. **Threads that must not wait do wait.** Examples:
   - The server's frame publishes reports from the whole journal with an fsync (08).
   - A replay's report is encoded and written durably on the frame (08).
   - A load reads its snapshot on the tick thread (08).
   - The console tap writes to stdout with a blocking `write_all` from any thread (08).
   - `Exchange`'s drop joins with no bound, and the checkpoint thread is its one user (01).
   - A failed `UdpIo::wait` spins (11).
   - `RelayWriter` publishes to its relays one after another (08).
   - `ServerLoad` reads the OS clock (10).

   **Target:** one `threads::ClosingWorker` holds the bounded close for every worker (02-engine-core.md, An exit waits two seconds for a disk). Disk and terminal output go through `store`'s worker streams. Time comes from the stack's `Clock`.
5. **Whole recomputation where the change is a delta.** Examples:
   - `MatchGround` copies and rescans the whole height grid on each placement, and `LoweredSamples` is resent whole (02).
   - The Move stage reads the bodies three times and builds three or four spatial indexes a tick (05).
   - `Seeing::share` ORs each player's whole bitmap each Vision stage (07).
   - `IncomeClock::pay` checks every income unit each tick (04).
   - The minimap recomposes and uploads 256 KiB on every camera move (14).
   - `ComponentRegistry::contains` runs every frame (10), and so do nine `resource_exists::<MatchRate>` checks (14).
   - The beacon count and `path_after` scan linearly for each order (05).

   **Target:** each pass visits what changed (AGENTS.md Direction, "A pass visits what changed"). A fact fixed at install becomes a fact of the schedule.
6. **Data stays strings or untyped past its boundary.** Examples:
   - The importer's script kinds, chunk names, 39 effect-list keys, text ids and `"<none>"` (12, 13).
   - `ScriptParam::Value` carries a kind tag beside three payloads (13).
   - Fluent gets numbers as strings, which breaks plurals (14).
   - A hook counts as pure by its `calc_` prefix, and a call's start is a bag of 16 optional fields (03).
   - `Pace` stores its speed as `speed as u8` (08).
   - `barred: bool` selects bar or allow (02).

   **Target:** parse once at the boundary into an enum, a newtype or a struct (AGENTS.md Code, "No data in strings").
7. **One game's constants sit in generic code.** Examples:
   - The chassis ride's per-30 Hz constants (14).
   - The turret's 100 ms sweep hold and half-rate idle turn (06).
   - The death-way 35–65 % middle draw (06).
   - The corner panel's and power bar's pixel sizes (14).
   - The design sanctions some of them: `combat.md:24` and `:116`, and the 30 tag-fade steps in 02-engine-core.md.

   **Target:** the rules or HUD package supplies them as data, and the design text that sanctions them changes (AGENTS.md Direction, "A capability serves every game").
8. **Granularity.** These are god functions, flat crate roots, and a concept spelled in many places. Examples:
   - `Striking::strike` (about 340 lines) and `DamagePass::deal` (about 190) (06).
   - `CommandPanelPlugin::show`, with 26 parameters and a query read by position (14).
   - `Reading::line` (861 lines) and the generic `EffectsImport::of` (215 lines) (13).
   - The 1,596-line `game_write`, which runs the pipeline and is also a stage (12).
   - Crate roots of 91 modules (`actions`), 115 (`production`) and 104 (`navigation`).
   - A Zero Hour play, spelled in about eight places (15).
9. **Checks pass without proving they ran, and text drifts from code.** Examples:
   - The nextest filter rule accepts filters that select nothing (15).
   - The kept Zero Hour import is keyed on a hand-raised `OUTPUT_VERSION` (15).
   - `cargo benches` turns on no `internals` (15).
   - No test exists for any confirmed bug in this review.
   - Misplaced doc comments, and design text that disagrees with code, are listed in each part. Each says which side is wrong.

### Bugs

Rated as described under [Scope and method](#scope-and-method). Each part's section gives the confirming test for each item.

**Confirmed**

| Part | Where (from `source/`) | Defect |
| --- | --- | --- |
| 11 | `crates/network/net-channels/src/channel_receiver/mod.rs:424-490` *(lead-checked)* | The ready lists are reserved at the channel's count, but nothing bounds them by it. A malicious peer can make one frame hold about 75k delivered messages per channel per link: about 3.6 MB of `VecDeque` capacity, kept, with each entry pinning a 256 KiB datagram arena chunk until read. This breaks transport.md, "A channel holds a count of messages". |
| 10 | `crates/network/net-replication/src/confirmed_history/mod.rs:165-173` *(lead-checked)* | A value equal to its predecessor is stored as an "unchanged" anchor. A later-arriving older, different value then moves the anchor onto itself. Since Replicon applies newest first, A→B→A confirms B at the second A's tick, which causes a spurious or missed rollback and a wrong interpolation. |
| 07 | `crates/capabilities/airfields/src/sorties.rs:315` *(lead-checked)* | A jet that docks at another airfield frees its old place by `HeldPlaces::release` and not `Doors::release`, so the old door stays held open for the rest of the match. |
| 07 | `crates/capabilities/airfields/src/sorties.rs:641` *(lead-checked)* | The same door leak happens on capture, in `Sorties::defect`. |
| 07 | `crates/capabilities/airfields/src/sorties.rs:300-338` *(lead-checked)* | A jet whose living airfield turns unfriendly rehomes, and `Rehome::apply` overwrites `MadeAt` without releasing the old place. The old place stays held all match. |
| 03 | `crates/capabilities/core/script/src/scripts/script_memory.rs:37-61` → `scripts/view/mod.rs:304` *(lead-checked)* | A bot's `this` keeps a `Unit` handle, which is a row index, across thinks. On a later think it panics the server when out of range, or reads whichever unit now holds that row, which may be one its team cannot see. |
| 03 | `crates/capabilities/core/script/src/scripts/script_limits.rs:191-198` | `ScriptLimits::new` puts no upper bound on `per_call` or the budgets, so a package can make a tick's script work effectively unbounded. |
| 03 | `crates/capabilities/core/players/src/player_resources.rs:134-140` | A restored snapshot may hold negative amounts or totals. |
| 03 | `crates/capabilities/core/values/src/package_path/mod.rs:27-31` | `CONIN$` and `CONOUT$`, reserved names on Windows, are accepted. |
| 05 | `crates/capabilities/orders/src/unit_order.rs:562-574` *(lead-checked)* | `HeldOrder::check` checks only Slot, Build and Gather. A held Hunt or Guard naming an unknown region, or a Guard in a mode with no `[guard]`, restores and then panics at `hunting.rs:112`, `guarding.rs:108` or `guarding.rs:104`. |
| 08 | `crates/session/host/src/server/session_dir/mod.rs:283-327` | `publish_reports` streams the whole journal and fsyncs on the server's frame, in `Last`. A stalled disk freezes the match. |
| 08 | `crates/session/host/src/server/reports/mod.rs:62-68` | `write_replayed` encodes the whole log into a new `Vec` and writes it durably on the frame. |
| 08 | `crates/session/host/src/server/checkpoints/mod.rs:190` | `Checkpoints::load` reads the snapshot on the tick thread. |
| 08 | `crates/session/host/src/console/console_stdio.rs:58-64,253-260` | The log tap does a blocking `write_all` and `flush` to stdout on the logging thread, the tick thread included. A parent that stops reading stops the match. It also allocates 3 + 2 × fields times per event. |
| 02 | `crates/capabilities/core/units/src/map/lowered_samples.rs:36-41,83-86` *(checked at review)* | `LoweredSamples` is re-sorted whole on each placement and, `SentOnChange`, resent whole to every client: `net-replication`'s `replicate()` sends a whole component, and only `replicate_diff()` sends changes. About 30 KB a placement late in a match. |
| 01 | `crates/base/threads/src/exchange/mod.rs:123` | `Exchange`'s drop joins with no bound. Its one user, the checkpoint thread, writes durably, so a stalled disk holds the server's stop. |
| 02 | `crates/capabilities/core/units/src/map/match_ground.rs:78-83` | Each building placed copies the whole height grid and rescans every coarse cell: 256 KiB and 262k samples on a 512² grid, all in one frame. |
| 02 | `UnitsWorld::kill`, `Spawner::spawn`/`spawn_all` | Public preconditions are held by `debug_assert!` alone, so misuse passes silently in release. No caller misuses them today. |
| 04 | `crates/capabilities/capabilities/src/bot/bots.rs:15-26` | `Bots` declares capability `None`, but every call it binds is tagged `Orders`. |
| 09 | `crates/session/package/src/package.rs:117` → `mode_packages/mode_base.rs:171` | The load drops the preloaded files, so each skirmish load reads and hashes the bot data from disk again. |
| 09 | `crates/apps/mcp/src/games.rs:152-169,299-316` | An exited game keeps its handle and slot until `game_stop`. That contradicts 02's Tools text, which is the side that is wrong (D6, the user's). |
| 12 | `crates/apps/import/src/zero_hour/stages/heal_import/mod.rs:337` *(lead-checked)* | `0.0..=u32::MAX as f32` admits 2³² ms, which then saturates instead of being refused. |
| 12 | `crates/apps/import/src/zero_hour/mod.rs:278-300` | An import with no maps is never load-checked. |
| 14 | `crates/apps/client/src/view/effects/chassis_run/overlap.rs:79-130`, `mod.rs:500,628,630` | The ride's constants are per 30 Hz step, but the effects file sets the step. At 60 Hz the lift falls with four times the gravity. |
| 14 | `crates/apps/client/src/engine_text.rs:133-134` *(lead-checked)* | Numbers reach Fluent as strings, so the panel shows "1 points", and a test pins that string. |
| 15 | `checks/zero-hour-check/src/import_stamp.rs:40` | The kept import is keyed on the hand-raised `OUTPUT_VERSION`. A changed importer that nobody bumped runs the old import, and its fingerprints still match. |
| 15 | `crates/test/rules/src/nextest_filters.rs:39-140` | The filter rule checks words, not test paths, and ignores `binary()`. A filter that selects nothing passes, the `generate` profile's included. |

**Plausible**

| Part | Where | Defect, and what would confirm it |
| --- | --- | --- |
| 06 | `stats/src/grant_pass.rs:41`, `grants.rs:255`, `modifier_cues.rs:97-117`, `held_pass.rs:199`, `combat/src/mines.rs:154,281,376` | Archetype or `Entity` order reaches script and id order. The mines' plain-query walk is a confirmed breach of the `Ordered` rule; that it changes an outcome needs the shuffle test the part names. |
| 06 | `combat/src/lib.rs:604-614` vs `mines.rs:395-407` | `Hits::land_held` is installed only for slow or direct-splash weapons. A match with only end-action mines grows its held hits without bound. |
| 04 | `capabilities/src/order/order_effect.rs:103-125` | A group gets its first unit's resolved directive, so a second builder may get the first builder's place. |
| 04 | `mode/src/timers.rs:65-101` | Timers have no bound, and `set` of a held name adds a second timer, so a hook that sets a repeating timer each tick adds one a tick. |
| 02 | `actions/action_slots/mod.rs:308-321` | Two mode calls in one batch, each granting 129 actions, both pass the stale-view check and panic the 256-slot assert. |
| 10 | `TickBuffer::insert` | When several Replicon ticks map to one `NetTick`, the older value lands last. |
| 11 | `net-socket/src/udp_io.rs:181` | A persistent poller error spins the IO thread at full CPU. |
| 05 | held Move | The party goal is not bounds-checked on restore. |
| 07 | `vision/src/stealths.rs:66` | `expect` on a `StealthRider` that a rider leaving after `Lead` leaves stale. |
| 08 | `ChainHistory`; `RelayWriter`; the relays tests' `eventually` | 32 B per input without bound when no receipts come (a server with no data directory gives none: `receipts.rs:46-58`, `lobby/mod.rs:248`); k × 5 s of delay with k dead relays; a flaky 1 s wait. |
| 09 | `package/src/mode_packages/mod.rs:109-117` | It `expect`s that books built at the fastest rate also build at every slower rate. |
| 12 | `stages/science_import/mod.rs:89`; `texture/tga_file.rs:62-65` | A perk page takes a button's first science; an RLE TGA stops the import. |
| 13 | `map/map_scripts/mod.rs:1718`; `format/ini/ini_text/mod.rs:362` → `weapon_ini/mod.rs:369,389`; `format/big/big_archive.rs`; `map/water_mesh/mod.rs:163-168` | The script heal covers camera actions only, against GeneralsX `Scripts.cpp:2471-2575`. NaN or infinite reals saturate. BIG keeps empty and wildcard names and trusts the header length. A river is dropped with no loss written. |
| 14 | chassis roots | Two writers mark `Transform` changed every frame at rest. |
| 15 | `checks/xtask/src/lanes/mod.rs:242`; `Cargo.toml:311` | Benches build without `internals`; `lto = false` is thin-local, not "off". |
| 01 | `sim/sim/src/state_registry/mod.rs:335` | `IndexWalk::of` skips a gone entity silently, so a missed hook drops out of the hash and snapshot. |

**Refuted or dropped during the merge**

- 14's "shell lobby and setup tests probably exceed 1 s" is refuted: the full run's `junit.xml` gives at most 0.29 s each. The `sleep` polling item stays for determinism only.
- 13's "the workspace allows truncating casts" is dropped: `~/.agents/templates/rust.md` sets `cast_possible_truncation`, `cast_precision_loss` and `cast_possible_wrap` to allow, and the workspace follows it.

### Shared ownership

Each part's table lists every `Rc`, `Arc`, `RefCell`, `Mutex`, `RwLock`, `Cell`, `OnceLock`, `LazyLock`, `thread_local!` and `static` in its scope, with a verdict.

**Replaced:**

| Part | Case | Replacement |
| --- | --- | --- |
| 04 | the bot params `Arc` | a key |
| 02 | `RegionBook`'s `Arc` and `TagBook::type_tags` | plain fields of their one owner |
| 02 | `SlotKindBook.0` | kept, but made private |
| 08 | `MatchConsole`'s `Mutex<ConsoleQueues>` | `World::resource_scope` |
| 10 | one `Arc<Pace>` cloned into four resources of one world | the `Arc` only across the local server's thread boundary |
| 11 | `Arc<EndpointRuntime>` around `Arc<SharedCore>` | one `Arc` |
| 09 | `ModePackages.load_books`, `PackageText.language` | owned values |
| 09 | `PackageWriter.written`, stored twice | one store |
| 14 | `Arc<Signer>` in the lobby | `Signer` |
| 14 | `Arc<[Entity]>` on every main-menu button | one `MainMenus` on the root |
| 15 | `WorkSlot`'s `Rc<Cell>` and the 14 play `Cell`s | a borrow and `FnMut` predicates |

**Kept:**

- Immutable books and name tables, as package data shared with the script view.
- `ModifierHandle`'s `Rc<RefCell>`, because a Rhai handle must be `Clone`.
- `NavigationColumn`'s three `RefCell`s, scratch reached through the shared `&View` every script call holds (05).
- `Arc`s that cross threads or meet Bevy's `'static` requirement.
- The allocator statics.
- The `internals`-only tracing captures in `log`.
- The `rules` crate's `OnceLock` caches.

### Decisions across parts

Each part's own decisions, with their sources, are in its section of Part 3. These hold across parts:

- **One route per invariant.** The writer that keeps an invariant is the only one: its low-level parts are `pub(crate)`, and another capability calls the owner's contract. Refused:
  - a public raw mutator with a documented "also call X", which is how the airfields bugs happened;
  - a lint or review rule alone, because the type can hold it.

  Sources: AGENTS.md Direction, "What can be forgotten is a type"; Rust API Guidelines, [future-proofing](https://rust-lang.github.io/api-guidelines/future-proofing.html).
- **A restored part is checked by what its use relies on.** `SimComponent::check` calls the same predicate the systems that read the part assume, such as a region the map has, a book the mode has, or an amount of zero or more. Refused: guarding the reads with `Option`, because a restore errors and never panics, and a live match never needs the guard (07-determinism-core.md). Parts 03 and 05 carry it out.
- **Every bound is stated and its end is a handled case.** That covers the ready lists, the chain history, the timers, `ScriptLimits` ceilings, the slot grants, and the redraw loops. A peer's excess is refused or dropped and counted, as renet's `ReceiveChannelUnreliable` and yojimbo's `messageReceiveQueueSize` do. A package's excess is refused at the load. Parts 02, 03, 04, 08 and 11 carry it out.
- **One bounded close for every worker.** `threads::ClosingWorker` waits `EXIT_WAIT`, then leaves the worker. `Exchange`, `LatestWriter`, `AppendWriter` and `StreamWriter` move onto it (part 01). Refused: a bounded drop written by hand in each worker, which is how `Exchange` missed it.
- **No thread that hands out work waits on a disk or terminal.** Report publishing, a replay's report and the snapshot read at a load move onto the checkpoint and report workers. The console tap becomes a `store` worker stream that drops an event line when its buffer is full and keeps up to `LINES_MAX` replies on a lane of its own (part 08, which gives `store`'s `StreamWriter` its `standard_output`, `put_with` and `put_kept`).
- **Script order is stable-id order.** A consumer that runs scripts in the order of a queue sorts the queue by stable id before it runs it, so every producer, present or future, is covered at one point (`ModifierCues::run`, `GrantPass`); a producer that feeds several consumers walks `Ordered` (the mines), as 02-engine-core.md, Structural rules, asks of a system that takes ids or runs scripts; and the archetype shuffle runs over every scripted match. Refused: `Ordered` in each of the eight grant pushers, eight places a new pusher must remember. Parts 06 and 15 carry it out; the source is Bevy's own statement that query order is unspecified ([Query](https://docs.rs/bevy/latest/bevy/ecs/system/struct.Query.html)).

## Part 2 — Plan

The batches are those of Part 3, named `P<part>-B<n>`, in the order below. A batch keeps its part's files and items. Each batch ends as AGENTS.md's Workflow says: `cargo xtask check`, the tests of its packages, then `cargo xtask gate` before its commit. Waves go most impactful first. Within a wave, batches are independent unless an arrow says otherwise.

1. **What a peer, a package or a save can trigger:** P11-B1, then the receivers' cross-part item below; P03-B1, P03-B2, P05-B1, P02-B1, P04-B2, P03-B5.
2. **Wrong results in play:** P10-B1, then P10-B1b only if its probe fails; P07-B1, P06-B1, P06-B2, P04-B1, P14-B1, P14-B2, P12-B1, P13-B1, P13-B2.
3. **Threads that must not wait:** P01-B1 → P08-B1, P08-B2; P10-B3 → P08-B3; P11-B3.
4. **Checks that prove they ran:** P15-B1, P15-B2, P15-B3, P07-B2.
5. **Deltas instead of rebuilds:** P02-B2 → P02-B2b, P05-B2, P05-B3, P07-B3, P07-B4, P04-B4, P10-B2, P14-B6, P14-B7, P09-B1, P08-B4, P08-B5, P08-B6.
6. **Types and one route:** P11-B2, P03-B3, P03-B4, P02-B3, P02-B4, P02-B5, P04-B3, P08-B7, P09-B2 → P09-B3, P09-B4, P12-B2, P12-B3, P12-B4, P12-B5, P13-B3, P13-B4, P13-B5, P13-B6, P14-B3, P14-B5, P06-B3, P14-B9.
7. **Granularity and layout:** P06-B4, P14-B4, P12-B6 → P12-B7, P12-B8, P12-B9, P12-B10, P13-B7, P13-B8, P13-B9, P13-B10, P15-B4 → P15-B5, P02-B6, P07-B6, P05-B4.
8. **Small items:** P01-B2, P01-B3, P02-B7, P02-B8, P04-B5, P04-B6, P04-B7, P06-B5, P07-B5, P09-B5, P09-B6, P09-B7, P10-B4, P11-B4, P14-B8, P15-B6, P12-B11.

### Items no single part owns

Each item was seen by one reviewer in another part's scope, and the owning part's plan does not hold it.

- [ ] **Net, `net-messages/src/message_plugin/mod.rs:271-299`, with wave 1 after P11-B1.** The per-type message receivers fed here have the same missing bound as the channel ready lists, although they are cleared each frame. Bound them by the channel's count, as P11-B1 does.
- [ ] **Script, `Ctx` is cloned per damage and per cast only to get around a borrow** (seen by 06, in `combat` and `script`). Lend it instead.
- [ ] **Tests, the archetype shuffle runs only the goldens** (06). Run it on every scripted match, so order paths that only Zero Hour reaches are guarded. This goes with P06-B1.
- [ ] **Docs, `docs/design/11-net-stack/time.md:368-369` holds a paragraph in the wrong place, and the `LocalTimelineShift` contract's wording is wrong** (10).
- [ ] **Import, `client/cue_import/mod.rs:92` folds the map's name into a loss's text** (12). The map becomes a field of the loss.
- [ ] **Import, `stages/skirmish_ai_file/mod.rs:175-178` carries the sentinel team-script strings into `stages`** (13). It takes the `Option` that P13-B4 introduces.
- [ ] **Production, check whether the unit limits count by scanning, as the beacon rule did** (05). If they do, one per-player count serves both: P05-B3's `BeaconCounts`.
- [ ] **Package-disk, `PackageWriter::keeps` holds every map's files in memory for the whole write** (12, PLAUSIBLE). Measure the peak on a full import before changing it.

### Decisions taken at review

The user took these, each folded into its part with its options refused:

1. **A hook's waiting calls past `PendingCalls::MOST` run past the budget** (P03-B2).
2. **The script ceilings come from a measured operation**, so the reference session (eight player slots at 30 Hz) at every ceiling fits a tick; P03-B2 runs the bench (P03-B2).
3. **A timer's name is one timer of its script, and `Timers::MOST` is 4,096** (P04-B2).
4. **The chain history is a window of its newest 60 s of inputs** (P08-B6).
5. **An MCP handle lives until `game_stop`**, and the design's text changes (P09-B6).

### Waits for a request

- **Change-scan measurements (P02-B8).** Measuring the passes `change-scans.md` lacks takes a profiling run, which runs only when the user asks for benches (AGENTS.md, Code). Until then the gap is an issue-log entry.

## Part 3 — Detail by part

Each section below is that part's reviewer's report. It covers the findings, the shared-ownership table, the proposal (data structures, ownership graph, call graph, module layout, decisions), the plan, and what the reviewer saw outside the part. Where Part 1 marks an item refuted, Part 1 wins.

### Part 01 — base and sim

Scope: `crates/base/{store, codec, platform, common, common-derive, threads, vitals, log, logging, schedule, app-threads}`, `crates/sim/{sim, geometry, math}`. Read whole: every crate root; `math` (num, rounding, wide_division, trig, root, direction, vec3, rng, cases, flat, simd); `sim` (state_registry mod/restore/delta/error, sim_world, sim_world_builder, stable_id, id_allocator, sim_update, stage_clock, sim_rng, due_index, tick_inputs, command); `store` writers and files; `threads`; `vitals`; `log`/`logging`; `schedule`; `app-threads`; `codec` binary/png/error; `geometry` grid, body_grid, polygon, bounds. Sampled: platform unix/linux/windows statics, common hashers, geometry radius/halves. No cargo run (brief). Module graph: no cycle in any of the 14 crates (Tarjan SCC over non-test `crate::<module>` edges, script at `scratchpad/cycles.py`).

#### 1. Summary

The base and sim layers are in good health. The fixed-point math is exact and proven: each float estimate has an integer correction, FMA exists on every target through `target-cpu=x86-64-v3`, and the SIMD lanes convert by bit tricks with no platform `cvt` behaviour to depend on. The proxy crates are complete for what their callers use. The store's writers keep the design's two-second exit bound. Snapshot restore re-encodes and checks the canonical form. No determinism defect was found.

The findings come from four roots:
- **`threads` has no bounded close for `Exchange`.** It is the one worker primitive without one, so the checkpoint thread can hold a server's stop on a stalled disk, which the design refuses.
- **A test seam sits in the production tick.** `finish_open` runs inside `SimWorld::step` when `internals` is on.
- **Some guards are silent.** An index entry with no entity is skipped where it should fail loudly.
- **Some docs drift from the code.** These are the `common` dependency rule, `math/AGENTS.md`'s `proptest`, a false comment on overflow wrap, and a false comment on the platform pick.

There are also two small reuse points: `Cases`' generator duplicates SplitMix64, and the three writers' close protocol is written three times.

#### 2. Findings

##### Root A — `threads` lacks a bounded close for its job exchange

- `crates/base/threads/src/exchange/mod.rs:123` — Robustness / bounds — `Exchange::drop` drops the job sender, and then `Worker::drop` (`threads/src/worker/mod.rs:90-99`) joins with no bound, because `Exchange` never calls `Worker::leave`. `LatestWriter` (`threads/src/latest_writer/mod.rs:154-173`), `AppendWriter` and `StreamWriter` all wait at most `EXIT_WAIT` and then leave. Its one user, `session/host/src/server/checkpoint_thread.rs:82`, writes snapshot files durably, so a stalled disk during a checkpoint holds the server's exit until the disk answers. That breaks 02-engine-core.md, *An exit waits two seconds for a disk*, whose list of refusals includes "a join with no bound, by which a disk that stalled held a server's stop". Verdict: unbounded join CONFIRMED by reading the path; that it holds a real server's stop is PLAUSIBLE. To confirm: a test drops an `Exchange` whose job blocks, which hangs the test today.
- `crates/base/threads/src/exchange/mod.rs:60,69` — API symmetry / one way — there are two routes to send a job. `send(fill)` fills the spare in place; `send_filled(job)` takes a job the caller built and returns the spare. They are the same operation in two shapes, and the caller must know which buffer-recycling contract each has. Cost: two contracts in one 130-line type. Verdict: design smell, not a bug.

##### Root B — a test seam in the production tick

- `crates/sim/sim/src/sim_world.rs:99-100` — Layering / testability — `SimWorld::step`, the tick every server, client and replay runs, holds `#[cfg(feature = "internals")] SimWorldBuilder::finish_open(self)`. Feature unification turns `internals` on in any build where some member enables it, which includes `cargo xtask check --all-features` and every test binary. In those builds each tick does a `remove_resource::<OpenBuild>()` lookup, and a test's match finishes its build inside the tick. Cost: one resource lookup per tick in test builds. It also means the build path a test exercises is not the one that ships, since a shipped match must be finished by `build` while a test's may be finished by the tick. Verdict: a design breach of "a test seam goes at the end of the file it reaches into", with no wrong result found.

##### Root C — silent guards on invariants

- `crates/sim/sim/src/state_registry/mod.rs:335` — Errors / correctness — `IndexWalk::of` does `filter_map(|(id, entity)| Some((id, world.get_entity(entity).ok()?)))`. `EntityIndex` is kept exact by the `StableId` insert/discard hooks (`stable_id/mod.rs`), so an entry whose entity is gone means a hook was missed. The walk drops that entry silently, the state hash and snapshot then leave it out, and the breach shows later as a desync far from its cause. Verdict: PLAUSIBLE masking. No path that produces a dead entry was found. To confirm: replace the `?` with `.expect("the index holds live entities")` and run the gate. The code is wrong either way: by the project's error rule, a logic error crashes and is never swallowed.

##### Root D — documents and comments that drift from the code

- `docs/design/02-engine-core.md:213` — Docs — the structural rule says "`common` depends on no crate but `serde`, `derive_more`, its hashers and `zeroize`". The manifest allows `subtle` and `campfire-common-derive` (`crates/test/rules/src/manifests.rs:14-39`), and `crates/base/common/Cargo.toml` uses both. `crates/base/common/src/lib.rs:11` omits `subtle` too. Verdict: the design is stale and the code is right; fix the design.
- `crates/sim/math/AGENTS.md:19` — Docs — it asks for "`proptest` differential tests". 07-determinism-core.md refuses proptest ("Property tests run a fixed seed… Refused: proptest"), and the crate uses its own `Cases` (`math/src/cases/mod.rs`). Verdict: the crate's AGENTS.md is wrong.
- `crates/sim/math/src/flat.rs:37-38` — Comments — "panics, as a release build's `+` would wrap" is false. The workspace's release profile sets `overflow-checks = true`, so a release `+` panics as well, and `checked_add().expect` behaves exactly like `+`. The lines at :51 and :55 about "the wrapping steps skip the checks a release…" are right, because they use `wrapping_*`. Verdict: a wrong comment.
- `crates/base/platform/src/lib.rs:22` against `crates/base/platform/src/unix.rs:35-36` — Platform isolation / comments — lib.rs promises that "An OS of neither family names no file here, so the build fails". But inside `unix.rs`, `#[cfg_attr(not(target_os = "macos"), path = "linux/mod.rs")]` sends every non-macOS Unix (FreeBSD, Android, illumos) to the Linux file. Such a build then fails, or worse compiles, on Linux-specific calls instead of failing at the pick. AGENTS.md says "Native only. Linux, macOS and Windows". Verdict: the comment's promise does not hold one level down. It is minor, as no other OS is a target.

##### Root E — small reuse

- `crates/sim/math/src/cases/mod.rs:95-96` — Reuse — `Draw::next` is SplitMix64 line for line (`0x9e37_79b9_7f4a_7c15` increment and the same mix), which `rng/split_mix64.rs:20-21` already has as `SplitMix64::next_u64`. `Draw` can hold a `SplitMix64`. Cost: a second copy of the generator, which drifts if one is changed.
- `crates/base/store/src/append_writer/mod.rs:236-279,324-346`, `crates/base/store/src/stream_writer/mod.rs:160-200,210-228`, `crates/base/threads/src/latest_writer/mod.rs:88-110,153-173` — Reuse / granularity — one close protocol is written three times. The worker loop waits while the buffer is empty and not `closing`, swaps out the buffer, sets `writing`, and on stop waits for `closing`. The `Drop` takes the lock to close, sets `closing`, notifies, checks `worker.joins()`, calls `wait_to_close(cv, wait, done)`, records a timeout failure and calls `leave()`. `WorkerLock::{lock_to_close, wait_to_close}` already factors the lock half. The three differ only in what "done" means and what a timeout records. Cost: about 25 lines a copy, and the bounded-close rule is something each new worker must remember, which is how `Exchange` (Root A) came to lack it. Verdict: no bug among the three. The duplication is the root of Root A.

##### Checked and dropped (kept here so the lead need not redo them)

- **Math determinism.** `Num` arithmetic is one `i128` step rounded once. Trig and roots use float estimates with integer corrections, with proofs in the doc comments. `F64x4` converts by adding to a biased power of two, with no `cvtsi2sd`. `WideDivision` uses x86-64 `div` inline asm, and portably a float estimate corrected by integers. `#![warn(clippy::float_arithmetic)]` is on in `math`, `schedule` and `platform`, with `expect`s only on the proven lanes. No platform-dependent result was found.
- **`geometry/src/grid/mod.rs` `cell_disc`.** The radius is clamped to the grid's widest side by its one caller (`capabilities/vision/src/vision_grid/mod.rs:63-67`), so its `widths` buffer is bounded.
- **`polygon_cells`.** Wall polygons pass `MapBook::checked_position` before `Polygon::new` (`capabilities/navigation/src/navigation_books.rs:91-120`), and brushes pass the map's checks, so no point leaves the grid.
- **`Command::read` (`sim/src/command/mod.rs:43`)** reads untrusted payloads with no panic. `count` is bounded by the bytes, since each `take` consumes at least one byte or fails.
- **`codec/src/png/mod.rs`.** `MAX_SIDE` bounds the inflate (`decompress_to_vec_zlib_with_limit`), the CRCs are checked, and `Chunks` uses `split_at_checked`. It is sound for untrusted input.
- **`store` error enums and read bounds.** Each read names its bound, and errors are enums of cases.
- **The hashing allocation in `IndexWalk::of`.** It is not hot: it runs only at checkpoints and in tests.
- **`AppendWriter::reopen` opening twice.** It is a cold path and negligible.

Counts by lens: Robustness/bounds 1, API symmetry 1, Layering/testability 1, Errors/correctness 1, Docs/comments 4, Platform isolation 1 (counted in Docs above as one), Reuse 2. Total 10 findings, with 0 CONFIRMED wrong results and 1 CONFIRMED breach of the design (the unbounded `Exchange` join).

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `base/platform/src/stop_signals.rs` `Arc<AtomicBool>` and static `CAUGHT`; `platform/src/windows.rs:71` `static STOP: OnceLock<Arc<AtomicBool>>` | global set by an OS signal or console handler | Keep: the handler APIs take no user data (signal-hook, `SetConsoleCtrlHandler`) | — |
| `base/platform/src/windows.rs:86` `static USER_ONLY: OnceLock<[Box<[u64]>; 2]>` | write-once process cache | Keep: immutable after first write, derived from the process's user, which never changes; it says so where it stands | — |
| `base/store/src/append_writer`, `stream_writer`, `base/threads/src/latest_writer` `Arc<Shared>` with `Mutex` (`WorkerLock`) and `Condvar` | owner and worker thread | Keep: `'static` thread boundary | Fold the three into one closing-worker type (Proposal) |
| `base/store/src/append_writer/append_watch.rs`, `stream_writer/stream_sender.rs` `Arc` clones | handles a tracing layer holds | Keep: a global subscriber's layer needs `'static` | — |
| `base/threads/src/exchange/mod.rs:17` `WorkerLock<Receiver<…>>` | `Mutex` only for `Sync` | Keep: only `get_mut` is used, so it is never contended; it exists so the owner can sit in a Bevy `Resource` | — |
| `base/threads/src/worker_lock.rs` `Mutex` wrapper | poison policy | Keep | — |
| `base/logging` `Arc<LogCounts>` | tracing layer and vitals reader | Keep: global subscriber | — |
| `base/logging/src/log_tap/mod.rs:15` `Arc<OnceLock<TakeRecord>>` | set-once callback shared between the layer and the console | Keep: the layer is installed before the console exists, and the `OnceLock` makes "starts once" a type | — |
| `base/log/src/json_layer.rs:103,106` `static LINES: OnceLock<Arc<Mutex<Vec<u8>>>>`, `static SHARED: Mutex<Weak<Kept>>` | process-global test capture, `internals` only | Keep: tracing's global subscriber takes no test state; the doc says so; it is not in the shipped build | — |
| `base/vitals/src/counting_allocator` `thread_local!` shard index `Cell` | per-thread allocator shard | Keep: `GlobalAlloc` gets no context | — |
| `sim/sim/src/sim_rng.rs` debug-only `Mutex<HashSet>` | open-stream check | Keep: `Res` needs `Sync`; debug only | — |

No `Rc`, `RefCell` or `static mut` exists in the part. No shared-ownership value is serialized.

#### 4. Proposal

Only what changes.

##### Data structures

```rust
// crates/base/threads/src/closing_worker/mod.rs  (new; one major type)
/// A worker thread fed through `S` under one lock, whose close waits `close_wait` at most for
/// the worker to drain, then leaves it. The one bounded-close protocol of the engine
/// (02-engine-core.md, An exit waits two seconds for a disk).
pub struct ClosingWorker<S: Drains> {
    shared: Arc<ClosingShared<S>>,
    close_wait: Duration,
    worker: Worker,
}

/// The state a closing worker shares with its owner: what it takes to work, and what working
/// it gave.
pub trait Drains: Send + 'static {
    /// What the worker takes under the lock and works outside it.
    type Batch: Send + 'static;
    /// What working a batch gave, settled back under the lock.
    type Done: Send + 'static;
    /// The next batch to work; none when nothing waits.
    fn take(&mut self) -> Option<Self::Batch>;
    /// Records what working the last batch gave.
    fn settle(&mut self, done: Self::Done);
    /// Records that the close's wait of `waited` passed with work undone, and drops that work.
    fn abandon(&mut self, waited: Duration);
}

impl<S: Drains> ClosingWorker<S> {
    /// Starts the worker `name`, which works each batch of `state` with `work`, and whose close
    /// waits `close_wait` at most.
    pub fn start(name: impl Into<ThreadName>, state: S, close_wait: Duration,
        work: impl FnMut(S::Batch) -> S::Done + Send + 'static) -> Self;
    /// Runs `f` on the state under the lock, then wakes the worker.
    pub fn with<R>(&self, f: impl FnOnce(&mut S) -> R) -> R;
    /// Waits until `f` gives a value, each time the worker settles a batch; a worker that
    /// panicked passes its panic on.
    pub fn wait_until<R>(&self, f: impl FnMut(&mut S) -> Option<R>) -> R;
}

struct ClosingShared<S> {
    state: WorkerLock<Closable<S>>,
    wake: Condvar,     // the owner fed it, or it closes
    settled: Condvar,  // the worker settled a batch
}

/// `working`: a batch is out of the lock, taken and not yet settled.
struct Closable<S> { inner: S, closing: bool, working: bool }
```

Invariants: `closing` is set only by `Drop`, and once set it is never cleared. `working` is set by the take and cleared by the settle, both by the worker loop alone, whose wait is `while !working && take() is none && !closing`. Drained means `!working` and nothing to take. `Drop` either sees it drained within `close_wait` or calls `abandon` and then `Worker::leave`, so no path joins with no bound.

`AppendWriter`, `StreamWriter` and `LatestWriter` each hold a `ClosingWorker<TheirState>`, and their `Drop` impls go away. `Exchange<J, A>` holds a `ClosingWorker<ExchangeSlot<J, A>>`, so one protocol exists:

```rust
// crates/base/threads/src/exchange/mod.rs
/// The one job out and the one answer back, under the worker's lock.
struct ExchangeSlot<J, A> { job: Option<J>, done: Option<(J, A)> }   // Drains: Batch = J, Done = (J, A)
pub struct Exchange<J, A> { worker: ClosingWorker<ExchangeSlot<J, A>>, spare: J, pending: bool }
impl<J: Default + Send + 'static, A: Send + 'static> Exchange<J, A> {
    pub fn start(name: impl Into<ThreadName>, close_wait: Duration,
        work: impl FnMut(&mut J) -> A + Send + 'static) -> Self;
    /// Sends the job `fill` makes of the one given back last, whose buffers it keeps.
    pub fn send(&mut self, fill: impl FnOnce(&mut J));   // the one route; `send_filled` removed
    pub fn take(&mut self) -> Option<A>;                  // `with(|slot| slot.done.take())`
    pub fn wait(&mut self) -> Option<A>;                  // `wait_until`
}
```

A caller that queued a built job sends it with `send(|spare| spares.push(mem::replace(spare, next)))`, which is what `send_filled` did.

##### Ownership graph

Unchanged, apart from `Arc<Shared>` in four places becoming `Arc<ClosingShared<S>>` owned by `ClosingWorker`.

##### Call graph

- `SimWorld::step` → `run_schedule(SimUpdate)` → `clear_trackers`. `finish_open` moves out of `step`. A test that leaves its build open calls `SimWorldBuilder::finish_open(world)` from its fixture's own first-tick helper. The internals `SimWorld` helpers (`internals` mod of `sim_world.rs`) already wrap the tick for tests.
- `IndexWalk::of`: `get_entity(entity).expect("the index holds live entities")`.

##### Module layout

`crates/base/threads/src/closing_worker/{mod.rs, tests.rs}` is new. Nothing else moves.

##### Decisions

- **One bounded close, owned by `threads`.** A `ClosingWorker` type holds the close protocol, so a new worker cannot omit the bound. Refused: a fourth hand-written `Drop` on `Exchange`, which repeats the pattern that let it be forgotten. Also refused: a lint or test that scans for `Worker::drop`, since review would still have to catch the variant. This matches tracing-appender's `WorkerGuard`, whose drop waits a bounded time and joins nothing (https://docs.rs/tracing-appender/latest/tracing_appender/non_blocking/struct.WorkerGuard.html), the precedent 02-engine-core.md already cites.
- **`Exchange::send` is the one send route.** It is the in-place fill, because it keeps the spare's buffers without a hand-off. Refused: keeping `send_filled` as sugar, because it does not delegate to `send`: it has a different contract that returns the spare.
- **The exchange is a closing worker too, with a settle half.** `Drains` takes a batch under the lock and settles what working it gave, so the buffer writers (whose `Done` records a write's result) and the exchange (whose `Done` is the job and its answer) share one loop and one close. Refused: `Exchange` keeping its two `sync_channel(1)`s with a hand-written bounded `Drop` (`recv_timeout`, then `leave`), a second close protocol beside `ClosingWorker` (CLAUDE.md: one way to do each thing); a `Drains` of `drained`/`abandon` alone, which names no way for the loop to take work and leaves the `has_work` its own invariant reads undeclared. My own reasoning, on std's `Condvar` wait loop ([`Condvar::wait_while`](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait_while)).
- **A test's open build ends outside the tick.** The test fixture ends it before its first tick. Refused: the cfg'd statement in `step`, a mid-file gate where the code can move. The project's rule allows a mid-file gate only where nothing can move.
- **An index entry with no entity is a crash.** Refused: `filter_map`, which hides a missed hook (AGENTS.md: a logic error crashes).
- **Docs follow the code.** 02-engine-core.md's `common` rule names `subtle` and `common-derive`. `math/AGENTS.md` names the fixed-seed `Cases`. The `flat.rs` comment drops "as a release build's `+` would wrap". `unix.rs` picks `linux/mod.rs` only for `target_os = "linux"` and makes any other Unix fail with `compile_error!` at the pick, which keeps lib.rs's promise.

#### 5. Plan

Batch 1 — the bounded close, the most impactful.
- [ ] `crates/base/threads/src/closing_worker/mod.rs` (new): `ClosingWorker<S: Drains>` with `start`, `with` and `wait_until`, with tests: a drained close returns at once; a stalled worker is left after `close_wait` and `abandon` is called once; a worker panic still passes on through `resume_panic`, from `wait_until` as from the drop.
- [ ] `crates/base/threads/src/exchange/mod.rs:14-127`: two `sync_channel(1)`s and an unbounded join → `ClosingWorker<ExchangeSlot<J, A>>`, `start` taking `close_wait`. Remove `send_filled`; `checkpoint_thread.rs:157` sends its queued job by `send(|spare| …mem::replace…)`. Add a test that a job blocked past the wait does not hold the drop.
- [ ] `crates/base/threads/src/latest_writer/mod.rs:88-173`: move onto `ClosingWorker`.
- [ ] `crates/base/store/src/append_writer/mod.rs:236-346`, `crates/base/store/src/stream_writer/mod.rs:160-228`: move onto `ClosingWorker`. Their existing close tests (`Unsynced`, `Unwritten`) must hold unchanged.
- [ ] `crates/session/host/src/server/checkpoint_thread.rs:82` (other part): starts its exchange with `EXIT_WAIT`. An abandoned checkpoint logs its delta as lost at `warn`, as a crash at that instant would lose it.

Batch 2 — the tick seam and the silent guard.
- [ ] `crates/sim/sim/src/sim_world.rs:99-100`: remove `finish_open` from `step`. In `sim_world_builder.rs` internals, have the test-fixture entry point that ticks first call `finish_open`. Update the tests that relied on the first tick finishing the build.
- [ ] `crates/sim/sim/src/state_registry/mod.rs:335`: `expect` a live entity. The gate proves no test reaches it.

Batch 3 — docs and small reuse (no behaviour change).
- [ ] `docs/design/02-engine-core.md:213`, `crates/base/common/src/lib.rs:11`: list `subtle` and `common-derive`.
- [ ] `crates/sim/math/AGENTS.md:19`: name `Cases` with a fixed seed instead of proptest.
- [ ] `crates/sim/math/src/flat.rs:37-38`: correct the comment.
- [ ] `crates/base/platform/src/unix.rs:35-36`: pick only `target_os = "linux"`, with a `compile_error!` for any other Unix.
- [ ] `crates/sim/math/src/cases/mod.rs:95`: `Draw` holds a `SplitMix64`. Pinned case sequences stay the same, because the generator is identical.

#### 6. Seen outside the part

- `crates/session/host/src/server/checkpoint_thread.rs:82` — its only close is `Exchange`'s unbounded join (Root A), so a stalled snapshot write holds the server's stop.

### Part 02 — capability core: `actions` and `units`

Scope: `source/crates/capabilities/core/actions` (~12.5k lines, 106 files) and `source/crates/capabilities/core/units` (~16.5k lines, ~190 files). Paths below are from `source/`; `actions/` = `crates/capabilities/core/actions/src/`, `units/` = `crates/capabilities/core/units/src/`. No cargo was run (brief): test timings are not measured.

#### 1. Summary

Both crates are in good health on the Direction's main axes: each module is one `Module` entry with no default methods, every part is declared once in `declare`, a unit spawns in one write (`units/spawning/spawn_at.rs:56-122`), removals and side changes have one path (`units/units_world/mod.rs:116-150`), per-tick systems keep their buffers in `Local`s and walk due indexes. No `unsafe`, no `Rc`/`RefCell`/`Mutex`/`static`; every `Arc` is an immutable book or name table. Module graphs have no production cycle (the one `units` cycle goes through the `internals`-gated `spawning/spawn.rs` → `units`), and both crates sit in the `capabilities/core/` layer.

Root causes of what remains:
1. **A derived cache rebuilt whole instead of following its monotone source** — `MatchGround` copies and rescans the whole height grid on each building placed.
2. **Public preconditions held by a caller's stale pre-check or by `debug_assert!` alone** — a slot grant can panic the server; `kill`/`spawn` misuse passes silently in release.
3. **One concept, two shapes** — two `lives` predicates of different meaning, duplicated `revived` observers, asymmetric callback tables, `bool` mode flags.
4. **`actions` has no internal layout** — 91 root modules, beside `units`' domain grouping; `Units`' impls in two files.
5. **Comments and the design overstate the change scans** — "visits only what changed" is false for Bevy's `Changed`, and the change-scan budget's table lacks three of this part's passes.
6. **Hand-built `Action`/`RankValues` literals in tests and fixtures** (7 copies across the workspace).

#### 2. Findings

##### RC1 — Derived ground rebuilt whole

- **F1** `units/map/match_ground.rs:23-28, 44-50, 78-83`; `units/map/ground/mod.rs:179-204` — Resources (Compute, RAM), Data. `MatchGround` holds `map`, a full copy of `MapBook::space`, which the book already holds, beside `space`: three copies of the grid. `follow_to` rebuilds `space` whole from `map` on every change of `LoweredSamples`: it clones the grid's `Vec<u8>` samples, recomputes the highest sample of every coarse cell, which visits every sample, allocates two new `Vec`s, and copies the whole `applied` list. It runs on the server at each `MatchGround::flatten` (each building of `flattens = true` placed, `match_ground.rs:89-110`) and on a client at each tick that receives a changed `LoweredSamples`. Cost per placement on a 512×512 grid: 256 KiB copied, 262,144 samples visited, 2 allocations; one spike in the frame that places the building, against the user's worst-frame metric. The change is monotone (a sample only goes down, `lowered_samples.rs:36-41`), so applying only the new samples and recomputing only the coarse cells holding them is exact; a full rebuild is needed only when the new list is not a superset of the applied one (a restore or a clear). RAM: one extra grid copy (256 KiB at 512²). CONFIRMED by reading.
- **F2** `units/map/lowered_samples.rs:36-41, 83-86` — Resources (Compute, I/O over the network). `lower` appends and sorts the whole list on each flatten, O(L log L) for the L samples lowered so far, where a merge of the few new sorted samples is O(L + k log k). The part is `SentOnChange`, so each placement resends the whole growing list to every client: after 200 buildings of ~30 samples each, ~6,000 samples × (u32 index + u8 height) ≈ 30 KB a placement. PLAUSIBLE: confirm by reading how `net-replication` encodes a `SentOnChange` part (whole value or delta), or by the bytes the Zero Hour check's LAN run sends at a base build.

##### RC2 — Public preconditions held by convention

- **F3** `actions/action_slots/mod.rs:308-321` (`insert` asserts the 256-slot limit), `actions/action_slots/slots_mut.rs:33-39` (`SlotsMutItem::grant`), `actions/action_slots/mod.rs:285-295` (`with_granted`) — Correctness. A grant panics past 256 slots, and its only guard is the mode API's check (`crates/capabilities/mode/src/mode_api.rs:1534`), which counts the unit's slots from the view's row (`mode_api.rs:512-514`, `ActionsColumn::slot_count`) plus the grants this call queued. A batch's calls share one view snapshot, and each call's effects apply at its end, so two mode calls of one batch that each grant 129 actions to a unit of 0 slots each pass the check, and the second apply hits the `assert!`, a server panic on script data. PLAUSIBLE: confirm with a test of two mode calls in one batch granting 129 each. The type that knows the count should refuse it: the grant is fallible.
- **F4** `units/units_world/mod.rs:106-109` (`kill`: "a unit of life dies by its damage"), `units/spawning/spawner.rs:49-52, 70-73` (`spawn_all`, `spawn`: "only a match that computes its state spawns") — Correctness (asserts). Both are public operations other crates call (`navigation/src/deck_walking.rs:65-69`, `production/src/kept_spawns.rs:198`), and their preconditions are `debug_assert!` only: in release, `kill` of a unit of life marks it `Dead` with life above 0 and records a death no damage made; a client's spawn makes a unit the server never sent. Rust rule: public-API misuse fails the same way in every build; each check is one comparison. CONFIRMED (debug-only); the misuse itself is not seen today.
- **F5** `units/contracts/face_goals.rs:10-11, 21-24`; `units/contracts/facings.rs:35-48` — Correctness (negative space). "At most one a unit a capability asks for a tick" is not asserted; two asks for one unit turn it twice its turn step in one tick (`facing/mod.rs:92-100` clamps each ask, not the sum). Only combat asks today (`combat/src/attacks/starts.rs:243`). PLAUSIBLE once a second capability asks.

##### RC3 — One concept, two shapes

- **F6** `units/contracts/life.rs:72-74` vs `:94-106` — Code (one way, Names). `lives(dead, Option<&Life>)` answers "not dead and not emptied" (absent life ⇒ lives), `UnitLife::lives(dead)` answers "has a life and it lives" (`Lifeless` ⇒ false). Two predicates of one name and two meanings; 25 call sites use the first, 6 the second. Names: "One word, one meaning".
- **F7** `units/contracts/lifespan.rs:51-61`, `units/contracts/timed_death.rs:43-53` — Code (reuse). Two identical `Remove<Dead>` observers that push a revived unit into its timed index, differing only in the tick read; four more of the same shape live outside the part (Seen outside). Each also fires at every despawn of a dead unit that holds the part, as Bevy triggers `Remove` for each component of a despawned entity ([Bevy `Remove`](https://docs.rs/bevy/latest/bevy/ecs/lifecycle/struct.Remove.html)), pushing a gone entity: harmless, as an entry is "a visit, not a promise".
- **F8** `actions/player_bars.rs:126-137, 140-…` (`set`, `set_making` take `barred: bool`), `actions/actions_effect.rs:63-67` (`Bar { barred: bool }`), `actions/actions_api.rs:85-91` (`bar(.., barred)`) — Interfaces (Types). A `bool` that selects bar versus allow; `true`/`false` at each call site reads only with the declaration. `PlayerBars::refuse(bars: Option<&Self>, …)` (`player_bars.rs:113-121`) takes an `Option` it returns on (push ifs up); its callers hold the option (`orders/src/unit_orders.rs:229`).
- **F9** `units/contracts/leave_callbacks.rs:46-55` vs `units/spawning/spawn_callbacks.rs:35-41` — Interfaces (symmetry, Names). `LeaveCallbacks::run` is `pub(crate)` and skips an empty batch; `SpawnCallbacks::run` is `pub` (no caller outside `units`) and calls every capability with an empty slice (`Spawner::spawn_all` with no unit). `SpawnCallbacks` names its engine callbacks `hook` (`spawn_callbacks.rs:26, 37-40`), where Names reserves "hook" for scripts.

##### RC4 — Layout

- **F10** `actions/lib.rs:27-113` — Structure (module layout). 91 modules at the crate root: the book and its load, slots, cooldowns, costs, reach, effects, deliveries, calls and the script view side by side, where `units` groups by domain (`bodies`, `contracts`, `index`, `kind`, `map`, `script`, `spawning`, `state`, `types`). `Actions` and `ActionsSystems` live in `lib.rs` (`lib.rs:208-305`) where `Units` has `units.rs`. `impl Units` spans `units/units.rs` and `units/units_rules.rs` (Rust rule: a file holds all its type's impls). `Units::kinds` (`units/units.rs:322-333`) has one caller and splits the `BodyUnit` state declarations between it and `declare` (`units.rs:159-164`).
- **F11** `actions/action_load.rs:21-25` and `actions/lib.rs:115-213` — Interfaces (visibility). A grep of `crates/` by word finds 24 `actions` items and 10 `units` items published with no caller outside their crate; those no other public signature names start narrower: `ActionLoad` (a fact only `actions` declares, with `pub` fields), `EffectNames`, `StartBarBook`, `ModeReachPatch`, `PlayerCooldown`, `UnitTypeBooks`. `SlotKindBook(pub Arc<SlotKinds>)` (`actions/slot_kind_book.rs:14`) exposes its representation; three crates outside read `.0`.

##### RC5 — Comments and design overstate the change scans

- **F12** `units/index/unit_tracker.rs:179-185`; `actions/holds.rs:57-63`; `docs/design/04-capabilities/00-overview.md:92`; `docs/research/change-scans.md` — Code (comments), design disagreement. `Tracking::is_changed` says it "visits the units that changed since its own last run alone"; Bevy's `Changed<T>` is not archetypal, so the query visits every unit of the group and compares three change ticks each ([Bevy `Changed`, time complexity](https://docs.rs/bevy/latest/bevy/ecs/query/struct.Changed.html)), and it runs in each of the ~20 `UnitGrid::before_reading` refreshes a tick (grep of `before_reading` across the capabilities). `hold_charges` says "a run visits the units whose slots or times changed", and it walks every unit with slots. The design says each pass that follows change ticks is measured in one budget; `change-scans.md`'s table holds `Holds::hold_charges` but not the grid refreshes, `Holds::hold_waits` or `PublicTimers::list`. The design is right, the measurement is incomplete, and the comments are wrong. CONFIRMED by reading.

##### RC6 — Test fixtures

- **F13** `actions/lib.rs:446-473, 481-509`, `actions/action_book.rs:285-311`, `actions/action_slots/action_progress/tests.rs:325-359` (and `combat/src/pulse_times.rs`) — Tests (setup). The full `Action` and `RankValues` literals (11 rank fields, 14 action fields) are built by hand in 7 places; a new pipeline field edits every one. One preset in `internals` serves them, as `TestAction` does for `Actions::add`.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `actions/action_book.rs:20` `ActionBook(Arc<ActionTable>)` | `Arc` | Kept: immutable book that the resource, the `ActionLoad` fact and the script view's `ActionsColumn` hold; the column tracks the book by identity (`same`), and `BookCx` hands out only `&Fact`, so a move out of the fact is impossible | — |
| `actions/action_book.rs:27, 46` `names: Arc<Names<ActionId>>` | `Arc` | Kept: the table `MatchNames` shares (02-engine-core.md, The match's names are an immutable resource of shared tables) | — |
| `actions/effect_list_book.rs:32` `EffectListBook(Arc<EffectLists>)` | `Arc` | Kept: copied out of the `ActionLoad` fact into its book through `&Fact`; one refcount | — |
| `actions/slot_kind_book.rs:14` `SlotKindBook(pub Arc<SlotKinds>)` | `Arc` | Kept (shared with `ActionsColumn`, identity-tracked); the `pub` field goes | private field, `kinds(&self) -> &SlotKinds`, `shared(&self) -> &Arc<SlotKinds>` |
| `actions/slot_kinds.rs:20` `names: Arc<Names<SlotKind>>` | `Arc` | Kept: shared into `MatchNames` | — |
| `actions/actions_column.rs:37` `kinds: Arc<SlotKinds>` | `Arc` | Kept: the view column's identity-tracked copy | — |
| `units/types/unit_types.rs:36, 39` `types`, `params` | `Arc` | Kept: the fact's tables, shared with `BookCx`'s names and `UnitTypeBook`, and so `MatchNames` | — |
| `units/types/unit_type_book.rs:17, 20` | `Arc` | Kept: same tables | — |
| `units/state/unit_state_book/mod.rs:14` `UnitStateBook(Arc<[StateSchema]>)` | `Arc` | Kept: `UnitsColumn` tracks it by identity (`units/script/units_column.rs:58`) | — |
| `units/map/wall_book/mod.rs:18-19` | `Arc` ×2 | Kept: `navigation_column.rs:123` clones the book into the view column | — |
| `units/map/region_book.rs:13` `RegionBook(Arc<[MapRegion]>)` + `Clone` | `Arc` | Replace: only a test clones it (`capabilities/tests/orders/guard.rs:447`) | `Box<[MapRegion]>`, no `Clone`; the test builds a fresh book |
| `units/types/tag_book/mod.rs:27, 97-99` `type_tags: Arc<[TagSet]>` | `Arc` | Replace: its one reader (`orders/src/priority_effect.rs:48`) clones it only to borrow `PrioritySets` mutably beside it | `Box<[TagSet]>`, `type_tags(&self) -> &[TagSet]`; the reader takes `PrioritySets` by `resource_scope` |
| `actions/action_slots/slots_mut.rs:16-18`, `units/contracts/walk/mod.rs:18-20` `&'static mut` | `QueryData` derive fields | Not shared ownership: Bevy's `QueryData` derive spelling | — |

#### 4. Proposal

Only what changes; every other type stays.

##### Data structures

```rust
// units/src/map/match_ground.rs
/// The match's ground as it stands: the map's, with the samples the match lowered. Derived from
/// the map's book and `LoweredSamples`, never state.
#[derive(Resource, Debug)]
pub struct MatchGround {
    /// The map's space, shared with `MapBook`, which a full rebuild and a clear start from.
    map: Arc<MapSpace>,
    /// `map` with the samples of `applied` lowered.
    space: MapSpace,
    /// Equal to the match's `LoweredSamples` once `follow` ran.
    applied: LoweredSamples,
}
impl MatchGround {
    pub fn of(map: &MapBook) -> Self;
    pub fn flatten(world: &mut World, center: Vec3, shape: Shape);   // unchanged signature
    fn follow_to(&mut self, lowered: &LoweredSamples);               // incremental or whole
}
```
Invariant: `space == map.lowered(applied)`. Enforced by `follow_to`, the one writer: it lowers in place when `lowered ⊇ applied` (merge walk, O(L)), else rebuilds from `map`.

```rust
// units/src/map/map_book.rs
pub struct MapBook { pub space: Arc<MapSpace>, /* other fields unchanged */ }

// units/src/map/ground/mod.rs
impl Ground {
    /// Lowers each of `samples`, each below its own, and recomputes the highest of each coarse
    /// cell that holds one, at most four a sample, as a square's edges are inclusive.
    pub(crate) fn lower(&mut self, samples: &[LoweredSample]);
}
// `Ground::lowered(&self, ..) -> Self` stays for the whole rebuild.

// units/src/map/lowered_samples.rs
impl LoweredSamples {
    /// Lowers each of `samples`: sorts the new ones, merges them into the list, keeps the lower
    /// height of an index held twice. Gives the samples that went lower than they were.
    pub(crate) fn lower(&mut self, samples: &mut Vec<LoweredSample>, lowered: &mut Vec<LoweredSample>);
}
```
`MatchGround::flatten` passes the samples that actually went lower to `Ground::lower` directly.

```rust
// states/src/replication/sending.rs   (a fourth way of sending, beside SentOnce, SentOnInsert, SentOnChange)
/// Sent as the changes a client lacks, each recorded by the part's one writer; Replicon sends the
/// whole part to a client past its history of changes.
#[derive(Debug)]
pub struct SentAsDiff;
/// A part that changes by recorded steps, which a client applies in order.
pub trait DiffPart: Replication + Component<Mutability = Mutable> {
    type Diff: Serialize + DeserializeOwned + Send + Sync + 'static;
    fn apply(&mut self, diff: &Self::Diff);
}
// states/src/replication/part_diffs.rs
/// The diffs of this tick's changes of `C`, by entity, in the order made; `net` hands them to
/// Replicon's history each frame and clears them.
#[derive(Resource, Debug)]
pub struct PartDiffs<C: DiffPart> { diffs: Vec<(Entity, C::Diff)> }
impl<C: DiffPart> PartDiffs<C> {
    /// Applies `diff` to `entity`'s part and records it: the one route by which the part changes.
    pub fn apply(world: &mut World, entity: Entity, diff: C::Diff);
}
// units/src/map/lowered_samples.rs
impl DiffPart for LoweredSamples { type Diff = Box<[LoweredSample]>; } // the samples one flatten lowered
// Replication of LoweredSamples: `type Sending = SentAsDiff` (was SentOnChange).
```
Invariant: a client that holds the part from Replicon's history applies exactly the diffs the server applied, in order; one past the history gets the whole part. `PartDiffs::apply` is the one writer of a `SentAsDiff` part, so no change goes unrecorded.

```rust
// actions/src/error.rs
/// Why a grant of slots to a unit fails: it would hold more than `ActionSlots::LIMIT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a unit holds at most 256 slots: it holds {held}, and the grant adds {added}")]
pub struct GrantError { pub held: usize, pub added: usize }

// actions/src/action_slots/mod.rs
impl ActionSlots {
    pub fn with_granted(self, kind: SlotKind, actions: &[ActionId], rank: Option<Rank>) -> Result<Self, GrantError>;
    pub fn with_empty(self, kind: SlotKind, count: u8) -> Result<Self, GrantError>;
    fn insert(&mut self, kind: SlotKind, added: impl ExactSizeIterator<Item = ActionSlot>) -> Result<usize, GrantError>;
}
// actions/src/action_slots/slots_mut.rs
impl SlotsMutItem<'_, '_> {
    pub fn grant(&mut self, kind: SlotKind, actions: &[ActionId], rank: Option<Rank>) -> Result<(), GrantError>;
}
```
Invariant: `slots.len() <= LIMIT`, now held by the type at every write; the mode's early refusal stays as the script's message, and the effect's apply records a failed grant (mode crate) instead of panicking.

```rust
// actions/src/player_bars.rs
/// Whether a change bars an order or allows it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarChange { Bar, Allow }
impl PlayerBars {
    pub(crate) fn set(world: &mut World, player: PlayerSlot, bar: TypeBar, change: BarChange);
    pub fn set_making(world: &mut World, player: PlayerSlot, bar: MakingBar, change: BarChange);
    /// Whether these bars refuse an order of `source` of `order` to a unit of `unit_type`.
    pub fn refuses(&self, source: CommandSource, unit_type: UnitType, order: BarredOrder) -> bool;
}
// actions/src/actions_effect.rs: ActionsEffect::Bar { player, bar, change: BarChange }
```

```rust
// units/src/contracts/life.rs
impl UnitLife<'_> {
    /// Whether the unit has a life and it lives (was `lives`).
    pub fn holds_living_life(self, dead: bool) -> bool;
}
// `pub fn lives(dead: bool, life: Option<&Life>) -> bool` stays the one "lives" predicate.

// units/src/kind/dead.rs
/// A timed part whose time waits while its unit is dead and comes due again as it lives.
pub trait DueWhileLiving: TimedProcess + Component {
    /// The tick it comes due at while its unit lives.
    fn living_due(&self) -> Tick;
}
impl Dead {
    /// The observer of `Dead`'s removal: pushes the unit into `T`'s index at `living_due`.
    pub fn revived<T: DueWhileLiving>(
        removed: On<'_, '_, Remove<Dead>>,
        parts: Query<'_, '_, (&StableId, &T)>,
        index: Option<ResMut<'_, DueIndex<T>>>,
    );
}
// Lifespan: living_due = last_tick(); TimedDeath: living_due = at. Each `TimedProcess::due` is
// `(!dead).then(|| part.living_due())`. `d.observer(Dead::revived::<Lifespan>)`, `::<TimedDeath>`.

// units/src/spawning/spawn_callbacks.rs
impl SpawnCallbacks {
    /// Runs each capability's callback once over `entities`; none for no entity.
    pub(crate) fn run(world: &mut World, entities: &[Entity]);
}
// `register(&mut self, capability, callback: SpawnCallback)`.

// units/src/contracts/face_goals.rs
impl FaceGoals {
    /// Asks `unit` to turn toward `way` this tick; a unit is asked once a tick.
    pub fn ask(&mut self, unit: Entity, way: Facing);   // unchanged: a push
}
// units/src/contracts/facings.rs: the turn pass sorts the goals by unit, then
// `assert!`s no two adjacent goals name one unit, in every build, before it turns any.
```

// units/src/map/region_book.rs
#[derive(Resource, Debug, Default, PartialEq, Eq)] #[component(immutable)]
pub struct RegionBook(Box<[MapRegion]>);

// units/src/types/tag_book/mod.rs
pub struct TagBook { /* … */ type_tags: Box<[TagSet]>, /* … */ }
impl TagBook { pub fn type_tags(&self) -> &[TagSet]; }

// actions/src/slot_kind_book.rs
pub struct SlotKindBook(Arc<SlotKinds>);
impl SlotKindBook { pub fn kinds(&self) -> &SlotKinds; pub fn shared(&self) -> &Arc<SlotKinds>; }

// actions/src/action_book.rs (internals)
impl RankValues { pub const FREE: Self; }        // range 0 m, no cost, no time, no rule
impl Action { pub fn test(kind: ActionKind, ranks: Vec<RankValues>) -> Self; }  // mode package, no script, no aim
```

`UnitsWorld::kill` and `Spawner::{spawn, spawn_all}` keep their signatures; their preconditions become `assert!`.

##### Ownership graph (changed edges only)

```
World
├─ owns MapBook (resource, immutable)
│  └─ shared Arc<MapSpace>  ── kept: an immutable grid too costly to copy, read by the cache
├─ owns MatchGround (cache)
│  ├─ shared Arc<MapSpace> → same as MapBook's
│  ├─ owns MapSpace (space)
│  └─ owns LoweredSamples (applied)
├─ match entity
│  └─ owns LoweredSamples (state)
├─ owns TagBook
│  └─ owns Box<[TagSet]> (type_tags)
├─ owns RegionBook
│  └─ owns Box<[MapRegion]>
└─ owns SlotKindBook
   └─ shared Arc<SlotKinds> → ActionsColumn (view, identity-tracked)
```
Every other `Arc` keeps its row of section 3.

##### Call graph (changed paths)

```
MatchGround::flatten(&mut World, Vec3, Shape)                 [server, per placement]
├─ Ground::flatten(&self, Vec3, Shape, &mut Vec<LoweredSample>)      (unchanged)
├─ LoweredSamples::lower(&mut self, &mut Vec<_>, &mut Vec<_>)        merge, no full sort
└─ MatchGround (resource_scope)
   └─ Ground::lower(&mut self, &[LoweredSample])                     touched coarse cells only

MatchGround::follow(ResMut<Self>, Query<Ref<LoweredSamples>>)  [Ground step, each tick]
└─ MatchGround::follow_to(&mut self, &LoweredSamples)
   ├─ superset of applied → Ground::lower(new samples)               [no alloc]
   └─ else → MapSpace::lowered(&self, &[LoweredSample]) -> MapSpace  [whole: restore, clear]

mode effect Grant::apply (mode crate)
└─ SlotsMutItem::grant(kind, &[ActionId], Option<Rank>) -> Result<(), GrantError>
   └─ ActionSlots::insert(..) -> Result<usize, GrantError>
      ├─ SlotTimes::insert(at, count)
      └─ ActionProgress::slots_added(at, count)

ActionsEffect::Bar { change } .apply
└─ PlayerBars::set(world, player, TypeBar, BarChange)

Dead removed (observer)
└─ Dead::revived::<T: DueWhileLiving>(…) → DueIndex<T>::push(T::living_due, id, entity)
```

##### Module layout

`units`: unchanged but for `units_rules.rs`, whose `impl Units` (`state_fields`, `rule`) moves into `units.rs`, and `Units::kinds`, inlined into `declare` with the three rider states beside the other `BodyUnit` states. `DueWhileLiving` and `Dead::revived` live in `kind/dead.rs`.

`actions`, grouped by domain like `units` (file names kept; each folder a `mod.rs` of `pub(crate) mod`s):

```
actions/src/
  lib.rs           mods, the published `pub use`s, internals
  actions.rs       Actions, ActionsSystems
  error.rs         + GrantError
  book/            action.rs action_book.rs action_load.rs action_names.rs action_parts.rs
                   action_ranks.rs action_rules.rs action_data/ action_keys.rs action_kind.rs
                   actions_data.rs kind_section/ kind_takes.rs pipeline_field.rs loaded_action.rs
                   loadout_ranks.rs unslotted_cast.rs rank_values.rs rank_toggle.rs
  slots/           action_slots/ slot_kind.rs slot_kind_book.rs slot_kind_data.rs slot_kinds.rs
                   slot_claims.rs type_slots_data.rs slot_aim.rs
  cooldowns/       cooldowns/ action_cooldown.rs cooldown_holder.rs player_cooldowns.rs
                   public_timers.rs holds.rs cut.rs
  costs/           price/ purse.rs payer.rs amount.rs cost_target.rs cast_spends.rs channel_pay.rs
  reach/           action_range.rs range_bonus.rs range_field.rs range_fit.rs reach_book.rs
                   reach_from.rs reached.rs mode_reach_data.rs targets.rs targeting.rs
                   attack_aim.rs action_target.rs turret_mount.rs
  calls/           action_call.rs channel_call.rs checked_action.rs in_progress.rs
  effects/         listed_effect/ effect_list_book.rs effect_names.rs planned_effect.rs
                   actions_effect.rs list_hook.rs lists_of.rs tethered_end.rs spawn_scatter/
                   spawn_effect_data.rs remove_effect_data.rs replace_effect_data.rs
                   end_tethered_effect_data.rs first_effect_data.rs nearest_effect_data.rs
  deliveries/      delivery.rs delivery_section.rs fan/ shots.rs shot_damage.rs launch_id.rs
  bars/            player_bars.rs
  view/            actions_column.rs actions_api.rs
```
The group graph must keep the crate rule "no sibling modules import each other in a cycle": `book` is the base; `slots`, `costs`, `reach` and `calls` read `book`; `cooldowns` reads `slots`; `effects` and `deliveries` read the rest; `view` and `bars` read the rest. The implementer runs `cargo rules` to see the graph the rule reads, and keeps any pair that would cycle in one group.

##### Decisions

- **Incremental ground, whole rebuild only off the monotone path.** The ground follows its lowered samples by lowering in place the new ones and recomputing the coarse cells that hold them; a list that is not a superset of the applied one rebuilds whole. Refused: the whole rebuild at every change (now), which spikes the placing frame with O(grid) work; a dirty flag rebuilt next tick, which leaves the tick's later readers on a stale ground (the current code's own reason for applying at once). Zero Hour lowers one sample at a time (`W3DTerrainVisual::setRawMapHeight`, cited in 00-overview.md, A building flattens the ground under it); the monotone `min` makes the in-place result equal the whole rebuild, which the batch's cross-check test holds.
- **The base map shared by `Arc` with its book.** `MapBook::space` becomes `Arc<MapSpace>` and `MatchGround` keeps a clone of the pointer for a restore's or a clear's rebuild, as `Cache::clear` takes no world. Refused: a copy (now, one grid of RAM); `Cache::clear(&mut self, &World)`, a change to every cache of the declarations crate for one reader. Verdict per the user's rule: an immutable value too costly to copy, kept by `Arc`.
- **A grant is fallible in the type that holds the limit.** Refused: the caller's pre-check alone, which reads a snapshot and cannot see another call's pending grants in the same batch; a release `assert!` (now), which turns script data into a server crash, against "untrusted data never reaches an expect" (02-engine-core.md, Structural rules). Source: [Rust API Guidelines, C-VALIDATE](https://rust-lang.github.io/api-guidelines/dependability.html#c-validate).
- **Public preconditions assert in every build.** `kill`'s "no life" and the spawner's "computes its state" become `assert!`. Refused: `debug_assert!` (now), as the Rust rules keep it for internal contracts. Source: the user's Rust rules, Errors and asserts.
- **A face goal's "once a tick" is asserted by the turn pass.** The pass sorts the tick's goals by unit and asserts in every build that none repeats, O(n log n) once a tick. Refused: a `debug_assert!` in `ask`, which this part's own rule above refuses for a public precondition; an `assert!` in `ask`, which scans the goals on every ask, O(n²) a tick. My own reasoning.
- **A list that only grows is sent as its changes.** `LoweredSamples` is sent by a new `SentAsDiff` kind over Replicon's diff replication (`bevy_replicon` `shared/replication/diff.rs`, `Diffable`, `HISTORY_LEN = 64`, a whole snapshot past it), which the stack already registers by `ComponentRegistration::replicate_diff`; the core records each diff through `PartDiffs::apply`, so no capability names Replicon. Refused: `SentOnChange` (now), which resends the whole list, ~30 KB a placement late in a match, to every client; a patch entity per flatten, sent once, whose count has no bound but 255 lowerings of each sample, against one entry a sample today.
- **`BarChange` for bar/allow.** Refused: `barred: bool` (now). Source: [Rust API Guidelines, C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html#c-custom-type).
- **One `lives`, a second predicate under its own name.** `UnitLife::lives` becomes `holds_living_life`, as it asks another question. Refused: one predicate for both, which would change what one of the two caller sets means.
- **One generic revival observer.** `Dead::revived::<T: DueWhileLiving>` in `units`, which owns `Dead`. Refused: `sim` owning it, as `sim` does not know `Dead`; six hand copies (now).
- **`actions` grouped by domain, as `units` is.** Refused: the flat root (now), which gives no reader a map of the pipeline's 91 parts.
- **Comments say what the scan visits, and the budget's table lists every change scan.** The grid refresh, `hold_waits` and `PublicTimers::list` join `change-scans.md` by the same profiling method; the design's claim stands. Refused: narrowing the design to the passes measured, which hides a growing cost of ~20 scans a tick. The measurement runs only when the user asks for benches (AGENTS.md, Code).

#### 5. Plan

Batches, most impactful first; each leaves `cargo xtask check` and the touched packages' tests green.

##### Batch 1 — slot grants refuse instead of panic (actions, mode)
Files: `actions/action_slots/mod.rs`, `actions/action_slots/slots_mut.rs`, `actions/error.rs`, `actions/lib.rs`, `crates/capabilities/mode/src/mode_effect.rs`, the mode's tests.
- [ ] `actions/action_slots/mod.rs:308-321` — `insert` asserts the limit — returns `Result<usize, GrantError>`; `with_granted`, `with_empty` return `Result<Self, GrantError>`.
- [ ] `actions/action_slots/slots_mut.rs:33-39` — `grant` returns `Result<(), GrantError>`.
- [ ] `mode/src/mode_effect.rs:137-151` — the grant's apply records the failure as a script failure of its call and grants nothing.
- [ ] Test: two mode calls in one batch grant 129 actions each to a unit of 0 slots; the first grants, the second is refused, no panic (extends the mode's grant scripted match).

##### Batch 2 — incremental ground (units)
Files: `units/map/match_ground.rs`, `units/map/map_book.rs`, `units/map/ground/mod.rs`, `units/map/map_space.rs`, `units/map/lowered_samples.rs`, their tests; `MapBook` readers that build it (mode crate).
- [ ] `units/map/map_book.rs:25` — `space: MapSpace` — `Arc<MapSpace>`.
- [ ] `units/map/match_ground.rs:23-28` — `map: MapSpace` copy — `Arc<MapSpace>` shared with the book.
- [ ] `units/map/ground/mod.rs:179-204` — add `Ground::lower(&mut self, &[LoweredSample])`, recomputing only the coarse cells that hold a lowered sample.
- [ ] `units/map/match_ground.rs:78-83` — `follow_to` lowers in place when `lowered ⊇ applied`, else rebuilds whole.
- [ ] `units/map/lowered_samples.rs:36-41` — merge the sorted new samples instead of a full sort; hand back the samples that went lower.
- [ ] Test (extend `match_ground.rs` test): lowering in two steps equals one whole rebuild, sample by sample and coarse cell by coarse cell (cross-check incremental vs `Ground::lowered`); a list that drops a sample rebuilds to the map's height there.

##### Batch 2b — lowered samples sent as their changes (states, units, net-replication, net)
Files: `states/src/replication/{sending.rs, part_diffs.rs (new)}`, `states/src/lib.rs` (`SendingWays` gains `diff::<C>`), `units/map/{lowered_samples.rs, match_ground.rs}`, `net/src` (the walk of the sending ways registers `replicate_diff` for each `SentAsDiff` part and moves `PartDiffs<C>` into Replicon's history each frame), their tests. After Batch 2.
- [ ] `units/map/lowered_samples.rs:83-86` — `SentOnChange` resends the whole list — `SentAsDiff`, its writes through `PartDiffs::apply`.
- [ ] Test (net-harness): a client that holds the map receives, for a second flatten, a diff of exactly that flatten's lowered samples, and its `MatchGround` equals the server's; a client that joins after the flattens receives the whole list once.

##### Batch 3 — public preconditions (units)
Files: `units/units_world/mod.rs`, `units/spawning/spawner.rs`, `units/contracts/face_goals.rs`.
- [ ] `units/units_world/mod.rs:106-109` — `debug_assert!` — `assert!`.
- [ ] `units/spawning/spawner.rs:49-52, 70-73` — `debug_assert!` — `assert!`.
- [ ] `units/contracts/facings.rs:35-48` — two asks for one unit turn it twice — the turn pass sorts the goals by unit and `assert!`s none repeats. Test: two asks for one unit in one tick panic, naming the unit.

##### Batch 4 — one shape per concept (units, actions)
Files: `units/contracts/life.rs`, `units/kind/dead.rs`, `units/contracts/lifespan.rs`, `units/contracts/timed_death.rs`, `units/units.rs`, `units/spawning/spawn_callbacks.rs`, `actions/player_bars.rs`, `actions/actions_effect.rs`, `actions/actions_api.rs`, the 6 `UnitLife::lives` callers, `orders/src/unit_orders.rs:229`.
- [ ] `units/contracts/life.rs:94-106` — `UnitLife::lives` — `holds_living_life`.
- [ ] `units/contracts/lifespan.rs:51-61`, `units/contracts/timed_death.rs:43-53` — duplicate observers — `DueWhileLiving` impls and `Dead::revived::<T>`; `units.rs:178-179` declares `Dead::revived::<Lifespan>`, `::<TimedDeath>`.
- [ ] `units/spawning/spawn_callbacks.rs:26, 35-41` — `pub run`, empty batch runs, `hook` — `pub(crate)`, returns on an empty batch, `callback`.
- [ ] `actions/player_bars.rs:113-137` and `set_making`, `actions/actions_effect.rs:63-67`, `actions/actions_api.rs:85-91` — `barred: bool`, `refuse(Option<&Self>)` — `BarChange`, `refuses(&self, …)`.
- [ ] Test: `player_bars.rs` test's `refuse(None, …)` case moves to the caller's own `Option` handling; a `Dead::revived` case for both parts in the lifespan and timed-death tests.

##### Batch 5 — shared ownership and visibility (units, actions)
Files: `units/map/region_book.rs`, `units/types/tag_book/mod.rs`, `actions/slot_kind_book.rs`, `actions/lib.rs`, `units/lib.rs`, `orders/src/priority_effect.rs`, `capabilities/tests/orders/guard.rs`, the three outside readers of `SlotKindBook.0`.
- [ ] `units/map/region_book.rs:13` — `Arc<[MapRegion]>` + `Clone` — `Box<[MapRegion]>`; the test builds a fresh book.
- [ ] `units/types/tag_book/mod.rs:27, 97-99` — `Arc<[TagSet]>` handle — `Box<[TagSet]>`, `&[TagSet]`; `priority_effect.rs:48` takes `PrioritySets` by `resource_scope`.
- [ ] `actions/slot_kind_book.rs:14` — `pub` field — private, `kinds()`, `shared()`.
- [ ] `actions/action_load.rs:21-25`, `actions/lib.rs:115-213`, `units/lib.rs` — items no outside caller or public signature names (`ActionLoad` and its fields, `EffectNames`, `StartBarBook`, `ModeReachPatch`, `PlayerCooldown`, `UnitTypeBooks`) — `pub(crate)`, out of the `pub use` list.

##### Batch 6 — `actions` layout and `Units`' impls (actions, units)
Files: every `actions/src` file (moves only), `units/units.rs`, `units/units_rules.rs`.
- [ ] `actions/lib.rs:27-113` — 91 root modules — the groups of *Module layout*; `Actions`, `ActionsSystems` to `actions.rs`.
- [ ] `units/units_rules.rs` — second file of `impl Units` — merged into `units/units.rs`.
- [ ] `units/units.rs:322-333` — one-caller `kinds` — inlined into `declare`, with `units.rs:159-164`'s rider states beside the others.

##### Batch 7 — fixtures (actions, combat tests)
Files: `actions/action_book.rs`, `actions/rank_values.rs`, `actions/lib.rs`, `actions/action_slots/action_progress/tests.rs`, `combat/src/pulse_times.rs`.
- [ ] The 7 hand-built `Action`/`RankValues` literals — `RankValues::FREE` and `Action::test(kind, ranks)` in `internals`, struct-update syntax at each site.

##### Batch 8 — comments and the scan budget (units, actions, docs)
Files: `units/index/unit_tracker.rs`, `actions/holds.rs`, `docs/research/change-scans.md`.
- [ ] `units/index/unit_tracker.rs:179-185` — "visits the units that changed … alone" — says it visits every unit of the group and reads its change ticks.
- [ ] `actions/holds.rs:57-63` — same for `hold_charges`.
- [ ] `docs/research/change-scans.md` — rows for the grid refreshes (summed over the `before_reading` sites), `Holds::hold_waits` and `PublicTimers::list`, by the note's own method. Only on the user's request for benches; until then the gap stays in the issue log.

#### 6. Seen outside the part

- `crates/capabilities/mode/src/mode_api.rs:512-514, 1534` — the grant check counts slots from the batch's view snapshot, so two calls of one batch can pass it together (F3's trigger).
- `crates/capabilities/orders/src/priority_effect.rs:48` — clones `TagBook`'s `Arc` only to hold `PrioritySets` mutably beside it.
- `crates/capabilities/combat/src/pulse_times.rs:301`, `combat/src/turret/aiming.rs:25`, `orders/src/next_turn.rs:104`, `production/src/train_queue.rs:79` — four more hand-written `Remove<Dead>` revival observers (F7).
- `crates/capabilities/navigation/src/deck_walking.rs:65-69` — chooses `drain_life` or `kill` by whether the unit holds a life, the precondition F4 leaves to `debug_assert!`.
- `crates/capabilities/combat/src/pulse_times.rs` — another hand-built full `RankValues` literal (F13).

### Part 03: the rest of capability core (script, declarations, values, players, visibility, names, deliveries, states)

Scope: `source/crates/capabilities/core/{script,declarations,values,players,visibility,names,deliveries,states}`, about 27 k lines. I read these fully: crate roots, `ScriptHost`, `ScriptApi`/`ApiBuilder`, `Ctx`/`Frame`/`CallExtensions`/`Effects`, `ScriptBatch`, `CallStart`/`BudgetOf`/`ScriptBudgets`/`ScriptLimits`, `ScriptMemory`, `PendingCalls`, `View` and its rows, columns and handle, `Declarations`/`Module`/`InstallCx`/`ById`, `MatchNames`/`Names`/`TypedList`, `Players`/`TickSelects`/`Select`/`PlayersCall`/`PlayerResources`, `Visibility`/`Recipients`, the deliveries crate root and hooks, and `states`. I sampled the rest. I did not run cargo: this brief forbids it.

#### 1. Summary

The part is in good health. The Rhai sandbox is a raw engine with every limit set explicitly. Operation counting is deterministic, and native list work is charged to the call. `Declarations` has no default methods, there are no production module cycles, and errors and data are typed at the boundary. The defects come from five root causes:

1. **R1: a script value can outlive its call, and nothing guards that.** A bot's `this` memory accepts any `Dynamic`, `Unit` handles included. A handle is a row index into a view that is read again each phase. A kept handle therefore panics, reads another unit, or reads a unit the bot cannot see. `Unit::read` also gives any crate the row without naming a `DataKind`.
2. **R2: what a package states has no engine ceiling.** `ScriptLimits` checks only that each budget is at least `per_call`, so a rules package can make one call, or one tick, effectively unbounded. The Rhai size limits and `PendingCalls` have no test or stated bound.
3. **R3: what a call starts with is a flat bag of options, not a sum by role.** `CallStart` has 16 `pub` fields. Every role-specific field is optional, and two hold the same truth. `Frame` holds `Option<CallStart>` with panicking getters. A hook's purity is read from its name prefix.
4. **R4: some declarations live in the wrong crate.** `MatchEntity` sits in `players`, above `units`, so one part of `units` is declared by two modules. A generic type-map lives in `names`. One names table has two holders.
5. **R5: restore checks and boundary parsers miss cases.** `PlayerResources::check` accepts negative amounts. `PackagePath` accepts Windows' `CONIN$`/`CONOUT$`.

#### 2. Findings

##### R1: script values outlive their call

- **F1.** `script/src/scripts/script_memory.rs:37-61` with `script/src/scripts/view/unit.rs:281-346`, `script/src/scripts/view/mod.rs:138,304-306`.
  - Lens: Correctness.
  - Defect: `ScriptMemory::check` refuses only a non-table and a size or depth overflow. Any value is kept in a bot's `this` across thinks, `Unit`, `PlayerHandle`, `DataNode` and `Ctx` included.
  - A `Unit` is `UnitAt::Row(usize)`, an index into rows read again before each phase. On the next think, `Unit::read` → `View::read_row` → `self.rows().units()[at]`, and `admit_row` the same, do one of three things:
    - panic when `at >= len`: units died, so untrusted script data reaches an indexing panic on the server's bot driver;
    - read whichever unit now holds row `at`, under the old `id`;
    - read a unit the bot's team does not see, because `sees` is checked only when the handle is made (`view/mod.rs:316-320`).
  - This breaks 06-script-api.md, *A call reads the view as its viewer*, and 03-game-scripting.md, *A bot names a unit by its id*, which refuses keeping handles. The refusal is enforced nowhere.
  - Verdict: **CONFIRMED** by reading the path. `session/bots/src/thinking_bot/mod.rs:122-124` binds the memory as `this`. `check` walks values without looking at their type, and nothing between `call_on` and `read_row` compares the row's id with the handle's.
- **F8.** `script/src/scripts/view/unit.rs:344-346`.
  - Lens: Types ("what can be forgotten is a type").
  - Defect: `Unit::read(|row| …)` is `pub` and gives the whole `UnitRow` without naming a kind. Only `spawn` goes through `admit(DataKind::Prediction)` first (`view_api.rs:101-103`).
  - The design holds every read of a unit's state to name its kind, so that "a getter added later cannot read past it". Today that holds only by convention: 11 callers in other crates use `read`, for example `combat/src/combat_column.rs:155` and `interaction/src/interaction_column.rs:187-245`.

##### R2: package limits without engine ceilings

- **F2.** `script/src/scripts/script_limits.rs:191-198`.
  - Lens: Correctness (bounds).
  - Defect: `ScriptLimits::new` checks only `player, think, mode >= per_call`. The manifest's `per_call` can be `u64::MAX`, and so can each budget. Every tick then has no work bound, which breaks the structural rule *each tick's work has a fixed limit*.
  - A verifier or server that loads such a rules package runs `loop {}` until a call reaches 2⁶⁴ operations.
  - Verdict: **CONFIRMED** by reading. No caller bounds the limits: `apps/import/.../rules_package/mod.rs:197` writes a constant, and `ScriptLimitsData` deserializes with no ceiling. That this hangs a verifier is PLAUSIBLE; a manifest with `per_call = 18446744073709551615` and a spinning hook would confirm it.
- **F21.** `script/src/scripts/pending_calls.rs:124-129`.
  - Lens: Correctness (bounds).
  - Defect: the queue of calls waiting for the mode budget states no upper limit. A mode whose events always outrun the `mode` budget grows the queue, which is state, each tick, so the snapshot and the hash grow with it.
  - Verdict: PLAUSIBLE. A soak with a mode hook costing more than `mode / events per tick` would confirm it.
- **F19.** `script/src/script_host/mod.rs:36-48,132-145` against `script_host/tests.rs`.
  - Lens: Tests.
  - Defect: the per-call memory bounds have no test, and neither do the variable, function and module limits: `MAX_STRING_SIZE` 64 KiB, `MAX_ARRAY_SIZE`/`MAX_MAP_SIZE` 16 384, `MAX_VARIABLES` 256, `MAX_FUNCTIONS` 256, `max_modules(0)`. Only the operation limit and the call depth are pinned (`tests.rs:285-335`). A Rhai upgrade that changes how a limit counts would pass unnoticed.
  - The worst-case memory of one call, which follows from these limits, is stated nowhere either.

##### R3: the call's start is a bag of options

- **F5.** `script/src/scripts/call_start.rs:213-235`.
  - Lens: Types (illegal states).
  - Defect: `CallStart` has 16 `pub` fields, and `role` is a tag whose per-role fields are each optional. Every combination can be built, as the 8 struct-update sites outside the crate do, for example `deliveries/src/delivery_hooks.rs:115-120`:
    - an `Action` call with `action: None`;
    - `listed: Some` on a non-mode role;
    - a `Bot` call that `Writes`;
    - `sight.player_slot != payer`.
  - Consequences:
    - `BudgetOf::of_call` carries a `Bot` arm that only an illegal state reaches (`budget_of/mod.rs:34`).
    - `payer` and `sight` are two sources of one truth for a bot (`call_start.rs:319-326`).
    - `Purity` is stored, although the role and the call's kind decide it.
- **F6.** `script/src/scripts/frame/mod.rs:203-224,226-276`.
  - Lens: Types / Correctness.
  - Defect: `Frame.call: Option<CallStart>` is `None` only before the first call, and then keeps the last call forever.
  - Two kinds of getter disagree on what that means:
    - `now`, `rank`, `depth`, `package` and `param` panic through `running()` with `None`;
    - `role`, `acting`, `payer` and the rest return `None` before the first call, and the *previous* call's value after a call ends.
  - So `Ctx::admit`/`require`, made outside a call, judge by a stale role (`ctx.rs:93-114`).
- **F7.** `script/src/scripts/hook.rs:28-55`.
  - Lens: Code ("no data in strings").
  - Defect: a hook's purity is `name.starts_with("calc_")`, and `session/package/.../load_check.rs:198` reads it. `HookDecl` already carries `ROLE` as a type-level constant. Purity is a fact of the hook type, decided once, and is re-derived from text at every read.

##### R4: declarations in the wrong home

- **F9.** `players/src/players.rs:82-87,174` with `units/src/units.rs:232-233`.
  - Lens: Structure (one declaration per part).
  - Defect: `LoweredSamples` and `PlayArea` are `units`' state: `units` declares their components. Their host rule and spawn part are declared by `players`, because the `MatchEntity` kind lives in `players`, and `players` depends on `units`.
  - One part is therefore declared by two modules. This breaks *What a module adds is declared once* (AGENTS.md Direction). A new map part on the match must edit `players`.
- **F10.** `names/src/typed_list.rs:27-134`.
  - Lens: Structure (dependencies).
  - Defect: `TypedList`/`TypedItem`, a general by-type list (an anymap), lives in `names`, whose job is the match's names. `script` depends on `names` partly to reach it, for `CallExtensions`, `Effects` and `ViewColumns`.
  - Its home is `common`, which holds what crates that do not depend on each other share, and needs only `std`.
- **F11.** `names/src/match_names.rs:127-173`.
  - Lens: Types.
  - Defect: before a mode sets the teams, every predicate answers yes: `has_team`, `has_player`, `plays_for`, `fields`, `has_allegiance`, `fits_resources`. These are restore checks (`players/src/player_resources.rs:138`, `units/src/units.rs:342,370`, `mode/src/victory.rs:232`).
  - Whether a check is meaningful depends on an `Option` the check cannot see. Any restore that runs before `with_teams` passes them vacuously.
  - Verdict: PLAUSIBLE. It would be confirmed by a restore path that checks state before the mode's load sets the teams.
- **F12.** `script/src/scripts/script_api/api_builder.rs:249-270` against `declarations/src/declarations.rs:132-137`.
  - Lens: Structure (one way).
  - Defect: a hook is recorded through `Declarations::hook`, whose one consumer, `capabilities/src/release/api_binder.rs:41-47`, forwards to `ApiBuilder::hook`. It can also be recorded through `ApiBuilder::hook` directly, inside a module's `api` function.
  - Today all hooks take the first route, but no test sees a module that takes the second. Its hook would then reach the registry while every other consumer of the declarations misses it.

##### R5: restore checks and boundary parsers

- **F3.** `players/src/player_resources.rs:134-140`.
  - Lens: Correctness.
  - Defect: the restore check tests only the widths and `fits_resources`. A snapshot with a negative amount or a negative gain total passes, though the type's invariant is "none or more" (`set` asserts it at :87, `gain` at :67).
  - This breaks the structural rule *Restored state is checked like package data*.
  - Verdict: **CONFIRMED** by reading.
- **F4.** `values/src/package_path/mod.rs:22-41`.
  - Lens: Correctness.
  - Defect: `RESERVED` lacks `CONIN$` and `CONOUT$`, which Windows reserves as console devices in any directory. CPython's `ntpath._reserved_names` lists them beside `CON` and the rest ([ntpath.py](https://github.com/python/cpython/blob/main/Lib/ntpath.py)).
  - A package path `data/conin$` passes the grammar of 03-game-scripting.md, *Package paths are the same on every OS*, which says a path names no file Windows reserves.
  - Verdict: **CONFIRMED** that the grammar admits it. That opening it on Windows reads the console is PLAUSIBLE; opening `conin$` from a package through `store` on Windows would confirm it.

##### Other: interfaces, idiom, shared ownership, granularity

- **F13.** `api_builder.rs:213`.
  - Lens: Interfaces (symmetry).
  - Defect: `bind_set` checks its kind with `debug_assert_eq!`, where `bind`, `call` and `method` `assert!` theirs on the same cold path. A misuse passes a release build silently. The rust rule wants a release `assert!` on cold config paths.
- **F14.** Several files.
  - Lens: Code (named conversions).
  - Defect: enum indices are taken by `as` where a named index exists or belongs: `deliveries/src/deliverers.rs:170,178` (`capability as usize`), `script/src/scripts/script_work.rs:28` (`role as usize`), `role_set.rs:28,41`.
  - Also widening `u32 as usize`: `data_tree/mod.rs:79-284`, `script_failures.rs:55,87`.
- **F15.** `script/src/scripts/script_value/mod.rs:70-72`.
  - Lens: Code (one way).
  - Defect: `ScriptValue::as_num` clones the whole `Dynamic` to try a cast. For a list value that is a deep copy before it fails. `StateValue::num` (`state_value.rs:107-112`) reads the same in place with `read_lock`. These are two routes to one read. The cost is negligible today (1 caller, `stats/src/modifier_effect_data.rs:111`).
- **F16.** `script/src/scripts/ctx_fn.rs:218-219` and the method forms.
  - Lens: Structure (shared ownership).
  - Defect: `Rc::new(self)` shares a bound function between its two registrations, the plain form and the integer form. Every bound function is a fn item or a capture-free closure, both of which are `Copy`, so a `Copy` bound removes the `Rc`.
- **F17.** `players/src/players_call.rs:22-31,98-124`.
  - Lens: Structure (granularity).
  - Defect: `held`, `bots`, `outs` and `played` are four `Vec<bool>`, always cleared, resized and filled together from one query row. That is one record split in four, with four resizes each time a new slot appears. It should be one `Vec<PlayerFacts>`.
- **F20.** `script_memory.rs:70-111`, `script_limits.rs:252-283`.
  - Lens: Tests.
  - Defect: no test shows that a memory refuses a handle (F1), and none shows that limits past a ceiling are refused (F2). Both go in the batches that fix them.

Count by lens:

| Lens | Count | Findings |
| --- | --- | --- |
| Correctness | 5 | F1, F2, F3, F4, F21 |
| Types | 5 | F5, F6, F7, F8, F11 |
| Structure | 5 | F9, F10, F12, F16, F17 |
| Interfaces | 1 | F13 |
| Code / idiom | 2 | F14, F15 |
| Tests | 2 | F19, F20 |
| **Total** | **20** | |

**Cycles.** I built the module graph from `crate::` paths, gated code excluded. Each crate in the part, and `script/src/scripts` and `scripts/view` one level down, has none. The one apparent cycle, `declarations` `section` ↔ `unit_defaults`/`unit_type_data`, comes only from `section/section_readers/tests.rs`.

**Crate layering.** `players → units`, `deliveries → actions, units`, `declarations → script, states`, `names → values`, `values →(ecs) sim, states`. All are same layer or lower. F9 is a placement problem inside the core layer, not a manifest breach.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `script_host/mod.rs:93` `printed: Rc<RefCell<ScriptPrints>>` | Rc+RefCell | Kept. Rhai's `on_print`/`on_debug` take `'static` closures with no user data, so host and closures must share it. | — |
| `script_host/call_meter.rs:10` `CallMeter(Rc<MeterCells>)` with `Cell`s | Rc+Cell | Kept. `Engine::on_progress` is `'static`; the host, its progress closure, `ArraySearch`'s closures and the `View` read one count (02-engine-core.md, A match's host is made by its ctx). | — |
| `scripts/ctx.rs:23` `Ctx(Rc<CtxShared>)` with `RefCell<Frame>` | Rc+RefCell | Kept. It is the engine's default tag, a `'static` `Dynamic`, which every native function reads. Borrow panics are bounded by "no guard across a call" (`ctx.rs:65-69`). | — |
| `scripts/view/mod.rs:56` `View(Rc<ViewFields>)` with `RefCell`s and `Cell` | Rc+RefCell | Kept. Handles are Rhai values (`'static + Clone`) that read the view; the design refuses handles without `Rc<View>` (02-engine-core.md, Each match compiles its scripts). | — |
| `scripts/ctx_fn.rs:218` `Rc::new(self)` | Rc | Replace (F16). | `F: Copy` bound; each registration copies the function. |
| `scripts/arg_ctx.rs` `OnceCell<Ctx>` | lazy cell | Not shared; a per-argument cache. Kept. | — |
| `scripts/data_tree/mod.rs` `Arc<DataTree>` in `DataNode` | Arc | Kept. Immutable, read by the mode and the bots on other threads; `DataNode` handles need it. | — |
| `declarations/src/by_id.rs:20` `Arc<[Option<T>]>` | Arc | Kept. An immutable book, copied cheaply into call extensions at each batch (02-engine-core.md, A batch's calls share what no call changes). | — |
| `declarations/src/book_cx/mod.rs` `Cell<Phase>`, `OnceCell` value, `Arc<Names<UnitType>>` | cell / Arc | Kept. The cells build lazily through `&self` with recursion; the names are immutable and shared with the units' book. | — |
| `declarations/src/spawn_parts.rs:23` `SyncCell<SpawnScratch>` | Bevy cell | Kept. A resource scratch taken through exclusive world access. | — |
| `names/src/match_names.rs:23-25` `Arc<PackageNames>`, `Option<Arc<Teams>>` | Arc | Kept. An immutable resource replaced whole; `View::read_names` detects changes with `ptr_eq`. | — |
| `names/src/kind_names.rs:17`, `tag_names.rs:9`, `teams.rs:15` `Arc<Names<I>>` | Arc | Kept. Immutable tables, pointer-equal by assert (`match_names.rs:42-45,61-65`). | — |
| `players/src/resource_book.rs:13` `ResourceBook(pub Arc<Names<ResourceId>>)` | Arc | Kept as an immutable copy, but it is a second route to `MatchNames::table::<ResourceId>()`. Low priority; no defect seen. | — |
| Rhai's process-global hashing seed (`script_host/mod.rs:115-120`) | global `OnceLock` in Rhai | Kept. Forced by Rhai; set once and asserted. | — |

#### 4. Proposal

##### Data structures

```rust
// script/src/scripts/call_start.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallStart {
    pub now: Tick,
    pub kind: CallKind,
}

/// What a call is, by its role: each role's facts and no other's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    /// An action's own call: a cast, a delivery's hook, a channel's tick.
    Cast(CastCall),
    /// A modifier's hook.
    Modifier(ModifierCall),
    /// A hook of the mode's script at `place`; `payer` the player whose input it answers.
    Mode { place: Option<ListPlace>, payer: Option<PlayerSlot> },
    /// A pure hook of the mode's script at `place`.
    Pure { place: ListPlace },
    /// An AI's `on_think` of `unit`, whose type is of `package`.
    Think { unit: StableId, package: PackageIndex },
    /// A bot's think: it reads as `player` sees and pays from the driver's budget.
    Bot { player: PlayerView },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastCall {
    pub cast: ActionCast,               // action, rank, caster, allegiance, package (kept)
    pub depth: u8,
    pub hit: Option<Hit>,
    pub start: Option<ActionStart>,
    pub dash_delivers: Option<DashDelivery>,
    pub payer: Option<PlayerSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModifierCall {
    pub modifier: ModifierId,
    pub package: PackageIndex,
    pub depth: u8,
    /// The instance's source, if any, with its action at its rank.
    pub source: Option<StableId>,
    pub allegiance: Option<Allegiance>,
    pub action: Option<(ActionId, Rank)>,
    pub payer: Option<PlayerSlot>,
}

impl CallStart {
    pub const fn role(&self) -> ScriptRole;            // derived from `kind`
    pub const fn purity(&self) -> Purity;              // Pure and Bot read, the rest write
    pub const fn payer(&self) -> Option<PlayerSlot>;   // Bot: player.player_slot
    pub const fn acting(&self) -> Option<StableId>;
    pub const fn package(&self) -> PackageIndex;       // Mode/Pure/Bot: PackageIndex::MODE
    pub const fn rank(&self) -> Rank;                  // Rank::FIRST unless Cast or a modifier's action
    pub const fn depth(&self) -> u8;
    pub const fn when_spent(&self) -> Spent;
}
```

- **Responsibility.** `CallStart` is what a call starts with.
- **Invariants.** The enum makes every role-specific field present exactly where its role has it. The checked constructors replace the struct-update sites one for one: `CallStart::cast`, `modifier`, `listed`, `pure`, `think`, `bot`.
- **`BudgetOf::of_call`.** It becomes an exhaustive `match self.kind` with no unreachable arm.
- **Field map.** The fields of `CastCall` and `ModifierCall` are exactly those the 8 current construction sites set (`abilities/src/{casts,channels}.rs`, `combat/src/damage_pass.rs`, `deliveries/src/{delivered,delivery_hooks}.rs`, `stats/src/modifier_hooks.rs`, `mode/src/lib.rs:975`, `scripts/mode_events.rs:180`). The implementer maps each site's `..` overrides onto its variant.

```rust
// script/src/scripts/frame/mod.rs
pub struct Frame {
    /// The call that runs; none between calls.
    call: Option<CallStart>,
    ids: IdAllocator,
    first_taken: Option<StableId>,
    effects: Effects,
    extensions: CallExtensions,
}
impl Frame {
    pub(crate) fn begin(&mut self, world: &World, start: &CallStart) -> Result<(), CallError>; // sets Some
    pub(crate) fn end(&mut self);                                                               // sets None, after apply or on failure
    pub fn running(&self) -> &CallStart;   // panics outside a call: a logic error of the caller
}
```

- **Invariant.** `call` is `Some` exactly while a call runs. `ScriptBatch::run_framed` calls `end` on every exit, success and failure alike.
- **One reader.** All the per-field getters go: `CallStart`'s methods are the one reader (Structure, one way).
- **Outside a call.** `Ctx::admit` and `Ctx::require` outside a call are logic errors and assert. The `internals` probe begins a frame through `Ctx::begin_alone`, as now.

```rust
// script/src/scripts/hook.rs
pub trait HookDecl: 'static {
    const NAME: &'static str;
    const ROLE: ScriptRole;
    const PURITY: Purity;          // new: replaces the `calc_` prefix test
    const PARAMS: &'static [&'static str];
    type Args: ScriptArgs;
}
pub struct Hook { pub name: &'static str, pub role: ScriptRole, pub purity: Purity, pub param_names: …, pub param_kinds: … }
```

- **Name check.** `Hook::of` const-asserts that `PURITY == Reads` exactly when `NAME` starts with `calc_`. The naming rule of 06-script-api.md, *Hooks by name*, stays checked, but is read once at compile time.
- **Caller.** `load_check.rs:198` reads `hook.purity`.

```rust
// script/src/scripts/script_memory.rs
pub enum MemoryRefusal { NoTable, Full, Handle }   // `Handle`: a value that is no data
```

- **Data only.** `ScriptMemory::check` admits `()`, `bool`, `INT`, `Num`, `Vec3`, strings, arrays and maps alone, in the walk it already makes. Any other `Dynamic` type is `Handle`, and the think fails with the memory restored, as for `Full`.
- **Source.** 03-game-scripting.md, *A bot names a unit by its id*: "Refused: keeping handles". With this, no handle outlives its call.
- **Contract assert.** `Unit::read` and `View::admit_row` `debug_assert_eq!(row.id, self.id)` as an internal contract.

```rust
// script/src/scripts/view/unit.rs
impl Unit {
    /// The unit's own facts, those of `DataKind::Unit`, which every viewer that sees it receives.
    pub fn read<R>(&self, read: impl FnOnce(&UnitFacts) -> R) -> Checked<R>;
    /// What `read` reads of the unit's state of `kind`, which the viewer must receive.
    pub fn read_admitted<R>(&self, kind: DataKind, read: impl FnOnce(&UnitRow) -> R) -> Checked<R>;
}
// script/src/scripts/view/unit_row.rs
pub struct UnitRow { pub facts: UnitFacts, pub spawn: Option<Vec3>, /* other kinds' fields */ }
pub struct UnitFacts { pub id, pub position, pub shape, pub team, pub unit_type, pub owner, pub alive, pub targetable, pub tags }
```

- **Invariant.** A read of a field outside `DataKind::Unit` names its kind. The type enforces it: only `read_admitted` reaches it.

```rust
// script/src/scripts/script_limits.rs
impl ScriptLimits {
    /// The most operations of a call or of one budget's tick: what the reference session at
    /// every ceiling runs in one tick, as `docs/research/script-call-cost.md` measures an
    /// operation (02-engine-core.md, Operation budgets).
    pub const MOST_PER_CALL: u64;   // = MOST_BUDGET
    pub const MOST_BUDGET: u64;     // largest power of two ≤ (1/30 s) / (2 + 8) / ns_per_op
}
pub enum LimitsError { BudgetUnderCall, CallOverMost, BudgetOverMost }
```

- **Checked constructor.** `new` checks `per_call <= MOST_PER_CALL` and each budget `<= MOST_BUDGET`, then the existing rule. `TryFrom` delegates to it, as now.

```rust
// script/src/scripts/pending_calls.rs
impl<T> PendingCalls<T> {
    /// The most calls a queue holds from one tick to the next.
    pub const MOST: usize = 4_096;
    /// How many of its first calls run past the budget this tick: those beyond `MOST`.
    pub const fn over(&self) -> usize;   // self.calls.len().saturating_sub(Self::MOST)
}
// script/src/scripts/mode_events.rs
pub trait ModeEvents { /* … */ fn over(&self) -> usize; }   // no default: each queue gives its PendingCalls'
impl<'a, 'w> ModeAnswer<'a, 'w> {
    /// `over`: how many of the first events run with no budget, as `calc_damage` runs, each
    /// still bounded by `per_call`.
    pub const fn new(batch: &'a mut ScriptBatch<'w>, scripts: &'a [ListedScript], now: Tick,
        resume: u8, over: usize) -> Self;
}
```

- **Bound.** `append` and `arrive` add with no assert. Each stage takes `over()` after `arrive` and answers that many of the first events with no budget, so no call waits until the queue is back at `MOST`: between ticks `len() <= MOST` (decision 1, taken at review). The restore check and `Deserialize` refuse a queue past `MOST`. A call run past the budget is counted in the tick's vitals beside the calls that waited.

```rust
// common/src/typed_list.rs  (moved from names; unchanged API)
pub trait TypedItem: Any { … }
pub struct TypedList<T: ?Sized> { … }
```

```rust
// units/src/match_entity.rs  (moved from players)
#[derive(Component, …)] pub struct MatchEntity;
```

- **Declarations.** `Units::declare` takes `kind::<MatchEntity>()`, `host::<LoweredSamples|PlayArea, MatchEntity>()`, `part::<MatchEntity, …>`, and the `match_spawned` check.
- **Spawn.** `Players::spawn_match` keeps spawning the match's entity through `EntityParts::<MatchEntity>`, as players spawn after it.

```rust
// players/src/players_call.rs
#[derive(Debug, Clone, Copy, Default)]
struct PlayerFacts { held: bool, bot: bool, out: bool, played: bool }
pub struct PlayersCall { players: Option<QueryState<PlayerParts>>, resources: Vec<PlayerResources>, facts: Vec<PlayerFacts>, written: bool }
```

Smaller changes:

- `PlayerResources::check` adds `amounts.iter().all(|&a| a >= 0) && gained.iter().all(|&g| g >= 0)`.
- `PackagePath::is_portable`'s `RESERVED` gains `"CONIN$"` and `"CONOUT$"`.
- `ScriptValue::as_num` reads in place: `self.0.read_lock::<Num>().map(|n| *n)`, then the integer.
- `Capability::index()` and `ScriptRole::index()` replace `as usize`.
- `ApiBuilder::bind_set` uses `assert_eq!`.
- `ctx_fn` closures take `F: Copy` with no `Rc`.

These types stay unchanged: `ScriptHost`, `CallMeter`, `Ctx`, `View`, `ViewRows`, `ViewColumns`, `ScriptApi`, `ApiBuilder` (but `bind_set`), `Declarations`, `Module`, `InstallCx`, `ById`, `MatchNames`, `Names`, `Visibility`, `TickSelects`.

##### Ownership graph

Only the changed parts are drawn.

```
Match World (sim thread)                         ownership
├─ non-send ScriptHost
│  ├─ owns Engine ─ closures ─ shared CallMeter (Rc, kept), shared printed (Rc<RefCell>, kept)
│  └─ owns Vec<AST>
├─ non-send Ctx = shared Rc<CtxShared> (kept: Rhai tag)
│  ├─ owns RefCell<Frame>
│  │  └─ owns Option<CallStart{ now, kind: CallKind }>   (Some only within a call)
│  └─ owns View = shared Rc<ViewFields> (kept: handles)
│     └─ owns RefCell<ViewRows> ─ owns Vec<UnitRow{ facts: UnitFacts, … }>
├─ entity MatchEntity  (kind of `units`)  ─ parts LoweredSamples, PlayArea (declared by `units`)
├─ resource MatchNames ─ shared Arc<PackageNames> (kept)
└─ component PlayerResources (restore-checked ≥ 0)

Bot driver (server, same thread)
└─ PacedBot ─ owns ScriptMemory(Dynamic map of data only; no handle by check)
```

##### Call graph

```
ScriptBatch::run(start: CallStart, body) -> Result<T, CallError>          script
├─ View::set_sight(CallSight::of(&start))
├─ Frame::begin(&World, &CallStart) -> Result<(), CallError>             (frame.call = Some)
├─ body(batch)
│  └─ ScriptBatch::call::<H>(ScriptId, H::Args) -> Result<ScriptValue, CallError>
│     ├─ BudgetOf::of_call(&CallStart) -> Option<BudgetOf>            (exhaustive on CallKind)
│     └─ ScriptHost::call(&mut Budget, ScriptId, &str, args) -> Result<Dynamic, ScriptError>
├─ Frame::apply(&mut World)            (if start.purity() == Writes)
└─ Frame::end()                        (always)

ScriptBatch::call_on::<OnBotThink>(&mut Budget, ScriptId, &mut ScriptMemory, args)
├─ ScriptHost::call_on(...)
└─ ScriptMemory::check() -> Result<(), MemoryRefusal>   (NoTable | Full | Handle) → restore on Err

script getter (any crate) on Unit
├─ Unit::read(|&UnitFacts| ..) -> Checked<R>                       (no kind: Unit kind only)
└─ Unit::read_admitted(DataKind, |&UnitRow| ..) -> Checked<R>
   └─ View::admit_row(usize, DataKind) -> Checked<()>

Manifest load (package)
└─ ScriptLimits::try_from(ScriptLimitsData) -> Result<ScriptLimits, LimitsError>
```

##### Module layout

- `script/src/scripts/call_start.rs` holds `CallStart`, `CallKind`, `CastCall`, `ModifierCall`, `ActionCast`, `Spent` and `Purity`. If the file passes the one-major-type rule's comfort, `CastCall` and `ModifierCall` may each take a file beside it.
- `script/src/scripts/view/unit_row.rs` gains `UnitFacts`, a satellite of `UnitRow`.
- `common/src/typed_list.rs` is new; `names/src/typed_list.rs` goes.
- `units/src/match_entity.rs` is new; `players/src/match_entity.rs` goes.
- Dependencies: `script → common` for `TypedList`, already a dependency. `names` no longer exports `TypedList`. `players → units` is unchanged.
- No module cycle appears.

##### Decisions

- **A bot's memory holds data alone, checked after each think.** Refused:
  - a generation stamp on every `Unit` with a check at each read, which costs a compare on every getter of every role to guard a case only the bot role can make;
  - the walk left as it is, the current state.
  - Source: 03-game-scripting.md, *A bot names a unit by its id*, and *A bot keeps a memory between thinks*, whose check already walks every value.
- **`CallStart` is a sum by role.** Refused: per-field `Option`s with a `role` tag, the current state, which the Rust API Guidelines' [type safety](https://rust-lang.github.io/api-guidelines/type-safety.html) and the workspace's "make illegal states unrepresentable" rule refuse. Bevy's `RunSystemOnce` and rustc's `ty::InstanceKind` model per-kind payloads the same way, as an enum with data.
- **A call's frame holds its start only while it runs.** Refused: stale reads of the last call, which make "outside a call" indistinguishable from "after one".
- **Purity is a constant of the hook type, the prefix checked against it at compile time.** Refused: the prefix as the one source, which is data in a string; dropping the prefix rule, which 06-script-api.md, *Hooks by name*, sets.
- **A hook's waiting calls past their bound run past the budget** (decision 1, the user's, taken at review). The events past `PendingCalls::MOST` run with no budget, so every event is answered on every replica, and the tick's work stays bounded by the events the world makes, as `calc_damage` and `calc_heal` run with no budget (02-engine-core.md, Operation budgets). Refused: dropping the newest event as a failure over budget, as renet and yojimbo drop past a receive bound, which leaves a death's bounty unpaid with only a log line to show it; a fault of the match, as Rhai and Lua abort a script past its operations, under which a large fight in a heavy mode ends the match; the review's `assert!`, which lets a package's events panic the server.
- **The engine bounds each manifest limit, by a measured operation** (decision 2, the user's, taken at review).
  - Value: `MOST_BUDGET` is the largest power of two such that the reference session, every budget at its ceiling, runs its scripts within one tick: `think`, `mode` and eight players' budgets, ten budgets, in 1/30 s, at the ns per operation a new bench measures. The reference session is Zero Hour's skirmish, eight player slots at its 30 logic frames a second, the largest and the fastest of every shipped package. `MOST_PER_CALL` equals it, as one call may spend a whole budget. A power of two leaves the constant stable against a few percent of bench noise.
  - Its cost: neither the rate (`tick_hz` is a `NonZeroU32`) nor the player slots have an engine bound, so a package that declares a faster rate or more slots than the reference gets the ceiling without its promise of a tick; and Zero Hour's 410,000 may exceed it, and then the importer writes the ceiling and the loss of the difference.
  - Source: Ethereum bounds `gasLimit` per block whatever a transaction asks ([Yellow Paper §4.3.4](https://ethereum.github.io/yellowpaper/paper.pdf)); Solana caps a transaction's compute budget at 1.4 M CU ([Solana docs, compute budget](https://solana.com/docs/core/fees#compute-budget)).
  - Refused: trusting the package, which a verifier of an untrusted log cannot do; a fixed cap with no measurement behind it, as 2^24, which bounds a tick but promises no length of one; a check at load of the summed budgets against the session's own rate, under which a package loads at one rate and is refused at a faster one.
- **A unit's facts and its other kinds' fields are two types.** Refused: a `DataKind` argument on every read, noise for the 90 % of reads of the unit's own facts.
- **`MatchEntity` lives in `units`, the lowest module whose parts ride on it.** Refused:
  - the map parts moved to `players`, which puts the map's state outside the module that owns the map;
  - `MatchEntity` in `declarations`, a layer of no kinds.
- **`TypedList` lives in `common`.** It is a problem-type with only `std`, which crates that do not depend on each other share (02-engine-core.md, Modules). Refused: keeping it in `names`, a crate about names.
- **Windows' console devices are reserved names.** Source: CPython's `ntpath._reserved_names` ([ntpath.py](https://github.com/python/cpython/blob/main/Lib/ntpath.py)), which lists `CONIN$` and `CONOUT$` beside `CON`.

#### 5. Plan

##### Batch 1: a bot's memory holds no handle; reads name their kind

Files: `script/src/scripts/script_memory.rs`, `script/src/scripts/view/{unit.rs,unit_row.rs,mod.rs}`, `script/src/scripts/view_api.rs`, the getters in other crates that read `UnitRow` past `UnitFacts`, `session/bots/src/thinking_bot/tests.rs`.

- [ ] `script_memory.rs:37-61`: a handle passes the check (F1). Add `MemoryRefusal::Handle`; `count` admits data types only. Test: a think that stores `ctx.units_tagged(..)[0]` in `this` fails and leaves the memory as it found it; one that stores `unit.id` keeps it.
- [ ] `view/unit.rs:344` and `view/mod.rs:138,305`: the row index is read without checking its id. `debug_assert_eq!(row.id, self.id)` as an internal contract.
- [ ] `view/unit.rs:344-346`: `read` reaches every field without a kind (F8). Split into `UnitFacts` plus `read_admitted(kind, …)`, and move `spawn` and any non-`Unit`-kind reader to it.

##### Batch 2: limits have engine ceilings; the sandbox's bounds are pinned

Files: `script/src/scripts/script_limits.rs`, `script/src/script_host/bench.rs`, `script/src/scripts/pending_calls.rs`, `script/src/scripts/mode_events.rs`, the six `ModeEvents` queues, `script/src/script_host/tests.rs`, `docs/design/02-engine-core.md` (Operation budgets: the ceiling), `docs/research/script-call-cost.md` (the operation's cost), `import/zero_hour` (`SCRIPT_LIMIT`, when it passes the ceiling).

- [ ] `script_host/bench.rs`: no measurement of one operation. Add `atomic/script_host/operations`, a hook of a loop whose operations are counted, and report ns per operation; run it (the user allowed this run with decision 2) and write the result, dated, with the machine by role, to `docs/research/script-call-cost.md`.
- [ ] `script_limits.rs:191-198`: no upper bound (F2). Add `MOST_PER_CALL` and `MOST_BUDGET` from that figure, by the decision's formula written beside them, and `LimitsError::{CallOverMost, BudgetOverMost}`. Test each at its bound and one past it. If Zero Hour's `SCRIPT_LIMIT` of 410,000 passes `MOST_BUDGET`, the importer writes `MOST_BUDGET` and a loss of the difference, and the Zero Hour check's plays show whether a script now runs out.
- [ ] `pending_calls.rs:124`: no stated bound (F21). `PendingCalls::MOST = 4_096` and `over`; `ModeEvents::over` in each of its six queues (`unanswered_deaths.rs`, `unanswered_player_slot_events.rs`, `path_arrivals.rs`, `completed_sites.rs`, `trained_units.rs`, `level_ups.rs`); `ModeAnswer::new` takes `over` and starts those calls unbudgeted; the restore check and `Deserialize` refuse past `MOST`. Tests: a queue of `MOST + 3` events with the mode's budget spent answers exactly the first 3 and keeps `MOST`; a decode of `MOST + 1` is refused.
- [ ] `docs/design/03-game-scripting.md`, An event waits in the scripts that did not answer it: the queue's bound, and that the events past it run with no budget, refusing a drop (an event unanswered, as a bounty never paid) and a fault of the match (a large fight ends it).
- [ ] `script_host/tests.rs`: no test of the size and count limits (F19). One table-driven test: a string of 64 KiB passes and one byte more fails; the same for array and map at 16 384; for 256 variables; for 256 functions at compile; and an `import` fails. State the worst-case memory of a call in `ScriptHost`'s doc comment.

##### Batch 3: `CallStart` as a sum; the frame's call only while it runs; purity a constant

Files: `script/src/scripts/{call_start.rs,budget_of/mod.rs,budget_of/tests.rs,frame/mod.rs,ctx.rs,script_batch.rs,hook.rs,mode_events.rs,call_extension.rs}`, every `HookDecl` impl, the 8 construction sites listed in Proposal, `session/package/src/mode_packages/load_check.rs:198`, `session/bots/src/thinking_bot/mod.rs`.

- [ ] `call_start.rs:213-235`: a flat bag of options (F5). Build `CallStart { now, kind: CallKind }` with the derived methods.
- [ ] `budget_of/mod.rs:28-41`: an unreachable `Bot` arm (F5). Make the match on `CallKind` exhaustive; keep the budget table test's cases, adapted.
- [ ] `frame/mod.rs:203-276`: the start is stale after a call, and getters panic or not by field (F6). Add `Frame::end`, called by `ScriptBatch::run_framed` on every exit; the getters fold into `running()`'s `CallStart` methods; `Ctx::admit` and `require` assert that a call runs.
- [ ] `hook.rs:28-55`: purity read from the name (F7). Add `HookDecl::PURITY` and `Hook::purity`, with a const assert against the `calc_` prefix.

##### Batch 4: declarations in their homes

Files: `units/src/{match_entity.rs,units.rs,lib.rs}`, `players/src/{players.rs,match_entity.rs,lib.rs,players_world.rs}`, `common/src/{typed_list.rs,lib.rs}`, `names/src/{typed_list.rs,lib.rs,kind_names.rs}`, `script/src/scripts/{call_extension.rs,frame/effects/mod.rs,view/view_column.rs}`, `docs/design/02-engine-core.md` (Modules table text, if it names where the match entity lives).

- [ ] `players/src/players.rs:82-87,174`: a units part is declared by players (F9). Move `MatchEntity` and its spawn-time parts and check to `units`.
- [ ] `names/src/typed_list.rs`: a general type in `names` (F10). Move it to `common`.
- [ ] `players/src/players_call.rs:22-124`: four parallel vectors (F17). Make one `Vec<PlayerFacts>`.

##### Batch 5: restore and boundary gaps, small cleanups

Files: `players/src/player_resources.rs`, `values/src/package_path/{mod.rs,tests.rs}`, `script/src/scripts/{script_value/mod.rs,script_api/api_builder.rs,ctx_fn.rs,script_work.rs,role_set.rs}`, `deliveries/src/deliverers.rs`, `capabilities/src/release/tests/mod.rs`.

- [ ] `player_resources.rs:134-140`: negative amounts pass the restore check (F3). Check `>= 0` for amounts and totals; add a restore flaw test.
- [ ] `package_path/mod.rs:27-31`: `CONIN$`/`CONOUT$` are accepted (F4). Add them to `RESERVED`; extend the path test's refused table with `conin$`, `CONOUT$.txt`.
- [ ] `script_value/mod.rs:70-72`: `as_num` deep-copies (F15). Read in place.
- [ ] `api_builder.rs:213`: `debug_assert_eq!` (F13). Use `assert_eq!`.
- [ ] `ctx_fn.rs:218` and the method forms: an `Rc` per binding (F16). Use an `F: Copy` bound.
- [ ] `deliverers.rs:170,178`, `script_work.rs:28`, `role_set.rs:28,41`: `as usize` and `as u8` on enums (F14). Use named `index()`.
- [ ] `capabilities/src/release/tests`: no test sees a hook recorded outside `Declarations::hook` (F12). Add a test that every hook in `ScriptApi::hooks()` is one a module's declarations name, which the binder walk already lists.

F11 (`MatchNames` before teams) is left for research and goes to the issue log. The fix depends on whether any restore checks state before `with_teams`, which must be confirmed first.

#### 6. Seen outside the part

- `session/bots/src/thinking_bot/mod.rs:122-124`: binds a memory that may hold view handles across thinks; this is the consumer of F1.
- `capabilities/combat/src/combat_column.rs:155,186`, `capabilities/interaction/src/interaction_column.rs:187-245`, `capabilities/vision/src/vision_column.rs:56`, `capabilities/capabilities/src/bot/bot_api.rs:225,270`: read `UnitRow` through the kind-free `Unit::read`; they are touched by batch 1 (F8).
- `units/src/units.rs:342,370`, `mode/src/victory.rs:232`, `mode/src/match_end.rs:61`: restore checks that pass vacuously when `MatchNames` holds no teams (F11).
- `capabilities/capabilities/src/release/api_binder.rs:41-47`: the one consumer of `Declarations::hook`, which forwards to a second public route (F12).

### Part 04 — `capabilities/capabilities` and `capabilities/mode`

#### 1. Summary

Both crates are in good shape where it counts most. The release's module walk is one list read by every consumer: install, catalog, books, binder, state lists and audits. Install-time facts become facts of the schedule. The two crates have no production module cycle. Shared ownership is small and justified. The defects come from six causes:

- **Knowledge of individual modules or kinds is hand-written in the glue instead of declared once.** Examples: `LoadNames::has`'s list of kinds, and the bot module's capability being stated twice in disagreeing forms. Some fixtures sit in the umbrella crate although they need no crate above their own.
- **Computations are copied rather than shared.** Activity/stuck classification exists three times, the cost-target lookup twice, the decision to load test modifiers twice, and several test helpers are duplicated.
- **Script-driven state and work have no bound or pay per item.** Mode timers are unbounded; `can_start` allocates per candidate; the income pass polls every income unit each tick.
- **One group-key bug is plausible.** A mode's order applies the first unit's resolved directive to every unit of its group.
- **Names and docs have drifted.** There is a bare `slot`, a world location called a place, misplaced or merged doc comments, and genre words.
- **Tests:** they use inexact asserts in places, and per-file payload helpers sit beside `Match::step_orders`.

#### 2. Findings

##### A. Per-module and per-kind knowledge written by hand in the glue

- `crates/capabilities/capabilities/src/books/load_names.rs:83-110` — Structure/Data — `LoadNames::has` hard-codes how five kinds resolve.
  - `CostTarget` resolves through a merge of the pools and resources tables.
  - `ModifierId`, `ActionId`, `Param` and `Filter` return `None`.
  - Every other kind with no table falls to `_ => false`.
  - So a new kind of a capability that resolves another way is silently "missing", and only an edit of the glue fixes it.
  - The design refuses exactly this: 02-engine-core.md, *A module declares the names of its ids*, "Refused: … a method for each kind on the resolvers of the actions and the load, which a new capability's names edited". **The code is wrong, not the design.**
  - The package-own kinds already carry `NameScope::Package` in their `NameKind` (`values/src/{action_id,modifier_id,param}.rs`), so the list repeats a fact the data holds.
  - `Filter` is `NameScope::Match` but is answered as package-own, which is a second, inconsistent truth.
- `crates/capabilities/capabilities/src/bot/bots.rs:15-26` with `bot/bot_api.rs:43` — Structure/Interfaces — the `Bots` module declares `CAPABILITY: None` (it runs in every match). Yet every call it binds is tagged `.capability(Capability::Orders)`, including `ctx.player`, `ctx.time_ms`, `ctx.data` and `ctx.input`, which read nothing of Orders.
  - Its column (`BotColumn`) reads Orders' `Guard`/`Hunt`/`WanderAbout`/`Waypoints` and Production's `ActivityQuery`. It fills a row per unit on each view read, even in a match without Orders, where `is_idle` belongs to Orders' API.
  - The module's capability is stated twice and the two statements disagree. CONFIRMED by reading.
  - Its effect, whether a match without Orders binds or refuses these calls, is PLAUSIBLE. Confirm by tracing `MemberDecl::capability` through the load's script-use check.
- `crates/capabilities/capabilities/src/fixtures/stats.rs` (whole), `fixtures/vision.rs` (whole), `fixtures/navigation.rs` and `fixtures/walker_spawn.rs` — Structure (test home) — each trait is documented "the test fixtures of `X` that need a crate above its own", yet its imports name only `X`'s crate and lower ones:
  - stats: `stats`, `units`, `names`, `declarations`, `values`, `sim`
  - vision: `vision`, `units`
  - navigation: `navigation`, `units`
  - The crate's AGENTS.md puts a helper in the umbrella only when it needs a higher crate. CONFIRMED by their `use` lists.
- `crates/capabilities/capabilities/src/release/mod.rs:490` → `fixtures::stats`, and `fixtures/units.rs:20` → `release::Release` — Cycles — `release` ↔ `fixtures` import each other in `internals` code. The edge to cut is `release → fixtures`, which disappears when `StatsFixtures` moves to `campfire-stats`' internals (A above).

##### B. One computation, several copies

- `crates/capabilities/capabilities/src/match_probe/mod.rs:133-137` (`write`), `:409-418` (`ProbeState::holds`) and `match_vitals.rs:68-75` (`units`) — Reuse — three copies of "activity, then stuck ticks, then `walks_stuck` against `Progress::stuck_after(rate)`". A change to what counts as stuck must be made three times.
- `crates/capabilities/capabilities/src/books/load_names.rs:94-103` and `fixtures/units.rs:135-140` — Reuse — the same "pools or else resources, empty tables when absent, then `CostTarget::named`" lookup twice.
- `crates/capabilities/capabilities/src/release/mod.rs:564-577` (`finish_open`) and `:727-731` (`refusal_into`) — Reuse — two different tests for "does this match load the test modifiers":
  - `finish_open`: the `ModifierBook` is present and the first test tag is named in the `UnitTypeBook`.
  - `refusal_into`: `Stats::loads_test_modifiers`, which checks the modifier itself.
  - Two routes to one decision (CLAUDE.md: One way to do each thing).
- Tests — Setup:
  - `tests/combat/assists.rs:19` and `tests/combat/streaks.rs:81` define the identical `held`.
  - `tests/interaction/pickups.rs:186` and `tests/combat/mines.rs:67` define the identical `healths`.
  - Payload helpers of each file wrap `Order::payload` for `step_with`: `tests/orders/mod.rs:130` `move_to`, `tests/orders/groups.rs:270` `orders_of`, `tests/items.rs` `trades`, and `tests/interaction/mod.rs:198` `order`. Meanwhile `Match::step_orders` (`src/release/match.rs:108`) exists.
  - Count: 110 `step_with(` calls against 26 `step_orders(`.
  - 02-engine-core.md *Shared queries* refuses "a helper of each test file".

##### C. Script-driven state and work without a bound or with a cost per item

- `crates/capabilities/mode/src/timers.rs:65-101` — Correctness/Resources — `Timers` has no upper bound.
  - Each `ctx.timer` queues an `insert`, which is O(n) through `Vec::insert` after a `partition_point`.
  - `set` neither replaces nor refuses a held timer of the same `(script, name)`. A mode script that sets a repeating timer in a hook that runs every tick therefore adds one timer per tick for the whole match.
  - That grows the state, snapshot and hash, and every `insert` and `cancel` (`retain`) costs O(n).
  - `SimResource::check` (`:118-133`) bounds `next_seq`, not the length, so a restore accepts any count.
  - Breaks "Everything has a bound" and the structural rule "Each tick's work has a fixed limit or a cost in proportion to the units that take part".
  - PLAUSIBLE. Confirm with a mode script whose `on_input` calls `ctx.timer("t", 1000, true)` each tick, then read `Timers.timers.len()`.
- `crates/capabilities/capabilities/src/bot/bot_api.rs:232` and `:241` — Resources — `ScriptText::from(names.name(held)) == *action` builds a Rhai string for every candidate action. That is one heap allocation (the `Rc` behind `ImmutableString`) per action in the unit's slots, per `can_start`/`can_start_unpaid` call. A bot that checks each of its units' actions every think pays (units × actions) allocations per think, all avoidable with a `&str` comparison.
- `crates/capabilities/mode/src/income_clock.rs:118-170` — Resources/Direction — `IncomeClock::pay` walks every unit of an income each tick. It reads its owner to detect a capture and its clock to find a due period. Direction says "a pass visits what changed".
  - The engine already has both mechanisms: `TimedProcess` with `DueIndex` (used by `combat::Respawn`, `Decay`, `Deployment`, `PulseTimes`, `areas::Area`), and the side-change path, `UnitsWorld::change_side`, which runs `LeaveCallbacks` with `LeaveCause::Owner` (`core/units/src/units_world/mod.rs:141-148`).
  - Cost: one query item plus one 32-byte clock copy per income unit per tick. Small at Zero Hour's scale (tens of units), but it is the one per-tick poll in the mode.

##### D. Group key of a mode's order

- `crates/capabilities/capabilities/src/order/order_effect.rs:103-125` — Bugs — units are grouped by `(player_slot, slot)`, and each group sends `group[0].directive` to every unit. Each unit's directive was resolved separately by `UnitRefs`, and the doc says a searched build place is one "which each builder runs" (`mode_refs.rs:50-52`).
  - `BuildPlaces::nearest` searches at the builder's own height and with its own placer (`production/src/build_places.rs:69-77`). Two builders of one owner and one slot can therefore resolve different places, and the second then builds at the first's place.
  - PLAUSIBLE. Confirm with two builders of one player at different heights (a deck) given one `ctx.order` with a `near` place.

##### E. Names and docs

- `crates/capabilities/capabilities/src/order/order_effect.rs:31` and `order/mode_refs.rs:61` — Names — a bare `slot: Option<u8>` for an action slot. 02-engine-core.md *A player slot is a session's player, an action slot a unit's* says "a bare `slot` names neither".
- `crates/capabilities/capabilities/src/order/queued_place.rs:8` — Names — `QueuedPlace` names a world location. 02-engine-core.md *A place is a position in an ordered whole* refuses "`place` for a world location". The trait slot it fills, `OrderRefs::Place`, is the units crate's (outside).
- `crates/capabilities/capabilities/src/match_probe/mod.rs:207` — Code (doc) — the doc of `selects` ("Whether it prints the unit `id`…") sits on top of `write_work`'s, and `selects` has none. CONFIRMED.
- `crates/capabilities/capabilities/src/match_probe/mod.rs:332` — Code (doc) — `aimed`'s doc ("The target of an action under way…") sits on `attack_aim`, and `aimed` has none. CONFIRMED.
- `crates/capabilities/mode/src/mode_api.rs:1592-1593` — Code (doc) — two docs of `timer` are run together ("Queues a timer…" then "Sets the timer…"). CONFIRMED.
- `crates/capabilities/capabilities/src/fixtures/stats.rs:21-22` — Code (doc) — the doc lists the free stats without `mana_share`, which `rules` declares (`:61`). CONFIRMED.
- `crates/capabilities/capabilities/src/release/match.rs:117` — Direction — `TEST_RATE`'s doc says "The MOBA's 30 ticks a second", which ties the generic test rate to one genre.
- `crates/capabilities/capabilities/src/bot/bot_api.rs:143` — Direction — the generated API reference text of `can_start_unpaid` says "as a computer side finds a factory for a team", a game's own term. The crate's AGENTS.md says "no genre words in production code".

##### F. Granularity and symmetry

- `crates/capabilities/mode/src/mode_api.rs:117` and `:1939` — Granularity/API symmetry — `StateAccess`, a script handle type of its own, lives in the 1942-line `mode_api.rs`, while its sibling `PlayerStateAccess` has `player_state_access.rs`.
- `crates/capabilities/capabilities/src/bot/bot_api.rs:30-37` — API symmetry — the hook `OnBotThink` is declared in the API file. The mode keeps its hooks in `mode_hooks.rs`.
- `crates/capabilities/mode/src/error.rs:150-181` — Errors/symmetry — `PlayerSlotPickTextError::PlayerSlot(String)`, `TeamPickTextError::PlayerSlot(String)` and `OptionValueError::Value(String)` keep the text and drop the `ParseIntError`. The sibling parser `ProbeSpecError::Number(#[source] ParseIntError)` keeps the foreign error ("a foreign error is kept as its own type").

##### G. Tests

- `tests/navigation/boxes.rs:453` (`crossed > 0`), `:482` (`across_layers > 0`) and `tests/abilities/charges.rs:680` (`whole > 1`) — Tests/Determinism — inexact asserts where the fixture fixes an exact count or value. The test comments already derive the geometry.
- `tests/production/repairing.rs:71`, `:212`, `:248`, `:278` and `tests/production/following.rs:89` — Tests/Determinism — "within N ticks" bounds, where the deterministic tick count is exact and a change that arrives sooner passes silently.
- Speed: not measured. The brief forbids running cargo, and `target/nextest/default/junit.xml` holds no run of these crates. The 1 s bound is unverified for 560 tests in `tests/` and the mode's unit tests.

Findings by lens: Structure 4 (A ×3, cycle 1) · Interfaces 4 (A2, F ×3) · Code/Reuse 4 (B ×4) · Code/doc and Names 8 (E) · Resources 3 (C1 shared with Correctness, C2, C3) · Correctness 2 (C1, D) · Tests 3 (B4, G1, G2).

Dropped after weighing:
- `Match`'s `Deref<Target = World>`: the design makes the match its world on purpose.
- The `Directive` hand list of four capabilities: a closed sum type the umbrella composes.
- `SystemState::new` per searching mode order: documented, and rare.
- `MatchProbe` allocating a `String` per cell: a diagnostic, run on a period.
- `ModeCall::begin` cloning choices and visits per call: this is the transaction snapshot a failed call rolls back to.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `capabilities/src/release/release_catalog.rs:19` | `static LazyLock<ReleaseCatalog>` | Kept: immutable, derived once from the type-level module list. It is a cache of one source, the list, and no runtime owner exists for type facts. | — |
| `capabilities/src/bot/bot_call.rs:24` | `Arc<[(DeclaredName, ModeParam)]>` | Replace: the Arc serves only as a cache key (`Arc::ptr_eq`). The bot driver owns the params. | `ready(bot: BotKey, params: &[(DeclaredName, ModeParam)], …)`, where `BotKey` is the driver's bot index, cached by key and holding no handle. |
| `capabilities/src/bot/bot_call.rs:26` | `Option<Arc<DataTree>>` | Kept: `DataNode::root` hands an `Arc` to Rhai values that outlive the call. | — |
| `mode/src/match_mode.rs:11`, `mode_call.rs:34`, `calls.rs:23` | `Arc<ModeSpec>` | Kept: an immutable spec read by `Send` systems (the resource) and by the non-send script frame. A borrow cannot be stored in either. | — |
| `mode/src/mode_spec.rs:30`, `:62`, `mode_map/mod.rs:30,58`, `mode_core.rs:102-173`, `tally_book.rs:92` | `Arc<Names<…>>` / `Arc<Teams>` | Kept: the design shares name tables by `Arc` (02-engine-core.md, The match's names are an immutable resource of shared tables). | — |
| `mode/src/game_map.rs:45,62`, `mode_setup.rs:17` | `Arc<DataTree>` | Kept: the root of a script data handle. | — |
| `mode/src/game_map.rs:28` | `Rc<MapFields>` | Kept: a Rhai handle value that scripts clone on every pass. It is non-send, and `Rc` makes the clone O(1). | — |
| `mode/src/marker.rs:10` | `Rc<MarkerInfo>` | Kept: same as `GameMap`. | — |

#### 4. Proposal

##### Root causes it removes

1. Per-kind or per-module knowledge kept in glue.
2. One computation in several copies.
3. Unbounded script state and per-tick polling.
4. A group key that ignores the resolved directive.
5. Drift in names and docs.

##### Data structures

```rust
// crates/capabilities/core/declarations (outside the part; named so the part's change is whole)
/// How the load tells whether a name of a kind that has no table of its own is held.
pub enum NameCheck {
    /// Read from the package that names it, as its modifiers and actions are.
    PackageOwn,
    /// Not a table's name at all (a filter's text): the load does not check it by name.
    Unchecked,
    /// Held when `held` finds it in the match's tables.
    Composite(fn(&KindNames, &str) -> bool),
}
// Declarations gains `fn name_check<I: Named>(&mut self, check: NameCheck)`, no default (the
// `ignored!` list names it in each consumer that skips it).
```

- Each module declares how the load checks a name of each of its kinds that has no table: actions for `CostTarget` (`Composite(CostTarget::held)`), names for `Filter` (`Unchecked`). A kind whose `NameKind` scope is `Package` is `PackageOwn` by its own data, with no declaration.
- Invariant: every kind a script argument can name (`GivenNames` of every registered call) has a table or a check. A release test walks the bound API and asserts it, so a new kind left out fails a test, not the load.

```rust
// crates/capabilities/capabilities/src/books/load_names.rs
pub struct LoadNames {
    tables: KindNames,
    sets: NameSets,
    checks: NameChecks,               // new: the declared NameCheck of each kind, by NameKind
    scripts: NamedScripts,
    texts: NamedTexts,
    state_fields: StateFields,
    handle_params: BTreeSet<DeclaredName>,
}
impl LoadNames {
    pub fn has(&self, kind: NameKind, name: &str) -> Option<bool>; // table → set → check; no per-kind match
}
```

```rust
// crates/capabilities/actions (outside the part): the one home of the cost-target lookup
impl CostTarget {
    pub fn held(tables: &KindNames, name: &str) -> bool;
    pub fn named_in(tables: &KindNames, name: &str) -> Option<CostTarget>;
}
```

- `ViewFixtures::cost_target` (`fixtures/units.rs`) becomes a call to `CostTarget::named_in(names.tables(), name)`.

```rust
// crates/capabilities/capabilities/src/match_probe/unit_doing.rs
/// What a unit does as a probe and the vitals class it: its activity, and whether it walks stuck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnitDoing {
    pub(crate) activity: Activity,
    pub(crate) stuck_ticks: Option<u32>,
    pub(crate) walks_stuck: bool,
}
impl UnitDoing {
    pub(crate) fn of(parts: ActivityParts<'_>, progress: Option<&Progress>, stuck_after: u32) -> Self;
}
```

- This is the one classification. `MatchProbe::write`, `ProbeState::holds` and `MatchVitals::units` call it, and `MatchProbe::walks_stuck` goes. Invariant: `walks_stuck` implies `activity == Walking`, enforced by `of`, which alone builds it (private fields, `pub(crate)` reads).

```rust
// crates/capabilities/mode/src/timers.rs
pub struct Timers { timers: Vec<Timer>, next_seq: u64 }
impl Timers {
    /// The most timers a match holds at once.
    pub const MOST: usize = 4_096;
    /// Sets the timer `start` gives, `after` ticks from `now`, in place of the one of its
    /// `(script, name)` if one is held, which ends as `cancel` ends it; `TimersFull` when none is
    /// held and `MOST` are.
    pub fn set(&mut self, now: Tick, start: TimerStart) -> Result<(), TimersFull>;
    /// Whether `script` holds a timer of `name`.
    pub fn holds(&self, script: ListPlace, name: &TimerId) -> bool;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimersFull;                       // mode/src/error.rs
// ModeRefusal gains `TooManyTimers`; `ctx.timer` counts the held timers plus the new names its
// batch queued, a name held or already queued adding none, and refuses past MOST, so the
// effect's `set` never fails in a sound run (`expect` there); `SimResource::check` adds
// `self.timers.len() <= Self::MOST` and that no two timers share a `(script, name)`.
```

```rust
// crates/capabilities/mode/src/income_clock.rs
impl TimedProcess for IncomeClock {
    const RUNS: TimedRuns = TimedRuns::Server;
    const KEPT: TimedKept = /* the kind that sets time at spawn and in pay */;
    type Parts = &'static IncomeClock;
    type Books = ();
    fn due(_: &(), clock: &IncomeClock) -> Option<Tick>;   // Some(clock.next)
}
impl IncomeClock {
    /// The leave callback of an owner change: restarts the period and pays a due bonus.
    fn on_side_change(world: &mut World, units: &[Entity], cause: LeaveCause);
}
```

- `pay` then visits only the units `DueIndex<IncomeClock>` gives for the tick. A capture is paid on the side-change path, which is the only way an owner changes (02-engine-core.md, A removal runs its callbacks on the remover's path), so the per-tick owner poll is gone.
- Invariant: a clock's `owner` equals the unit's `Owner`, already held by `SimComponent::check`.

```rust
// crates/capabilities/capabilities/src/order/order_effect.rs
struct UnitTakes { player_slot: PlayerSlot, action_slot: Option<u8>, id: StableId, directive: Directive }
// grouping: sort by (player_slot, action_slot, id); within each (player_slot, action_slot) run,
// units of equal `directive` form one group, the groups in the order of their first unit and each
// group's units in id order; a group is found by a scan of the run's groups, as a run holds few
```

- One command is sent per (owner, action slot, exact resolved directive). Units whose searches resolved different places get separate commands, in a deterministic order: owner, then action slot, then the group's first stable id. A `chunk_by` on directive equality after the id sort is refused: it splits one directive's units wherever another's id falls between them, as two builders' places interleave by id.
- Renames: `UnitRefs.slot` becomes `action_slot`, and `QueuedPlace` becomes `QueuedGround` (variants `At`, `Near`).

```rust
// crates/capabilities/capabilities/src/bot/bot_call.rs
pub struct BotCall {
    key: Option<BotKey>,                     // the driver's bot whose params `values` hold
    data: Option<Arc<DataTree>>,
    values: Vec<(DeclaredName, ScriptValue)>,
    startable: Vec<(StableId, ActionId, StartCost)>,
    begun: Vec<(StableId, ActionId)>,
    orders: Vec<ThinkOrder>,
    inputs: Vec<ThinkInput>,
}
pub fn ready(&mut self, key: BotKey, params: &[(DeclaredName, ModeParam)], data: Option<&Arc<DataTree>>);
```

- `BotKey` is the driver's `u32` bot index, a type of `campfire-capabilities`, `Copy` and `Eq`. Invariant: `values` converts the params of `key`, re-converted when the key changes.

Moves with no change of shape:
- `StatsFixtures` becomes inherent `impl Stats` items in `campfire_stats::internals`.
- `VisionFixtures` becomes `campfire_vision::internals`.
- `NavigationFixtures` and `WalkerSpawn` become `campfire_navigation::internals`.
- `StateAccess` moves to `mode/src/state_access.rs`.
- `OnBotThink` moves to `capabilities/src/bot/bot_hooks.rs`.

##### Ownership graph

```
World (a match)                                      ownership
├─ owns MatchMode ──shared Arc<ModeSpec>── (kept; also held by ModeCall in Ctx's frame)
├─ owns Timers (Vec<Timer>, len ≤ Timers::MOST)
├─ owns DueIndex<IncomeClock>                         (new; installed by `d.timed::<IncomeClock>()`)
├─ owns LeaveCallbacks ── callback IncomeClock::on_side_change   (new registration)
└─ non-send Ctx
   └─ frame extensions
      ├─ owns ModeCall ──shared Arc<ModeSpec> (kept), owns ModeScript ──Rc<MapFields> (kept)
      └─ owns BotCall ── handle BotKey → driver's bot table (was Arc<[params]>),
                         shared Arc<DataTree> (kept)
static ReleaseCatalog (LazyLock, immutable; kept)
BookCx (load) → LoadNames owns KindNames, NameSets, NameChecks (new)
```

##### Call graph

```
Release::checked_books(&BookInput, check) -> Result<Books, CheckedBooksError<E>>
└─ LoadNames::of(&mut BookCx) -> Result<LoadNames, BookError>
   └─ BookCx::name_checks()   (declared by modules through `Declarations::name_check`)
check(&LoadNames) → LoadNames::has(NameKind, &str) -> Option<bool>
   ├─ KindNames::has → NameHeld
   ├─ NameSets::has
   └─ NameChecks::get(kind) → NameCheck::{PackageOwn → None, Unchecked → None, Composite(f) → Some(f(&tables, name))}

ModeSystems::Income: IncomeClock::pay(SimTick, ById<UnitType,TypeIncome>, DueIndex due items, PlayerRowsMut, Local<Vec<Income>>)
   [per tick: only due units; no alloc past warmup]
UnitsWorld::change_side → LeaveCallbacks::run(…, LeaveCause::Owner) → IncomeClock::on_side_change(&mut World, &[Entity], LeaveCause)

ctx.timer → ModeApi::timer(&Ctx, TimerId, ScriptTicks, Repeat, &ScriptValue) -> Checked<()>
   ├─ name new (not Timers::holds, not queued) and held + new queued ≥ Timers::MOST → Err(ModeRefusal::TooManyTimers)
   └─ ctx.queue(ModeEffect::Timer) → Timers::set(now, TimerStart) -> Result<(), TimersFull> (expect; replaces a held name)

OrderEffect::apply(self, &mut World, &mut Frame)
   └─ group by (player_slot, action_slot, directive) → ScriptedCommands::push per group

BotApi::start_cost(&Ctx, &Unit, &ScriptText) -> Checked<Option<StartCost>>
   └─ names.name(held) == action.as_str()     [no allocation]

MatchProbe::write / ProbeState::holds / MatchVitals::units
   └─ UnitDoing::of(ActivityParts, Option<&Progress>, u32) -> UnitDoing
```

##### Module layout

```
capabilities/src/
  books/load_names.rs            LoadNames (checks added)
  bot/{bots.rs, bot_api.rs, bot_call.rs, bot_column.rs, bot_hooks.rs (OnBotThink), bot_key.rs (BotKey)}
  match_probe/{mod.rs, unit_doing.rs (UnitDoing), probe_counts.rs, probe_spec.rs, error.rs}
  match_vitals.rs                uses match_probe::unit_doing
  order/{order_effect.rs, queued_ground.rs (QueuedGround), mode_refs.rs, …}
  fixtures/{abilities, actions, areas, production, units}.rs   (stats, vision, navigation, walker_spawn moved out)
  release/…                      internals no longer import fixtures
mode/src/
  timers.rs (MOST, set → Result), error.rs (TimersFull, ModeRefusal::TooManyTimers),
  income_clock.rs (TimedProcess, on_side_change), state_access.rs (StateAccess), mode_api.rs
```

Module graph of `capabilities` after the change:
- `release → books`, `release → bot`, `release → order` (`match_core` and the `match` internals)
- `bot → order`
- `match_vitals → match_probe`
- `fixtures → release` and `fixtures → order`
- `bench → fixtures` and `bench → release`

It has no cycle: the gated `release → fixtures` edge is gone.

##### Decisions

- **Name checks are declared by the kind's module.** A module declares how the load checks a name of its tableless kind. The load reads that declaration and keeps no list of kinds. Refused:
  - the per-kind `match` in `LoadNames::has`, which the design already refuses (02-engine-core.md, A module declares the names of its ids);
  - a trait method on `Named` with a default, under which a new kind forgets in silence (02-engine-core.md, A consumer names the declarations it ignores).
- **Timers are bounded and refused at the call.** `ctx.timer` past `Timers::MOST` fails the call, like every other refusal a script meets. The restore check bounds the length too. Refused:
  - an unbounded list (CLAUDE.md: Everything has a bound, and the structural rule on each tick's fixed limit);
  - a silent drop, which hides the script's fault.
- **A timer's name is one timer of its script; setting it again restarts it** (decision 3, the user's, taken at review). `set` of a held `(script, name)` ends the held timer and sets the new one, so a hook that sets a repeating timer every tick holds one. Warcraft III's `TimerStart` on a running timer and Godot's `Timer.start` restart the one timer; a browser's `clearTimeout` then `setTimeout` is the same idiom by hand. A call that sets the name of the timer it runs for replaces it, and its firing number then names the ended timer, which `fire` passes over (03-game-scripting.md, A timer fires by its own number). Refused: independent timers of one name, as Unity's `Invoke` and `CancelInvoke`, under which the every-tick pattern fills the bound and then fails the script's calls; a script that wants per-unit timers names them apart, as by the unit's id.
- **`Timers::MOST` is 4,096** (decision 3, the user's). Far past the handful a shipped mode holds, and the size of `PendingCalls::MOST`; a full list is about 160 KB and a `set` shifts at most that, about 10 µs, the worst case of a call. Refused: 1,024, which a mode of per-unit timers in a crowded match may reach; 65,536, 2.6 MB in each snapshot and about 150 µs a set, past what a sorted `Vec` should hold.
- **The income clock is a timed process plus a side-change callback.** This uses the engine's own two mechanisms for "due at a tick" and "owner changed". Refused: a per-tick poll of every income unit (Direction, *A pass visits what changed*).
- **A mode's order groups by its resolved directive.** One command per owner and per directive. Refused: grouping by action slot alone, which assumes every unit resolves the same place.
- **The bot call caches its converted params by the driver's key.** The driver owns the params; the call holds a key. Refused: `Arc` identity as a cache key, which shares ownership only to compare pointers.
- **Fixtures live in the crate of what they fix.** A fixture trait goes in the umbrella only when it needs a higher crate (the crate's AGENTS.md, *Tests*). Refused: the umbrella as a general home, which made `release` and `fixtures` import each other.
- **One activity classification.** `UnitDoing::of` is the only place that decides "walks stuck". Refused: three inline copies.

#### 5. Plan

##### Batch 1 — Mode order grouping and bot hot path

Files: `capabilities/src/order/order_effect.rs`, `order/mode_refs.rs`, `order/queued_place.rs` → `queued_ground.rs`, `bot/bot_api.rs`, and the tests `tests/orders/`, `tests/production/`.

- [ ] `order_effect.rs:103-125` — the group takes `group[0].directive` for all units — group by `(player_slot, action_slot, directive)` as the shape above says. Add a case: two builders of one player at different heights given one `near` order, each building at its own resolved place, with exact points; and three units whose ids interleave two places (ids 1 and 3 at A, 2 at B) give exactly two commands.
- [ ] `order_effect.rs:31`, `mode_refs.rs:61` — bare `slot` — rename to `action_slot`.
- [ ] `queued_place.rs:8` — a world location named a place — rename to `QueuedGround`.
- [ ] `bot_api.rs:232,241` — a `ScriptText` allocated per candidate — compare `names.name(held) == action.as_str()`.

##### Batch 2 — Timers bound

Files: `mode/src/timers.rs`, `mode/src/error.rs`, `mode/src/mode_api.rs`, `mode/src/mode_effect.rs`, the mode's timer tests, `docs/design/03-game-scripting.md`, the test packages' scripts that set one name twice.

- [ ] `timers.rs:65` — `set` has no bound and stacks a held name — `Timers::MOST = 4_096`, `set` replacing a held `(script, name)` and returning `Result<(), TimersFull>`, and `Timers::holds`. Tests: a name set at tick 0 due at 10 and set again at tick 5 due at 20 leaves one timer, due at 20; two names of one script and one name of two scripts stay apart (three timers); a call that sets the name of the timer it runs for leaves the new one and `fire` ends nothing.
- [ ] `mode_api.rs:1594-1610` — `ctx.timer` counts held timers plus the new names its batch queued and refuses with `ModeRefusal::TooManyTimers`. Test: with `MOST` held, setting a held name passes and a new name fails the call.
- [ ] `timers.rs:118-133` — the restore check adds `len <= MOST` and no repeated `(script, name)`. Add a test at `MOST` and at `MOST + 1`, and one of a repeated name, each refused by its case.
- [ ] `docs/design/03-game-scripting.md` — a decision *A timer's name is one timer of its script*, as the decision above; `ModeApi::timer`'s doc comment, which the generated API reference takes, says a held name restarts. Search the test packages' and Zero Hour's scripts for a name set while held (`grep` of `ctx.timer(` per hook); a script whose match moves names its timers apart, so no golden moves.
- [ ] `mode_api.rs:1592-1593` — merged docs — keep one.

##### Batch 3 — Name checks declared once

Files: `core/declarations` (`Declarations::name_check`, `NameCheck`, `ignored!`), `actions` (`CostTarget::held` and `named_in`), `names` (`Filter`'s declaration), `capabilities/src/books/load_names.rs`, `capabilities/src/fixtures/units.rs`, the consumers of `Declarations` in `release/*` and `books/book_cells.rs`, and `release/tests`.

- [ ] `load_names.rs:83-110` — the per-kind `match` — table, then set, then declared `NameCheck`; package scope from `NameKind`.
- [ ] `fixtures/units.rs:135-140` — the duplicate cost-target lookup — `CostTarget::named_in`.
- [ ] Add a release test: every `GivenNames` kind of the bound API has a table or a check.

##### Batch 4 — Income as a timed process

Files: `mode/src/income_clock.rs`, `mode/src/lib.rs` (declare `timed` and the leave callback), and the tests of income in `tests/` (`players.rs` or the mode's own).

- [ ] `income_clock.rs:118-170` — the per-tick walk of every income unit — implement `TimedProcess` with `pay` over due units, and pay the capture in `on_side_change`. The existing income cases must keep their exact payments; add a case for a capture between two periods.

##### Batch 5 — Fixtures to their crates, and one classification

Files: `capabilities/src/fixtures/{stats,vision,navigation,walker_spawn,mod}.rs`, `capabilities/src/lib.rs` (internals list), `stats/src/lib.rs` internals, `vision/src/lib.rs` internals, `navigation/src/lib.rs` internals, every `tests/` file that imports these traits, `release/mod.rs` internals, `match_probe/{mod.rs, unit_doing.rs}` and `match_vitals.rs`.

- [ ] Move `StatsFixtures`, `VisionFixtures`, `NavigationFixtures` and `WalkerSpawn` into their crates' `internals` as inherent items; this cuts the `release` ↔ `fixtures` cycle.
- [ ] `release/mod.rs:564-577` and `:727-731` — two decisions about the test modifiers — one, `Stats::loads_test_modifiers`.
- [ ] `match_probe/mod.rs:133-137`, `:409-418`, `match_vitals.rs:68-75` — three classifications — `UnitDoing::of`.
- [ ] `match_probe/mod.rs:207`, `:332` — misplaced docs — put each doc on its function.
- [ ] `fixtures/stats.rs:21-22` — the doc misses `mana_share` — fix it as it moves.

##### Batch 6 — Symmetry and naming

Files: `mode/src/mode_api.rs`, `mode/src/state_access.rs` (new), `mode/src/error.rs`, the `FromStr` impls in `mode/src/{player_slot_pick,team_pick,option_value}`, `capabilities/src/bot/{bot_api.rs, bot_hooks.rs, bot_call.rs, bot_key.rs, bots.rs}`, `release/match.rs`, and the session bot driver (caller of `BotCall::ready`, outside the part).

- [ ] `mode_api.rs:117`, `:1939` — `StateAccess` moves to `state_access.rs`.
- [ ] `error.rs:150-181` — text errors keep the `ParseIntError` as a `#[source]` beside the text.
- [ ] `bot_api.rs:30-37` — `OnBotThink` moves to `bot_hooks.rs`.
- [ ] `bot_api.rs:43` — tag only the calls that read Orders' or Production's state (`order`, `can_start*`, `is_idle`, `begun`, `cost`) with `Capability::Orders`. `player`, `time_ms`, `data` and `input` take none.
- [ ] `bot_call.rs:24` — the `Arc` used as a key — `BotKey`.
- [ ] `release/match.rs:117` and `bot_api.rs:143` — genre words — state the rate as the tests' and the bot doc in the engine's words.

##### Batch 7 — Tests

Files: `tests/combat/{assists,streaks,mines}.rs`, `tests/interaction/{mod,pickups}.rs`, `tests/orders/{mod,groups}.rs`, `tests/items.rs`, `tests/navigation/boxes.rs`, `tests/abilities/charges.rs`, `tests/production/{repairing,following}.rs`.

- [ ] Move `held` and `healths` to one home: `Stats` internals as `carried_from_self` and `healths`.
- [ ] Per-file payload helpers become `Match::step_orders`. Keep `Order::payload` only where a test sends a malformed or multi-player payload.
- [ ] `boxes.rs:453`, `:482`, `charges.rs:680` — inexact — pin the exact count or value the fixture gives.
- [ ] `repairing.rs:71`, `:212`, `:248`, `:278`, `following.rs:89` — "within N" — assert the exact arrival tick.

#### 6. Seen outside the part

- `crates/capabilities/production/src/build_places.rs:69-77` — `nearest` searches at the builder's height and placer, which batch 1's grouping depends on; whether a builder's own body blocks its search is undocumented.
- `crates/capabilities/core/units` — `OrderRefs::Place` and `RefMap::place` name a world location "place", against 02-engine-core.md *A place is a position in an ordered whole*.
- `crates/capabilities/core/values/src/names.rs` and `names/src/filter.rs` — `Filter::NAMES` is `NameScope::Match`, yet the load treats filter names as unchecked; the scope disagrees with its use.
- `crates/capabilities/core/script/src/scripts/script_api/api_builder.rs:59-67` — `MemberDecl::capability` defaults to the binding module's capability, but a module of `None` (`Bots`) may tag any capability, so the tag and the module can disagree unchecked.

### Part 05: navigation, orders, areas

Scope: `crates/capabilities/navigation` (104 entries in `src/`, about 26.5 k lines), `crates/capabilities/orders` (63 entries, about 7.4 k lines), `crates/capabilities/areas` (14 files). Tests read: the crates' own unit tests and `crates/capabilities/capabilities/tests/{navigation,orders,areas.rs,alloc}`. No cargo was run. Paths below are relative to `source/`.

#### 1. Summary

- The pathing core follows established practice, and the review found no structural defect in it. The planner is a generation-marked grid A* with octile costs and a bucketed open list ([bucket queue / Dial](https://en.wikipedia.org/wiki/Bucket_queue)). It has a 64×64-chunk region layer, as in [0 A.D.'s HierarchicalPathfinder](https://github.com/0ad/0ad/blob/master/source/simulation2/helpers/HierarchicalPathfinder.h) and [HPA*](https://webdocs.cs.ualberta.ca/~mmueller/ps/hpastar.pdf), a per-tick work budget, and scratch kept on the owner. The sim has no `HashMap` order and no floats.
- One CONFIRMED bug: a restored `HeldOrder` is checked only for its slot. A snapshot holding a held Hunt or Guard with an unknown region, or a Guard in a mode with no `[guard]`, passes the restore and then panics when the wind-down gives it.
- The main resource cost: the Move stage reads the same bodies three times a tick and builds three to four spatial indexes over them. There is no single per-tick body snapshot.
- Two order checks scan linearly per order: the beacon count is O(units) per order, and `path_after` is O(movers × checked).
- Staggered turns run through two mechanisms: an immutable `NextTurn` re-inserted with a hook, and direct `DueIndex::push`.
- Small drift: a doc comment on the wrong function, a stale field name, an `as usize`, and a test-only second route to `open_cell`. `navigation/src` is 104 flat modules.

#### 2. Findings, by root cause

##### A. Restored held orders are not checked like the parts they become

- **A1 — Correctness — CONFIRMED bug.** `orders/src/unit_order.rs:562-574`: `HeldOrder::check` checks only that a `Slot`, `Build` or `Gather` order names a slot its unit has. Every other variant passes as `true`. The path from restore to panic:
  1. A snapshot holds `HeldOrder(Some(UnitOrder::Hunt { region: Some(r) }))` or `Guard { span: Region(r) }` with `r` not among the map's regions, or any held `Guard` in a mode with no `[guard]`.
  2. The restore accepts it.
  3. `release_held` gives it once its wind-down ends (`orders/src/unit_orders.rs`, `release_held`).
  4. The hunt or guard pass then panics at `orders/src/hunting.rs:112` (`regions.get(region).expect("an order's region is the map's")`), at `orders/src/guarding.rs:108` (the same expect), or at `orders/src/guarding.rs:104` (`unreachable!("a mode of no guard keeps no guard but a sweep")`).

  The checks of `Hunt` and `Guard` as components do test these cases, but a held order skips them. This breaks the rule "restored state is checked: every flaw is an error, never a panic" (07-determinism-core.md; 02-engine-core.md, Structural rules).
- **A2 — Correctness — PLAUSIBLE.** Same check: a held `Move`'s party goal is not bounds-checked. Once given, the goal flows into `Route`, whose own check (`navigation/src/route.rs`, check of party goals within bounds) refuses the next save of the match, not the load that brought the goal in. The flaw surfaces one save late.
- **A3 — Tests.** No test restores a doctored `HeldOrder`. The restore-flaw tests cover the components the orders become, not the held form.

##### B. The Move stage has no per-tick body snapshot

- **B1 — Resources.** Per tick, the Move chain (`navigation/src/lib.rs`, `install`: price_crowds → route_units → plan_routes → steer → move_units) does this:
  - `Steerings::price_crowds` (`navigation/src/steerings.rs:121`, 150-151) and `Steerings::steer` (`steerings.rs:178`, 225-226, 342) each iterate the same `SteerBodies` query. Each builds `IndexedBody::of` plus `PathingGrid::body_layers` per unit. `body_layers` runs a deck end-layer lookup each time.
  - `steer` then keeps a standing `BodyIndex` (incremental, good) and rebuilds a walking `BodyGrid` and an asides grid.
  - `Walking::move_units` (`navigation/src/walking.rs:97`) reads every body again into `Blocking::read` (`navigation/src/blocking/mod.rs:98-111`). That copies `Relations` with `clone_from` and rebuilds a third `BodyGrid`.
  - Collide then builds its broadphase.

  For N walkers that is 3 full passes, about 3N `body_layers` lookups, and 3 grid rebuilds of N bodies, where one pass, N lookups and one rebuild would serve. No positions change between `price_crowds` and `move_units`: only `move_units` moves walkers, and `Wings::fly` runs after it. Recast's crowd builds one proximity grid per update and every neighbour query of that update reads it ([DetourCrowd.cpp, `dtCrowd::update`](https://github.com/recastnavigation/recastnavigation/blob/main/DetourCrowd/Source/DetourCrowd.cpp)). This is the Direction's "a pass visits what changed", and it is missed by a factor of about 3 on the hottest system of the sim.
- **B2 — Resources.** `navigation/src/collisions.rs:217-227` does a random `units.get_mut(collider.entity)` for every collider each tick, only to read `Leaving` and `continue` for nearly all of them. That is N random query lookups per tick for a handful of leavers. The collider snapshot could carry whether the unit leaves, as it carries `walking`.

##### C. Order checks scan linearly per order

- **C1 — Resources.** `orders/src/unit_orders.rs:162-168`: each `PlaceBeacon` order counts the player's units of the rule's type with `owned.iter().filter(..).count()`. With k beacon orders in a tick that is O(k × U). The bound on k is the command limit per tick, not anything near 1.
- **C2 — Resources.** `orders/src/order_group.rs:221-235`: `path_after` scans every order checked so far for each mover of each waypoint order. A group waypoint of m movers, among c checked orders, costs O(m × c) per tick. A large select followed by a shift-click chain is quadratic.

##### D. Two mechanisms schedule a staggered turn

- **D1 — Structure.** `NextTurn<S>` (`orders/src/next_turn.rs:35-38`) is immutable, and an `on_insert` hook pushes it into its `DueIndex`, which also serves a restore. Scans and thinks reschedule by inserting a new value per turn per unit: `orders/src/acquiring.rs:131-133` through `Commands`, and `orders/src/thinking.rs:114-117` and `131-134` through `entity_mut().insert`. But `acquiring.rs:126-129` pushes directly for a not-yet-due first turn, and `hunting.rs:105-107` and `guarding.rs:196` push directly for their own periods. So the index fills through two routes, and it holds what the component says only by convention ("One way to do each thing"). Each periodic insert also pays a command, a replace and an insert hook per unit per period, where a direct push would do.

##### E. Drift and small structure

- **E1 — Code.** `orders/src/unit_order.rs:217-248`: the doc comment of `give` sits on `held` (line 249), stacked on `held`'s own doc at lines 245-248. `give` (line 262) has no doc.
- **E2 — Code.** `areas/src/area_launches.rs:13`: the doc says the area "lands at `at`", but the field is `position` (line 19). The `pub(crate)` struct mixes `pub` fields (`id`, `position`) with `pub(crate)` ones. Visibility should start at the narrowest level.
- **E3 — Code.** `navigation/src/path_arrivals.rs:30`: `paths.count() as usize` is an unnamed conversion. Use `usize::from` or `try_from`, per "Conversions are named".
- **E4 — Structure.** `Navigation::open_cell` (`navigation/src/lib.rs:664-670`, `pub`) and `Navigation::open_cell_of` (the `OpenCellRun` handler, `lib.rs:637-657`) are two routes to the same `scan_open_cell`. The only callers of the `pub` one are tests (`capabilities/tests/navigation/steering.rs:327`, `routing.rs:483`), found by a grep of `open_cell(` over `crates` and `checks` that hits the known production callers of the other `open_cell`s. Production goes through `OpenCellRun`.
- **E5 — Structure.** `navigation/src/route_planner/mod.rs` names `route::RouteFound`. The algorithm module depends on the component module above it, where the result type belongs with the planner that hands it out ("One major type per file … with a result it hands out").
- **E6 — Structure.** `navigation/src` has 104 flat entries: books, data sections, algorithms, systems and components side by side. The import graph has no cycles (Tarjan SCC over `crate::` edges found none in any of the three crates), but the folder shows no layering. Part 4's layout groups them.
- **E7 — Resources, low.** `navigation/src/route_asks.rs:301-313`: in `plan_members`, the first member of each new layer searches even when the tick's budget is spent. Only followers check it. This is deliberate, since `shared` is cleared each call and a stop would waste the first search. But the overrun bound, (layers − 1) extra searches of up to the grid's cells per party per tick, is stated nowhere. The budget's design says "the plan that meets the limit finishes", not "a plan may start past it".

##### Findings by lens

| Lens | Count | Items |
| --- | --- | --- |
| Structure | 4 | D1, E4, E5, E6 |
| Interfaces | 0 | (E2's visibility is counted under Code) |
| Code | 3 | E1, E2, E3 |
| Resources | 5 | B1, B2, C1, C2, E7 |
| Correctness | 2 | A1 (CONFIRMED), A2 (PLAUSIBLE) |
| Tests | 2 | A3; T1 below |

- **T1 — Tests.** The allocation audit (`capabilities/tests/alloc/main.rs`) plays 16 units attack-moving on open ground. Party routes, a friend's step aside (`route_planner/yield_place.rs`), decks and a static's removal (`static_tracking.rs`, `follow_statics`) never run under it, so their Locals' "no allocation a tick" is untested.

Checked and clean:
- Open-list spread: `route_planner/open_cells.rs`'s debug assert matches `CrowdPrice::of`'s cap, and short routes add at most MOVABLE.
- `Waypoints` is bounded at 64, and a test exercises it (`tests/orders/groups.rs:376`).
- Scatter uses a stable sort.
- `AreaHolds`' order is independent, as stats sorts `held`.
- Progress's stuck asks are bounded.
- `route_units`' per-walker `is_changed` test costs what a `Changed<>` filter would, since that filter is not archetypal.

#### 3. Shared ownership

The grep covered Rc, Arc, RefCell, Cell, Mutex, RwLock, OnceLock, LazyLock, `static mut` and `thread_local!`. It found no Mutex, RwLock, OnceLock, LazyLock, thread_local or `static mut`. The `&'static mut` hits are Bevy `QueryData` lifetimes.

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `navigation/src/paths.rs`, `navigation_book.rs` | `Arc<Names<PathId>>` | Keep: an immutable name table shared with the scripts' names, built once at load, never serialized through the pointer | — |
| `navigation/src/navigation_books.rs` | `Arc<Names<Layer>>`, `Arc<Names<Surface>>` | Keep, as above | — |
| `navigation/src/stance_book.rs`, `lib.rs` internals | `Arc<Names<StanceId>>` | Keep, as above | — |
| `navigation/src/pathing_grid/mod.rs`, `walled_cells.rs` | `Arc<[KindRoom]>`, `Arc<[u64]>` | Keep: an immutable snapshot shared with the script view's `NavigationColumn`, where `ptr_eq` detects a change. The resource must be `Send + Sync`, so `Arc` over `Rc`. A deck change copies the whole wall bitset (`walled.to_vec()`), which is cold (a deck change) and bounded by the grid | — |
| `navigation/src/navigation_column.rs` (`standing`, `flood`, `ways`) | `RefCell` ×3 | Keep (changed at review): scratch reached through `&View`, which every script call holds shared, as Rhai hands a registered function its `Ctx` shared; each borrow lasts one Rust call that runs no script, so no reentry can reach a held borrow, and no call frame holds a `&mut` to lend | — |
| `navigation/src/route_planner/tests.rs` | `RefCell` | Keep: test only | — |

#### 4. Proposal

##### Data structures

```rust
// orders/src/unit_order.rs: one check of an order, for the held form and the given form alike.
impl UnitOrder {
    /// Whether `entity` may be given `self` in `world`: its slot is one of its unit's, its region
    /// one of the map's, its guard of a mode with a `[guard]`, its goal within the map's bounds.
    pub(crate) fn holds_in(&self, world: &World, entity: Entity) -> bool;
}
impl SimComponent for HeldOrder {
    fn check(&self, world: &World, entity: Entity) -> bool {
        self.0.is_none_or(|order| order.holds_in(world, entity))
    }
}

// navigation/src/moving/tick_bodies.rs: the Move stage's one read of its bodies, rebuilt once at
// the head of the stage, not state (positions change only in `move_units`).
#[derive(Resource, Default)]
pub(crate) struct TickBodies {
    /// Sorted by stable id.
    bodies: Vec<TickBody>,
    /// Every body, keyed by its layers: the one per-tick grid steering and blocking query.
    grid: BodyGrid<BodyLayers>,
    relations: Relations,
}
#[derive(Clone, Copy)]
pub(crate) struct TickBody {
    pub(crate) entity: Entity,
    pub(crate) body: IndexedBody, // position, shape, layers resolved once
    pub(crate) team: Team,
    pub(crate) motion: TickMotion,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TickMotion { Standing, Walking, Leaving { container: Option<Entity> } }

// orders/src/unit_orders.rs: the beacon rule's count, taken once a tick on the first beacon order.
#[derive(Default)]
struct BeaconCounts {
    /// Units of the rule's type, by player slot; empty until a tick's first beacon order.
    by_player: Vec<u32>,
}

// orders/src/order_group.rs: path lengths as the tick's checked orders build them.
#[derive(Default)]
struct PathLengths {
    /// Sorted by entity; each unit's waypoint count after its last checked order.
    runs: Vec<(Entity, Option<usize>)>,
}
```

##### Ownership graph

```
Navigation (Module)
├── PathingGrid ── Arc<[KindRoom]>, Arc<[u64]> ──► NavigationColumn (script view, read only)
├── RoutePlanner (scratch: marks, costs, OpenCells, overlay)    ◄── RouteBudget (per tick)
├── RouteAsks (waiting, parties, PlannedLegs)                   ◄── DueIndex<Route>
├── CrowdCosts (counts, stamps)
├── TickBodies (new; rebuilt once a tick)
│     ├──► Steering (standing BodyIndex kept; walking grid and asides read TickBodies)
│     ├──► Blocking (reads TickBodies; no own grid, no Relations copy)
│     (Collide keeps its own query: it runs after `move_units`, so `TickBodies` holds positions it must not read)
└── BodyIndex (static bodies, incremental)
Orders (Module)
├── DueIndex<NextTurn<Scan|Think>>, DueIndex<Hunt>, DueIndex<Guard> — each fed by one route
├── HeldOrder ──(UnitOrder::holds_in)──► same check as Hunt/Guard/Route
└── Waypoints (≤ 64)
Areas (Module): AreaLaunches (scratch) → AreaLife → AreaHolds
```

##### Call graph, the Move stage per tick

```
forget_dead
TickBodies::read          (one query pass; IndexedBody + body_layers once per unit; one grid rebuild)
Steerings::price_crowds   (reads TickBodies)
Routing::route_units → Routing::plan_routes (RouteAsks::plan, budget)
Steerings::steer          (reads TickBodies.grid for walkers; asides grid stays its own, bounded by asides)
Walking::move_units       (Blocking reads TickBodies; only this moves walkers)
Wings::fly → force_units
Collide: track_static_bodies → collide (its own query of the moved bodies, with `Has<Leaving>`) → keep_in_bounds → find_ground → fly
```

##### Module layout, navigation

```
navigation/src/
  lib.rs, error.rs, navigation_api.rs, navigation_effect.rs, navigation_column.rs, bench.rs
  books/      walker.rs walker_book.rs walker_kinds.rs crowd_book.rs deck_book.rs landing_book.rs
              navigation_book.rs navigation_books.rs paths.rs room_rule.rs …_data.rs
  grid/       pathing_grid/ walled_cells.rs kind_room/ cell_widths/ crowd_costs/ regions/
              deck_joins.rs deck_layer_data.rs decked.rs unit_deck.rs terrain/
  routes/     route.rs routing.rs route_asks.rs route_budget.rs route_planner/ planned_legs.rs
              party.rs progress.rs static_tracking.rs path_following.rs path_arrivals.rs
              way_flood/ search_flood/ corridor/
  moving/     tick_bodies.rs steerings.rs steering/ blocking/ walking.rs turning.rs zero_hour/
              wings.rs fliers.rs forced_moves.rs rail/ crushing.rs trampled.rs …
  collision/  collisions.rs collider/ broadphase/ collision_work.rs unparted_pairs.rs …
```

`RouteFound` moves into `routes/route_planner/` with the planner that hands it out.

##### Decisions

- **One per-tick body snapshot for the Move stage.** Read the bodies once and share one grid, as [DetourCrowd's proximity grid](https://github.com/recastnavigation/recastnavigation/blob/main/DetourCrowd/Source/DetourCrowd.cpp) does each update.
  - Refused: keeping per-system indexes. That pays 3× the reads and rebuilds for no change in result.
  - Refused: a persistent incremental grid of walkers. Every walker moves every tick, so an incremental update costs a rebuild and adds a second source of truth.
  - Steering's standing `BodyIndex` stays incremental: standing bodies rarely change, and that is the case where incremental pays.
- **A held order is checked by the same predicate as the order it becomes.** Refused: checking at give time (`release_held`). That turns a restore flaw into a run-time branch, against "restored state is checked".
- **Count once a tick, on demand.** The beacon count and the waypoint path lengths become a scratch filled once per tick when an order first needs it. Refused: a persistent per-player per-type counter. It is a second source of truth beside the units, and it is worth it only if another system needs the count (production's limits are the candidate; see part 6).
- **Turns: the index has one feeder per process.** `NextTurn`'s hook is the only route into `DueIndex<NextTurn<S>>`: acquire inserts `NextTurn::new(due)` for a deferred first turn instead of pushing. Hunt and Guard keep their direct pushes, as their period lives in mutable state that a hook cannot see. Their restore re-index stays as it is.
  - Refused: dropping the immutable component for a mutable one and a restore observer. The hook on insert is Bevy's own mechanism ([component hooks](https://docs.rs/bevy/latest/bevy/ecs/component/trait.Component.html#adding-component-hooks)) and already serves the restore.
- **Party search overrun is bounded and stated.** Keep the first search of each layer (stopping wastes it, since `shared` clears), and state the bound in the budget's decision: layers − 1 extra searches per party per tick. The other option, keeping `shared` across ticks so a stop resumes, is refused: it adds state to save and check for a rare case (parties of mixed layers).
- **The script view's scratch stays in `RefCell`s.** Every script call reaches the column through a shared `&View`, as Rhai passes a registered function's context shared and P03 keeps `View`'s own interior scratch for the same reason; a borrow lasts one Rust call that calls no script, so the reentry a `RefCell` panics on cannot happen. Refused (the review's first pick): scratch lent `&mut` from the call frame, which no frame holds: the batch's `Ctx` is itself shared; `&mut self` column methods, which the view's `&View` cannot give.
- **Collide reads its own bodies.** It runs after `move_units`, the one system that moves walkers, so the stage's `TickBodies` holds their old positions; its query takes `Has<Leaving>`, so the leave loop reads leavers from the query it already runs, with no random `get_mut`. Refused: colliders built from `TickBodies`, which would collide units where they stood before the move.

#### 5. Plan

Batch 1 — the held-order restore (orders):
- [ ] Add `UnitOrder::holds_in` covering slot, region (hunt and guard), the guard book's presence, and the move goal's bounds. `Hunt::check`, `Guard::check` and `HeldOrder::check` call it, or the field checks it shares.
- [ ] Test: restore a snapshot with each doctored held order (unknown hunt region, unknown guard region, guard with no `[guard]`, out-of-bounds move goal) and expect a restore error, not a panic.

Batch 2 — the Move stage's one read (navigation):
- [ ] Add `moving/tick_bodies.rs` with `TickBodies::read` at the head of the Move chain. Move `IndexedBody` and `body_layers` resolution into it.
- [ ] `price_crowds` and `steer` read `TickBodies`. Steering's walking grid becomes `TickBodies.grid`.
- [ ] `Blocking::read` takes `&TickBodies`. Drop its own grid and the `Relations` clone.
- [ ] `collisions.rs:217-227` — a random `units.get_mut` per collider to read `Leaving` — the collide query takes `Has<Leaving>`, and the leave loop visits leavers only. Collide does not read `TickBodies`.
- [ ] Extend the allocation audit's battle (or add a fixture) with a party move, a step aside and a static's removal (T1).
- [ ] Gate: the Zero Hour check's plays hold, and no golden moves (same result, fewer passes).

Batch 3 — order scans (orders):
- [ ] `BeaconCounts` scratch, filled on the tick's first beacon order.
- [ ] `PathLengths` scratch in `OrderGroup`, updated as each order is checked. Delete `path_after`'s rescan.
- [ ] Acquire's deferred first turn inserts `NextTurn::new(due)`. Delete the direct push.

Batch 4 — drift and layout (navigation, orders, areas):
- [ ] Move `give`'s doc onto `give` (`unit_order.rs`).
- [ ] Fix `AreaLaunch`'s doc to say `position`, and narrow its fields to `pub(crate)`.
- [ ] Name the conversion at `path_arrivals.rs:30`.
- [ ] Delete `Navigation::open_cell`. Its tests go through `OpenCellRun`.
- [ ] Move `RouteFound` into `route_planner`.
- [ ] `navigation_column.rs:43-48` — `RefCell` scratch — kept; its comment states why no reentry reaches a held borrow.
- [ ] State the party search overrun bound in navigation.md's budget decision.
- [ ] Group `navigation/src` into `books/`, `grid/`, `routes/`, `moving/` and `collision/`. Pure moves: `cargo rules`' citation test covers the doc paths.

#### 6. Seen outside the part

- `stats/src/held_modifiers.rs` and `held_pass.rs` sort `held` before use, so `AreaHolds`' iteration order cannot reach the sim. This was checked and is fine. It is noted only because part 5's areas rely on it.
- Production's limits on units per player (if they count by scanning, as the beacon rule does) are the other candidate user of a per-player per-type count. Whoever reviews production should check whether one counter would serve both.

### Part 06 — combat and its kin: `combat`, `projectiles`, `abilities`, `items`, `stats`

Scope: `source/crates/capabilities/{combat,projectiles,abilities,items,stats}`, about 41.6k lines (combat 18.1k, stats 13.5k, projectiles 5.8k, abilities 2.4k, items 1.9k), plus their tests under `crates/capabilities/capabilities/tests/{combat,stats,projectiles,abilities}` and `items.rs`. No cargo was run, as the brief says, so test timings are not measured.

#### 1. Summary

Overall the part is in good shape. Damage math rounds in one named way at every step (`Rounding::NearestEven`, `Floor` where the design says "rounded down", `Ceiling` for periods). Change detection is handled with care (`set_if_neq`, `bypass_change_detection`, `Touched`). Scratch buffers live in `Local`s, data is flat (`Modifiers` keeps instances, ends and shares as three flat vectors), and no module cycles in any of the five crates.

The defects trace to four root causes:

1. **Storage order leaks into script order.** Several producers walk Bevy query order or `Entity` order, not `Ordered`, and push into sequences that run scripts or take ids in push order: grant runs and their start cues, the aura pass's start cues, and the mines' damage, ends and held hits. This breaks the structural rule "a system that spends something shared, takes ids or runs scripts walks its units through `Ordered`". The archetype-shuffle test covers only the goldens, not Zero Hour's mines or upgrade starts.
2. **Zero Hour constants are baked into a generic capability.** Three of them, and the design document sanctions two (combat.md lines 24 and 116).
3. **Install gates are worked out by hand for each producer**, not from what fills the resource they serve. One gate misses a producer, so a held hit may never land.
4. **Two god functions and misplaced impls:** `Striking::strike` is about 340 lines and `DamagePass::deal` about 190, and `Weapon`/`WeaponNames` impls sit in `combat_books.rs`. On top of that, the published surface is wider than its callers.

#### 2. Findings

##### A. Storage order leaks into script order (determinism)

- `stats/src/grants.rs:255` and `stats/src/grant_pass.rs:41`, fed by `stats/src/type_passive.rs:99`, `stats/src/action_passives.rs:82`, `stats/src/upgrade_grants.rs:64`, `stats/src/player_grants.rs:106`, `items/src/item_holds.rs:32`, `combat/src/part_hold.rs:54`, `combat/src/deployment.rs:215` and `combat/src/in_second_life.rs:30`.
  - Lens: Correctness (determinism).
  - Defect: each pusher iterates its query (`for … in &units`) in archetype order and opens one `GrantRun` per unit in that order. `GrantPass::run` applies the runs in push order. Each new instance whose modifier names a `start_action` pushes a `ModifierStart` cue (`stats/src/modifier_dues.rs:76`). `ModifierCues::run` (`stats/src/modifier_cues.rs:97-117`) then casts the cues "in the order they came".
  - Effect: when a research grants an upgrade with a `start_action` to several units in one tick, the casts run in archetype order. So do the ids any spawn in them takes, and the order of their effects. Archetype order differs between a live world (table swap-removes) and a restored one, which writes entities in stable-id order (02-engine-core.md:248). Bevy promises no iteration order ([Query docs](https://dev-docs.bevyengine.org/bevy/prelude/struct.Query.html); [bevy#12400](https://www.github.com/bevyengine/bevy/pull/12400/files): "archetype ID order, but … adding and removing components moves entities around").
  - Verdict: PLAUSIBLE. To confirm, play two units of one type that gain an upgrade whose modifier's `start_action` spawns a unit in the same tick, with one unit moved to another archetype first, and compare the spawned ids.
- `stats/src/held_pass.rs:199` and `stats/src/held_pass.rs:257`.
  - Lens: Correctness (determinism).
  - Defect: the aura pass sorts `visits: Vec<Entity>` by `Entity`, not by stable id. `carried.add` for a new held instance pushes start cues in that order. Entity indices are recycled, and a restore assigns them in stable-id order, so cue order differs between a live run and a replay from a snapshot.
  - Verdict: PLAUSIBLE. To confirm, use two units entering an aura whose modifier has a `start_action`, after an earlier despawn has recycled a lower entity index.
- `combat/src/mines.rs:154` (`touch`), `:281` (`drain`) and `:376` (`fall`).
  - Lens: Correctness (determinism), and a breach of the Structural rule (02-engine-core.md:208).
  - Defect: the three systems iterate `&mut mines` in archetype order and push into four ordered sequences:
    - Source-less upkeep damage goes into `PassQueue`. `PassQueue::begin` sorts by `(source, order)`, so every `None` source ties and keeps the archetype order. The pass then runs `on_damage_taken`, kill and takedown hooks in that order (`combat/src/pass_queue.rs:80`).
    - `Due<ShotEnd>`, which `ShotEnd::run` runs as scripted `on_end` lists in push order (`combat/src/shot_end.rs:29`).
    - `Due<SplashShot>`.
    - Same-tick `HeldHits`: `hold` inserts after equal ticks, so those hits land in archetype order.
  - Verdict: PLAUSIBLE. To confirm, use two mines of a weapon with `ends`, or with a mode `on_damage_taken` hook, after one mine toggled `Orphaned`.

##### B. Zero Hour constants in a generic capability (Direction: "A capability … names no game, genre or constant of one game")

- `combat/src/on_death/mod.rs:72-73` and `:189`.
  - Lens: Direction.
  - Defect: `MIDDLE_LEAST = 35` and `MIDDLE_MOST = 65` are `SlowDeathBehavior::beginSlowDeath`'s draw of the midpoint, applied to every game's death ways.
  - The design is wrong too: `docs/design/04-capabilities/combat.md:116` ("between 35 % and 65 %") states the same constant as an engine rule.
- `combat/src/turret/mod.rs:67-69` and `:91`.
  - Lens: Direction.
  - Defect: `SWEPT_MS = 100` is "3 frames of the original's 30 a second" (`TurretAI::updateTurretAI`).
- `combat/src/turret/mod.rs:95-104`.
  - Lens: Direction.
  - Defect: the idle turn back to rest is fixed at half the turn rate (`[1, 2].map(|divisor| …)`), which is `TurretAI`'s rule.
  - The design is wrong too: `docs/design/04-capabilities/combat.md:24` ("back toward 0 at half of it when idle") makes it an engine rule.

##### C. Install gates worked out by hand for each producer

- `combat/src/lib.rs:604-614` against `combat/src/mines.rs:395-407`.
  - Lens: Correctness.
  - Defect: `Hits::land_held` is installed only when `slow || direct_splash`. `Mines::fall` also fills `HeldHits`, with `HeldStrike::End` for a weapon of `ends` and `HeldStrike::Unit` for a suicide. `MineSpec` does not require a mine's weapon to splash (`combat/src/mine_spec.rs:100-112` rejects only a non-attack, a projectile and a slow weapon).
  - Effect: in a match whose only weapon is a no-splash mine weapon with `ends` or `suicide`, the held hits never land. `HeldHits` then grows for the rest of the match, which breaks "Everything has a bound", and the ends never run.
  - Verdict: PLAUSIBLE. To confirm, load such a mine type alone, damage it until a mine falls, and check that `Combat::held_hits(world)` stays above 0 on the following ticks.

##### D. God functions, misplaced impls, published surface

- `combat/src/attacks/striking.rs:131-468`.
  - Lens: Granularity and Simplicity.
  - Defect: `Striking::strike` is one system of about 340 lines. It takes five nested parameter tuples and does clip, period and cooldown, streak and fired records, aim, projectile scatter and pattern, direct-hit scatter, slow delay, splash, suicide, end and pay.
  - The target unit's `AimedUnit` is fetched up to three times per shot through `index.get(unit).and_then(|unit| aims.get(unit).ok())`, at `:312`, `:327` and `:380`.
- `combat/src/damage_pass.rs:386-578`.
  - Lens: Granularity.
  - Defect: `DamagePass::deal` is about 190 lines covering fourteen concerns: channel cut, shield absorb, second life, undying floor, life take, struck modifiers, responses, break ticks, last damage, player attackers, damage hits, recent attackers, the death record with its assisters and overkill, and leech.
  - Each concern re-reads the world, about 25 `world.get` lookups per damage.
- `combat/src/combat_books.rs:116-194`.
  - Lens: Layout (rust.md: "a file … holds all its impls").
  - Defect: `impl Weapon { fn book }` and `impl WeaponNames { fn each_attack }` live in `combat_books.rs`, away from `weapon/mod.rs` and `weapon_names.rs`.
- The crates' `lib.rs` re-exports.
  - Lens: Interfaces (visibility starts narrowest).
  - Defect: these items are `pub use`d with no caller outside their crate (grep of the workspace):
    - `combat`: `CombatApi`, `CombatColumn`, `BarrelTurns`, `PulseTimes`, `ResponseLimits`, `PlayerAttackers`, `DeathCall`, `OnUnitDeath`.
    - `projectiles`: `ProjectilesApi`, `ProjectileLaunches`, `ProjectileFlight`, `Decoyed`, `Heading`, `LaunchPayload`.
    - `abilities`: `AbilitiesApi`.
    - `items`: `ItemsApi`, `ItemHolds`.
    - `stats`: `StatsApi`, `StatsColumn`, `GrantPass`, `HeldPass`, `ModifierEnds`, `TypePassive`.
  - Others with no outside caller are probably forced by public signatures and stay: `Pitch`, `OuterRing`, `WeaponDelivery` and `PeriodAsk` (types of pub fields or params of `Weapon`), and `PoolMetersMut` and `GrantsIter` (returned by pub fns).
  - `Weapon` mixes `pub` and `pub(crate)` fields (`combat/src/weapon/mod.rs:28-53`) with no visible reason.

##### E. Compute

- `combat/src/assists.rs:156-190`.
  - Lens: Compute (push ifs up).
  - Defect: `Assists::call` scans the grid within the weapon's assist range for every fired shot. Only after the scan does it test `assists.get(unit_type)` (`:188`), and it re-tests the same invariant for every neighbour (`:177`).
  - Cost: a shooter whose type has no `assists` but whose weapon has `assist` pays one grid visit per shot, O(neighbours), for nothing.

##### F. Idiom

- About 30 widening `as usize` casts.
  - Lens: Idiom (rust.md: `T::from`/`try_from` over `as`).
  - Locations:
    - `stats/src/refresh.rs:199`, `:204`
    - `stats/src/refresh_scratch.rs:137`, `:160`, `:180`, `:181`
    - `stats/src/grants.rs:191`, `:195`, `:266`
    - `stats/src/stats_column.rs:140-214`
    - `stats/src/pools.rs:45-58`
    - `stats/src/param_table.rs:153`
    - `stats/src/stat_book.rs:59`, `:194-204`
    - `combat/src/unanswered_deaths.rs:67`, `:123`, `:160`
    - `combat/src/combat_column.rs:121`, `:141`
    - `combat/src/death_way_id.rs:15`
  - These are lossless on the 64-bit targets the project ships, so the cost is consistency only. Neighbouring code uses `usize::from`.

##### G. Tests

- Determinism gap, the same paths as A.
  - Lens: Tests (Gaps).
  - Defect: no test runs mines, upgrade or aura `start_action` cues, or same-tick held hits under the archetype shuffle. The shuffle plays the goldens only (02-engine-core.md:680), and they hold none of these.
- Never-landing gap, the same path as C.
  - Lens: Tests (Gaps).
  - Defect: no test plays a mine weapon of no splash that `ends` or suicides, in a match with no slow or direct-splash weapon.
- `capabilities/capabilities/tests/stats/mod.rs:718-900`.
  - Lens: Tests (Setup).
  - Defect: the second-life and undying tests sit under `stats/`, but they test `combat/src/damage_pass.rs:358-470` and use `combat`'s fixtures. A reader of combat's tests does not find them.

**Counts by lens:**

| Lens | Findings |
| --- | --- |
| Correctness | 4 (3 determinism, 1 never-landing) |
| Direction | 3 |
| Granularity / Simplicity | 2 |
| Layout | 1 |
| Interfaces / visibility | 1 |
| Compute | 1 |
| Idiom | 1 |
| Tests | 3 |

Total: 16.

**Checked and dropped**, because the code is already right for what it does:

- The defense scan and the splash scan: bounded grid visits, scratch in `Local`, results sorted.
- `HeldHits` sorted-`Vec` insert: n is in-flight slow shots, and a heap would lose the same-tick FIFO.
- `RecentAttackers` and `StruckUnits` as sorted vectors.
- The `regenerate` pass over every living unit each tick, which is inherent and writes through `set_if_neq`.
- The aura pass rebuilding its projections each tick, which is design-sanctioned since auras have no linger.
- RNG streams: one per purpose, per unit, per tick, and no unit draws twice from one stream in a tick.

#### 3. Shared ownership

grep of `Rc|Arc|RefCell|Mutex|RwLock|OnceLock|LazyLock|static mut|thread_local|Cell<` over the part. It found no `Mutex`, `RwLock`, `OnceLock`, `LazyLock`, `static mut` or `thread_local!`.

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `stats/src/modifier_handle.rs:18` `ModifierHandle(Rc<RefCell<HandleData>>)` | Rc + RefCell | **Kept**: a Rhai custom type must be `Clone`, and a script copies it (`m.state` returns `ModifierState(handle.clone())`). The engine reads the writes back once the call ends, all on one thread. Spares are reused only when `strong_count == 1` (`stats_call.rs:44`). | — |
| `stats/src/modifier_book.rs:36` `ModifierBook(Arc<ModifierTables>)`, `:43` `names: Arc<Names<ModifierId>>` | Arc | **Kept**: stats.md "A book is one shared allocation": immutable package data shared by script handles and the world, with the names table shared by `MatchNames` (`lib.rs:720`). | — |
| `stats/src/param_book.rs:25` `ParamBook(Arc<ParamTables>)` | Arc | **Kept**, same decision. `Arc::make_mut` appears only under `internals` (test growth, `:250-271`). | — |
| `stats/src/stat_book.rs:26` `names: Arc<Names<StatId>>` | Arc | **Kept**: shared with `MatchNames` through `share_table`. | — |
| `items/src/item_book.rs:22` `ItemBook(Arc<ItemTables>)` | Arc | **Kept**: items.md and stats.md decide it alongside the param book. | — |
| `stats/src/mode_pools_data.rs:43`, `combat/src/combat_books.rs:83-110` `Arc<Names<…>>` | Arc | **Kept**: the return type of the declarations' `names` builders, which `MatchNames` shares. | — |

None of these is serialized: books are package data and are not in the snapshot.

**Cycles.** Module graphs were built from `use crate::` paths by script. No crate in the part has a cycle among its top-level modules.

**Layering.** Crate edges `combat→{stats,vision,deliveries}`, `projectiles→{stats,deliveries}`, `abilities→stats` and `items→{stats,vision}` all stay inside the capabilities layer or below it. None breaks the layering.

#### 4. Proposal

##### Root causes the target removes

1. Storage order reaching script order. Script-running consumers order their own input by stable id, and the producers that feed several consumers walk `Ordered`.
2. Game constants in a capability. They become data that the Zero Hour import writes.
3. Hand-derived install gates. A gate is derived from the resource's producers, kept beside the resource.
4. God functions and misplaced impls. Each step becomes its own function in the type's own file.

##### Data structures

```rust
// stats/src/grants.rs — a run names its own range, so runs can be reordered.
#[derive(Debug, Clone, Copy)]
struct GrantRun {
    entity: Entity,
    unit: StableId,
    grants: Range<u32>,   // was `start: u32`, its end read from the next run
}
impl Grants {
    /// Orders the runs by unit stable id, stably, so one unit's parts keep their push order.
    pub(crate) fn order(&mut self);
}
```

- Invariant: runs are ordered by `unit` when `GrantPass::run` starts; it calls `order()` first.
- Invariant: within one unit, runs keep their push order. The sort is stable (`sort_by_key`).

```rust
// stats/src/modifier_cues.rs
pub(crate) trait ModifierCue: Copy {
    // existing items …
    /// Where the cue runs among the tick's: by carrier, then modifier, then source.
    fn order(&self) -> (StableId, ModifierId, Option<StableId>);
}
impl<C: ModifierCue> ModifierCues<C> {
    pub(crate) fn run(world: &mut World); // sorts its cues by `order` before it casts
}
```

- Invariant: one instance per (carrier, id, source) (stats.md "One instance per id and source"), so the key is total and `sort_unstable_by_key` is exact.

```rust
// stats/src/held_pass.rs — visits keyed by stable id
// Local<'_, Vec<Keyed>> (campfire_sim::Keyed { id, entity }) sorted by `id`, replacing Local<Vec<Entity>>.
```

```rust
// combat/src/mines.rs — the three systems take Local<'_, Ordered> and walk `order.sort(…)`,
// as Dying::die does (combat/src/dying.rs:69-77).
```

```rust
// combat/src/death_way_data.rs (package data) / on_death/mod.rs (spec)
pub struct DeathWayData { /* … */ pub middle_percent: Option<MiddleShare> }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "[u8; 2]", into = "[u8; 2]")]
pub struct MiddleShare { least: u8, most: u8 }   // checked: least <= most <= 100; private fields
pub struct DeathWay { /* … */ middle: MiddleShare } // none in data: 50..=50
```

- Invariant: `MiddleShare::new(least, most) -> Result<Self, DeathError>` is the only way in, and it refuses `least > most` or `most > 100` (a new `DeathError::Middle` variant). The Zero Hour import writes `[35, 65]`.

```rust
// combat/src/turret/turret_data.rs, turret/mod.rs
pub struct TurretData { /* … */ pub idle_share: Option<Share>, pub sweep_hold_ms: Option<u32> }
pub struct Turret { /* … */ idle: TurnStep, swept: Ticks }
```

- `idle_share` defaults to 1 (back at full rate); the import writes 0.5.
- `sweep_hold_ms` is required when `sweeps` is non-empty. The load refuses its absence (a new `CombatDataError::SweepHold` variant). The import writes 100.

```rust
// combat/src/attacks/striking.rs
#[derive(Debug, Clone, Copy)]
struct AimedAt<'a> { position: Vec3, tags: TagSet, body: Option<&'a Body>, facing: Facing, offset: Option<&'a AimOffset> }
impl Striking {
    fn aimed<'a>(index: &EntityIndex, aims: &'a Query<AimedUnit, Without<Dead>>, target: AttackAim) -> Option<AimedAt<'a>>;
    fn fire_projectile(shot: ProjectileShot<'_>, fired: &mut Shots);
    fn hit_direct(hit: DirectHit<'_>, out: StrikeOut<'_, '_>);
}
// ProjectileShot / DirectHit: param structs of what the two branches read today; StrikeOut the
// queue, held hits, splashes and ends the direct branch writes.
```

- `AimedAt` is read once per shot. It replaces the three lookups.

```rust
// combat/src/damage_pass.rs — `deal` as named steps over one read of the target
struct Struck { entity: Entity, source: Option<StableId>, source_type: Option<UnitType>, now: Tick }
impl DamagePass {
    fn absorb(world: &mut World, at: Struck, left: Num) -> Num;            // channel cut + shields
    fn bound(world: &World, at: Struck, kind: DamageKind, left: Num) -> Bounded; // second life + undying
    fn take(world: &mut World, at: Struck, bounded: Bounded) -> Num;        // life write
    fn record(world: &mut World, at: Struck, damage: Damage, taken: Num, killed: bool);
    fn credit(world: &mut World, at: Struck, damage: Damage, left: Num, taken: Num, scratch: &mut DamageScratch) -> Option<usize>;
    fn leech(world: &mut World, at: Struck, damage: Damage, taken: Num);
}
struct Bounded { left: Num, second_life: bool }
```

`Weapon::book` moves to `weapon/mod.rs` and `WeaponNames::each_attack` to `weapon_names.rs`, unchanged.

Unchanged types are `PassQueue`, `HeldHits`, `Modifiers`, `CarriedMut`, `Weapon` (but for visibility) and `ModifierBook`.

##### Ownership graph (changes only)

```
World (server)                                    ownership
├─ owns Res<Grants>
│  ├─ owns Vec<Grant>
│  └─ owns Vec<GrantRun{grants: Range<u32>}>     (ordered by unit before the pass)
├─ owns Res<ModifierCues<ModifierStart>> / <ModifierExpiry>
│  └─ owns Vec<C>                                (sorted by C::order at run)
├─ owns Res<ById<UnitType, Turret>>   └─ owns Turret{idle: TurnStep, swept: Ticks}
├─ owns Res<ById<UnitType, OnDeath>>  └─ owns DeathWay{middle: MiddleShare}
└─ HeldPass system
   └─ owns Local<Vec<Keyed>>                     (was Local<Vec<Entity>>)
Mines::{touch, drain, fall} systems
   └─ owns Local<Ordered>                        (new, each)
```

All shared-ownership cases are kept, as in the table in section 3.

##### Call graph (changes only)

```
StatsSystems::Grant* → GrantPass::run(…)                          stats/grant_pass.rs
├─ Grants::order(&mut self)                                         stats/grants.rs
└─ for UnitGrants in &Grants → CarriedMut::apply(…)
   └─ ModifierDues::start(id, source) → ModifierCues::push         stats/modifier_dues.rs
StatsSystems::Start → ModifierCues::<C>::run(&mut World)            stats/modifier_cues.rs
├─ cues.sort_unstable_by_key(C::order)
└─ UnslottedCast::run(batch, ctx)                                   [scripts]
CombatSystems::Strike → Mines::touch(…, Local<Ordered>)             combat/mines.rs
├─ Ordered::sort(iter of Keyed) -> &[Keyed]                          sim
└─ OwnShot::fire(ShotAt, (&mut Due<SplashShot>, Option<&mut Due<ShotEnd>>), &mut PassQueue, Tick)
CombatSystems::Hits → (Hits::land_held, Hits::take_hits).chain()    combat/attacks/hits.rs
   (installed on every server; land_held returns at once when !HeldHits::lands_by(now))
CombatSystems::Strike → Striking::strike::<F>(…)                     combat/attacks/striking.rs
├─ Striking::aimed(&EntityIndex, &Query, AttackAim) -> Option<AimedAt>
├─ Striking::fire_projectile(ProjectileShot, &mut Shots)
└─ Striking::hit_direct(DirectHit, StrikeOut)
CombatSystems::Damage → DamagePass::run → drain → deal(&mut World, Damage, &mut DamageScratch) -> Landed
├─ absorb → bound → take → record → credit → leech                  combat/damage_pass.rs
OnDeath::take(&self, FellBy, MatchRate, impl FnOnce() -> Rng) -> DeathTaken   (reads way.middle)
Turret::of(&TurretData, MatchRate) -> Turret                         (reads idle_share, sweep_hold_ms)
```

##### Module layout

There are no new files. `combat/src/combat_books.rs` keeps the `impl Combat` rules and names. `combat/src/weapon/mod.rs` gains `Weapon::book`. `combat/src/weapon_names.rs` gains `each_attack`. `combat/src/death_way_data.rs` gains `MiddleShare`, its satellite. The module graph keeps no cycle: `combat_books → {weapon, weapon_names}` was already the direction of its edges.

##### Decisions

- **Script consumers order their own input by stable id.** `ModifierCues::run` sorts by `(carrier, id, source)` and `GrantPass` orders runs by unit, so every producer, present or future, is covered at one point.
  - Refused: `Ordered` in each of the eight grant pushers, which is eight places a new pusher must remember; that matches the Direction's "what can be forgotten is a type".
  - Refused: relying on query order, which Bevy does not promise ([Query docs](https://dev-docs.bevyengine.org/bevy/prelude/struct.Query.html), [bevy#12400](https://www.github.com/bevyengine/bevy/pull/12400/files)).
  - Mines are the exception, as one producer feeds four different consumers. They walk `Ordered`, as the project's own rule says (02-engine-core.md:208) and `Dying::die` does.
  - Sorting the expiry cues too can move a golden where two units expired at different past ticks in one run; that is the one-time cost of one rule.
- **Game timings become data the import writes.** `MiddleShare`, `idle_share` and `sweep_hold_ms`, as AGENTS.md Direction requires ("What a game expects is configuration"). The neutral defaults are a deterministic 50 % middle and an idle turn at full rate. The test packages whose deaths or turrets meet them write today's values, `[35, 65]` and `0.5`, so the batch moves no golden (AGENTS.md Workflow, Steps).
- **`MiddleShare` comes in through its check.** `#[serde(try_from = "[u8; 2]")]` calls `MiddleShare::new`, so the file's `[35, 65]` is checked where it is read and the private fields stay private. Refused: a derived `Deserialize` of the struct, which builds an unchecked value and reads `{ least, most }`, not the pair the import writes ([serde container attributes](https://serde.rs/container-attrs.html#try_from)).
  - Refused: keeping them as constants that the design cites, which makes every game's turret and death play Zero Hour.
  - combat.md:24 and :116 change to say the import writes Zero Hour's values (`TurretAI`, `SlowDeathBehavior`).
- **`land_held` installs on every server.** It is chained with `take_hits` inside the same `UnitGrid::before_reading`, so it adds no grid refresh, and it returns on `!lands_by(now)`.
  - Refused: adding `|| mines` to the gate, which is one more hand-derived predicate the next producer will miss.
  - Refused: a run condition, whose `HeldHits` read is the same cost as the early return.
- **Steps as private associated functions over one read context (`Struck`, `AimedAt`).** This follows the project rule "Each operation has one home" and rust.md's private free and associated functions.
  - Refused: a trait of damage stages behind `dyn`, which is dynamic dispatch for a closed sequence (CLAUDE.md "A closed set is a sum type…").

#### 5. Plan

##### Batch 1: deterministic script order (stats, items, combat mines)

Files: `stats/src/{grants.rs, grant_pass.rs, modifier_cues.rs, held_pass.rs}` and `combat/src/mines.rs`, plus tests in `capabilities/capabilities/tests/{stats,combat}`.

- [ ] `stats/src/grants.rs:67-71`, `:182-196` and `:255-275`: a run's end is read from the next run, so runs cannot be reordered. Change to `GrantRun.grants: Range<u32>` and `Grants::order`.
- [ ] `stats/src/grant_pass.rs:41`: grant runs are applied in push (archetype) order. Call `grants.order()` first.
- [ ] `stats/src/modifier_cues.rs:97-117`: cues run in push order. Add `ModifierCue::order`, and sort in `run`.
- [ ] `stats/src/held_pass.rs:196-200`: visits are sorted by `Entity`. Change to `Local<Vec<Keyed>>` sorted by stable id.
- [ ] `combat/src/mines.rs:154`, `:281` and `:376`: the three systems iterate in archetype order. Add `Local<Ordered>` and walk `order.sort(…)`.
- [ ] Tests:
  - Extend `tests/stats/mod.rs` with two carriers of a type passive with a `start_action`, one moved to another archetype first; assert the casts run in stable-id order.
  - Extend `tests/combat/mines.rs` with two mines of a weapon of `ends`; assert the `on_end` order follows the mines' stable ids after an archetype move.
- [ ] Run `cargo xtask gate`. Bless the goldens if expiry order moves, and say so in the commit.

##### Batch 2: held hits always land (combat)

Files: `combat/src/lib.rs` and `capabilities/capabilities/tests/combat/mines.rs`.

- [ ] `combat/src/lib.rs:604-614`: `land_held` is gated on `slow || direct_splash` and misses `Mines::fall`. Install `(land_held, take_hits).chain()` on every server.
- [ ] Test: a mine weapon of no splash with `ends`, alone in the match. After a fall, `Combat::held_hits` returns to 0 the next tick and the end ran.

##### Batch 3: Zero Hour timings as data (combat, import, docs)

Files: `combat/src/{death_way_data.rs, on_death/mod.rs, turret/turret_data.rs, turret/mod.rs, error.rs}`, the Zero Hour importer that writes `on_death` and `turret` (outside this part), and `docs/design/04-capabilities/combat.md`.

- [ ] `combat/src/on_death/mod.rs:72-73` and `:189`: the 35/65 constant becomes `MiddleShare` on `DeathWay`. Add a load rule and `DeathError::Middle`.
- [ ] `combat/src/turret/mod.rs:67-69`, `:91` and `:95-104`: `SWEPT_MS` and the half idle turn become `sweep_hold_ms` and `idle_share`, with the rule `CombatDataError::SweepHold`.
- [ ] Importer: write `middle_percent = [35, 65]`, `idle_share = 0.5` and `sweep_hold_ms = 100`.
- [ ] Test packages: each death way and turret whose match the neutral defaults would move (the proving mode's deaths, the features mode's turret, any other a run finds) writes `[35, 65]`, `0.5` and `sweep_hold_ms = 100` where it sweeps; the gate shows no golden moved.
- [ ] Docs: combat.md:24 and :116 become decisions that the import supplies them.
- [ ] Tests: extend `combat/src/on_death/tests.rs` and `combat/src/turret/tests.rs` with a non-Zero-Hour share, showing each parameter changes the result.
- [ ] Run `cargo zero-hour | tail -1`: the plays must not move.

##### Batch 4: split the god functions, move impls home (combat)

Files: `combat/src/{attacks/striking.rs, damage_pass.rs, combat_books.rs, weapon/mod.rs, weapon_names.rs}`.

- [ ] `combat/src/attacks/striking.rs:131-468`: one 340-line system with three `AimedUnit` lookups per shot. Split into `AimedAt`, `fire_projectile` and `hit_direct`.
- [ ] `combat/src/damage_pass.rs:386-578`: fourteen concerns in one function. Split into `Struck` and `absorb`, `bound`, `take`, `record`, `credit`, `leech`.
- [ ] `combat/src/combat_books.rs:116-194`: move `Weapon::book` to `weapon/mod.rs` and `WeaponNames::each_attack` to `weapon_names.rs`.
- [ ] Gate: no golden moves. This is a pure refactor, so it needs no new tests.

##### Batch 5: surface, compute, idiom (all five crates)

Files: each crate's `lib.rs`, `combat/src/assists.rs`, `combat/src/weapon/mod.rs`, and the files listed in F.

- [ ] The `pub use` items with no outside caller (D, last item): narrow them to `pub(crate)` and drop them from `lib.rs`.
- [ ] `combat/src/weapon/mod.rs:28-53`: mixed field visibility. Make the fields `pub(crate)` with accessors where outside crates read them (`kind`, `pitch`, `streak`).
- [ ] `combat/src/assists.rs:156-190`: invariant checks inside and after the grid scan. Resolve `assists.get(unit_type)` before the scan and skip the scan when it is `None`.
- [ ] The widening `as usize` casts listed in F: change to `usize::try_from(…).expect("…")`, or keep the indices as `usize` where they are never stored.

#### 6. Seen outside the part

- `crates/capabilities/core/script/src/scripts/ctx.rs:23`: `Ctx(Rc<CtxShared>)` with `RefCell<Frame>` is cloned per landed damage (`combat/src/damage_pass.rs:207`) and per cast (`abilities/src/casts.rs:464`, `:647`) just to hold a borrow. It is cheap, but the clone exists only to work around the borrow of `batch`.
- `docs/design/02-engine-core.md:680`: the archetype shuffle runs only the goldens, so Zero Hour-only order dependencies (mines, upgrades with `start_action`) are unguarded.
- `crates/sim/sim/src/due_index/mod.rs:115-124`: `take_due` orders by tick, then stable id, not by stable id alone. Consumers that run scripts in that order (expiries) inherit an order that depends on when each unit fell due.

### Part 07 — production and its kin

Scope: `source/crates/capabilities/{production,airfields,progression,interaction,vision}` (~39 k lines, 5 crates). Read whole: crate roots of all five, `vision/{fog,sight_maps,run_cache,seeing,reveals,stealths,cell_bits,explored_cells,seen_cells,vision_grid,vision_groups,vision_effect}`, `production/{train_queue,holdings (head),placement,held_places,doors,made_at,played_starts,production_column (head),trains (start)}`, `airfields/sorties.rs` (step, take_place, leave, defect), `progression/{level_ups,tracks/track_book,experience,experience_book (give)}`, `interaction/{containers (orders, exits, leave),entering (admits),network,riders (head)}`. Sampled the rest by grep. No cargo run; the timing below is the lead's.

#### 1. Summary

The part is in good health. The vision fog is already the established incremental design: per-cell look counts, as Zero Hour's `PartitionCell` and Spring's LOS maps keep them, but cheaper per moving unit than either, since only the cells a row gains or loses are counted. Queues are bounded (train queue by its type's `u8` capacity, reveals by `Reveals::MOST`, riders by capacity). Placement tests bounds, walls, sight, static bodies and seen walkers, and its rules are right. No capability names a game or one game's constant. No module cycle exists in any of the five crates: I built the graphs from `crate::` paths (115/29/27/29/40 modules, no strongly connected component). The defects trace to these root causes:

1. **Airfields writes production's places directly.** `HeldPlaces::release` is `pub`, so airfields bypasses `ProducerPlaces::release`, the one route that also lets a door close. This gives two confirmed bugs (a door held open forever, a place leaked), and it breaks the design's own rule (04-capabilities/airfields.md, Airfields asks the owners of what it changes).
2. **Some whole-map work runs each tick where a change set would serve.** Each player's cell bitmap is compared and ORed whole every Vision stage. One fog key type is used for four kinds of look and carries every kind's fields.
3. **The fog test's oracle checks every cell, one at a time.** The test checks 30 k cells per tick through `Fog::sees` on a grid larger than its seers reach, so it runs 1.14 s.
4. **Some lists are kept by hand where a type could hold them.** `AirfieldsSystems::ALL` is written by hand, and `VisionEffect::own_sight`/`own_watch` are twins.
5. **The production crate has a flat 115-module root and a public surface wider than its users.**

#### 2. Findings

##### Root cause 1: airfields writes production's places

- `crates/capabilities/airfields/src/sorties.rs:312-316` — Correctness — A jet ordered to dock at another airfield frees its old place with the bare `HeldPlaces::release(made.place, id)`, never `Doors::release`. `Rehome` held that place's door open (`made_at.rs:43-50` → `Doors::hold`), and `held: true` clears only in `Doors::release` (`production/src/doors.rs:139-150`). So the old airfield's door of that place stays `Open` forever (`OpenedDoor::phase`, `doors.rs:47-57`). The next unit through it leaves at once, with no opening time (`Doors::pass`, `doors.rs:119-121`), and every client draws it open. — **CONFIRMED** by reading the path. It shows whenever the old airfield's type has `doors`.
- `crates/capabilities/airfields/src/sorties.rs:638-645` — Correctness — Same defect in `Sorties::defect`: a flying jet of a captured airfield frees its place by `HeldPlaces::release` and leaves its door held open. — **CONFIRMED** by reading.
- `crates/capabilities/airfields/src/sorties.rs:300-338` — Correctness — **A place leaks when a living airfield's team turns unfriendly.** `gone` is true for a living airfield whose team the jet no longer regards as friendly (`fields.contains(producer) && !ours(producer)`, line 301). The jet then takes a place at another field through `take_place` → `Rehome::apply`, which overwrites `MadeAt` without releasing the old place. Every later release reads `MadeAt` only: `Trains::free_places` (`production/src/trains.rs:377-393`) and `Production::leave` (`production/src/lib.rs:522-541`). So the old airfield's place stays held by a unit that is no longer its own, for the rest of the match, and that airfield can park one jet less. `defect` covers a change of owner, not a change of relation. — **CONFIRMED** by reading every path that frees a place. A test that turns two friendly teams hostile while the jet flies would show it.
- `crates/capabilities/production/src/held_places.rs:80` (`pub fn release`), with its callers `sorties.rs:315,641` — Structure (Direction: a capability asks another through a contract, never writes its state) — Production has the one correct release, `ProducerPlaces::release` (`held_places.rs:102`), but keeps it `pub(crate)` and leaves the doorless `HeldPlaces::release` `pub`. Airfields therefore writes production's part and repeats half of its rule. The code is wrong here: the design already says "airfields writes neither's parts" (04-capabilities/airfields.md, Airfields asks the owners of what it changes). The three bugs above follow from this one cause.

##### Root cause 2: whole-map work each tick, and a key wider than each look needs

- `crates/capabilities/vision/src/seeing.rs:217-232` with `cell_bits.rs:112-130` and `fog/mod.rs:167-175` — Resources (compute, worst case per frame) — `Seeing::share`, for every player every Vision stage:
  - `CellBits::set` compares the whole bitmap, and copies it whole on any change.
  - `CellBits::add` ORs the whole explored bitmap.
  - `seen_words` rebuilds a joined buffer whole when the team has cells shown to it alone.

  The cost is 3 × cells/64 word operations per player per tick, whatever changed. At the largest grid the book allows (2²² cells, `VisionGrid::MAX_CELL_TEAMS` with 2 teams) that is 65,536 words × 3 × each player, about 1.5 MiB of memory traffic per player per tick. A Zero Hour map of ~6 k cells costs ~280 word operations and is negligible. Only the cells whose count crosses 0 can change (`CountedMaps::count`, `sight_maps/counted_maps.rs:239-260`). OpenRA tracks exactly that (`Shroud.cs`, `touched` and `anyCellTouched`). The defect is the worst case on a large grid; a typical map pays nothing.
- `crates/capabilities/vision/src/fog/mod.rs:89-97` with `run_cache/mod.rs:323` — Resources (RAM) — Every `RunCache` slot stores a full `LookKey`:
  - `spies: Bits256` (32 B) in all four caches, though only the spied cache reads it.
  - `of: Option<Tag>` in all four, though only the detection cache reads it.

  Groups number at most `VisionGrid::MAX_TEAMS` = 64 (`vision_grid/mod.rs:25`), so a `u64` set holds them all. A slot is ~104 B, indexed by entity index across 4 caches. At a peak of 20 k entities that is ~8.3 MB, of which ~3.2 MB is spy bits that 3 of the 4 caches never read. `VisionGroups::of_teams` (`vision_groups/mod.rs:45`) returns the same oversized `Bits256`.
- `crates/capabilities/progression/src/level_ups.rs:198` — Resources — `LevelUps::start` clones `TypeTracks` (two `Box<[_]>`, so 2 heap allocations) for each spawned unit with tracks, only to release the borrow of `World`. Lines 74, 118, 157 and 202 clone `TrackBook` and `ById<UnitType, TypeTracks>` for the same reason (an `Arc` increment each). The canonical form is `World::resource_scope`, or reading the thresholds before the mutable borrow. 2 allocations per spawn of a unit with start levels or an inherited level.

##### Root cause 3: the fog test's oracle

- `crates/capabilities/vision/src/fog/tests.rs:141-266` (`a_counted_fog_sees_what_a_fog_built_afresh_each_tick_sees`) — Tests (speed) — 1.14 s, over the 1 s bound. The case itself is good (a differential test against an oracle built afresh). What makes it slow:
  - It runs 4 configurations × 200 ticks.
  - Each tick, `held` (`fog/tests.rs:129-137`) calls `Fog::sees` cell by cell: 3 teams × 10,000 cells × 2 hidden variants = 60 k calls per tick, so ~48 M calls in all, in a debug build.
  - `afresh` evaluates `area.contains(center)` per cell per tick (line 118), which no tick changes.
  - The grid is ±50 m (`vision()`, line 14-16), but seers stay within ±30 m with ranges ≤ 10 m, so every cell past ±40 m is checked 800 times for nothing.

  The fix keeps every case: compare the maps word by word (each group's sight bitmap from `SightMaps::revealed`, each detection map, each alone map) against an oracle built as bitmaps, and keep the cell-by-cell `sees` sweep, which tests how those maps combine, on a few ticks only (0, 49–51, 59–61, 199).

##### Root cause 4: lists kept by hand, and twins

- `crates/capabilities/airfields/src/lib.rs:83-94` — Code (idiom) — `AirfieldsSystems` writes `ALL = &[Self::Sorties, Self::Runs]` by hand, where every other module in the part derives `EnumAll` and uses `&Self::ALL` (`vision/src/lib.rs:109-122`, `production/src/lib.rs` `ProductionSystems`). A third set left out of the hand list is left out of every walk of `ModuleSystems::ALL`, against "What can be forgotten is a type". (`navigation/src/lib.rs:269` does the same; see section 6.)
- `crates/capabilities/vision/src/vision_effect.rs:118-146` — Code (reuse) — `own_sight` and `own_watch` are line-for-line twins (index lookup, `StatBook::sight` scale, `expect`, insert of the own value and the scaled one). They differ only in the type pair `(OwnSight, Sight)` / `(OwnWatch, Watch)`, so a fix to one, such as the `expect`, must be repeated in the other.

##### Root cause 5: layout and surface

- `crates/capabilities/production/src/lib.rs:43-158` — Structure — 115 sibling modules at the crate root cover ten sub-capabilities: queue and research, construction, placement, gathering, docks, supply and power, limits, repair, followers and drives, kept spawns and rebuild, and sales. Only `construction/`, `gather_loop/`, `holdings/` and `power_speed/` are directories. A reader cannot see which modules form one system. The design names these as separate sections (production.md: Train queues, Supply, Power, Construction, Placement, Gathering, Repair, Followers). This is a layout finding, not a split into crates: the design keeps them in one capability (04-capabilities/production.md, Power is production's).
- `crates/*/src/lib.rs` root `pub use`s that no other crate names (checked by grep over `source/crates`) — Interfaces (visibility starts narrowest):
  - vision: `BrushData`, `StealthDataError`, `TooManyReveals`, `VisionApi`.
  - production: `BuildSpec`, `BuildOrder`, `OnSiteComplete`, `StartingBuild`, `DockAim`, `PointPastBound`, `LimitKey`, `PlacementData`, `PlacementRule`, `PowerBook`, `PowerOutage`, `ProductionApi`, `RepairAim`, `SearchOrder`, `Progressed`, `SupplyBook`, `UnitSupply`, `OnUnitTrained`.
  - airfields: `RunwaySpec`, `AirfieldDataError`, `LastAim`.
  - progression: `ExperienceError`, `PerkError`, `TrackRaise`, `TrackXp`, `ExperienceBook`, `OnLevelUp`, `PerkEffectData`, `ProgressionApi`, `ProgressionCall`, `ProgressionColumn`, `TrackModifierBook`, `TrackThresholds`.
  - interaction: `InteractionApi`, `InteractionColumn`, `UnitUse`.

  Some of these are named in `pub` signatures, such as `TooManyReveals` in `Reveals::push`, and must stay as long as those signatures do. Each of the rest, and the `pub` methods that make one necessary, narrows to `pub(crate)`. In vision, `Fog` and its `pub fn rebuild` and `pub fn sees_point` (`fog/mod.rs:150,184`) have no caller outside the crate: placement reaches `sees_point` through `PointSight`.

##### Correctness, unconfirmed

- `crates/capabilities/vision/src/stealths.rs:66` — Correctness — `index.get(rider).expect("a rider of a container lives")` reads `StealthRider`. Interaction refreshes `StealthRider` only in `Containers::lead`, in the gap after Resolve (`interaction/src/lib.rs:173-175`). Its leave callback drops the rider from `Riders` (`containers.rs:1168-1185`) but leaves `StealthRider` naming it. A rider that leaves the match after `Lead` and before `VisionSystems::Hide` (Mode stage) makes the stealth pass panic. — **PLAUSIBLE**. In Mode, only systems ordered after `Hide` run (`mode/src/lib.rs:281-287`, `production/src/lib.rs:312`), so the window is the gap after Resolve. To confirm, find any system in that gap ordered after `InteractionSystems::Lead` that removes a unit, or write a test that removes a stealth container's rider there. Either way, a part kept in step at one point of the tick and read at another is fragile: the stealth pass should take a rider it cannot find as no rider.

##### Tests (gap)

- `crates/capabilities/capabilities/tests/production/places.rs:240-278` (`a_captured_airfield_keeps_its_grounded_jets_and_lets_its_flying_ones_go`) — Tests (gap) — It asserts the places after a capture on an airfield of no doors, so the door left held is never seen. No test covers:
  - a jet that docks at another airfield;
  - a living airfield turned unfriendly.

  The door tests (`places.rs:433-520`) cover a unit's death alone. The three bugs of root cause 1 pass the suite because of this gap.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `progression/src/tracks/track_book.rs:22` `TrackBook(Arc<Tracks>)` | `Arc`, immutable | Kept: immutable package data that a clone hands to the script view without a copy, the same pattern as `ById` (`declarations/src/by_id.rs:20`). Its four clones in `level_ups.rs` exist only to dodge the `World` borrow and go (root cause 2). | — |
| `progression/src/tracks/track_book.rs:28` `names: Arc<Names<TrackId>>` | `Arc`, immutable | Kept: `MatchNames` holds the same table (`progression_books.rs:44`, `share_table`), with two owners of overlapping lifetime and no mutation. | — |
| `production/src/gatherer.rs:233-247` `Arc::new(Names…)` | `Arc` in a test fixture | Kept: `MatchNames::set_table`'s signature requires it. | — |
| `production/src/followers.rs:21` `FOLLOW_STREAM` | `const`, not state | Not shared state. | — |
| Part-wide | `Rc`, `RefCell`, `Mutex`, `RwLock`, `Cell`, `OnceLock`, `LazyLock`, `thread_local!`, `static mut` | None found (grep of all five `src/`). | — |

#### 4. Proposal

##### Data structures

```rust
// production/src/held_places.rs — one route frees a place, and it lets the door close
pub struct HeldPlaces(Box<[Option<StableId>]>);           // unchanged layout
impl HeldPlaces {
    pub(crate) fn release(&mut self, place: u8, unit: StableId) -> bool; // was pub
}

/// A producer's places and doors, as whoever frees a place holds them.
#[derive(Debug)]
pub struct ProducerPlaces<'a> {                          // was pub(crate)
    held: &'a mut HeldPlaces,
    doors: Option<&'a mut Doors>,
}
impl<'a> ProducerPlaces<'a> {
    pub fn new(held: &'a mut HeldPlaces, doors: Option<&'a mut Doors>) -> Self;
    /// Frees `place` of `unit`, lets its door close from `at`; whether it held it.
    pub fn release(&mut self, place: u8, unit: StableId, at: Tick) -> bool;
}
```

Invariant: no code outside production clears a place. A held door goes unheld exactly when the last place behind it frees. The private fields and the one `pub` release enforce both.

```rust
// production/src/made_at.rs — the airfield's contract also frees the old home
pub struct Rehome<'a, 'w> {
    pub unit: StableId,
    pub made: &'a mut Mut<'w, MadeAt>,
    pub producer: StableId,
    pub place: u8,
    pub held: &'a mut HeldPlaces,
    pub doors: Option<(&'a mut Doors, DoorTimes)>,
    pub now: Tick,
}
impl Rehome<'_, '_> {
    /// Holds the new place and door and makes the unit the new producer's; `left`, the old
    /// producer's places when it still stands, frees the old place first.
    pub fn apply(self, left: Option<ProducerPlaces<'_>>);
}
```

Invariant: a unit holds at most one place in the match. `apply` takes the old home's release by its type, so no call site can forget it. Borrowing two airfields from one query uses `Query::get_many_mut([old, new])`.

```rust
// vision/src/sight_maps/counted_maps.rs — what changed since the last take
pub(crate) struct CountedMaps {
    cells: usize, words: usize, maps: usize,
    bits: Vec<u64>, counts: Vec<u32>,
    /// Per map, the words whose bit flipped since `take_flipped`, as `lo..hi`; empty when none.
    flipped: Vec<Range<u32>>,
}
impl CountedMaps {
    pub(crate) fn take_flipped(&mut self, map: usize) -> Range<usize>;
}
```

Invariant: every bit write in `count` widens `flipped[map]`. A reader compares only those words. `count` is the one writer of `bits`, which keeps the invariant.

```rust
// vision/src/fog/mod.rs — one key per look kind
pub(crate) struct GroupSet(u64);                         // groups ≤ VisionGrid::MAX_TEAMS = 64
struct SightKey { position: Vec3, range: Num, group: u8, brush: Option<NonZeroU32> }
struct DetectKey { sight: SightKey, of: Option<Tag> }
struct SpiedKey { sight: SightKey, spies: GroupSet }
// RunCache<SightKey> for looks and shows, RunCache<DetectKey>, RunCache<SpiedKey>
```

Invariant: each cache stores only what its look reads. `const _: () = assert!(VisionGrid::MAX_TEAMS <= 64)` enforces that a `GroupSet` holds every group.

`AirfieldsSystems` derives `EnumAll`, with `const ALL: &'static [Self] = &Self::ALL;`.

```rust
// vision/src/vision_effect.rs
trait OwnRange: Component + Copy { type Own: Component; fn range(self) -> Num; fn new(range: Num) -> Option<Self>; fn own(self) -> Self::Own; }
impl VisionEffect { fn own_range<R: OwnRange>(world: &mut World, unit: StableId, range: R); }
```

Unchanged and only named: `Fog`, `RunCache`, `SightMaps`, `Doors`, `MadeAt`, `TrainQueue`, `Holdings`, `TrackBook`, `TypeTracks`.

##### Ownership graph (changed edges only)

```
World
├─ owns airfield entity
│  ├─ owns HeldPlaces            (production's)
│  └─ owns Option<Doors>         (production's)
├─ owns jet entity
│  └─ owns MadeAt                (production's)
└─ Sorties::step (system)
   └─ borrows &mut HeldPlaces, &mut Doors of two airfields at once via
      Query::get_many_mut → ProducerPlaces (old) + Rehome (new), for one call

Res<Fog>
├─ owns SightMaps
│  └─ owns CountedMaps ×3 (each owns flipped: Vec<Range<u32>>, one per map)
├─ owns RunCache<SightKey> ×2, RunCache<DetectKey>, RunCache<SpiedKey>
└─ owns RunCache<Covering>
```

##### Call graph

```
Sorties::step                                          airfields/sorties.rs
└─ (dock elsewhere | living field turned unfriendly)
   ├─ Query::get_many_mut([old, new])                  bevy
   ├─ ProducerPlaces::new(&mut held_old, doors_old)    production/held_places.rs
   └─ Rehome::apply(self, Some(old_places))            production/made_at.rs
      ├─ ProducerPlaces::release(place, unit, now)     → HeldPlaces::release + Doors::release
      ├─ HeldPlaces::hold
      └─ Doors::hold
Sorties::defect
└─ ProducerPlaces::release(place, id, now)             (was HeldPlaces::release)

Seeing::share (per Vision stage)                       vision/seeing.rs
└─ Fog::seen_changed(team, &mut both) -> (&[u64], Range<usize>)   fog/mod.rs
   └─ SightMaps::flipped(group | alone)                → CountedMaps::take_flipped
└─ CellBits::set_range(words, range) / add_range       cell_bits.rs   (no alloc)
```

##### Module layout (production)

Group the root modules into directories by the design's sections, with no behaviour change. Each directory gets a `mod.rs` that only declares its children, and `lib.rs` keeps the published `pub use`s:

```
production/src/
  lib.rs                (Production, ProductionSystems, declare/install, leave, internals)
  queue/                train_queue, queued_spec, queue_pace, trains, train_exit, train_spec, train_data,
                        research_check, research_data, research_spec, trained_units, made_units, made_at,
                        held_places, doors, doors_data, door_times, producer_spec, production_data, rally,
                        rally_target, prices, start_checks, start_cost, played_starts
  supply/               holdings/, supply, supply_book, supply_cost_book, supply_data, mode_supply_data,
                        player_supply, power_book, power_count, power_outage, power_speed/,
                        mode_power_data, outage_effect_data, player_power, limit_book, limit_check,
                        player_limits, type_limits, type_limit_data, mode_limits_data/, requirement_book,
                        requires_data
  construction/         (existing) + build_book, build_data, build_places, build_start, builder,
                        completed_sites, construct_data, placement, placement_data, site, sold, sales,
                        sell_data, flattens, flattens_data, search_order, rebuild_*, rebuilding
  gathering/            gather_loop/, gather_spec, gather_data, gatherer, gather_dock, node, node_book,
                        node_data, drop_off_data, resource_set
  repair/               repair_*, repairer, repairing, repairs, dock_*, docker, docking, docks
  followers/            follow_*, follower, followers, drive_*, driven_*, drives, driving, leaders,
                        kept_spawns, spawn_spec, spawns_data
  (root stays)          activity/, book_builders, error, frame_point, order_dues, orders_form,
                        production_api, production_books, production_column, production_directive,
                        production_drop_cause, production_effect, production_orders
```

The module graph stays acyclic. The grep-built graph has no cycle today, and a move between directories adds no edge.

##### Decisions

- **One route frees a place: `ProducerPlaces::release`, public; `HeldPlaces::release` crate-private.** This is the shape the design already states (04-capabilities/airfields.md, Airfields asks the owners of what it changes). Refused:
  - Events that production observes, which the design refused already, as they move the writes out of the sortie pass's order.
  - A second "release with doors" method on `HeldPlaces`, which would be two routes.
- **`Rehome::apply` takes the old home's places.** A rehome is a release plus a hold. Making the release a parameter of the one contract is the type that makes the right way the short one (AGENTS.md, Direction). The two airfields borrow together with `Query::get_many_mut` (https://docs.rs/bevy_ecs/latest/bevy_ecs/system/struct.Query.html#method.get_many_mut). Refused: a separate `Unhome` the caller must remember to call, which the leak above shows gets forgotten.
- **Changed-word spans on the counted maps.** OpenRA's `Shroud` keeps a `touched` layer and an `anyCellTouched` flag, and its tick visits only the touched cells (https://github.com/OpenRA/OpenRA/blob/bleed/OpenRA.Game/Traits/Player/Shroud.cs, lines 96-97, 161-186). A `lo..hi` word span per map is the cheapest form for a reader that copies words. Refused:
  - A per-cell touched layer, which costs a byte per cell and a scan of it.
  - Keeping the whole-map compare, whose cost is paid by a still match on a large grid every tick.
- **One key type per look kind.** Each `RunCache<K>` already takes `K` generically, so splitting the key costs no code path. My own reasoning, cheap to undo. Refused: keeping `Bits256`, which a match of at most 64 vision teams never fills.
- **The fog test compares bitmaps word by word against an oracle built as bitmaps.** The differential oracle stays, and the cell-by-cell `sees` sweep stays on the transition ticks. My own reasoning. Refused: fewer ticks or slots, which would cut the random coverage that is the test's point.
- **`World::resource_scope` in place of clones made to escape the borrow** (https://docs.rs/bevy_ecs/latest/bevy_ecs/world/struct.World.html#method.resource_scope), as Bevy's own exclusive systems do.
- **Derived variant lists.** `EnumAll`, the workspace's own form of strum's `EnumIter` (https://docs.rs/strum/latest/strum/derive.EnumIter.html), for `AirfieldsSystems`.
- **The writer of `StealthRider` keeps it true on the leave path.** Interaction, which sets the part in `Containers::lead`, clears it in the rider's leave callback, the path every removal runs (02-engine-core.md, A removal runs its callbacks on the remover's path), so vision's `expect` reads an invariant. Refused (the review's first pick): vision taking a rider it cannot find as no rider, which hides a stale part behind a guess, against CLAUDE.md's "define errors out of existence, never by hiding them".

#### 5. Plan

##### Batch 1 — airfields asks production to free a place (bugs first)
Files: `production/src/held_places.rs`, `production/src/made_at.rs`, `production/src/lib.rs` (pub use), `airfields/src/sorties.rs`, `airfields/src/sortie/tests.rs` or `capabilities/tests/production/*`.
- [ ] `held_places.rs:94-110` — `ProducerPlaces` is `pub(crate)` with `pub(crate)` fields → `pub` struct with private fields, `ProducerPlaces::new`, and `release` returning `bool`.
- [ ] `held_places.rs:80` — `HeldPlaces::release` is `pub` → `pub(crate)`.
- [ ] `made_at.rs:43-50` — `Rehome::apply(self)` frees nothing → `apply(self, left: Option<ProducerPlaces<'_>>)` releases the old place, with its door, first.
- [ ] `sorties.rs:312-325` — bare `held.release` → `get_many_mut([old, entity])`, then `Rehome::apply(Some(old places))`.
- [ ] `sorties.rs:326-338` — a living, unfriendly old field leaks its place → pass that field's `ProducerPlaces` to `Rehome::apply` when `fields.get_mut(producer)` finds it.
- [ ] `sorties.rs:638-645` — bare `held.release` in `defect` → `ProducerPlaces::new(held, doors).release(place, id, now)`.
- [ ] Tests:
  - A jet that docks elsewhere leaves its old airfield's door unheld and closing at `now + open`.
  - A captured airfield's flying jet does the same.
  - A jet whose airfield's team turns hostile frees its place there (`HeldPlaces::holder(place) == None`).

  Exact tick values come from the door times of the fixture's airfield.

##### Batch 2 — the fog test under its bound
Files: `vision/src/fog/tests.rs`.
- [ ] `fog/tests.rs:14-16` — the grid is ±50 m for seers within ±40 m → ±40 m. With 1 m cells that is 6,400 cells; brushes keep their cells.
- [ ] `fog/tests.rs:129-137,260-264` — a per-cell `sees` sweep runs every tick → compare word-level bitmaps (group sight, detection, alone) against an oracle built as bitmaps every tick, and run the per-cell `held == afresh` sweep only on ticks {0, 49, 50, 51, 59, 60, 61, 199}.
- [ ] `fog/tests.rs:118` — `area.contains(center)` is evaluated per cell per tick → computed once per configuration as a bitmap.

##### Batch 3 — vision's share follows what flipped
Files: `vision/src/sight_maps/{counted_maps.rs,mod.rs}`, `vision/src/fog/mod.rs`, `vision/src/cell_bits.rs`, `vision/src/seeing.rs`, `vision/src/bench.rs` (a case of a still match on a large grid).
- [ ] `counted_maps.rs:193-261` — nothing records which words flipped → `flipped: Vec<Range<u32>>`, widened in `count`, read by `take_flipped`. `reset` and `push` size it.
- [ ] `fog/mod.rs:167-175` — `seen_words` joins whole maps → returns the words plus the span that changed. The alone join covers that span only.
- [ ] `cell_bits.rs:112-130` — `set` and `add` act on the whole map → `set_range` and `add_range` act on a span. A `Fog::rebuild` (relations changed) marks every word flipped.
- [ ] `seeing.rs:217-232` — `share` compares every word → compares and ORs the span only.
- [ ] Tests, in `sight_maps/tests.rs` and `cell_bits.rs` tests:
  - `count` widens exactly the flipped words, by hand-computed `lo..hi` for runs across word 0/1.
  - A still stage gives an empty span.
  - `set_range` reports a change exactly when a word in range differs.

##### Batch 4 — one fog key per look kind
Files: `vision/src/fog/mod.rs`, `vision/src/vision_groups/mod.rs`, `vision/src/sight_maps/mod.rs`.
- [ ] `fog/mod.rs:89-97` — `LookKey` carries every kind's fields → `SightKey`, `DetectKey` and `SpiedKey`. `Looks::look` becomes generic over the key, with a non-generic inner function per the rules.
- [ ] `vision_groups/mod.rs:45` — `of_teams -> Bits256` → `-> GroupSet(u64)`, with a const assert on `MAX_TEAMS`.
- [ ] Tests: the existing fog tests cover it. Add `size_of::<Taken<SightKey>>()` against the old size, as a guard that the key stays narrow.

##### Batch 5 — small idioms
Files: `airfields/src/lib.rs`, `vision/src/vision_effect.rs`, `progression/src/level_ups.rs`, `vision/src/stealths.rs`, `interaction/src/containers.rs`, `navigation/src/lib.rs` (its hand-written `NavigationSystems::ALL`, derived the same way).
- [ ] `airfields/src/lib.rs:83-94` and `navigation/src/lib.rs:269` — hand-written `ALL` → `#[derive(EnumAll)]`, `ALL = &Self::ALL`.
- [ ] `vision_effect.rs:118-146` — `own_sight` and `own_watch` are twins → `own_range::<R: OwnRange>`.
- [ ] `level_ups.rs:74,118,157,198,202` — clones made to escape the borrow → `world.resource_scope::<TrackBook, _>` and, nested, `resource_scope::<ById<UnitType, TypeTracks>, _>`. No `TypeTracks` clone per spawn.
- [ ] `interaction/src/containers.rs:1168-1185` — the rider's leave callback drops it from `Riders` and leaves the container's `StealthRider` naming it → the same callback clears or refreshes the container's `StealthRider` when it names the leaving rider, so the part holds at every point of the tick. `stealths.rs:66-67` keeps its `expect`, now an invariant. Add a test: a stealth container whose rider is removed in the gap after Resolve hides by its own stealth at the next `VisionSystems::Hide`, with no panic.

##### Batch 6 — production layout and narrower surfaces
Files: `production/src/**` (moves only), `*/src/lib.rs` of the five crates.
- [ ] `production/src/lib.rs:43-158` — 115 root modules → the directories of section 4's layout. Moves only; `lib.rs` `pub use`s unchanged.
- [ ] Root `pub use`s no other crate names (section 2, root cause 5) → drop each one no `pub` signature requires, and narrow the `pub` items behind it to `pub(crate)`. `Fog` → `pub(crate)`, with `rebuild` and `sees_point` `pub(crate)`.

#### 6. Seen outside the part

- `crates/capabilities/navigation/src/lib.rs:269` — `NavigationSystems::ALL` is written by hand, not derived with `EnumAll`.
- `crates/capabilities/core/units/src/contracts/stealth_rider.rs` — `StealthRider` is kept in step only by interaction's `Lead` system. No leave callback clears it, so its reader has to trust a refresh made earlier in the tick (see the stealth finding above).

### Part 08: session runtime

Scope: `crates/session/{protocol,runner,host,relays,console,bots}`, about 44,000 lines. Paths below start at `source/`.

#### 1 Summary

- **Protocol core: sound.** It covers the session log and its file, the wire, packets, signature checks, the input schedule, the journal, the checked carry, the Nostr events and the delegation.
  - Every untrusted length has a bound.
  - Decoding is canonical, and a debug build checks it by re-encoding.
  - Player packets are checked cheapest first.
  - No defect in the log's format or in verification.
- **Main defect: blocking I/O on the server's frame.** The runtime around the core still does disk and terminal I/O on that thread, against 02-engine-core "Every thread is a job of one list" and 08-sessions "What reads the past reads the carry":
  - Reports are published from the journal, with a durable write, in `Last`.
  - A replay's report is encoded whole and written there.
  - A load reads its snapshot file on the tick thread.
  - The console writes every log event to stdout, blocking, on whichever thread logged it.
- **Smaller groups:**
  - Bots allocate on every think.
  - Some state lacks a bound or a cheap first check: the client's chain history, the order of Nostr checks, and the serial relay writer.
  - Two types can be put into an invalid state.
  - The relays tests use a short, home-made wait.
- **Module graph:** no cycles that matter. The only one is protocol `seed_chain` ↔ `server_seeds`, through `server_seeds/bench.rs` behind `internals`.
- **Crate layering:** no breach. `console` depends only on `codec`; `relays` on `codec`, `common`, `protocol` and `threads`; `protocol` on `codec`, `common`, `net-core` and `measure`; `host` is glue over proxies.

#### 2 Findings, by root cause

##### RC1: The frame thread does disk and terminal I/O instead of handing it to a worker

The design says: "No thread that hands a worker its work waits for it, for the disk, the terminal or room: the log file and the terminal are each a worker's stream, whose buffer, full, drops a line" (02-engine-core.md, Every thread is a job of one list). Journal appends and checkpoints already follow it, through `Journal`'s worker and `CheckpointThread`. Four paths do not.

**F1. Report publication streams the journal and fsyncs on the frame.**
- Lens: Resources, Correctness.
- Rating: **CONFIRMED** (a design breach).
- Where:
  - `crates/session/host/src/server/session_dir/mod.rs:283-327`, `SessionDir::publish_reports`.
  - It is scheduled in `Last` at `crates/network/net/src/sim_server/mod.rs:189`.
  - For each due report it calls `publish_into`, at `:334`, then `DurableFile::write_with`, at `:385`.
- What it does on the frame: reads the journal from its first frame up to the report's bytes, which is the whole session so far (up to the log's 4 GiB bound). It re-encodes each record into the file, then makes the file and its folder durable (fsync).
- Cost: on a healthy SSD, a read of the session's journal plus milliseconds of fsync. On a disk that stalls, or a network share, the whole match freezes for every player for as long as the disk takes.
- The frame does not need the result. It only logs success or failure.

**F2. A replay's report is encoded whole and written durably on the frame.**
- Lens: Resources.
- Rating: **CONFIRMED** (a design breach).
- Where: `crates/session/host/src/server/reports/mod.rs:62-68`, `Reports::write_replayed`, called from `crates/network/net/src/sim_server/server_session/replay_match.rs:145`.
- What it does: `log.encode(&mut bytes)` into a fresh `Vec`, which holds the whole session in memory a second time, then `DurableFile::write`, all on the replay server's frame.
- 08-sessions "A published log is written from the journal" refuses exactly "a log rebuilt whole … and encoded, which holds the session in memory once more".
- The bytes are the published log the replay was opened from (`crates/network/net/src/sim_server/pending_replay.rs:9`, "as a local server opens a player's report"). The canonical encoding makes them byte-identical to that file, so the write repeats a file that already exists.

**F3. A load reads its snapshot file on the tick thread.**
- Lens: Correctness (a design breach).
- Rating: **CONFIRMED** (by reading the code).
- Where: `crates/session/host/src/server/checkpoints/mod.rs:190`, `snapshots.read(fingerprint)` inside `Checkpoints::load`, which runs in the frame's systems.
- 08-sessions.md, What reads the past reads the carry: "Refused: … a file read on the tick's thread".
- `CheckpointThread` already owns the snapshot folder's writes. The read is the one snapshot access not on it.

**F4. The console tap writes each log event to stdout synchronously, on the thread that logged it.**
- Lens: Resources, Correctness.
- Rating: **CONFIRMED**.
- Where:
  - `crates/session/host/src/console/console_stdio.rs:58-64` installs the tap.
  - `:253-260`, `write`, does `io::stdout().lock()`, then `write_all`, then `flush`.
  - `LogTap` hands each record on the thread that logs it (`crates/base/logging/src/log_tap/mod.rs:11-13`).
- When the parent (the MCP driver) stops reading, its 64 KiB pipe fills. Every thread that logs, the server's tick thread included, then blocks in `write_all` and the match stops. The design instead says the terminal's buffer, when full, drops a line.
- Replies from `MatchConsole::answer` take the same path on the frame.
- Each event also allocates on the logging thread:
  - a `BTreeMap<String, FieldValue>`;
  - a `String` per field name, plus a clone of each text value (`:206-219`);
  - the target (`:240`);
  - the JSON line (`:254`).
- That is 3 + 2 × fields allocations per event, a hot path once `RUST_LOG=…=debug` turns script `print`s into events every tick.

##### RC2: Interior mutability used to get around a borrow

**F5. `MatchConsole` holds `Mutex<ConsoleQueues>` that no other thread takes.**
- Lens: Structure, Interfaces.
- Where: `crates/session/host/src/console/match_console/mod.rs:39`, with the guard at `:197`.
- It exists so that `answer(world: &World, …)` at `:128` can mutate the queues through a shared borrow.
- A reader has to check which threads touch it (none do), and the lock order is queues, then `LogSeen` (a fragile invariant).
- `World::resource_scope` already serves this need in the same crate (`session_dir/mod.rs:295`).
- Verdict: replace (§3).

##### RC3: Bots do per-think work that could be kept or resolved once

**F6. Two fresh `Vec`s per think, beside the kept `BotBuffers`.**
- Lens: Resources (hot path).
- Where: `crates/session/bots/src/thinking_bot/mod.rs:136-139` (orders) and `:140-150` (inputs), each `collect::<Result<Vec<_>, _>>()`.
- `BotBuffers` already keeps `given`, `sent`, `payload` and `body` for reuse. These two allocate on every think of every bot: two allocations per bot per think period.

**F7. One `Arc<[ActionId]>` allocation and copy per order that names a slot, per think.**
- Lens: Resources, Interfaces.
- Where: `crates/session/bots/src/bot_script/bot_names.rs:163`, `ActionName(Arc::from(actions))`; the type is `crates/session/bots/src/loaded.rs:51`.
- The ids come from `ActionBook::actions_named`, which is immutable for the whole match. A handle into the book would cost nothing.

**F8. Marker lookups by name are a linear `find`, not a `*named` method.**
- Lens: Structure, Code.
- Where: `crates/session/bots/src/bot_script/bot_names.rs:195` (`point`) and `:228` (`region`), `self.names.markers.iter().find(|spec| spec.name == …)`.
- This breaches 02-engine-core Structural rules: every lookup by name is a method ending in `named`, on the book that owns the names.
- It also costs O(markers) per order point on every think.

##### RC4: Missing bounds, and an expensive check before a cheap one, on peer-driven work

**F9. The client's chain history has no bound.**
- Lens: Resources, Correctness.
- Rating: **PLAUSIBLE**.
- Where: `crates/session/host/src/client/chain_history/mod.rs:13` (`heads: VecDeque<InputHash>`) and `:33` (`push`, from `join_state/mod.rs:674` per input).
- It is trimmed only by a receipt (`join_state/mod.rs:619`).
- The server gives receipts only once its journal synced (`crates/network/net/src/sim_server/receipts.rs:46-58`). A server whose disk stops syncing, or one that sends none, therefore grows the client by 32 B per input for the rest of the session, with no stated bound and no handled case. This breaches "Everything has a bound".

**F10. Nostr events are checked by signature before kind.**
- Lens: Resources.
- Where:
  - `crates/session/protocol/src/server_listing/mod.rs:123-126`, `ServerListing::from_event`: `signature_holds()`, then `kind() != Self::KIND`.
  - `crates/session/protocol/src/delegation/mod.rs:94-97`, `Delegation::parse`: the same order.
- A relay is untrusted and may ignore the filter. Each wrong-kind event then costs a SHA-256 of its serialization plus a BIP-340 verify (tens of µs; an estimate, not measured here) before a byte compare could refuse it.
- `RelayReader` drains up to 1,024 events at a time (`relay_reader.rs`), so a hostile relay can buy tens of ms per drain.
- The player-packet path already orders its checks cheapest first. These two do not, so the protocol crate has two orders.

**F11. Hex parsing allocates per field, and accepts upper case.**
- Lens: Code.
- Where: `crates/session/protocol/src/nostr_event/mod.rs:214-215`, `hex32` does `text.to_ascii_lowercase().parse()`.
- Cost: one `String` per 32-byte field, four per event (id, pubkey, and the two halves of the signature).
- NIP-01 defines id, pubkey and sig as *lowercase* hex ([NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md)). Accepting either case is a second spelling the spec does not allow. It is harmless for integrity, because the id is recomputed. But an event this client accepts can be refused by a strict relay, and the reverse.

**F12. The relay writer publishes to its relays one after another, with no bound on their number or on name resolution.**
- Lens: Resources, Correctness.
- Rating: **PLAUSIBLE**.
- Where: `crates/session/relays/src/relay_writer/mod.rs:71-85` (`publish` loops over `relays`), `:31` (`WAIT` = 5 s), and `relay_link/mod.rs:38-49`.
- A dead relay costs `WAIT` per resolved address to connect. Its link is dropped on failure and reopened on the next event.
  - With k dead relays, every listing reaches the live ones up to k × 5 s late, more when a host resolves to several addresses.
  - `to_socket_addrs` (getaddrinfo) has no timeout at all.
- `RelayReader` caps relays at `MOST_RELAYS` = 16 and runs one worker per relay. `RelayWriter::start` takes any `Vec` and runs one serial worker.
- The two halves of one API are asymmetric. A lobby listing is stale exactly when a relay is down, which is when freshness matters.

**F13. Relay links repeat setup on every reconnect and every read.**
- Lens: Resources.
- Where:
  - `crates/session/relays/src/relay_link/mod.rs:105-115`, `tls_config()`, builds a new `ClientConfig` and `RootCertStore` from `webpki-roots` for every link it opens. rustls keeps its session-resumption cache inside the config, so every reconnect is a full handshake ([rustls `ClientConfig::resumption`](https://docs.rs/rustls/latest/rustls/client/struct.ClientConfig.html)).
  - `relay_link/relay_stream.rs:24-25`, `wait_reads`, makes one `setsockopt` per `receive`, with the same value each time.
  - `web_socket/mod.rs:341`, `input.resize(start + READ, 0)`, zero-fills 16 KiB per read.
- Each of the last two is small: about 10 calls a second per relay, up to 16 relays.

##### RC5: Types that admit invalid states or reinterpret values

**F14. `CheckedTerms` and `OfferedTerms` have public fields.**
- Lens: Interfaces (Types).
- Where: `crates/session/runner/src/session_rules/mod.rs:36-41` and `:51-55`.
- `#[non_exhaustive]` stops construction outside the crate, but any holder of `&mut` can rewrite `visibility` or `picks` after the check. `OfferedTerms { terms, checked }` can also be built anywhere, from a clone of another offer's `CheckedTerms`, so `checked` need not be the check of `terms`.
- The doc comment, "only a check makes one, so a holder holds terms a check admitted", is not enforced.

**F15. `Pace` stores the speed as `speed as u8` and reads it as `PaceSpeed::ALL[index]`.**
- Lens: Code.
- Where: `crates/session/host/src/pace/mod.rs:81` and `:85`.
- This relies on implicit discriminants equalling indices in `ALL`, with an `as` reinterpretation the rules want named.
- It holds today. An explicit discriminant or a reordered `ALL` would break it silently.

##### Tests

**F16. The relays tests use a home-made `eventually`, bounded at 1 s and asserted with no message.**
- Lens: Tests.
- Rating: **PLAUSIBLE** flake.
- Where: `crates/session/relays/src/tests.rs:19` and `:54-63`.
- `threads::Spin::until` exists for exactly this. It has a 10 s bound "far past what a thread takes to wake on a runner whose cores are all taken", and it names what it waited for.
- These tests start real TCP listeners and worker threads, and 1 s is within reach of a loaded CI runner.
- Two ways to wait: a structure breach as well.

**Tests: other notes.**
- Protocol, journal, checkpoint-thread and pace tests use exact hand-computed values and cover the boundaries. No finding.
- F1 to F4 have no test that shows the frame is free of the I/O. The redesign makes that testable: a job is handed off, and the frame's systems touch no `store` file.

##### Dropped after checking

These were candidates that did not hold up:
- `BotDriver`'s `remove_non_send` / `insert_non_send` each tick: the driver is `!Send` (Rhai), and Bevy has no scope API for non-send resources. This is the established workaround.
- `BotNames::new` each tick: 7 typed lookups, about 100 ns.
- `Pace` storing whole hertz: rounding down is documented, and it sits inside the ±1/8 band of `ServerLoad`.
- `Journal::flush` copying frames once more: one memcpy of bytes it writes anyway.
- `Keypair` being `Copy`: a secp256k1 limit. `Signer` erases its key on drop and on `renew`.

#### 3 Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `host/src/console/match_console/mod.rs:39` | `Mutex<ConsoleQueues>` | **Replace** (F5) | A plain field. `answer` takes `&mut World` and works inside `world.resource_scope::<MatchConsole>` |
| `host/src/console/match_console/mod.rs:37` | `Option<Arc<Pace>>` | Keep | Shared by two apps on two threads (local server and client), read as atomics |
| `host/src/console/match_console/mod.rs:38`, `console_stdio.rs:34,57-59,131` | `Arc<LogSeen>` | Keep | Written by the tap on every logging thread, read by the frame |
| `host/src/console/log_seen/mod.rs:14` | `Mutex<Seen>` | Keep | Many logging threads write. Lock order: queues, then seen; becomes seen alone after F5 |
| `host/src/console/console_stdio.rs:32` | `Mutex<Receiver<Vec<u8>>>` | Keep | Makes a `!Sync` receiver a Resource; read only through `get_mut`, so never locked |
| `host/src/client/session_signer.rs:9` | `Mutex<Option<Signer>>` | Keep | A take-once out of `Plugin::build(&self)`, which Bevy fixes as `&self` |
| `host/src/client/receipt_writer.rs:37`, `sim_client_world.rs:14,18` | `Arc<ClientDir>` | Keep | Immutable, shared by the frame and the receipt worker |
| `host/src/client/join_state/mod.rs:98,753` | `Arc<Signer>` | Keep | One key owner, shared with the session and the link (08-sessions); the key itself stays unique |
| `host/src/client/join_state/mod.rs:102,746,764` | `Arc<ModePackages>` | Keep | Immutable packages shared by the client's apps |
| `host/src/server/server_setup.rs:12`, `session_dir/mod.rs:82,426,523` | `Arc<Signer>` | Keep | Same as above, on the server: shared by the session and the listing |
| `host/src/server/server_bots/mod.rs:21,91` | `Arc<Books>` | Keep | Immutable books, shared with the match's load |
| `host/src/unix_clock.rs:9,35` | `Arc<AtomicU64>` (`Manual`, internals) | Keep | A test clock shared with the test's thread |
| `runner/src/session/mod.rs:76,84,94,383`, `session_source.rs:19,28` | `Arc<Signer>` | Keep | As above |
| `bots/src/loaded.rs:51` | `ActionName(Arc<[ActionId]>)` | **Replace** (F7) | `ActionName(ActionsNamed)`, a `Copy` range into the book's by-name index |
| `bots/src/thinking_bot/mod.rs:30` | `Arc<[(DeclaredName, ModeParam)]>` | Keep | Immutable, handed to each script call without a copy |
| `bots/src/thinking_bot/mod.rs:32` | `Option<Arc<DataTree>>` | Keep | Immutable, shared with the script engine |
| `relays/src/relay_reader.rs:23,49,80,89` | `Arc<ReaderShared{WorkerLock, Condvar}>` | Keep | Up to 16 workers fill one store; condvar wake |
| `relays/src/relay_link/mod.rs:105-115` | `Arc<ClientConfig>`, `Arc<CryptoProvider>` | Keep the type, **change the lifetime** (F13) | One config per reader or writer, built at `start` and cloned into each link, so resumption works |
| `relays/src/test_relay/mod.rs:27,72-73` | `Arc<WorkerLock<RelayState>>` | Keep | Test relay shared by its serving thread and the test |

Nothing in these crates matches `Rc`, `RefCell`, `RwLock`, `OnceLock`, `LazyLock`, `static mut` or `thread_local!`. The grep, with the pattern above, filtered to the six crates and excluding tests, found `LogTap(Arc<OnceLock<…>>)` only in `crates/base/logging`, which is outside this part.

#### 4 Proposal

##### 4.1 Data structures

```rust
// host/src/server/report_thread.rs — the one worker for report files, beside CheckpointThread.
/// Writes reports off the frame: each job a published log copied or streamed into a report's
/// folder, at most `QUEUE` waiting; a job past it is refused and logged
/// (02-engine-core.md, Every thread is a job of one list).
#[derive(Resource, Debug)]
pub struct ReportThread {
    /// The exchange's spare is `None`: a sent job always holds its work.
    exchange: Exchange<Option<ReportWork>, ReportDone>,
    queued: VecDeque<ReportWork>, // at most QUEUE
}
impl ReportThread {
    /// Reports a player asks of one session wait behind the one on the thread: a few at most,
    /// as each is a player's chord; 8 bounds a burst of every player of a full session.
    pub(crate) const QUEUE: usize = 8;
}

#[derive(Debug)]
pub(crate) enum ReportWork {
    /// The live log so far, from the journal up to `bytes`.
    Journal {
        data: Arc<ServerDir>,          // immutable, shared with the frame like Arc<ClientDir>
        session: SessionId,
        shape: JournalShape,           // the prefix the report ends at: about 4 B per tick
        bytes: u64,
        revealed: Option<ServerSeed>,
        dir: ReportDir,
    },
    /// The published log a replay was opened from, copied as it is.
    Replayed { source: PathBuf, dir: ReportDir },
}

#[derive(Debug)]
pub(crate) struct ReportDone {
    pub dir: ReportDir,
    pub result: Result<(), ReportWriteError>,
}
```

Notes on `ReportThread`:
- `Reports` keeps only the asked and pending keys. `publish_reports` becomes a frame system that turns due reports into jobs and logs each `ReportDone`.
- The job type is `Option<ReportWork>` because `Exchange` recycles a `Default` spare; the worker takes the work with `expect("a sent job holds its work")`. Refused: a `#[default] Idle` variant of the work, a state no job is in that every match on it must answer.
- `PendingReplay` gains `source: PathBuf`, so `write_replayed` becomes a `Replayed` job with no encode at all.

```rust
// host/src/server/checkpoint_thread.rs — the snapshot read moves to the worker that writes snapshots.
pub(crate) enum CheckpointJob {
    // existing variants …
    ReadSave { segment: u32, fingerprint: SnapshotFingerprint },
}
pub(crate) enum CheckpointAnswer {
    // existing variants …
    SaveRead { segment: u32, snapshot: Result<Snapshot, SnapshotReadError> },
}
```

A load becomes two frames: the ask, then `load_save` at the frame its answer comes in. The match is already held still for a load, so no tick runs between them.

```rust
// host/src/console/console_stdio.rs
#[derive(Resource, Debug)]
pub struct ConsoleStdio {
    lines: Mutex<Receiver<Vec<u8>>>, // unchanged: !Sync receiver, get_mut only
    ended: bool,
    seen: Arc<LogSeen>,
    /// Standard output, a worker's stream: events dropped and counted when it is full;
    /// replies on its kept lane, at most LINES_MAX, as the reader admits no more
    /// requests than that, so no reply is ever dropped.
    out: StreamSender,          // of store::StreamWriter::standard_output(LINES_MAX)
    _reader: Worker,
}
// store/src/stream_writer: the stream gains a kept lane, which its one worker drains first.
impl StreamWriter {
    /// Standard output: a lossy byte buffer, and a lane of at most `kept_most` whole lines that
    /// no full buffer drops.
    pub fn standard_output(kept_most: usize) -> Self;
}
impl StreamSender {
    /// Serializes a line straight into the lossy buffer under its lock; dropped and counted
    /// when the buffer lacks room.
    pub fn put_with(&self, write: impl FnOnce(&mut Vec<u8>));
    /// Queues `line` on the kept lane; `KeptFull` when `kept_most` lines wait.
    pub fn put_kept(&self, line: Vec<u8>) -> Result<(), KeptFull>;
}

/// One event as it serializes, borrowing the record: no map, no owned strings.
#[derive(Serialize)]
pub(crate) struct ConsoleEventRef<'r> {
    level: EventLevel,
    target: &'r str,
    tick: Option<u64>,
    message: Option<&'r str>,
    #[serde(serialize_with = "fields_but_message_and_tick")]
    fields: &'r [(&'static str, LogValue)],
}
```

`StreamSender::put_with(|buf: &mut Vec<u8>| …)` serializes into the stream's own buffer under its lock, so an event costs no allocation once the buffer has grown. This needs `store` to gain `standard_output` beside `standard_error`, and `put_with`; both are outside the part (§6).

```rust
// host/src/console/match_console/mod.rs
#[derive(Resource, Debug)]
pub struct MatchConsole {
    seen: Arc<LogSeen>,
    queues: ConsoleQueues, // was Mutex<ConsoleQueues>
}
// The pace is read from the world's `SharedPace` (host/src/pace/shared_pace.rs, part 10) inside
// `answer`, which holds `&mut World`: `pace` leaves the console, so one world holds one handle.
impl MatchConsole {
    pub fn answer(world: &mut World, phase: SessionPhase, vitals: &dyn Fn(&VitalsAsk) -> VitalsTable) {
        world.resource_scope(|world, mut console: Mut<'_, Self>| { /* … reads world, writes console.queues */ });
    }
}
```

```rust
// bots
pub(crate) struct BotBuffers {
    given: Vec<ThinkOrder>,
    sent: Vec<ThinkInput>,
    orders: Vec<BotOrder>,        // new, kept
    inputs: Vec<ScriptedInput>,   // new, kept
    payload: Vec<u8>,
    body: Vec<u8>,
}

/// The actions of one slot name, as `ActionBook`'s by-name index holds them: a range into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActionName(ActionsNamed);   // ActionsNamed { start: u32, end: u32 }, Copy

// declarations: the book that owns markers gains its named lookup.
impl MarkerBook { pub fn named(&self, name: &str) -> Option<&MarkerSpec>; }
```

```rust
// relays
pub struct RelayWriter {
    relays: Vec<LatestWriter<NostrEvent, RelayFailure>>, // one worker per relay, at most MOST_RELAYS
}
pub(crate) struct RelayTls(Arc<ClientConfig>); // built once per reader and per writer, cloned into each link
```

```rust
// protocol: check order in ServerListing::from_event and Delegation::parse
//   kind → tag shape/lengths → id recomputed → signature
// nostr_event: hex32 parses lowercase only, into a [u8; 32], with no String.
```

```rust
// runner
pub struct CheckedTerms { visibility: Visibility, picks: HostPicks }   // private fields
impl CheckedTerms { pub fn visibility(&self) -> &Visibility; pub fn picks(&self) -> &HostPicks; }
pub struct OfferedTerms { terms: SessionTerms, checked: CheckedTerms } // built only by SessionRules::offer

// host
pub struct Pace { paused: AtomicBool, speed: AtomicU8 /* PaceSpeed::index() */, sustained_hz: AtomicU32 }
impl PaceSpeed {
    const fn index(self) -> u8;              // a match over the variants
    fn of_index(index: u8) -> Self;          // asserts
}
```

```rust
// host/src/client/chain_history/mod.rs   (changed)
/// The heads of the player's chain over its newest `most` inputs, the review's D4: where the chain
/// stood before them, and the head after each.
pub(crate) struct ChainHistory {
    first_seq: InputSeq,
    base: InputHash,
    heads: VecDeque<InputHash>,   // len ≤ most; capacity reserved once, at `of`
    most: NonZeroUsize,
}
impl ChainHistory {
    /// The window: `inputs.max_per_tick × hz × WINDOW_S`, from the joined session's rules.
    const WINDOW_S: u64 = 60;
    pub(crate) fn of(chain: &InputChain, inputs: &InputRules, rate: MatchRate) -> Self;
    /// Notes the next head; at `most`, the oldest becomes the base and `first_seq` moves on.
    pub(crate) fn push(&mut self, head: InputHash);
    /// The head after the chain's first `next_seq` inputs: `Forgotten` before the window,
    /// `Ahead` past what it holds.
    pub(crate) fn head_at(&self, next_seq: InputSeq) -> Result<InputHash, HeadAt>;
}
pub(crate) enum HeadAt { Forgotten, Ahead }            // host/src/error.rs
// Loss gains `Forgotten`: a rejoin whose server head is older than the window, which the client
// cannot check, ends the match for the player rather than take the head unchecked.
// ReceiptRefusal gains `Forgotten`: a receipt older than the window is refused and counted; the
// window has already let those heads go.
```

##### 4.2 Ownership graph (server side, after)

```
App (server)
├── Session ─ SessionRole::Server{ Arc<Signer>, Journal ─owns→ journal worker }
├── CheckpointThread ─owns→ Exchange<CheckpointJob, CheckpointAnswer> ─→ worker: snapshot write + read
├── ReportThread ─owns→ Exchange<Option<ReportWork>, ReportDone> ─→ worker: journal stream / file copy, fsync
│     └── Arc<ServerDir> (shared with the frame, immutable)
├── Reports (keys asked, keys pending)
├── SharedPace (host; the world's one Arc<Pace>)
├── MatchConsole { queues, Arc<LogSeen> }
├── ConsoleStdio ─owns→ StreamSender ─→ store StreamWriter(stdout: lossy buffer + kept lane ≤ LINES_MAX) worker; stdin reader Worker
└── BotDriver (NonSend) ─owns→ TickBots ─→ ThinkingBot{ Arc params, Arc DataTree, BotBuffers }
```

##### 4.3 Call graph (the changed paths)

```
Last:  Reports::due → ReportThread::send(ReportWork::Journal{…})   ⟶ worker: SessionDir::publish_into → DurableFile::write_with
       ReportThread::take → log ReportDone
replay: JournalCommand::Report → ReportThread::send(ReportWork::Replayed{source, dir}) ⟶ worker: copy, durable
load:  Checkpoints::load(ask) → CheckpointThread::send(ReadSave) ; next frame: SaveRead → world.load_save
log:   any thread → LogTap → ConsoleStdio tap → StreamSender::put_with(serialize ConsoleEventRef)  ⟶ stdout worker
frame: MatchConsole::answer(&mut World) → StreamSender::put_kept (never KeptFull: ≤ LINES_MAX requests; `expect`)
bots:  ThinkingBot::think → buffers.orders/inputs (cleared, refilled) → ActionsNamed from ActionBook
relays: RelayWriter::give → each relay's LatestWriter (parallel), RelayTls shared
```

##### 4.4 Module layout

- `host/src/server/report_thread.rs` (new): `ReportThread`, `ReportWork`, `ReportDone`. `session_dir/mod.rs` keeps `publish_into`, which the worker calls.
- `host/src/console/console_event_ref.rs` (new): `ConsoleEventRef`.
- `store/src/stream_writer/`: `standard_output`, `put_with`, `put_kept` and `KeptFull` (its `error.rs`).
- `relays/src/relay_tls.rs` (new): `RelayTls`.
- No new crates. No crate dependency changes, beyond `store` gaining an API.

##### 4.5 Decisions

- **D1: Report writes run on a worker of their own, not on `CheckpointThread`.**
  - Options:
    - (a) a new `ReportThread` (pick);
    - (b) add report jobs to `CheckpointThread`;
    - (c) keep them on the frame (refused by 02-engine-core).
  - Why (a):
    - Jobs of different lengths should not share a queue: a report can stream a whole session's journal, while checkpoints must keep pace with boundaries.
    - Exchange plus a bounded queue is already the pattern of `CheckpointThread` (`host/src/server/checkpoint_thread.rs`).
    - Bevy's own I/O follows the same rule: asset loading runs on `IoTaskPool` / `AsyncComputeTaskPool`, never the main schedule ([Bevy `AssetServer`](https://docs.rs/bevy/latest/bevy/asset/struct.AssetServer.html)).
- **D2: The console's stdout is a lossy worker stream for events and a bounded, lossless lane for replies, both of one `store` stream.** One worker owns the descriptor and drains the kept lane first, so a reply is never interleaved inside an event line and no second writer of stdout exists; `store` gains the lane, as AGENTS.md Code says a proxy gains what its caller needs. Refused (the review's first pick): a `SyncSender<Reply>` beside the stream "drained by the same worker", which `store`'s worker cannot see.
  - Options:
    - (a) everything through one lossy stream: a lost reply hangs the driver;
    - (b) everything lossless: the frame waits on a full pipe, refused by the design;
    - (c) a split: events lossy, replies bounded by the request bound `LINES_MAX` (pick).
  - Precedent for (c): tracing-appender's `NonBlocking` writer is lossy by default and counts what it drops ([tracing-appender non_blocking](https://docs.rs/tracing-appender/latest/tracing_appender/non_blocking/index.html)); `store::StreamWriter` already does the same for stderr.
  - Requests are already limited to `LINES_MAX` in flight, so a reply queue of that size cannot overflow.
- **D3: Cheapest check first on every untrusted Nostr event.**
  - Order: kind and tags (byte compares), then the id (SHA-256), then the BIP-340 verify.
  - NIP-01 does not fix an order. The project's own packet path does (08-sessions); relay implementations such as strfry check event shape before the signature ([strfry](https://github.com/hoytech/strfry)).
- **D4: The chain history is a window of its newest heads** (the user's, taken at review). The client keeps the heads of its newest `inputs.max_per_tick × hz × 60 s` inputs (4 × 30 × 60 = 7,200, 230 KB at the 3v3's terms), a ring from the terms it already holds; a receipt still forgets what it confirms. A rejoin whose server head falls before the window ends as `Loss::Forgotten`, as the client cannot check it: a live server's head on rejoin trails the client's by its inputs in flight, inside the window, so only a server restarted from a journal a minute behind meets it. TCP's send window bounds what a sender keeps unacknowledged the same way ([RFC 9293, 3.8.6](https://www.rfc-editor.org/rfc/rfc9293#section-3.8.6)). Refused:
  - (c) the review's pick, a join-answer field saying whether the server gives receipts, no history for one that gives none and a cap for one that does: a protocol bump, and a no-receipt server's rejoins lose their check entirely;
  - (b) dropping the whole history at a cap, which silently loses the check in a long match;
  - (a) counting the server lost at a cap, under which every long match on a server with no data directory ends in a disconnect.
- **D5: Relay writes are parallel, one worker per relay, capped like the reader.**
  - rust-nostr's `RelayPool` sends to each relay on its own task ([rust-nostr pool](https://github.com/rust-nostr/nostr/tree/master/crates/nostr-relay-pool)).
  - `LatestWriter` per relay keeps the newest-wins behaviour for each.
  - Name resolution moves inside each worker, so an unbounded getaddrinfo stalls one relay only.
- **D6: One TLS config per reader and per writer.**
  - rustls keeps the resumption store in `ClientConfig`, and its docs expect the config to be shared ([rustls ClientConfig](https://docs.rs/rustls/latest/rustls/client/struct.ClientConfig.html)).
- **D7: `ActionName` becomes a range into the book's by-name index, not an `Arc`.**
  - The book is immutable for the match, so a `Copy` range is the canonical handle (index over shared pointer).

#### 5 Plan

Batches go in order. Each ends with `cargo xtask gate`.

**B1: Reports off the frame (F1, F2).**
- [ ] `host/src/server/report_thread.rs`: `ReportThread` over `threads::Exchange<Option<ReportWork>, ReportDone>` started with `EXIT_WAIT`, with a queue of at most `QUEUE` = 8; a job past it is refused and logged. After P01-B1, whose bounded close it relies on.
- [ ] `SessionDir::publish_reports` hands `ReportWork::Journal` jobs and logs `ReportDone`. `publish_into` is unchanged and runs on the worker.
- [ ] `PendingReplay` gains `source`. `Reports::write_replayed` becomes a `ReportWork::Replayed` copy, with no `SessionLog::encode`.
- [ ] Tests: a report asked at tick t is written byte-identical to the existing expectation; the frame system calls no `store` write (a fake `ServerDir` that panics on the frame thread); a full queue refuses with its count.

**B2: The snapshot read at a load moves to `CheckpointThread` (F3).**
- [ ] `CheckpointJob::ReadSave` and `CheckpointAnswer::SaveRead`; `Checkpoints::load` becomes ask, then finish.
- [ ] Test: a load answered one frame later restores the same state hash as today's in-frame load. The unreadable and fingerprint cases still fault.

**B3: The console's output becomes a worker stream (F4, F5).** This needs `store` to gain `StreamWriter::standard_output` and `StreamSender::put_with`, outside the part.
- [ ] `store`'s `StreamWriter::standard_output(kept_most)`, `StreamSender::put_with` and `put_kept`, with tests: a full buffer drops and counts a `put_with` and still takes `kept_most` kept lines; the worker writes kept lines before buffered bytes.
- [ ] `ConsoleEventRef`. The tap serializes straight into the stream's buffer through `put_with`; replies go through `put_kept`.
- [ ] `MatchConsole`: drop the `Mutex` and the `pace` field; `answer(&mut World, …)` through `resource_scope`, reading `SharedPace` (after P10-B3, which moves `SharedPace` into `host`).
- [ ] Tests: a stdout that never drains loses events, which are counted; the tick thread never waits; replies are all delivered. Event JSON is byte-identical to today's for a fixed record.

**B4: Bots keep their buffers and resolve slots to handles (F6, F7, F8).**
- [ ] `BotBuffers.orders` and `.inputs`, cleared and refilled.
- [ ] `ActionsNamed` range on `ActionBook`; `ActionName` becomes `Copy`.
- [ ] The marker book gains `named`; `point` and `region` use it.
- [ ] Test: a think that gives a slot order and a point order yields the same inputs as before (an existing golden). An allocation counter over a think shows zero new allocations after the first.

**B5: Untrusted Nostr input and relay I/O (F10, F11, F12, F13, F16).**
- [ ] `from_event` and `parse` check in the order of D3. `hex32` takes lowercase only, with no allocation.
- [ ] `RelayWriter`: one `LatestWriter` per relay, capped at `RelayReader::MOST_RELAYS`, which becomes a shared const.
- [ ] `RelayTls` built once per reader and per writer. `wait_reads` sets the timeout only when it changes. `fill` keeps the buffer's length and reads into the spare capacity.
- [ ] Relays tests: `eventually` is replaced by `threads::Spin::until(what, …)`.
- [ ] Tests:
  - A wrong-kind event with a bad signature is refused as wrong kind; today the bad signature is reported.
  - Uppercase hex is refused.
  - With one dead relay (a listener that accepts and never answers), a listing reaches the live relay within one `WAIT`.

**B6: The chain history's bound (F9).**
Files: `host/src/client/chain_history/{mod.rs, tests.rs}`, `host/src/client/join_state/{mod.rs, tests.rs}`, `host/src/error.rs`, `docs/design/08-sessions.md` (the window, beside A receipt names only what a crash cannot lose).
- [ ] `chain_history/mod.rs:13,33` — no bound — `most` from the terms and the rate, `push` dropping the oldest into `base` at `most`, `head_at -> Result<InputHash, HeadAt>`.
- [ ] `join_state/mod.rs:456-458` — a head before the window → `Loss::Forgotten`; a mismatch stays `Loss::Rewritten`. `join_state/mod.rs:616` — `ReceiptRefusal::Forgotten` for a receipt before the window, `OtherHead` for a mismatch.
- [ ] Tests, at `most = 4`: pushes of heads h1..h6 leave `first_seq` 2, `base` h2 and `head_at` of seq 2..=6 giving h2..h6; `head_at(1)` is `Forgotten`, `head_at(7)` `Ahead`; a rejoin with the server at seq 1 ends `Forgotten`, one at seq 5 with h5 resumes and cuts one input; a receipt of seq 0 is refused `Forgotten`.

**B7: Types (F14, F15).**
- [ ] `CheckedTerms` and `OfferedTerms` get private fields and getters; `OfferedTerms` is built only by `SessionRules::offer`.
- [ ] `PaceSpeed::index` and `of_index`, with no `as`.
- [ ] Extend `pace` tests: every `PaceSpeed` round-trips through `Pace`.

#### 6 Seen outside the part

- `crates/network/net/src/sim_server/server_session/replay_match.rs:145`: the frame-side caller of F2. It moves with B1.
- `crates/network/net/src/sim_server/receipts.rs:46-58`: receipts are given only with a journal, which a server with no data directory lacks; D4 bounds the client's history either way.
- `crates/base/store/src/stream_writer/`: has `standard_error` but no `standard_output`, and no `put_with` for zero-allocation serialization. B3 needs both (the proxy gains what a caller needs, per AGENTS.md Code).
- `crates/base/logging/src/log_tap/mod.rs:11-13`: by design the tap runs its taker on the logging thread. Nothing in its contract tells the taker not to block. Its only taker (F4) blocks.
- `crates/session/{client-files,package,package-disk,package-format}`: these appeared in the first shared-ownership grep and were not reviewed here.

### Part 09 — packages, client files and the small apps

Scope: `source/crates/session/{client-files,package,package-disk,package-format}`, `source/crates/apps/{mcp,verifier,server}` (~31k lines). Read whole: every crate root, `package-format` (all), `package-disk` (all but tests), `package` (all but tests and the small `files/*` schemas, sampled), `mcp` (all production modules), `verifier` (all `src`), `server` (all `src`, `tests/stop.rs`). `client-files` sampled: root, `client_file`, `error`, `client_units`, `keys_file`, `effects_file`, `texture_levels`, `ktx2_image`, `texture_format`, `wreck_ground`, `death_motion`, `model_sink`, `colors_file`, `client_path`, plus greps of every `Deserialize` impl, `holds()`, `expect`/`unwrap`/`as` cast. No cargo run (brief), so no test timings.

#### 1. Summary

The part is in good health. Untrusted parsing is careful: the index decode is one encoding, bounded (`MAX_LEN`, `MAX_FILE_LEN`), refuses case clashes and file/dir clashes. Every read checks its row's size before it allocates and checks SHA-256 after. KTX2 reserves only for blocks the file actually holds. No module cycle in any of the seven crates, no `unsafe`, and no `expect` on package data that I could reach. Packages carry no signature: identity is the fingerprint, checked at `ModeRead::find`. Signing belongs to the planned author announcement (05-protocol-spec.md), so the part has no signature-verification code to judge. Root causes of what remains:
1. **The load drops its preloaded bytes mid-load.** A later read of a file it already held goes back to disk. On top of that, two package read APIs each decode TOML their own way.
2. **`client-files` checks rules at the boundary three ways** (`serde(try_from)`, hand-written `Deserialize`, a parent calling `holds()`). It encodes "none" as zero sentinels, and leaves some ranged fields unchecked, so consumers guard them every frame.
3. **Single-owner values held through `Arc` or stored twice:** `load_books`, `PackageText.language`, `PackageWriter.written`.
4. **Small edge drift:** one file outside the `client-files` remit (`SettingsFile`), a test-only `pub` API, the MCP handle lifetime differing from its design, and a unit-less time.

#### 2. Findings

##### RC1 — the load reads a file twice; two read APIs

- **F1** `session/package/src/mode_packages/mode_base.rs:90`, `:134`, `:171`; `session/package/src/package.rs:117` — Resources/I-O, design breach.
  - `Package::read(files, …)` consumes the mode's `PackageFiles` and keeps only the reader (`package.rs:117`). Then `ModeBase::bot_data` reads each bot's data file through `mode.files.read_data(path)`, i.e. `PackageReader`, which opens, reads and SHA-256s it from disk again.
  - Bot data lives under `data/` (`packages/test/engine/modes/skirmish/data/mode.toml:137` → `data/skirmish_ai.toml`), which `PackageFiles::read_indexed` already read into memory and checked.
  - Cost: one extra open, read and hash per distinct bot data file per mode load. The client's `read_again` vital counts 1 on every skirmish load.
  - Breaks 02-engine-core.md, "A package reader counts its reads, and a read again" ("what was read once is to stay in memory").
  - The code is wrong here, not the design.
  - **CONFIRMED** by reading the path: preload at `package_files.rs:58-63`, drop at `package.rs:117`, re-read at `mode_base.rs:171` → `package_reader.rs:128`, flag swap at `:153`.
- **F2** `session/package-format/src/package_files.rs:97-121` and `package_reader.rs:138-151` — Reuse/API symmetry.
  - The UTF-8 check, the TOML parse and the mapping to `ContentError::{NotText, Data}` are written twice.
  - `files_under` has one name and two domains: the preloaded files only (`package_files.rs:92`) versus every row of the index (`package_reader.rs:119`). For a directory outside `READ_DIRS`, the first silently gives nothing.
- **F3** `session/package/src/package_text.rs:13`, `:23`; `texts.rs:73` — Data.
  - `PackageText.language` is a copy of `Package.header.language`, and `PackageBundles.own` is a third copy. Three sources for one fact.
  - `own()` looks the own file up by key on every `gives` call (`package_text.rs:52-58`), although the read already knows it.

##### RC2 — shared ownership with a single owner

- **F4** `session/package/src/mode_packages/mod.rs:41`, `:121`, `:244` — Shared ownership.
  - `load_books: Arc<Books>`, and the accessor returns `&Arc<Books>`.
  - Every production caller only borrows: `apps/client/src/lib.rs:154`, `session/host/src/server/server_bots/mod.rs:67`, `session/host/src/server/bot_driver.rs:228`, `test/net-harness/src/in_process_match/mod.rs:599`.
  - The one `Arc::clone` is a test, `session/bots/src/bot_script/tests.rs:32`. No second owner exists.

##### RC3 — `client-files`: three routes to a checked file, and holes

- **F5** — Reuse / one way to do each thing / Idiom. A value with rules is checked three ways:
  - (a) `#[serde(try_from = "…Fields")]`: `sway_look.rs:13`, `map_weather.rs:21`, `radius_decal.rs:15`.
  - (b) A hand-written `impl Deserialize` that reads `*Fields` and calls `new`: `colors_file.rs:83`, `client_units/mod.rs:127`, `effects_file/mod.rs:251`. There are 44 hand impls in the crate, at least 8 of exactly this shape.
  - (c) A struct with `pub` fields and a `holds()` predicate that only its parent calls: 16 types, e.g. `wreck_ground.rs:28`, called at `effects_file/mod.rs:151-165`; `particle_system.rs:120`; `sound_event.rs:130`.
  - Route (c) lets an invalid value be built and passed (the importer builds these by field). Its check sits away from the type, and its refusal names only the parent's case (`EffectsError::Wrecks`).
- **F6** — Types (illegal states representable; the boundary does not check):
  - `death_motion.rs:22-26`: `Collapse.every`, `shudder` and `delay: [Num; 2]` are unchecked. The client guards them every frame (`apps/client/src/view/dying/mod.rs:108`, `every > 0.0 && shudder > 0.0`).
  - `model_sink.rs:10-13`: `delay` order and `rate` sign are unchecked.
  - `SelfSpin.every` is guarded by the client at `apps/client/src/view/effects/fall_run/mod.rs:317` (`every <= 0.0`).
  - "No shudder or spin" is spelled as `0` or a negative value instead of `Option`.
- **F7** `wreck_ground.rs:8`, `:19`, `:38`; `tread_dust.rs:17`, `:27`, `:43`; `track_marks.rs:7`, `:20`, `:41`; `shake_carry.rs:6`, `:17`, `:37` — Types / one way.
  - Each has a derived `Default` and a `NONE` const (two routes to the all-zero value), plus an `is_none()` sentinel test.
  - In the same file, `scorches` is an `Option<ScorchMarks>` (`effects_file/mod.rs:44` versus `:34-40`). Absence is spelled two ways in one struct.
- **F8** `colors_file.rs:130-151` (and its siblings) — Tests.
  - Refusals are asserted by serde's message text (`refusal("teams = []") == "it gives no team's color"`), alongside a second assertion on `new`. These test a string through serde rather than the contract.
- **F9** `keys_file/mod.rs:206-210` (`Press.drag` px, `click`/`double` s); `effects_file/mod.rs` `step` (seconds, getter doc "The seconds each step lasts"); `wreck_ground.rs:10-15` (`gravity` m/s², `rest` m/s); `model_sink.rs:11-12` (`delay` s, `rate` m/s) — Types.
  - Quantities carry their unit only in doc text, never in the name. These names are also the TOML keys the import writes.
- **F10** `session/client-files/src/settings_file/mod.rs:1`; `error.rs:6`; `Cargo.toml` (`campfire-protocol`) — Dependencies, design mismatch.
  - `SettingsFile` (player name, relays) is a file of the player's data directory. Only the client reads or writes it; there is no use in `apps/import`.
  - It is the one reason `client-files` depends on `campfire-protocol`, which every import build then compiles.
  - The crate doc (`lib.rs:1-6`, "which only the import, that writes them, and the client … depend on") and the design table (02-engine-core.md:45, "The client's files of a package") both exclude it. The code is wrong here.
- **F11** `texture_levels/mod.rs:81`; `texture_format/mod.rs:79-80`, `:172`, `:177`; `terrain_file/mod.rs:140`, `:149`, `:212`; `water_surface.rs:50`; `hud_file/panel_grid.rs:84-87` — Idiom (low).
  - Lossless `u32 as usize` widenings where the rules ask for a named conversion (`usize::try_from`).

##### RC4 — `package-disk`: duplicate state and a test-only surface

- **F12** `session/package-disk/src/package_writer/mod.rs:30`, `:322` — Data.
  - `written: BTreeMap<PackagePath, ContentHash>` repeats the path→SHA-256 that `PackageWalk.rows` already holds as `FileRow`. Two maps of every path for the whole write.
- **F13** `session/package-disk/src/package_store.rs:46` — Visibility/Tests.
  - `PackageStore::holds` is `pub`, but only `package_dir/tests.rs:153-182` calls it.
  - The store's tests live in `package_dir/tests.rs:131` rather than beside `PackageStore`.
- **F14** `session/package-disk/src/tree_dir.rs:308-321` — Reuse (low).
  - It repeats `package_dir/mod.rs:106-116` (components → UTF-8 names → `PackagePath`).
  - It hashes a whole slice through the 64 KiB stream buffer (`walk.hash(bytes.as_slice())`) where `HashedFile::of` exists for that case.

##### RC5 — `package`: small

- **F15** `session/package/src/mode_packages/mode_read.rs:113` — Simplicity.
  - `has_bot` scans with `iter().any(…)` although `BotList::get` is a map lookup.
- **F16** `session/package/src/mode_packages/mod.rs:109-117` — Correctness, **PLAUSIBLE**.
  - `books(rate)` calls `.expect("the load built the books at the fastest rate")`. That rests on every module's book builder succeeding at every slower rate once it succeeded at the fastest.
  - No type holds this. One fixture test holds it (`test/test-packages/tests/mode_package/mod.rs:731`, the 3v3 only).
  - Every `MatchRate` conversion I found (`ticks` and `duration` round up, `cut` rounds down, overflow is `None` or `LIMIT`) is monotone, so I found no counterexample.
  - To confirm: build every test package and the Zero Hour rules package at the slowest and the default rate of their range, and audit each builder's rate-dependent refusal.

##### RC6 — `mcp`

- **F17** `apps/mcp/src/games.rs:152-169`, `:299-316` — design/code disagree, **CONFIRMED** by reading.
  - An exited game stays in `GameTable.games` until `game_stop`. Its handle outlives its exit, against 02-engine-core.md › Tools, "A handle names a game, and one game needs none" ("a handle that lives until its game exits").
  - It keeps one of `GameLimits::games` (16) slots, its thread and its 4,096-event ring.
  - With one live game beside an exited one, a call with no handle fails as `Several`.
  - The design's side is wrong: decision D6 below.

##### RC7 — `server`

- **F18** `apps/server/src/opening/mod.rs:53-57`, `:261-266` — Types (low).
  - `RestoreWindow.now: u64` is Unix seconds with no unit in its type or name, while `holds` takes a `SystemTime` and converts it to seconds. Two representations of one instant in one comparison.

Dropped after weighing, so not findings:
- The three copies of the index in `PackageReader`/`PackageStore`: an `Arc`, kept, see the table.
- `Manifest::read` parsing the manifest twice: intended, so a package of another API fails first.
- `KeysFile`'s 47 fields: the destructures in `chords()` make the compiler hold the list.
- `KeptSource` copying bytes per read: about 2 finds per import, once.
- `EventRing` clones and the `try_wait` per event: negligible.
- `Opening.seats`: a value computed once from immutable terms.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `package-format/src/package_reader.rs:25`, `package_files.rs:47`, `package-disk/src/package_store.rs:25` | `Arc<FileIndex>` | Kept: an immutable index of up to ~240k rows, shared by the store and each reader it hands out | — |
| `package-format/src/package_reader.rs:33-36` | `Box<[AtomicBool]>`, `SharedCounter`×3 | Kept: the reader is read from Bevy's IO pool through `Arc<PackageReader>` | — |
| `package/src/package.rs:25` | `Arc<PackageReader>` | Kept: Bevy's asset source needs a `'static` reader across IO threads (02-engine-core.md, Package assets through a package source) | — |
| `package/src/mode_packages/mod.rs:34`, `mode_read.rs:21` | `Arc<ModeBase>` | Kept: one parsed mode shared by `ModeRead` and each map's `ModePackages` (the import checks each map). A borrow would put a lifetime on a Bevy resource | — |
| `package/src/mode_packages/mod.rs:41` | `Arc<Books>` | **Replace** (F4) | `load_books: Books`, `fn load_books(&self) -> &Books` |
| `package/src/mode_packages/mod.rs:48` | `Option<Arc<DataTree>>` | Kept: cloned into each match's `MapData` (`capabilities/mode/src/lib.rs:522`), immutable | — |
| `package/src/mode_packages/mode_base.rs:51` | `Arc<DataTree>` per bot | Kept: one tree for every bot naming one file, handed to each thinking bot | — |
| `package/src/locale_file.rs:17`, `texts.rs:18` | `Arc<FluentResource>` | Kept: `FluentBundle<Arc<FluentResource>>` (concurrent) shares the parsed resource with `PackageText` | — |
| `package-disk/src/package_writer/kept_source.rs:13` | `Arc<Kept>` | Kept: `Box<dyn PackageSource>` is `'static`; the import's finder (`apps/import/src/zero_hour/mod.rs:58`) hands a source per find while `WrittenPackage` keeps the bytes | — |
| `package-disk/src/tree_dir.rs:20` | `Arc<BTreeMap<PathBuf, Vec<u8>>>` | Kept (internals only): places joined from one tree share it | — |
| `apps/mcp/src/main.rs:67`, `games.rs:35` | `Arc<Games>` + `Mutex<GameTable>` | Kept: call threads and the reader thread reach one table | — |
| `apps/mcp/src/game_client/mod.rs:24` | `Arc<GameLink>` | Kept: the count is the rule ("the last client releases the game"); the table and each call thread hold clients | — |
| `apps/mcp/src/mcp_server/mod.rs:36`, `message_writer.rs:17` | `Arc<MessageWriter>` + `Mutex` | Kept: the reader and the call threads write whole lines | — |
| `apps/mcp/src/mcp_server/mod.rs:46`, `call_cancel.rs:12` | `Arc<CallCancel>` + `Mutex` | Kept: the reader fires and the call thread holds | — |
| `apps/mcp/src/child_input.rs:13`, `:21` | `Arc<InputQueue>` (`WorkerLock` + `Condvar`) | Kept: a byte bound and drop-on-close, which `sync_channel`'s per-message bound does not give | — |
| `apps/server/src/main.rs:113` | `Arc<KeyFile>` | Kept: one copy of a secret key shared by socket, session and lister (the `net` API); a copy would duplicate the secret | — |
| `apps/server/src/opening/mod.rs:71`, `:244` | `Arc<ModePackages>` | Kept: the `net` API shares it with the sim and bot threads | — |
| `apps/server/src/main.rs:56`, `apps/verifier/src/main.rs:45` | `static ALLOCATOR` | Kept: the global allocator is forced to be a static | — |

#### 4. Proposal

##### Root causes removed
RC1, RC2, RC3, RC4 and RC5 by the changes below. RC6 by a design edit. RC7 by a type change.

##### Data structures

```rust
// session/package-format/src/package_files.rs
pub struct PackageFiles { files: BTreeMap<PackagePath, Vec<u8>>, reader: PackageReader }   // unchanged fields
impl PackageFiles {
    /// From memory when the load read it, else read now through the reader: one entry for both.
    pub fn read_data<T: DeserializeOwned>(&self, path: &PackagePath) -> Result<T, ContentError>;
    pub fn read_text(&self, path: &PackagePath) -> Result<&str, ContentError>;            // preloaded only, as now
    pub fn loaded_under<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a PackagePath>; // renamed from files_under
    pub fn into_reader(self) -> PackageReader;
}
// session/package-format/src/package_reader.rs
impl PackageReader {
    pub fn read_data<T: DeserializeOwned>(&self, path: &PackagePath) -> Result<T, ContentError>; // reads now
}
pub(crate) fn decode_toml<T: DeserializeOwned>(path: &PackagePath, bytes: &[u8]) -> Result<T, ContentError>;
pub(crate) fn decode_text<'a>(path: &PackagePath, bytes: &'a [u8]) -> Result<&'a str, ContentError>;
```
- Invariant: `PackageFiles::read_data` serves a preloaded path from memory and touches no source. Enforced by the `files` lookup first, and tested by `reads().again == 0` after a load.

```rust
// session/package/src/package.rs
pub struct Package { pub header: PackageHeader, pub scripts: Vec<Script>, pub text: PackageText, pub files: Arc<PackageReader> }
/// What a load parsed of a package's files, before the files give up their bytes.
pub(crate) struct PackageParts { scripts: Vec<Script>, text: PackageText }
impl PackageParts {
    pub(crate) fn read(files: &PackageFiles, header: &PackageHeader, host: &ScriptHost, api: &ScriptApi)
        -> Result<Self, LoadError>;
}
impl Package {
    pub(crate) fn new(header: PackageHeader, parts: PackageParts, files: PackageFiles) -> Self; // files.into_reader() here only
}
```
- Invariant: a `Package` exists only once its loader has finished every read of `files`. Enforced because `new` takes `PackageFiles` by value and is the only call to `into_reader`.

```rust
// session/package/src/package_text.rs
pub struct PackageText {
    pub(crate) own: Option<LocaleFile>,                         // locale/<header.language>.ftl
    pub(crate) translations: BTreeMap<Language, LocaleFile>,    // every other language
}
impl PackageText {
    pub(crate) fn read(files: &PackageFiles, own: &Language) -> Result<Self, LoadProblem>;
    pub(crate) fn gives(&self, id: &str) -> bool;
}
```
- Invariant: the own language is the header's alone. Enforced by `PackageText` holding no language. `Texts::new` takes `own` from `package.header.language`.

```rust
// session/package/src/mode_packages/mod.rs
pub struct ModePackages { /* … */ load_books: Books, /* … */ }
pub const fn load_books(&self) -> &Books;
```

```rust
// session/client-files: one route per checked value (every file and part type that has a rule)
#[derive(Serialize, Deserialize)]
#[serde(try_from = "WreckGroundFields", into = "WreckGroundFields")]
pub struct WreckGround { gravity_mps2: f32, stiffness: f32, friction: f32, rest_mps: f32 }
#[derive(Serialize, Deserialize)] #[serde(deny_unknown_fields)]
pub struct WreckGroundFields { pub gravity_mps2: f32, pub stiffness: f32, pub friction: f32, pub rest_mps: f32 }
impl TryFrom<WreckGroundFields> for WreckGround { type Error = WreckGroundError; }  // error.rs, one enum per type with a case per rule
// getters, no `NONE`, no `Default`, no `holds`, no `is_none`

pub struct EffectsFields {
    pub step_s: f32,
    pub wrecks: Option<WreckGround>, pub treads: Option<TreadDust>,
    pub tracks: Option<TrackMarks>, pub shakes: Option<ShakeCarry>, pub scorches: Option<ScorchMarks>,
    /* … */
}

// death_motion.rs
pub struct Collapse { delay_s: SpanS, gravity_mps2: Num, shudder: Option<Shudder> }
pub struct Shudder { every_s: Num /* > 0 */, distance_m: Num /* > 0 */ }
// model_sink.rs
pub struct ModelSink { delay_s: SpanS, rate_mps: Num /* >= 0 */ }
/// A span of time drawn between its two ends, least first: client-files/src/span_s.rs
pub struct SpanS { least: Num, most: Num }   // try_from [Num; 2]: least <= most, least >= 0
```
- Invariants: a value of any of these types satisfies its rules, enforced by `TryFrom` being the only way in (private fields). Absence is `Option` only.
- Keys change: `step` → `step_s`, `gravity` → `gravity_mps2`, `rest` → `rest_mps`, `delay` → `delay_s`, `rate` → `rate_mps`, `Press.drag` → `drag_px`, `click` → `click_s`, `double` → `double_s`.

```rust
// apps/client/src/player_settings/settings_file.rs   (moved from client-files)
pub(crate) struct SettingsFile { /* unchanged */ }
impl ClientFile for SettingsFile { const FORMAT: ClientFormat = ClientFormat::Toml; }
// apps/client/src/player_settings/error.rs: SettingsFileError (moved)
```
- `client-files` keeps `PlayerSetting`, which `OptionsMenu` also names. `campfire-protocol` leaves its `[dependencies]`.

```rust
// session/package-disk/src/package_writer/mod.rs
pub struct PackageWriter { root: PathBuf, rows: PackageWalk, dirs: BTreeSet<PathBuf>,
                           kept: BTreeMap<ContentHash, Vec<u8>>, hashes: BTreeSet<ContentHash> } // `written` gone
// session/package-disk/src/package_writer/kept_source.rs
struct Kept { index_bytes: Vec<u8>, index: FileIndex, files: BTreeMap<ContentHash, Vec<u8>> }
// session/package-format/src/file_index/mod.rs
impl FileIndex { pub fn sha256(&self, path: &PackagePath) -> Option<ContentHash>; }  // a row's hash by path
```

```rust
// apps/server/src/opening/mod.rs
pub(crate) struct RestoreWindow { pub(crate) length: Duration, pub(crate) now: SystemTime }
```

Unchanged: `FileIndex` (but for `sha256`), `PackageReader`, `PackageSource`, `PackagePlace`, `PackageStore` (but for `holds`), `ModeBase` fields, `LoadCheck`, all `mcp` types, `Opening`.

##### Ownership graph (changed parts)

```
ModeRead::at / ModeRead::found                      ownership during the load
└─ owns ModeBase (then Arc<ModeBase>, kept)
   ├─ owns Package (mode)
   │  ├─ owns Vec<Script>, PackageText { own: Option<LocaleFile>, translations }
   │  └─ shared Arc<PackageReader>     ← made only in Package::new, from the PackageFiles moved in
   ├─ owns BTreeMap<DeclaredName, Arc<DataTree>> bot_data   (from PackageFiles' memory)
   └─ owns Vec<Dependent> → each owns Package as above

ModePackages
├─ shared Arc<ModeBase>                  (kept)
├─ owns Books                            (was Arc<Books>)
└─ owns Option<Arc<DataTree>> map_data   (kept)

PackageWriter
├─ owns PackageWalk (the one path → FileRow map)
└─ owns kept: BTreeMap<ContentHash, Vec<u8>>
   └─ finish → WrittenPackage { source: KeptSource(Arc<Kept { index: FileIndex, files }>) }
```

##### Call graph (changed entries)

```
ModeBase::read(files: PackageFiles, manifest, deps) -> Result<ModeBase, LoadError>     package/mode_packages/mode_base.rs
├─ PackageFiles::read_data::<TomlTable>(data/mode.toml)        [memory]
├─ PackageFiles::read_data::<UnitsFile>(data/units.toml)       [memory]
├─ PackageParts::read(&files, &header, &host, &api) -> Result<PackageParts, LoadError>   package/package.rs
│  ├─ PackageFiles::loaded_under("scripts") → read_text → ScriptFacts::read
│  └─ PackageText::read(&files, &header.language) -> Result<PackageText, LoadProblem>
├─ Dependent::open … OpenedDependent::read → PackageParts::read + Package::new (as above)
├─ lay_data, ModeFile, holder, …                              (unchanged)
├─ ModeBase::bot_data(&files, &bots) -> Result<BTreeMap<_, Arc<DataTree>>, LoadProblem>
│  └─ PackageFiles::read_data::<DataTree>(path)               [memory; reader only for a path outside data/]
└─ Package::new(header, parts, files)                         → files.into_reader()   (last use of files)

PackageFiles::read_data<T>(&self, &PackagePath) -> Result<T, ContentError>          package-format/package_files.rs
├─ self.files.get(path) → decode_toml(path, bytes)            [no I/O]
└─ else PackageReader::read_data(path)                         [I/O: source.read; SHA-256]
      └─ decode_toml(path, &bytes)

ClientFile::decode(&[u8]) -> Result<T, ClientFileError>                               client-files/client_file.rs
└─ Toml::parse::<T>  → serde try_from → TryFrom<TFields>::try_from -> Result<T, TError>  (message to serde)

PackageWriter::finish(self) -> Result<WrittenPackage, WriteError>                     package-disk/package_writer
├─ PackageWalk::finish -> Result<EncodedIndex, ContentError>
├─ DurableFile::write(index)                                  [I/O, fallible: DurableError]
└─ KeptSource::new(encoded.bytes, encoded.index, self.kept)
KeptSource::read(&PackagePath, size) → Kept.index.sha256(path) → Kept.files[sha]   [copy]
```

##### Module layout (changed)

- `package-format/src/package_files.rs`: `PackageFiles` (`read_data` falls back to the reader; `files_under` → `loaded_under`).
- `package-format/src/package_reader.rs`: `PackageReader`, `decode_toml`, `decode_text`.
- `package/src/package.rs`: `Package`, `PackageParts`, `Script`.
- `package/src/package_text.rs`: `PackageText` without `language`.
- `client-files/src/span_s.rs`: new, `SpanS`.
- `client-files/src/error.rs`: one error enum per checked type gains its cases. `SettingsFileError` leaves.
- `client-files/src/settings_file/` leaves for `apps/client/src/player_settings/settings_file.rs`.
- `package-disk/src/package_store.rs` becomes `package_store/{mod.rs, tests.rs}`, taking the store's tests from `package_dir/tests.rs:131-250`; `holds` is gated `#[cfg(test)]` there.
- No module cycle is added: `package_files → package_reader` already exists, `package_text` stays a leaf.

##### Decisions

- **The load reads each file once.**
  - Choice: a package keeps its preloaded bytes until its load has made every read, and `Package::new` alone turns them into the reader. 02-engine-core.md, "A package reader counts its reads, and a read again".
  - Refused: keeping `PackageFiles` inside `Package` for the session, which holds every data file's bytes after their parse for the life of the match.
  - Refused: a byte cache in `PackageReader`, a second copy with no bound.
- **One `read_data` per source of bytes, one decode.**
  - Choice: `PackageFiles::read_data` serves from memory or falls back to the reader. Both call one `decode_toml`.
  - Refused: two independent decoders (now), which can drift in their error mapping.
- **A checked client file comes in through `#[serde(try_from = "…Fields")]` alone.**
  - This is serde's container attribute for "deserialize a proxy, then convert fallibly" ([serde container attributes](https://serde.rs/container-attrs.html)), and "parse, don't validate" ([Alexis King](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/)). `TryFrom` is the one way in, so no invalid value exists.
  - Refused: hand-written `impl Deserialize` (44 of them, the same 5 lines each, a second route).
  - Refused: a `holds()` predicate on `pub` fields, which lets the importer build an invalid value and checks it away from its type.
  - Refused: carrying each typed refusal out through `ClientFileError`. serde's `de::Error::custom` takes only `Display` ([serde `de::Error`](https://docs.rs/serde/latest/serde/de/trait.Error.html)), so it would need a two-phase decode per file, for a caller (the client) that only logs it.
  - Tests check `X::try_from(fields)` by variant, and one decode per file checks that the refusal reaches the read.
- **Absence is `Option`.**
  - Choice: the optional parts of `EffectsFile` and a collapse's shudder are `Option`, as `scorches` already is. A sentinel zero is an illegal state made representable ([Minsky, "make illegal states unrepresentable"](https://blog.janestreet.com/effective-ml-revisited/)).
  - Refused: `NONE` + `Default` + `is_none()`, three spellings of one absence, beside an `Option` in the same struct.
- **A time span is a checked pair.**
  - Choice: `SpanS` (least ≤ most, least ≥ 0) replaces the raw `[Num; 2]` delays, so the client's draw (`ViewDice::between`) never sees an inverted span.
  - This is my own reasoning, not researched: it is local and cheap to undo.
- **Units in the file keys.**
  - Choice: the fields and their TOML keys carry their unit (`step_s`, `rest_mps`, `drag_px`), per the workspace rule "a quantity carries its unit".
  - Cost: the importer's written bytes change, so Zero Hour's fingerprints and its check's golden move once, which the batch blesses. The format has no compatibility to keep (AGENTS: no backward compatibility).
- **`SettingsFile` belongs to the client.**
  - Choice: the crate's remit is "the client's files of a package" (02-engine-core.md:45), and only the client touches the player's settings. Moving it drops `campfire-protocol` from `client-files`, and with it from every import build.
  - Refused: widening the crate's remit in the design, which keeps a dependency the importer never uses.
- **Single-owner values are owned.**
  - Choice: `Books` by value in `ModePackages`, since no production caller clones the `Arc` (my reasoning; std's `Arc` exists for shared ownership, and none exists here).
  - Choice: `PackageWriter` derives the kept rows from its index instead of a second map.
- **D6 — an MCP handle lives until `game_stop`, and the design says so** (the user's, taken at review).
  - Choice: the code is right and the design wording is wrong. A game that exited keeps its entry, its thread and its event ring, so the next call on it answers `Exited` with the game's last errors, as "A game's end answers its calls" promises, and `game_events` still reads the log that shows why it ended. `game_stop` then frees the slot, as a Unix zombie keeps its exit until `wait` ([wait(2)](https://man7.org/linux/man-pages/man2/wait.2.html)).
  - Refused: dropping the entry at exit, which turns the next call into `UnknownHandle` and loses why the game ended.
  - Refused: reaping the entry to its exit status and last errors, which frees the thread and the ring but leaves `game_events` after a crash only those errors, and needs a lazy reap at each access of the table.
  - Refused: a back-reference from the game's thread to the table, a cycle.
  - The cost kept: a call with no handle fails `Several` while an exited game lingers, and the failure lists the handles.
- **A restore window compares instants.**
  - Choice: `RestoreWindow.now: SystemTime`, compared through `SystemTime::duration_since`, so both sides of the comparison have one type.
  - Refused: `now_unix_s: u64`, which keeps the conversion of `modified`.

#### 5. Plan

##### Batch 1 — the load reads each file once (package-format, package, and the callers of `load_books`)
Files: `package-format/src/{package_files.rs, package_reader.rs}`, `package/src/{package.rs, package_text.rs, texts.rs, dependent.rs, mode_packages/{mod.rs, mode_base.rs, mode_read.rs}, mode_packages/load_check.rs}`, `bots/src/bot_script/tests.rs`, `test/test-packages/tests/mode_package/mod.rs`.
- [ ] `package_files.rs:97-121`, `package_reader.rs:138-151`: two TOML/UTF-8 decoders → `decode_toml`/`decode_text`. `PackageFiles::read_data` falls back to the reader; `files_under` → `loaded_under`.
- [ ] `package.rs:87-119`: `Package::read` consumes `PackageFiles` → `PackageParts::read(&files, …)` + `Package::new(header, parts, files)`.
- [ ] `mode_base.rs:90`, `:134`, `:158-178`: bot data re-read from disk → `bot_data(&files, &bots)` before `Package::new`. `dependent.rs:142-178` follows the same split.
- [ ] Test: after `ModePackages::at` of `TestMode::Skirmish`, each package's `files.reads().again == 0`. It fails today with 1.
- [ ] `package_text.rs:13`, `:23`, `texts.rs:73`: duplicate language → `PackageText { own, translations }`; `Texts::new` takes own from the header.
- [ ] `mode_packages/mod.rs:41`, `:121`, `:244`: `Arc<Books>` → `Books`, `load_books(&self) -> &Books`. `bots/src/bot_script/tests.rs:32` holds the `ModePackages` instead.
- [ ] `mode_read.rs:113`: linear `has_bot` → `self.base.bots.get(name).is_some()`.
- [ ] F16: widen `the_books_build_at_every_rate_the_manifest_allows` (`test-packages/tests/mode_package/mod.rs:731`) to every test mode, each at its range's slowest, default and fastest rates.

##### Batch 2 — one route to a checked client file (client-files, import, client)
Files: every `client-files/src/*` type with a hand `Deserialize` or `holds()`, `client-files/src/error.rs`, the importer's writers that build them, the client consumers.
- [ ] `colors_file.rs:83`, `client_units/mod.rs:127`, `effects_file/mod.rs:251` and the other hand-written `Fields → new` impls → `#[serde(try_from = "…Fields")]` + `TryFrom`. No behaviour change.
- [ ] The 16 `holds()` types (`wreck_ground.rs:28`, `tread_dust.rs:35`, `:61`, `track_marks.rs:31`, `shake_carry.rs:26`, `particle_system.rs:120`, `sound_event.rs:130`, `:196`, `light_pulse.rs:19`, `scorch_marks.rs:32`, …) → private fields, `TryFrom<…Fields>` with a typed error. `EffectsFile::new` (`:151-165`) loses its part checks.
- [ ] `wreck_ground.rs`, `tread_dust.rs`, `track_marks.rs`, `shake_carry.rs`: `NONE` + `Default` + `is_none` → `Option<…>` in `EffectsFields`/`EffectsFile`.
- [ ] `death_motion.rs:22-26`, `model_sink.rs:10-13`: unchecked spans and periods → `SpanS`, `Option<Shudder>`. Remove the guards at `apps/client/src/view/dying/mod.rs:108` and `view/effects/fall_run/mod.rs:317` (the `SelfSpin` type gets the same treatment).
- [ ] `colors_file.rs:130-151` and siblings: refusal asserted by message → `X::try_from(fields)` by variant, plus one decode per file that refuses.

##### Batch 3 — units in the client files' keys (client-files, import, client; Zero Hour golden)
- [ ] `keys_file/mod.rs:206-210`, `effects_file` `step`, `wreck_ground.rs:10-15`, `model_sink.rs`: unit-less names → `*_s`, `*_px`, `*_mps`, `*_mps2`. Rewrite the test packages' `client/*.toml`, run the import, bless the Zero Hour check's golden.

##### Batch 4 — `SettingsFile` to the client (client-files, client)
- [ ] `client-files/src/settings_file/`, `error.rs:338-347`, `Cargo.toml`: the data-directory file in a package-files crate → `apps/client/src/player_settings/settings_file.rs` with its error. Drop `campfire-protocol` from `client-files`.

##### Batch 5 — package-disk tidy (package-format, package-disk)
- [ ] `package_writer/mod.rs:30`, `:322`: `written` duplicates the walk → `KeptSource` keeps the `FileIndex`; add `FileIndex::sha256(&self, &PackagePath)`.
- [ ] `package_store.rs:46`: test-only `pub fn holds` → `#[cfg(test)]` in `package_store/tests.rs`, which takes `a_store_finds_each_package_by_fingerprint` from `package_dir/tests.rs:131`.
- [ ] `tree_dir.rs:308-321`: duplicate path mapping and a stream hash of a slice → `PackageDir::package_path`'s shared helper and `HashedFile::of`.

##### Batch 6 — edges (server, docs)
- [ ] `apps/server/src/opening/mod.rs:53-57`, `:261-266`: `now: u64` → `now: SystemTime`; fix the test at `:279-293`.
- [ ] `docs/design/02-engine-core.md` › Tools, "A handle names a game, and one game needs none": change "lives until its game exits" to "lives until `game_stop`, so a call on an exited game names its end" (decision "an MCP handle lives until `game_stop`" above). `cargo rules`.

##### Batch 7 — low
- [ ] F11: `u32 as usize` at the listed lines → `usize::try_from(…).expect("a u32 fits usize")`, the workspace's spelling of this widening (`ChainHistory::next_seq` writes `u64::try_from(..).expect("a history fits u64")`); no helper is added for it.

#### 6. Seen outside the part

- `capabilities/core/names/src/playing_teams.rs:12`: zips `0..=u8::MAX` with the teams, so a team past the 256th drops silently. It relies on `ModeMap::team_names` running first.
- `apps/client/src/view/dying/mod.rs:108`, `apps/client/src/view/effects/fall_run/mod.rs:317`: each frame guards values the file format should refuse (taken by batch 2).
- `session/bots/src/bot_script/tests.rs:32`: the only `Arc::clone` of `load_books` (taken by batch 1).
- `apps/client/src/view/view_dice.rs:34`: `between(least, most)` takes an inverted span without a check (made unreachable by `SpanS`).

### Part 10 — network, upper layers

Scope: `source/crates/network/{net,net-prediction,net-replication,net-interpolation,net-frame-interpolation,net-sync,net-timeline,net-stepper,net-despawns}` (~51k lines, about half of it tests). Read whole: every crate root, `ConfirmedHistory`, `ConfirmedTickMap`, `HistoryDiffReceiver`, `DeferredEntityCommands`, `PreSpawned` and its receiver, `RollbackCheck`, `PredictionHistory`, `RollbackReplay`, `TickPeriodHistory`, `PredictionHold`, `RemoteTimeline`, `SyncController`, `LocalTimelineSync` and its plugin, `LinkEstimator`, `InterpolationTimeline` and its plugin, `interpolate`, `InterpolationHolders`, `Clock`, `Rollback`, `LocalTimeline`, `DespawnReplicated`, `ServerSendPlugin`, `Rooms`, `ToSenders`, and in `net` the server plugin, `LiveMatch`, `KindShows`, `DataFilters` (head), `ServerAppSetup`, `ServerLoad`, `LocalPace`, `PendingOrders`, `UdpLinks`. Sampled: correction, timeline switch, hierarchy send, the stepper, the tests. Replicon read at the workspace's pinned fork (`bevy_replicon` git `39ec0a2`).

#### 1. Summary

The upper stack is in good health: careful, well-documented, design-cited code, with bounded buffers, scratch reuse, no allocation in the per-frame paths I read, and decisions that follow established practice: GGPO's prediction barrier, Netcode for Entities' command slack, RFC 5905 step/slew, RFC 9002 ACK delay. Every `Cargo.toml` edge agrees with `11-net-stack/layering.md`, and no crate depends on a layer above its own. There is one real bug. The confirmed history stores a received value equal to the one before it as an unchanged anchor. Replicon applies a frame's mutations newest first, so an older update that arrives late moves that anchor onto the wrong value. Prediction then compares against the wrong value, and interpolation shows it. The other root causes are small:

- one fact fixed at install is checked every frame;
- one `Arc` is shared between several resources of one world;
- one hidden OS clock reads time in the session layer;
- a handful of breaches of the Rust code rules.

#### 2. Findings

##### A. One shape for two facts: the confirmed history stores a received value the same way as a proof of no change

- **A1** `crates/network/net-replication/src/confirmed_history/mod.rs:165-173` (`insert`), reached from `receive_whole` (`:262-283`), `record` (`:302`) and `write` (`:313`).
  - **Lens:** Correctness.
  - **Defect:** a received state equal to the state before its tick is stored as an anchor (`insert_anchor`). An anchor resolves to the newest explicit state before it, so a later out-of-order `insert` at an earlier tick moves the anchor onto that newer explicit value. The doc comment (`:24-26`) and the tests (`an_insert_out_of_order_before_an_unchanged_tick_changes_its_value`) intend this for anchors from `push_unchanged` and `add_unchanged`, which prove "no change at T". For a value the server actually sent at T, it is wrong.
  - **Why it happens:** prediction and interpolation register their markers with `need_history: true` (`net-prediction/src/prediction_marker_plugin/mod.rs:19-28`, `net-interpolation/src/interpolation_marker_plugin/mod.rs:19-26`). Replicon therefore writes older mutations into the history (`bevy_replicon/src/client.rs:990-1040`). It orders a receive pass's buffered mutations newest first (`BufferedMutations::insert`, `client.rs:1202-1207`), so T2 is applied before T1 even when both arrive in one frame.
  - **Trace:** the history holds `A@T0`. The server sends `B@T1` and `A@T2`. The client applies `A@T2` first: equal to `A@T0`, so it becomes an anchor. Then it applies `B@T1`, which is explicit. T2 now resolves to `B`, but the server's state at T2 was `A`.
  - **Effect:**
    - `RollbackCheck::scan_mismatches` compares the prediction against `B`, causing a spurious rollback or missing a real one.
    - `snap_to_confirmed` snaps a replay to `B`.
    - The interpolation shows `B` at T2 until the next update.
  - **Trigger:** any component whose value goes A→B→A across two sends, such as a toggle, a state enum or a cooldown flag.
  - **Verdict:** CONFIRMED by reading Replicon's apply order and the insert path. No test covers this order.
- **A2** Same file, `TickBuffer::insert` at `net-core/src/tick_buffer.rs:126-135` (replace at an equal tick).
  - **Lens:** Correctness.
  - **Defect:** several Replicon ticks can map to one `NetTick` (`confirmed_tick_map/mod.rs:79-80`; a paused server sends with no fixed step, `server_send_plugin/mod.rs:61-66`). Replicon applies the newest message first, so the older message's value lands last and replaces the newer one at that tick.
  - **Verdict:** PLAUSIBLE. It only matters if a component changes between two sends of one tick, for example a console edit on a paused local match. A stepper test confirms it: pause the server, change a predicted component twice across two sends, and read the client's confirmed history at that tick.

##### B. A fact fixed at install is checked on every frame

- **B1** `crates/network/net-prediction/src/rollback_check/mod.rs:171` and `:265`.
  - **Lens:** Structure (Direction: "a fact fixed at install or load is a fact of the schedule").
  - **Defect:** `survey_check_targets::<C>` and `scan_mismatches::<C>` ask `ComponentRegistry::contains(ComponentTypeId::of::<C>())` on every frame. The registry is sealed at `finish`, and `prediction_registry::install` (`prediction_registry/mod.rs:80-87`) runs the deferred installs at `PredictionPlugin::finish`. Whether C is replicated is known there.
  - **Cost:** two hash lookups per predicted component per frame. The cost is small; the breach is of the rule.

##### C. Shared ownership inside one world (`net`)

- **C1** `crates/network/net/src/sim_server/server_app_setup.rs:111-116`, `:174`, `server_pace/mod.rs:27-44`, `server_load.rs:16`, `local_pace/mod.rs:30-33`.
  - **Lens:** Shared ownership.
  - **Defect:** one `Arc<Pace>` is cloned into `ServerLoad`, `ServerPace`, `Paced` and `MatchConsole`, four resources of one `World`. On a dedicated or hosted server it is created there (`Arc::new(Pace::default())`, `:113`) and never leaves the world. The cross-thread share only exists for a local server, between the client's app and the server's thread. Inside one world, the shared handle is a second route to one state; it should be one resource that the four systems read.

##### D. A hidden OS clock in the session layer

- **D1** `crates/network/net/src/sim_server/server_load.rs:50`.
  - **Lens:** Testability.
  - **Defect:** `ServerLoad::start` reads `std::time::Instant::now()`. The stack owns time through `Clock` (11-net-stack/time.md, One clock per app, owned by the stack). The work a frame costs is legitimately OS time, but read this way it cannot be driven. On a stepper or harness whose clock is driven, a run's measured sustained rate, and so its pace (`ServerPace::apply`), depends on the host's speed. That is non-determinism in a run that is otherwise seeded.

##### E. Breaches of the Rust code rules (`rust.md`, AGENTS.md Code)

- **E1** `crates/network/net/src/sim_server/server_session/live_match.rs:538`: `pub(in crate::sim_server) fn at_boundary` uses the visibility form that `rust.md` bans ("Never `pub(in path)`").
- **E2** `crates/network/net-replication/src/pre_spawned/mod.rs:104-111` and `crates/network/net-replication/src/pre_spawned_receiver_plugin.rs:55-71`: each does `assert!(tick.is_some(), …)` and then `tick.unwrap()`. A compound check followed by an unwrap is not the idiomatic form; it should be `let Some(tick) = … else { panic!(…) }`.
- **E3** `crates/network/net-replication/src/history_diff_receiver/mod.rs:398`: `distance_after(..) as usize` converts a `u16` to `usize` with `as` where a lossless `usize::from` exists (Conversions are named).
- **E4** Gated `impl` blocks sit outside the file's gated module, against `rust.md` ("Gated code goes at the end of the file … inside them"):
  - `#[cfg(test)] impl` in `crates/network/net-prediction/src/visual_correction.rs:66`;
  - the same in `crates/network/net-prediction/src/replay_spawns/mod.rs:243`;
  - the same in `crates/network/net-interpolation/src/interpolation_timeline/mod.rs:83`.
- **E5** `crates/network/net/src/sim_server/server_session/live_match.rs:349-350`.
  - **Lens:** design disagreement.
  - **Defect:** the comment says "a link holds a message's receiver from the first one it receives", and the code tolerates a missing receiver with `if let Ok(..)`. In fact every receiver is a required component of its side (11-net-stack/api.md, A receiver is a required component of its side), at `net-messages/src/message_registration.rs:48-70`.
  - **Which is wrong:** the code. The comment is stale, and the lookup should state the invariant.
- **E6** `crates/network/net-despawns/src/despawn_replicated/mod.rs:26-39`.
  - **Lens:** Code (Everything has a bound).
  - **Defect:** `detach_remotes` recurses once per hierarchy level, with no stated bound. The sibling hierarchy walk (`net-replication/src/hierarchy_send_plugin/mod.rs:153-155`) already uses an explicit stack.
  - **Cost:** one stack frame per level. A deep chain, which a peer's data shapes, recurses that deep.

##### F. Reuse

- **F1** The reset-on-connect and reset-on-disconnect observers are written as identical pairs:
  - `crates/network/net-sync/src/local_timeline_sync_plugin/mod.rs:31-51`;
  - `crates/network/net-interpolation/src/interpolation_timeline_plugin/mod.rs:23-43`.

  Each pair has two bodies, one observer per lifecycle event of one fact ("the client's link changed"). Bevy takes a tuple of components in one lifecycle event, as `Add<(C, Predicted, PreSpawned, LocallyPredicted)>` already does in `prediction_history/mod.rs:289`. Disconnecting is the insertion of `Disconnected`, so `On<Add<(Connected, Disconnected)>>` is one observer.

##### G. Tests

- **G1** `crates/network/net-replication/src/confirmed_history/tests.rs`: no case covers "an equal value received at T2, then an older different value at T1". This is A1's order, and the test belongs in the batch that fixes A1.
- **G2** `crates/network/net/src/sim_server/server_load.rs`: the work measurement reads the OS clock (finding D1 above), so its windowing is tested only through the pure parts. It goes with D1.

The lead's run reports no slow test in these crates (`test-run.log`: 4,170 tests passed, none named past 5 s).

##### Layering: every edge checked, no breach

I checked each `[dependencies]` edge against 11-net-stack/layering.md and 02-engine-core.md (Every crate declares its kind):

- `net-timeline` → `net-core`.
- `net-sync` → `net-timeline`, `net-link`, `net-connection`, `net-transport`.
- `net-replication` → `net-transport`, `net-messages`, `net-channels`, `net-link`, `net-payload`, `net-despawns`, `codec`.
- `net-frame-interpolation` → `net-replication`, `net-timeline`.
- `net-interpolation` → `net-frame-interpolation`, `net-sync`, `net-replication`.
- `net-prediction` → `net-frame-interpolation`, `net-sync`, `net-replication`, `net-despawns`, plus `net-interpolation` under `internals` only.
- `net-stepper` (kind test) is an optional dependency behind `internals` only, as testing.md decides.
- `net` (glue) takes `net-socket` (io) only behind `hosting`, as 02 allows.

All of these crates sit in one layer directory, so the layer test cannot order them; Cargo's acyclicity and the splits in layering.md are what hold the order, and the manifests follow both. The `net-frame-interpolation` → `net-replication` edge, which takes `ComponentTypeId`, `DeferredEntityCommands`, `HistoryComponent` and `PendingInstalls`, matches `lightyear_frame_interpolation` 0.31, which depends on `lightyear_replication` (https://docs.rs/crate/lightyear_frame_interpolation/latest/source/Cargo.toml.orig). It is kept.

##### Module cycles

The workspace's `no_crates_modules_import_each_other_in_a_cycle` rule holds them. A grep of `use crate::` across the part found no cycle across modules meant to be read apart, and there is no `super::` outside the gated test modules.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `net/src/local/local_server/mod.rs:44`, `local/hosted_server/mod.rs:39`, `sim_server/server_app_setup.rs:67,75,84` | `Arc<AtomicBool>` stop flag | Kept: the client thread sets it and the server thread reads it; two threads with overlapping lifetimes. | — |
| `net/src/sim_server/server_app_setup.rs:111-116,174`, `server_pace/mod.rs:27,35`, `server_load.rs:16`, `local_pace/mod.rs:22,31` | `Arc<Pace>` (atomics) | Across threads (client ↔ local server): kept. Inside one world (four resources): replaced (C1). | One resource `SharedPace(Arc<Pace>)` per app, read by `ServerLoad::end`, `ServerPace::apply`, `Paced::apply` and `MatchConsole`; a dedicated or hosted server holds the only `Arc`. |
| `net/src/sim_client/mod.rs:83`, `sim_server/lobby/mod.rs:43,60,109`, `pending_replay.rs:19`, `pending_restore.rs:15,27`, `local/hosted_server/mod.rs:50` | `Arc<ModePackages>` | Kept: an immutable value too large to copy, shared by a client app and the local server thread it starts. | — |
| `net/src/sim_client/mod.rs:72`, `session_lister/mod.rs:24`, `live_match.rs:139`, `local_server/opened_server.rs:32` | `Arc<Signer>` | Kept: an immutable key shared by the server app and its lister's relay worker, and by `SessionSource`. | — |
| `net/src/sim_client/mod.rs:88,145` | `Arc<ClientDir>` | Kept: the client and the `ReceiptWriter` worker both hold the directory lock, which lives as long as the longer of the two. | — |
| `net/src/sim_server/server_app_setup.rs:78,143` | `Arc<LogSeen>` (`Mutex` in `host`) | Kept: the log layer's thread writes it and the console reads it. | — |
| `net-replication/src/confirmed_tick_map/mod.rs:52` | `AtomicU64` in a resource | Kept: Replicon gives write and remove fns the world as `&World` only, so a fault count from there needs interior mutability; the resource is the one owner. | — |
| `net-replication/src/deferred_entity_commands/mod.rs:181` | `SyncCell<Vec<DeferredEntityCommands>>` | Kept: it is a `Sync` wrapper for a resource, not shared ownership. Its bound is the peak of observer runs before one flush, as Bevy's command queue keeps its peak. | — |
| `net-replication/src/inheritance_plugin/mod.rs:163`, `net/src/net_vitals/mod.rs:50` | grep hits on `&'static mut` in queries | Not shared ownership. | — |

There is no `Rc`, `RefCell`, `RwLock`, `OnceLock`, `LazyLock`, `static mut` or `thread_local!` in the part.

#### 4. Proposal

Root causes the target removes:

1. The confirmed history uses one entry shape for "the server sent S at T" and "S is proven unchanged through T".
2. A fact fixed at install is checked on every frame.
3. An `Arc` is shared inside one world.
4. A session-layer clock reads the OS directly.
5. Code-rule breaches.

##### Data structures

```rust
// net-replication/src/confirmed_history/mod.rs   (changed)
#[derive(Component, Debug, Reflect)]
pub struct ConfirmedHistory<C> {
    /// The tick of every entry: an explicit state, or an anchor of proven non-change.
    entries: TickBuffer<()>,
    /// The explicit states, each at an entry's tick, each one the server sent or a seed.
    explicit: TickBuffer<HistoryState<C>>,
}
impl<C: PartialEq> ConfirmedHistory<C> {
    /// Records a state the server sent at `tick`, always explicit; replaces an explicit
    /// state or an anchor at `tick`.
    pub fn insert(&mut self, tick: NetTick, state: HistoryState<C>);
    pub fn insert_present(&mut self, tick: NetTick, value: C);
    pub fn insert_removed(&mut self, tick: NetTick);
}
impl<C> ConfirmedHistory<C> {
    /// Proof that the state did not change at `tick`: an anchor, which a later explicit
    /// state before it moves onto, as completion proves "unchanged since the tick before".
    pub fn add_unchanged(&mut self, tick: NetTick) -> bool;     // unchanged signature
    pub fn push_unchanged(&mut self, tick: NetTick) -> Option<NetTick>;  // unchanged
}
```

Invariants:

- An anchor is made only by `add_unchanged` or `push_unchanged`, the paths that carry external proof.
- A state the server sent is always explicit, so no later insert can move it.
- The front entry is explicit, as today.

What holds them: `insert` never calls `insert_anchor`, and `insert_anchor` keeps its `debug_assert`.

Cost: one more stored `C` per received value equal to its predecessor. Replicon sends only changed components, so that happens only on an A→B→A run or a re-entry snapshot. It is bounded by the same window prune as today.

The A2 follow-up applies only if the stepper test in Plan batch 1 confirms A2:

```rust
// net-replication/src/confirmed_history/mod.rs
/// An explicit state with the Replicon tick of the message that wrote it, so a message older
/// than the writer at the same `NetTick` does not replace it.
#[derive(Debug, Reflect)]
struct Received<C> { state: HistoryState<C>, message_tick: RepliconTick }
// explicit: TickBuffer<Received<C>>
// insert(tick, message_tick, state): at an existing explicit entry of `tick`, replaces it only
// when `message_tick.is_newer(existing.message_tick)`; seeds and `clear_until_tick` keep the
// writer's tick.
```

```rust
// host/src/pace/shared_pace.rs   (new file, one type; beside `Pace`, so `host`'s console reads it too)
/// The pace of an app's match, shared with the thread that runs its client or its local server.
#[derive(Resource, Debug, Clone)]
pub struct SharedPace(pub Arc<Pace>);
```

The `pace: Arc<Pace>` fields of `ServerLoad`, `ServerPace`, `Paced` and `MatchConsole` go. Their systems take `Res<SharedPace>`, and `MatchConsole::answer`, which holds `&mut World` (part 08), reads it there. `ServerPacePlugin` and `LocalPacePlugin` take no `Arc` field, and `ServerAppSetup::build` inserts `SharedPace` once. `SharedPace` lives in `host` because `net` sits above it and the console, a `host` type, reads it; a type of `net` would leave the console its own `Arc`, a second holder in one world.

```rust
// net-timeline/src/clock/mod.rs   (changed: one method)
impl Clock {
    /// The OS time since the app's first update, read now, when the clock reads the OS;
    /// `None` on a driven clock, where no OS read is made.
    pub fn os_now(&self) -> Option<Instant>;
}
```

`ServerLoad` gets `frame_started: Option<Instant>` (the stack's `Instant`) from `Clock::os_now()` in `start` and in `end`. On a driven clock both are `None`, the frame's work counts as zero, and no sustained rate is taken from it. The pace then stays at the session's rate, which is deterministic.

##### Ownership graph (changed parts only)

```
Server App (World)                                    ownership
├─ owns SharedPace ── shared Arc<Pace> ──┐            (kept across threads only for ServerRun::Local)
├─ owns ServerLoad { frame_started: Option<net_core::Instant>, window }
├─ owns ServerPace { session, rate, told }
├─ owns Paced { paused }                 (Local only)
└─ owns MatchConsole                     (reads SharedPace in `answer`; holds no Arc<Pace>)
Client App (World) ── owns SharedPace ───┘  thread boundary: Arc<Pace> (atomics) crosses

Entity (predicted / interpolated)
└─ owns ConfirmedHistory<C> { entries: TickBuffer<()>, explicit: TickBuffer<HistoryState<C>> }
```

##### Call graph (changed paths)

```
Replicon receive pass (PreUpdate, newest message first)
└─ write fn (net-prediction history_receive / net-interpolation)            [fallible: BevyError]
   └─ ConfirmedHistory::receive_whole(ctx, rule_fns, entity, message, f)    net-replication
      └─ ConfirmedHistory::record(entity, tick, state)
         └─ ConfirmedHistory::insert(tick, state)      → always explicit (TickBuffer::insert)
   └─ HistoryDiffReceiver::receive(...)                                     net-replication
      └─ ConfirmedHistory::write(..) → insert_present → explicit

RollbackCheck::scan_mismatches::<C>  (only installed for replicated C)       net-prediction
└─ ConfirmedHistory::add_unchanged(at)                → anchor (proof by completion)
update_confirmed_history::<C,P>                                              net-interpolation
└─ ConfirmedHistory::push_unchanged(server_complete_tick) → anchor

PredictionPlugin::finish → prediction_registry::install(app)                 net-prediction
└─ deferred install fn(&mut App) for C
   ├─ add_prediction_systems::<C>(app)
   └─ if app.world().resource::<ComponentRegistry>().contains(&ComponentTypeId::of::<C>()):
        add survey_check_targets::<C>, scan_mismatches::<C> (and survey_pending_diffs::<C> for diffs)

ServerLoad::start(Res<Clock>, ResMut<ServerLoad>)    First                   net
└─ Clock::os_now() -> Option<Instant>                                         net-timeline
ServerLoad::end(Res<Clock>, Res<Time<Real>>, Option<Res<Session>>, Res<SharedPace>, ResMut<ServerLoad>)  Last
└─ Pace::set_sustained(..)                                                    host
```

##### Module layout

- `net-replication/src/confirmed_history/mod.rs`: `ConfirmedHistory`, with `Received` if A2 is confirmed.
- `host/src/pace/shared_pace.rs`: `SharedPace`, published from `host`'s `lib.rs`. `net/src/local_pace/mod.rs` keeps `LocalPacePlugin`, `Paced`, `ClockRate` and `frame_most`.
- `net-timeline/src/clock/mod.rs`: `Clock::os_now`.
- No other module moves. No module dependency changes direction, and no cycle is added.

##### Decisions

- **A received state is always explicit, and only a proof of no change is an anchor.** An anchor promises "unchanged since the state before", which completion proves (`ServerMutateTicks`), and that promise legitimately moves with a late earlier state. A received value is a fact of its own tick. Refused:
  - Value-equality compression of received values. It saves one clone per rare equal receipt and makes a fact depend on arrival order, which Replicon's newest-first application (`bevy_replicon` `client.rs`, `BufferedMutations::insert`) makes common.
  - A provenance tag on each anchor. That is a second shape of one fact, kept only to save the same rare clone.

  Practice: Netcode for Entities and GGPO keep each received snapshot as received (the GGPO developer guide: a saved state "should create a buffer containing enough information to restore the current state", https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md). Gaffer on Games' snapshot interpolation buffers each snapshot by its sequence and never folds two snapshots together (https://gafferongames.com/post/snapshot_interpolation/).
- **Whether a predicted component is replicated is decided at install.** The deferred install reads the sealed `ComponentRegistry` once and adds the survey and the scan only for replicated components (AGENTS.md Direction, "a fact fixed at install or load is a fact of the schedule"). Refused: the run-time check, which re-asks a sealed fact on every frame.
- **One owner of the pace per world.** `SharedPace` is the world's one handle; the `Arc` exists for the thread boundary alone. Refused: an `Arc` clone per resource, which spreads one state across four owners in one world (Rust API Guidelines favour clear single ownership; the user rules, "Shared ownership … stands only when no single owner can exist").
- **The session layer reads OS time through the stack's `Clock`.** `Clock::os_now` gives the OS read on an OS clock and none on a driven one, so a stepper or harness run is deterministic (11-net-stack/time.md, One clock per app, owned by the stack; 11-net-stack/testing.md, Deterministic simulation from one seed). Refused:
  - `Time<Real>`, which only gives the frame's start, not the end of its work.
  - A raw `Instant::now()`, which no driver controls.
- **`net-frame-interpolation` keeps its edge to `net-replication`.** This matches `lightyear_frame_interpolation` 0.31 (https://docs.rs/crate/lightyear_frame_interpolation/latest/source/Cargo.toml.orig). Splitting out the five shared mechanical pieces would add a crate for no caller that needs frame interpolation without replication.
- **`DisabledDuringRollback` stays table-stored.** Bevy warns that a disabling component makes every query of the world mix storages when it is sparse (`bevy_ecs` 0.20.1, `entity_disabling.rs`, Warnings). A rollback's two archetype moves per `DisableRollback` entity are the cheaper side.

#### 5. Plan

##### Batch 1: the confirmed history keeps what the server sent (A1, G1; A2 test)

Files:

- `crates/network/net-replication/src/confirmed_history/mod.rs`
- `crates/network/net-replication/src/confirmed_history/tests.rs`
- `crates/network/net-prediction/src/rollback_check/tests.rs` (or `prediction_history/tests.rs`)
- a stepper case in `crates/network/net-prediction/src/rollback_plugin/tests/mod.rs`

Items:

- [ ] `confirmed_history/mod.rs:165-173` — `insert` turns an equal received state into an anchor, and a late earlier state then moves it. Target: `insert` always explicit; anchors only from `add_unchanged` and `push_unchanged`. Update the doc comment at `:20-27`.
- [ ] `confirmed_history/tests.rs` — rewrite `an_equal_value_out_of_order_is_stored_unchanged` (`:186`) to the new shape. The expected entries become `(2, explicit(1.0))`; show the math.
- [ ] `confirmed_history/tests.rs` — add to the out-of-order table: `A@0`, then `A@2` (explicit), then `B@1`; value at 2 is `A`, at 1 is `B`. Keep `an_insert_out_of_order_before_an_unchanged_tick_changes_its_value` for `push_unchanged` anchors.
- [ ] `rollback_plugin/tests/mod.rs` — a stepper case in which the server sends A→B→A in two sends that the client receives in one frame. Before the fix the check rolls back; after it, it does not.
- [ ] A2 probe: a stepper case with a paused server, two sends in one `NetTick`, and a predicted component changed between them. Assert that the client's confirmed state at that tick is the second value. If it fails, take batch 1b.

##### Batch 1b (only if the A2 probe fails): the newest message of a tick wins (A2)

Files: `crates/network/net-replication/src/confirmed_history/mod.rs` and its tests.

- [ ] `explicit: TickBuffer<HistoryState<C>>` → `TickBuffer<Received<C>>`. `insert` takes `message_tick: RepliconTick` from `WriteCtx::message_tick` and `RemoveCtx::message_tick`, and replaces an explicit entry at an equal `NetTick` only when the message is newer. Seeds take the confirmation's tick.

##### Batch 2: install-time facts (B1)

Files:

- `crates/network/net-prediction/src/prediction_plugin.rs`
- `crates/network/net-prediction/src/rollback_check/mod.rs`
- `crates/network/net-prediction/src/prediction_registration*.rs`

Items:

- [ ] `rollback_check/mod.rs:171,265` — per-frame `ComponentRegistry::contains`. Target: the deferred install adds `survey_check_targets::<C>` and `scan_mismatches::<C>` only when the sealed registry contains C. Drop `Res<ComponentRegistry>` from both systems. Assert in `prediction_registry::install` that the component registry is sealed, which needs the replication plugins' `finish` to run before it; a missing seal fails at `finish`, not quietly.
- [ ] Test: a non-replicated predicted component has no survey or scan system in `PreUpdate`, and a replicated one does. Read the schedule as `the_diff_receiver_prune_follows_the_history_cut` does.

##### Batch 3: the pace and the clock (C1, D1, G2)

Files:

- `crates/session/host/src/{pace/shared_pace.rs, lib.rs}`, `crates/network/net/src/local_pace/mod.rs`
- `crates/network/net/src/sim_server/{server_app_setup.rs, server_load.rs, server_pace/mod.rs}`
- `crates/network/net-timeline/src/clock/{mod.rs, tests.rs}`

Items:

- [ ] `server_app_setup.rs:111-116,174` — four `Arc` clones in one world. Target: insert `SharedPace` once; `ServerLoad`, `ServerPace` and `Paced` drop their `pace` field and read `Res<SharedPace>`; `ServerPacePlugin` and `LocalPacePlugin` lose their `pace` field. `MatchConsole::new` loses its pace parameter (its read moves into `answer` with P08-B3; until then it reads `SharedPace` from the world it is given).
- [ ] `server_load.rs:50` — `Instant::now()`. Target: `Clock::os_now()`; `frame_started: Option<campfire_net_core::Instant>`; on a driven clock no window closes with a rate.
- [ ] `clock/tests.rs` — `os_now` is `None` on `Frame` and a value at or after `frame()` on `Os`.
- [ ] `server_load` tests — a driven clock takes no sustained rate after a window, and an OS clock takes one (the existing window math, with exact expectations).

##### Batch 4: code rules (E1–E6, F1)

Files:

- `crates/network/net/src/sim_server/server_session/live_match.rs` and its callers in `crates/network/net/src/sim_server/{mod.rs, server_session/mod.rs}`
- `crates/network/net-replication/src/{pre_spawned/mod.rs, pre_spawned_receiver_plugin.rs, history_diff_receiver/mod.rs}`
- `crates/network/net-prediction/src/{visual_correction.rs, replay_spawns/mod.rs}`
- `crates/network/net-interpolation/src/interpolation_timeline/mod.rs`
- `crates/network/net-despawns/src/despawn_replicated/mod.rs`
- `crates/network/net-sync/src/local_timeline_sync_plugin/mod.rs`
- `crates/network/net-interpolation/src/interpolation_timeline_plugin/mod.rs`

Items:

- [ ] `live_match.rs:538` — `pub(in crate::sim_server)`. Target: `pub(crate)`, the next rung of the ladder that reaches `sim_server/mod.rs`.
- [ ] `pre_spawned/mod.rs:104-111`, `pre_spawned_receiver_plugin.rs:55-71` — `assert!(is_some)` plus `unwrap`. Target: `let Some(tick) = … else { panic!(…) };` with the same message.
- [ ] `history_diff_receiver/mod.rs:398` — `as usize`. Target: `usize::from(..)`.
- [ ] `visual_correction.rs:66`, `replay_spawns/mod.rs:243`, `interpolation_timeline/mod.rs:83` — `#[cfg(test)] impl` mid-file. Target: an `impl` only its own file's tests call moves into that file's test module; one another module's tests call moves into a `#[cfg(test)] mod reach_in` at the file's end, before the test module (02-engine-core.md, Names), whose rule is that a module gated by `test` is `samples` or `reach_in`.
- [ ] `live_match.rs:349-350` — stale comment and fallible lookup. Target: `leaves.get_mut(link).expect("a link's receivers are required components of its side")`, comment removed.
- [ ] `despawn_replicated/mod.rs:26-39` — unbounded recursion. Target: an explicit work stack (a `Vec<Entity>`), the hierarchy walk's shape; its bound is the entity count, as no entity is pushed twice.
- [ ] `local_timeline_sync_plugin/mod.rs:31-51`, `interpolation_timeline_plugin/mod.rs:23-43` — paired identical observers. Target: one observer each on `On<Add<(Connected, Disconnected)>>`. Extend the existing connect and disconnect tests' table rather than adding new tests.

#### 6. Seen outside the part

- `docs/design/11-net-stack/time.md:368-369`: the tail of "An input is stamped for the frame's last tick" holds text from "A client behind steps…": "Practice: NTP steps a large offset and slews a small one. Refused: a lead the server acknowledges…". The text is misplaced.
- `crates/network/net-timeline/src/local_timeline_shift.rs:7-9`: the contract says that data indexed by local ticks must shift. `net-replication`'s `PreSpawnedReceiver::unmatched` holds local simulated ticks and does not shift, by intent: its ticks are the hash's, in server space. The contract's text does not say so.
- `crates/network/net-core/src/tick_buffer.rs:126-135`: `insert` replaces at an equal tick with no notion of writer order. Any caller that applies newest first inherits A2's hazard.

### Part 11 — network, lower layers

Scope: `source/crates/network/{net-channels,net-packets,net-port-map,net-udp,net-messages,net-stack,net-emulator,net-core,net-connection,net-transport,net-bytes,net-endpoint,net-socket,net-payload,net-link}`. I read the crate roots and the code that parses untrusted data in full: the packet session header, the received window, sent packets, NewReno, RTT, the endpoint core and runtime, the handshake packets, the crypto stream, admission, address tokens, both handshake sides, the socket IO, the channel receive side, fragment reassembly, the reliable send state, the varint reader, ByteArena, and PCP, NAT-PMP, HTTP and XML in port-map. I sampled the rest. Paths below are relative to `source/crates/network/`.

#### 1. Summary

These crates are in good health. Every parser of untrusted bytes I read is bounds-checked and returns an error instead of panicking. Packet numbers are 64-bit internally and expand from 16 bits as RFC 9000 §A.3 does, and message ids compare by i16 wrapping distance with tests at the wrap. The 64-packet window, the ACK delay, the 9/8 loss threshold, PTO and persistent congestion, NewReno, the Retry with 1,200-byte padding, the GCRA admission, the stateless-reset budget and the PCP/NAT-PMP matching all follow their RFCs.

There are no module cycles in production code. The only one is `driven_net ↔ map_io` in port-map, and it is test-only. Every crate dependency respects layering.md: `net-stack` takes `net-socket` only behind its `udp` feature.

What is left traces to four root causes:

- **R1:** the receive budget covers held partials and gaps but not the lists of delivered messages, so a hostile peer still grows a link's memory.
- **R2:** the types at the two seams (`Established` and `PacketSessionQueues`) do not encode which side holds what, so runtime `panic!`/`expect` calls guard shapes a type could hold.
- **R3:** a few loops and queues have no stated bound.
- **R4:** gaps in the docs and tests: one design line is stale, and the port-map parsers lack the seeded mutation test the design asks of every parser.

#### 2. Findings

##### R1 — Delivered messages are neither bounded nor charged

- `net-channels/src/channel_receiver/mod.rs:424`, `:462`, `:487`, `:490` — **Correctness / Resources.**
  - **Defect.** Every `ready.push_back` grows a `VecDeque` reserved at `max_messages` (`:147`, `:158`, `:163`), but nothing stops it growing past that count. A message moved into `ready` also releases its budget charge (`origin.release(budget)`, `:423`, `:456`, `:485`).
  - **How a peer exploits it.** A peer can deliver more than the count in one receiver frame:
    - Unordered unreliable messages carry no id at all.
    - On reliable channels, `pending` advances as messages are delivered, so the window check (`:365`, distance < count from `pending`) admits another full count from the next packet of the same frame.
  - **Only remaining limit.** The packet session's 64 payloads per frame. That is 64 × ~1,180 one-byte messages (an empty unreliable message is a 1-byte length prefix), about 75,000 `ChannelMessage` entries per frame per channel per link.
  - **Cost.** About 3.6 MB of `VecDeque` growth (≈48 B each). It is allocated on the receive hot path, and its capacity is never shrunk, so it stays for the link's life. Each entry is a `Bytes` slice of the 256 KiB datagram-arena chunk, which pins that chunk and forces the arena to allocate new ones.
  - **Design.** transport.md "A channel holds a count of messages" reserves the receiver's ready lists at the count "so a burst after a gap grows no list in its frame", but the code holds that only for honest peers.
  - **Practice.** renet's `ReceiveChannelUnreliable::process_message` drops a message past `max_memory_usage_bytes`; yojimbo bounds `messageReceiveQueueSize`.
  - **CONFIRMED** by reading: no check exists on `ready.len()`.

##### R2 — Seam types that do not hold their shape

- `net-packets/src/establish.rs:95-99` — **Types.**
  - **Defect.** `Established` carries `prefix`, `route` and `reset_token` as three independent `Option`s. Only three of the eight combinations are valid:
    - a sealed client: prefix and reset token;
    - a server that checks paths: route;
    - a plain session or an address-routed one: none.
  - **Where the invalid ones are caught at run time:**
    - `PeerRoutes::insert` panics on the two mismatches (`net-packets/src/endpoint_core/mod.rs:90`, `:93`).
    - `PeerRoutes::remove` uses `expect` (`:129`).
    - `ServerSide::ended` uses `expect` (`net-udp/src/secure_establishment/server_side.rs:285`).
  - `Establish::ended(route: Option<ConnectionId>)` passes the same untyped `Option` along.
- `net-payload/src/packet_session_queues.rs:94-160` — **Interfaces.**
  - **Defect.** `PacketSessionQueues` makes both sides' operations `pub` on one type:
    - the frame's: `send`, `accept`, `pop_opened`, `fates`, `budget`;
    - the packet session's: `push_opened`, `push_fate`, `set_room`, `set_rtt_samples`, `set_max_payload`, `take_sends`, `take_accepted`.
  - So "the frame never sees a packet number before it is sent, and the packet session never calls the transport" (11-net-stack/packet-session.md, The seam is a set of queues on `Link`) is held by review, not by a type, against AGENTS.md "What can be forgotten is a type".
  - **Two routes for one read.** `opened()` (a drain) and `pop_opened()` both read opened payloads. `opened()` has one production caller, which drops it (`net-channels/src/channels/receive_side.rs:137`).

##### R3 — Loops and queues without a stated bound

- `net-udp/src/secure_establishment/server_side.rs:145` — **Code.** `connection_id()` redraws in a `loop` with no bound or assert until the admission holds no such id. A collision of 63 random bits against at most `most` holders is negligible, but the rule "a loop that must never end asserts so; every retry loop states its limit" is broken.
- `net-packets/src/endpoint_core/mod.rs:486` — **Resources.**
  - **Defect.** `pass` drains every due datagram of the link conditioner into `backlog` before the batch bound applies, so a backlog can pass `HOLD_BATCH`.
  - The conditioner's `ReadyBuffer` (`net-emulator/src/ready_buffer.rs`) has no bound when the model has no `rate`.
  - Only a development conditioner reaches this path. Its peak is traffic × latency.
- `net-socket/src/udp_io.rs:181-185` — **Correctness.**
  - **Defect.** A `Poller::wait` that fails is logged at `warn` and returns, and `EndpointRuntime::run` (`net-packets/src/endpoint_runtime/mod.rs`) loops straight back into `wait`. polling 3.12 retries `EINTR` itself, so any error that reaches here persists, for example `EBADF` after a poller breaks. The IO thread then spins at 100 % CPU and logs a warning each iteration.
  - The wake already panics on a failed send (11-net-stack/udp.md, A wake that fails ends the process); a failed wait has no rule.
  - **PLAUSIBLE.** Confirm by injecting a closed poller fd in a test.

##### R4 — Docs and tests

- `docs/design/11-net-stack/transport.md:79` — **Design vs code.**
  - **Defect.** "An id past the sender's window breaks the protocol" names `SEND_WINDOW` (16,384, `net-channels/src/wire.rs:10`). The receiver checks the channel's `max_messages` instead (`net-channels/src/channel_receiver/mod.rs:365`, called with `self.setup.max_messages` at `:256`, `:288`).
  - The code is right: the sender's window is the count (`ReliableSendState::slots`). **The document is wrong.**
- `net-port-map/src/{pcp_map,nat_pmp_map,router_http,xml_element,ssdp_headers}` — **Tests / gaps.**
  - **Defect.** port-map.md calls each router reply untrusted, and testing.md says "A parser's robustness is a seeded mutation test". Seeded mutation tests exist for channels, the packet session and the handshake, but none for any port-map parser.
  - `net_bytes::internals::Mutations` is available but unused here. The `net-port-map` manifest would need a dev-dependency on `campfire-net-bytes` with `internals`.
- `net-port-map/src/router_http/mod.rs:100` — **Resources.**
  - **Defect.** After every 8 KiB read, a chunked body is parsed again from its start and copied into a new `Vec` (`chunks`).
  - **Cost.** A 1 MiB chunked reply makes about 128 parses and about 64 MiB of copies. This is a cold path (once per UPnP turn), but quadratic.

##### Minor resources and structure

- `net-bytes/src/reader/mod.rs:98` — **Resources.** `read_varint` takes its 1–7 tail bytes through `split_len`, a `Bytes::split_to`. That costs an atomic refcount increment and decrement for every multi-byte varint on the receive path: each message length ≥ 64, each fragment field. A copy straight out of the buffer (`copy_to_slice`) does the same job with no refcount traffic.
- `net-endpoint/src/endpoint/mod.rs:60` — **Structure.** `Endpoint` holds `Arc<EndpointRuntime>`, and `EndpointRuntime` holds `Arc<SharedCore>` (`net-packets/src/endpoint_runtime/mod.rs:26`). That is two shared layers for one shared core: the runtime is only the core's `Arc`, a `Clone` IO handle and a `bool`.

**Count by lens:** Correctness 2 (R1 ready lists, R3 wait spin), Resources 4 (R3 conditioner, chunked reparse, varint refcount, plus the resource half of R1), Types 1, Interfaces 1, Code 1, Structure 1, Design-vs-code 1, Tests 1.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `net-packets/src/shared_core.rs:12`, `endpoint_runtime/mod.rs:26`, `endpoint_vitals_reader.rs:14` | `Arc<SharedCore>` = `Arc<Mutex<EndpointCore>>` | Kept: the frame thread, the IO thread and the vitals reader all need it (11-net-stack/packet-session.md, One endpoint core and one pass for each IO) | — |
| `net-endpoint/src/endpoint/mod.rs:60` | `Arc<EndpointRuntime>`, plus `Weak<dyn ClosePacketSession>` in `packet_session_link.rs:19` | Redundant second layer | `EndpointRuntime: Clone` (it holds `Arc<SharedCore>` and a `Clone` handle); `PacketSessionLink` holds a `Weak<SharedCore>` closer |
| `net-packets/src/emulated_wires.rs:42-43` | `Arc<Mutex<Vec<EmulatedIo>>>`, `Arc<Signal>` | Kept: the host hands wires across threads to the pass, which takes them all in one read | — |
| `net-packets/src/signal.rs:9` | `Mutex<bool>` + `Condvar` | Kept: the canonical condvar flag | — |
| `net-socket/src/udp_port.rs:34`, `:45` | `Arc<Wake>` with `AtomicBool` | Kept: every thread's wake (11-net-stack/udp.md, A wake sends one byte until a wait takes it) | — |
| `net-emulator/src/emulated_network/mod.rs:32` | `Arc<Mutex<EmulatedNetworkState>>` | Kept: one network serves several apps of one process | — |
| `net-udp` `Arc<rustls::{Client,Server}Config>`, `Arc<CryptoProvider>`, `Arc<dyn SigningKey>`, `CertificateChain(Arc<CertifiedKey>)` | `Arc` | Kept: rustls's API requires them | — |
| `net-port-map/src/port_map/mod.rs:28`, `turn_wait.rs:33` | `Arc<ThreadStop>` (`AtomicBool` + `Poller`) | Kept: the drop and the map's thread share it | — |
| `net-connection/src/peer_set.rs:13` | `Arc<[PeerId]>` | Kept by decision (11-net-stack/transport.md, A network target holds its peers in one sorted, shared list); immutable | — |
| `net-port-map/src/driven_net.rs`, fake gateway/router, packet fixtures | `Arc<Mutex<..>>`, `Arc<AtomicUsize>` | Test-only | — |

No `Rc`, `RefCell`, `OnceLock`, `LazyLock`, `static mut` or `thread_local!` in the part.

#### 4. Proposal

Root causes removed: R1 (the receiver's lists bounded at the channel's count), R2 (the seams typed), R3 (bounds stated), R4 (the document fixed, mutation tests added).

##### Data structures

```rust
// net-packets/src/established_route.rs (new; re-exported from lib.rs)
/// How an established packet session's datagrams route, by its side and its IO.
#[derive(Debug)]
pub enum EstablishedRoute {
    /// A sealed client's: the server's connection ID prefixes each datagram it sends, and the
    /// server's reset token ends it. The client's endpoint routes it by address.
    Client { prefix: ConnectionId, reset_token: Secret<{ stateless_reset::TOKEN_LEN }> },
    /// A server's that checks paths: the client's datagrams start with this ID.
    ById(ConnectionId),
    /// Routed by the peer's address: a plain session, or a server that checks no path.
    ByAddress,
}
```
- Replaces `Established::{prefix, route, reset_token}` with `pub route: EstablishedRoute`.
- **Invariant:** a prefix and a reset token exist only on a client, and an ID route only on a server. The enum holds this.
- **Panics removed:** `PeerRoutes::insert` keeps one panic, for `ById` on an endpoint without a path check (the endpoint's routing is fixed at construction). The other mismatch panic and both `expect`s go.
- `Peer` keeps an `EstablishedRoute` in place of `route`/`reset_token`/the session's `prefix`. The packet session's `prefix` becomes `match route { Client { prefix, .. } => Some(prefix), _ => None }`, made once in `open`.
- `Establish::ended(&mut self, route: &EstablishedRoute)`. `ServerSide::ended` releases on `ById(id)`; `ByAddress` and `Client` do nothing, so no `expect` is needed.

```rust
// net-payload/src/packet_session_queues.rs
pub struct PacketSessionQueues { /* fields unchanged, private */ }
impl PacketSessionQueues {
    pub fn frame(&mut self) -> FrameQueues<'_>;
    pub fn session(&mut self) -> SessionQueues<'_>;
    pub fn clear(&mut self);
}
/// The frame's side: what it sends and accepts, and what the session opened and told.
pub struct FrameQueues<'a>(&'a mut PacketSessionQueues);
impl FrameQueues<'_> {
    pub fn send(&mut self, token: PayloadToken, kind: PayloadKind, payload: BytesMut);
    pub fn accept(&mut self, number: PacketNumber);
    pub fn pop_opened(&mut self) -> Option<OpenedPayload>;
    pub fn drop_opened(&mut self);           // replaces the one `opened()` caller
    pub fn fates(&mut self) -> vec::Drain<'_, PayloadFate>;
    pub fn rtt_samples(&self) -> &[Duration];
    pub const fn budget(&self) -> usize;
    pub const fn max_payload(&self) -> usize;
}
/// The packet session's side.
pub struct SessionQueues<'a>(&'a mut PacketSessionQueues);
impl SessionQueues<'_> {
    pub fn push_opened(&mut self, payload: OpenedPayload);
    pub fn push_fate(&mut self, fate: PayloadFate);
    pub fn set_rtt_samples(&mut self, samples: impl IntoIterator<Item = Duration>);
    pub const fn set_room(&mut self, room: usize, overhead: usize, payloads: usize);
    pub const fn set_max_payload(&mut self, max_payload: usize);
    pub fn take_sends(&mut self) -> vec_deque::Drain<'_, OutgoingPayload>;
    pub fn take_accepted(&mut self) -> vec::Drain<'_, PacketNumber>;
}
```
- **Invariant:** each crate reaches only its side. `net-channels` and `net-transport` take `FrameQueues`; `net-packets` takes `SessionQueues`. The view types hold this.
- `opened()` goes, which removes the second route.

```rust
// net-channels/src/channel_receiver/mod.rs: ReceiveState unchanged in shape; push_completed gains
/// The most messages each ready list holds: the channel's count (11-net-stack/transport.md, A channel holds a count of messages).
fn push_completed(&mut self, message: ChannelMessage, origin: Origin, slots: usize,
                  budget: &mut ReceiveBudget) -> BufferOutcome;
```
- **Invariant:** `ready.len() <= setup.max_messages_len()` on every list, so no push grows a list past its reserve. The rule for the message that would pass the count:
  - **Reliable (ordered or unordered):** `BufferOutcome::OverBudget`. The packet is refused and gets no ACK, and the sender sends it again once the reader drained the list. This is the existing third way a packet ends.
  - **Unordered unreliable:** the message is dropped (`Stored`), and the drop is counted in `ChannelReceived` as `dropped`.
  - **Sequenced:** unchanged, its list holds one message.
- `ReceiveSide::deliver_unmarked` keeps its `debug_assert_eq!(.., Stored)`, which still holds.
- `PacketSession::hand_over(&mut self, queues: SessionQueues<'_>, ..)` and `take_over(.., queues: SessionQueues<'_>, ..)` change their signatures only. The same goes for `Host::queues` (it returns `&mut PacketSessionQueues`; callers take `.session()` or `.frame()`) and `OpenedSession::carry`.
- `ServerSide::connection_id` becomes a draw of at most 16 tries, with an `unreachable!` past them that names the 2^-63 odds.
- `UdpIo::wait`: a failed wait panics with its `ErrorReport`, as a failed wake does (udp.md gains the decision *A wait that fails ends the process*). The IO thread's panic then reaches `Endpoint::drive` through `worker.check()`.
- `EndpointCore::pass` pops at most `room` datagrams from the conditioner into the backlog (`room` = batch room left), and the rest stay in its queue. `LinkConditioner` documents its bound: the model's `rate` queue, or traffic × latency without one, as a development tool.
- `Reader::read_varint` copies its tail with `copy_to_slice` in place of `split_len`.
- `RouterHttp::send` keeps the parse position of a chunked body: a `ChunkedBody { body: Vec<u8>, consumed: usize }` that `chunks` resumes, so each read parses only its new bytes.
- `EndpointRuntime<Io, C>: Clone`; `Endpoint.runtime: EndpointRuntime<Io, Entity>`. `PacketSessionLink.endpoint` holds a `Weak<dyn ClosePacketSession>` made from a closer that holds a `Weak<SharedCore<Entity>>` and the `Io::Handle`.

##### Ownership graph (changed edges only)

```
Endpoint<Io>                                       ownership
├─ owns EndpointRuntime<Io, Entity> (Clone)
│  ├─ shared Arc<SharedCore<Entity>>   ── kept: frame thread, IO thread, vitals reader
│  └─ owns Io::Handle (Clone)
└─ owns Driver::Thread(Worker) ── thread boundary: a clone of EndpointRuntime moves in
LinkOf entity
└─ owns PacketSessionLink { weak Weak<SharedCore> closer, PeerKey }
EndpointCore<C>
└─ owns Vec<Option<Peer<C>>>
   └─ Peer owns EstablishedRoute (replaces route + reset_token)
Link (net-link)
└─ owns PacketSessionQueues
   ├─ borrow &mut → FrameQueues   (transport systems, one frame step)
   └─ borrow &mut → SessionQueues (EndpointCore::frame_start/frame_end, under the core lock)
ChannelReceiver
└─ owns ReceiveState { ready: VecDeque<ChannelMessage> (bound: max_messages, never grows) }
```

##### Call graph (changed paths)

```
ReceiveSide::read(&mut self, queues: FrameQueues<'_>, now) -> Result<Option<TickInstant>, ReceiveError>
├─ FrameQueues::pop_opened() -> Option<OpenedPayload>
├─ ReceiveSide::read_packet(kind, Bytes) -> Result<PacketOutcome, ReceiveError>
│  └─ ChannelReceiver::receive_single / receive_fragment -> Result<BufferOutcome, ReceiveError>
│     └─ ReceiveState::push_completed(message, origin, slots, budget) -> BufferOutcome
│        └─ ready.len() == slots → OverBudget (reliable) | drop + count (unreliable)
├─ FrameQueues::accept(number)                  [only on Admitted]
└─ FrameQueues::drop_opened()                   [on Err]

EndpointCore::open(now, Established{ route: EstablishedRoute, .. }, mtu)
├─ PeerRoutes::insert(&EstablishedRoute, address, slot)   [panic only on ById without path check]
└─ PacketSession::new(protection, route.prefix(), setup, now)
EndpointCore::poll_due / give_way
└─ Establish::ended(&EstablishedRoute)
   └─ ServerSide: ById(id) → Admission::release(id)

UdpIo::wait(timeout) -> ()          [I/O; panics on a poller error]
EndpointCore::pass(now, mtu, out) -> HoldRest
└─ LinkConditioner::pop_packet(now)  ≤ room per hold
```

##### Module layout

- `net-packets/src/established_route.rs`: `EstablishedRoute`, new. `lib.rs` adds `pub use crate::established_route::EstablishedRoute`.
- `net-payload/src/packet_session_queues.rs` gains `frame_queues.rs` and `session_queues.rs` beside it, one type per file. `lib.rs` exports both views.
- No new module edges. The cycle check stays empty.

##### Decisions

- **The receiver bounds its ready lists at the channel's count.** A reliable message past it refuses its packet, which the sender resends; an unreliable one is dropped.
  - Refused: a protocol violation for a reliable channel past the count. It is right for an honest peer whose reader drains every frame, but a frame whose reader did not run would unlink an honest peer.
  - Refused: charging ready messages to the receive budget, which mixes the bound on delivered messages with the bound on held partials.
  - Source: renet `ReceiveChannelUnreliable::process_message` drops past `max_memory_usage_bytes` (https://github.com/lucaspoffo/renet/blob/master/renet/src/channel/unreliable.rs); yojimbo's `messageReceiveQueueSize` (https://github.com/mas-bandwidth/yojimbo).
- **An established session's route is a sum type.** It makes illegal states unrepresentable (the user's rule) and removes the runtime `panic!`/`expect` guards.
  - Refused: keeping the `Option`s with a checked constructor. The constructor would only move the same panics.
- **The queues hand each side a view of its own.** This follows the split-halves pattern of `tokio::sync::mpsc` `Sender`/`Receiver` and quinn-proto's `Endpoint`/`Connection` split, so each crate's compiler holds the seam rule.
  - Refused: two structs on `Link`, which would split the one buffer of queues that `clear` empties together.
- **A wait that fails ends the process,** as a wake that fails does (11-net-stack/udp.md). tokio's I/O driver panics on a failed `epoll_wait` (`tokio/src/runtime/io/driver.rs`, "unexpected error when polling the I/O driver").
  - Refused: a retry with backoff. polling already retries `EINTR`, and every other error persists.

#### 5. Plan

##### Batch 1 — Bound the receiver's ready lists (R1)
Files: `net-channels/src/channel_receiver/{mod.rs,tests.rs}`, `net-channels/src/channels_section.rs`, `net-channels/src/channels/tests.rs`.
- [ ] `channel_receiver/mod.rs:424,462,487,490` — `ready` grows past `max_messages` and is uncharged → `push_completed` takes `slots`. On a reliable channel a message past it is `OverBudget`; on an unordered unreliable one it is dropped and counted.
- [ ] `ReliableOrdered` gap fill (`:489-492`) — the drain of `waiting` can pass the count → stop at `slots`. The rest stays in `waiting`, still charged, and `pending` stops there.
- [ ] Tests, exact values: a channel of count 4 sends 6 unreliable messages in one packet → 4 read, `dropped == 2`; a reliable channel of count 4 receives, in one frame with no read between, a packet of ids 0..=3 and then one of ids 4..=7 (each within the window of its own arrival, as `pending` moved to 4) → the first is admitted, the second is `OverBudget` and unacknowledged; after a read the second's resend is admitted and all 8 arrive in order; `ready.capacity()` is unchanged from its reserve. (Ids 0..=5 in one packet would be refused by the window check, distance < count from `pending`, before any list fills.)

##### Batch 2 — Type the seams (R2)
Files: `net-packets/src/{established_route.rs (new),establish.rs,endpoint_core/mod.rs,endpoint_core/host.rs,packet_session/mod.rs,plain_establishment.rs,lib.rs,fixtures/*}`, `net-udp/src/secure_establishment/{client_side.rs,pending_handshake.rs,server_side.rs}`, `net-payload/src/{packet_session_queues.rs,frame_queues.rs,session_queues.rs,lib.rs}`, `net-channels/src/channels/{mod.rs,receive_side.rs,send_side.rs}`, `net-transport/src/transport/mod.rs`, `net-endpoint/src/endpoint/mod.rs`.
- [ ] `establish.rs:95-99` — three `Option`s → `route: EstablishedRoute`.
- [ ] `endpoint_core/mod.rs:84-143` — `PeerRoutes::insert`/`remove` take `&EstablishedRoute`; drop the second panic and the `expect`.
- [ ] `server_side.rs:285` — `ended(&EstablishedRoute)` matches `ById`.
- [ ] `packet_session_queues.rs:94-160` — split into `FrameQueues`/`SessionQueues`; remove `opened()` and add `FrameQueues::drop_opened`.
- [ ] Callers: `receive_side.rs:124,137`, the channels' flush, `PacketSession::hand_over/take_over`, `OpenedSession::carry`, `EndpointHost::queues`.
- [ ] Tests: the endpoint core's tests construct `EstablishedRoute`. The queues' three tests move onto the views and keep their values.

##### Batch 3 — State the bounds (R3)
Files: `net-udp/src/secure_establishment/server_side.rs`, `net-socket/src/udp_io.rs`, `net-packets/src/endpoint_core/mod.rs`, `net-emulator/src/link_conditioner/mod.rs`, `docs/design/11-net-stack/udp.md`.
- [ ] `server_side.rs:145` — unbounded redraw → 16 tries, then `unreachable!` with the odds.
- [ ] `udp_io.rs:181` — a failed wait spins → panic; udp.md gains *A wait that fails ends the process*.
- [ ] `endpoint_core/mod.rs:486` — conditioner drain bypasses `HOLD_BATCH` → pop at most the batch's room. Test: a conditioner holding `HOLD_BATCH + 10` due datagrams leaves `HoldRest.datagrams == 10` after one hold.

##### Batch 4 — Docs, tests and small costs (R4, minor)
Files: `docs/design/11-net-stack/transport.md`, `net-port-map/{Cargo.toml,src/*/tests.rs}`, `net-port-map/src/router_http/mod.rs`, `net-bytes/src/reader/mod.rs`, `net-packets/src/endpoint_runtime/mod.rs`, `net-endpoint/src/{endpoint/mod.rs,packet_session_link.rs}`.
- [ ] `transport.md:79` — `SEND_WINDOW` → the channel's count of messages (`ChannelSetup::max_messages`); the document was wrong.
- [ ] A seeded mutation test (`net_bytes::internals::Mutations`, seeds fixed) for `PcpReply::decode`, `PcpAnnounce::decode`, `NatPmpMap::decode{,_address}`, `XmlElement::parse`, `SsdpHeaders`, and `RouterHttp::head/body`: none panics on 4,096 mutations of each valid fixture. `net-port-map` gains the dev-dependency `campfire-net-bytes` with `internals`: a workspace crate it already builds through `campfire-net-core`, so no package enters the lockfile and the layering is unchanged.
- [ ] `router_http/mod.rs:100,166` — reparse per read → resumable `ChunkedBody`. Test: a 3-chunk body split at every byte boundary gives the same body.
- [ ] `reader/mod.rs:98` — `split_len` → `copy_to_slice`. The existing varint tests cover it.
- [ ] `Arc<EndpointRuntime>` over `Arc<SharedCore>` → `EndpointRuntime: Clone`, with a `Weak<SharedCore>` closer for `PacketSessionLink`.

#### 6. Seen outside the part

- `net-messages/src/message_plugin/mod.rs:271-299` (in the part, but the defect sits in the per-type receivers it feeds, outside it): each decoded message goes to a per-type receiver whose list has the same missing bound as R1. That list is the message layer's, cleared each frame by `clear`.

### Part 12 — the importer, half A (`crates/apps/import/src/`: `zero_hour/{stages,rules,modifiers,loss,install,write}`, `zero_hour/{mod,error,archive_path,samples,tests}.rs`, `gltf`, `texture`, `pose`, `quaternion.rs`, `command_line`, `main.rs`, `lib.rs`)

Paths below are from `source/`; `import/` stands for `crates/apps/import/src/`.

#### 1. Summary

The half is in good health where it is generic: `gltf`, `texture`, `pose` and `quaternion.rs` name no game, depend only downward (`gltf → pose → quaternion`; `texture` stands alone), and check untrusted headers with care. No shared ownership anywhere in the part. No module cycle at the level of `zero_hour/*` or among the stages. The stage pipeline follows the design's typestate of names (`ImportNames → ProductionNames → ProjectileNames → ImportedTypes`), its `Stores` and its checked merges of modifiers and actions. Root causes of what is wrong:

1. **The writer is also a stage.** `write/game_write/mod.rs` (1596 lines) runs the pipeline and also holds conversions: the HUD's marks, radar, power bar, perk pages, selection sets, the effects' ground, treads and tracks, and the translation of the map stage's drop lists into losses.
2. **Losses carried in result fields.** The map stage returns 11 kinds of drops as fields, and the writer turns them into losses by a list. The design refused exactly this shape ("a carrier of losses in each stage, merged by a list of fields").
3. **Write-side action data as untyped TOML.** Effect lists are keyed by string literals (39 sites in 23 files), compared and cloned as `TomlTable`. Texts are keyed by `String` and merged unchecked.
4. **State the code never needs.** Five `Option` layouts of `ZeroHourRules` are always `Some` in production, and exist only so tests can `Default` the rules. `UpgradeImport::module` keeps per-effect `Option`s where an enum belongs. `write_sky` makes a second `TextureWrite`, and `AiValues` is computed twice.
5. **Stage entries are asymmetric.** Entries are named `of`, `convert` or `plan`. `ProductionCx` serves one stage. Bundles such as `ContainSources` carry the names. An earlier stage (production) depends on a later one's (combat's) modules.

#### 2. Findings

##### Root cause 1 — the writer is a stage

- `import/zero_hour/write/game_write/mod.rs:463-502, 839-1018, 1110-1290, 1479-1534` — Structure/Granularity. `GameWrite` converts game data into client files: `selecting`, `promotion_mark`, `disabled_mark`, `flash_mark`, `selection_flash`, `radar_mark`, `beacon_pulse`, `power_bar`, `wreck_ground`, `tread_dust` and `track_marks`, plus the perk pages and decals in `write_panels`. That is stage work, beside the file writes and the orchestration. Two consequences:
  - The design's *A stage has one entry* does not hold for these conversions.
  - The file's only unit tests (`write/game_write/tests.rs`, 4 tests) test these conversions, not the writing.
- `import/zero_hour/write/game_write/mod.rs:242-461` — Granularity. `write` is 219 lines that thread about 25 locals. `write_maps` (238 lines, `:540`), `write_effects` (181, `:1296`) and `write_panels` (179, `:839`) mix conversion with I/O.
- `import/zero_hour/write/rules_package/mod.rs:251-574` — Granularity. `ModeImport::data` is 323 lines. It builds the params, the choices, the options, the relations, the patches, the merge of actions, the stats, the tracks and the modifiers inline.

##### Root cause 2 — losses carried in result fields

- `import/zero_hour/write/game_write/mod.rs:661-731` — Structure. Design breach of 09-zero-hour.md, *The stages give a type's sections to one store*.
  - The writer turns these fields of `MapImport`'s result into losses by a hand-written list: `scripts.{not_run,no_unit,no_type,unnamed,delivers}`, `untextured`, `dropped_waypoints`, `dropped_areas`, `lost_properties`, `dropped_labels`, `dropped_roads` and `bridges.dropped`.
  - A new drop field that this list omits loses its losses silently.
  - Each map's losses also stand in field order, not in the order of the work.
  - The code is wrong here, not the design. CONFIRMED by reading.
- `import/zero_hour/write/game_write/mod.rs:668-671` — Interfaces/Types. A map script's drop is `Dropped::of(&format!("{name}: {part}"), cause)`, which folds the map's name into the part's text. Every other per-map loss (`Waypoint`, `Area`, `Label`, `Road`, `Bridge`, `UntexturedCells`) carries `map: MapName` as a field.

##### Root cause 3 — untyped write-side actions and texts

- `import/zero_hour/stages/**` — Code/Types. 39 literal effect-list keys (`"on_resolve"`, `"on_hit"`, `"on_end"`, `"on_channel_tick"`) in 23 files, e.g.:
  - `stages/laid_field.rs:92`
  - `stages/combat_import/imported_weapon.rs:186,194`
  - `stages/production_import/power_strike.rs:245,367,378,397`
  - `stages/production_import/mod.rs:223,244`

  The engine already has the one list, `ActionKeys::LISTS` (`crates/capabilities/core/actions/src/action_keys.rs:107`). A misspelt key compiles, and only the import's load check can find it.
- `import/zero_hour/write/rules_package/mod.rs:519-525` — Resources/RAM. Every crate, crush, modifier, death, start and release action table is `.clone()`d into `merged_actions`, although the stage results are dead after `data`. Each action's table is copied once per import: small, but a needless second copy of every action.
- `import/zero_hour/stages/upgrade_import/mod.rs:271-277` — Types. Two minefield starts are compared as `TomlTable`s (`held != &start.table`), i.e. through their serialized form rather than their data.
- `import/zero_hour/stages/{production_import/mod.rs:90, panel_import/mod.rs:83, layout_import/mod.rs:40}` and `write/game_write/mod.rs:196` — Types. Texts are `BTreeMap<String, TextPattern>` keyed by a `TextId`'s text. Each consumer then calls `TextId::new(&id).expect(..)` (`production_import/mod.rs:1013,1236`, `panel_import/mod.rs:355`, `game_write/mod.rs:681`).
- `import/zero_hour/write/rules_package/mod.rs:656-666` — Correctness/Reuse. `mode_text` writes five maps' texts with no check that their ids are disjoint. Disjointness rests on prefix conventions (`map-`, `label-`, `tip-action-`, `caption-`, the action message), whereas actions merge through one asserted insert (*Actions merge by one checked insert*). PLAUSIBLE as a latent bug. A duplicate id writes one Fluent message twice; to confirm, check what the client's Fluent bundle does with an overriding message.

##### Root cause 4 — states the code never needs

- `import/zero_hour/rules/zero_hour_rules.rs:87-98`, `write/game_write/mod.rs:1047-1093` — Types. `end_layouts`, `shell_layouts`, `control_bar`, `chat_layout` and `diplomacy_layout` are `Option`s that `ZeroHourRules::read` always fills. `GameWrite::write` is called only after `read` (`zero_hour/mod.rs:104-105`), so the five `if let Some` branches have no `None` path anywhere. The doc comment "of a test's rules, which read no layout" describes no caller. The `Option`s exist only so `ZeroHourRules: Default` serves the 123 stage-test constructions. CONFIRMED by reading.
- `import/zero_hour/stages/upgrade_import/mod.rs:380-911` — Types/Granularity. `UpgradeImport::module` is 532 lines. It computes `drone`, `spy`, `granted`, `unpaused`, `player`, `rods` and `replacement` as separate `Option`s, at most one of which a module's effect can set. It then matches the effect again (`:640-688`), with two `unreachable!` arms (`:645`, `:682`) that rely on a filter in another function (`:252-256`) and on the early return for `LocomotorSet` (`:432`).
- `import/zero_hour/write/game_write/mod.rs:823` — Simplicity. `write_sky` builds a second `TextureWrite::new(self.install, self.art)` to call `sky`, which reads no state. `self.textures.sky(&paths)` is the one route.
- `import/zero_hour/write/game_write/mod.rs:559` and `stages/skirmish_ai_file/mod.rs:237` — Reuse. `AiValues::of(&ai.skirmish, &ai.human)` is computed twice from the same data: two routes to one value.
- `import/zero_hour/rules/game_time/mod.rs:21-106` — Reuse. Four copies of "check against the `Int` or `UnsignedInt` bound, then cast" (`frames_of_duration`, `of_wait`, `of_count`, `of_build_seconds`). `:10` `ms as f32` rounds above 2²⁴ ms with no stated intent.

##### Root cause 5 — stage entries and stage dependencies

- `import/zero_hour/write/game_write/mod.rs:257-361` — Interfaces/API symmetry. Against the design's *A stage has one entry*, the entries are named three ways for the same role:
  - `of`: Combat, Veterancy, Energy, Limit, Science, Contain, Production, Beacon.
  - `convert`: Decoy, Upgrade, Propaganda, Horde, Heal, Drone, Stealth, Crate, SkirmishAiFile.
  - `plan`: Crate, WeaponEnd, Ejection, Upgrade, Drone.

  `convert` returns a result (Heal, Drone, Upgrade, Crate) as often as it returns nothing (Decoy, Propaganda, Horde, Stealth). The parameters vary just as much:
  - Production alone takes `ProductionCx` (`stages/production_cx.rs`).
  - `ContainSources` carries `names` (`:344-349`).
  - `BeaconImport::of` and `CrateImport::plan` take `&mut stores.losses` instead of the stores.
  - `StealthImport::convert` takes `&game.names` instead of the rules.
- `import/zero_hour/stages/production_import/{mod.rs:41-42, power_strike.rs:23, gunship_run.rs:220,237, strike_list.rs:407,530, ability_import.rs:135,784, power_import.rs:1154}` — Dependencies. Production, which runs first, imports combat's modules: `converted_shot`, `strike_detonations`, `death_fire::Detonation`, and `CombatImport::{payload_id, shell_id, fired_lock}`. These rerun `ConvertedWeapon::of` (377 lines) for the weapons combat converts again later. That gives two routes to "this weapon converts as this form". They agree today only because both call one function with one key.

##### Resources

- `import/zero_hour/mod.rs:249-253`, `install/mod.rs:326-332`, `install/game_version.rs:230-249` — I/O. `open_among` hashes every archive in full before `identify` compares the set of names. The set of names alone settles `Missing` and `Extra`, and those are the common refusals for a modded or partial install. A refused install reads its whole size (the install's gigabytes, per `Install::hashed`'s doc) before it can say why.
- `import/gltf/glb_builder/mod.rs:427-478` — RAM/compute. `encode` copies each run into `buffer`, then copies `buffer` into `out`, so the binary is copied twice and three copies of a model's binary are live at the peak. Over the import's ~0.7 GiB of models (09-zero-hour.md, The converted models stay in memory until the write), that is ~1.4 GiB of `memcpy` and one model's worth of extra peak. Low.
- `import/zero_hour/write/game_write/texture_write.rs:140-153` and `mod.rs:1539-1563` — Compute. Textures are decoded, mip-filtered and encoded on one thread, and models are written on one. The design measures the write at 11.2 s and refuses a parallel write for at most 4 s of CPU (*A check keeps an unchanged import*). Noted only, not proposed.

##### Correctness

- `import/zero_hour/stages/heal_import/mod.rs:337-345` — Bug. `(0.0..=u32::MAX as f32).contains(&ms)`: `u32::MAX as f32` is 2³² exactly, so `ms = 4294967296.0` passes and `ms as u32` saturates to `u32::MAX` instead of giving `BadNumber`. The lint reason ("within a u32") is false at that point. `converted_weapon.rs:815` gets the same bound right, exclusive. CONFIRMED (a boundary, 1 ms).
- `import/zero_hour/mod.rs:278-300` — Bug. The load check of the written mode runs only `if let Some(first) = written.maps.first()`. An import of no maps writes `data/mode.toml`, `units.toml`, the manifest and the texts with no load ever checking them. CONFIRMED by reading. It is reached only by an install of no listed map, such as a mod.
- `import/zero_hour/stages/science_import/mod.rs:77-106` (`:89` `button.sciences.first()`) — Bug. The game buys the first science of a button the player lacks and can afford (`ControlBarCommandProcessing.cpp:864-878`). A perk page takes the button's first science alone, so the rest of a multi-science button cannot be learned from the panel, and no loss is written. `ScienceImport::of` (`:179-185`) does declare all of them, so the perks exist but have no button. PLAUSIBLE: the fixtures use one science per button. To confirm, find a `PURCHASE_SCIENCE` button with more than one `Science` in the install's `CommandButton.ini`.
- `import/texture/tga_file.rs:62-65` — Coverage bug. Image type 10 (run-length true color) is refused with `TgaType`, which stops the whole import through `ZeroHourError::Texture` (`write/game_write/texture_write.rs:197-205`). The game's `Targa::Load` decodes it (`Core/Libraries/Source/WWVegas/WWLib/TARGA.cpp:429-430`, `DecodeImage`). PLAUSIBLE: the retail check imports, so retail holds none. A mod's RLE TGA fails the import where the game shows it.

##### Tests

- `import/zero_hour/write/game_write/mod.rs:783-833` — Gaps.
  - No test in the crate reaches `write_weather` or `write_sky`, or their losses (`ImportLoss::Weather`, `ImportLoss::Sky`, a missing sky or snow texture). The only snow test is the map format's parse (`format/map/map_file/tests.rs:65`).
  - The no-map load path (Correctness above) has no test.
  - The perk pages are tested only on single-science buttons (`zero_hour/tests.rs:1465`).
- `import/zero_hour/write/game_write/tests.rs` — Setup. Its four tests test HUD conversions through `GameWrite::power_bar` and its siblings. They move with root cause 1.

Dropped after weighing:

- `Install::read`'s `fstat` per read: ~10⁴ syscalls per import, milliseconds.
- `LossLog`'s second copy of each loss in `seen`: a few thousand small values.
- `TypeName::of` rebuilt per object per stage: ~10⁵ short allocations on a cold path.
- The 77-string `AiCall::RUN` scan: the kinds are an outside format's identifiers passed on to the Rhai bot.
- `MipChain`'s `Vec<Vec<u8>>`: cold, one per texture.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| (none in the part) | — | grep of `Rc`, `Arc`, `RefCell`, `Mutex`, `RwLock`, `OnceLock`, `LazyLock`, `OnceCell`, `static mut`, `thread_local!` and `Cell<` over every file of the part finds no hit outside tests | — |
| `import/main.rs:90-91` `static ALLOCATOR: CountingAllocator` | global the outside world forces | kept: Rust takes the global allocator only as a static (cites 02-engine-core.md) | — |

`WrittenPackages::find` (`zero_hour/mod.rs:224-231`) clones `KeptSource`, an `Arc` that lives in `package-disk` (outside the part). It is kept there, because each reader holds its source.

#### 4. Proposal

##### Root causes removed

1. The writer is a stage. Fixed by stage types for the HUD, the settings and the effects' constants, and a writer that only orchestrates and writes.
2. Losses carried in fields. Fixed by the `LossLog` lent to the map stage.
3. Untyped write-side actions and texts. Fixed by a typed effect-list key in the actions crate, moved (not cloned) tables, and a checked `ModeTexts`.
4. States never needed. Fixed by `GameLayouts` beside the rules, `ModuleEffect`, one `TextureWrite`, and one `AiValues`.
5. Asymmetric entries. Fixed by `StageCx` and one verb per role, then `weapon_forms` below both production and combat.

##### Data structures

```rust
// crates/capabilities/core/actions/src/effect_list.rs   (outside the part: the one home of the keys)
/// An action's list of effects, by the key its table names it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll)]   // campfire_common's derive gives `ALL`
pub enum EffectList { OnResolve, OnHit, OnEnd, OnChannelTick }
impl EffectList {
    pub const fn key(self) -> &'static str;
}
// ActionKeys::LISTS becomes `EffectList::ALL.map(EffectList::key)`, so one list remains.
impl ActionKeys {
    /// `table(section)` with each list of `lists`; debug-asserts each list once.
    pub fn table_with<K: KindSection + Serialize>(
        &self, section: &K, lists: impl IntoIterator<Item = (EffectList, TomlValue)>,
    ) -> TomlTable;
}
```

Invariant: no importer site spells a list key; `table_with` is the only way to put one in a table.

```rust
// import/zero_hour/rules/game_layouts.rs   (new; fields leave ZeroHourRules)
/// The window layouts the write converts, read once beside the rules.
#[derive(Debug)]
pub(crate) struct GameLayouts {
    pub(crate) end: EndLayouts,
    pub(crate) shell: ShellLayouts,
    pub(crate) bar: BarLayouts,
    pub(crate) chat: ArchiveLayout,
    pub(crate) diplomacy: ArchiveLayout,
}
impl GameLayouts {
    pub(crate) fn read(install: &Install, templates: &PlayerTemplateIni) -> Result<Self, ZeroHourError>;
}
```

Invariant: a write always has every layout, enforced by the non-`Option` fields. `ZeroHourRules` keeps `Default` for the stage tests, without `end_layouts`, `shell_layouts`, `control_bar`, `chat_layout` or `diplomacy_layout`.

```rust
// import/zero_hour/stages/stage_cx.rs   (replaces production_cx.rs)
/// What a stage reads and gives as it runs: the rules, the type names in its place's state, the stores.
#[derive(Debug)]
pub(crate) struct StageCx<'r, 'a, N> {
    pub(crate) rules: &'r ZeroHourRules,
    pub(crate) names: N,                 // &mut ImportNames<'r>, &mut ProductionNames<'r>, &ProjectileNames<'r>
    pub(crate) stores: &'a mut Stores,
}
```

Rule:
- A stage with a result has `X::of(cx: StageCx<..>, earlier: &Earlier..) -> Result<X, ZeroHourError>`.
- A unit-type stage has `X::convert(cx) -> Result<(), ZeroHourError>`.
- A name reservation has `X::plan(rules, names)`.

No `XSources` struct carries `names` or `losses`.

```rust
// import/zero_hour/stages/hud_import/mod.rs   (new; takes GameWrite's conversions, with tests.rs)
/// The HUD, the perk panel and the selection's sets of the game's data.
#[derive(Debug)]
pub(crate) struct HudImport {
    pub(crate) hud: HudFile,          // control_bar, chat and diplomacy filled by the layouts' write
    pub(crate) perks: PerksFile,
    pub(crate) shortcuts: ShortcutImport,
}
impl HudImport {
    pub(crate) fn of<F: Fn(&str) -> Option<ArchivePath>>(
        cx: StageCx<'_, '_, &ProductionNames<'_>>, panel: &mut PanelImport,
        imported: ImportedPanels<'_>, looks: &mut BTreeMap<DeclaredName, ClientUnit>, texture: F,
    ) -> Result<Self, ZeroHourError>;
    // private: promotion_mark, disabled_mark, flash_mark, selection_flash, radar_mark,
    // beacon_pulse, power_bar: moved unchanged from GameWrite.
}

// import/zero_hour/stages/settings_import.rs   (new)
/// The client's files that the game's data gives whatever the units.
#[derive(Debug)]
pub(crate) struct SettingsImport { pub(crate) camera: CameraFile, pub(crate) picking: PickingFile,
    pub(crate) selecting: SelectingFile, pub(crate) colors: ColorsFile, pub(crate) fog: FogFile }
impl SettingsImport { pub(crate) fn of(rules: &ZeroHourRules, colors: &ColorChoice) -> Result<Self, ZeroHourError>; }

// import/zero_hour/stages/effect_settings.rs   (new)
/// The effects' constants of the game: the wrecks' ground, the treads' dust and their tracks.
#[derive(Debug)]
pub(crate) struct EffectSettings { pub(crate) wrecks: WreckGround, pub(crate) treads: TreadDust, pub(crate) tracks: TrackMarks }
impl EffectSettings { pub(crate) fn of(rules: &ZeroHourRules) -> Self; }
```

```rust
// import/zero_hour/types/mode_texts.rs   (new, beside TextPattern)
/// The mode's texts by their ids, each id once.
#[derive(Debug, Default)]
pub(crate) struct ModeTexts(BTreeMap<TextId, TextPattern>);
impl ModeTexts {
    /// Takes `pattern` under `id`; the same pattern again is the one text; another is a logic
    /// error (assert), as each stage's ids carry their own prefix.
    pub(crate) fn insert(&mut self, id: TextId, pattern: TextPattern);
    pub(crate) fn iter(&self) -> btree_map::Iter<'_, TextId, TextPattern>;
}
/// Merges by `insert`, so a stage's texts join by `texts.extend(stage.texts)`.
impl Extend<(TextId, TextPattern)> for ModeTexts;
impl IntoIterator for ModeTexts;            // moves out, for the merge
impl<'a> IntoIterator for &'a ModeTexts;    // as `iter`
```

This replaces every `texts: BTreeMap<String, TextPattern>` (production, panel, layouts, `WrittenMaps`, and `CueImport` outside the part), and the `TextId::new(..).expect` calls go with it.

```rust
// import/zero_hour/stages/upgrade_import/module_effect.rs   (new)
/// What one upgrade module's effect converts to, one case per effect that needs more than a modifier.
#[derive(Debug)]
enum ModuleEffect {
    Drives(UpgradedSet),
    Spy { spy: UpgradeSpy, spies: Vec<SpyData> },
    Grants(DeclaredName),                // the science's perk
    Unpauses(DeclaredName),              // the power's action
    Costs(PlayerCostChange),
    Rods(PlantRods),
    Replaces(TypeName),
    Spawns(TypeName),                    // a drone
    Plain { name: String, modifier: ImportedModifier },
}
impl ModuleEffect {
    /// None for a heal, which the heals' stage converts, and for an unpause of a power that starts
    /// unpaused; why the import drops it.
    fn of(sources: ModuleSources<'_>, holder: ModuleHolder<'_>, module: &IniUpgradeModule)
        -> Result<Option<Self>, UpgradeDropCause>;
}
```

Invariant: one effect per module, enforced by the enum. The filter at `upgrade_import/mod.rs:252` and the `unreachable!` arms go.

```rust
// import/zero_hour/install/mod.rs   (added)
impl Install {
    /// Each archive's and loose file's path, in load order, unhashed.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str>;
}
// import/zero_hour/install/game_version.rs   (changed)
impl GameVersion {
    /// The versions whose file set is `names`; `UnknownVersion` naming the first difference of
    /// the first version when none is.
    pub(crate) fn candidates<'a>(names: impl IntoIterator<Item = &'a str>, known: &'static [Self])
        -> Result<Vec<&'static Self>, ZeroHourError>;
    // identify(&[HashedGameFile], candidates) is unchanged otherwise.
}
```

```rust
// import/zero_hour/error.rs   (changed)
ZeroHourError::Load { map: Option<MapName>, error: Box<LoadError> }   // None: the mode's own load
```

```rust
// import/zero_hour/stages/weapon_forms/   (later batch; new home of what production and combat share)
// moved from combat_import: converted_weapon.rs, weapon_key/, converted_shot.rs, converted_shots.rs,
// strike_detonations.rs, death_fire::Detonation; and
pub(crate) struct WeaponForms;   // unit type
impl WeaponForms {
    pub(crate) fn payload_id(weapon: &str, rules: &ZeroHourRules) -> Option<DeclaredName>;
    pub(crate) fn shell_id(weapon: &str, rules: &ZeroHourRules) -> Option<DeclaredName>;
    pub(crate) fn fired_lock(object: &IniObject, rules: &ZeroHourRules) -> Option<WeaponSlot>;
}
```

Kept unchanged:
- `Stores`, `LossLog`, `ModeModifiers`, `ImportedModifier`, `TextureWrite` (with `sky` taking `&self`), `GlbBuilder`'s API, `TgaFile`'s API, `RigidPose`, `Quaternion`, `ArchivePath`, `ClaimedNames`, `ImportName` and `TypeName`.
- `ModeImport`, except that it takes owned action tables.

##### Ownership graph

```
main                                                    ownership
└─ owns ZeroHour
   ├─ owns Install
   │  ├─ owns Vec<Archive> (InputRanges, open once)
   │  └─ owns BTreeMap<ArchivePath, Located>
   └─ borrows &'static GameVersion

ZeroHour::write (stack)
├─ owns WrittenPackage (rules)
├─ owns ZeroHourRules
├─ owns GameLayouts                         (new; was 5 Options in ZeroHourRules)
└─ owns GameWrite<'r>
   ├─ borrows &Install, &ZeroHourRules, &GameLayouts   (for the write)
   ├─ owns PackageWriter
   └─ owns TextureWrite<'r>                 (the one; write_sky borrows it)

GameWrite::write (stack, in pipeline order; each dropped after its last reader)
├─ owns Stores { Additions, ModeModifiers, LossLog }   — lent &mut to one stage at a time
├─ owns SettingsImport → written, dropped
├─ owns Looked { ImportedLooks, ImportNames, ConvertedModels, ModelAssets }
├─ owns WrittenMaps { .., texts: ModeTexts }
├─ owns ProductionImport, CombatImport, … (stage results)
├─ owns HudImport → hud written after the layouts
├─ owns EffectSettings → moved into EffectsFile
└─ owns ModeTexts (merged from the stages by move)
```

No thread boundary in the part. `Install::hashed` borrows `&Archive` into `campfire_threads::Parallel::map_job` workers, which are scoped. Its results cross back by value.

##### Call graph

```
main
└─ ZeroHour::open(&Path) -> Result<ZeroHour, ZeroHourError>                    zero_hour/mod.rs
   ├─ Install::open(&Path) -> Result<Install, ZeroHourError>                   [I/O: dir walk, .big headers]
   ├─ GameVersion::candidates(Install::names(), KNOWN) -> Result<Vec<&GameVersion>, ZeroHourError>   (new, no I/O)
   └─ GameVersion::identify(&Install::hashed()?, &candidates) -> Result<&GameVersion, ZeroHourError> [I/O: every archive once, parallel]

ZeroHour::write(&self, &Path) -> Result<Imported, ZeroHourError>
├─ ZeroHour::write_rules(&Path) -> Result<WrittenPackage, ZeroHourError>      [I/O]
├─ ZeroHourRules::read(&Install) -> Result<ZeroHourRules, ZeroHourError>      [I/O]
├─ GameLayouts::read(&Install, &PlayerTemplateIni) -> Result<GameLayouts, ZeroHourError>  (new) [I/O]
├─ GameWrite::new(..).write() -> Result<GameWritten, ZeroHourError>
│  ├─ SettingsImport::of(&ZeroHourRules, &ColorChoice) -> Result<SettingsImport, _>; writer.write ×5  [I/O]
│  ├─ GameWrite::look_units(&mut Stores) -> Result<Looked, _>
│  ├─ GameWrite::write_maps(..) — per map: MapImport::new(&file, sources, &mut LossLog) (losses inside) [I/O]
│  │  └─ GameWrite::write_sky → TextureWrite::sky(&self, ..)                   [I/O]
│  ├─ stages, each X::of(StageCx{..}, earlier..) or X::convert(StageCx{..}) or X::plan(rules, names)
│  ├─ HudImport::of(StageCx, &mut PanelImport, ImportedPanels, &mut looks, texture) -> Result<HudImport, _>  (new)
│  ├─ GameWrite::write_layouts(&GameLayouts, ShellSources, &mut HudImport, &mut LossLog) -> Result<ModeTexts, _> [I/O]
│  ├─ GameWrite::write_effects(..) uses EffectSettings::of(&ZeroHourRules)    [I/O]
│  ├─ GameWrite::write_models / TextureWrite::write_rest                       [I/O]
│  └─ GameWrite::write_mode(ModeImport (owned tables), &WrittenUnits, ModeTexts) [I/O]
│     ├─ ModeImport::data(self) -> String
│     │  └─ merged_actions(impl IntoIterator<Item = (DeclaredName, TomlTable)>)  (moved, no clone)
│     └─ rules_package::mode_text(&ModeTexts) -> String
├─ ModeRead::found(&WrittenPackages, game, &[rules]) -> Result<ModeRead, StoreError>   (always; error → Load{map: None})
└─ ModeRead::on(Some(map)) for each map -> Result<ModePackages, LoadError>     (error → Load{map: Some})

stage table writers, e.g. LaidField::death_table(&ActionKeys) -> TomlTable
└─ ActionKeys::table_with(&K, [(EffectList::OnResolve, TomlValue::of(..))]) -> TomlTable   (campfire-actions)

GlbBuilder::encode(self) -> Vec<u8>     header, JSON chunk, then each run copied once into `out`
TgaFile::read(&[u8], TgaAlpha) -> Result<TgaFile, TextureError>   types 2 and 10 (RLE decoded into `rgba`)
```

##### Module layout (changes only)

```
import/zero_hour/
├─ rules/game_layouts.rs          GameLayouts                     (new)
├─ rules/zero_hour_rules.rs       ZeroHourRules − 5 Option layouts
├─ install/mod.rs                 + Install::names
├─ install/game_version.rs        + GameVersion::candidates
├─ stages/stage_cx.rs             StageCx                         (replaces production_cx.rs)
├─ stages/hud_import/{mod,tests}.rs  HudImport + helpers and tests from write/game_write
├─ stages/settings_import.rs      SettingsImport
├─ stages/effect_settings.rs      EffectSettings
├─ stages/upgrade_import/module_effect.rs  ModuleEffect
├─ stages/weapon_forms/           WeaponForms + moved converted_weapon, weapon_key, converted_shot(s),
│                                 strike_detonations, Detonation   (later batch)
├─ types/mode_texts.rs            ModeTexts
└─ write/game_write/mod.rs        GameWrite: orchestration and writes only (≈600 lines)
import/texture/tga_file.rs        + RLE decode
import/gltf/glb_builder/mod.rs    encode writes the runs once
```

The module graph after the change:
- `write → {stages, client, map, looks, types, rules, install, loss, modifiers}`.
- `stages/production_import → stages/weapon_forms ← stages/combat_import`.
- No edge from an earlier stage to a later one, and no cycle.

##### Decisions

- **Losses go to the lent log, not to fields of a result.** `MapImport::new` takes `&mut LossLog` and writes each drop with its `MapName` as it meets it. A map script's drop carries `map: MapName` as a field of its loss, like `Waypoint`. Refused: keeping the fields and a writer-side list, which 09-zero-hour.md already refused for the stages ("a carrier of losses … under which a stage left out of the list lost its losses and nothing failed"). Unity's importers take the same shape: they log warnings through the context they are lent ([`AssetImportContext.LogImportWarning`](https://docs.unity3d.com/ScriptReference/AssetImporters.AssetImportContext.LogImportWarning.html)) rather than return them.
- **An effect list's key is an enum of the actions crate.** `EffectList` and `ActionKeys::table_with` give the one spelling, and `LISTS` derives from it. Refused:
  - An importer-side constant list: a second source of the keys the actions crate reads.
  - Typed `Serialize` structs of whole actions on the write side: 09-zero-hour.md already refused write-side engine data for modifiers' read-only parts, and the tables' sections are already typed (`KindSection`).

  serde's model is to serialize typed values, not to build maps by key ([serde data model](https://serde.rs/data-model.html)).
- **Tables move into the merge.** `ModeImport` takes the stages' action maps by value, as nothing reads them after `data`. Refused: the clones, which copy every table once.
- **Texts merge by one checked insert.** `ModeTexts` keys by `TextId` and asserts a new id, or the same text, in every build, the same rule as *Actions merge by one checked insert*. Refused: the unchecked `flatten()`, under which a duplicate id writes one message twice. Fluent's own `FluentBundle::add_resource` reports an overriding message as an error ([fluent-bundle docs](https://docs.rs/fluent-bundle/latest/fluent_bundle/bundle/struct.FluentBundle.html#method.add_resource)).
- **The layouts stand beside the rules.** `GameLayouts` is read by `ZeroHour::write` and borrowed by `GameWrite`, so a write has every layout by its type. Refused: `Option` fields whose `None` no production path makes, which exist only so `Default` serves stage tests ("make illegal states unrepresentable"). Stage tests keep `ZeroHourRules::default()`.
- **The writer orchestrates; conversions are stages.** `HudImport`, `SettingsImport` and `EffectSettings` are stage types with one entry each (09-zero-hour.md, A stage has one entry), and `GameWrite` keeps the order, the stores and the writes. Refused: a trait of stages, as the design refused it, since there is no dispatch to share.
- **One context for every stage.** `StageCx<N>` generalizes `ProductionCx` to the design's triple (rules, names in their state, stores). The verbs carry meaning: `of` for a result, `convert` for a unit type, `plan` for a reservation of names. Refused: per-stage `XSources` bundles that carry names or losses, which make the same triple three shapes.
- **One `UpgradeImport::module` effect enum.** `ModuleEffect::of` matches the module's effect once, and `None` covers the heals' and the already-unpaused cases. Refused: parallel `Option`s and `unreachable!` arms whose safety lives 400 lines away.
- **Names before hashes.** `GameVersion::candidates` compares the set of names, which costs no read, then `identify` hashes. The same cheap-check-first rule runs rsync's quick check ([rsync(1)](https://download.samba.org/pub/rsync/rsync.1), "quick check … size or last-modified time") and git's index stat check ([racy-git](https://git-scm.com/docs/racy-git)). Refused: also comparing sizes, which would need the known versions' sizes recorded beside their hashes for a small further gain. That is my own judgment, a cheap choice to undo.
- **A GLB is written in one pass.** `encode` reserves the total, writes the header, then the JSON chunk, then each run from its 4-byte boundary, straight into `out`, as the chunk layout permits ([glTF 2.0 GLB format](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#glb-file-format-specification)).
- **The TGA reader takes run-length true color.** Image type 10 is decoded into the same `rgba`, as TGA 2.0 specifies it and as WWLib's `Targa::DecodeImage` reads it ("The importer takes a game's data as it is"). Refused: a loss per file, which drops what the game draws.
- **A multi-science purchase button is a loss now, a ladder later.** `ScienceImport` writes a loss for each `PURCHASE_SCIENCE` button that lists more than one science, naming the sciences after the first, whatever the install holds, so no drop is silent. The ladder that learns the first science held back, as `ControlBarCommandProcessing.cpp:864-878` does, is a general option of the perk panel (AGENTS.md: a capability serves every game) and goes to the issue log as a parity gap, taken by the slice that needs it. Refused: the first science alone, silently (now); counting such buttons in the install before deciding, which changes nothing: the loss is right at a count of zero as at any other.
- **Parallel texture conversion, not now.** 09-zero-hour.md measures the write at 11.2 s, of which a parallel write saves at most 4 s of CPU, and the check keeps an unchanged import. A change waits for a profile of the write.

#### 5. Plan

Each batch leaves `cargo xtask check` and `cargo xtask test --in campfire-import` green. A batch that moves the fixture fingerprint re-blesses it, with `OUTPUT_VERSION` raised where the output changes.

##### Batch 1: bugs, and the load check of every import
Files: `import/zero_hour/stages/heal_import/mod.rs`, `import/zero_hour/mod.rs`, `import/zero_hour/error.rs`, `import/zero_hour/tests.rs`
- [ ] `heal_import/mod.rs:337` — an inclusive 2³² bound lets a saturating cast through. Make it exclusive, `(0.0..4_294_967_296.0).contains(&f64::from(ms))`, as in `converted_weapon.rs:815`. Extend `heal_import/tests.rs` with the case at 2³².
- [ ] `zero_hour/mod.rs:278-300` — an import of no maps is never load-checked. Always run `ModeRead::found`, then `on` for each map; `ZeroHourError::Load { map: Option<MapName>, .. }`. Add a test of an install whose maps the game lists none of.

##### Batch 2: losses through the lent log
Files: `import/zero_hour/write/game_write/mod.rs`, `import/zero_hour/map/map_import/mod.rs` (other part), `import/zero_hour/map/map_scripts/mod.rs` (other part), `import/zero_hour/loss/import_loss.rs`, `import/zero_hour/loss/map_script_drop_cause.rs`
- [ ] `game_write/mod.rs:661-731` — the writer translates `MapImport`'s drop fields. `MapImport::new(&file, sources, losses)` writes each loss with its `MapName`; the fields `untextured`, `dropped_*`, `lost_properties`, `bridges.dropped` and `scripts.{not_run,…}` go.
- [ ] `game_write/mod.rs:668-671` — the map's name is folded into `Dropped`'s text. Add `ImportLoss::MapScript { map: MapName, dropped: Dropped<MapScriptDropCause> }`.
- [ ] Add a test of a map's drops in the order met, on the fixture map: extend `zero_hour/tests.rs:177`.

##### Batch 3: typed effect lists and moved tables
Files: `crates/capabilities/core/actions/src/{effect_list.rs, action_keys.rs, lib.rs}` (other part), the 23 importer files that spell a list key, `import/zero_hour/write/rules_package/mod.rs`, `import/zero_hour/stages/upgrade_import/mod.rs`
- [ ] 39 literal list keys. Each becomes `ActionKeys::table_with(section, [(EffectList::…, value)])`.
- [ ] `rules_package/mod.rs:519-525` — every table is cloned into the merge. `ModeImport` takes the action maps by value (`std::mem::take` from each stage's result at `game_write/mod.rs:417`), and `merged_actions` takes `(DeclaredName, TomlTable)`.
- [ ] `upgrade_import/mod.rs:271-277` — starts are compared as tables. Compare the start's typed effect, keeping the `TomlTable` only for the write.

##### Batch 4: `ModeTexts`
Files: `import/zero_hour/types/mode_texts.rs` (new), `import/zero_hour/stages/{production_import/mod.rs, panel_import/mod.rs, layout_import/mod.rs, shell_import/setup_import.rs}`, `import/zero_hour/client/cue_import/mod.rs` (other part), `import/zero_hour/write/{game_write/mod.rs, rules_package/mod.rs}`
- [ ] `texts: BTreeMap<String, TextPattern>` (four stage results and `WrittenMaps`) becomes `ModeTexts`, which removes the `TextId::new(..).expect` re-parses.
- [ ] `rules_package/mod.rs:656` — `mode_text` merges unchecked. It takes one `ModeTexts`, merged by `extend`. Extend `rules_package/tests.rs:419` with the logic-error case, a `#[should_panic]` beside `two_stages_actions_of_one_id_are_a_logic_error`.

##### Batch 5: `GameLayouts`, one `TextureWrite`, one `AiValues`
Files: `import/zero_hour/rules/{game_layouts.rs (new), zero_hour_rules.rs, mod.rs}`, `import/zero_hour/mod.rs`, `import/zero_hour/write/game_write/mod.rs`, `import/zero_hour/stages/skirmish_ai_file/mod.rs`
- [ ] `zero_hour_rules.rs:87-98` — five `Option` layouts. Move them to `GameLayouts`, read in `ZeroHour::write`, borrowed by `GameWrite`; the `if let Some` branches at `game_write/mod.rs:1047-1093` go.
- [ ] `game_write/mod.rs:823` — a second `TextureWrite`. Use `self.textures.sky(&paths)`.
- [ ] `game_write/mod.rs:559` and `skirmish_ai_file/mod.rs:237` — `AiValues` computed twice. Compute it once in `GameWrite::write` and pass it to `write_maps` and through `SkirmishAiSources`.
- [ ] Test gap: a fixture map with snow and a sky, plus one whose sky picture is missing, in `zero_hour/tests.rs:1400`'s import, asserting `MapWeather`, `MapSky` and the `Sky` and `Texture` losses.

##### Batch 6: the writer orchestrates
Files: `import/zero_hour/stages/{hud_import/ (new), settings_import.rs (new), effect_settings.rs (new), mod.rs}`, `import/zero_hour/write/game_write/{mod.rs, tests.rs}`
- [ ] `game_write/mod.rs:839-1018, 1140-1290` — HUD conversions in the writer. Move them to `HudImport::of`, with `write/game_write/tests.rs`'s four tests moved to `stages/hud_import/tests.rs`.
- [ ] `game_write/mod.rs:463-502, 1110-1138` — settings conversions. Move them to `SettingsImport::of`.
- [ ] `game_write/mod.rs:1479-1534` — effects constants. Move them to `EffectSettings::of`.
- [ ] `rules_package/mod.rs:251-574` — the 323-line `data`. Split it into one private fn per section (params, choices, options, relations, patches, actions, stats or tracks), each returning its part.

##### Batch 7: `StageCx` and one verb per role
Files: `import/zero_hour/stages/{stage_cx.rs (replaces production_cx.rs), every stage's entry}`, `import/zero_hour/write/game_write/mod.rs`, the stage tests' helpers (e.g. `production_import/tests.rs`'s `Produced::of`)
- [ ] `game_write/mod.rs:257-361` — entries of three names and four shapes. Every stage takes `StageCx<N>`. `of` returns a result, `convert` belongs to a unit type, `plan` reserves names. `ContainSources`, `BeaconImport::of(.., losses)`, `CrateImport::plan(.., losses)` and `StealthImport::convert(&game.names, ..)` take the context.

##### Batch 8: `ModuleEffect`
Files: `import/zero_hour/stages/upgrade_import/{mod.rs, module_effect.rs (new), tests.rs}`
- [ ] `upgrade_import/mod.rs:380-911` — parallel per-effect `Option`s and `unreachable!` at `:645` and `:682`. Use `ModuleEffect::of`; the filter at `:252-256` goes into its `None`.

##### Batch 9: version check and formats
Files: `import/zero_hour/install/{mod.rs, game_version.rs}`, `import/zero_hour/mod.rs`, `import/gltf/glb_builder/{mod.rs, tests.rs}`, `import/texture/{tga_file.rs, error.rs}`
- [ ] `zero_hour/mod.rs:251` — every archive is hashed before the names are compared. Run `GameVersion::candidates(install.names(), known)?` first, and extend `game_version.rs`'s test with a refusal that hashes nothing (an extra or a missing name).
- [ ] `glb_builder/mod.rs:427-478` — the binary is copied twice. Write the runs straight into `out`; the existing round-trip tests in `glb_builder/tests.rs` pin the bytes.
- [ ] `tga_file.rs:62-65` — RLE is refused. Decode image type 10. Add a test of an RLE TGA that equals its raw twin texel for texel, and the error cases: a run past the image, and data that ends early.

##### Batch 10: shared weapon forms
Files: `import/zero_hour/stages/{weapon_forms/ (new), combat_import/*, production_import/*}`
- [ ] `production_import/mod.rs:41-42` and others — an earlier stage depends on a later stage's modules. Move `converted_weapon`, `weapon_key`, `converted_shot(s)`, `strike_detonations`, `Detonation` and `payload_id`/`shell_id`/`fired_lock` into `stages/weapon_forms/`.

##### Batch 11: multi-science buttons
Files: `import/zero_hour/stages/science_import/{mod.rs, tests.rs}`, `import/zero_hour/loss/import_loss.rs`, `.notes/ISSUES.md`
- [ ] `science_import/mod.rs:89` — the first science alone, silently — a new `ImportLoss` case naming the button and the sciences after its first, in the names `ScienceImport` already resolves, for each button of more than one science. Test: a fixture button of two sciences gives the page the first and the loss the second. An issue-log entry under **Progression** names the missing ladder.

#### 6. Seen outside the part

- `import/zero_hour/client/cue_import/mod.rs:92` — a caption's loss folds the map's name into `Dropped`'s text (`format!("{map}: {label}")`), as `game_write/mod.rs:670` does.
- `import/zero_hour/map/map_import/mod.rs:86-134` — `MapImport` carries 11 drop fields that only the writer turns into losses (Batch 2 changes it).
- `crates/session/package-disk/src/package_writer/mod.rs:105-107` — `PackageWriter::keeps` holds the bytes of every file under `map/` for the whole write, every map's heights included, for a load check that reads one map at a time.
- `crates/capabilities/core/actions/src/action_keys.rs:107` — `ActionKeys::LISTS` is a string list with no type its readers or writers can name (Batch 3 adds `EffectList`).

### Part 13 — the importer, half B: `format`, `map`, `looks`, `types`, `client`

In this report, a path starting `zh/` means `crates/apps/import/src/zero_hour/`, from `source/`.

#### Summary

The binary parsers are in good health. The BIG, CSF, RefPack, W3D, map-chunk, WAV and MP3 readers check every read through `ByteCursor`. Every size a file states is bounded before it sizes an allocation, as the design asks (09-zero-hour.md, A size a file states has a named bound). Their layouts match GeneralsX: `w3d_file.h` structs, `Win32BIGFileSystem`, `parseCSF`, `SidesList.cpp`.

I found no CONFIRMED panic or bug. Four bugs are PLAUSIBLE: a script heal is missing, non-finite INI reals reach saturating casts, there are divergences in the BIG entries, and a river is dropped silently.

The debt is structural, with five root causes:

1. Names stay strings past the parse: script kinds, chunk names, and 22 hand-written name tables.
2. The object INI reader keeps two sources of truth, a `ReadBlock` tag and an `Option` field, held together by about 140 `expect`s.
3. Parsed data represents illegal states: a `ScriptParam` kind tag with every field, `"<none>"` and `""` sentinels for absence, and two encodings of identifiers.
4. INI reals are not checked to be finite, and saturating `as` casts consume them.
5. Several functions run from 200 to 860 lines.

#### Findings

##### RC1 — Names stay strings past the parse (AGENTS.md: "A name is resolved once", "No data in strings")

- **F1 [Interfaces]** `zh/format/map/map_script_list/map_script.rs:47`: `MapScriptCall.kind: String` carries the game's internal name all the way into `map`.
  - `zh/map/map_scripts/mod.rs` resolves it by a linear search of `RUN: [RunKind; 236]` (`:1706`).
  - It lowercases the kind again at `:1294`, `:1539`, `:1693` and `:2169`, and at `zh/map/map_scripts/scene_stage/mod.rs:172`, allocating a `String` per call each time. It also compares with `eq_ignore_ascii_case` at `:2136`.
  - About 40 string constants for kinds sit at `:925-1164`.
  - A typo in any of these is not a compile error. It silently becomes "not run".
- **F2 [Structure]** What the importer knows about a kind is split in two:
  - its parameter types are in `RUN` (`zh/map/map_scripts/mod.rs:586-900`);
  - its old-file healing is in `MapScriptCall::completed` (`zh/format/map/map_script_list/map_script.rs:55`), matched on a second copy of the uppercase names.
  - That makes two tables keyed by one name that can drift apart, and F3 shows they already have.
- **F3 [Correctness, PLAUSIBLE]** The importer heals only the camera actions. `ScriptAction::ParseAction` heals more (GeneralsX `GeneralsMD/Code/GameEngine/Source/GameLogic/ScriptEngine/Scripts.cpp:2471-2575`):
  - `TEAM_FOLLOW_WAYPOINTS`: 2 parameters become 3, adding a Boolean.
  - `SPEECH_PLAY`: 1 becomes 2, with the default **true**.
  - `MAP_REVEAL_AT_WAYPOINT` and `MAP_SHROUD_AT_WAYPOINT`: 2 become 3, adding a Side.
  - `MAP_REVEAL_ALL`, `MAP_REVEAL_ALL_PERM`, `MAP_REVEAL_ALL_UNDO_PERM` and `MAP_SHROUD_ALL`: 0 become 1, adding a Side.
  - `NAMED_SET_ATTITUDE` and `TEAM_SET_ATTITUDE`: an `INT` parameter is retyped as `AI_MOOD`.
  - `SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST`: a Side is prepended.
  - `SKIRMISH_BUILD_BASE_DEFENSE_FRONT`: becomes `..._FLANK` according to its parameter.
  - The condition `SKIRMISH_SPECIAL_POWER_READY` is healed too (`:1710-1721`).

  All of these but the two skirmish actions are run kinds (`zh/map/map_scripts/mod.rs:739-808`). A call with an old parameter count or type fails the length and type check at `zh/map/map_scripts/mod.rs:1718-1719`, and that refuses the **whole map** with `MapError::ScriptParam`; the game plays such a map. Even if the camera heal were simply extended, `SPEECH_PLAY` needs the default 1, not 0. I rate it PLAUSIBLE because I did not establish whether any installed or user map holds such a call. The Zero Hour check passes on the maps it imports.
- **F4 [Interfaces]** Chunk names are compared as byte strings at each chunk: `ChunkFile::name_of(names, &chunk)? == b"Condition"`, `b"ScriptAction"`, `b"ScriptActionFalse"` (`zh/format/map/map_script_list/map_script.rs:126,132,136`), and `kind.name().as_bytes() == name` elsewhere in `zh/format/map/`.
  - `ChunkFile` holds `names: BTreeMap<u32, &[u8]>` (`zh/format/map/chunk_file.rs`), so every chunk costs a map lookup and a byte compare.
  - The `Chunk` enum already exists. The table should be resolved once into `id → Option<Chunk>`.
  - `ChunkFile::name_of(names, chunk)` is an associated function that takes the map as a parameter, a second route beside a method on the table.
- **F5 [Code]** There are 22 hand-written `ALL` and `NAMES` tables of enums, for example:
  - `zh/format/ini/death_type.rs:39`
  - `zh/format/ini/special_power_ini.rs:88,108,130`
  - `zh/format/map/map_script_list/script_param.rs:86` (`ParamType::ALL`, 52 entries)
  - `zh/format/map/map_object/object_state.rs:63` (`PanelFlag::ALL`)
  - `zh/format/ini/time_of_day.rs:13`
  - `zh/format/ini/weapon_bonus.rs:60,96`
  - `zh/format/ini/object_ini/ini_stealth.rs:132,146`
  - `zh/format/ini/object_ini/ini_truck.rs:78`
  - `zh/format/ini/command_button_ini.rs:165`
  - `zh/format/ini/radius_cursor_type.rs:39`

  `campfire_common` already has the `NamedEnum` and `EnumAll` derives (`#[name = ".."]`, `ALL`, `NAMES`, `index`, `named`). This part uses them only 4 times (`command_map_ini` ×3, `object_kinds` ×1). Each hand-written table is a second source of truth beside the enum: adding a variant compiles without its entry. `ParamType`'s order **is** the file format (`Parameter::ParameterType`, GeneralsX `Scripts.h`), so its table should be derived from the declaration order, not hand-copied.

##### RC2 — The object INI reader keeps two sources of truth

- **F6 [Structure]** `zh/format/ini/object_ini/object_reading.rs:751`: `Reading::line` is 861 lines long.
  - The open module is recorded twice: as a `ReadBlock` tag on `self.stack` (about 80 variants), and as the `Some` of a matching `Option` field on `IniObject`.
  - Each of about 63 arms re-fetches the field with `as_mut().expect("a module is an object's")` and then `expect("a … block opened its module")`, calls `field`, and pushes `ReadBlock::Other` when it does not handle the field (`ObjectFiles::opens` is called 70 times). There are about 140 `expect`s in total.
  - Nothing ties the tag to the field. A new module whose `behavior()` arm sets one and whose `line()` arm reads another panics at import, not at compile time.
- **F7 [Structure]** `OpenObject::behavior` (same file) is 302 lines. It maps `ModuleClass` to `ReadBlock` and initializes the field — the other half of F6's pair.
- **F8 [Structure]** The `format` layer builds objects the game does not have:
  - `NeutronBlast::of_all` and `UplinkBeam::of_all` (`zh/format/ini/object_ini/uplink_beam.rs`) make objects and weapons the game never defines.
  - `WeaponIni::add_neutron_blasts` and `add_uplink_beams` then inject them into the parsed `ObjectFiles` and weapon map (`zh/format/ini/weapon_ini/mod.rs:277,294`).
  - That is conversion, and it carries 09-zero-hour.md decisions (The Particle Cannon's beam is a unit its building drives), but it lives in the parser layer and mutates the parse result. Everything downstream can no longer tell an INI object from a synthesized one. `zh/stages/production_import/power_import.rs:1192` looks the blast up by its made-up name.
- **F9 [Resources]** A reskin clones its whole `IniObject` (`zh/format/ini/object_ini/mod.rs`), which has about 106 fields, 35 of them `Option`s with nested modules. The cost is one deep clone per `ObjectReskin`. There are a few hundred in the install, so this is a one-time import cost and **negligible**. I note it only because it follows from the same field-per-module design.

##### RC3 — Parsed data represents illegal states

- **F10 [Interfaces]** `zh/format/map/map_script_list/script_param.rs:11`: `ScriptParam::Value { kind: ParamType, int, real, text }` is a kind tag next to every field.
  - Consumers pick a field by kind in `zh/map/map_scripts/mod.rs:1760-1930`: `Boolean` reads `int`, `Unit` reads `text`, and so on.
  - Nothing stops reading `real` of a `Team`.
  - The game's reader keeps all three (`Scripts.cpp:2117-2133`), but that layout belongs to the file, not to the parsed value.
- **F11 [Interfaces]** Absence is a string sentinel, and it is handled inconsistently:
  - `MapBuild.script` keeps `"<none>"`, which `state()` compares against `NO_SCRIPT` (`zh/format/map/map_side/mod.rs:200`).
  - In `TeamTemplate` (`zh/format/map/team_template.rs:79`), `named()` maps `"<none>"` to `""` for `home`, `transport` and `origin` (`:137,147,148`). But `owner`, `production_condition`, the six team scripts and the hooks (`:123-134,154`) keep whatever the file holds.
  - The unit filter tests both `is_empty()` and `!= NONE` (`:173`).
  - Downstream code tests `team.transport.is_empty()` (`zh/map/map_import/mod.rs:1075`, `zh/map/map_scripts/mod.rs:1639`).
  - `MapObject.owner: String` means none when empty (`zh/format/map/map_object/mod.rs:29`).

  `Option<String>`, set once at the parse, would make each of these checks a type.
- **F12 [Interfaces]** Identifiers from the same file come out in two encodings:
  - `Waypoint.name: Vec<u8>` and `labels: Vec<Vec<u8>>` (`zh/format/map/map_object/mod.rs:39-40`), and `TriggerArea.name: Vec<u8>` (`zh/format/map/trigger_area.rs:6`);
  - versus Latin-1 `String`s for template, owner, team and script names.
  - `MapImport::marker_text` (`zh/map/map_import/mod.rs:1051`) then copies and validates the bytes as UTF-8 and ASCII.
  - A name a script parameter refers to (a `String`) is compared against a waypoint name (`Vec<u8>`) through that conversion.
- **F13 [Interfaces]** `Mp3Length::read` returns `Option<Self>` (`zh/format/mp3.rs:38`). Every other format reader returns its own error enum, so the caller in `zh/client/sound_import` cannot say why a file was refused.

##### RC4 — Non-finite INI reals, and saturating casts

- **F14 [Correctness, PLAUSIBLE]** `IniLine::real_of` (`zh/format/ini/ini_text/mod.rs:362`) is Rust's `f32::from_str`, which accepts `inf`, `infinity` and `NaN`.
  - The resulting `f32`s flow into the INI model.
  - `IniWeapon::of_blast` and `of_beam` (`zh/format/ini/weapon_ini/mod.rs:369,389`) compute `wait_ms.ceil() as i32`. A NaN becomes delay 0, and an infinite or larger-than-`i32` delay becomes `i32::MAX`, both silently.
  - `wait_ms` comes from INI reals: `death.delay_ms` (`neutron_blast.rs:83`), and `firing_ms + grow_ms` (`uplink_beam.rs:69`).
  - PLAUSIBLE because it needs a malformed or modded INI to trigger. Other consumers may refuse non-finite values later through `game_float::to_num`; these two casts do not.
- **F15 [Code]** `as` is used where a checked or named conversion exists:
  - `zh/format/ini/object_ini/ini_beacon_pulse.rs:24` casts a `u32` the code already checked.
  - `zh/client/press_import/mod.rs:77-78`: `mouse.drag_tolerance as f32` and `drag_tolerance_ms as f32` are inexact above 2^24.
  - The workspace allows `cast_possible_truncation`, `cast_precision_loss` and `cast_possible_wrap` (see Seen outside), so none of these is linted.

##### RC5 — Granularity

- **F16 [Structure]** Several functions are too long to review as one piece:
  - `MapImport::new` (`zh/map/map_import/mod.rs:282`): 635 lines.
  - `ImportedType::plain` (`zh/types/imported_type/mod.rs:297`): 389 lines.
  - `ImportedType::write`: 142 lines.
  - `MapScripts::call` (`zh/map/map_scripts/mod.rs:1687`): 273 lines.
  - `WndFile::field` (`zh/format/wnd/wnd_file/mod.rs`): 171 lines.
  - `name_deaths` in `zh/client/effects_import/mod.rs`: 149 lines.
- **F17 [Code]** `EffectsImport::of<F, R, W>` (`zh/client/effects_import/mod.rs:170`) is a 215-line generic body, compiled once for each caller's closure types. That breaks the rule "past a few lines a generic function only converts and calls a non-generic one". `SoundImport<R, W>` (`zh/client/sound_import/mod.rs`) is generic over the whole struct for the same reason. Both callers, production and tests, could pass `&mut dyn FnMut`, since a file read is not a hot path, or the body could take a concrete reader type.

##### Resources

- **F18 [Resources]** `zh/client/sound_import/mod.rs:721` (`sound()`) decodes a whole PCM16 WAV into `Vec<i16>` even when it copies the file through unchanged, only to count samples for `millis`.
  - Cost: one allocation and copy the size of the file per PCM sound, tens of MB across the install's audio, once per import.
  - The count is `data_size / (2 · channels)`, known from the header (`zh/format/wav/mod.rs:195`).
- **F19 [Resources]** A map's `map.ini` is tokenized twice, by `WeatherIni::of_map` (`zh/format/ini/weather_ini.rs:58`) and `WaterTransparency::of_map` (`zh/format/ini/water_ini.rs:85`). Both are called from `write/game_write/mod.rs:596-604`. Each pass builds an `IniText` with a lowercase copy of the whole text. Cost: a few KB per map, **negligible**. The fix is structural: one parse yields both.
- **F20 [Resources]** `IniText` keeps the text plus a lowercase copy of all of it (`zh/format/ini/ini_text/mod.rs`): +1× file size while each file is parsed, transient. There are four block walkers (`blocks`, `found_blocks`, `lists`, and the object reader's own loop), which are four routes over one tokenizer.
- **F21 [Resources]** Some vectors are not reserved even though the file states their count: the BIG entry list (`zh/format/big/big_archive.rs`) and `polygons`' `points` (`zh/format/map/map_file/mod.rs`). Cost: about log₂(n) regrowths per file, **negligible**.

##### Correctness, other

- **F22 [Correctness, PLAUSIBLE]** `zh/format/big/big_archive.rs` diverges from `Win32BIGFileSystem::openArchiveFile` in two ways:
  - It keeps entries whose name is empty or contains `*` or `?`, which the game skips.
  - It trusts the header-length field, which the game ignores (it seeks to 0x10).

  An archive the game reads could be refused, or could expose an entry the game never serves. Low impact on retail archives.
- **F23 [Correctness, PLAUSIBLE]** A `WaterKind::River { start }` whose start lies outside its points yields an empty river silently (`zh/map/water_mesh/mod.rs:163-168`), with no loss entry. AGENTS.md asks the importer to write down every case it drops.

##### Tests

- **F24 [Tests]** The one-line fixture that builds an `IniText` from a line is re-implemented in 11 test sites, for example `zh/format/ini/{death_type, weapon_bonus, ini_decal}.rs` and `zh/format/ini/object_ini/ini_die_mux.rs`. It should be one `#[cfg(test)]` helper on `IniLine`.
- **F25 [Tests]** No test proves "no panic on malformed input" for the binary parsers.
  - The tests cut a file in a few hand-picked places (`zh/format/wav/tests.rs:81,90`, `zh/format/w3d/w3d_mesh/tests.rs:181`).
  - None cuts a valid sample at **every** length or flips a byte at every offset.
  - Such a sweep over each format's existing sample is the cheap form of fuzzing, and its runtime is linear in the sample size. It would pin down the property this review checked by reading.
- **F26 [Tests]** Test coverage for F3: `map_script.rs:218` tests the camera heals only.

##### Findings by lens

| Lens | Count |
| --- | --- |
| Structure | 6 (F2, F6, F7, F8, F16, F20 as routes) |
| Interfaces | 6 (F1, F4, F10, F11, F12, F13) |
| Code | 3 (F5, F15, F17) |
| Resources | 4 (F9, F18, F19, F21) |
| Correctness | 4 (F3, F14, F22, F23), all PLAUSIBLE |
| Tests | 3 (F24, F25, F26) |

The total is 26.

#### Shared ownership

| Site | Kind | Verdict |
| --- | --- | --- |
| `zh/client/sound_import/tests.rs:121` | `RefCell<Vec<String>>` recording reads, captured by the `read` closure that is passed into `SoundImport` | Keep. The test inspects the log at `:226` while `sounds` still borrows the closure. A `&mut Vec` cannot be shared there, so `RefCell` is the standard tool for a test spy. |

There is no `Rc`, `Arc`, `Mutex`, `OnceLock`, `LazyLock`, `static` (beyond `const` tables) or `thread_local!` in the part. I verified this by grep over `format`, `map`, `looks`, `types` and `client`; the `RefCell` above is the one hit.

#### Module graph

Edges from `use` lines, production code only:

```
format  ──> (nothing inside zero_hour; `rules` only from weapon_ini/tests.rs)
looks   ──> format, types
types   ──> format, looks (looks only from imported_type/tests.rs)
map     ──> format, looks, types, stages, rules, modifiers, loss
client  ──> format, stages, map, types
stages  ──> format, types, looks          (no edge back to map or client)
```

There are no production cycles. `types::airfield_bones` and `types::exit_bones` are `pub(super)` and used by `looks`, which is the narrowest visibility that works.

The one layering breach is semantic (F8): `format` holds conversion decisions.

#### Proposal

##### Data structures

```rust
// format/map/map_script_list/script_kind.rs — the one table of every kind the importer knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub(crate) enum ScriptKind {
    #[name = "TEAM_FOLLOW_WAYPOINTS"] TeamFollowWaypoints,
    #[name = "SPEECH_PLAY"] SpeechPlay,
    // … one variant per name of `RUN` and `SceneStage::MOVES`, plus the healed ones
}

/// What a kind takes and how an old file's call of it heals, beside its name: one row per kind.
pub(crate) struct KindSpec {
    pub(crate) params: &'static [ParamType],
    pub(crate) heal: &'static [Heal],
}

/// One heal of `ScriptAction::ParseAction`: by the count read, what the call becomes.
pub(crate) enum Heal {
    Append { from_count: u8, params: &'static [ParamValue] },
    Prepend { from_count: u8, param: ParamValue },
    Retype { at: u8, from: ParamType, to: ParamType },
    Rename { from_count: u8, when_int_nonzero: ScriptKind },
}

pub(crate) struct MapScriptCall {
    pub(crate) kind: CallKind,
    pub(crate) params: Vec<ScriptParam>,
}

/// A kind the importer knows, or a name it keeps only to report as not run.
pub(crate) enum CallKind {
    Known(ScriptKind),
    Unknown(Box<str>),
}

/// A parameter as its type uses it; the file's int-real-text triple stays inside the reader.
pub(crate) enum ScriptParam {
    Point([f32; 3]),
    Int { kind: IntParam, value: i32 },       // Int, Boolean, Relation, AiMood, Boundary, …
    Real { kind: RealParam, value: f32 },     // Real, Angle, Percent
    Name { kind: NameParam, text: String },   // Team, Unit, Waypoint, Script, ObjectType, …
}

// format/map/chunk_file.rs — names resolved once.
pub(crate) struct ChunkFile<'a> {
    kinds: BTreeMap<u32, ChunkName<'a>>,
}
pub(crate) enum ChunkName<'a> {
    Known(Chunk),
    Other(&'a [u8]),
}

// format/map/team_template.rs — absence is a type.
pub(crate) struct TeamTemplate {
    pub(crate) owner: Option<String>,
    pub(crate) home: Option<String>,
    pub(crate) transport: Option<String>,
    pub(crate) origin: Option<String>,
    pub(crate) production_condition: Option<String>,
    pub(crate) scripts: TeamScripts, // each `Option<String>`
    // …
}
// Likewise `MapBuild.script: Option<String>`, `MapObject.owner: Option<String>`.

// format/map/map_object — one encoding for an identifier of the map file.
pub(crate) struct MarkerName(Box<str>); // Latin-1 decoded once at the read, as every other name;
                                         // not `MapName`, which `campfire_common` gives a map's own name

// format/ini/object_ini/object_reading.rs — the open module owns its value while open.
enum OpenModule {
    Horde(IniHorde),
    Stealth(IniStealth),
    // … one variant per module the reader keeps
    Other { depth: u8 },
}
impl OpenModule {
    fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<Handled, IniError>;
    fn close(self, object: &mut IniObject); // the one place a field becomes `Some`
}
enum Handled { Taken, Opens, Ignored }

// format/ini/ini_text — a finite real, and enums read by their derive.
impl IniLine<'_> {
    pub(crate) fn real(&self) -> Result<f32, IniError>;          // refuses non-finite: IniError::NotFinite
    pub(crate) fn member<T: NamedEnum>(&self) -> Result<T, IniError>; // case-insensitive, by `T::NAMES`
}

// format/mp3.rs
pub(crate) enum Mp3Error { NoFrame, BadHeader { at: usize }, Reserved { at: usize } }
```

##### Ownership graph

- `ZeroHourMap` owns `MapScriptList`, which owns `MapScript`s, which own `MapScriptCall`s by value.
  - A `ScriptKind` is `Copy`. `KindSpec` is a `const` table indexed by `ScriptKind::index()`.
- `ObjectFiles` owns `IniObject`s.
  - During a read, `Reading` owns at most one `OpenModule` per nesting level on its stack, by value.
  - Each module moves into its `IniObject` on `End`, and nothing points back.
- The synthesized beam and blast objects move out of `format`. They are owned by a `SynthesizedObjects` field of `ZeroHourRules`, beside `objects` (F8), built by `ZeroHourRules::read` and never inserted into the parsed `ObjectFiles`, so every stage reaches them through the rules it already takes.

##### Call graph

```
MapScript::read ─> MapScriptCall::read ─> ScriptKind::named (once) ─> KindSpec::heal
MapScripts::call ─> KindSpec[kind].params (index, no search, no lowercase)
ObjectFiles::read ─> Reading::line ─> stack.last_mut(): OpenModule::field
                                   └> on End: OpenModule::close(object)
IniLine::member::<T>() ─> T::NAMES (derived)
SoundImport::sound ─> WavFile::sample_count (header) ; decode only when converting ADPCM
game_write ─> MapIni::read(bytes) once ─> { WeatherIni, WaterTransparency }
```

##### Module layout

- `format/map/map_script_list/script_kind.rs`: new; `ScriptKind`, `KindSpec`, `Heal`. Takes `RUN` and its kind constants out of `map/map_scripts/mod.rs`, and `completed()` out of `map_script.rs`.
- `format/ini/object_ini/open_module.rs`: new; `OpenModule`. `object_reading.rs` keeps only the stack walk.
- `rules/synthesized_objects.rs`: `SynthesizedObjects`; `NeutronBlast` and `UplinkBeam` construction moves here from `format/ini/object_ini/` and `weapon_ini`.
- `format/ini/map_ini.rs`: one parse of a map's `map.ini` that gives both readers.

##### Decisions

- **Resolve script kinds once into an enum indexed by a const table.**
  - The game itself rematches by `NameKey` once at load (`Scripts.cpp:2427-2450`) and switches on the enum thereafter.
  - The Rust API Guidelines prefer enums over stringly-typed data ([C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html)).
  - Refused: a `HashMap<String, RunKind>`, which still makes every consumer compare strings.
- **The heal is data on the kind, ported case by case from `ScriptAction::ParseAction` and `Condition::ParseConditionDataChunk`.** Refused: extending the `match` on names in `completed()`, which keeps the two tables of F2.
- **The open module is a sum type owned by the read stack.**
  - This is the builder-stack shape of SAX-style readers, such as `quick-xml`'s event readers with a caller-held stack: the value lives where it is open and is committed on its end event.
  - Refused: `Box<dyn ModuleReader>`, since the set is closed (CLAUDE.md: a closed set is a sum type). Refused: keeping the `Option` field and the tag in step by hand, which is F6.
- **`ScriptParam` splits by what its type uses.** The int-real-text triple is the file's layout (`Scripts.cpp:2129-2133`) and stays inside `ScriptParam::read`. Refused: keeping all three and documenting which to read.
- **`IniLine::real` refuses non-finite values.**
  - The game's `INI::scanReal` uses `atof`, whose `inf`/`nan` input no retail INI holds.
  - A refusal with a line number is the importer's contract for bad data (by analogy with 09-zero-hour.md, A size a file states has a named bound).
- **Name tables come from the existing `NamedEnum` derive.** Refused: a new macro, because the workspace already has one.
- **The synthesized objects are rules, not parse results.** `ZeroHourRules` holds them beside the parsed objects, so a reader can tell the two apart and the parser builds only what the game's files hold. Refused: `stages/`, which would make each stage that needs them take one more argument; inserting them into `ObjectFiles` (now). My own reasoning.

#### Plan

Each batch leaves `cargo xtask check`, `cargo xtask test --in campfire-import` and the gate green. No golden moves unless a batch says so.

##### Batch 1 — finite reals and named casts (F14, F15)

- [ ] `IniLine::real_of` refuses non-finite values with `IniError::NotFinite { line }`. Add a test with `inf`, `NaN` and `1e39` (which overflows `f32` to inf).
- [ ] `IniWeapon::of_blast` and `of_beam` convert `wait_ms` through a checked conversion into `ShotDelay`, refusing past `i32`.
- [ ] Replace the `as` casts at `ini_beacon_pulse.rs:24` and `press_import/mod.rs:77-78` with `From` or checked conversions.

##### Batch 2 — complete the script heal (F2, F3, F26)

- [ ] Add `ScriptKind` (`NamedEnum`) and `KindSpec` with `params` and `heal`. Move `RUN`, `SceneStage::MOVES`' names and `completed()` into the new table.
- [ ] Port every heal of `ScriptAction::ParseAction` and the `SKIRMISH_SPECIAL_POWER_READY` condition heal, with `SPEECH_PLAY` defaulting to true.
- [ ] Change `MapScriptCall.kind` to `CallKind`. `MapScripts::call` indexes `KindSpec`, and the four `to_ascii_lowercase` calls and the string constants go.
- [ ] Widen the table test at `map_script.rs:218` to every heal: each kind and old count maps to the exact healed parameter list.

##### Batch 3 — chunk names resolved once (F4)

- [ ] `ChunkFile` resolves `id → ChunkName` at its read. Callers match on `Chunk`, and `ChunkFile::name_of` goes.

##### Batch 4 — absence as `Option`, one identifier encoding (F10, F11, F12)

- [ ] `TeamTemplate`, `TeamScripts`, `MapBuild.script` and `MapObject.owner` become `Option<String>`, mapped at the parse from `""` and `"<none>"`. Downstream `is_empty()` checks become `Option` matches.
- [ ] `Waypoint.name`/`labels` and `TriggerArea.name` decode as Latin-1 at the read. `marker_text` takes `&str`.
- [ ] `ScriptParam` splits into `Int`/`Real`/`Name`. Update `map_scripts` consumers.

##### Batch 5 — the object reader's open module (F6, F7)

- [ ] Add `OpenModule`. `behavior()` returns one, `line()` dispatches `field`, and `End` calls `close`.
- [ ] Remove the `expect`s on module fields. A module test per family proves each field lands in its module.

##### Batch 6 — name tables by derive (F5, F24)

- [ ] Convert the 22 tables to `NamedEnum` and `EnumAll`, keeping `ParamType`'s declaration order as the file's order. Add `IniLine::member::<T>()`.
- [ ] Add one `#[cfg(test)] IniLine::of_test(line)` helper and remove the 11 copies.

##### Batch 7 — resources and readers (F13, F18, F19, F21)

- [ ] `WavFile::sample_count` from the header. `sound()` decodes only ADPCM.
- [ ] `Mp3Length::read` returns `Result<_, Mp3Error>`.
- [ ] Add `MapIni::read` once in `game_write`, giving both weather and water.
- [ ] Reserve the BIG entries and polygon points for their stated counts.

##### Batch 8 — synthesized objects out of `format` (F8)

- [ ] Move `NeutronBlast`/`UplinkBeam` construction and `add_*` into `rules/synthesized_objects.rs` as `ZeroHourRules::synthesized: SynthesizedObjects`. Lookups by made-up name (`power_import.rs:1191-1192`) become lookups in that value.

##### Batch 9 — granularity (F16, F17)

- [ ] Split `MapImport::new`, `ImportedType::plain`, `MapScripts::call` and `WndFile::field` by the phases they already comment.
- [ ] `EffectsImport::of` and `SoundImport` take `&mut dyn FnMut` readers and writers, with no generic shell: two callers on a cold path, so a shell would only convert and add a second signature.

##### Batch 10 — parser robustness tests and divergences (F22, F23, F25)

- [ ] Add a truncation sweep per binary format: each existing sample is cut at every length short of whole, and the test asserts `Err`, never a panic. Also a byte-flip sweep, which asserts only that no flip panics, as a flipped byte can leave a valid file: every offset of a sample of at most 64 KiB, 4,096 offsets drawn by a fixed seed of a larger one, so each sweep stays under the 1 s bound.
- [ ] BIG skips empty and wildcard names as the game does, and reads entries from 0x10 regardless of the header length.
- [ ] A river whose start is out of range becomes a counted loss.

#### Seen outside the part

- (Dropped by the lead: the workspace's allow of the cast lints follows `~/.agents/templates/rust.md`.)
- `crates/apps/import/src/zero_hour/write/game_write/mod.rs:596-604` passes one `map.ini` to two separate readers (F19's caller).
- `crates/apps/import/src/zero_hour/stages/production_import/power_import.rs:1191-1192` finds the neutron blast by formatting its synthesized name and looking it up in `rules.objects` (F8's consumer).
- `crates/apps/import/src/zero_hour/stages/skirmish_ai_file/mod.rs:175-178` keeps the team scripts as `String`, so F11's sentinel crosses into `stages`.

### Part 14 — the client (`source/crates/apps/client`)

#### 1. Summary

The client is in good health where it was measured: the view's hot passes are change-driven (`LookStatesPlugin::pick`, `Gauged::fill`, `Gauged::face_camera`, `UnitModelsPlugin::redress`), scratch lives in `Local`s, particles reuse their slots, and drawings use Bevy relationships (`DrawingOf`/`Drawing`). No module cycle exists beyond parent and child (graph built from `use crate::` paths; the only strongly connected sets are a module and its own children). No game name is an identifier. The defects come from six causes:

1. **Production systems shaped for partial test apps.** Systems take `Option<Res<_>>` or a `resource_exists` run condition for a capability's part, against the design's module list, or for a resource every window end holds, so tests can skip it.
2. **A queue hung on the wrong owner.** `ParticleRun` is also the frame's mailbox for sounds and shakes, so the sound systems take `ResMut<ParticleRun>`.
3. **God systems with positional tuples.** `CommandPanelPlugin::show` takes 26 parameters, does 9 jobs and reads a query item by `.9`.
4. **Whole redraws where one layer changed.** The minimap rebuilds and uploads its whole texture on any camera move or unit step. The chassis lift and the glide both write the root `Transform` every frame.
5. **One game's constants in generic code.** The chassis ride's constants are Zero Hour's, per step of its 30 Hz, while the step comes from the effects file. The corner panel and the power bar use Zero Hour's pixel sizes.
6. **Text loses its types.** `EngineText` passes numbers to Fluent as strings, so no plural works and the panel shows "1 points".

#### 2. Findings

##### RC1 — Production systems shaped for partial test apps

- **F1** — several files (listed below) — Structure/Data; **design disagreement: the code is wrong.** The design says no system takes a part of a capability the mode lacks as an `Option` (02-engine-core.md, A client module list; 02-engine-core.md, The client's part of a capability is its own module). These systems do, in modules that need nothing or need another capability:
  - `selecting.rs:98` takes `Option<Res<ById<UnitType, FollowSpec>>>` (production) in Selecting, which needs nothing.
  - `command_panel/mod.rs:271` takes `Option<Res<ById<UnitType, EnterSpec>>>` (interaction) in the panel, which needs production.
  - `command_panel/radius_cursor/mod.rs:29` takes `Option<Res<ById<UnitType, Watch>>>` (vision).
  - `view/effects/orbit_beams.rs:27` takes `Option<Res<ById<UnitType, Pulses>>>` (combat) in Effects, which needs nothing.
  - `view/look_states/mod.rs:190` takes `Stocks = Option<Res<ById<UnitType, Node>>>` (production).
  - `view/ghost/mod.rs:98`, `view/minimap/mod.rs:428` and `view/sounds/mod.rs:261` take `Option<Res<MatchFog>>` (vision).
- **F2** — several files (listed below) — Code/Simplicity. Production systems take `Option<Res<T>>` for resources every window end holds from the plugin build or Startup on: `MatchHud` is inserted by ClientFiles, which every window adds; `MatchRate` and `MatchNames` by `SimClientPlugin::build` through `Release::build`; `CameraRig` by PlayerCamera; `MarkedUnits` by Hud.
  - `MatchHud`: `hud/gauged/mod.rs:270`, `power_bar/mod.rs:98`, `view/minimap/mod.rs:290`, `view/tag_marks/mod.rs:85`.
  - `MatchRate`: `view/view_clock.rs:44`, `view/minimap/mod.rs:455`, `view/sounds/music_player/mod.rs:108`.
  - `MatchNames`: `view/minimap/mod.rs:386`, `view/tag_marks/mod.rs:86`.
  - Also `view/effects/effect_steps.rs:71` (`CameraRig`), `view/tag_marks/mod.rs:131` (`MarkedUnits`), and `view/scene_view/map_sky.rs:24-25` (`ClientLoad` and even `AssetServer`).
  - Each of these is a branch that is dead in production and exists for tests built without the resource.
- **F3** — several files (listed below) — Resources/Compute; Direction ("a fact fixed at install or load is a fact of the schedule, not a check each tick"). Run conditions test every frame for resources fixed at build:
  - `resource_exists::<MatchRate>` 9 times: `hud/mod.rs:92`, `view/effects/mod.rs:148`, `view/player_camera/mod.rs:90-92`, `view/minimap/mod.rs:153`, `view/sounds/mod.rs:327`, `view/scene_view/mod.rs:78`, `view/captions/mod.rs:106`.
  - `resource_exists::<MatchHud>` at `hud/mod.rs:90`.
  - `resource_exists::<TagBook>` at `pointer/unit_picking/mod.rs:142`.
  - The cost per frame is negligible. The defect is the shape, as in F2.
- **F4** — `client_module/tests.rs:20-51` — Tests/Gaps. `every_module_s_systems_take_no_conflicting_access` initializes the schedules of all modules for one test mode, but runs no frame. No test runs a frame of a window end for a mode that lacks a capability. So a `Res` of a missing capability's part would fail only when someone plays that mode, and F1 and F2 stand in for that test.
- **F5** — `view/sounds/mod.rs:1176-1180` and `view/minimap/mod.rs:529-535` — Reuse. Both compute "seen when the fog's cell holds in the team's seen cells, else seen", each with its own `Option<&MatchFog>` and `Option<&CellBits>` (`Sight` in sounds, inline in the minimap). The same split is behind `FogSight` (`view/minimap/mod.rs:497-503`).

##### RC2 — The frame's sound and shake queue lives on the particle run

- **F6** — `view/effects/particle_run/mod.rs:42-48, 274-303` — Structure/Ownership, Idiom. `ParticleRun` holds the `heard`, `held` and `felt` queues besides its particles.
  - `SoundsPlugin::voice` (`view/sounds/mod.rs:518`), `SoundsPlugin::unit_sounds` (`:589`) and `SoundsPlugin::play` (`:870`) all take `ResMut<ParticleRun>` to push or drain sounds. So does every effect system that plays a list (`fire_plays.rs:111`, `death_plays.rs:51`, `damage_run/mod.rs:359`, `state_run/mod.rs:196`, `drives.rs:27`, `drawing_follows.rs:84,138`, `effect_steps.rs:58`).
  - As a result, a voice cannot be asked without the particle run, and 10 systems serialize on one resource under the window's parallel executor.
  - Bevy's own mechanism for a one-frame queue between systems is `Messages<T>`.

##### RC3 — God systems and positional query tuples

- **F7** — `command_panel/mod.rs:455-725` — Granularity. `CommandPanelPlugin::show` takes 26 parameters packed in tuples and holds 9 responsibilities:
  - picking the shown unit;
  - gathering a network's riders;
  - remaking the cells;
  - computing `Pressable`;
  - tinting the icons;
  - the cooldown clocks;
  - the tooltip;
  - the queue head's bar;
  - the site rows.

  The `value(button)` closure (`:571`) is evaluated up to 3 times per button per frame (`:636`, `:653`, `:660`).
- **F8** — `command_panel/mod.rs:498, 518, 549` — Idiom. `PanelUnits` is an 11-field positional tuple, destructured by position twice and read as `unit.9` (`:518`). `#[derive(QueryData)]` gives named fields and is already used in the crate (`power_bar/mod.rs:260`, `view/worn.rs:9`). Nine systems carry `#[expect(clippy::too_many_arguments)]`: chat, shop_panel, hud/gauged, hud/unit_ring, command_panel, unit_picking, hud/path_marks, unit_drawings and public_timers.
- **F9** — `engine_text.rs:132-135` and `command_panel/mod.rs:664-679` — Resources (hot path). While a button is hovered, the tooltip is rebuilt every frame, and each `EngineText::write` allocates a `FluentArgs` plus one `String` per argument.
  - Cost: `ButtonTip::write` makes 2 to 4 calls, so about 3 to 8 allocations per frame while hovering. The rebuilt text is then compared and dropped by `ui_style::set_text` when unchanged.

##### RC4 — Whole redraws where one layer changed

- **F10** — `view/minimap/mod.rs:474-547` — Resources (compute and GPU upload). `MinimapView::draw` recomposes the whole texture and marks it modified (`images.get_mut`, `:512`) whenever any of these changes:
  - the camera or its transform;
  - any unit's `Position`, which happens every tick of a live match;
  - fog, colors or events.

  Each redraw relights `side²` texels, draws every unit's square and outlines the view box, followed by a full texture upload.
  - Cost at the bench's side of 256 with 500 units: 65,536 texels relit, 500 squares and a 256 KiB upload per redraw.
  - While the camera pans, that is every frame: about 30 MiB/s of uploads at 120 Hz.
  - Zero Hour draws a static terrain image, refreshes its object overlay once every 6 frames (`OVERLAY_REFRESH_RATE`) and draws the view box as lines over them (GeneralsX `W3DRadar.cpp:62, 1509-1545`).
- **F11** — `view/unit_drawings/mod.rs:432-434` and `view/effects/effect_steps.rs:226-231` — Resources. A drawing root's `Transform` has two writers in sequence: `UnitDrawings::glide` resets the translation to the glide's point, then `EffectsPlugin::step` adds `pose.height`.
  - For a chassis whose height is not exactly 0 (wheels on a slope, a tread's lift, a spring still settling in f32), both writes mark it changed every frame, even at rest.
  - So Bevy propagates the whole model subtree's `GlobalTransform` every frame.
  - PLAUSIBLE: confirm by counting chassis roots with `Changed<Transform>` while the units stand still on sloped ground.
- **F12** — `hud/unit_ring/mod.rs:60-131` — Resources. `UnitRing::mark` rebuilds, sorts and checks the wanted rings of the whole selection every frame, with no gate on `MarkedUnits` or the target changing.
  - Cost: O(s log s) plus s index and drawing lookups per frame. Small, but it runs on every frame.
- **F13** — `view/tag_marks/mod.rs:145` — Resources. `fading.roots.contains` is a linear scan per tagged unit, so a frame where many units' tags change (one EMP over an army) costs O(tagged × fading). `flashed` beside it is already searched by `binary_search`.

##### RC5 — One game's constants in generic code

- **F14** — `view/effects/chassis_run/overlap.rs:79-85, 123, 130` and `view/effects/chassis_run/mod.rs:500, 628, 630` — Correctness; Direction ("names no constant of one game"). CONFIRMED by reading.
  - The chassis ride's constants are Zero Hour's and are expressed per step of its 30 Hz logic frame: `SHRINK`, `ROUGH`, `ROUGH_MOST`, `RAMP_END`, `RAMP_RISE`, `LEAVE_KICK`, `FALL` ("a step squared, Zero Hour's fake gravity"), `STILL_CLIMB`, `SPRING` ("each pitch") and `SMOOTH`.
  - But the step is the effects file's (`EffectBook::step`, `effect_book.rs:265`), and `Lift::rise` and the springs take no step.
  - So a file of 60 steps a second falls with 4 times the gravity in m/s², settles springs twice as fast, and so on.
- **F15** — `command_panel/mod.rs:298-300` and `power_bar/mod.rs:37-39` — Direction. The corner panel's cell (56×48, "as Zero Hour's buttons of 50 by 44 at 800 by 600") and the power bar's size ("Zero Hour's 278 by 6 … 56 to the game's 50") are one game's pixel sizes. They are the look of every mode that has no control bar.
- **F16** — `view/match_colors/mod.rs:92` — **design disagreement: the design is wrong.** `FADE_STEPS = 30` quantizes every mode's tag fades to Zero Hour's tint envelope, as 02-engine-core.md, A tag marks its unit decides. That decision names a constant of one game, against AGENTS Direction. The step count belongs in the HUD file's `tag_marks`, with the importer writing 30.

##### RC6 — Text loses its types on the way to Fluent

- **F17** — `engine_text.rs:133-134` and `locale/en.ftl:20` — Correctness/looks. CONFIRMED.
  - `EngineText::write` sets each argument as `value.to_string()`, a `FluentValue::String`.
  - Fluent's plural selectors match only `FluentValue::Number`, so no engine message can pluralize.
  - `perk-points = { $points } points` therefore shows "1 points", which the test `the_engine_s_file_gives_each_of_its_messages_and_no_other` pins (`engine_text.rs:~176`).

##### Other

- **F18** — `view/effects/{mod.rs, effect_steps.rs, group_mesh/mod.rs, fire_plays.rs, death_plays.rs, damage_run/mod.rs, drawing_follows.rs, drives.rs, orbit_beams.rs, state_run/mod.rs}` — Interfaces/API symmetry; rust.md ("a file holds all of its major struct's impls"). `impl EffectsPlugin` is spread across 10 files, with the plugin used as a namespace for systems. Every other client module names a system on the type it writes: `Gauged::fill`, `MinimapView::draw`, `UnitDrawings::glide`.
- **F19** — `view/effects/death_plays.rs:227`, `view/effects/drawing_follows.rs:159,164`, `view/sounds/audio_load.rs:35,46`, `view/sounds/held_plays.rs:71`, `view/sounds/asked_plays.rs:81` — Code. 7 uses of `pub(in path)`, which rust.md's visibility ladder bans.
- **F20** — `shell/lobby_screen/mod.rs:72,111` and `shell/mod.rs:187` — Shared ownership. `Arc<Signer>` has a single owner, `LobbyState`, and is never cloned (checked by grep).
- **F21** — `shell/mod.rs:101, 267-293` — Shared ownership. `ShowsMenu { menus: Arc<[Entity]> }` copies one list onto every button of the main menu. The list belongs to the menu's root.
- **F22** — `connection.rs:136` and `lib.rs:160-163` — I/O. A hosted launch reads the player's settings file twice: once in `Connection::host` for the relays, and again in `launch`.
- **F23** — `input_mode.rs:12` — Code. The doc names a resource `Aiming`. The resource is `AimedCommand` (`command_panel/aimed_command.rs:21`).
- **F24** — `shell/lobby_screen/tests.rs:181-190, 405-415, 572` and `shell/setup_screen/tests.rs:310-314` — Tests/Speed and Determinism.
  - The tests poll `app.update()` with `thread::sleep(1 ms)` under a 10 s wall-clock bound.
  - They start a real relay and a child process of the test binary, and take `SystemTime::now()`.
  - Refuted by the lead's run: each takes at most 0.29 s (`junit.xml`). The `sleep` polling stays a determinism item only.

Count by lens:

| Lens | Findings |
| --- | --- |
| Structure | 5 (F1, F6, F7, F20, F21) |
| Interfaces | 1 (F18) |
| Code | 5 (F2, F5, F8, F19, F23) |
| Resources | 7 (F3, F9, F10, F11, F12, F13, F22) |
| Correctness | 2 (F14, F17) |
| Direction/design | 2 (F15, F16) |
| Tests | 2 (F4, F24) |

Total: 24.

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `lib.rs:148`, `client_packages.rs:10`, `view/client_data/mod.rs:140`, `client_module/mod.rs:168`, `connection.rs:65` | `Arc<ModePackages>` | Kept. The client's resources, the sim client plugin and a local or hosted server thread all hold it. It is immutable and costly to copy. | — |
| `lib.rs:156` | `Arc<Signer>` (main key) | Kept for now. `SimClientPlugin` and its `JoinState` (net) hold it, which is outside this part. | — |
| `connection.rs:35-46, 159-177` | `Arc<ClientDir>` | Kept. `Connection` outlives `app.run()` to publish the log, while the app's sim client holds the directory too. | — |
| `connection.rs:46`, `client_module/mod.rs:183`, `local_keys.rs:21,26` | `Arc<Pace>` | Kept. It crosses to the local server's thread. | — |
| `connection.rs:66` | `Arc<LogSeen>` | Kept. The console's thread holds it. | — |
| `view/package_source/mod.rs:48-50`, `window_vitals/mod.rs:67-68`, `window_vitals/load_vitals.rs:15-16` | `Arc<PackageReader>`, `Arc<PackageLoads>` | Kept. Bevy's asset readers run on IO tasks and need `'static + Send + Sync`, and the vitals read the same counters. | — |
| `view/package_source/mod.rs:49` | `async_lock::Semaphore` | Kept. It bounds glTF loads across IO tasks (02-engine-core.md, At most four glTF loads at a time). | — |
| `view/package_source/mod.rs:151` | `Arc<io::Error>` | Kept. Bevy's `AssetReaderError::Io` fixes this shape. | — |
| `view/sounds/event_files.rs:16`, `view/sounds/sound_play.rs:23,36` | `Arc<EventSources>` | Kept. Immutable decoded audio, shared with the sources on the audio thread. | — |
| `view/sounds/sound_play.rs:31` | `PlayStop(Arc<AtomicBool>)` | Kept. The stop flag that the audio thread reads. | — |
| `shell/lobby_screen/mod.rs:72,111`, `shell/mod.rs:187` | `Arc<Signer>` | **Replace** (F20). | An owned `Signer` in `LobbyState` and `ShellLobbySetup`. |
| `shell/mod.rs:101` | `Arc<[Entity]>` | **Replace** (F21). | A `MainMenus(Vec<Entity>)` component on `MainMenuRoot`; `ShowsMenu { root: Entity, at: usize }`. |
| `main.rs:32` | `static ALLOCATOR` | Kept. Rust takes the global allocator only as a static. | — |

No `Rc`, `RefCell`, `Mutex`, `RwLock`, `OnceLock`, `LazyLock` or `thread_local!` exists in the part.

#### 4. Proposal

##### Root causes removed

- **RC1:** the per-capability `Option`s become client modules or contracts with a no-capability default, and resources every window holds become `Res`. A frame test per capability subset replaces the guard.
- **RC2:** sound asks become Bevy messages, and the particle run keeps particles only.
- **RC3:** the command panel splits into one system per type it writes, over a named `QueryData`.
- **RC4:**
  - The minimap layers: the ground and fog in one texture, units and events in an overlay redrawn at most once a tick, and the view box as uniforms of a UI material.
  - The root transform gets one writer.
  - Ring and tag passes are gated by change.
- **RC5:** the chassis constants and the corner looks move into the files, per the file's step. The design's 30 fade steps become HUD data.
- **RC6:** numbers reach Fluent as numbers, and the tooltip is written only when it changes.

##### Data structures

```rust
// src/view/world_sight.rs  (new; core, inserted by ViewPlugin)
/// What the client's side sees: the whole world in a mode of no vision, or the cells of the
/// fog's grid; the fog module is its one writer, at its load.
#[derive(Resource, Debug, Default)]
pub(crate) enum WorldSight {
    #[default]
    Whole,
    Fogged(FogGrid),
}
impl WorldSight {
    /// Whether a point is seen by the side whose seen cells are `seen` (none: a spectator).
    pub(crate) fn sees(&self, seen: Option<&CellBits>, point: Vec3) -> bool;
    /// The minimap's light of grid cell `cell` for `sight`; whole light when `Whole`.
    pub(crate) fn light(&self, sight: FogSight<'_>, cell: usize) -> [u8; 3];
    pub(crate) fn cell_at(&self, point: Vec3) -> Option<usize>;
}
```
The absence of vision is an answer ("sees all"), not an `Option`. `FogGrid` is the geometry-and-levels part of today's `MatchFog` (`file`, `columns`, `rows`, `frame`, `shroud`, `area`, `border_lit`). `MatchFog` keeps only the fog texture's state and reads its grid from `WorldSight`, so there is one source. Its readers are Sounds' `Sight::sees`, the minimap, and `Ghost::leave`.

```rust
// src/selection/unselectable_types.rs  (new; core default empty)
/// The unit types no selection takes beside the tags' unselectable property: a type that
/// follows its maker, filled by production's client part at Startup.
#[derive(Resource, Debug, Default)]
pub(crate) struct UnselectableTypes(Box<[bool]>);          // by UnitType index
impl UnselectableTypes { pub(crate) fn contains(&self, unit_type: UnitType) -> bool; }
```
The same pattern serves the other capability parts. Each filler or reader is a `ClientModule` entry of its own, named for what it does, as `TopplePlays` and `ProducerDoors` are, with its `needs`:
- `FollowerSelection` (needs Production) fills `UnselectableTypes` at Startup.
- `RiderNetworks` (needs Interaction) fills `NetworkRiders`, the network container types the panel gathers from; its default is none.
- `WatchRadii` (needs Vision) fills `WatchRadii`, which feeds the aim radius.
- `OrbitBeams` (needs Combat) takes `orbit_beams`' systems.
- `NodeLooks` (needs Production) reads `Res<ById<UnitType, Node>>` and writes `NodeStock` onto `LookStates` for `LookStatesPlugin::pick`.

```rust
// src/view/effects/particle_run/mod.rs  (changed)
pub(crate) struct ParticleRun { /* rng, systems, order, free_*, particles, alive, ranks, attached, now */ }
//   - fields `heard`, `held`, `felt` removed; `hear`, `hold`, `is_silent`, `take_*` removed.
impl ParticleRun {
    pub(crate) fn play(&mut self, book: &EffectBook, lists: &[ListEntry], at: Vec3,
        ground: impl Fn(f32, f32) -> f32, cues: &mut EffectCues<'_>);
    pub(crate) fn step(&mut self, book: &EffectBook, ground: impl Fn(f32, f32) -> f32,
        cues: &mut EffectCues<'_>);
}
/// Where a played list's sounds and felt moments go: the frame's messages of sounds and the
/// step's felt moments.
pub(crate) struct EffectCues<'a> {
    pub(crate) heard: &'a mut Messages<HeardAt>,
    pub(crate) held: &'a mut Messages<HeldAt>,
    pub(crate) felt: &'a mut Vec<FeltAt>,
}
#[derive(Message, Debug, Clone, Copy, PartialEq)] pub(crate) struct HeardAt { /* unchanged fields */ }
#[derive(Message, Debug, Clone, Copy, PartialEq)] pub(crate) struct HeldAt  { /* unchanged fields */ }
```
`EffectCues` takes concrete `&mut Messages<_>` rather than `dyn Extend`, which is not object-safe because `extend` is generic. Tests build a `Messages` directly, since it is a plain struct. `felt` stays a `Local<Vec<FeltAt>>` of the effects step: it is read in the same system.

```rust
// src/command_panel/panel_unit.rs  (new)
#[derive(QueryData, Debug)]
#[query_data(derive(Debug))]
pub(super) struct PanelUnitData {
    pub(super) owner: Option<&'static Owner>,
    pub(super) unit_type: &'static UnitType,
    pub(super) slots: Option<&'static ActionSlots>,
    pub(super) queue: Option<&'static TrainQueue>,
    pub(super) site: Option<&'static Site>,
    pub(super) progress: Option<&'static SiteProgress>,
    pub(super) modifiers: Option<&'static Modifiers>,
    pub(super) tags: Option<&'static UnitTags>,
    pub(super) times: Option<&'static SlotTimes>,
    pub(super) riders: Option<&'static Riders>,
    pub(super) places: Option<&'static HeldPlaces>,
}
// src/command_panel/button_states.rs  (new; replaces `Pressable`)
/// Each shown button's state this frame, in the shown buttons' order, judged once.
#[derive(Resource, Debug, Default)]
pub(super) struct ButtonStates(Vec<ButtonState>);
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ButtonState { pub(super) pressable: bool, pub(super) value: ButtonValue }
impl ButtonStates {
    pub(super) fn judge(/* system: Shown, PanelUnitData of the shown unit, books, OwnPlayer, … */);
    pub(super) fn get(&self, at: usize) -> Option<ButtonState>;
}
```
`ButtonStates` is cleared and refilled each frame and holds `len == Shown::buttons.len()`, which a `debug_assert` checks in every reader. `ButtonValue` gains `PartialEq`, so the tooltip can compare.

```rust
// src/view/minimap/minimap_material.rs  (new; as screen_fade/fade_material.rs)
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub(crate) struct MinimapMaterial {
    #[texture(0)] #[sampler(1)] pub(crate) ground: Handle<Image>,   // terrain lit by the fog
    #[texture(2)] #[sampler(3)] pub(crate) overlay: Handle<Image>,  // units and radar events, RGBA over
    #[uniform(4)] pub(crate) view_box: [Vec4; 2],                   // the 4 corners in UV, packed
    #[uniform(4)] pub(crate) box_color: LinearRgba,
}
impl UiMaterial for MinimapMaterial { fn fragment_shader() -> ShaderRef; }
// src/view/minimap/mod.rs  (changed)
pub(crate) struct MinimapView {
    look: Minimap, ground: Handle<Image>, overlay: Handle<Image>, material: Handle<MinimapMaterial>,
    radar: Radar, fog_cells: Vec<Option<usize>>, shown: Vec<RadarShown>,
    /// The tick the overlay was last drawn at; it is drawn at most once a tick.
    overlay_tick: Option<Tick>,
}
```
The texture invariants:
- `ground` is written only when the fog, the seen or explored cells, or the play area change.
- `overlay` is written at most once per `SimTick`.
- A camera move writes only `view_box`, 32 bytes.

```rust
// src/view/effects/chassis_run/mod.rs  (changed) — on a drawing root, written by EffectSteps::step
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct ChassisPose { pub(crate) height: f32, pub(crate) turn: Quat }
```
`UnitDrawings::glide` becomes the one writer of a root's `Transform`. It composes `ChassisPose` and runs after the effects step, so a root at rest writes nothing.

```rust
// session/client-files/src/chassis.rs  (changed; outside the part, named for the plan)
/// The ride's constants, in the units of the effects file's own step, which the importer writes
/// as Zero Hour's (`calcPhysicsXformTreads`, `calcPhysicsXformWheels`).
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq)]
#[serde(try_from = "RidePhysicsFields", into = "RidePhysicsFields")]
pub struct RidePhysics { /* the fields below, private, with getters */ }
#[derive(Deserialize, Serialize)] #[serde(deny_unknown_fields)]
pub struct RidePhysicsFields { pub overlap_shrink: f32, pub rough: f32, pub rough_most: f32,
    pub ramp_end: f32, pub ramp_rise: f32, pub leave_kick: f32, pub lift_fall: f32,
    pub still_climb: f32, pub spring: f32, pub wheel_smoothness: f32 }
impl TryFrom<RidePhysicsFields> for RidePhysics { type Error = RidePhysicsError; } // error.rs, a case per rule
```
It is checked where it is read, by the one route part 09 decides for a checked client file: each value is finite, and `0 < share < 1` where the value is a share. Each field's name carries its unit per step, as part 09's "Units in the file keys" asks, where it has one. `ChassisRun::step` takes `&RidePhysics`.

```rust
// src/engine_text.rs  (changed)
#[derive(Debug, Clone, Copy)]
pub(crate) enum EngineArg<'a> { Number(i64), Text(&'a str) }
impl EngineText {
    pub(crate) fn write(&self, message: EngineMessage, args: &[(&'static str, EngineArg<'_>)], out: &mut String);
}
```
`Number` reaches Fluent as `FluentValue::Number`, and `Text` as a borrowed `FluentValue::String`. `en.ftl`'s count messages get plural selectors.

Unchanged types named below: `Shown`, `ButtonCell`, `QueueCell`, `SiteRow`, `Tooltip`, `Glide`, `ChassisRun`, `EffectBook`, `MatchSounds`, `Selection`, `InputMode`, `ClientModule`, `LobbyState`, `ShowsMenu` (its field changes only).

##### Ownership graph

```
App (window end)                                              ownership
├─ owns Res<WorldSight>                (ViewPlugin default Whole; FogPlugin's load sole writer)
├─ owns Res<UnselectableTypes>         (Selecting default; production client part fills at Startup)
├─ owns Res<NetworkRiders>, Res<WatchRadii>   (defaults; interaction / vision parts fill)
├─ owns Messages<HeardAt>, Messages<HeldAt>    (Bevy; written by effects and voices, read by SoundsPlugin::play each frame)
├─ owns Res<ParticleRun>               (particles and systems only)
├─ owns Res<ButtonStates>              (judged each frame from Res<Shown> and the world)
├─ owns Res<MinimapView>
│  ├─ handle Handle<Image> ground  → Assets<Image>
│  ├─ handle Handle<Image> overlay → Assets<Image>
│  └─ handle Handle<MinimapMaterial> → Assets<MinimapMaterial>
├─ entity drawing root
│  ├─ owns Glide, Transform            (sole writer UnitDrawings::glide)
│  └─ owns ChassisPose                 (sole writer EffectSteps::step)
├─ shared Arc<ModePackages>            (kept: sim client, local/hosted server thread)
├─ shared Arc<Pace> ── thread boundary → local server thread (kept)
├─ shared Arc<EventSources>, PlayStop ── thread boundary → audio thread (kept)
└─ shared Arc<PackageReader>, Arc<PackageLoads> ── IO task pool (kept)

App (shell)
├─ owns Res<LobbyState>
│  └─ owns Signer                      (was Arc<Signer>)
└─ entity MainMenuRoot
   └─ owns MainMenus(Vec<Entity>)      (buttons: ShowsMenu { root, at } — handle to the root)
```

##### Call graph

```
Update — EffectSystems::Play (chain)
├─ FirePlays::play_fires(..., MessageWriter<HeardAt>, MessageWriter<HeldAt>)
│  └─ ParticleRun::play(&mut self, &EffectBook, &[ListEntry], Vec3, ground, &mut EffectCues)
├─ EffectSteps::step(..)                                      (was EffectsPlugin::step)
│  ├─ ChassisRun::step(step, &RidePhysics, ride)
│  ├─ ParticleRun::step(&EffectBook, ground, &mut EffectCues)
│  └─ writes ChassisPose (set_if_neq)                          [no Transform write]
└─ ParticleMeshes::draw(..)                                   (was EffectsPlugin::draw)
UnitDrawings::glide(Query<(&Glide, Option<&ChassisPose>, &mut Transform, …)>)   [after EffectSteps::step]
SoundsPlugin chain
├─ voice / unit_sounds(.., MessageWriter<HeardAt>, MessageWriter<HeldAt>)
└─ play(MessageReader<HeardAt>, MessageReader<HeldAt>, Res<WorldSight>, ..) → spawns AudioPlayer
Minimap chain (run_if MinimapView exists)
├─ MinimapView::shade_ground(Res<WorldSight>, seen, explored) → Assets<Image>::get_mut(ground)   [on change]
├─ MinimapView::draw_overlay(units, events, Res<SimTick>) → get_mut(overlay)                     [≤ once a tick]
└─ MinimapView::frame(camera) → Assets<MinimapMaterial>::get_mut(material).view_box             [on camera change]
Command panel (Update, chain after SelectionSystems)
├─ Shown::pick(Res<Selection>, Query<PanelUnitData>, ..) → ResMut<Shown>   (remakes cells on change)
├─ ButtonStates::judge(Res<Shown>, Query<PanelUnitData>, books, OwnPlayer) → ResMut<ButtonStates>
├─ ButtonCell::tint(Res<ButtonStates>, ..)
├─ Tooltip::write(Res<ButtonStates>, Res<Hovered>, Res<EngineText>, ..)   [writes on hovered/state change]
│  └─ EngineText::write(&self, EngineMessage, &[(&str, EngineArg)], &mut String)
├─ QueueCell::show_progress(..)
└─ SiteRow::show_progress(..)
PreUpdate — CommandPanelPlugin::press_keys(Res<Shown>, Res<ButtonStates>, ..)
Test seam — client_module::tests: for each capability subset, add the window end to a headless app + test_app::add_match, run app.update() twice
```

##### Module layout (changes only)

- `src/view/world_sight.rs`: `WorldSight`. `view/fog` holds `FogGrid` and writes `WorldSight`. `view/sounds` and `view/minimap` no longer import `view::fog`.
- `src/selection/unselectable_types.rs`: `UnselectableTypes`. `src/selection/follower_selection.rs`, `src/command_panel/rider_networks.rs`, `src/command_panel/radius_cursor/watch_radii.rs`, `src/view/effects/orbit_beams.rs` and `src/view/look_states/node_looks.rs` each hold one of the client modules above, and `ClientModule` gains their five entries.
- `src/command_panel/{panel_unit.rs, button_states.rs, tooltip.rs, queue_cell.rs, site_row.rs}`: one type per file with its systems. `command_panel/mod.rs` keeps the plugin and `Shown::pick`.
- `src/view/minimap/minimap_material.rs` and `minimap.wesl` (embedded, as `smudge.wesl`).
- `src/view/effects/*`: each `impl EffectsPlugin { fn x }` moves onto the type it writes: `EffectSteps::step`, `ParticleMeshes::draw`, `TracerMesh::draw`, `ScorchMesh::draw`, `BeamMeshes::draw`, `DeathsUnderWay::play`, `FireSeen`/`MuzzleFlashes::fire`, `DrawingFollows::fly`/`follow`, `DamageRun::run`, `StateRun::run`, `ChassisRun::drive`; `stand_orbits` goes to `OrbitBeams`. `effects/mod.rs` keeps `EffectsPlugin::{build, load, light}`.
- No new cycle: `world_sight` depends only on `campfire_vision` and `bevy`, and `fog → world_sight`, `sounds → world_sight`, `minimap → world_sight`.

##### Decisions

- **Capability parts through client modules and contracts.**
  - Choice: a capability's part that a core system reads becomes either a client module that needs the capability, or a core contract resource whose default is the no-capability answer (`WorldSight::Whole`, empty `UnselectableTypes`), written only by that capability's module.
  - Refused:
    - `Option<Res<_>>`, which the design refuses and which leaves each reader to branch;
    - Bevy's `If<Res<_>>`, which skips the whole system, wrong for a system whose core work runs anyway;
    - a run condition per capability, which is an `if` per capability.
  - Sources: 02-engine-core.md, A client module list and The client's part of a capability is its own module; AGENTS Direction, "a capability asks another for its work through a contract below both".
- **A system takes what every window holds as `Res`.**
  - Choice: tests insert what production inserts (`test_app::add_match` gains `MatchHud`, `MatchRate`, `MatchNames`, `MarkedUnits`, `CameraRig`), and Bevy's parameter validation fails a test that lacks one.
  - Refused: `Option` and `resource_exists` guards for tests.
  - Source: Bevy's `SystemParam::validate_param`, which makes a missing `Res` an error (https://docs.rs/bevy/0.20.1/bevy/ecs/system/trait.SystemParam.html).
- **Sound asks are Bevy messages.**
  - Choice: `HeardAt` and `HeldAt` are `Message`s. Effects and voices write them, and Sounds reads them each frame. `ParticleRun` writes through an out-param (`EffectCues`), so it stays plain and testable.
  - Refused:
    - queues on `ParticleRun`, which couple sounds to particles and serialize 10 systems;
    - a hand-made `EffectCues` resource, which would be a second queue mechanism beside Bevy's.
  - Messages drop after two updates unread, which is safe because `SoundsPlugin::play` runs every frame the writers do (both are gated on `EffectBook`).
  - Source: https://docs.rs/bevy/0.20.1/bevy/ecs/message/struct.Messages.html.
- **Named query items.**
  - Choice: `#[derive(QueryData)]` for any query item of more than a few fields.
  - Refused: positional tuples read by index.
  - Source: https://docs.rs/bevy/0.20.1/bevy/ecs/query/derive.QueryData.html; the crate's own `Worn` and power bar.
- **The panel is one system per type it writes.**
  - Choice: `Shown::pick`, `ButtonStates::judge`, `ButtonCell::tint`, `Tooltip::write`, `QueueCell::show_progress`, `SiteRow::show_progress`, chained, with each button's value judged once.
  - Refused: one 26-parameter system.
  - Source: AGENTS Code, "Each operation has one home, by what it acts on".
- **The minimap draws in layers.**
  - Choice: the fog-lit ground in one texture, units and events in an overlay redrawn at most once a tick, and the view box as uniforms of a `UiMaterial` that composes them.
  - Refused:
    - one texture recomposed on any change, which costs a full relight and upload per camera move;
    - a third texture for the box, which still uploads per pan;
    - Bevy gizmos, which draw in a camera's world and not in a UI node.
  - Sources: GeneralsX `W3DRadar::draw` (`OVERLAY_REFRESH_RATE = 6`, the view box drawn over); Bevy's UI material example (https://github.com/bevyengine/bevy/blob/main/examples/ui/ui_material.rs); the crate's own `screen_fade/fade_material.rs`.
- **One writer of a drawing root's transform.**
  - Choice: the chassis step writes a `ChassisPose` component, and `UnitDrawings::glide` composes it and writes the `Transform` once with `set_if_neq`, after the step.
  - Refused: two sequential writers, whose reset-then-lift marks the root changed every frame.
  - Source: Bevy's `DetectChangesMut::set_if_neq` skips only an equal write (https://docs.rs/bevy/0.20.1/bevy/ecs/change_detection/trait.DetectChangesMut.html).
- **The ride's constants are the file's, per its own step.**
  - Choice: `RidePhysics` in the client file's chassis data, in units of the effects file's step, with the importer writing Zero Hour's values.
  - Refused:
    - hard-coded constants, which are one game's and wrong at another step;
    - SI units converted from the step, which round Zero Hour's exact per-frame values and add a second unit system beside the file's per-step particles.
  - Sources: AGENTS Direction, "A capability serves every game"; GeneralsX `calcPhysicsXformTreads`/`calcPhysicsXformWheels`; Fiedler, Fix Your Timestep (https://gafferongames.com/post/fix_your_timestep/), on constants tied to the step.
- **Numbers reach Fluent as numbers.**
  - Choice: `EngineArg::Number` becomes `FluentValue::Number`, and counts in `en.ftl` use plural selectors.
  - Refused: `to_string()`, which defeats Fluent's plural rules.
  - Sources: https://projectfluent.org/fluent/guide/selectors.html; https://docs.rs/fluent-bundle/latest/fluent_bundle/types/enum.FluentValue.html.
- **The corner looks are HUD data.**
  - Choice: the panel's cell size, the power bar's size and the tag fade's step count come from `client/hud.toml`. The cell and bar sizes are required fields of the sections that place the corner panel and the power bar, so the engine holds no size of its own; `tag_marks.fade_steps: Option<NonZeroU8>`, none for a continuous fade. The importer writes Zero Hour's, and the test packages' `hud.toml` write what they show today.
  - Refused: constants of one game in the engine.
  - This changes 02-engine-core.md, A tag marks its unit, and is my own reasoning on AGENTS Direction.
- **A file holds its type's impls.**
  - Choice: each effects system moves onto the type it writes, as every other client module does.
  - Refused: `EffectsPlugin` as a namespace across 10 files.
  - Source: rust.md Layout.

#### 5. Plan

**B1 — Chassis: the file's constants and one transform writer** (F14, F11). Files: `view/effects/chassis_run/{mod.rs, overlap.rs}`, `view/effects/effect_steps.rs`, `view/unit_drawings/mod.rs`, `view/mod.rs` (the order of `glide` after the effects step), `session/client-files/src/chassis.rs`, `apps/import/src/zero_hour/looks/chassis_import/mod.rs`. The Zero Hour check's goldens hold at 30 Hz.
- [ ] `overlap.rs:79-85,123,130` and `chassis_run/mod.rs:500,628,630`: the constants move into `RidePhysics`, read from the chassis data, and `ChassisRun::step` takes `&RidePhysics`. Add a test that a file at 60 steps a second with values scaled to it rides as one at 30.
- [ ] `effect_steps.rs:207-232`: write `ChassisPose` and no `Transform`. `unit_drawings/mod.rs:420-455` `glide` composes the pose and runs after `EffectSystems::Play`'s step. Add a test that a chassis at rest on a slope leaves `Transform` unchanged across two frames.

**B2 — Typed engine text and a tooltip written on change** (F17, F9). Files: `engine_text.rs`, `locale/en.ftl`, `command_panel/button.rs`, and the callers of `EngineText::write`.
- [ ] `engine_text.rs:121-141`: `EngineArg` sets `FluentValue::Number`/`String`. In `en.ftl`, `perk-points`, `time-seconds`, `button-ready` and `idle-workers` get plural selectors. The test's "1 points" becomes "1 point". The tooltip written on change (F9) is B4's `Tooltip::write`.

**B3 — Capability parts and the window's resources** (F1, F2, F3, F4, F5). Files: `view/world_sight.rs` (new), `view/fog/mod.rs`, `view/ghost/mod.rs`, `view/sounds/mod.rs`, `view/minimap/mod.rs`, `selecting.rs`, `selection/unselectable_types.rs` (new), `command_panel/mod.rs`, `command_panel/radius_cursor/mod.rs`, `view/effects/orbit_beams.rs`, `view/look_states/mod.rs`, `client_module/{mod.rs, tests.rs}`, `test_app.rs`, and the files of F2 and F3.
- [ ] Add a test in `client_module/tests.rs` that, for each subset of `CapabilitySet` the list's `needs` names (with CORE alone at least), builds a headless window end and runs 2 frames. Land it first, red where F1 bites.
- [ ] F1 sites: `WorldSight` replaces `Option<Res<MatchFog>>` (ghost, sounds, minimap; the duplicate F5 `sees` merges into `WorldSight::sees`). `UnselectableTypes` replaces `FollowSpec` in `selecting.rs:98`. Interaction and vision contracts serve `command_panel/mod.rs:271` and `radius_cursor/mod.rs:29`. `OrbitBeams` and `NodeLooks` become client modules with `needs`.
- [ ] F2 sites: `Option<Res<_>>` becomes `Res<_>`, and `test_app::add_match` inserts what the window holds.
- [ ] F3 sites: drop `resource_exists::<MatchRate>` ×9, `::<MatchHud>` and `::<TagBook>`.

**B4 — Command panel split** (F7, F8). Files: `command_panel/{mod.rs, panel_unit.rs, button_states.rs, tooltip.rs, queue_cell.rs, site_row.rs, button.rs, presses.rs, tests.rs}`.
- [ ] `command_panel/mod.rs:230-270, 498, 518, 549`: `PanelUnitData` replaces `PanelUnits`.
- [ ] `command_panel/mod.rs:455-725`: split into `Shown::pick`, `ButtonStates::judge` (one `ButtonValue` per button), `ButtonCell::tint`, `Tooltip::write`, `QueueCell::show_progress` and `SiteRow::show_progress`. `Pressable` becomes `ButtonStates`, read by `click` and `press_keys`. Existing panel tests move to the new systems unchanged in what they assert.
- [ ] The other 8 `too_many_arguments` systems get a `QueryData` or `SystemParam` where a tuple is read by position. Leave them where every parameter is used whole.

**B5 — Sounds through messages** (F6). Files: `view/effects/particle_run/{mod.rs, tests.rs}`, `view/effects/{fire_plays.rs, death_plays.rs, damage_run/mod.rs, state_run/mod.rs, drives.rs, drawing_follows.rs, effect_steps.rs}`, `view/sounds/{mod.rs, tests.rs}`.
- [ ] `particle_run/mod.rs:42-48, 274-303`: remove the queues, and have `play`/`step` take `&mut EffectCues`. Writers take `ResMut<Messages<HeardAt>>`/`MessageWriter`. `sounds/mod.rs:518, 589, 870` take messages, not `ResMut<ParticleRun>`. `felt` becomes a `Local` of the step.

**B6 — Minimap layers** (F10). Files: `view/minimap/{mod.rs, minimap_material.rs, minimap.wesl, radar_events/mod.rs, bench.rs, tests.rs}`, `test_shaders.rs`.
- [ ] `minimap/mod.rs:427-547`: split `draw` into `shade_ground` (on fog, seen or explored change), `draw_overlay` (at most once a `SimTick`) and `frame` (camera into `MinimapMaterial::view_box`). The bench `minimap/draw` measures a camera pan before and after.

**B7 — Per-frame gates** (F12, F13). Files: `hud/unit_ring/mod.rs`, `view/tag_marks/mod.rs`.
- [ ] `unit_ring/mod.rs:60`: run only when `MarkedUnits` changed, the avatar's attack target changed, or a marked unit's drawing is new (`Added<Drawing>`).
- [ ] `tag_marks/mod.rs:145`: keep `FadingMarks::roots` sorted and use `binary_search`, as `flashed` already does.

**B8 — Layout, ownership and small fixes** (F18, F19, F20, F21, F22, F23, F24). Files: `view/effects/*`, `view/sounds/{audio_load.rs, held_plays.rs, asked_plays.rs}`, `shell/{mod.rs, lobby_screen/mod.rs, lobby_screen/tests.rs, setup_screen/tests.rs}`, `connection.rs`, `lib.rs`, `input_mode.rs`.
- [ ] `impl EffectsPlugin` across 10 files: move each system onto the type it writes.
- [ ] 7× `pub(in crate::view::…)` become `pub(super)` or `pub(crate)` in the internals modules.
- [ ] `Arc<Signer>` becomes `Signer`, and `ShowsMenu.menus: Arc<[Entity]>` becomes `MainMenus` on the root.
- [ ] `connection.rs:136`: `Connection::open` returns the settings it read, and `launch` reuses them.
- [ ] `input_mode.rs:12`: `Aiming` becomes `AimedCommand`.
- [ ] Shell tests: replace `sleep` polling with `threads::Spin::until`, the workspace's one bounded wait, naming what each waits for, its `done` bound widened from `Fn` to `FnMut` (`spin.rs:16`) so the predicate can run `app.update()`, as its loop calls it serially (part 15's predicates decision) (part 08's F16 takes the relays' tests the same way; timed at ≤0.29 s each, so no split is needed). A frame count is refused: the relay and the child answer on their own threads, so no number of frames bounds them.

**B9 — Corner looks as HUD data** (F15, F16). Files: `command_panel/mod.rs`, `power_bar/mod.rs`, `view/match_colors/mod.rs`, `session/client-files/src/hud_file/*`, `apps/import/src/zero_hour/…` (HUD writer), and `docs/design/02-engine-core.md` (A tag marks its unit).
- [ ] `CELL`, `SIZE` and `FADE_STEPS` come from the HUD file, as the decision above shapes them; the importer writes Zero Hour's, and each test package's `hud.toml` writes the values it shows today.

#### 6. Seen outside the part

- `session/client-files/src/chassis.rs`: the chassis data lacks the ride's constants that the client hard-codes (F14). The fix spans this crate.
- `docs/design/02-engine-core.md`, A tag marks its unit: it adopts Zero Hour's 30 fade steps as an engine rule (F16).
- `network/net/src/sim_client/mod.rs:113-139`: `SimClientPlugin::build` inserts the match's resources (`MatchRate`, books) at build. The client's `resource_exists` guards (F3) rely on that order without a test that states it.

### Part 15 — test infrastructure and checks

Scope: `source/crates/test/{harness,rules,test-packages,net-harness,measure}`, `source/checks/{xtask,zero-hour-check,lan-check,soak}`, `source/.cargo/config.toml`, the workspace `Cargo.toml` (lints, profiles), `source/clippy.toml`, `source/.config/nextest.toml`. Paths are from `source/`. No cargo was run here; test times are the lead's (full run 4170 tests, 13.6 s wall).

#### 1. Summary

The fixtures are sound and mostly shared: one `FixedSession`/`FixedMatch` driver, one `InProcessMatch` on the stepper, one `LogCheck`, one allocator audit, a golden with a behaviour column and unit samples. The xtask is small, typed and tested. The defects come from five causes:

1. **Checks that pass without proving they ran, or that promise more than they check.** No structural rule reports what it examined. The nextest filter rule matches words, not test paths. The Zero Hour check keeps a stale import whenever someone forgets to bump a hand-kept version.
2. **The build tasks and profiles drift from their design and from the template.** `cargo benches` turns on no `internals`. The `checks` profile's `lto = false` is not the "no LTO" the design states. Several differences from the template carry no reason.
3. **A Zero Hour play is not one unit.** Each play is spelled in about eight places: the `Play` variant, its `PlayOutcome` variant, the dispatch arm, the judge arm, a `Golden` field, a `Measured` field, a `CheckFailure` variant, and a result type in a 2,675-line `pins.rs`.
4. **The play API forces workarounds.** `Fn` predicates force `Cell`s, an `Rc<Cell>` carries each play's work out, and the session setup is copied across plays.
5. **Three tests run past the 1 s bound when run alone.**

#### 2. Findings

##### A. A Zero Hour play is not one unit (root cause 3)

- `checks/zero-hour-check/src/play.rs:13`, `play_run.rs:118`, `play_run.rs:280–` (the `outcome` dispatch), `import_check.rs:1259–` (the judge arms), `golden.rs:38` (`Golden`), `golden.rs:~100` (`Measured`), `failure.rs` (94 `Differs<…>` variants), `pins.rs` (74 of the 75 `*Steps`/`*Ticks` types). Lens: Structure/Data.
  - The defect: a play's identity is repeated in about eight hand-synced lists, and adding one play edits six files.
  - `PlayRun { play, outcome }` holds the play twice, because `PlayOutcome`'s variant already names it. A run whose `play` says Jet while its `outcome` holds an Aircraft result is representable.
- `golden.rs:38–100` and `golden.rs:190–250` (`Measured::into_golden`). Lens: Data, one truth with two sources. `Golden` and `Measured` mirror the same 58 fields, and `into_golden` restates them a third time. `missions` and `work` are already `BTreeMap<Play, _>`, which shows the keyed shape the plays' pins could all take.
- `failure.rs` (128 variants, 94 of them `Differs<T>`). Lens: Interfaces. One failure variant per measure. No caller tells them apart, since they are only displayed, so this breaks "errors are enums of cases a caller can tell apart".
- `pins.rs` (2,675 lines). Lens: Granularity, one major type per file. It holds the maps, the 74 play result types and their `expected()` closed forms, far from the plays that produce them. Only `SkirmishSteps` lives with its play, in `skirmish_play.rs`.
- Play `run` signatures come in two shapes (Interfaces symmetry):
  - `Option<T>` plus the out-param `&mut Vec<CheckFailure>` (`jet_play.rs:44`, `aircraft_play.rs:62`, `science_play.rs`, `supply_play.rs`, `helicopter_play.rs`, `skirmish_play.rs`): each converts the `Result` of `MatchPlay::play` back by hand (`Ok(played) => Some(played), Err(f) => { failures.push(f); None }`, six copies).
  - `Result<T, CheckFailure>`, used by the plays that go through `AgainstAmerica::play` / `BaseStarts::play`.
- `golden.rs:83` names the field `defense`, but the play is `Play::Gattling`, beside `patriot` and `stinger`. Lens: naming, one word one meaning.

##### B. The play API forces workarounds (root cause 4)

- `checks/zero-hour-check/src/match_play.rs:846` (`run_until`), `:861` (`step_until`) and `:940` (`until`) take `impl Fn(&Self)`. A play that tracks state across ticks therefore wraps it in `Cell`: 14 `Cell::new` in 9 files (`aircraft_play.rs:140,142,255`, `repair_play.rs:92,113,133`, `drone_play.rs:128,147`, `capture_play.rs:122`, `jet_play.rs:116`, `hole_play.rs:73`, `line_play.rs:121`, `path_play.rs:210`, `toxin_play.rs:222`). Lens: Idiom. Each predicate is called serially on one thread, so `FnMut` is the canonical bound, as in `Iterator::find`/`position`.
- `checks/zero-hour-check/src/play_work.rs:25` `WorkSlot(Rc<Cell<Option<PlayWork>>>)`. Lens: Shared ownership. It has a single owner, `PlayRunner::run` (`play_run.rs:234`), which outlives the play: it is cloned into `PlayTools` only to pass a write slot down. A borrow `&'w mut Option<PlayWork>` in `PlayTools<'w>` replaces it.
- `jet_play.rs:44–70` and `aircraft_play.rs:62–88` copy `BaseStarts::play` (`match_play.rs:402`) line for line, with picks that `BaseStarts` constants could hold. `START_MONEY.parse()` plus `OptionPicks::named(...)` repeats 12 times. Lens: Reuse, one way to do each thing.
- `crates/test/harness/src/fixed_session/mod.rs:127` `FixedSession::picked(&[u8])` takes raw places and checks them again. All 13 zero-hour callers already hold a checked `OptionPicks` and pass `picks.places()`. Lens: API symmetry: `player_slot_picked` and `teamed` take names, while `picked` takes bytes.

##### C. Checks that do not prove they ran, or check less than they promise (root cause 1)

- **Bug, CONFIRMED by reading:** `checks/zero-hour-check/src/import_stamp.rs:40–44`. Lens: Correctness, quietly wrong.
  - The kept import is keyed on `ZeroHour::OUTPUT_VERSION` (`crates/apps/import/src/zero_hour/mod.rs:155`, a hand-raised `338`), the install's version name and the rules fingerprint.
  - An importer change that alters output without raising the version keeps the old import. The check `loaded != written` (`lib.rs:~120`) only catches files edited since the stamp. The golden's fingerprints then match the stale import, so the check passes on output the importer no longer writes.
  - No test reads `OUTPUT_VERSION` (grep: only `import_stamp.rs` names it).
  - 09-zero-hour.md, *A check keeps an unchanged import*, says a stale fingerprint shows "until a run with no import kept, as CI's". But 02-engine-core.md, *The Zero Hour check runs the asserts*, says the check runs "never in CI". The design's safety net does not exist, so the design is wrong.
- **Unsound rule, CONFIRMED by reading:** `crates/test/rules/src/nextest_filters.rs:39–60, 125–140`. Lens: Correctness/Tests.
  - The rule's doc says a rename "that leaves an override matching nothing fails here". The check only asks whether each *word* of a `test(...)` pattern is the name of some `fn` or `mod` anywhere in the named package.
  - `binary(...)` is ignored (`FilterTerm::Binary`).
  - An override whose test moved to another module, or another binary, still passes while matching nothing. Examples: the 3v3 priority filter `^runner::match_3v3::scripted_match::`, and the `generate` profile's `binary(=tests) & test(=scripts::script_api::…)`, which `cargo xtask test` depends on.
  - When such a filter matches nothing, the test silently loses its priority or its bound. Worse, `generate` writes no index, and the error only shows as a failure in an unrelated package test.
- `crates/test/rules/src/every_rule.rs:93–109`, with each rule's `fn(&Workspace)`. Lens: Tests, a check proves it ran. Each rule passes when it finds nothing, but no rule reports what it examined.
  - Examples: `cycles::no_crates_modules_import_each_other_in_a_cycle` (`cycles.rs:211`) passes if `sibling_imports` sees no file, for instance after a path-prefix change in `Workspace::sources`. The same holds for `no_production_path_starts_at_super` (`cycles.rs:199`) and the other `assert_eq!(found, Vec::new())` rules.
  - Only `citations` asserts a known population (`citations.rs:268`, `design > 20`). Rules with an `Allowlist` prove it indirectly, through their stale-entry check.
  - So a broken input wiring is "quietly wrong". The rule's own sample tests do not cover it, because they bypass `Workspace`.
- `crates/test/rules/src/cycles.rs:130` reads `production_with_comments()`, the raw text with comments *and string literals*. Lens: Correctness, low. Any `crate::x` in prose or in a string adds an import edge. It errs toward false cycles, never toward missed ones, but it contradicts 02-engine-core.md, *Structural rules*: "a scan by lines takes comments and raw strings for code". Doc links are the stated reason. Reading the doc-link paths out of `///` attributes with `syn` gives the same edges without the prose.

##### D. Build tasks and profiles drift from their design and from the template (root cause 2)

- **Bug, PLAUSIBLE (high):** `checks/xtask/src/lanes/mod.rs:242–262`. Lens: Correctness.
  - `bench_run` runs `cargo bench -p <each bench crate> --bench * --jobs N` with no `--features`. Every `[[bench]]` has `required-features = ["internals"]`, for example `crates/apps/client/Cargo.toml:185` and `checks/zero-hour-check/Cargo.toml:107`.
  - Nothing in the selection turns on `campfire-client/internals` or `campfire-zero-hour-check/internals`: no manifest depends on either crate (grep).
  - Cargo refuses a target selected by name or glob whose required features are off ("target … requires the features"), so `cargo benches` fails. Even where it builds, a bench crate's `internals` is on only through some other crate's dependency edge. That contradicts 02-engine-core.md, *One selection for every run*: "each with `internals`". The code is wrong.
  - The test `lanes/tests.rs:307` pins the featureless line.
  - To confirm: `cargo xtask benches -- --list`.
- `Cargo.toml:308–312` sets `[profile.checks] lto = false`. In Cargo, `false` means thin-*local* LTO and `"off"` means no LTO ([Cargo profiles, lto](https://doc.rust-lang.org/cargo/reference/profiles.html#lto)). 02-engine-core.md, *The Zero Hour check runs the asserts*, says "no LTO". Lens: design/code mismatch; the code is wrong for the decision's own reason, a 3 s rebuild.
  - The template measured thin-local LTO at 30 of 51 s of a dev rebuild.
  - `profile.dev` already uses `"off"`.
- Template differences with no stated reason. The template says these go to the issue log.
  - `Cargo.toml` `[workspace.lints.clippy]` lacks `undocumented_unsafe_blocks`, although `unsafe` exists, for example `crates/test/measure/src/audit_allocator.rs:173–200`.
  - `clippy.toml` lacks `avoid-breaking-exported-api = false`, so 19 lints skip public items, `needless_pass_by_ref_mut` among them.
  - `[profile.release] lto = "fat"`, where the template says thin, measured equal and faster to link.
  - `[profile.release-dev] lto = "thin"`, where the template says `false` ("as release's thin LTO across crates would redo its link on every rebuild").
  - `[profile.bench] strip = "none"` adds nothing.
- `.config/nextest.toml:100–125`. Lens: Simplicity. Two `[[profile.default.overrides]]` (capabilities' `every_pair_of_capabilities`, test-packages' `every_flaw_of_`) sit after `[profile.ci]`. A reader of the default profile, which nextest matches in order, misses them.

##### E. Tests past the 1 s bound, run alone (root cause 5)

Times are the lead's, with `--test-threads 1` and the debug test profile:

- `crates/test/harness/tests/runner/proving_match/sweep.rs:149` `a_snapshot_of_drawn_values_restores_or_is_refused_and_never_panics`: 1.07 s on every core. Each of `names.len() × 16` jobs restores the whole base snapshot (`:159`), then plays 5 ticks.
- `crates/test/net-harness/tests/prototype.rs:66` `server_and_replay_agree_on_every_tick`: 1.03 s. It runs five independent cases (`:75–81`) in one test, each a full `InProcessMatch`. 02-engine-core.md, *A match test past 1 s splits by its cases*.
- `crates/test/net-harness/tests/scenario.rs:542` `a_stall_past_its_bound_drops_the_rest_and_the_clients_step_back_to_the_server`: 1.02 s, one case. Likely cause (PLAUSIBLE): the stepped frames up to server tick 60 (`:552`), before the stall starts; confirm with a split timing.
- Close to the bound: `leak::each_client_holds_exactly_what_each_kinds_audience_admits_at_both_extremes` (0.996 s) and `spectators::a_join_burst…` (0.993 s).

##### F. Small

- `checks/soak/src/soak_peaks/mod.rs:42–60` `HEAP_MARGIN_BYTES = 0`. The `Heap { margin }` field is always 0. Lens: Simplicity, dead parameter. The design says "with no margin".

Counted by lens:

| Lens | Findings |
| --- | --- |
| Structure/Data | 5 (A1, A2, A4, B-WorkSlot, D-nextest order) |
| Interfaces | 4 (A3, A-run shapes, B-picked, A-naming) |
| Idiom | 1 (B-Fn) |
| Reuse | 1 (B-session copies) |
| Simplicity | 1 (F) |
| Correctness | 5 (C-stamp, C-filters, C-cycles text, D-benches, D-checks lto) |
| Tests | 4 (C-rules prove, E×3) |
| Config/template | 1 group (5 entries) |

#### 3. Shared ownership

| Location | Kind | Verdict | Replacement |
| --- | --- | --- | --- |
| `checks/zero-hour-check/src/play_work.rs:25` `WorkSlot` | `Rc<Cell<Option<PlayWork>>>` | Replace. One owner (`PlayRunner::run`) outlives the play. | `PlayTools<'w> { work: &'w mut Option<PlayWork> }`; `MatchPlay::end` writes through it |
| `checks/zero-hour-check/src/*_play.rs` (14 sites, 9 files) | `Cell<T>` captured by `Fn` predicates | Replace | `FnMut` predicates on `run_until`/`step_until`/`until`; plain `let mut` locals |
| `crates/test/harness/src/archetype_watch.rs:35` | `Arc<Mutex<SpawnMoves>>` | Kept. A Bevy `Observer` closure must be `'static + Send + Sync`, and the match's world must hold nothing of the watch's, since it is hashed and snapshotted; the observer and the watch overlap in lifetime. | — |
| `crates/test/net-harness/src/in_process_match/mod.rs:70`, `match_stack.rs:27`, tests (`bots.rs`, `riding.rs`, `scenario.rs`, `prototype.rs`, `leak.rs`, `short_3v3.rs`) | `Arc<ModePackages>` | Kept. The server and every client app in one process hold the same immutable loaded packages for overlapping lifetimes, and a table reuses one load across matches. Copying costs a load. | — |
| `in_process_match/mod.rs:74`, `match_stack.rs:29` | `Arc<Pace>` | Kept. `campfire-host`'s API shares one pace between every app and the console (outside the part). | — |
| `harness/src/fixed_session/mod.rs:259`, `in_process_match/mod.rs:305`, `net-harness/tests/checkpoints.rs:129`, `restore.rs:168` | `Arc<Signer>` | Kept. `UncheckedSource` / `ServerSetup` take `Arc` (outside API). | — |
| `test-packages/src/package_tree.rs:131` | `Arc<BTreeMap<PathBuf, Vec<u8>>>` into `TreeDir` | Kept. `package-disk`'s `TreeDir` API shares the tree among the directories it hands out. | — |
| `measure/src/audit_allocator.rs:44–58` | statics, `Mutex<Vec<AllocTrace>>`, `thread_local!` | Kept. `GlobalAlloc` gets no state from its caller; the lint `expect`s say so. | — |
| `measure/tests/alloc/main.rs:70–72` | `Arc<AtomicBool>` ×2 | Kept. Flags between the test thread and a worker the `threads` proxy starts. | — |
| `rules/src/workspace.rs:290–291` | `OnceLock<Vec<SourceFile>>` | Kept. A lazy read on one owner, borrowed `&` by the rule threads. | — |
| `rules/src/source_file.rs:60–65`, `parsed_code.rs:16–18` | `OnceLock`/`OnceCell` | Kept. Lazy views on one owner. | — |
| `rules/src/allowlist.rs:10` | `Vec<Cell<bool>>` | Kept. Its used-marks are written from inside `Fn` predicates of a check; `&mut` would ripple through each rule for no gain. | — |

#### 4. Proposal

##### Root causes the target removes

1. A rule or check whose "none found" is not proven: rules return what they examined, and the filter rule checks real test paths.
2. Tasks drifted from the design: the bench features, the `checks` LTO, and an import key nobody can forget to bump.
3. A play spelled in eight places: one `CheckPlay` type per play, one list.
4. API shapes that force interior mutability and copies.
5. Tests past the bound.

##### Data structures

```rust
// checks/zero-hour-check/src/check_play.rs
/// One play of the Zero Hour check: its match, what it measures, and what the rules expect of
/// that, in the play's own file with its `Steps` type.
pub(crate) trait CheckPlay {
    /// What the play measures; the golden file pins it under the play's name.
    type Steps: fmt::Debug + PartialEq + Serialize + DeserializeOwned + Send;
    /// The map its match plays on.
    const MAP: &'static str;
    fn run(packages: ModePackages, rate: NonZeroU32, tools: PlayTools<'_>)
        -> Result<Self::Steps, CheckFailure>;
    /// The steps the game's rules give, of `pinned` where no closed form gives a value.
    fn expected(pinned: &Self::Steps) -> Self::Steps;
}
```

- Invariants:
  - A play's steps, map and judge are one type, so a play can't run on one map and be judged by another's rules.
  - The trait has no default methods, so nothing can be forgotten (AGENTS.md Direction).

```rust
// checks/zero-hour-check/src/play.rs
// `plays!` is the one list: it generates `enum Play` (ValueEnum, Serialize, Ord), `Play::map`,
// and `Play::run(self, PlayInput<'_>) -> PlayJudged`, whose one match calls
// `judge::<P>` for each entry.
plays! {
    Skirmish => SkirmishPlay,
    Supply => SupplyPlay,
    Jet => JetPlay,
    Gattling => GattlingPlay,
    /* … one line per play … */
}
```

- Invariant: a play exists once.
- The macro is warranted: it generates an enum, its derive, and a dispatch from one list, which no function or generic can. This is the same shape as rustc's `declare_combined_late_lint_pass!` lint list.

```rust
// checks/zero-hour-check/src/play_run.rs
pub(crate) struct PlayRun {          // `PlayOutcome` is gone
    pub(crate) play: Play,
    pub(crate) failures: Vec<CheckFailure>,  // typed, as the import's failures are
    pub(crate) pin: Option<PlayPin>,         // none when the play did not end
}
// checks/zero-hour-check/src/golden.rs
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlayPin {
    pub(crate) steps: TomlValue,       // decoded by `P::Steps` at the judge; codec gains `TomlValue`
    pub(crate) work: PlayWork,
}
pub(crate) struct Golden {
    /* the import's measures, unchanged */
    pub(crate) plays: BTreeMap<Play, PlayPin>,   // replaces 33 play fields, `missions` and `work`
}
pub(crate) struct Measured {
    /* the import's measures */
    pub(crate) plays: BTreeMap<Play, PlayPin>,
}
```

- `Golden`/`Measured` keep one field list for the import measures and one map for the plays.
- `into_golden` checks `plays.len() == Play::value_variants().len()`.

```rust
// checks/zero-hour-check/src/failure.rs
pub(crate) enum CheckFailure {
    /* import measures and step failures, unchanged */
    PlayMoved { play: Play, differs: String },  // replaces ~70 `Differs<…Steps>` variants
    PlayUnpinned(Play),
}
```

```rust
// checks/zero-hour-check/src/match_play.rs
pub(crate) struct PlayTools<'w> {
    pub(crate) probe: Option<ProbeFile>,
    pub(crate) record: PlayRecord,
    pub(crate) work: &'w mut Option<PlayWork>,   // replaces WorkSlot
}
impl MatchPlay<'_> {
    pub(crate) fn run_until(&mut self, done: impl FnMut(&Self) -> bool) -> Option<u64>;
    pub(crate) fn step_until(&mut self, what: &'static str, done: impl FnMut(&Self) -> bool)
        -> Result<u64, CheckFailure>;
    pub(crate) fn until(&mut self, unit: StableId, directive: OrdersDirective,
        done: impl FnMut(&Self) -> Result<bool, CheckFailure>) -> Result<u64, CheckFailure>;
}
/// One way to start a play's session from picks: `AgainstAmerica` and `BaseStarts` keep their
/// constants and call it.
pub(crate) struct PlaySession { pub(crate) plan: &'static [PlayerSlotPlan], pub(crate) picks: &'static [&'static str] }
impl PlaySession {
    pub(crate) fn play<T>(self, packages: ModePackages, rate: NonZeroU32, tools: PlayTools<'_>,
        steps: impl FnOnce(&mut MatchPlay<'_>, &ModePackages) -> Result<T, CheckFailure>)
        -> Result<T, CheckFailure>;
}
```

```rust
// crates/test/harness/src/fixed_session/mod.rs
impl FixedSession {
    pub fn picked(self, picks: &OptionPicks) -> Self;   // was `&[u8]`, checked again
}
```

```rust
// crates/test/rules/src/every_rule.rs
struct Rule { name: &'static str, check: fn(&Workspace) -> Examined }
/// How many items (files, crates, filters, citations) a rule read; at least one, or the rule
/// examined nothing and fails.
pub(crate) struct Examined(pub(crate) usize);
```

- Invariant: `the_workspace_keeps_every_rule` fails, by name, on a rule that panics and on one that returns `Examined(0)`.

```rust
// crates/test/rules/src/nextest_filters.rs
/// A test as nextest names it: its binary and its path inside it.
struct TestId { package: String, binary: String, path: String }
/// A `test(...)` term in the forms the configuration writes, each matched against `TestId::path`.
enum PathMatch<'a> { Exact(&'a str), Prefix(&'a str), Segment(&'a str), Contains(&'a str) }
```

- Each `#[test]` fn of a package becomes a `TestId`:
  - The binary is `lib` for the files under `src/`, or the `[[test]]` name (or the file stem) for the files under `tests/`.
  - The path comes from the file's module path plus its inline `mod`s, read with the `syn` pass that already exists.
- A filter's sides each select at least one `TestId`. The rule panics on a form it cannot read, as it does today. No regex crate is needed, because the configuration writes only `=`, `^…::` and `(^|::)…::`.

```rust
// checks/xtask/src/lanes/mod.rs
pub(crate) fn bench_run(&self, crates: &[String], jobs: BenchJobs, criterion: &[OsString]) -> [BuildStep; 2];
// adds `--features <crate>/internals,…` for each crate
// checks/zero-hour-check/src/import_stamp.rs — unchanged; the guard is a test (see Decisions)
```

##### Ownership graph

```
check() (zero-hour-check, main thread)
├─ owns Golden (read) ─ borrowed & by every play thread
├─ owns ImportCheck → owns Measured { plays: BTreeMap<Play, PlayPin> }
└─ PlayRunner::plays → threads::Parallel::map_job   [thread boundary: &PlayRunner, &Golden cross; PlayRun returns]
   └─ PlayRunner::run(play) (play thread)
      ├─ owns ModePackages (read again on the thread; Rhai values stay)
      ├─ owns Option<PlayWork>  ← borrowed &mut by PlayTools<'w> for the play
      └─ owns MatchPlay<'p> (borrows &ModePackages, owns PlayTools<'w>, owns FixedMatch)
rules: the_workspace_keeps_every_rule
└─ owns Workspace (OnceLock sources/texts) ─ borrowed & by each rule thread → Examined
```

Every shared-ownership case is listed in section 3. Only `ArchetypeWatch`'s `Arc<Mutex>`, the net harness's `Arc<ModePackages>`/`Arc<Pace>`/`Arc<Signer>` (API-forced), and the allocator statics stay.

##### Call graph

```
PlayRunner::run(play) -> PlayRun                     [play thread]
└─ Play::run(self, PlayInput { packages, rate, tools, pinned: Option<&PlayPin> }) -> PlayJudged   (plays! dispatch)
   └─ judge::<P: CheckPlay>(input) -> PlayJudged
      ├─ P::run(packages, rate, tools) -> Result<P::Steps, CheckFailure>
      │  └─ PlaySession::play(..) -> MatchPlay::play -> steps(&mut MatchPlay) ; MatchPlay::end writes *tools.work
      ├─ P::Steps::deserialize(pinned.steps) -> Result<_, TomlError>      (CheckFailure::PlayUnpinned on miss)
      ├─ P::expected(&pinned) ; Differs::of(steps, expected) -> CheckFailure::PlayMoved
      └─ TomlValue::of(&steps) -> PlayPin                                  (bless)
ImportCheck::plays(&mut self)                         [main thread, in Play order]
└─ for run in runs: failures.extend(run.failures); measured.plays.insert(run.play, run.pin?)

every_rule::the_workspace_keeps_every_rule()
└─ Parallel::map(RULES) -> rule.check(&Workspace) -> Examined   (panic = broken; Examined(0) = broken)

Lanes::bench_run(crates, jobs, criterion) -> [bench-build, benches]
└─ cargo bench -p c… --features c1/internals,c2/internals… --bench * --jobs N [--no-run]
```

##### Module layout

- `checks/zero-hour-check/src/`:
  - `check_play.rs`: the `CheckPlay` trait and `judge`.
  - `play.rs`: `plays!` and the `Play` it makes.
  - Each `*_play.rs` holds its play type, its `CheckPlay` impl, its `Steps` type and that type's `expected` (moved out of `pins.rs`).
  - `pins.rs` keeps the maps' names and the import's count types only.
  - `play_work.rs` keeps `PlayWork` and loses `WorkSlot`.
  - `match_play.rs` gains `PlaySession`. `AgainstAmerica`/`BaseStarts` become `PlaySession` constants.
  - Edges: `*_play → check_play, match_play, failure`; `check_play → golden, failure`; `golden → play`. No play module imports another, and `pins` imports none of them.
- `crates/test/rules/src/`:
  - `every_rule.rs` gains `Examined`.
  - `nextest_filters.rs` gains `TestId`/`PathMatch` and reads the `[[test]]` table from `manifest.rs`.
- `checks/xtask/src/lanes/mod.rs`: `bench_run`'s features.

##### Decisions

- **One unit per play, listed once.**
  - The choice: a `CheckPlay` trait per play type and a `plays!` list that makes `Play` and its dispatch, as rustc keeps its lint passes in one macro list ([rustc_lint `late_lint_methods!`](https://github.com/rust-lang/rust/blob/master/compiler/rustc_lint/src/passes.rs)).
  - Refused: keeping the parallel enums, where every play costs eight edits and a mismatched `PlayRun` is representable.
  - Refused: `Box<dyn CheckPlay>`, since the set is closed and dynamic dispatch is the last resort.
  - Refused: a generic `Steps` enum, which is the `PlayOutcome` the target removes.
- **The golden pins plays by name.**
  - The choice: `plays: BTreeMap<Play, PlayPin>`, each `steps` decoded by its play's own `Steps` at the judge, as `missions` and `work` already are.
  - Refused: 33 typed fields repeated in `Golden` and `Measured`, which are two sources of one list.
  - `TomlValue` is the outside format's value, decoded at that boundary. It needs `codec` to gain `TomlValue`, as AGENTS.md says a proxy gains what a caller needs.
- **A play's moved measure is one failure case.**
  - The choice: `PlayMoved { play, differs }`. Failures are only displayed, so no caller tells the 70 apart. This is my reasoning ("errors are enums of cases a caller can tell apart").
- **Predicates are `FnMut`.**
  - Called serially on one thread, as std's `Iterator::find`, `position` and `retain` take `FnMut` ([std::iter::Iterator::find](https://doc.rust-lang.org/std/iter/trait.Iterator.html#method.find)).
  - Refused: `Fn` plus `Cell`, which hides mutation.
- **The play's work flows out by a borrow.**
  - The choice: `&'w mut Option<PlayWork>` in `PlayTools<'w>`. The runner owns it and outlives the play; `catch_unwind` takes it under `AssertUnwindSafe` as it takes `failures` today.
  - Refused: `Rc<Cell>`, since there is a single owner.
- **An import's output version is held by a test.**
  - The choice: a test of `campfire-import` on its own synthetic install pins `(OUTPUT_VERSION, digest of the packages it writes)`. A moved digest with an unchanged version fails and names the version to raise, the pattern the harness golden already uses for `StateRegistry::DATA_VERSION`.
  - Refused: the check binary's hash as the key, which 09-zero-hour.md already refuses.
  - Refused: a source hash of the importer crate, which moves on comment edits.
  - Refused: trusting CI, which runs no Zero Hour check. 09-zero-hour.md's "as CI's" is corrected.
  - Unity's and Unreal's caches key on a hand-raised importer version too ([Unity Cache Server FAQ](https://docs.unity3d.com/410/Documentation/Manual/CacheServerFAQ.html)). The test makes forgetting it fail here.
- **A rule proves it ran.**
  - The choice: each rule returns the count it examined, and the one test fails on zero. This is the user's rule "a check that finds nothing proves it ran"; the choice of a count over a sentinel sample is my reasoning.
  - Refused: a planted breach per rule in the real tree, which a fix would delete.
  - Refused: asserting only `sources().len() > 0`, which misses a single rule's wiring.
- **The filter rule matches test paths, not words.**
  - The choice: build each package's `TestId`s from the `syn` pass and select them with the three forms the configuration writes. nextest itself matches `test()` against the binary-relative path ([nextest filtersets](https://nexte.st/docs/filtersets/reference/)).
  - Refused: `cargo nextest list` in the rule, which builds every test binary (`cargo rules` must stay at about 1 s, per 02-engine-core.md *The rules run alone*).
  - Refused: a regex dependency, which the written forms don't need.
- **`cargo benches` turns `internals` on per crate.**
  - The choice: `--features <crate>/internals` for each selected crate, as 02-engine-core.md *One selection for every run* says, and `rust.md` ("`--features internals` beside a project's own feature set").
  - Refused: `--all-features`, which turns on the bench crates' other features too.
- **`checks` builds with `lto = "off"`.** That is the "no LTO" the decision names. In Cargo, `false` is thin-local LTO ([Cargo profiles](https://doc.rust-lang.org/cargo/reference/profiles.html#lto)). The plays' time is to be re-measured in the batch.

#### 5. Plan

##### Batch 1 — the unsound checks and the bench task

Files: `checks/xtask/src/lanes/{mod.rs,tests.rs}`, `source/Cargo.toml`, `crates/test/rules/src/{nextest_filters.rs,manifest.rs}`, `crates/apps/import/src/zero_hour/…` (its test) and `docs/design/{02-engine-core.md,09-zero-hour.md}`.

- [ ] `lanes/mod.rs:242`: `bench_run` passes no features, so required-features benches fail or build without `internals`. Add `--features <crate>/internals` for each crate, and update the pin in `lanes/tests.rs:307`. Confirm with `cargo xtask benches -- --list`.
- [ ] `Cargo.toml:311` `[profile.checks] lto = false` is thin-local. Set it to `"off"` per the design, and record the plays' time in 02-engine-core.md *The Zero Hour check runs the asserts*.
- [ ] `nextest_filters.rs:39–140`: the word-membership check passes stale filters and ignores `binary()`. Replace it with `TestId` and `PathMatch`, so each filter side selects at least one test.
- [ ] `import_stamp.rs:40` relies on a hand-raised `OUTPUT_VERSION`. Add the import crate's test that pins the version beside its output digest. In 09-zero-hour.md *A check keeps an unchanged import*, drop "as CI's" and name the test.

##### Batch 2 — rules prove they ran

Files: `crates/test/rules/src/every_rule.rs` and each rule module's checks (`bans.rs`, `cycles.rs`, `manifests.rs`, …).

- [ ] `every_rule.rs:22–34`: `check: fn(&Workspace)` has no proof the rule ran. Change it to `fn(&Workspace) -> Examined`; each rule returns its examined count, and the test fails on `Examined(0)`, naming the rule.
- [ ] `cycles.rs:130`: comments and strings feed import edges. Read `crate::` paths from the parsed tokens plus the doc attributes' link targets.

##### Batch 3 — tests within 1 s

Files: `crates/test/harness/tests/runner/proving_match/sweep.rs`, `crates/test/net-harness/tests/{prototype.rs,scenario.rs}`, `.config/nextest.toml`.

- [ ] `sweep.rs:149` takes 1.07 s. Split it into two tests over halves of `state_names()`, both keeping `DRAWS`. Extend the nextest filter (`^runner::proving_match::sweep::`), which already covers both.
- [ ] `prototype.rs:66` takes 1.03 s for five cases in one test. Make one test per case, each loading `lane_packages` itself (nextest runs each test in its own process, so no load is shared), as 02-engine-core.md, A match test past 1 s splits by its cases, says.
- [ ] `scenario.rs:542` takes 1.02 s. Time its phases. If the warm-up to tick 60 dominates, order once the clients' lead settles, as `SCENARIO_SCRIPTS` does at tick 60, from a setup of fewer warm-up frames; otherwise split the after-stall assertions.

##### Batch 4 — the play API

Files: `checks/zero-hour-check/src/{match_play.rs,play_work.rs,play_run.rs,*_play.rs}`, `crates/test/harness/src/fixed_session/mod.rs`, and the harness tests that call `picked` (`skirmish.rs:428`, `map_scripts.rs:50,2430`).

- [ ] `match_play.rs:846,861,940` take `Fn` predicates. Make them `FnMut`, and turn the 14 `Cell`s in 9 play files into `let mut` locals.
- [ ] `play_work.rs:25` `WorkSlot(Rc<Cell<…>>)`: replace it with `PlayTools<'w> { work: &'w mut Option<PlayWork> }`, owned by `PlayRunner::run`.
- [ ] `jet_play.rs:44–70` and `aircraft_play.rs:62–88` copy `BaseStarts::play`, and `START_MONEY` is parsed ×12. Add `PlaySession` with constants, and put the money option in one place.
- [ ] `fixed_session/mod.rs:127` `picked(&[u8])` checks again what callers already checked. Make it take `&OptionPicks`.

##### Batch 5 — one unit per play (after batch 4)

Files: `checks/zero-hour-check/src/{check_play.rs (new),play.rs,play_run.rs,golden.rs,failure.rs,import_check.rs,pins.rs,*_play.rs}`, `checks/zero-hour-check/golden.toml`, and `crates/base/codec` (gains `TomlValue`).

- [ ] `play.rs:13`, `play_run.rs:118` and its dispatch: parallel `Play`/`PlayOutcome`. Replace with `plays!` and `CheckPlay`, and delete `PlayOutcome`.
- [ ] `pins.rs`: 74 `Steps`/`Ticks` types and their `expected` live away from their plays. Move each into its play's file.
- [ ] `golden.rs:38–250`: `Golden` and `Measured` mirror 33 play fields plus `missions` and `work`. Replace them with `plays: BTreeMap<Play, PlayPin>`, and bless the file once with no measure moved.
- [ ] `failure.rs`: about 70 play `Differs` variants. Replace them with `PlayMoved { play, differs }` and `PlayUnpinned(Play)`.
- [ ] `import_check.rs:1150–` has a judge arm per play. Replace them with `judge::<P>`.
- [ ] Every play `run` gets one shape: `Result<P::Steps, CheckFailure>`. Delete the six `Option`-plus-out-param converters.
- [ ] `golden.rs:83`: the `defense` field is named for `Play::Gattling`. The pin key becomes `gattling`.

##### Batch 6 — configuration and small

Files: `source/Cargo.toml`, `source/clippy.toml`, `.config/nextest.toml`, `checks/soak/src/soak_peaks/{mod.rs,tests.rs}`, `.notes/ISSUES.md`.

- [ ] Add issue-log entries for the template differences with no stated reason: no `undocumented_unsafe_blocks`, no `avoid-breaking-exported-api = false`, `release lto = "fat"`, `release-dev lto = "thin"`, and a redundant `bench strip = "none"`. Each entry is cleared by a reason comment or by the template value.
- [ ] `nextest.toml:100–125`: the default overrides sit after `[profile.ci]`. Move them above `[profile.ci]`, keeping their order.
- [ ] `soak_peaks/mod.rs:42`: `HEAP_MARGIN_BYTES = 0` and `Heap { margin }` are dead. Remove them.

#### 6. Seen outside the part

- `crates/apps/import/src/zero_hour/mod.rs:155`: `OUTPUT_VERSION` is a hand-raised key that no test holds (the fix is in batch 1).
- `docs/design/09-zero-hour.md:24` says CI's run writes the import anew, while 02-engine-core.md *The Zero Hour check runs the asserts* says the check never runs in CI.
- `crates/base/log/src/json_layer.rs:87`: `static SHARED: Mutex<Weak<Kept>>` is process-global test state. It is forced by the process-wide `tracing` subscriber, but has no lint `expect` saying so near it (unverified).

