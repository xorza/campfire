# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Navigation.** A person's units may be sent, and walk round, outside the play area a mode moves, as `MD_USA01`'s infantry walks past the border from the base to the depot, where Zero Hour keeps a person's routes and goals within the active border and lets a computer's leave it: the routes of a person's units held to the play area, or every unit's.
- **Zero Hour.** A computer side's build of a team is refused while the side lacks the money to train a type of it, as a factory is found by `ctx.can_start`, which counts the cost, where `AIPlayer::isPossibleToBuildTeam` queues a team short of money and trains it as the money comes, in a mission's side and the skirmish bot alike: a read of whether a unit may start an action whatever its cost, or the build refused as now.
- **Zero Hour.** A mission's computer side builds only where its team sees, as a build order tests every player's place by its team's sight, where `AIPlayer::buildStructureWithDozer` tests no shroud, so a side rebuilds no building whose place it sees no more: a computer side's build that skips the sight test, or the test kept for every player.

## Research

- **Client.** A screenshot of a burning house in an imported Zero Hour match showed its dust particles cut by hard straight edges, seen once; whether the cut is the texture's, the quads' or the ground's is not known.
- **Client.** `MD_USA01`'s oil derrick shows four opaque white quads at its top now and then, as at tick 5400; whether they are the blinking lights of its model, drawn with no texture or no blend, is not known.
- **Mode.** A frame of `MD_USA01`'s scripts runs 69,000 operations of `mode.rhai` on average over the whole mission and 244,568 at the most, about 10 ms and 36 ms of a server's tick of 33 ms by the rate measured at 203,616, as the frame tests each active script's conditions from Rhai; which of its work the engine could do, or a script skip, is not known.
- **Navigation.** In `MD_USA03`, the crusaders the person's factory trains reach no ground east of the river at x ≈ 1170 m between z ≈ −2050 m and −2400 m: ordered to the tunnel at (1604, −1838), they stand on its west bank at (1015, −2185); whether the map has a crossing the import or the pathing grid drops is not known.
- **Script.** The script API's reference joins the types a call's forms take at a place of their arguments across every form, so `add_modifier`'s forms of three arguments read `duration_ms: ms or map` and `given: ms or map`, where each takes one; a binding is not tied to the form it serves.

## Ready

