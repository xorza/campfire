# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

## Research

- **Client.** A screenshot of a burning house in an imported Zero Hour match showed its dust particles cut by hard straight edges, seen once; whether the cut is the texture's, the quads' or the ground's is not known.
- **Client.** `MD_USA01`'s oil derrick shows four opaque white quads at its top now and then, as at tick 5400; whether they are the blinking lights of its model, drawn with no texture or no blend, is not known.
- **Mode.** A frame of `MD_USA01`'s scripts runs 75,000 operations of `mode.rhai` on average and 203,616 at the most, about 11 ms and 30 ms of a server's tick of 33 ms, as the frame tests each active script's conditions from Rhai; which of its work the engine could do, or a script skip, is not known.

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
