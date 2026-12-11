# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Platform.** A file created for its user alone on Windows builds its security descriptor again each time, five calls a file (`source/crates/base/platform/src/windows.rs`), and no build or lint here covers that unsafe code, as the Windows target is not installed. Whether to add it: `rustup target add x86_64-pc-windows-gnu`, after which the descriptors can be built once a process with the gate's Windows lint over the change; or leave the code as it is, checked by CI's Windows job alone.

## Research

- **Build tasks.** **Plan: IL25.** `cargo benches --list`, with the bench binaries not yet built, links every bench in the bench profile at once, and the links together took all of a 64 GB machine's memory and 10 GB of its swap before they ended.
- **CI.** The macOS job of the run of `5ca222482` ended cancelled 15 minutes after it started, with no step run, while the Linux and Windows jobs ran on; its cause is not known.
- **Client.** **Plan: IL21.** A turret's node whose clip moves it without turning it is written by the clip each frame, so its turn takes its own turned rotation as its base, and turns further each frame a clip plays.
- **Client effects.** **Plan: IL21.** A system an effect starts on its object, at its list's offset from its source or at a shot's barrel, stands at its drawing's root from its first frame on, as the follow of a drawing gives it the root's whole place.
- **Client.** **Plan: IL21.** Whether a blended effect part inside smoke draws in order on each side of the map's origin was not looked at in a window since the group mesh's box became what the transparent phase sorts by (`source/crates/apps/client/src/view/effects/group_mesh/mod.rs`).
- **Import.** A model file's JSON is 41 % of its bytes, 127 of the install's 310 MiB: each accessor, node and material is written out, 76,143 of the 265,503 nodes with a rotation of identity ([Model meshes](../docs/research/model-meshes.md#the-zero-hour-import)).
- **Logging.** **Plan: IL29.** A binary writes each line of its terminal log to standard error on the thread that logs it (`source/crates/base/logging/src/logging/mod.rs`, the terminal's layer of `Logging::subscriber`), so a write that blocks holds that thread, a frame's among them. On the Windows runner of CI run 48320042700, where the LAN check gives each process a file as its standard error, each of the two bots that joined the restarted server again stood 507 and 489 ms inside its log of `the match started`: between the terminal line's time and the JSON line's, which differ by under 0.25 ms for every other event of the run, the server's log of each player slot taken 0.9 and 0.4 ms before the terminal line. The second bot's first frame of play then sent its scripted order stamped tick 83 where the server stood at 89, so the server applied it 6 ticks late and the LAN check failed on it. What held the two writes was not found; five other runs on Windows and the same run on Linux and macOS show none.
- **Net.** **Plan: IL30.** A burst that follows a gap on a lossy link grows, in the frame it arrives, a reliable channel's window and its list of due messages, an ordered channel's list of ready messages and the server bridge's list of received packets, each past the size a 20-frame outage of the link left it at, and bevy_replicon's map of the mutation messages not yet acknowledged grows as its removals leave it tombstones, in a frame that differs with the platform: the allocation audit's lossy fixture names each in its budget.
- **Net.** **Plan: IL31.** A client whose tick runs further ahead of the tick the server confirms than the rollback window, 20 ticks, as at a one-way latency of 144 ms or after a server's stall of 600 ms, refuses a rollback each frame with a warning and corrects no prediction until its timeline is back inside the window, 50 frames in a row in a swarm run.
- **Net.** **Plan: IL32.** A replication message that Replicon's own decode refuses, as an entity mapping, an array's length or a rule's id cut short, or a diff of a component with no history marker, which Replicon's own functions read, is dropped from the fault on with one error and counts no fault: the client stays linked with a world that differs from the server's.

## Ready

- **Platform.** The macOS platform code fails the lint on CI (run 48667667106): `source/crates/base/platform/src/macos/mod.rs` holds an unnecessary qualification (line 84) and two implicit borrows as raw pointers (lines 44 and 61), and its tests fail to build, a `to_ne_bytes` called on an integer of no type (`macos/tests.rs`, line 33).
- **Platform.** The Windows platform code fails the lint on CI (run 48667667106): `source/crates/base/platform/src/windows.rs` holds an implicit borrow as a raw pointer (line 92).
- **Rules.** `citations::a_heading_is_named_by_its_anchor_and_a_link_to_none_is_found` fails on CI's Windows runner (run 48667667106): it finds broken every link of its sample, `../a.md#one-title` and `../c.rs#L4` among them, where Linux finds three.
