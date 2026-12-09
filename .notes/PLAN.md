# Plan

The open steps, in the order they are done, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow).

## Power

- [ ] **The player's check.** In the client, a player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).

## Model meshes

The slice of [Model meshes](../docs/design/model-meshes.md): a player of a Zero Hour skirmish sees and picks every model as before, and the client holds a third of the vertices for them, each model file holding for each primitive only the vertices its triangles draw, cleaned, in 16-bit indices where they fit, in a few buffer views, whatever game the import reads. Its facts are [Model meshes](../docs/research/model-meshes.md); its checks are that document's.

### Batch 3: the triangles' order

It touches the geometry type and Zero Hour's model builder, which says which primitives blend, and stands last, as no step needs it. The import's output version rises.

- [ ] **MM5. Vertex cache order for an opaque primitive.** A primitive's triangles go in the game's order, which the install's meshes, 18 vertices at the median, lose under 0.7 % by. The geometry type orders the triangles of a primitive that blends nothing and holds more vertices than a cache of 16 by meshoptimizer's scores, in integers, then numbers its vertices by first use; the builder says which primitives blend, by their material's key (`model_builder.rs:267`). Check: the design's geometry test of the order.

### End of the slice

- [ ] A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor, in the client; then the slice's decisions fold into `09-zero-hour.md`'s The importer, its limits into its Losses where a player may see one, and `model-meshes.md` goes.
