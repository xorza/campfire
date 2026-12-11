# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Platform.** A file created for its user alone on Windows builds its security descriptor again each time, five calls a file (`source/crates/base/platform/src/windows.rs`), and no build or lint here covers that unsafe code, as the Windows target is not installed. Whether to add it: `rustup target add x86_64-pc-windows-gnu`, after which the descriptors can be built once a process with the gate's Windows lint over the change; or leave the code as it is, checked by CI's Windows job alone.

## Research


## Ready

- **Platform.** **Plan: IL33.** The macOS platform code fails the lint on CI (run 48667667106): `source/crates/base/platform/src/macos/mod.rs` holds an unnecessary qualification (line 84) and two implicit borrows as raw pointers (lines 44 and 61), and its tests fail to build, a `to_ne_bytes` called on an integer of no type (`macos/tests.rs`, line 33).
- **Platform.** **Plan: IL34.** The Windows platform code fails the lint on CI (run 48667667106): `source/crates/base/platform/src/windows.rs` holds an implicit borrow as a raw pointer (line 92).
- **Rules.** **Plan: IL35.** `citations::a_heading_is_named_by_its_anchor_and_a_link_to_none_is_found` fails on CI's Windows runner (run 48667667106): it finds broken every link of its sample, `../a.md#one-title` and `../c.rs#L4` among them, where Linux finds three.
