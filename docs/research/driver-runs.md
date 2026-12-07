# Driver runs

What `cargo drive` did for this workspace, read from its run log, and what cargo, nextest and an established workspace do in its place, measured and read on 7 December 2026.

## The run log

- **Source.** The driver's run log, `$XDG_STATE_HOME/drive/2026-10.jsonl` and `2026-11.jsonl`, its runs whose root is this workspace's `source/`: 10,858 runs from 19 October to 22 November 2026, drivers 0.2.0 to 0.2.7, 75.0 h in all: `check` 8.1 h, `test` 34.8 h, `gate` 16.4 h, `run` 12.2 h, `bench` 3.5 h.
- **A passing run's median.** `check` 4.8 s, `test` with no arguments 36.3 s, `gate` 72.7 s.
- **Method.** A step's saving is the count of its skipped runs times the mean time of its runs that ran.

### A passed step skipped

A step that passed is skipped while no file it reads changed.

| Command | Step | Runs | Skipped | Mean when run | Saved |
| --- | --- | ---: | ---: | ---: | ---: |
| `check` | `fmt` | 5,486 | 327 (6.0 %) | 1.9 s | 0.17 h |
| `check` | `lint` | 5,486 | 132 (2.4 %) | 3.5 s | 0.13 h |
| `test` | `build` | 1,870 | 12 (0.6 %) | 23.3 s | 0.08 h |
| `test` | `index` | 3,716 | 45 (1.2 %) | 10.2 s | 0.13 h |
| `test` | `reference` | 2,649 | 28 (1.1 %) | 0.7 s | 0.01 h |
| `test` | `tests` | 3,716 | 0 | 11.4 s | 0 |
| `gate` | `fmt` | 662 | 221 (33.4 %) | 1.9 s | 0.12 h |
| `gate` | `lint` | 661 | 285 (43.1 %) | 3.6 s | 0.28 h |
| `gate` | `ship` | 661 | 19 (2.9 %) | 5.2 s | 0.03 h |
| `gate` | `cross` | 652 | 17 (2.6 %) | 9.9 s | 0.05 h |
| `gate` | `tests` | 661 | 164 (24.8 %) | 25.0 s | 1.14 h |
| `gate` | `lan.1`, `lan.2` | 661 | 9 (1.4 %) | 45.1 s | 0.11 h |
| `gate` | `benches` | 661 | 8 (1.2 %) | 7.9 s | 0.02 h |

In all, 2.26 h. Outside the gate a step is almost never skipped: each `check` and `test` follows an edit.

### The tests narrowed to the crates a change reaches

- **Only the gate narrows.** `test` runs its tests whole each time; the gate's test step runs only the crates a change since its last pass reaches.
- **Of the gate's 419 test steps that ran and passed,** 337 were narrowed, a median of 7.5 s, and 82 ran whole, a median of 27.3 s; at that difference the narrowing saved about 1.86 h.
- **A whole run of the tests,** `test` with no arguments and nothing to compile, took a median of 24.4 s over 817 runs.

The skip and the narrowing together saved about 4.1 h, 5.5 % of the 75 h.

## Cargo and nextest

- **What `cargo run` hands its program.** A probe binary run by `cargo run` under cargo 1.100.1 saw, beyond the shell's own variables, `CARGO`, `CARGO_HOME`, `CARGO_MANIFEST_DIR`, `CARGO_MANIFEST_PATH`, fourteen `CARGO_PKG_*`, `LD_LIBRARY_PATH`, and rustup's `RUSTUP_HOME`, `RUSTUP_TOOLCHAIN`, `RUSTUP_TOOLCHAIN_SOURCE` and `RUST_RECURSION_COUNT`. The driver removes `CARGO`, `CARGO_MANIFEST_DIR`, `CARGO_MANIFEST_PATH` and `CARGO_PKG_*` from each process it starts, as a build script that runs again when `CARGO_MANIFEST_DIR` changes, `ring`'s, and each crate above it built again after each build outside the driver (`drive` at `dcb1db7`, `src/process.rs`).
- **No alias redefines a built-in.** `cargo report` is cargo's own command, and a probe workspace whose `.cargo/config.toml` aliased `report` to `run --` ran cargo's command under cargo 1.100.1, as aliases cannot redefine a built-in ([Cargo's configuration](https://doc.rust-lang.org/cargo/reference/config.html#alias)).
- **A `-p` selection still resolves features over what it names.** The setting that unifies features over the whole workspace, `resolver.feature-unification`, is unstable, behind `-Zfeature-unification` ([RFC 3692](https://rust-lang.github.io/rfcs/3692-feature-unification.html), [rust-lang/cargo#14774](https://github.com/rust-lang/cargo/issues/14774)).
- **The benches' selection.** `cargo tree -e normal,build,dev` with the 19 crates that hold a `[[bench]]` named by `-p` resolves 582 packages and features, with `--workspace` 616; 36 lines of dependencies outside the workspace differ, as `bytes` with `std` against `default,std` and `futures-util`, which gains `channel`, `io`, `sink` and `std` under `--workspace`.
- **Nextest's reporting is configuration.** `status-level`, `final-status-level`, `failure-output` and `success-output` are keys of a profile in `.config/nextest.toml`; `--show-progress` is a flag alone ([nextest's configuration reference](https://nexte.st/docs/configuration/reference/)).

## rust-analyzer's tasks

Read at its `master` on 7 December 2026.

- **Aliases into its xtask beside plain cargo.** `.cargo/config.toml` names `xtask = "run --package xtask --bin xtask --"`, `codegen` and `dist` into the xtask, beside `lint` and `tq`, aliases of cargo's own commands.
- **A generated file writes itself and fails.** `test-utils`' `ensure_file_contents` compares a generated file with what the code writes, and on a difference writes the file and fails the test, "Some files were not up-to-date", so a second run passes (`crates/test-utils/src/lib.rs`).

## The xtask's gate

Measured on 7 December 2026 at `47c51a7b9`, on a high-end laptop CPU of 24 cores, after a `cargo xtask test` of the same tree.

- **An unchanged tree.** `cargo xtask gate`: `fmt` 2.1 s, `lint` 0.5 s, `ship` 0.3 s, the Windows lint skipped, its target not installed, `tests` 25.9 s, `lan-build` 0.5 s, `lan` 23.2 s, `benches` 0.4 s: 53 s, against the driver's passing median of 72.7 s.
- **The first gate after a change of two crates.** `ship` 5.3 s, the lint of the default members' build the `check` before it does not build; the rest as above.
- **The package.** `cargo xtask package` on Linux: the release build of the four shipped binaries 1,129 s from a cold release directory, the eight moves of their debug info 9 s; each stripped binary holds a `.gnu_debuglink` naming its `.debug` file.
- **A change of a test package's script.** One `cargo xtask test` wrote its index, and every test that loads the package passed; the verifier's pinned session log, which holds the package's digest, failed, as a golden does on such a change.
