# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

## Research

- **Client.** A screenshot of a burning house in an imported Zero Hour match showed its dust particles cut by hard straight edges, seen once; whether the cut is the texture's, the quads' or the ground's is not known.

## Ready

- **Client.** A client that joins a match, or loads a save, after a script's fade ended plays the whole fade again over its view, as it steps the match's last fade from the tick it first holds it.
- **Client.** A unit does not flash as a player selects it, where `Drawable::friend_setSelected` tints it at once and fades the tint over 4 frames, white or in its house's color by `SelectionFlashHouseColor`, saturated by `SelectionFlashSaturationFactor`, with what shows inside it ([The scripts' sky, shakes and flashes](../docs/research/zero-hour-campaign.md#the-scripts-sky-shakes-and-flashes)).
- **Client.** A view past a map's edge with no sky shows the client's dark blue, where `W3DDisplay` clears the frame to black.
