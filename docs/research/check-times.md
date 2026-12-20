# Check times

Where the time of a long working session went among the workspace's checks, and what a narrowed build, the LAN check's build and the Zero Hour check's plays cost, measured on 13 December 2026 at `d409da9d6` on a high-end laptop CPU of 32 threads. The laptop's builds varied by up to twice their time from one run to the next under sustained load, so each build time is a range of its runs.

## A session's runs

- **Source.** One session's command log on the `zero-hour-parity` branch, 70 h from its first command to its last, 26.7 h of it in the tools' calls: each call's time from its request to its result.
- **The tests by a filter.** `cargo xtask test -E …` ran 1,225 times, 11.0 h in all, 32 s on average; its `generate` step, which builds every test binary, a median of 11.5 s and 78.7 s at the 90th percentile, and its `tests` step a median of 1.5 s.
- **The Zero Hour check.** 403 runs, 4.7 h, 42 s on average.
- **The gate.** 167 runs, 4.7 h, 102 s on average: `lan` a median of 23.3 s, almost the same each time, `lan-build` 33.8 s, `tests` 16.3 s, `ship` 5.7 s, `benches` 2.6 s, `lint` 1.3 s.
- **The check.** 523 runs, 2.0 h, 14 s on average: `lint` a median of 3.2 s, `fmt` 2.3 s.
- **Everything else.** About 14,300 other shell commands, git and the reads of files among them, took 2.9 h.

## The tests' build

- **The test binaries.** `cargo nextest list --workspace --all-features` lists 101: 79 of libraries, 13 of integration tests, 8 of binaries and 1 of a proc-macro crate. A whole run of the 3,426 tests took 10.2 s.
- **A change of one capability.** After a touch of `crates/capabilities/projectiles/src/flying.rs`, `cargo nextest run --workspace --all-features --no-run` took 30 to 35 s, and up to 63 s in a run under load. Cargo's timings of one run of 31 s: `campfire-net` 9.5 s, then its unit tests' build 18.1 s, from 12.7 s to 30.8 s; `campfire-client` 11.0 s, then its unit tests' 8.5 s, to 29.9 s; `campfire-capabilities` 2.4 s, its unit tests' 8.0 s; `campfire-import` 3.3 s, its unit tests' 5.0 s. The units' times sum to 120.7 s, 80.7 s of them test binaries.
- **The linker.** Each binary's `.comment` names LLD 23.1.5, rustc's own, the default of `x86_64-unknown-linux-gnu`.
- **A narrowed build.** `cargo nextest run -p campfire-capabilities -p campfire-import --all-features --no-run` took 86 s the first time, building the units its selection's features give, then 5.4 to 8.0 s after the same touch; `-p campfire-projectiles` 19 s the first time, then 1.3 s. A build of the workspace after these built nothing of the narrowed ones' again, as the units of each selection sit beside each other's: 30 to 35 s, as before them.
- **Cargo's unification.** Cargo 1.100.1 answers `resolver.feature-unification` with "ignoring `resolver.feature-unification` without `-Zfeature-unification`".
- **The network crate at `opt-level = 0`.** With `--config 'profile.dev.package.campfire-net.opt-level=0'`, the build after the same touch took 69 and 83 s, its own unit tests' build 45.1 s; the runs were under load, so they show no gain, not its size.

## The LAN check's build

- **Its own selection.** `cargo lan-build`, then `build --bins -p campfire-lan-check -p campfire-server -p campfire-client -p campfire-verifier`, took 17.3 s after the touch and a build of the tests.
- **The tests' selection.** `cargo build --workspace --all-features --bins` after the tests' build took 10.1 s the first time, 0.8 s with no change, and 5.2 s after the touch and a build of the tests.
- **The features.** The workspace's packages declare five features: `internals`, and `ecs`, `emulator`, `reflect` and `udp`, which the four processes' manifests turn on through their dependencies (`campfire-net` turns on `campfire-net-stack`'s `emulator`, the client and the server `campfire-net`'s `udp`, `campfire-net-timeline` and `campfire-net-link` the `reflect` of what they use, and most capabilities `campfire-values`' `ecs`); so the tests' selection gives the four `internals` alone beyond their own build.

## The Zero Hour check's plays

- **One thread.** With the import kept and the check built, its run took 72 s, its build 15.8 s; from the kept import to its end, 56 s, its plays from about 16:07:39 to 16:08:31, one at a time, the base play's last 14 s the longest. Its peak resident memory was 357 MB.
- **Every core.** With each play on a thread of its own, each reading the mode again: 37 s, its build 16.9 s, from the kept import to its end 20.1 s, at a peak of 3,987 MB.
- **Script values.** A mode's compiled scripts and a script call's errors hold Rhai's values, which hold `Rc`s: rustc refused to send `ModeRead`, a `CheckError` or a `CheckFailure` across threads, naming `Rc<SmartString>`, `Rc<dyn Fn(NativeCallContext, …)>`, `dyn Variant` and `dyn Error`.

## Two sessions of December

Read on 19 December 2026 from the command logs of two working sessions, 14 to 19 December, each call's time from its request to its end.

- **The checks' share.** 3,592 calls of the workspace's checks took 41.4 h of about 85 h worked; the 786 calls past a minute took 28.3 h of it.
- **The Zero Hour check.** About 320 whole runs for 126 commits, a median of 59 s; a run by `--play` a median of 14 s.
- **The rules after a document's change.** `cargo xtask test the_workspace_keeps_every_rule` ran 129 times, 1.36 h, a median of 6.4 s and 120 s at the 90th percentile, as it builds every test binary first.
- **The gate.** 224 runs, 36 of them failed.

## The build's disk

Measured on 19 December 2026 at `ec435a899`, on a high-end laptop of 32 threads and 64 GB with two NVMe drives: the build of every test binary after a one-line change of `navigation`, one change after another with no pause.

- **What it writes.** About 20 GB, nearly all of it test binaries linked again: the workspace's 108 executables hold 17 GB, over half of the client's 943 MB its debug info.
- **On the system's drive, ext4.** 52, 73, 67 and 104 s, the drive at 74 to 81 °C, the processor about 70 % idle as 8 to 12 processes waited on the drive. A sequential write to it took 1.6 GB/s, then 0.39 GB/s in the next run.
- **On the other drive, btrfs with zstd.** 24, 27, 30, 24 and 29 s, about 8 GB written each, at 39 °C.
- **On the other drive, ext4.** 23, 28, 29, 27 and 29 s, about 20 GB written each, the drive at 37 °C at the start and 48 °C at the end.
- **In memory, with no debug info.** 15 s, the build directory 17 GB.
- **No debug info on the system's drive.** 9 GB written and 23 to 26 s from a cooler drive, but two allocation audits fail, as their budgets name inlined frames: `a_battle_of_the_rules_allocates_nothing_a_tick` and `reliable_messages_over_a_lossy_link_stay_in_their_budget`.
- **Debug info apart or compressed, on the system's drive.** `split-debuginfo = "unpacked"` wrote 13 GB and took 39 to 40 s; the linker's zlib compression 11 GB and 26 to 37 s.
- **Debug info apart, on 20 December.** At `645acd175`, a new public constant in `orders` relinked 32 executables, 13.2 GB without `split-debuginfo = "unpacked"` and 6.5 GB with it; the build took 18.7 to 21.1 s without it and 22.6 to 25.1 s with it, under the load of an editor's language server.
- **Other builds on the other drive, after the same change.** The Zero Hour check 7.3 s, the lint 8.1 to 8.3 s, the tests of `harness` by `--in` 7 to 10 s.

## The format

Measured on 19 December 2026 at `ec435a899`. `cargo fmt --all` took 3.3 s in each of three runs, all of it on one core; a `cargo fmt` for each 1, 3, 6 or 11 of the 87 packages, all at once, 0.94 to 1.13 s.

## The rules alone

Measured on 19 December 2026 at `ec435a899`. Once built, `cargo nextest run -p campfire-rules --all-features` took 1.2 s for its 59 tests, 0.85 s of it the tests.

## What each gate step caught

Read on 19 December 2026 from the command logs of four working sessions, 9 to 19 December: each step's line of outcome in the output of a command, the gate's, a `check`'s, a `test`'s or a step's own, a log read twice counted twice.

| Step | Lines | Failed |
| --- | ---: | ---: |
| `lint` | 2,792 | 1,382 |
| `tests` | 2,098 | 996 |
| `ship` | 182 | 2, one error in two runs |
| `lan-build` | 299 | 0 |
| `lan` | 499 | 2, a run of `cargo xtask lan` and a CI log |
| `benches` | 413 | 2, both runs of `cargo benches` |

- **Their time.** `lan` a median of 23.3 s, beside `ship`'s 10.0 s, `lan-build` 8.2 s, `benches` 2.6 s.
- **The slow tests.** A whole run names 24 to 35 tests past 1 s, the longest 3.8 s, as they share the cores.

## A crate's own dev-dependency

Measured on 20 December 2026 at `645acd175`, on the same laptop, with `split-debuginfo = "unpacked"` in the dev profile and an editor's language server running.

- **The build after an edit.** `cargo xtask test` of no test after a new public constant in `crates/capabilities/orders/src/lib.rs`, alternating five times each: with each crate's dev-dependency on itself with `internals`, 23.2, 25.2, 29.6, 30.4 and 32.1 s; without it, 22.9, 25.3, 25.4, 27.4 and 29.0 s.
- **Its order.** Sampled every 0.1 s, with the dev-dependency the client's unit tests compiled from 16.2 to 20.7 s, after its library's 10.1 to 16.0 s; without it, from 6.9 to 14.4 s, beside its library's 6.4 to 12.4 s, and `campfire-import`'s unit tests started at 2.3 s instead of 10.0 s.
- **Other crates.** Of the 2,557 crates in the registry's local cache, none lists itself under `[dev-dependencies]`, which is weak evidence, as a published manifest keeps only the dev-dependencies that name a version ([Cargo, Development dependencies](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#development-dependencies)); 75 gate code by `any(test, feature = "…")`, among them tracing-subscriber, hyper, wgpu-types, regex-automata and rand.
