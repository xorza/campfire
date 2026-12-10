# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

## Research

- **Build tasks.** `cargo benches --list`, with the bench binaries not yet built, links every bench in the bench profile at once, and the links together took all of a 64 GB machine's memory and 10 GB of its swap before they ended.
- **Client effects.** A system an effect starts on its object, at its list's offset from its source or at a shot's barrel, stands at its drawing's root from its first frame on, as the follow of a drawing gives it the root's whole place.
- **Geometry.** A box orders the distance to its corner by the distance's nearest root, so a point closer than a reach by under half a bit is at it, not closer, where a path's end to a circle's center and two circles order by squares (07-determinism-core.md, Exact where it fits); `BodyBox::approach` takes the nearest of its edges' and corners' distances, each rounded, as one measure.
- **Import.** A W3D material pass past a mesh's first that holds no vertex material ids or no shader ids reads as material 0 and shader 0, and a mesh of no vertex material or no shader is refused for its first pass's id 0, where the game installs the mesh's first of each on its first pass alone, and only when the mesh holds one.
- **Import.** A science two special powers name gives its perk the modifier of the power whose button the command sets hold last, as production keeps a perk's modifier by the science's name alone and a second power's replaces the first's.
- **Import.** A model file's JSON is 41 % of its bytes, 127 of the install's 310 MiB: each accessor, node and material is written out, 76,143 of the 265,503 nodes with a rotation of identity ([Model meshes](../docs/research/model-meshes.md#the-zero-hour-import)).
- **Items.** A consumable whose action channels has its channel cut as it resolves when the use is its item's last, read and not run: the cast completes into its channel, the use spent then empties the slot (`capabilities/abilities/src/casts.rs:458`, `capabilities/items/src/inventory.rs:250`), and an emptied slot ends what is under way from it, so the last use's channel never ticks and its `on_interrupt` runs at once.
- **Net.** A client whose tick runs further ahead of the tick the server confirms than the rollback window, 20 ticks, as at a one-way latency of 144 ms or after a server's stall of 600 ms, refuses a rollback each frame with a warning and corrects no prediction until its timeline is back inside the window, 50 frames in a row in a swarm run.
- **Net.** On the Windows runner of CI run 48320042700, the match start the restarted server sent reached each of the two bots that joined it again 509 and 489 ms after the server logged its send, where five other runs on Windows and the same run on Linux and macOS take 1 to 3 ms; neither bot logged a send pass in between. The second bot's first frame of play then sent its scripted order stamped tick 83 where the server stood at 89, so the server applied it 6 ticks late and the LAN check failed on it.
- **Net.** A plain server takes each datagram from an address it holds no packet session of as a new peer's, so a peer that closed makes links by the repeats of its close, each answering the ping the last one opened with: each spawns, links and unlinks at once, three for one close in `a_client_unlinked_before_its_frame_heard_it_linked_never_links`.
- **Net.** A replication message that Replicon's own decode refuses, as an entity mapping, an array's length or a rule's id cut short, or a diff of a component with no history marker, which Replicon's own functions read, is dropped from the fault on with one error and counts no fault: the client stays linked with a world that differs from the server's.
- **Net.** A payload that reaches a peer in the same pass as its sender's close is not read: a packet session that ends hands over nothing it opened, and `Unlinked` empties its link's queues, so what a `Disconnect` lets leave before its close reaches the peer's frame only when one of the peer's frames falls between the two datagrams.
- **Store.** A journal whose disk stalls as its holder drops it, before its write ran two minutes, joins its worker with no bound, as does the log file at its close: a server that shuts down then, or one whose log disk stalled, does not exit until the disk answers.

## Ready

- **Airfields.** The jets an airfield holds die, and a jet's runway frees, only as a death is added (`source/crates/capabilities/airfields/src/sorties.rs:88`, `:546`): a sold airfield, which leaves with no death, leaves its parked jets alive, and a jet whose lifespan ends keeps its runway held.
- **Capabilities.** A length that data reads as a number and checks by hand, as a shop's reach, an area's radius, a retaliation's leash, reach, distance and radius, an experience share's radius, a splash's radii and a walker's radius, stays a `Num` past its read, so each reach test converts it to a `Distance` again and holds a branch for a negative one that its reader already refused.
- **Client.** A player who closes the window sends no `LeaveMatch`: the server logs `Disconnected` and holds the player slot for the grace period, where a bot's leave is logged at once.
- **Client.** A unit disabled by power shows no `Disabled` animation over its bars, as Zero Hour draws: the HUD draws no tag's icon, and the import reads no `Animation2D.ini`.
- **Console.** A thread that panics while it holds what the log's tap saw (`session/host/src/console/match_console/mod.rs`, `seen`) stops in the panic hook's own event, whose taker locks it again on that thread, so the process neither prints the panic nor exits.
- **Import.** China's power plants have no Overcharge (`OverchargeBehavior`): no toggle on their panel, no `EnergyBonus` while it is on, and no drain of their life.
- **Interaction.** A container's riders leave only as its death is added (`source/crates/capabilities/interaction/src/containers.rs:38`) or as its sale calls them out: one whose lifespan ends goes with its riders left disabled, each riding a unit that is gone.
- **Mcp.** `sim_run` hints that a repeat of a call changes nothing more, and a repeat of a run of a count of ticks runs that many ticks again.
- **Net.** `LocalId` is inserted on every connection and no code reads it; `PeerId::Address` names a client's `LocalId` alone.
- **Net.** The client's attach of a received child to a parent that arrives after it (`RemoteParent`), and the prune of a diff receiver to its history's front, skip an entity the client holds disabled.
- **Net.** The port map's tests bound a fake gateway's answer by tries of 20 and 40 ms and a fake router's documents after its announcement by 50 ms of wall time, which a slow runner passes: on the macOS runner of CI run 48433863074 the search of `a_gateway_with_no_pcp_server_gives_way_to_a_upnp_router`, of the same 50 ms, found no router twice.
- **Projectiles.** `CurveData`'s fields are public beside its checked `new`, so a literal passes by its check of a point's fraction and height, a negative `follow` and a life of 0.
- **Server.** The stop tests of the server binary, `source/crates/apps/server/tests/stop.rs`, fail a step that takes over 800 ms of wall clock, which a loaded runner reaches with the server sound.
