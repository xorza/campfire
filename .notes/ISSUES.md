# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Import.** A map's script call whose parameters, healed, are not its kind's count and types refuses the whole map with `MapError::ScriptParam`, where `ScriptAction::ParseAction` makes such an action a no-op and plays the map; the options are the refusal, or the call dropped and written down as a loss.
- **Net stack.** `EndpointSetup.conditioner` and `UdpSetup.conditioner`, the link model an endpoint applies to each datagram it receives, are public, and no binary sets them: one test of `net-endpoint` does. So nobody plays over a real socket with an emulated network in front of it, which the conditioner's comment gives as its use. The question is whether the client and the server take the model as an option of theirs, or the option leaves the stack.

## Research

- **Names.** `MatchNames`' team predicates, `has_team`, `has_player`, `plays_for`, `fields`, `has_allegiance` and `fits_resources`, answer yes while no mode set the teams, so a restore check that reads them before `with_teams` passes whatever the snapshot holds; whether any restore runs one then is not known.
- **Navigation.** The planner's open cells keep a heap for each bucket of totals, each of which grows on its own the first time a search waits more cells in it than any search before, so a crowd that crosses a field of half-meter cells and back allocates in a search of its 880th tick, past every leg's first.
- **Navigation.** A walker's `Route` grows its waypoints when a route of more waypoints than its walker had comes, so that crowd allocates again in its 3,350th tick.
- **Script.** A map's keys count toward no bound of a value: Rhai's data check counts a map's values alone, so a script's map holds 16,384 keys of up to 64 KiB of text each, and a call's memory is bounded only by its operations.
- **Units.** `LoweredSamples` is sent whole on each change, so each building placed sends every sample the match lowered so far to every client, about 30 KB a placement late in a match. Replicon's diff replication takes a part that implements its `Diffable`, which only `units` or Replicon may implement for it, and `units` may not import Replicon.
- **Zero Hour check.** A kept import in the check's output directory held 164 of the 18,677 files its `package.index` lists, its directories' times those of its import, after four runs of the check had played on it; the fifth failed to load its mode, as `client/animations/abarfrccmd.abarfrccmd.glb` was missing.

## Ready

- **Build.** The workspace's patch of `bevy_replicon` names `https://github.com/xorza/bevy_replicon` at `39ec0a23`, a repository GitHub no longer serves, so a machine with no clone of it in cargo's cache, as CI's macOS runner, fails to load the workspace.
- **Checks.** The Zero Hour check's bench loads the import of `~/zh-package` before criterion's filter takes its ids, so `cargo benches --exact` of another crate's bench fails when that import is older than the importer's output.
- **Net.** `campfire-net-stepper` calls `EndpointPieces::plain_server` and `plain_client`, which `campfire-net-packets` builds only with its `internals` feature, and its manifest does not enable that feature: a build that leaves the feature off, as `cargo xtask test --in campfire-net-prediction` does, fails to compile the stepper.
- **Script.** `PendingCalls::answered` removes its answered calls from the front of a `Vec`, which moves every call that waits, at most a whole queue a tick.
- **Units.** A build's location in the world is named a place, against 02-engine-core.md, A place is a position in an ordered whole: `OrderRefs::Place` and its `QueuedPlace`, `LoadedPlace` and `GroundLocation`, `BuildPlaces`, `PlaceSearch`, and the `place` of `RefMap`.

