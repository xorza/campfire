# Time

How the stack answers "what time is it".

- **One clock per app, owned by the stack.** Every networking read (the packet sessions' send,
  receive, ACK and loss times and their timers, the rate bucket, fragment cleanup, the transport's
  heartbeat, the remote timeline) takes the app's `Clock`. Refused: the global `mock_instant` clock,
  shared by every thread of a test binary, so tests could not run in parallel under `cargo test` and
  two apps could not run at different rates; and `Time<Real>` everywhere, whose frame-start instant
  moves a send stamp up to one frame from the send in production and biases RTT and the sync target.
- **An external driver drives Bevy's time, and the `Frame` source follows it.** A harness drives
  an app's time the one way Bevy defines, `TimeUpdateStrategy`, and a `Frame` clock reads the
  app's `Time<Real>` of the frame, so the network clock cannot disagree with the tick clock.
  Refused: a `Manual` source a harness sets beside `TimeUpdateStrategy` (the shape of Campfire's
  `Os::Clock`), a second knob to keep equal to the first; and a `dyn` time source, an open set with
  no second real source.
- **The default source follows how the app's time runs.** `Auto` reads the OS clock while the
  app's `TimeUpdateStrategy` is `Automatic` and the frame's `Time<Real>` once a harness drives it,
  so an app whose ticks follow a driven time can never measure its network on the OS clock.
  Refused: `Os` as the default, which gave a harness that forgot to pick `Frame` exactly the
  run-to-run RTTs the clock exists to remove.
- **The stack's own `Instant`, a `Duration` since the app's first update.** It shares the origin
  of `Time<Real>::elapsed()`, so both sources count from one moment and two runs of one seed print
  the same times. Refused: `bevy_platform::time::Instant`, which a driven clock can only offset
  from a real OS instant, and which `net-core` re-exported.
- **A real-socket IO runs on `Os`.** An IO whose thread waits on sockets needs the OS time; a
  driven clock cannot drive a socket's waits.
- **Ticks stay on Bevy's clocks.** `Time<Fixed>` and `Time<Virtual>` drive ticks and timelines,
  so a game speed changes ticks and leaves the network clock real.
- **The tick length is a rate, and the timestep is its period.** The rate is `math`'s `TickRate`,
  ticks over whole seconds, which the timelines read as `TimelineRate`. The timeline plugin alone
  writes `Time<Fixed>`'s timestep, the period rounded once to the nanosecond, and a conversion
  between ticks and time computes the exact rational and rounds once. Practice: Netcode for
  Entities' `SimulationTickRate`, an integer in hertz. Refused: a `Duration` per tick beside the
  timestep, a second truth whose rounding made 3 ticks at 60 Hz 50_000_001 ns.
- **One tick rate type, two resources.** `math` holds the one `TickRate`, ticks over a whole
  number of seconds, so a paced rate, half of 21 Hz among them, stays exact, its tick rounded to
  the nearest nanosecond, half the error of rounding down. The sim reads the match's rate,
  `MatchRate`, which only the terms set, and the timelines their own, `TimelineRate`, which
  `SetTickRate` sets, so a sped-up local match keeps its sim's rate, and no resource is named
  `TickRate`. Refused: whole hertz, which holds no half of an odd rate; a float rate, which is not
  exact; a type of the stack's own beside the sim's, two types of one quantity.
- **One number type.** A tick span is a `Num`, the overstep a `Num` in `[0, 1)`, a span that
  cannot be negative a checked newtype of one, and the emulator's probabilities `Num`s, as a test's
  data gives them. A `Num` holds the ranges of tick spans, and its step of 2⁻²⁴ tick, 1 ns at
  60 Hz, is finer than the 2⁻¹⁶ the wire carries. Refused: the `fixed` crate beside `Num`, two
  fixed-point types with two rounding rules.
- **A rollback replays each tick at the period it ran with.** Prediction keeps the period of each
  tick in the rollback window, and the rewind takes each one off the fixed time. Refused: one
  timestep for the whole window, which a `SetTickRate` inside it breaks.
- **An emulated network has its own wire clock.** Deliveries are due on it, the OS time or a time
  the harness sets, and the receiving app stamps them with its own `Clock`. The apps' clocks
  cannot schedule a wire: each counts from its own first update, and a harness runs them at
  different rates and stalls them. Refused: due times in the sender's clock compared with the
  receiver's.
- **One source of time, three uses.** `net-core`'s `TimeSource`, the OS's monotonic clock or a
  driven one, is the wire clock of an emulated network and what an app's `Clock` resolves its
  `ClockSource` to; `ClockSource` keeps `Auto`, a choice that follows how the app's time runs,
  and an endpoint's time stays a value of its source, the frame's instant or the OS's origin.
  Refused: one enum of the three, which holds a choice, a resolved source and a time value in one
  type; an enum of each crate's own, which named one source three ways.
- **Conversions are exact.** A `Duration` becomes ticks through its nanoseconds into fixed point,
  a `PositiveTickSpan` becomes a duration unsigned, and every narrowing goes through `TryFrom`.
  Timestamps are `Duration`s, never `f32` seconds, and an EMA updates on the small difference.
- **The tick family saturates,** at the range of its own type, instead of wrapping, and an
  instant plus an instant does not exist. The remote estimate is an instant of the remote's own
  timeline, as a signed offset from the local origin would saturate past 2^31 ticks.
- **An RTT sample is exact.** The packet session takes one from each ACK of a packet that asked for
  one, less the time its largest waited at the peer, which the ACK says ([Each ACK says how long its
  largest waited](packet-session.md)). Practice: QUIC's `ack_delay` (RFC 9002 §5), ENet's
  `receivedSentTime`. Refused: ping messages, which a frame's wait delays and which cost bytes on a
  busy link.
- **Two estimates of one link keep two promises.** The packet session keeps RFC 9002's for its fast
  timers; sync's `LinkEstimator` takes one of the packet session's samples each 100 ms, its gains
  tuned for that rate, for a stable input delay. Refused: one estimate for both, whose gains suit
  one promise and break the other.
- **The remote timeline takes one sample of each link a frame,** the largest tick of the packets
  the frame admitted, so a frame weighs the same in its estimate whatever its packet count.
  Refused: a sample of each packet, which weighs a frame of many packets more and costs an
  observer call each.
- **A packet carries its sender's instant,** its tick and a byte of its overstep, a 256th of a
  tick, 0.13 ms at 30 Hz, below a link's jitter: a sender sends at its frame's end, up to a tick
  past the tick it ran, and a receiver that took the tick for the instant estimated the sender
  late by its mean overstep, which a host that wakes late and at random phases, as macOS in CI,
  makes half a tick, and up to a whole one ([LAN late input](../../research/lan-late-input.md),
  Run 39812856711). Netcode for Entities sends right after the tick, where the overstep is near
  0. Refused: a half tick added at the receiver, a guess that is wrong on every host that wakes on
  time; a send after each tick, which Bevy's frame-level I/O does not do.
- **The remote estimate steps past a threshold and slews inside it.** A sample farther from the
  estimate than the step, two ticks by default, and than four of the link's jitters moves the
  estimate to it, as a sample that far is not noise, and a nearer one moves it by the EMA's gain.
  The estimate is one instant the clock advances, with no offset beside it. Refused: the EMA
  alone, which trails a standing server by nine to forty-nine sample intervals, so the server of a
  paused local match left the estimate 0.9 s ahead at 100 Hz, read at the unpause as a step forward
  and then as backward resyncs; a threshold in ticks alone, which noise passes at a high tick rate
  on a link with jitter; a pause of the estimate with `Time<Virtual>`, which is exact for a local
  match and wrong for a client that pauses beside a server that runs. Source: [RFC
  5905](https://www.rfc-editor.org/rfc/rfc5905) §5, where the clock is adjusted gradually "if the
  adjustment is less than a designated threshold" and set "if above the threshold"; [RFC
  6298](https://www.rfc-editor.org/rfc/rfc6298) §2.2, whose `max(G, K·RTTVAR)` with `K = 4` is the
  same bound of noise, a floor or four deviations.
- **An unknown estimate is `None`,** not zero: the timelines wait for the handshake's samples, and
  the interpolation timeline for its sender's hello, which alone says the interval it replicates
  at.
- **Each timeline is a concrete struct that owns a `SyncController`.** The remote estimate, the
  local timeline's sync and the interpolation timeline each hold their own fields, and the two
  that follow an objective own one controller each, which says what a sample does: a step, a
  speed or nothing. Refused: a generic `Timeline<T>` over a setup trait with a sync trait beside
  it, which no bound named, whose fields were reached through two `Deref` levels and whose
  methods existed so that two defaults could reach three fields both implementors declared
  alike. Source: [Rust API Guidelines,
  C-DEREF](https://rust-lang.github.io/api-guidelines/predictability.html#only-smart-pointers-implement-deref-and-derefmut-c-deref).
- **The sync alone writes the virtual time's speed.** A synced client's `Time<Virtual>` runs at its
  controller's factor and every other app's at 1, written each frame, and a game speed is a tick
  rate ([The pace sets the tick rate](../08-sessions.md)). Refused: an application's base speed
  times the factor, the base told from the sync's own write by float equality, which lost an
  application's write of the speed the sync wrote last.
- **A paused virtual time takes no sync sample,** of either timeline, by a condition of their one
  set: a speed does not move a paused clock, and a step would move a timeline whose error grows
  only by the pause. Refused: the check in the local timeline's system alone, which left the
  interpolation timeline to take resyncs while its advance stood.
- **The interpolation objective is anchored to the newest data.** The timeline trails the newest
  state the client can hold, the remote's present less the link's one-way latency, by its delay
  and its jitter margin, and a send interval under a tick, the zero of a sender that replicates
  each frame too, counts as a tick, as its states change with its ticks. Refused: the estimate of
  the server's present as the anchor, which is `RTT/2` ahead of any state the client holds, so the
  buffer ran dry for part of each interval past an RTT of 96 ms at 30 Hz. Source: Netcode for
  Entities, which presents an interpolated object "in a state it has received data for" with a
  delay from "round trip time, jitter and packet arrival rate" ([Time
  synchronization](https://docs.unity3d.com/Packages/com.unity.netcode@1.2/manual/time-synchronization.html));
  [Entity interpolation](https://www.gabrielgambetta.com/entity-interpolation.html) ("show the
  other players in the past").
- **The interpolation delay is two send intervals.** The ratio of the delay to the send interval
  defaults to 2, so one lost update still leaves a successor to interpolate to. Cost: an
  interpolated entity is drawn 27 ms later at 30 Hz than at 1.2, 13 ms later at 60 Hz. Refused:
  1.2, the default before, at which each lost update stops an entity for 0.8 of an interval and
  then snaps it; a delay that follows the link's measured loss, as Netcode for Entities computes
  its own, which adds an estimator and a delay that moves during a match.
- **A setup's ratio saturates.** `InterpolationSetup::new` refuses a ratio that is negative or not
  finite, and a delay past a `Duration` stops at the largest span, as the tick family does.
  Refused: an upper bound on the ratio, a number chosen for no game.
- **An input leads by one margin for each reason.** On loopback the local timeline leads the server
  by 2 ticks: one so that an input reaches the server before the server simulates its tick, which
  reads inputs after its tick advances, and one so that a stall that wakes every process together,
  which takes the phase to the server's next tick away, still leaves it a tick early ([LAN late
  input](../../research/lan-late-input.md#the-lead-of-a-first-order)). The input timeline's
  `jitter_margin` defaults to 0, a tail margin above the measured jitter that interpolation
  keeps at 1. Practice: Netcode for Entities' `TargetCommandSlack` of 2 ticks. Refused: a second
  tick for the input's arrival, which paid the same reason twice.
- **The input delay counts in tick spans.** `InputDelaySetup::input_delay_ticks` covers the round
  trip as a `TickSpan` plus the jitter margin's span, rounded up, so the setup gives the margin
  one way, in ticks. Cost: a latency within half a 2^-24 tick above a whole tick, under 1 ns at
  60 Hz, is covered by that tick and not the next. Refused: the margin as a `Duration` beside
  its span, two units of one value.
- **The input timeline's band lies ahead of its objective.** A lead under the objective
  is corrected, and one up to a tick past it stays, so each input arrives a tick early at least
  plus the phase to the server's next tick, which a stall of every process takes away; the
  interpolation timeline keeps its band about its objective. Practice: Netcode for Entities keeps
  its command age near `TargetCommandSlack`, and Overwatch speeds up a client whose inputs starve
  ([LAN late input](../../research/lan-late-input.md#the-lead-of-a-first-order)). Refused: a
  band about the objective, which lets a lead of 1 stay; inputs held after a start until the lead
  reaches the objective, which leaves a lead of 1 later in a match; the LAN check's excuse widened
  to a stall of every process, which leaves the input late; the server's report of each input's
  age, the most exact measure, at the cost of a message and a new controller.
- **A client behind steps, a client ahead slews.** The input timeline steps to its objective at any
  deficit, by whole ticks rounded up, as a late input costs more than latency, and the interpolation
  timeline slews, as a step shows as a jump ([LAN late input](../../research/lan-late-input.md)).
- **A client predicts no further than its rollback window** (decided 2026-12-11). The window is
  one value, the input delay's most predicted ticks, which the rollbacks' depth is too. The input
  delay keeps the prediction within it, the round trip, its jitter margin, the lead's pipeline
  ticks, its band and the link's heartbeat counted, so a link slower than it plays with late
  inputs, as Netcode for Entities clamps the round trip to `MaxPredictAheadTimeMS`; and a client
  the window past its server's newest packet, as in a stall, holds there, its fixed loop stopped
  and its virtual time stood, until a packet comes, as GGPO stops at its prediction barrier
  ([Net bounds](../../research/net-bounds.md#a-client-past-its-rollback-window)). The heartbeat's
  ticks keep a live link's quiet gaps from holding. Refused: the hold alone, which freezes a
  client on a slow link every few frames; a resync past the window, a visible jump each time and
  over and over on a slow link; a wider window, which a stall still outruns; a hold on the
  confirmed tick, as GGPO's `last_confirmed_frame`, which freezes a match whose state stands
  still, as Replicon sends nothing then; two settings for the window and the prediction, which
  let the prediction outrun the rollbacks.
- **An input is stamped for the frame's last tick.** A client gathers its frame's orders once and
  stamps them for the last tick the frame predicts, as Netcode for Entities' command send gathers
  them once a frame for the tick it predicts: the message leaves at the frame's end, so an input
  stamped for an earlier tick of a frame that runs several, after a stall, would spend the lead
  of the ticks after it and land late ([LAN late input](../../research/lan-late-input.md)).
  Refused: a lead wider by a tick, which no stall longer than the lead respects and every player
  pays in latency.
  Practice: NTP steps a large offset and slews a small one. Refused: a lead the server acknowledges,
  which comes back only after an input, as a client sends one only with an order.
- **The server measures each input's slack.** As the server logs each input, at its frame's start,
  it records the slack of each on time, the ticks from the next tick to its stamp, and the ticks
  each late one was late by, in two histograms, whose second's count is the late inputs, so the
  lateness the LAN check once computed from log lines is a vital of every match. Refused: the time
  from a datagram's arrival, which no message carries past the transport. Source: Netcode for
  Entities measures each command's age at the server against its `TargetCommandSlack` ([LAN late
  input](../../research/lan-late-input.md#how-other-engines-keep-an-input-early)).
- **The client measures its timelines.** The client keeps its lead over the server's estimated
  present and its error from the objective as times at the tick rate in histograms, a lead behind
  the server none; a slew counts each sync that leaves the timeline off the system clock's speed and
  a step each that shifts it; and `PredictionVitals` its rollbacks' depths, whose count is the
  rollbacks, and its held frames. Refused: `bevy_diagnostic`'s store, which kept no worst case of a
  window, and leaves the workspace.
