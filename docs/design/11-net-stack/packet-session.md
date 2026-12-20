# Packet session

How `net-packets` gives each link one numbered, acknowledged and, on a network, sealed
packet stream under the transport's messages. The sealed handshake is in [UDP](udp.md).

## Layering

- **Per-packet state is the packet session's, per-message state the transport's.** The nonce, the
  ACKs, loss detection, the RTT samples, the bytes in flight and the replay window all use the
  packet number, so one holder removes a second number and a second ACK layer. Refused: a
  crypto-only layer, which must number packets again for its nonce, as netcode.io and reliable.io do
  in yojimbo; channels in the packet session, which would only move the transport's tested message
  logic; QUIC under the stack, whose ACKs and RTT repeat the stack's. Source: RFC 9001 §5.3;
  GameNetworkingSockets, which sends again from the result of each packet.
- **The seam is a set of queues on `Link`.** The frame puts each payload with its kind and a token
  of its own, and each packet it accepted; the packet session puts each opened payload with its
  number, each payload's fate by token, its RTT samples, its budget and its largest payload. The
  transport never sees a packet number before it is sent, and the packet session never calls the
  transport. The queues and their types are `net-payload`'s, so the transport and the packet session
  each depend on it and neither on the other. Refused: calls from the transport into the packet
  session, which need its lock in each transport system.
- **An ACK means that the transport accepted the packet.** Only an accepted packet gets an ACK,
  so a drop before the accept, in the kernel, in a queue or in the transport's receive budget, is
  always safe: the sender sends again. Refused: ACKs at reception, as QUIC sends them, which turn
  each later drop into a lost reliable message. Source: WebTransport issue #23.
- **An ACK names no number past a payload its frame holds.** The IO thread accepts a Ping or an
  ACK-only as it opens it and the frame its payloads later, so an ACK names only the accepted
  numbers below the oldest payload the frame holds, the largest of them with no delay, and no
  ACK-only goes while it would name nothing new: a sender reads a number missing below the
  largest as lost (RFC 9002 §6.1). A local server held to 35 ticks a second at four times its
  rate lost 16 of its client's packets a second to the client's own probes, resent some 1,300
  messages a second and held 40 of the client's 60 frames
  ([A server behind its pace](../../research/slow-server.md)).
  Refused: a Ping held for the frame, which takes no payload; a reordering window that grows
  with each spurious loss, as RACK's (RFC 8985 §6.2), which loses each time before it learns.
- **Every link runs the packet session, and the IO decides whether it is sealed.** A socket takes
  only the handshake's seal; the emulated network takes either; a later IO that encrypts itself, as
  WebTransport or Steam's relay, takes a plain one. Refused: always sealed, which gives every
  in-process test an identity and a later WebTransport link two layers of encryption; in-process
  links with no packet session, which gives the transport two sources of packet results.
- **Two IO kinds: the socket and the emulated network.** The emulated network on the OS clock
  with a perfect model is the in-process link. Refused: crossbeam as a third IO with the same
  behaviour.
- **One endpoint core and one pass for each IO.** An endpoint holds its packet sessions and its
  establishment behind one mutex, its core, and its pass owns its IO, which it reads, writes and
  waits on outside the lock; the pass takes the IO's datagrams, opens them, runs the timers and
  sends. On the OS clock its IO thread runs the pass when a datagram may have
  come, a timer is due or the frame wakes it, so a frame that stalls stops no timer and no
  keep-alive; on a driven clock the frame runs the same pass itself, so a seed gives the same run.
  The frame takes the lock in the endpoint's two systems alone. Refused: a thread in lockstep on a
  driven clock, which adds two handoffs a frame and runs nothing in parallel; the frame as the only
  driver, which a stall stops.
- **The IO thread wakes the frame.** A pass that opens a payload for the host, or leaves it news,
  raises the app's `FrameWake`, which every endpoint of the app shares, so a host that waits on it
  between its ticks reads a link's work as it comes, and runs no frame for a keep-alive or an ACK.
  Practice: Source's dedicated server, which sleeps on its sockets until its next tick or a packet.
  Refused: a frame on a fixed short loop, which runs every system for nothing between ticks; a
  wake from each datagram, which an idle link's keep-alives would raise.
- **A pass touches only the packet sessions that need it.** A datagram finds its packet session by
  its route in a map, and a pass polls the packet sessions whose timer is due in a heap of
  deadlines, so a pass costs what its datagrams and due timers cost, whatever the endpoint holds.
  Refused: a walk of every packet session for each datagram and each pass, which a server of a
  thousand clients at 60 Hz runs tens of millions of times a second.
- **A pass opens a bounded batch under each hold of the lock.** A hold takes at most a batch of
  work, datagrams and due packet sessions together, so a burst or a sweep of timers holds the
  frame's endpoint systems for one batch: 68 µs as 4,096 keep-alives come due, against 1.34 ms
  unbounded ([Endpoint holds](../../research/endpoint-holds.md)). Refused: a read until the socket
  is empty; quinn's time budget, whose boundaries differ in each run of a driven test. Source: quinn
  bounds its endpoint loop at 160 datagrams, the lowest that kept its throughput.
- **A hold starts at most one handshake,** which `Establish::receive` reports with no default, as a
  TLS server's first flight costs 58 µs ([Endpoint holds](../../research/endpoint-holds.md)); quinn
  starts each accepted connection under a hold of its own. Refused: a smaller batch, which slows
  every burst for a cost only a start has.
- **The IO thread wakes only for a send or a deadline it does not know.** The frame's last step
  wakes it when it sealed datagrams for it to send, or when the core's next deadline is earlier
  than the one it sleeps to, as quinn moves its timer only when `poll_timeout` changes. Refused: a
  wake from each frame, which an idle link's frames would raise sixty times a second.
- **The pass owns the IO.** `DatagramIo` takes `&mut self`, and every other thread holds its
  `IoHandle`, which wakes the pass. The frame seals each link's packets under the lock into the
  core and wakes the pass, which makes the sends, so the frame pays one wake however many peers it
  sends to, and a socket's buffers need no lock. Source: quinn, which sends from its endpoint
  driver; quinn-udp, whose `recv(&self, socket, bufs: &mut [IoSliceMut], meta: &mut [RecvMeta])`
  takes its caller's buffers (`quinn-udp-0.6.3/src/unix.rs:253-258`), and which sends one
  destination a call, so a server's tick of one packet per client gets no GSO batch. Refused: a
  send per peer on the frame thread, which grows each frame with its players, 1.5 to 3 ms of a
  16.7 ms tick at a thousand clients; `&self` with a reader's and a sender's scratch a caller,
  which keeps two senders and the socket's join buffer contended; `sendmmsg` across peers,
  `unsafe` of our own on Linux alone, before a measurement shows the IO thread is the limit.
- **The endpoint core takes `now`.** Each entry of the core takes its moment from its caller, the
  frame its clock's and the IO thread the OS's since the clock's origin. The core keeps only the
  latest it was named, which no later entry runs before, as two threads each read their own, and
  which a drop, which reads no clock, closes at. Source: quinn-proto's
  `Endpoint::handle(&mut self, now: Instant, remote: SocketAddr, ..)`
  ([endpoint.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/endpoint.rs)).
  Refused: a time base the core stores, set from eight sites and read once a link under the lock.
- **The frame holds the pass until a thread takes it.** An endpoint's driver holds the pass while
  the frame runs it: on a driven clock for good, and on the OS's until the first frame, which
  moves it to its thread, so "not yet driven" and "driven by the frame" are one state, which
  differ only by the clock the frame reads. Refused: an optional driver beside an optional pass,
  four states for two; the choice at construction, which would pass a clock through every caller
  that builds an endpoint.
- **A packet session opens in a pass,** which reads its MTU from the IO it owns: what a start's
  establishment made waits for the next pass, and a start runs one where the frame holds it.
  Refused: an MTU the host names as it carries the packet session, which left a client's sized
  nothing until its host read the news.
- **The frame's steps are the runtime's,** which each host serves through `Host`: the engine's by
  its entities and a test's plain host by its numbers, so both run the same steps. A host carries
  a packet session as it hears of it, and the carry hands it what the packet session has, so a
  link is sized before it is linked. Refused: steps written in each host, which had come to
  differ; a carrier the host returns, which leaves a server's new link no queues to size.
- **A path check is a server's capability,** which both routes by connection ID and challenges a new
  path, as only the server routes so ([UDP](udp.md)). Refused: a `bool` beside a challenge method,
  which leaves a client methods it cannot reach.
- **The link conditioner goes into the endpoint, before the packet sessions,** so their RTT samples,
  loss detection and window see the delay and loss it adds. Refused: the conditioner on the frame's
  queues, whose delay the RTT samples would leave out.
- **The endpoint is generic over its IO, and the establishment and the seal are trait objects,**
  each chosen for each endpoint at run time, so the packet session does not depend on rustls.
- **The endpoint core names each packet session by its carrier,** a type of its host's: the ECS
  gives its `Entity`, a test a number. Refused: a map from each packet session to its entity in the
  ECS crate, which keeps an entry for each packet session its own end closed.
- **An IO crate gives the parts of an endpoint,** its IO, its establishment, its side and its
  setup, and `net-endpoint` makes the component from them, so no IO crate depends on the
  ECS crate. Refused: an IO crate that builds the component, which puts the engine under it.
- **One generic `EndpointPlugin<Io>` registers each IO's endpoints,** in `net-endpoint`.
  Refused: a plugin for each IO, which only wraps the generic one.
- **A server's endpoint spawns each link, and links it in a later command,** with its packet
  session's budget and largest payload already handed over: an app's observer of the spawn adds its
  components before `Linked`, as a test's stack does, and the transport sizes its fragments at
  `Linked`. Refused: an app that spawns the links, which cannot know a peer before its handshake.
- **A start of an endpoint that is linked or linking keeps its packet sessions,** so a second
  `Connect` is no reconnect. Refused: a new packet session at each start, which drops a working
  link.
- **An IO copies each datagram it reads into an arena of four chunks,** the socket and the
  emulated network alike: a read's datagrams share one allocation, which a message slice of the
  frame never promotes, so a sealed frame allocates nothing. Refused: one buffer for each
  datagram; the emulated wire's own bytes, which the sender's payload arena shares.
- **One `ByteArena` type, in `net-bytes`, holds every buffer that views split off.** These are the
  writer's messages, the payloads of a flush, a packet session's control packets and an IO's
  datagrams. Each fills a chunk from the front, reuses it once its views drop, and keeps a bound of
  spare chunks. Refused: four versions of the same reclaim, each with its own retention rule.

## Wire

- **The header is the AEAD's associated data: authenticated, not encrypted.** Refused: QUIC's
  header protection, which only hides the packet number from middleboxes. Source: the QUIC
  overhead of 36 bytes for each packet, measured under `quinn-proto` 0.11.19 on the emulated
  network.
- **A header decodes from one encoding.** A `ToBytes` decode refuses an `Option` tag other than 0
  or 1 and a varint longer than its value needs, as every format of the engine keeps one encoding
  of each value (02-engine-core.md, One encoding of each value). Refused: two spellings of one
  header, which a third party's implementation of the protocol would meet.
- **The first bit of each datagram is the IO's,** for its handshake, Retry and reset packets.
- **A packet number goes as its low 16 bits,** which the receiver makes whole against the largest
  it opened, as RFC 9000 §A.3 does; a sender sends nothing past the numbers its peer reads whole.
  A payload waits there for an ACK, and a packet of the session's own ends the packet session as
  a protocol violation: its peer acknowledged nothing through 32,766 packets, which also bounds
  the packets that wait for an ACK. Refused: the reach for payloads alone, under which keep-alives
  and probes to a peer that never acknowledges walk past what it reads, and their record grows
  without end.
- **One window of 64 packets is the ACK bits, the replay window and a frame's payloads.** An ACK
  names its largest and the 64 below it, a frame holds the payloads of the 64 numbers at and below
  the largest opened, so one ACK names every packet one frame accepts. A packet older than the
  window is dropped, as its replay cannot be told; a replay of a packet that was refused delivers
  genuine data late, as a network delay does. Refused: 32 bits, as Gaffer on Games' scheme for a
  packet a frame each way, under which a burst of more than 33 packets in one receiver frame lost
  its oldest for want of a bit, sent them again and halved the congestion window; ACK ranges, as
  QUIC and GameNetworkingSockets send them, more code for bursts the frame already bounds at 64.
  Source: RFC 4303 §3.4.3, which prefers a window of 64.
- **The sender keeps its payloads inside the window.** A payload goes out only while the numbers
  from the oldest payload neither acknowledged nor lost to the next are fewer than 64, so its
  receiver's frame holds every payload the sender waits for and one ACK names them; the frame
  reads that room with its budget, and a payload it queues past it is lost before its send. Cost:
  64 packets, 76.8 kB, a round trip, about 660 kB/s at an RTT of 100 ms and a 60 Hz receiver; and
  a packet of the session's own still takes a number, so a receiver whose frame stalls past its
  sender's probe timeout with 64 payloads waiting loses the oldest to the probe. Refused: a bound
  in bytes alone, under which the 65th packet of a burst is dropped unacknowledged, found lost,
  and halves the window; an advertised receive room, as QUIC's `MAX_DATA` (RFC 9000 §4), which
  bounds the receiver's memory and not what one 64-bit ACK names; ACK ranges, refused above, the
  option to reopen if a measured bulk transfer needs more.
- **An ACK of a number never sent ends the packet session,** as a protocol violation, where a
  dropped one hid a peer that reads the numbers wrong. Source: [RFC
  9000](https://www.rfc-editor.org/rfc/rfc9000) §13.1 ("An endpoint SHOULD treat receipt of an
  acknowledgment for a packet it did not send as a connection error of type PROTOCOL_VIOLATION").
- **The packet session carries 2 bits of its payload's kind, which it does not read,** as IP's
  protocol field names the layer above.
- **Each ACK says how long its largest waited,** in a byte of quarter milliseconds, so each ACK
  gives an exact RTT sample and no link needs pings; a wait the byte cannot hold, 63.75 ms or more,
  gives none, as the sample would be the wait's own length.

## Recovery and rate

- **The RTT comes from the ACKs.** The packet session keeps RFC 9002's estimate for its timers; a
  reader outside it takes each sample less the peer's whole ACK delay. Source: RFC 9002 §5.
- **Loss is found by the packet threshold of 3, or by 9/8 of the RTT,** and the probe timeout
  sends a `Ping`, whose ACK lets loss detection find what was lost; no probe timeout runs while a
  loss time is set, which finds that loss without a packet. Refused: sending data again at the
  timeout, which saves a round trip only when the lost packet was the last one sent. Source: RFC
  9002 §6, and §6.2.1 ("The PTO timer MUST NOT be set if a timer is set for time threshold loss
  detection").
- **An ACK-only packet goes when an accepted packet waited 25 ms and no packet carried its ACK.**
  The delay is a protocol constant, so no link negotiates it; and one goes at the end of a frame
  whose accepted packets no ACK named pass half the window, so a second such frame leaves none
  unnamed, as QUIC acknowledges every second packet. Source: RFC 9000 §13.2.1, §13.2.2.
- **The ACK delay's cap is 25 ms.** The RTT estimator caps a peer's reported delay at the ACK-only
  timer's 25 ms, and this is what that costs: a peer acknowledges what its frame accepted, so
  against a peer whose frame is longer the smoothed RTT is long by the mean excess, about 1 ms at
  30 Hz, 6 ms at 20 Hz and 28 ms at 10 Hz, which slows loss detection and loses nothing. Reopened
  when a server runs under 25 Hz. Refused: the cap sent in the establishment, as QUIC's
  `max_ack_delay`, a wire change for a value a client's changing frame rate would outdate; no
  cap, which RFC 9002 §5.3 keeps against a peer that over-reports.
- **Congestion control is NewReno, in the packet session.** The budget is the smaller of the
  window's room and the app's `BandwidthLimit`, so one budget exists; the initial window is 10
  packets, 12,000 bytes. Refused: Cubic or BBR, more code for app-limited traffic; pacing, which a
  tick's burst does not need; the transport's own rate limiter, a second budget. Source: RFC 9002
  §7.
- **Whether the sender was limited is a fact of the send.** The controller reads its window's room
  as each frame's send ends: a frame that left a datagram of it unused, whatever held it back,
  grows no window by its acknowledgements, and each packet of one ACK reads that same answer.
  Refused: the test as each packet is acknowledged, which reads the bytes in flight as one ACK
  lowers them, so an ACK of ten datagrams grew a full window by one; a flag the packet session
  sets from the frame's budget, which calls a frame that the app's rate or the window of 64 held
  back window-limited, and grows a window it does not fill; one summed event an ACK, which
  neither RFC 9002's `OnPacketAcked` nor quinn does, and which would have to split an ACK that
  crosses the slow start threshold. Source: [RFC 9002](https://www.rfc-editor.org/rfc/rfc9002)
  §7.8 ("When bytes in flight is smaller than the congestion window and sending is not pacing
  limited, the congestion window is underutilized") and Appendix B.5 (`if
  (IsAppOrFlowControlLimited()) return`, for each packet); quinn-proto, whose `poll_transmit` sets
  `app_limited` as its send ends and whose acknowledgement of each packet passes it to
  `congestion.on_ack`
  ([connection/mod.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/connection/mod.rs)).
- **A path to another host starts its RTT and window again,** and one to another port of the same
  host keeps both, as a NAT's new mapping is the same path. The packets in flight stay in flight,
  and those sent before the move neither grow nor halve the new window nor sample its RTT; a
  challenge of a candidate is never in flight, so its silence is no loss on the path that works.
  Refused: keeping both across any move, which calls packets lost on a slower path before their
  ACKs can arrive. Source: [RFC 9000](https://www.rfc-editor.org/rfc/rfc9000) §9.4 ("an endpoint
  MUST immediately reset the congestion controller and round-trip time estimator for the new path
  to initial values … unless the only change in the peer's address is its port number"; "packets
  sent on the old path MUST NOT contribute to congestion control or RTT estimation for the new
  path"); quinn-proto's `migrate`, which keeps both through `PathData::from_previous` only where
  the remote's IP is the same and builds `PathData::new` otherwise
  ([connection/mod.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/connection/mod.rs)).
- **The keep-alive and the idle timeout are the packet session's,** on every IO, and only an
  authenticated packet resets the idle timer.
- **A setup's times are checked as it is made.** `PacketSessionSetup::new` is the one way to a
  setup, and panics unless its keep-alive is the timers' granularity of 1 ms or more and under
  its idle timeout, and its idle timeout a day or less: code makes each setup, so a wrong one is
  a bug, which a constant shows as it compiles. A keep-alive of no time is due again as soon as
  it is sent, and an idle timeout past what a deadline holds overflows it. Refused: public
  fields with a check in the endpoint, which a packet session made elsewhere skips and a release
  build's debug check does not run; an error, for a value no outside input sets; the bound of
  QUIC's `max_idle_timeout`, 2^62 ms, which a deadline in nanoseconds does not hold. Source:
  quinn's `IdleTimeout`, a type checked at its bound as it is made
  ([config/transport.rs](https://github.com/quinn-rs/quinn/blob/main/quinn-proto/src/config/transport.rs)).
- **A close carries its code,** and a closed packet session answers the packets of the next 3 probe
  timeouts with its close again, the 1st, the 2nd, the 4th and each power of two after, so a peer
  that keeps sending draws ever fewer; the peer's own close ends that at once. Source: RFC 9000
  §10.2, and §10.2.1, which asks a closing end to limit the rate of its closes.
- **A packet session drains after its peer's close.** A packet session that takes its peer's close
  has ended for its host at once, and stays routed and silent for 3 probe timeouts, the time its
  peer answers each packet it still hears with its close again, so no repeat is read as a new
  peer's first packet, which a server that takes a peer by its first datagram made a link of,
  three for one close. An endpoint that routes by address lets a draining packet session give way
  to its peer's next, by that one's opening packet, the ping numbered 0 that acknowledges
  nothing. Source: RFC 9000 §10.2.2, the draining state. Refused: a server that takes a new peer
  by its opening packet alone, which absorbs the repeats on the address-routed IO only, where a
  UDP server answered each with a stateless reset.
- **An end is told after what was opened before it.** A packet session that ends holding payloads
  its host has not taken hands them over at the host's next frame's start and tells its end at
  the frame after, so a payload and its sender's close that one pass reads both reach the app, in
  their order, on a link that still stands for the frame that reads them; an end that holds
  none is told at the next frame, as before. It makes no payload reliable: one lost on the way is
  never sent again by a sender that closed. Refused: the end told with its payloads in one frame,
  which had the link's queues, the transport, the messages and the connection each read a link
  that had just unlinked; a disconnect that waits for its last payloads' acknowledgement, a wait
  of several frames with a timeout where a disconnect ends with its frame (decided 2026-12-10).
- **A packet session counts its recovery.** Each packet session keeps its round trip's latest,
  smoothed and least values, none before its first sample, its packets sent, acknowledged, lost,
  declared lost by a probe timeout and dropped as duplicate, malformed or unauthentic, its probe
  timeouts and persistent congestions, its window and bytes in flight, and the sends its window
  held, as its vitals in every build (02-engine-core.md, A vital lives on its owner). Source: the
  counters of RFC 9002's recovery, which the session already keeps.
