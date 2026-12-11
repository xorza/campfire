# Plan

The open steps, in the order they are done, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow).

## Power

- [ ] **The player's check.** In the client, a player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).

## Model meshes

The slice of [Model meshes](../docs/design/model-meshes.md): a player of a Zero Hour skirmish sees and picks every model as before, and the client holds a third of the vertices for them, each model file holding for each primitive only the vertices its triangles draw, cleaned, in 16-bit indices where they fit, in a few buffer views, whatever game the import reads. Its facts are [Model meshes](../docs/research/model-meshes.md); its checks are that document's.

### End of the slice

- [ ] A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor, in the client; then the slice's decisions fold into `09-zero-hour.md`'s The importer, its limits into its Losses where a player may see one, and `model-meshes.md` goes.

## Issue log

The open items of [the issue log](ISSUES.md), by the cause they share and not one by one: each batch is one commit, an item a step takes carries its tag, and an item no step takes waits in the log. A batch whose first step investigates or asks a decision writes its later steps again once that step ends.

### Batch 1: what a window shows

It touches the client's view, and stands once the MCP server connects, as its step is a look and no fix is known.

- [ ] **IL21. Look at the three.** A turret's node that a clip moves turns further each frame the clip plays; a system an effect starts on its object stands at its drawing's root; and whether a blended effect part inside smoke draws in order on each side of the map's origin was never looked at. See each in a window, by `view_screenshot`, and write each one's cause into the log.

### Batch 2: geometry's exact distances

It touches `geometry`, and stands alone: its fix may move the determinism goldens, which no other batch should share.

- [ ] **IL28. A box orders its corner's distance exactly.** `BodyBox::approach` orders the distance to a corner by its root rounded to nearest, so a point closer than a reach by under half a bit is at it, where a circle orders by squares (07-determinism-core.md, Exact where it fits). Order each edge's and corner's distance exactly, as the circles do. Check: a case of a point half a bit inside a reach of a corner is inside it.

### Batch 3: the terminal's log

It touches `logging`, and stands after the engine's smaller batches: its step asks a decision.

- [ ] **IL29. The terminal's log blocks no thread.** A binary writes each line of its terminal log to standard error on the thread that logs it, which held two bots 0.5 s each on CI's Windows runner. Decide what a full buffer does to the terminal's lines, then write them through a worker as the log file's are (02-engine-core.md, Every thread is a job of one list).

### Batch 4: the network's bounds

It touches the network stack and its use of Replicon, and stands last: each step investigates first, and writes its fix as a step of its own once it ends.

- [ ] **IL30. A burst after a gap grows no list past its bound.** Find the bound of each list a burst grows in the frame it arrives: a reliable channel's window and due messages, an ordered channel's ready messages, the server bridge's received packets, and Replicon's map of the mutations not yet acknowledged.
- [ ] **IL31. A client past the rollback window.** A client further ahead of the server's confirmed tick than the window refuses each rollback and corrects no prediction until its timeline is back inside it; find what established netcode does there, as a resync or a slower clock, and propose it.
- [ ] **IL32. A replication message Replicon refuses counts a fault.** Replicon logs its own decode's refusal and drops it, so the client stays linked with a world that differs from the server's; find a way to see the refusal, by Replicon's API or the engine's use of it.

### Batch 5: the benches' build

It touches the build tasks, and stands last: its step measures the bench builds' memory, which waits for a machine free of other work.

- [ ] **IL25. `cargo benches --list` links what fits.** With the bench binaries not yet built, it links every bench at once, past the machine's memory; its links run as many at once as fit, or it lists the binaries built (Benching: A bench build fits in RAM). Measure first the peak of each heavy bench's link alone, as the bench profile links each by `release`'s fat LTO at one codegen unit.

## Foundations
