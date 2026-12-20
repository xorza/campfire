# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Control.** A group ordered to a point outside its box keeps each unit's whole offset from its middle, so units ordered from across the map stand as far apart at the goal, some past the play area, where Zero Hour holds an offset to six of its unit's radii: a bound of the offset, or a group whose units stand far apart given no offsets.
- **Navigation.** A person's units may be sent, and walk round, outside the play area a mode moves, as `MD_USA01`'s infantry walks past the border from the base to the depot, where Zero Hour keeps a person's routes and goals within the active border and lets a computer's leave it: the routes of a person's units held to the play area, or every unit's.
- **Zero Hour.** A computer side's build of a team is refused while the side lacks the money to train a type of it, as a factory is found by `ctx.can_start`, which counts the cost, where `AIPlayer::isPossibleToBuildTeam` queues a team short of money and trains it as the money comes, in a mission's side and the skirmish bot alike: a read of whether a unit may start an action whatever its cost, or the build refused as now.
- **Zero Hour.** A mission's computer side builds only where its team sees, as a build order tests every player's place by its team's sight, where `AIPlayer::buildStructureWithDozer` tests no shroud, so a side rebuilds no building whose place it sees no more: a computer side's build that skips the sight test, or the test kept for every player.

## Research

- **Client.** A screenshot of a burning house in an imported Zero Hour match showed its dust particles cut by hard straight edges, seen once; whether the cut is the texture's, the quads' or the ground's is not known.
- **Client.** `MD_USA01`'s oil derrick shows four opaque white quads at its top now and then, as at tick 5400; whether they are the blinking lights of its model, drawn with no texture or no blend, is not known.
- **Mode.** A frame of `MD_USA01`'s scripts runs 69,000 operations of `mode.rhai` on average over the whole mission and 244,568 at the most, about 10 ms and 36 ms of a server's tick of 33 ms by the rate measured at 203,616, as the frame tests each active script's conditions from Rhai; which of its work the engine could do, or a script skip, is not known.

## Ready

- **Airfields.** A jet finds its airfields by its team alone, so one of a map's team that regards apart finds none of its player's, and one of a side no airfield of its ally's, where `findSuitableAirfield` takes the nearest with room of any side its team regards as an ally.
- **Client.** A client that joins a match, or loads a save, after a script's fade ended plays the whole fade again over its view, as it steps the match's last fade from the tick it first holds it.
- **Client.** A unit does not flash as a player selects it, where `Drawable::friend_setSelected` tints it at once and fades the tint over 4 frames, white or in its house's color by `SelectionFlashHouseColor`, saturated by `SelectionFlashSaturationFactor`, with what shows inside it ([The scripts' sky, shakes and flashes](../docs/research/zero-hour-campaign.md#the-scripts-sky-shakes-and-flashes)).
- **Client.** A view past a map's edge with no sky shows the client's dark blue, where `W3DDisplay` clears the frame to black.
- **Import.** A train makes no sound, where `RailroadBehavior` whistles as it leaves, runs with a loop and clicks over the joints.
- **Import.** A unit a map places at no health, as three named buildings of `MD_CHI01`, dies with its death's effects as the match starts, where the original stands it dead as its rubble from the first frame.
- **Import.** A map's units are placed without their own most health, mood, sight, upgrades, and look in snow or at night (`objectMaxHPs`, `objectAggressiveness`, `objectVisualRange` and `objectShroudClearingDistance`, `objectGrantUpgrade`, `objectWeather`, `objectTime`), each a loss the import writes down.
- **Import.** A mission's score screen draws the multiplayer backdrop, where the original draws its player's faction's own, `ScoreScreenImage`.
- **Import.** A mission's players take random colors each match, where each side of the original's map names its own by `playerColor`.
- **Zero Hour.** `PLAYER_DISABLE_UNIT_CONSTRUCTION` of a side a person plays bars nothing, where `Player::allowedToBuild` refuses its trains of every type that is no structure until `PLAYER_ENABLE_UNIT_CONSTRUCTION`.
- **Zero Hour.** A computer side's base pass runs at each 2 s of the map's frames, where `AIPlayer::doBaseBuilding` runs it 2 s after its last, and at once after a building of its side completes or a unit it trained comes out.
