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

### Batch 1: a test's wait

It touches the server's stop tests and the port map's tests, and stands first: a run that fails by its timing alone costs every later batch its gate and its CI.

- [ ] **IL1. Decide what bounds a test's wait.** The stop tests fail a step that takes over `PATIENCE`, 800 ms of wall clock (`source/crates/apps/server/tests/stop.rs:25`), and the port map's tests bound a fake gateway's answer by tries of 20 and 40 ms and a fake router's documents by 50 ms: a loaded runner passes each bound with the code sound. The options, each with who bounds a test so, go to the user as one decision, and its answer is written with its system's testing decisions.
- [ ] **IL2. The tests wait as decided.** The stop tests and the port map's tests take the bound of IL1. Check: each passes on a machine whose every core is busy.
- [ ] **IL3. The Windows runner's late match start.** On CI run 48320042700 a restarted server's match start reached its two bots 509 and 489 ms after its send, and the LAN check failed on the order that followed. Find what held the two bots' receive, and whether it is IL1's cause or one of its own; a cause of its own goes back to the log as what it is.

### Batch 2: a unit's end

It touches the units' contracts, the airfields and the containers, and stands second, as its items are the ones a player sees: a runway held for good, riders left disabled. Its cause is the foundation [A unit's end](#foundations).

- [ ] **IL4. Investigate the ends.** A sale and a lifespan's end take a unit away with no death, and a pass that reads `Added<Dead>` never hears of either (`source/crates/capabilities/airfields/src/sorties.rs:88`, `:546`; `source/crates/capabilities/interaction/src/containers.rs:38`). List each such pass of the capabilities and what an end with no death leaves it holding, read how established engines tell a death from a removal, and propose one contract of a unit's end, for review (Direction: what can be forgotten is a type or a trait method with no default).
- [ ] **IL5. The airfields and the containers take a unit's end by it.** A sold airfield's parked jets, the runway of a jet whose lifespan ends, and the riders of a container whose lifespan ends. Check: a case of each from its setup; no golden moves.
- [ ] **IL6. A consumable's last use keeps its channel.** The cast of an item's last use completes into its channel, the spent use empties the slot, and the emptied slot ends what is under way from it (`capabilities/abilities/src/casts.rs:458`, `capabilities/items/src/inventory.rs:250`), read and not run. Run it in a case first; it joins this batch if IL4's contract is its fix, and takes a batch of its own if not.

### Batch 3: an entity a client holds disabled

It touches the prediction, the interpolation and the replication's pre-spawns, and stands here as it completes the prune of the last commit, which follows a front that no cut moves.

- [ ] **IL7. Show it.** A test in which a client holds a replicated entity disabled while the server sends it: the length of its confirmed history and its diff receiver's cursors after, and whether a client of a match holds any such entity, as a rider. Its result decides IL8, or narrows the design's decision to the server (11-net-stack/replication.md, Each gate of a link and an entity is a Replicon filter, and each query over replicated entities reads the disabled ones).
- [ ] **IL8. The cuts and the pre-spawns read it.** `PredictionHistory::prune_confirmed` (`source/crates/network/net-prediction/src/prediction_history/mod.rs:216`), the interpolation's drain (`source/crates/network/net-interpolation/src/interpolate/mod.rs:170`) and the two observers of an added `PreSpawned` (`source/crates/network/net-replication/src/pre_spawned_plugin.rs:27`, `pre_spawned_receiver_plugin.rs:47`) skip a disabled entity. Check: IL7's test holds a bounded history, and a pre-spawn spawned disabled is signed and listed.

### Batch 4: a link's close

It touches the packet sessions' endpoint, the connection layer and the client's join, and stands after the batches above, as its first step is research with no fix known.

- [ ] **IL9. Investigate the close.** Three items of the close path: a plain server makes a link of each repeat of a closed peer's close; a payload that reaches a peer in the same pass as its sender's close is not read; and a replication message Replicon's own decode refuses counts no fault. Find each one's cause and how QUIC's and ENet's closes answer the first two, and propose the fixes, for review.
- [ ] **IL10. A closed window leaves its match.** The client sends `LeaveMatch` only from its join's own leave (`source/crates/network/net/src/sim_client/join_link.rs:301`), so the server holds a closed window's player slot for the grace period. It stands on IL9's second item: what a `Disconnect` lets leave before its close. Check: a case in which the server logs the leave in the frame it arrives.
- [ ] **IL11. `ClientSocket::local_address` goes.** No code calls it (`source/crates/network/net-socket/src/client_socket.rs:34`).

### Batch 5: a process that does not exit

It touches the host's console and `store`, each alone, and stands here as each is small and neither waits for another.

- [ ] **IL12. A panic under the log's tap prints and exits.** A thread that panics while it holds what the tap saw (`session/host/src/console/match_console/mod.rs`, `seen`) locks it again in the panic hook's own event. Check: a test whose thread panics with the lock held ends with the panic printed.
- [ ] **IL13. A journal's and a log file's close have a bound.** A journal whose disk stalls as its holder drops it joins its worker with no bound, as does the log file at its close. Decide the bound and what a close past it loses, then hold it.

### Batch 6: Zero Hour

It touches the import, the client's HUD and the Zero Hour check, and stands after the engine's batches, as each of its steps needs a run on the install and the golden's refresh moves pins the user reads first.

- [ ] **IL14. The golden file at the import's version.** The check's golden was last written at output version 101 and the version is 106: run `cargo zero-hour` on the install, read each pin that moved, as the bases' bots' match end of tick 22,675 against 21,984 and the missing `production` and `progression` drop tables, and bless it with the user's word. It stands first in its batch: until it holds, nothing checks what the later steps change.
- [ ] **IL15. China's power plants overcharge.** The import reads `OverchargeBehavior`: the toggle on the panel, the `EnergyBonus` while it is on and the drain of the plant's life (Direction: a capability serves every game).
- [ ] **IL16. A unit disabled by power shows its animation.** The import reads `Animation2D.ini` and the HUD draws a tag's icon over the unit's bars.
- [ ] **IL17. A W3D material pass past the first reads as the game installs it.** A pass that holds no vertex material ids or no shader ids reads as material 0 and shader 0, and a mesh of none is refused, where the game installs the mesh's first of each on its first pass alone.
- [ ] **IL18. A science's perk keeps each power's modifier.** Production keeps a perk's modifier by the science's name alone, so a second special power's replaces the first's.

### Batch 7: the shapes

It touches every capability that reads a length and the import's three largest types, and stands last: wide and mechanical, it goes when no slice is under way, so no other batch rebases over it.

- [ ] **IL19. A length is a `Distance` past its read.** A shop's reach, an area's radius, a retaliation's leash, reach, distance and radius, an experience share's radius, a splash's radii and a walker's radius stay a `Num`, so each reach test converts it again and branches on a negative one its reader refused (Direction: a fact fixed at install or load is a fact of the schedule, not a check each tick). Check: no golden moves.
- [ ] **IL20. The import's three large types part by what each holds.** `LooksImport`, `GameWrite` and `ProductionImport` each fill a file of 875 to 1,119 lines in one `impl`, and `GameWrite` passes the map of the terrain textures it wrote through four of its methods. Check: the import's output is the same bytes.

### Batch 8: what a window shows

It touches the client's view, and stands wherever the MCP server's binary is built, as its step is a look and no fix is known.

- [ ] **IL21. Look at the three.** A turret's node that a clip moves turns further each frame the clip plays; a system an effect starts on its object stands at its drawing's root; and whether a blended effect part inside smoke draws in order on each side of the map's origin was never looked at. See each in a window, by `view_screenshot`, and write each one's cause into the log.

## Foundations

- **A unit's end.** A unit leaves a match by a death, by a sale or by its lifespan's end, and the last two take it away with no death, where the capabilities learn of an end by `Added<Dead>` alone: what one unit holds for another, as an airfield its jets and a container its riders, outlives the end of either that is no death. It limits each capability that keeps state for another unit. Items: Airfields, Interaction, of Batch 2.
