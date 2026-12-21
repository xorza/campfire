# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Import.** A map's script call whose parameters, healed, are not its kind's count and types refuses the whole map with `MapError::ScriptParam`, where `ScriptAction::ParseAction` makes such an action a no-op and plays the map; the options are the refusal, or the call dropped and written down as a loss.
- **Net stack.** `EndpointSetup.conditioner` and `UdpSetup.conditioner`, the link model an endpoint applies to each datagram it receives, are public, and no binary sets them: one test of `net-endpoint` does. So nobody plays over a real socket with an emulated network in front of it, which the conditioner's comment gives as its use. The question is whether the client and the server take the model as an option of theirs, or the option leaves the stack.

## Research

- **Names.** `MatchNames`' team predicates, `has_team`, `has_player`, `plays_for`, `fields`, `has_allegiance` and `fits_resources`, answer yes while no mode set the teams, so a restore check that reads them before `with_teams` passes whatever the snapshot holds; whether any restore runs one then is not known.
- **Script.** A map's keys count toward no bound of a value: Rhai's data check counts a map's values alone, so a script's map holds 16,384 keys of up to 64 KiB of text each, and a call's memory is bounded only by its operations.

## Ready

- **Script.** `PendingCalls::answered` removes its answered calls from the front of a `Vec`, which moves every call that waits, at most a whole queue a tick.
- **Units.** A build's location in the world is named a place, against 02-engine-core.md, A place is a position in an ordered whole: `OrderRefs::Place` and its `QueuedPlace`, `LoadedPlace` and `GroundLocation`, `BuildPlaces`, `PlaceSearch`, and the `place` of `RefMap`.

