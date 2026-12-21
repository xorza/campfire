# Campfire

An open-source (MIT/Apache-2.0) Rust engine for multiplayer games, plus importers that bring existing games onto it from the player's own copy, Generals: Zero Hour first. The sim is deterministic and server-authoritative: every session log can be replayed and verified. Game content is Rhai scripts and data in signed packages. Identity, server discovery and the marketplace use Nostr. Lightning payments are an optional module.

## Layout

- `docs/design/` — the design: the decisions every change follows ([Documents](#documents)). Read the documents of the systems a change touches before you change them. `06-script-api-reference.md` is generated from the registry by a test, never edited by hand.
- `docs/research/` — what the design is taken from: measurements and sources read, facts only.
- `.notes/ROADMAP.md` — the slices between the import and Zero Hour parity, in the order they are taken, each with its end ([Workflow](#workflow)).
- `.notes/PLAN.md` — the one plan: every open step, in the order it is done, in batches of one commit each, the mechanisms several slices share, and what the user plays to review ([Workflow](#workflow)). It lists open items only.
- `.notes/ISSUES.md` — the issue log: every open problem ([Issue log](#issue-log)).
- `source/` — engine and game code ([Checks](#checks)); `source/packages/test/` holds the packages the tests play, by game: `engine/` the generic heroes, modes and rules, `moba/` the MOBA test content; `source/packages/<game>/` an imported game's rules package, its bot scripts among its scripts.
- `../GeneralsX/` — beside this repository, not in it: [GeneralsX](https://github.com/fbraz3/GeneralsX), the released Generals and Zero Hour source with TheSuperHackers' fixes, built for Linux and macOS: the reference for Zero Hour's formats and rules. It is GPL: read it as a specification, and copy no line of it ([Zero Hour](docs/design/09-zero-hour.md#decisions)).

When code and design disagree, fix one of them, and state which one.

## Documents

A document holds what guides development and does not drift from the code, so keeping it true costs nothing when the code changes.

- **A decision, not a description.** A design document holds decisions: each is a bullet led by a short bold title, then the choice, the options refused and why, with its source, as an established engine, a game's own code or a measurement. One or two sentences; the code shows how.
- **Nothing the code, data or tests already state.** No field lists, formulas, counts, file layouts, check lists, which crate holds what, or what a system does step by step: the code, its doc comments and its tests are their record. A specification that third parties implement, as the protocol, is the one exception, for its byte layouts.
- **Facts go to `docs/research/`.** What a source says and what a measurement found, with its date, are research; the design cites them.
- **A slice's proposal is temporary.** A slice proposes its design in a document of its own, whose `Checks` guide its steps; when the slice ends, each lasting decision moves into the document of the system it governs, as its title and why, and the slice's document is deleted.
- **Code cites a decision by document and title,** `(04-capabilities/combat.md, Armor by damage kind)`, several apart by `; `, a path relative to `docs/design/`; a title holds no semicolon and no parenthesis. A test of `rules` fails on a citation whose document or title is gone, on a design cited by number, and on a document's link to no file. A research note names another note's part by a link to its heading.
- **Planned work is a decision too,** written where its system's decisions are, and marked planned.

## Direction

Every change moves the engine toward one shape. The rules and the tests that hold them are in [Structural rules](docs/design/02-engine-core.md#structural-rules).

- **What can be forgotten is a type or a trait method with no default.** A rule no type can hold is held by a type that makes the right way the short one, a test where one can see the breach, and review.
- **A module is one entry of one list.** Each module implements `Module`: its capability, its needs and uses, `declare` and `install`, none with a default; `install` holds only its systems, each in one of its module's sets, and all else is a declaration.
- **What a module adds is declared once,** and one walk of the declarations serves the install, the script API's binding, the network's lists and the declaration audit, so a new piece left out fails a test.
- **A kind is a marker, and an entity spawns whole:** each part it carries is declared on its kind and comes with its spawn, so a new entity moves between archetypes once; a derived part comes by required components or a hook, and one derived each tick is written in place.
- **A name is resolved once,** at the load, by a builder that is the check of what it resolves.
- **One word, one meaning:** module, owner, player slot, action slot, kind, part, place, callback (`Hook` is the scripts' alone), extension, `*File`, `*Data`, `*Spec`, `*Book`, `*Decl`, `*Patch`, `*Setup`, each as [Names](docs/design/02-engine-core.md#names) gives it.
- **A pass visits what changed:** no query state, structural change or allocation per item on a hot path, and a fact fixed at install or load is a fact of the schedule, not a check each tick.
- **Each crate depends only on its own layer or a lower one,** and a capability writes another's state only downward, through the owner's operations; a contract below both, in `units`, joins two capabilities with no edge between them.
- **One rendering pipeline for every game.** An importer converts its game to Bevy's standard material and the generic formats, and writes down what it loses; a need the pipeline cannot say becomes a general feature, never a path, a flag or a shader for one game.
- **The importer takes a game's data as it is, and the engine reads it as it should be.** Data of a game that is broken, inconsistent, wasteful or short of what the engine needs, as a road with no type, two names for one thing, a duplicate texture or a missing value, is the importer's to repair, merge, trim or complete, each case written down as a loss or a decision of its game, so the engine reads only standard, consistent data its formats check and holds no workaround for one game's data.
- **A capability serves every game.** It names no game, genre or constant of one game. What a game expects is configuration: its rules package supplies it as data and Rhai, and the import ships that package with the game. A need that no configuration can express becomes a general option of the capability, never a path or a flag for one game ([Games](docs/design/04-capabilities/games.md)).
- **Bevy's own mechanisms, not hand-made ones:** run conditions and `If`, observers, one-shot systems, required components, sparse-set storage, plugin groups.

## Workflow

Work goes in vertical slices, taken in the roadmap's order, and runs without stops: each decision is researched and taken, and the user reviews the result afterwards, by the commits, the documents and what `.notes/PLAN.md` lists to play. A slice ends with something new that a player plays or sees in the client, crosses every system it needs, takes each only as deep as it needs, and takes its items from the issue log and the plan. A slice goes in four steps:

1. **Decide** the slice: what the player does or sees at its end, in one or two sentences, from its roadmap entry. Parity is what a player of the original reaches by its default keys, its mouse and its panel: what only a map's or the AI's scripts reach comes with the slice that runs those scripts.
2. **Investigate** the code it touches, and how established engines and games solve the problem and why, its facts written to `docs/research/`.
3. **Propose** its design in a document of its own under `docs/design/` ([Documents](#documents)), each decision researched and taken, and its batches in `.notes/PLAN.md`, naming every system it changes. A mechanism a later slice shares, as `.notes/PLAN.md` lists them, is built for every slice that needs it, not for this one alone.
4. **Implement** the plan step by step, each step ending with `cargo xtask check` and the tests of the packages it touched, `cargo xtask test --in`, passing. The slice ends when a scripted match plays its end, the Zero Hour check's plays hold where the import or the rules package changed, and a run of the client through the game tools shows it; its decisions then fold into the system documents, and what a player should try goes to the plan's list to play.

No changes to systems outside the plan along the way: a problem outside the slice, or depth it does not need, goes to the issue log.

- **Batches.** A batch is one commit: the steps that change the same systems. It says what it touches and why it stands where it does, and ends with `cargo xtask gate` passing, the one whole run of the tests it needs.
- **Steps.** A step names what the code lacks against its design, and the part of the [Direction](#direction) it builds; an issue it takes carries the step's tag. A step's line numbers point to the code as it was written, and the step refreshes them as it starts. A step that states no check holds this one: `cargo xtask check` and `cargo xtask test --in` of the packages it touched pass; and its batch's gate, that no golden moves.
- **A step goes when it is done.**

## Issue log

The issue log is `.notes/ISSUES.md`, every open problem of the project.

- **System.** Each item names, in bold, the system whose code or data its fix changes, or, when that is not known, the system where the problem shows, under Research.
- **Sections,** in this order, each item in the one of its next step: **Decide**, the options are known and one is to be taken, after its research, by the step that takes the item, the item naming the question and its options; **Research**, the cause or the right fix is not known; **Ready**, the fix is known and waits for its turn.
- **Items.** One bullet each: its system, then what is wrong, not how to fix it. An item a plan step takes carries its tag after its system, `**Net.** **Plan: F3.**`. Within a section, items go by their systems' names.
- **Life.** A fixed item is deleted, with no history; a section with no items stays.
- **Foundations.** A problem whose cause is in the architecture or a format, as several items show one cause, also has an entry in `.notes/PLAN.md`'s Foundations: its cause, what it limits and the items it holds. The entry goes when its cause is fixed.

## Checks

Every check, test and bench runs through `cargo xtask` or an alias of `source/.cargo/config.toml`, from `source/` ([The build tasks](docs/design/02-engine-core.md#the-build-tasks)): the xtask, `checks/xtask`, runs each command of several steps, and an alias each command cargo runs alone. Nothing is installed but cargo-nextest. Never `cargo clippy`, `cargo test`, `cargo nextest`, `cargo doc` or `cargo bench` by hand: each shape of a cargo command builds units of its own. No command takes `-p` or a crate list but `cargo xtask test --in` and the alias `cargo rules`, and none runs with its own `CARGO_TARGET_DIR`, `RUSTFLAGS` or `CARGO_PROFILE_*` but the profiling build of [Benches](docs/design/02-engine-core.md#benches).

| Command | Runs |
| --- | --- |
| `cargo xtask check` | `cargo fmt` of every package, then the lint of every target with every feature, to the first failure: once a step's edits are all made, its callers and tests included |
| `cargo xtask test [--in <package>]... [nextest arguments]` | each workspace package's `package.index` and the script API's reference written again, then the tests; with arguments, those nextest selects; with `--in`, only the tests of those packages and of the two that write the generated files are built and run, for a change whose tests are there, as the gate still runs them all |
| `cargo rules` | the workspace's rules alone, which read its sources, its manifests and its documents, in seconds: after a change of documents or notes alone |
| `cargo benches [criterion arguments]` | the benches, only when the task asks for them; a full run takes several minutes, past a tool's wait, so it runs in the background |
| `cargo xtask lan`, `cargo zero-hour [out] [--play <play>] [--probe <play>:<ms>:<units>] [--record]` | the LAN check and the Zero Hour check, on request or at a slice's end; the LAN check also before a commit that changes the network crates, the server, the host or the client's start, as the local gate leaves it to CI; the whole Zero Hour check once a batch, before its commit, and the plays a change moves by `--play` until then; with `--play`, the check runs only the plays it names, a `--probe` writes a table of a play's units every `ms` to `target/zero-hour/<play>.probe`, and `--record` checks each tick's copy and replays each play's log, at four times the time |
| `cargo soak` | the soak, an hour of the 3v3's match time headless, a match after another, on request, after a change that could leak: it fails when a peak of the live heap, the entities or the archetypes over its second half passes the first's |
| `cargo replay <report> [--probe <period_ms>:<units>]` | a bug report's replay by the verifier, on request: its log replayed through the last tick its client ran, whose end it drew, with the mode its facts name, and the table of its units there printed; a `--probe` takes the table's units, and writes a table of each period before it to `target/report/<session>-<tick>.probe` |
| `cargo client [args]`, `cargo server [args]` | the client or the dedicated server, built in `release-dev`, to play, on request or at a slice's end |
| `cargo drive vocabulary [out]` | the repository's layout, the names its Rust files declare and the count of each word, on request: a review tool outside the workspace, the driver's, installed apart, which runs here once it takes a root with no drive table |
| `cargo xtask generate` | each workspace package's `package.index` and the script API's reference, after a change to a package or the API, before a run of the client |
| `cargo xtask gate` | `fmt`, the lints, the tests, the lint of the build that ships, the lint with no feature of the crates whose bare build no binary holds, and the Windows lint where rustup holds its target, to the first failure: once a batch, before its commit; where `CI` is set, as in CI, it checks the lockfile and the format, adds the LAN check and the build of every bench, and runs every step |
| `cargo xtask package` | the release build of the shipped binaries, stripped, each with its debug info beside it in `target/package` |

A change to a document or a note alone ends with `cargo rules`, and one to a manifest alone with `cargo xtask check` and `cargo rules`.

Each command runs whole: cargo builds only what a change reached, and the tests all run, but those a run names its packages for. `CAMPFIRE_BLESS=1` before `cargo xtask test` writes the tests' pinned files again, `CAMPFIRE_BLESS=1 cargo xtask test <test>` those of one test; before `cargo zero-hour`, the check's golden file. `CAMPFIRE_PROBE=<period_ms>:<units>` before `cargo xtask test <test>` writes a table of the units of each match the test plays, at that period, to `target/probe/<test>-<session>.probe`, the units `all`, `player=<n>` from 1, `team=<n>`, `type=<name>`, `ids=<id>,<id>` or `state=<state>`, as `state=stuck`. `RUST_LOG=<targets>` before `cargo xtask test <test>` writes the events a test logs at those targets, in tracing's targets syntax, as `campfire_runner=debug`, to its standard error, which a failed test's output holds; a script's `print` is a `debug` event of `campfire_runner`, in a debug build.

Cargo runs quiet, each diagnostic on one line, and nextest prints only the failures, the slow tests and a failed test's output at the end. Each step then prints one line with its time, and a run ends on `ok`, or `FAIL:` with the failed steps. So run `check`, `test` and `gate` bare, with no `| tail`, and `cargo zero-hour | tail -1`.

## Code

- **Banned calls go through their proxy crate**: files through `store`, threads through `threads`, Bevy's task pools through `app-threads`, the formats through `codec`, schedule settings and executors through `schedule`; no query runs in parallel. Only a proxy's crate root `expect`s `clippy::disallowed_methods` or `clippy::disallowed_types`, but a `thread_local!` an outside API forces, whose module `expect`s `clippy::disallowed_types` at its head, and a derive of `JsonSchema`, whose module `expect`s `clippy::disallowed_methods` at its head. When a proxy lacks what a caller needs, the proxy gains it.
- **Each operation has one home, by what it acts on:** the whole match a trait on `World`, the match's content an associated function of its module's type, a value made from the world a constructor of its own type, a test fixture a struct of the ids it places. So a module's systems and its script API's functions are associated functions of a unit type of the module, as `Casts::start_casts`, and a platform's or a proxy's entity may be a unit type, as `Native` or `DurableName`; elsewhere a function with no receiver that constructs nothing is a free function.
- **Native only.** Linux, macOS and Windows: no browser and no WebAssembly, and nothing that exists only for them.
- **No data in strings.** A fixed set is an enum, a value with rules a checked newtype, an error an enum of cases, each made where its text enters.
- **All file I/O goes through `store`**, in production code, tests and checks alike: no `std::fs`, no `Path::exists`, no `tempfile`. A read names its bound, and no code asks whether a path exists: it reads or lists, and takes `Missing`.
- **Game-bound code lives in a module named after its game**, `zero_hour`, in the crate whose interface it serves.
- **Tests run on nextest.** A new rule of a mode joins its scripted match, in a module named `scripted_match`, the one test exempt from the bound of 1 s, or, when it needs a later state, a case of its own from its setup ([A rule's case starts from its setup](docs/design/02-engine-core.md#testing-and-diagnostics)).
- **Benches run only when the user's task asks for them.** A case's id is `<kind>/<group>/<case>`, its code a `bench.rs` beside what it measures, behind `internals`; `cargo benches --exact <id>` runs one, `--list` lists them.
