# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide


## Research

- **Client.** A screenshot of a burning house in an imported Zero Hour match showed its dust particles cut by hard straight edges, seen once; whether the cut is the texture's, the quads' or the ground's is not known.
- **Client.** `MD_USA01`'s oil refinery beside its derrick, `TechOilRefinery`, shows four opaque white quads round the top of its round tank, as at tick 5400: its model's four red lights, of the additive material `pmredlight` with a white emissive light, which should draw as a red glow; why they draw white and opaque is not known.
- **Client.** A local `MD_USA01` match at normal speed allocates 11.5 million times a second, 0.9 GB, in the client's process, server and client together, as its vitals showed after tick 5400; what allocates is not known.
- **Net.** A local `MD_USA01` match at quadruple speed, whose server reached some 40 ticks a second, froze about once a second: the client's session to its own server counted 16 to 24 packets a second lost on the loopback, held its window at its least, 2,400 bytes, and resent some 2,440 of its 2,445 mutation acks a second, while it received 4 mutation messages a second and held 40 of its 60 frames; whether the server's late passes read as losses or the acks' resends feed the loss is not known.
- **Zero Hour check.** The usa03 play trains missile defenders at the person's barracks, which stands north of every border the mission switches to, where a player of the original neither sees nor selects it and its pathfinder finds no way out for a person's unit; without them its army falls at the village's tunnels, as at (1996, −1710).

## Ready

