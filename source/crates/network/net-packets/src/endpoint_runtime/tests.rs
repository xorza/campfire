use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use core::num::{NonZeroU64, NonZeroUsize};
use core::sync::atomic::{AtomicUsize, Ordering};
use core::time::Duration;
use std::sync::Mutex;

use bytes::BytesMut;
use campfire_net_payload::{OutgoingPayload, PayloadKind, PayloadToken, UnlinkReason};
use campfire_threads::{ThreadName, Worker};
use campfire_vitals::{HistogramSummary, SampleWindow};

use super::*;
use crate::endpoint_core::CarriedSession;
use crate::endpoint_setup::EndpointSetup;
use crate::endpoint_vitals::WireSection;
use crate::establish::ReadCost;
use crate::fixtures::hold_clock::HoldClock;
use crate::fixtures::host_links::{CLIENT, HostLinks};
use crate::fixtures::plain_host::PlainHost;
use crate::fixtures::scripted_establishment::ScriptedEstablishment;
use crate::header::IO_BIT;
use crate::io_failed::IoFailed;
use crate::packet_session_vitals::PacketSessionSection;
use crate::plain_establishment::PlainEstablishment;

const MTU: NonZeroUsize = NonZeroUsize::new(1200).unwrap();

/// The handle of an IO of a test, which counts the wakes its pass is given, and whose signal a
/// pass on a thread waits on.
#[derive(Debug, Clone, Default)]
struct Wakes {
    count: Arc<AtomicUsize>,
    signal: Arc<Signal>,
}

impl Wakes {
    fn count(&self) -> usize {
        self.count.load(Ordering::Relaxed)
    }
}

impl IoHandle for Wakes {
    fn wake(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
        self.signal.raise();
    }
}

/// An IO with `waiting` datagrams, each of 4 bytes from `first`, and each from an address of its
/// own, which records what each read appended and counts the datagrams sent.
#[derive(Debug)]
struct Burst {
    waiting: usize,
    first: u8,
    reads: Vec<usize>,
    sent: usize,
}

impl Burst {
    const fn new(waiting: usize, first: u8) -> Self {
        Self {
            waiting,
            first,
            reads: Vec::new(),
            sent: 0,
        }
    }
}

impl DatagramIo for Burst {
    type Handle = Wakes;

    fn handle(&self) -> Wakes {
        Wakes::default()
    }

    fn receive(&mut self, out: &mut Vec<Datagram>, max: usize) -> Result<(), IoFailed> {
        let read = max.min(self.waiting);
        self.waiting -= read;
        let before: usize = self.reads.iter().sum();
        self.reads.push(read);
        out.extend((before..before + read).map(|nth| Datagram {
            from: SocketAddr::from((Ipv4Addr::LOCALHOST, 1000 + u16::try_from(nth).unwrap())),
            local: None,
            payload: BytesMut::from(&[self.first, 0, 0, 0][..]),
        }));
        Ok(())
    }

    fn send(&mut self, outbound: &mut Vec<Outbound>) {
        self.sent += outbound.len();
        outbound.clear();
    }

    fn wait(&mut self, _timeout: Option<Duration>) {}

    fn local_address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, 2))
    }

    fn mtu(&self, _peer: SocketAddr) -> NonZeroUsize {
        MTU
    }
}

/// A hold that opens a packet session leaves the host its news, and each hold says so until the
/// host takes them; a hold that leaves it nothing new then says nothing.
#[test]
fn a_hold_leaves_the_host_work_while_it_has_news() {
    let (runtime, mut pass) = EndpointRuntime::<Burst, u32>::new(EndpointPieces::server(
        Burst::new(1, 0),
        Box::new(PlainEstablishment::default()),
        EndpointSetup::default(),
    ));
    runtime.start(Instant::from_millis(0), 9);
    assert!(
        runtime
            .hold(Instant::from_millis(0), &mut pass, &mut ())
            .host_due
    );
    assert!(
        runtime
            .hold(Instant::from_millis(0), &mut pass, &mut ())
            .host_due,
        "news the host has not taken are its work still"
    );
    let mut host = HostLinks::new(false);
    runtime.frame_start(Instant::from_millis(0), &mut host);
    assert!(host.get(1).unwrap().linked);
    assert!(
        !runtime
            .hold(Instant::from_millis(0), &mut pass, &mut ())
            .host_due
    );
}

/// One pass over a burst of 600 datagrams routes 120 of each hold's batch of 160, as a hold keeps
/// 40 for the packet sessions due, and each read fills the room the hold left: 160, then 120, 120
/// and 120, and the last 80. Each from an address of its own opens a packet session, which sends
/// its first `Ping`; a second after, all 600 are due, and a pass with no datagram polls them in
/// holds of a batch each, 160, 160, 160 and 120, each sending a `Ping` again. Over a burst of 300
/// handshakes, each hold starts one and keeps the rest of its batch, and each read fills only
/// the room the batch has: 160, then one for each hold until the IO is empty, 140 of them, then
/// nothing while the holds take the 159 kept.
#[test]
fn a_pass_reads_a_burst_in_bounded_batches() {
    let (runtime, mut pass) = EndpointRuntime::<Burst, u32>::new(EndpointPieces::server(
        Burst::new(600, 0),
        Box::new(PlainEstablishment::default()),
        EndpointSetup::default(),
    ));
    runtime.start(Instant::from_millis(0), 9);
    let mut clock = HoldClock::default();
    runtime.pass_holding(Instant::from_millis(0), &mut pass, &mut clock);
    assert_eq!(pass.io.reads, [160, 120, 120, 120, 80]);
    assert_eq!(clock.iter().count(), 5);
    assert_eq!(pass.io.sent, 600);
    // The vitals count what the IO gave and took, 600 datagrams of 4 bytes in and 600 `Ping`s
    // of 3 out, and the one pass; one thread held the lock, which no wait timed, and no host carries
    // a packet session.
    let reader = runtime.vitals_reader();
    let mut carried = vec![CarriedSession {
        carrier: 0,
        section: PacketSessionSection::default(),
    }];
    let vitals = reader.take(SampleWindow::Second, &mut carried);
    assert!(carried.is_empty());
    let four = HistogramSummary {
        count: NonZeroU64::new(600).unwrap(),
        median: 4,
        p99: 4,
        max: 4,
    };
    assert_eq!(
        vitals.received,
        WireSection {
            datagrams: 600,
            bytes: 2_400,
            sizes: Some(four),
        }
    );
    // A plain `Ping` is its header alone: its type and a number of two bytes.
    let three = HistogramSummary {
        median: 3,
        p99: 3,
        max: 3,
        ..four
    };
    assert_eq!(
        vitals.sent,
        WireSection {
            datagrams: 600,
            bytes: 1_800,
            sizes: Some(three),
        }
    );
    assert_eq!(vitals.pass_ns.map(|pass| pass.count.get()), Some(1));
    assert_eq!(vitals.lock_wait_ns, None);
    assert_eq!(vitals.wakes, 0);
    let keep_alive = EndpointSetup::default().packet_session.keep_alive();
    clock.clear();
    runtime.pass_holding(Instant::ZERO + keep_alive, &mut pass, &mut clock);
    assert_eq!(clock.iter().count(), 4);
    assert_eq!(pass.io.sent, 1200);

    let starts = ScriptedEstablishment::default().with_cost(ReadCost::Handshake);
    let started = starts.received();
    let (runtime, mut pass) = EndpointRuntime::<Burst, u32>::new(EndpointPieces::server(
        Burst::new(300, IO_BIT),
        Box::new(starts),
        EndpointSetup::default(),
    ));
    let mut clock = HoldClock::default();
    runtime.pass_holding(Instant::from_millis(0), &mut pass, &mut clock);
    let mut reads = vec![160];
    reads.extend([1; 140]);
    reads.extend([0; 159]);
    assert_eq!(pass.io.reads, reads);
    assert_eq!(clock.iter().count(), 300);
    assert_eq!(started.load(Ordering::Relaxed), 300);
}

/// One end of a lossless loopback of two, which lands each datagram it sends in its peer's inbox
/// at once, and whose handle counts the wakes its pass is given.
#[derive(Debug)]
struct Loopback {
    end: usize,
    inboxes: Arc<Mutex<[Vec<Datagram>; 2]>>,
    wakes: Wakes,
}

impl Loopback {
    const ADDRESSES: [SocketAddr; 2] = [
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1)),
        SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 2)),
    ];

    /// The loopback's two ends as an endpoint's pieces: a plain client at the first, toward the
    /// plain server at the second.
    fn pair() -> [EndpointPieces<Self>; 2] {
        let inboxes = Arc::default();
        let [client, server] = [0, 1].map(|end| Self {
            end,
            inboxes: Arc::clone(&inboxes),
            wakes: Wakes::default(),
        });
        [
            EndpointPieces::client(
                client,
                Self::ADDRESSES[1],
                Box::new(PlainEstablishment::default()),
                EndpointSetup::default(),
            ),
            EndpointPieces::server(
                server,
                Box::new(PlainEstablishment::default()),
                EndpointSetup::default(),
            ),
        ]
    }

    fn is_waiting(&self) -> bool {
        !self.inboxes.lock().unwrap()[self.end].is_empty()
    }
}

impl DatagramIo for Loopback {
    type Handle = Wakes;

    fn handle(&self) -> Wakes {
        self.wakes.clone()
    }

    fn receive(&mut self, out: &mut Vec<Datagram>, max: usize) -> Result<(), IoFailed> {
        let mut inboxes = self.inboxes.lock().unwrap();
        let inbox = &mut inboxes[self.end];
        out.extend(inbox.drain(..max.min(inbox.len())));
        Ok(())
    }

    fn send(&mut self, outbound: &mut Vec<Outbound>) {
        let from = self.local_address();
        self.inboxes.lock().unwrap()[1 - self.end].extend(outbound.drain(..).map(|outbound| {
            Datagram {
                from,
                local: None,
                payload: BytesMut::from(&*outbound.datagram),
            }
        }));
    }

    fn wait(&mut self, timeout: Option<Duration>) {
        self.wakes.signal.wait(timeout);
    }

    fn local_address(&self) -> SocketAddr {
        Self::ADDRESSES[self.end]
    }

    fn mtu(&self, _peer: SocketAddr) -> NonZeroUsize {
        MTU
    }
}

/// An endpoint on a driven clock whose IO thread's steps the test runs as `run` would: a pass
/// once a datagram waits, its deadline comes or it was woken, then the deadline it sleeps to.
#[derive(Debug)]
struct Stepped {
    runtime: EndpointRuntime<Loopback, u32>,
    pass: IoPass<Loopback>,
    host: HostLinks,
    sleeps_to: Option<Instant>,
    wakes_seen: usize,
}

impl Stepped {
    fn new(pieces: EndpointPieces<Loopback>) -> Self {
        let (runtime, pass) = EndpointRuntime::new(pieces);
        Self {
            host: HostLinks::new(runtime.is_client()),
            runtime,
            pass,
            sleeps_to: None,
            wakes_seen: 0,
        }
    }

    fn wakes(&self) -> usize {
        self.runtime.handle().count()
    }

    fn start(&mut self) {
        self.host.start();
        self.runtime.start(Instant::from_millis(0), CLIENT);
        self.io_thread(Instant::from_millis(0));
    }

    /// The IO thread at `now`: a pass, where it does not sleep on.
    fn io_thread(&mut self, now: Instant) {
        if self.wakes() > self.wakes_seen
            || self.pass.io.is_waiting()
            || self.sleeps_to.is_some_and(|deadline| deadline <= now)
        {
            self.wakes_seen = self.wakes();
            self.runtime.pass(now, &mut self.pass);
            self.sleeps_to = self.runtime.lock().arm();
        }
    }

    /// The IO thread's step at `now`, then the frame's two, between which the host reads what
    /// its links were handed, then the thread's again, which a wake of the frame's starts.
    fn frame(&mut self, now: Instant) {
        self.io_thread(now);
        self.runtime.frame_start(now, &mut self.host);
        self.host.read();
        self.runtime.frame_end(now, &mut self.host);
        self.io_thread(now);
    }
}

/// A linked client at 60 frames a second, whose packet session sends a keep-alive each second:
/// its start wakes its IO thread once, to send what the connect sealed, and its frames with
/// nothing to send wake it 0 times in 100, past a keep-alive and its ACK. A frame with a payload
/// seals a datagram, which the thread sends, and wakes it once; the frames after it, which seal
/// nothing and leave the deadline the thread then sleeps to, none.
#[test]
fn a_frame_wakes_the_io_thread_only_for_a_send_or_a_deadline_it_does_not_know() {
    let [client, server] = Loopback::pair();
    let mut client = Stepped::new(client);
    let mut server = Stepped::new(server);
    server.start();
    client.start();
    assert_eq!(client.wakes(), 1);
    let at = |frame: u64| Instant::from_elapsed(Duration::from_micros(frame * 16_667));
    let mut frame = 0;
    let mut frames = |client: &mut Stepped, server: &mut Stepped, count: u64| {
        for _ in 0..count {
            frame += 1;
            server.frame(at(frame));
            client.frame(at(frame));
        }
    };
    frames(&mut client, &mut server, 100);
    assert!(client.host.get(CLIENT).unwrap().linked);
    assert!(server.host.get(1).unwrap().linked);
    assert_eq!(client.wakes(), 1);

    let payload = OutgoingPayload::buffer(b"data");
    let queues = &mut client.host.get_mut(CLIENT).unwrap().queues;
    queues.send(PayloadToken(1), PayloadKind::new(1), payload);
    let keep_alive = client
        .sleeps_to
        .expect("a linked packet session keeps alive");
    frames(&mut client, &mut server, 1);
    assert!(client.runtime.lock().next_deadline() < Some(keep_alive));
    assert_eq!(client.wakes(), 2);
    frames(&mut client, &mut server, 20);
    assert_eq!(client.wakes(), 2);
    assert_eq!(server.host.get(1).unwrap().opened, [b"data".to_vec()]);
}

/// A host whose frames stall keeps its link while its pass runs: the pass alone keeps each
/// packet session alive and answers its peer, so two hosts linked at 50 ms whose passes run each
/// 100 ms and whose next frames come at 10 s, twice the idle timeout of 5 s, are linked still.
/// Two whose passes stall as long too have heard nothing for the timeout, and end as timed out.
#[test]
fn a_stalled_host_keeps_its_link_while_its_pass_runs() {
    let stalled = |passes: bool| {
        let [client, server] = Loopback::pair();
        let mut client = PlainHost::driven(client);
        let mut server = PlainHost::driven(server);
        server.start(Instant::from_millis(0));
        client.start(Instant::from_millis(0));
        for now in (10..=50).step_by(10).map(Instant::from_millis) {
            server.frame(now);
            client.frame(now);
        }
        assert!(client.link(CLIENT).unwrap().linked);
        assert_eq!(server.linked().collect::<Vec<u32>>(), [1]);
        if passes {
            for now in (100..10_000).step_by(100).map(Instant::from_millis) {
                server.pass(now);
                client.pass(now);
            }
        }
        server.frame(Instant::from_millis(10_000));
        client.frame(Instant::from_millis(10_000));
        [
            client.link(CLIENT).unwrap().ended,
            server.link(1).unwrap().ended,
        ]
    };
    assert_eq!(stalled(true), [None, None]);
    let timed_out = Some(UnlinkReason::TimedOut);
    assert_eq!(stalled(false), [timed_out, timed_out]);
}

/// The IO thread raises the host's wake after the hold that opened a packet session, whose news
/// the host then takes, and ends once its endpoint closed, having sent what the close sealed:
/// the server's end of the wire holds the open's `Ping` and the `Close`.
#[test]
fn the_io_thread_wakes_the_host_and_sends_the_closes_as_it_ends() {
    /// The longest the test waits for the thread: a guard against a hang, which a run that
    /// works never reaches.
    const PATIENCE: Duration = Duration::from_secs(10);
    let [client, server] = Loopback::pair();
    let inboxes = Arc::clone(&server.io.inboxes);
    let (runtime, pass) = EndpointRuntime::<Loopback, u32>::new(client);
    let runtime = Arc::new(runtime);
    let wake = Arc::new(Signal::default());
    runtime.start(Instant::from_millis(0), CLIENT);
    let origin = OsInstant::now();
    let worker = Worker::start(ThreadName::fixture("io"), {
        let runtime = Arc::clone(&runtime);
        let wake = Arc::clone(&wake);
        move || runtime.run(origin, pass, &wake)
    });
    wake.wait(Some(PATIENCE));
    assert!(
        origin.elapsed() < PATIENCE,
        "the hold that opened the packet session raised the wake"
    );
    let mut host = HostLinks::new(true);
    host.start();
    runtime.frame_start(Instant::from_elapsed(origin.elapsed()), &mut host);
    assert!(host.get(CLIENT).unwrap().linked);
    runtime.close_all();
    drop(worker);
    assert_eq!(inboxes.lock().unwrap()[1].len(), 2);
    // The vitals count the two datagrams sent, and a pass at the thread's start and after each
    // wake of its waits, however many the thread's timing made.
    let vitals = (runtime.vitals_reader()).take(SampleWindow::Second, &mut Vec::new());
    assert_eq!(vitals.sent.datagrams, 2);
    assert_eq!(
        vitals.pass_ns.map(|passes| passes.count.get()),
        Some(vitals.wakes + 1)
    );
}

/// A take of the vitals that finds the endpoint's lock free records no wait, and a lock that
/// waits for the holder's guard records one. A worker locks while the test holds the guard,
/// which the test lets go 10 ms after the worker said it locks; a worker the OS runs later than
/// that finds the lock free, so the test plays again, 100 times at most, a bound a run that works
/// never nears.
#[test]
fn a_contended_lock_records_its_wait() {
    let (runtime, _pass) = EndpointRuntime::<Burst, u32>::new(EndpointPieces::server(
        Burst::new(0, 0),
        Box::new(PlainEstablishment::default()),
        EndpointSetup::default(),
    ));
    let runtime = Arc::new(runtime);
    let reader = runtime.vitals_reader();
    let take = || reader.take(SampleWindow::Second, &mut Vec::new());
    assert_eq!(take().lock_wait_ns, None);
    let waited = (0..100).find_map(|_| {
        let ready = Arc::new(Signal::default());
        let guard = runtime.lock();
        let worker = Worker::start(ThreadName::fixture("lock"), {
            let runtime = Arc::clone(&runtime);
            let ready = Arc::clone(&ready);
            move || {
                ready.raise();
                drop(runtime.lock());
            }
        });
        ready.wait(None);
        std::thread::sleep(Duration::from_millis(10));
        drop(guard);
        drop(worker);
        take().lock_wait_ns
    });
    // One wait, as long as the OS's clock saw, which a worker that ran late made shorter than
    // the 10 ms.
    let waited = waited.expect("a worker waited for the guard");
    assert_eq!(waited.count.get(), 1);
    assert!(waited.max > 0, "{waited:?}");
}
