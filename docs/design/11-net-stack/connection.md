# Connection

How a link, a connection and a server come up and go down, and who ends each.

## Lifetimes

- **The connection layer ends every server-side link.** `ServerPlugin` despawns each `LinkOf` once
  it is `Disconnected`, for any cause, with `try_` commands, and a reconnect is a new entity.
  Practice: bevy_replicon's backend contract, aeronet's `ConnectionPlugin`, renet, naia. Refused:
  each IO despawning its own links, which the packet session's endpoints do not do; despawning on
  `Unlinked`, which skips `Disconnected` and its observers; keeping the entity and stripping
  replicon's state, which replicon forbids and which leaks every per-connection component.
- **Cleanup hangs off removal, not off one event.** The peer map entry goes with `Connected`'s
  removal, and only when it names this entity; a `ControlledBy` entity of the
  `Link` lifetime goes with the controlling link's despawn; replicon's client components come and
  go with `Connected`; send queues clear with the connection.
- **One state per marker, in parallel for each layer.** A link is linking, linked or unlinked; a
  connection is connecting, connected, disconnecting or disconnected; a server is starting,
  started, stopping or stopped. Each layer maps the one below it state for state, each down state
  keeps a typed reason, each request carries an `AppCode`, and each request works on a server-side
  `ClientOf`. The markers are the one state. Refused: a mirror enum such as `ClientState` or a
  `Link::state` field, which can disagree with the markers. A link has no going-down state, as an
  unlink is immediate.
- **One hook keeps a set's markers exclusive, and one observer gives a side its first.**
  `exclusive` is the `on_insert` of each state of a layer's set and removes the others. A client
  starts `Disconnected` and a server `Stopped` by one observer of its side's plugin; a link has no
  state before its IO gives it one, so no reason names a link not yet linked. The mapping of a
  link's states to its connection's is `ConnectionPlugin`'s for a client and a server's link
  alike. Refused: a hook of its own on each state, which two layers ran at `on_add` and the third
  at `on_insert`; a required first state, which joins the state a spawn carries, so each one's
  hook removes the other; the enum component *One state per marker* refuses.
- **A disconnect waits for the frame's send, on either side.** A `Disconnect` makes a connection
  `Disconnecting`, and `Last` disconnects and unlinks it with the first disconnect's code, so what
  the frame queued leaves before the close, and its peer reads it before it hears the end
  (11-net-stack/packet-session.md, An end is told after what was opened before it). A connection
  that links while it disconnects stays so. Refused: an unlink at the `Disconnect`, which empties the link's queues before the frame
  sends them, as a client's did.
- **`Server` is a marker and `Links` the relationship target.** Bevy removes a target whose
  collection empties (`bevy_ecs` 0.20.1, `Relationship::on_discard`), so the marker cannot be the
  target: a server with no link holds no `Links`. Refused: the hand-written `Relationship` through
  `set_risky`, a copy of a hook each Bevy release may change.
- **A server names a peer by its link's entity.** A server's link is `RemoteId(PeerId::Entity)` of
  its own entity, which no other link of the app shares. Refused: the peer's address, which a NAT
  rebinding makes untrue, and which a second client behind one NAT, or a client that connects
  again from its port before its old link timed out, repeats, so `peer_map` named one link for
  two; the endpoint's id of the packet session, which two servers of one app repeat, and which the
  endpoint could put on a link only through the connection layer it does not take
  ([layering](layering.md), `net-link` is the endpoint's seam); a `RemoteId` an IO puts on its
  link, which no IO did.
- **A move is not news.** The host learns a peer's new address at the next `frame_start`, by
  comparison with the one it was told, and writes the link's `RemoteAddress`. Refused: a
  `News::Moved` for each validated move, a queue a peer that keeps moving through a stalled frame
  would grow.
- **Each IO closes its end on a local `Unlink`,** and each IO pair has distinct addresses.
- **An unlink abandons an establishment, by a trait method with no default.** A client's connect
  and a server's pending handshakes end at the `Unlink` of their endpoint, each with a last word
  to its peer, and a packet session whose `Linked` the host has not read closes with the
  unlink's code, so nothing links after it. Refused: a flag the establishment reads for a new
  `Initial` alone, which let a handshake under way link after the unlink; a check where the host
  reads its news that drops a late `Linked`, which leaves the peer with a session nobody holds.
- **An unlinked link holds nothing of its last connection.** `Unlinked` empties the link's packet
  session queues, for every IO: the next packet session would read them as its own, as the fate of a
  payload it never sent. Refused: each IO emptying its own, which leaves the defect in
  every IO that forgets.
- **"Stopped" names a server only.** A peer whose endpoint went away, as its app exited, closes
  with `AppCode::DROPPED`, which this end reads as `ClosedByPeer(AppCode::DROPPED)`.
- **Removing `ReplicationSender` detaches a link, and re-adding it replicates anew.** Every
  replicated entity is hidden from the link through one filter whose lifetime is
  `WhileVisible`, so its client despawns them, and the sender's return makes Replicon spawn each
  one again. The link keeps its other Replicon state and its manual visibility. Refused: a pause
  that drops the link's messages, which loses the spawns and despawns it skips, as Replicon
  resends no update; resetting Replicon's `ClientTicks`, which Replicon keeps private; and
  forbidding the removal.
