# Layering

How the stack's crates divide their work and depend on each other. The packet session's own layering
is in [packet session](packet-session.md); the tests' homes are in [testing](testing.md).

## Kinds

The kinds of crate, problem, IO, glue and test support, and their rules are the engine's
([Every crate declares its kind](../02-engine-core.md#modules)).

## Splits

- **The vocabulary is plain, and the clock and the timelines a glue crate of their own.** They
  are `net-core` and `net-timeline`. Refused: a plain tick crate beside an ECS `core`,
  or the vocabulary in `common`, each of which leaves a crate two jobs.
- **The channels are a problem crate, and `Transport` the component that wraps them.** A link's
  channels and their two packet steps are `net-channels`, which reads what a packet session opened
  and packs messages into its budget; `net-transport` holds the component, the registry and the
  systems. Refused: the channel files alone in the problem crate, which makes about 15 of its
  internal types public for the glue's packet loops.
- **The entity maps, their views and the context registry are `net-messages`',** their one
  user; the codec of an entity is a module of messages' own, as the orphan rule keeps `serde`'s
  `ToBytes` from it. Refused: an `ecs` feature in `net-bytes`, which gives the byte codec a
  second problem.
- **The link estimator and the timeline controller stay in `net-sync`.** They are four small
  files that a crate of their own would not pay for.
- **The UDP protocol is a problem crate, and its socket an IO crate.** `net-udp` holds the
  handshake, the seal, the admission and the server and client of the protocol over any datagram
  IO, the emulated network's among them; `net-socket` holds the OS's socket, `quinn-udp`'s batches
  and the poller, and carries a server or a client of `net-udp`. So `net`, a glue crate, runs the
  sealed singleplayer link with no IO crate under it, and only the apps take the socket. Refused:
  one crate of both, which puts an IO crate under every glue crate that links in the process; an
  optional socket behind a feature of `net-udp`, which every app turns on, so the rule holds on its
  letter alone. Source: `quinn-proto` holds QUIC with no IO and `quinn` binds it to the OS.
- **The emulated wires and `net-udp`'s emulated server and client are production.** The wires are
  the packet session's IO: `net-packets` holds `EmulatedWires`, a `DatagramIo` over `net-emulator`'s
  model that needs no engine, so `net-packets` stays a problem crate; the sealed singleplayer link
  runs the emulated server and client (08-sessions.md, The answer binds to the TLS session).
  Refused: the emulated sockets behind `internals`, which the singleplayer link then cannot build.
- **`net-link` is the endpoint's seam.** A link's state and its lifecycle, with no transport and
  no connection in it, are `net-link`, which `net-endpoint` takes without the connection layer,
  and `net-connection` builds on. Refused: the link inside `net-connection`, which makes every
  endpoint carry the client's and the server's connection. Source: Lightyear's `lightyear_link`,
  transport-agnostic link buffers and lifecycle markers that depend on no connection, and
  `lightyear_connection`, which depends on it (`lightyear_link` and `lightyear_connection` 0.31
  on docs.rs).
- **Frame interpolation and the lerps are a crate below interpolation and prediction.**
  `net-frame-interpolation` holds the frame rules, their registry and their pipeline, and the blend
  context and lerps both interpolations share; `net-interpolation` keeps the delayed pipeline and
  its own rules, as a frame rule maps a component to its visual and a delayed rule a component to
  itself, so no rule serves both; `net-prediction` takes the frame crate alone, its correction
  offsetting the visual. What the two rule registries share is mechanical, and one piece each: a
  rule's filter, the archetypes each rule works on, the archetypes a world made since they were
  resolved, and, with prediction's, the installs a registry defers and its seal. Refused: one
  registry for both pipelines, whose rules installed each pipeline's systems by a flag of which
  plugins ran; each registry's own copy of the five pieces, as three wrote them. Source:
  Lightyear's `lightyear_frame_interpolation`, a crate of its own below its interpolation and
  prediction.
- **`net-bytes` is the header codec alone.** `ToBytes`, `Reader` and `Writer` encode the stack's
  own headers, and a `ToBytes` write goes into the stack's own sinks and cannot fail; the serde
  bridge is `net-messages`', its one caller. Refused: the header codec in `codec`, which gives the
  gateway of the serde formats a second problem; the bridge in `net-bytes`, which compiles `codec`'s
  TOML and JSON into every problem crate of the stack.
- **The wire is counted in the core.** The endpoint's core counts each datagram and its bytes as its
  intake takes it and as it hands what goes out to the IO pass, under the hold that moves them, and
  each pass's time and the IO thread's wakes at the next hold, so the bytes headers, seals and
  handshakes add count where they leave; the frame reads them through an `EndpointVitalsReader`, a
  handle of the core's lock each endpoint's entity carries. Refused: a count in each `DatagramIo`,
  two routes of one count; counts the pass keeps outside the lock and merges at each hold, a merge
  of 496 buckets a hold.
- **The endpoint's lock times its contended waits.** The one mutex the frame and the IO thread share
  tries first and times only a wait the try did not spare, recording it once it holds the lock, so
  the holds between them show at no cost to an uncontended lock ([Endpoint
  holds](../../research/endpoint-holds.md)). Refused: the hold's time, which the holder knows and
  the waiter pays; `WorkerLock`, whose workers no frame waits on but at the exit.

## Edges

- **A stack crate depends on Campfire's base crates, never on `sim` or a capability,** so the
  stack serves any app of the engine and no match's type crosses into it; of the sim's layer it
  takes `math` alone, the numbers, which hold no match's type, and the schedule settings are a base
  crate's, so its layer sits between the sim's and the capabilities'. A stack crate is a
  `net-<name>` one; `net`, the session over the stack (02-engine-core.md, The session host is a
  crate apart from its glue to the stack), sits above the session's crates and takes them, which
  the layer rule of `rules` holds.
- **A crate's dev-dependencies keep the workspace's rule** (02-engine-core.md, A dev-dependency
  adds only test support to its crate's build; 02-engine-core.md, A problem crate's test runs no
  app): a glue crate's test build holds the engine, and the stepper through `internals`.
