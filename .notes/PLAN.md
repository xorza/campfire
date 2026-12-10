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

### Batch 1: Zero Hour

It touches the import, the client's HUD and the Zero Hour check, and stands after the engine's batches, as each of its steps needs a run on the install.

- [ ] **IL15. China's power plants overcharge.** The import reads `OverchargeBehavior`: the toggle on the panel, the `EnergyBonus` while it is on and the drain of the plant's life (Direction: a capability serves every game).
- [ ] **IL16. A unit disabled by power shows its animation.** The import reads `Animation2D.ini` and the HUD draws a tag's icon over the unit's bars.
- [ ] **IL17. A W3D pass that names no list reads as the game leaves it.** Count the install's meshes whose pass holds no vertex material ids or no shader ids, those whose first pass's first stage names no texture, and those of the obsolete materials chunk; then decide, by what the game draws of them, whether a pass of no vertex material takes a white one, a pass of no shader draws nothing, and the first texture stays ([A pass that names no list](../docs/research/zero-hour.md)).

### Batch 2: the shapes

It touches every capability that reads a length and the import's three largest types, and stands last: wide and mechanical, it goes when no slice is under way, so no other batch rebases over it.

- [ ] **IL19. A length is a `Distance` past its read.** A shop's reach, an area's radius, a retaliation's leash, reach, distance and radius, an experience share's radius, a splash's radii and a walker's radius stay a `Num`, so each reach test converts it again and branches on a negative one its reader refused (Direction: a fact fixed at install or load is a fact of the schedule, not a check each tick). Check: no golden moves.
- [ ] **IL20. The import's three large types part by what each holds.** `LooksImport`, `GameWrite` and `ProductionImport` each fill a file of 875 to 1,119 lines in one `impl`, and `GameWrite` passes the map of the terrain textures it wrote through four of its methods. Check: the import's output is the same bytes.

### Batch 3: what a window shows

It touches the client's view, and stands wherever the MCP server's binary is built, as its step is a look and no fix is known.

- [ ] **IL21. Look at the three.** A turret's node that a clip moves turns further each frame the clip plays; a system an effect starts on its object stands at its drawing's root; and whether a blended effect part inside smoke draws in order on each side of the map's origin was never looked at. See each in a window, by `view_screenshot`, and write each one's cause into the log.

## Foundations
