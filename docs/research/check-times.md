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
