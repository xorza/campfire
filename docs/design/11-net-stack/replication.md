# Replication

How a replicated entity's settings reach the members of its hierarchy.

## Hierarchy inheritance

The aspects are `Replicate`, `PredictionTarget`, `InterpolationTarget`, `Rooms` and manual
visibility.

- **A member follows its root for each aspect, unless it overrides that aspect.** One generic
  public marker, `Overridden<A>`, records the override, and its removal makes the member follow
  again. Refused: a provenance marker on the copies (`ReplicateCloned` and its two target
  counterparts) beside an override marker for rooms and visibility. The two polarities gave three
  rules for one question, and a copy marker could not tell a removal by the user from a missing
  copy, so a member could never stop following a target.
- **Absence is a value.** A member follows its root's absence too, and a member that removes an
  aspect while its root has one overrides it. This is how a member stops being predicted, or
  replicates to everyone while its root is in rooms. Refused: absence as a transient state that
  the next root change fills, which made those choices impossible.
- **A write equal to the root's value is a follow.** Observers cannot tell a user's insert from
  the hierarchy's write, so a member write that leaves the member's component unequal to the
  root's overrides, and an equal one follows. Manual visibility is an exception. Its write API
  tells user writes from the hierarchy's, so a direct write on a member overrides without a
  comparison across every sender.
- **An entity joins with what it holds.** At its first attachment, a component that differs from the
  root's, or manual visibility that hides it from a sender differently than the root, is an
  override. Everything else follows. A reattachment follows the new root and keeps the overrides.
  The hierarchy walk attaches the shallowest roots first, so no child joins an intermediate root for
  one flush and follows a value that was its own.
- **Detaching never widens what an entity replicates.** An entity that leaves its root drops the
  copies that let it replicate (`Replicate` and the two targets) and keeps the copies that limit
  where it replicates (`Rooms` and manual visibility) as its own. Refused: one rule for all
  aspects. Dropping the filters makes an entity with its own `Replicate` public when it leaves
  its parent, and keeping the grants makes an unparented child continue to replicate.

## The sender

- **A paused app still sends.** A send follows the fixed loop's step, once a frame, so a paused
  app, which runs no step, would send nothing; while `Time<Virtual>` is paused, the send
  interval runs on real time and a send goes with no step, mapped to the tick the timeline
  stands at, as several Replicon ticks may map to one. A link that joins a paused app, as a
  replay's viewer joins a replay held at a report's tick, so takes its state. Refused: a send of
  a replay's own, which a paused load or a join of a paused local match would also need.
- **A confirmed history keeps each state as the server sent it** (decided 2026-12-21). A
  received state is explicit, an equal one too, and holds the Replicon tick of its message, which
  an equal tick's later state replaces only from a message as new: Replicon applies a pass's
  messages newest first, so an older state can land after a newer one, at a later tick or at the
  same one when a paused app sends twice in a tick. An anchor marks only a tick another system
  proves unchanged. Refused: an equal state stored as an anchor, which a late older state then
  moves onto, so a toggle sent A, B, A rolled back; the last state written at a tick, which kept
  the older of a paused tick's two sends.
- **A client that both targets name is predicted alone.** `InterpolationYield`, a mirror of the
  prediction target's mode, is a second filter of `InterpolatedSend` that hides it on each link
  the prediction target names, as Replicon shows a component where every filter of its scope does,
  and the sender logs each such link.
  Refused: both markers, with which prediction and interpolation both write the component; a
  receiver that drops `Interpolated` beside `Predicted`, which leaves an entity on neither
  timeline when the prediction target goes; a field of `InterpolationTarget` kept in step, which
  hierarchy inheritance compares and would rewrite.
- **A filter reads a disabled entity for every link.** Every visibility filter is Replicon's own
  `add_visibility_filter`, whose observers read the disabled entities as the filter comes, as a
  link connects and as its client component comes or goes (`bevy_replicon` 0.45.11,
  `server/visibility.rs`), and a test of the rooms holds it: without it a rider the server holds
  disabled kept, on a link that joined while it rode, a filter's bit unset, so its owner's state
  stayed hidden for good, and an enemy's rider reached the link. Refused: the stack's own three
  observers beside Replicon's, which `bevy_replicon` 0.45.2 needed and its later releases repeat.
- **Each gate of a link and an entity is a Replicon filter, and each query over replicated
  entities reads the disabled ones.** A link shows an entity exactly while it holds its
  `ReplicationSender`, by `ToSenders`, a filter `Replicated` requires; and the queries of the
  hierarchy, its inheritance, the yield to a prediction target, a controlling link's end, a
  disconnect's cleanup, a diff receiver's prune, the prediction's and the interpolation's upkeep
  of a confirmed history and the observers of a pre-spawn take `Allow<Disabled>`, as the server
  holds a rider disabled and replicates it, and its player's client holds it so while it receives
  it: a client's history of a hero that rode a moving container grew a state a tick with no cut.
  The passes that set a live part's value, a rollback's snap and the interpolation's apply, still
  pass over a disabled entity. Refused: a filter bit swept by three observers of the stack's own,
  which skipped the disabled entities: a disabled rider was not hidden at a detach, and one
  disabled between the detach and the new sender stayed hidden for good. Source: `bevy_replicon`
  0.45.11, `server/visibility.rs`, whose observers each query with `AllowDisabling`.
- **The stack takes three of Replicon's 32 scopes and each optional plugin its own.**
  `Replicate`, `PredictionTarget` and `ToSenders` are the stack's, as `STACK_FILTER_SCOPES`
  states and a test of the built server pins; a server adds `RoomPlugin`, `ControlPlugin`,
  `NetworkVisibilityPlugin` or `InterpolationTargetPlugin` for the feature it uses, of one, one,
  three and two scopes. Refused: every plugin in the server's group, which took ten scopes of a
  server that used four and left the sim's kinds none to grow into; merging two data kinds into
  one filter, which frees a bit at the price of a mode that cannot set them apart, the option
  left when the 32 are spent. Source: `bevy_replicon` 0.45.11,
  `server/visibility/registry.rs`, whose `register_scope` panics at the 33rd.
- **Each frame prunes every diff receiver to its history's front.** The prune drops a late pending
  diff below the front; such a diff would hold interpolation's floor, and so the front, for good.
  Refused: a prune only on a confirmed tick change or a moved front, which then never runs; a late
  diff refused at the receive with the prune moved into the holders, a change of two holders to
  spare one storage lookup for each entity.
- **Replicon stays, and its importers are a list.** The stack replicates through Replicon, as
  its lineage does (lightyear "uses bevy_replicon to enable world replication features",
  [lightyear](https://docs.rs/lightyear/latest/lightyear/)), and a rule of `rules` names each
  crate that may depend on it with what it takes; the session's `VisibilityFilter` is Replicon's
  extension point for an app, used as one. Refused: a filter API of the stack's own between the
  session and Replicon, a mirror that hides no variation; vendoring it, which ends the patch and
  the ceiling of 32 scopes at the price of owning its code, the pick once the scopes are spent;
  owning replication, a rewrite nothing found justifies; the bridges to Replicon in a subtree of
  `net-replication`, which imports it in most of its modules.
- **Replicon's own refusal counts a fault** (decided 2026-12-11). Each message Replicon cannot
  read or apply, which it logs and drops, its own decode's or a write function's, it tells by a
  `ReplicationError` message, and one unlinks the server as a protocol violation: the updates are reliable and never sent again, so the client's world would differ
  from the server's for good. Upstream counts none, so the workspace patches Replicon to a fork's
  commit on its release that adds the message, offered upstream, until a release holds it
  ([Net bounds](../../research/net-bounds.md#a-replication-message-replicon-refuses)). Refused: a
  tracing layer that counts Replicon's error events, which reads its log's callsites and breaks
  unseen when they change; a count in Replicon's `ClientReplicationStats`, a diagnostic that is
  kept only when its resource is present and starts again at each disconnect; a count of the
  engine's own in Replicon's storage, which saw only its write functions' failures.
- **The server alone ends a replicated entity's life on the receiver.** The server sends a despawn
  for each entity it despawns or hides, so the receiver's despawn of an entity detaches each
  `Remote` entity that only local entities hold under it and despawns those local entities with it,
  and every lifecycle path despawns through `DespawnReplicated`. The received `ChildOf` is kept as
  `RemoteParent`, and `ChildOf` is its view while the parent is mapped. Refused: Bevy's recursive
  despawn, which ends each member the server keeps when its root stops replicating, is hidden, is
  despawned late by interpolation, or is cleaned up at a disconnect; a sender that hides the members
  first, which leaves the receiver's own despawns recursive. Source: Unreal does not destroy the
  actors attached to an actor it destroys, and an app that wants them gone destroys them itself
  (Epic Developer Community, "How can you destroy attached actors when parent is destroyed?").
- **The value on screen is its own component.** A frame rule maps a fixed-tick component `C` to a
  visual component `V` the app names, which each frame writes from `C`'s last two ticks at the fixed
  overstep, and on an entity that is not frame-interpolated from `C`'s live value; `C` keeps the
  simulated value, so every fixed tick, a rollback's replay among them, reads the simulation, and a
  correction offsets `V` only where a frame rule of `C` writes it, as only that write takes the
  offset away again. Source: Bevy's `physics_in_fixed_timestep` example, and Unity Physics'
  graphical smoothing, which writes `LocalToWorld` and leaves `LocalTransform`. Refused: the visual
  written into `C` and the simulated value restored before the fixed loop, which leaves every other
  entry into the fixed schedule, a rollback's replay among them, to remember the restore; frame
  interpolation and correction deleted, as no shipped code uses them, which loses the feature for a
  future game.
- **Every despawn of the replication crates is `DespawnReplicated`, in a proxy crate of its own.**
  `net-replication`, `net-interpolation` and `net-prediction` each have a `clippy.toml`, the
  workspace's plus its own entries, that bans Bevy's despawns, and `net-despawns`, the one crate
  whose root exempts that ban, holds `DespawnReplicated`, which every despawn of the three calls; on
  an entity with no `Remote` entity under it, as each on a server, it despawns as Bevy does.
  Refused: an `expect` at each other despawn naming why its entity is not a replicated one, which
  judges each site by hand and keeps a despawn that is safe only while no `Remote` child exists; a
  hook or an observer, as Bevy can stop no despawn and queues the despawn of each child from its own
  hook (`bevy_ecs` 0.20, `relationship/mod.rs`); the rule in documentation alone, which a new
  despawn bypasses unseen; a workspace-wide entry, which would send every crate's despawns through
  the network stack.
- **A pre-spawn's tick is the simulated one, and the receiver makes its pre-spawns in `FixedMain`.**
  Only the simulation of a tick gives the client and the server one tick for a
  spawn, and only a spawn in `FixedMain` is made again by a rollback's replay, so a default hash
  or a receiver's pre-spawn outside it panics. Refused: the last simulated tick outside
  `FixedMain`, whose offset from the server's tick depends on the schedule. Source: Netcode for
  Entities 1.6.1 moved its predicted spawns into the prediction loop for the same reason.
- **An unmatched pre-spawn expires when the server's applied state reaches its tick.** Replicon
  applies a mutate message only after its update tick, and sends one on each send, so the latest
  completed confirmed tick means that each entity the server spawned through its tick is here. A
  client lists each pre-spawn it makes, with a link or before one, and a link's end expires them
  all, as no later state of that server reaches their ticks; a server lists none and keeps its
  own. Refused: a list of the pre-spawns made under a link alone, which left one made before the
  link with no expiry; a timer, which despawns too early under a long send interval and RTT, and so makes a
  duplicate. Source: Netcode for Entities destroys an unclassified predicted spawn when the
  client's interpolation tick reaches its spawn tick, and its `ClientTickRate` docs note that
  snapshot congestion can make that too early, which a completed confirmed tick is not.
- **A matched pre-spawn is the server's entity.** A match takes it off the list of the entities a
  rollback despawns and its signature off Replicon's map, so the copy a replay pre-spawns again
  takes the hash and expires unmatched once the server's applied state reaches its tick. Refused:
  its despawn by a rollback to before its tick, today's form, which the server's one spawn never
  brings back; a memory of matched hashes, which the expiry makes needless; the signature kept on
  the match, which makes the copy's a collision that Replicon logs as an error. Source: Replicon's
  receive takes a signature removed while it runs off its map before it ends
  (`bevy_replicon-0.45.11/src/client.rs`, `cleanup_signature_removals`).
- **A rollback is made inside its window.** `Rollback::within` is the one way to a rollback, and
  gives none for a tick after the present or further back than the window, so a replay never
  moves the timeline forward nor runs more ticks than the histories hold. Refused: a clamp of a
  rollback past the window, which would restore a state the histories no longer hold; a public
  field, as lightyear's `Rollback` resource has
  (`crates/replication/prediction/src/rollback.rs` at `54e6be2`), which each maker must check.
- **The check's decision is a pure function.** Whether a frame scans, rolls back or does nothing is
  `CheckInputs::decide`, a function of plain values the check's first stage gathers and of what the
  surveys of the predicted components report, tested as a table on no app; the stages hand one value
  on, each replacing it, so no stage reads what another may have left unset. Refused: the decision
  inside the systems that read the world, the port's form, whose every case needed a connected
  client and server made inert by fake completions; one system for the whole check, as each
  predicted component's survey and scan is a system of its own, which a registration adds.
- **Absence is seeded in both histories when a component is predicted on a server-held entity.**
  The predicted one holds it through the tick before the insert, and the confirmed one at the
  entity's latest confirmation, so the check compares the insert and a rollback removes one the
  server did not make. Refused: an empty history, which means both "absent before" and "unknown
  before". Source: GGPO, whose `save_game_state` "should create a buffer containing enough
  information to restore the current state of the game"
  ([Developer guide](https://github.com/pond3r/ggpo/blob/master/doc/DeveloperGuide.md)): a
  whole-state rollback gets absence for nothing, a rollback of each component must record it.
- **Replication counts by component.** `ComponentCodec`'s write and read count the bytes each
  component's values take into `ReplicationVitals` in Replicon's global storage, a row for each
  component in the order of its first value, named by its codec's type, as Unity's profiler sizes a
  snapshot by component ([Netcode
  Profiler](https://docs.unity3d.com/Packages/com.unity.netcode@6.5/manual/testing/network-profiler.html));
  Replicon encodes a changed value once for every client, so the server's counts are its encoding's,
  not each link's.
