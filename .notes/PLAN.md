# Plan

The open steps, in the order they are done, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow).

## Power

- [ ] **The player's check.** In the client, a player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).

## Model meshes

The slice of [Model meshes](../docs/design/model-meshes.md): a player of a Zero Hour skirmish sees and picks every model as before, and the client holds a third of the vertices for them, each model file holding for each primitive only the vertices its triangles draw, cleaned, in 16-bit indices where they fit, in a few buffer views, whatever game the import reads. Its facts are [Model meshes](../docs/research/model-meshes.md); its checks are that document's.

### Batch 1: the file's layout

It touches the import's GLB builder alone, and stands first, as it changes no vertex and every later step writes through it.

- [ ] **MM1. One buffer view for each kind of data.** `GlbBuilder::accessor` appends each accessor's bytes to the one buffer and `view` pushes a buffer view for it (`gltf/glb_builder.rs:372`, `:403`), 440,498 views in the install's files. The builder keeps a run of bytes for each kind, vertex attributes by element size, indices, and data no mesh draws, gives each accessor its offset in its run, and `encode` (`:315`) lays the runs out as the file's views, each of its stride where glTF asks one (Direction: what a module adds is declared once). Check: the design's GLB builder test of views and offsets; the model and animation tests read their accessors through the reach-ins as before (`:437`).
- [ ] **MM2. Indices in 16 bits where they fit.** `GlbBuilder::indices` writes every index in 32 bits (`gltf/glb_builder.rs:217`, `Elements::INDICES` at `:61`), where the install's largest mesh holds 1,592 vertices. It writes 16 bits when each index is below 65,535 and 32 otherwise. Check: the design's test of 65,534 and 65,535; the client's fixture test of Bevy's glTF loader, on a model the import's test pins beside the textures' fixtures (`texture/mod.rs:46`), reads `Indices::U16`.

### Batch 2: a primitive's own vertices

It touches the import's `gltf/` and Zero Hour's model builder, and stands after the layout, whose accessors it writes many more of. The import's output version rises.

- [ ] **MM3. The geometry type and its repairs.** Zero Hour's model builder repairs a mesh itself: `fill_zero_normals` (`zero_hour/model_import/model_builder.rs:421`, called at `:211`) and the finite coordinates of `coordinates` (`:370`). A geometry type of `gltf/` takes a mesh's vertices and triangles as a format holds them and makes both repairs; the builder gives it W3D's, and holds neither (Direction: the importer takes a game's data as it is, and the engine reads it as it should be). Check: the design's geometry tests of the repairs; the model import's tests of zero normals and `NaN` coordinates hold their values.
- [ ] **MM4. Each primitive its own cleaned vertices.** The builder writes one position, normal and color accessor for a mesh (`model_builder.rs:212`, `:249`) and each group of triangles indexes them whole (`:250`, `:290`), so Bevy loads 10.6 M vertices for the 3.4 M the install's triangles draw. The geometry type gives each primitive its triangles without those of two corners at one place, and the vertices they draw, those equal in every bit as one, in the order of first use; the builder writes each primitive's accessors from it, and a primitive left with no triangle is not written (Direction: one rendering pipeline for every game). Check: the design's geometry tests of what survives, of skins and of the corners written out; the model import's tests of two materials and a second pass; a model's top stays; the Zero Hour check passes with its golden unmoved; the package measured again gives the design's counts, and the research note takes them.

### Batch 3: the triangles' order

It touches the geometry type alone, and stands last, as it orders what the batch before leaves and no step needs it.

- [ ] **MM5. Vertex cache order for an opaque primitive.** A primitive's triangles go in the game's order, which the install's meshes, 18 vertices at the median, lose under 0.7 % by. The geometry type orders the triangles of a primitive that blends nothing and holds more vertices than a cache of 16 by meshoptimizer's scores, in integers, then numbers its vertices by first use; the builder says which primitives blend, by their material's key (`model_builder.rs:267`). Check: the design's geometry test of the order.

### End of the slice

- [ ] A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor, in the client; then the slice's decisions fold into `09-zero-hour.md`'s The importer, its limits into its Losses where a player may see one, and `model-meshes.md` goes.
