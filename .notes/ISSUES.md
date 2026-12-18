# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

## Research

- **Rules package.** The skirmish AI's bots give guard orders that the orders capability drops as `no_scan`, 4 in the Zero Hour check's `skirmish-ai` play, for units of a type with no idle scan or no sight among a team the scripts send to guard.

## Ready

- **Client.** A play muffled off the screen passes through rodio's low pass, which filters a file's interleaved samples as one stream, so a stereo file's channels each take the other's history; every sound Zero Hour's import writes is mono.
- **Client.** The test `the_join_plays_the_chosen_session_by_the_players_key` of `lobby_screen` asserts that its match's process is still held after the update in which it starts, but the process refuses its line at once, so when its end is seen within that update the test fails, as it did once in CI on Linux.
- **Combat.** A landmark bridge that dies goes with its death's 9 ticks, its footprint with it, where the original keeps it standing as its `RUBBLE` model for the rest of the match, as no die module of `EuropeanLandmarkBridge` destroys it; Killing Fields, a skirmish map, holds one.
- **Package.** **Plan: R32 4e.** The load checks a modifier or an action a mode's script names as text against the content of the script's own package, where its call resolves it in the mode's package, so the rules package's mode script cannot name a modifier the mode's data declares, as `NAMED_SET_HELD` needs, and a literal of its own package's content passes the load to fail at its call.
- **Navigation.** `RouteBudget::planned` in `route_budget.rs` holds the comment "A widening: `u64::from` is no const fn." twice in a row.
