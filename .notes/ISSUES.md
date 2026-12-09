# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

## Research

- **Import.** A model file's JSON is 41 % of its bytes, 127 of the install's 310 MiB: each accessor, node and material is written out, 76,143 of the 265,503 nodes with a rotation of identity ([Model meshes](../docs/research/model-meshes.md#the-zero-hour-import)).
- **Workspace.** 37 manifests outside `source/crates/network` enable serde's `rc` feature, which serializes a value through a shared pointer once for each holder; whether a serialized type of those crates holds an `Rc` or an `Arc` is not known.

## Ready

- **Client.** A player who closes the window sends no `LeaveMatch`: the server logs `Disconnected` and holds the player slot for the grace period, where a bot's leave is logged at once.
- **Client.** A unit disabled by power shows no `Disabled` animation over its bars, as Zero Hour draws: the HUD draws no tag's icon, and the import reads no `Animation2D.ini`.
- **Import.** An animation file holds a key for every frame of a channel that does not change: of the install's 4,750,273 keys, 267,728 repeat a constant channel's first and 654,927 more lie between two keys equal to them ([Model meshes](../docs/research/model-meshes.md#the-zero-hour-import)).
- **Import.** China's power plants have no Overcharge (`OverchargeBehavior`): no toggle on their panel, no `EnergyBonus` while it is on, and no drain of their life.
- **Server.** The stop tests of the server binary, `source/crates/apps/server/tests/stop.rs`, fail a step that takes over 800 ms of wall clock, which a loaded runner reaches with the server sound.
