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

### Batch 2: a reliable channel's count

It touches `net-channels` alone, and stands first of the network's batches: its bound is the transport's, below the timelines and the replication that send through it.

- [ ] **IL30. A reliable channel holds a count of messages.** A reliable channel's window, due list and waiting list, and an ordered receiver's ready list, start empty and grow in the frame a burst reaches a new most, where the design reserves each at its channel's count as the link opens and refuses a message past it as `Backlogged` (11-net-stack/transport.md, A reliable channel holds a count of messages, planned). Builds: what can be forgotten is a type, the count a field of the channel's setup with no default but the stack's. Check: the lossy audit's budget names no list of `net-channels` (`SENDING`, `PAST_GAP`'s ready list), and a case sends one message past the count and sees the link end `Backlogged`.

### Batch 3: the client's prediction bound

It touches `net-sync` and `net-prediction`, and stands after the transport's batch: it bounds what the client predicts, over the links the transport bounds.

- [ ] **IL31. A client predicts no further than its rollback window.** The input timeline's lead objective grows with the round trip past the rollback window, and a client the server leaves behind keeps predicting past it, refusing a rollback each frame, where the design caps the objective at the window and holds the prediction at its edge until the server's ticks come back (11-net-stack/time.md, A client predicts no further than its rollback window, planned). Builds: a pass visits what changed, the hold a run condition of the prediction's schedule. Check: a case of a one-way latency of 144 ms keeps the lead at the window and refuses no rollback; a case of a server stall of 600 ms holds the client at the window's edge, refuses no rollback, and corrects its prediction once the server's ticks come back.

### Batch 4: Replicon's refusal

It touches `net-replication`, and waits for a release of Replicon that gives a signal of the messages it refuses, which the engine asks of it upstream.

- [ ] **IL32. Replicon's own refusal counts a fault.** A message Replicon's own decode refuses is logged and dropped, and counts no fault, where the design counts it once Replicon signals it (11-net-stack/replication.md, Replicon's own refusal counts a fault, planned). Builds: a name is resolved once, the signal read where `ReceiveFaults` is. Check: a case of an update cut short in an entity's mapping ends the client's link as a fault.

### Batch 5: the benches' build

It touches the build tasks, and stands last: its step measures the bench builds' memory, which waits for a machine free of other work.

- [ ] **IL25. `cargo benches --list` links what fits.** With the bench binaries not yet built, it links every bench at once, past the machine's memory; its links run as many at once as fit, or it lists the binaries built (Benching: A bench build fits in RAM). Measure first the peak of each heavy bench's link alone, as the bench profile links each by `release`'s fat LTO at one codegen unit.

## Foundations
