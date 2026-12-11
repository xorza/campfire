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

### Batch 2: CI's other platforms

It touches `platform`'s macOS and Windows code and `rules`' citations test, and stands first of the batches no bench waits on: CI's macOS and Windows gates fail on these alone since run 48667667106, so every later batch's CI is red there until it lands. No target of either is installed here, so CI alone builds and lints them: the batch ends with a push and both gates green, not with `cargo xtask gate`.

- [ ] **IL33. The macOS platform code passes its lint and builds its tests.** `macos/mod.rs` passes `&mut len` where `sysctl` takes a raw pointer (lines 44 and 61) and names `mem::size_of`, which the prelude holds (line 84); `macos/tests.rs` folds a mask from an untyped `0` (line 33), which leaves `to_ne_bytes` no integer type, and names `mem::size_of` too. Builds: one behavior on every OS, the platform's code held to the lints the others are. Check: CI's macOS `check` job passes its lint and its tests.
- [ ] **IL34. The Windows platform code passes its lint.** `windows.rs` passes `&mut route` where `GetBestRoute` takes a raw pointer (line 92). Builds: as IL33. Check: CI's Windows `check` job passes its lint.
- [ ] **IL35. A link's target is found by its path on every OS.** `citations::a_heading_is_named_by_its_anchor_and_a_link_to_none_is_found`'s sample compares a resolved link's target to its known files as text, `docs/a.md`, and `lexical` joins a Windows path by `\`, so on Windows every link of the sample reads broken; the workspace's own check of its documents lists folders by the path and passes. Compare the sample's targets as paths, so the test holds on every OS. Builds: one behavior on every OS. Check: CI's Windows `check` job passes its tests.

### Batch 3: the model files' JSON

It touches the import's GLB writer, and stands after the model meshes slice, whose decision leaves the JSON as it is (model-meshes.md, The JSON stays as it is): its first step measures the files that slice writes, and the batch's later steps are written once it ends.

- [ ] **IL36. Measure what a model file's JSON holds, and propose its layout.** A model file's JSON was 41 % of its bytes on 9 December, 117 of 301 MiB once the slice's buffers were laid out again: its accessors, nodes, buffer views, animations and materials, 76,143 nodes writing a rotation of identity and 12,691 a translation of zero, which glTF holds as their defaults. Measure each member's bytes in the import the slice writes, and what each glTF allows to leave out or share: a default, an accessor's bounds where glTF asks for none, a buffer view shared by its accessors, a material each file repeats; then propose the layout, its savings and how the client's load reads it, as a decision with its sources. Builds: the importer takes a game's data as it is, and the engine reads it as it should be.

### Batch 4: the benches' build

It touches the build tasks, and stands last: its step measures the bench builds' memory, which waits for a machine free of other work.

- [ ] **IL25. `cargo benches --list` links what fits.** With the bench binaries not yet built, it links every bench at once, past the machine's memory; its links run as many at once as fit, or it lists the binaries built (Benching: A bench build fits in RAM). Measure first the peak of each heavy bench's link alone, as the bench profile links each by `release`'s fat LTO at one codegen unit.

## Foundations
