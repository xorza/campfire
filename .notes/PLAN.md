# Plan

The open steps, in the order they are done, and the foundations. The rules are in [AGENTS.md](../AGENTS.md#workflow).

## Power

- [ ] **The player's check.** In the client, a player of Tournament Desert as America against the China builder bot builds a war factory, a supply center and two Patriot batteries on one power plant, sees the bar red, the batteries grey, still and silent and the minimap out, builds a second power plant and sees each come back; then as GLA trains a Rebel in 10 s ([Power](../docs/design/04-capabilities/production.md#power)).

## Model meshes

The slice of [Model meshes](../docs/design/model-meshes.md): a player of a Zero Hour skirmish sees and picks every model as before, and the client holds a third of the vertices for them, each model file holding for each primitive only the vertices its triangles draw, cleaned, in 16-bit indices where they fit, in a few buffer views, whatever game the import reads. Its facts are [Model meshes](../docs/research/model-meshes.md); its checks are that document's.

### End of the slice

- [ ] A player of Tournament Desert as America against a bot sees its base, its units, their team colors and their blended parts as before, and picks a unit and a building under the cursor, in the client; then the slice's decisions fold into `09-zero-hour.md`'s The importer, its limits into its Losses where a player may see one, and `model-meshes.md` goes.

## Selection and camera

The slice of [Selection and camera](../docs/design/selection-and-camera.md), R1a of [the roadmap](ROADMAP.md). At its end, a player of a Zero Hour skirmish selects and finds units with the original's keys:

- control groups;
- select all, all aircraft and matching units;
- the next and previous unit and worker;
- the idle worker;
- the hero;
- the command center's view;
- eight saved views.

Its facts are [Zero Hour's selection keys](../docs/research/zero-hour-selection-keys.md); its checks are the design's.

### Batch 1: the keys

It touches `client-files`' keys file, the client's input map and its command panel. It stands first, as every later act reads its chords.

- [ ] **SC1. The keys file's new acts.** `KeysFile` (`client-files/src/keys_file.rs:17`) holds no selection or view act.
  - It gains chord lists for these acts: select army, select aircraft, select matching, next and previous unit, next and previous worker, idle worker, select hero and view base.
  - It gains rows by slot for the groups' make, select, add and view and the views' save and recall.
  - The engine's own keys (`:286`) give them none.
  - A file whose chords give one chord to two acts or rows fails to read, after the engine's fill the fields it leaves out.

  Direction: one way to do each thing. Check: the design's keys file tests.
- [ ] **SC2. An act's key beats the panel's.** The panel presses a shown button by any plain key and takes it from the frame (`client/src/command_panel/mod.rs:555`), and `Act` and `ChordRow` (`client/src/input_map.rs:17`, `:41`) hold no new act. They gain the acts and rows of SC1, and `InputMap` says whether a chord is any act's. The panel presses no button by a key an act holds. `02-engine-core.md`'s A key presses a shown button is rewritten to the new order. Check: the design's input map tests.

### Batch 2: groups and views

It touches the client's selection, its camera and a new plugin of the groups. It stands after the keys, which give their chords, and before the sets, as it needs no new file of the mode.

- [ ] **SC3. Control groups.** The client keeps no group.
  - A resource of the groups, flat, each unit in one group, follows the selection's own keep (`client/src/selecting.rs`, `keep`): a unit the client no longer holds, or that its player sold or lost, leaves. A rider stays.
  - Make, select, add and view run as the design says, in `SelectionSystems`. They use `Selection::pick` and `add` (`client/src/selection/mod.rs:39`, `:58`), the press's double click time (`Press::doubles`) and `CameraRig::look_at` (`client/src/view/camera_rig/mod.rs:190`).

  Direction: a pass visits what changed. Check: the design's group tests.
- [ ] **SC4. Saved views.** No view is kept. A resource of the views, one pose for each slot of the save row, saves `CameraRig::pose` and recalls it by `set_pose` (`camera_rig/mod.rs:169`, `:181`). Check: the design's view test.

### Batch 3: the sets

It touches `client-files`, a new file of the mode, the client's pointer, its selection and its HUD, and stands after the groups, as its acts share their camera's centering.

- [ ] **SC5. The mode's selecting file.** No file names the army, the aircraft, the workers, the heroes or the bases.
  - `client-files` gains `SelectingFile`, `client/selecting.toml`, of the design's filters.
  - The client loads it as it loads the picking (`client/src/view/client_data/mod.rs:143`) and resolves it against the match's tags as the picking's tiers are. It logs an act of a chord whose filter the file leaves out.

  Direction: a name is resolved once, at the load. Check: a file reads and writes back, and one of a tag the match lacks logs.
- [ ] **SC6. Select army, aircraft and matching.**
  - `Pointer::own_kind_of` (`client/src/pointer/mod.rs:135`) takes one type on the screen or the map.
  - A walk of the player's own units shown or not, by a filter or by the selection's types, adds those on the screen that are not selected, and else the map's, through `shown_within` (`:194`).
  - The acts' answers and their clearing of an incompatible selection are the design's.

  Check: the design's set tests.
- [ ] **SC7. Stepping, the hero and the base.** Next and previous unit and worker, select hero and view base run as the design says, by stable id; a riding hero's container is its `Riding`'s. Check: the design's stepping, hero and base tests.
- [ ] **SC8. The idle worker.**
  - The client tells an idle worker by production's `Activity` (`capabilities/production/src/activity.rs:15`), from the parts its owner's client holds.
  - The idle worker act steps as the design says.
  - `HudFile` (`client-files/src/hud_file/mod.rs:21`) gains the idle worker's button, which the HUD draws with its count, dimmed at 0, and a click presses.

  Check: the design's idle worker tests and a client test of the button's count.

### Batch 4: the import

It touches the import's INI readers, its object kinds, the rules package and the written client files. It stands last but the player's check, as it gives Zero Hour what the engine now holds.

- [ ] **SC9. The original's key map.** The import writes the engine's keys with `Mouse.ini`'s press alone (`import/src/zero_hour/client/press_import/mod.rs:16`, called at `write/game_write/mod.rs:252`).
  - A reader of `CommandMap.ini` takes `Data\<language>\` (`install/mod.rs:212`), then `Data\INI\` over it.
  - The import writes each selection and view event and `STOP` as its act's chord.
  - The idle worker takes Ctrl+I.
  - Cast, learn, items and shop take none.
  - Each engine act whose key a written chord or a panel button's key takes, takes it with Shift.

  Direction: the importer takes a game's data as it is. Check: the design's import tests of the map and the keys.
- [ ] **SC10. The tags and the sets.** `ObjectKind` (`format/ini/object_ini/object_kinds.rs:28`) reads no `HERO`, `HARVESTER`, `IGNORES_SELECT_ALL` or `COMMANDCENTER`.
  - It reads them, and each type takes its tag beside `dozer`.
  - The rules package declares the five tags (`packages/zero-hour/data/rules.toml:85`).
  - The import writes `selecting.toml` beside the picking (`game_write/mod.rs:261`) and the HUD's idle worker button (`:504`).

  Check: the design's import tests of the tags; the Zero Hour check passes, its golden moved by the package's fingerprint alone.

### End of the slice

- [ ] A player of Tournament Desert as America against a bot does what the design's last check says, in the client. Then the slice's decisions fold into `02-engine-core.md` and `09-zero-hour.md`, its losses into `09-zero-hour.md`'s, and `selection-and-camera.md` goes.

## Issue log

The open items of [the issue log](ISSUES.md), by the cause they share and not one by one: each batch is one commit, an item a step takes carries its tag, and an item no step takes waits in the log. A batch whose first step investigates or asks a decision writes its later steps again once that step ends.

## Foundations
