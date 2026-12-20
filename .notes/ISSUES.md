# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide


## Research

- **Names.** `MatchNames`' team predicates, `has_team`, `has_player`, `plays_for`, `fields`, `has_allegiance` and `fits_resources`, answer yes while no mode set the teams, so a restore check that reads them before `with_teams` passes whatever the snapshot holds; whether any restore runs one then is not known.
- **Script.** A map's keys count toward no bound of a value: Rhai's data check counts a map's values alone, so a script's map holds 16,384 keys of up to 64 KiB of text each, and a call's memory is bounded only by its operations.

## Ready

- **Script.** `PendingCalls::answered` removes its answered calls from the front of a `Vec`, which moves every call that waits, at most a whole queue a tick.

