use std::sync::Arc;

use bevy_platform::time::Instant as OsInstant;
use campfire_net_core::Instant;
use campfire_net_payload::{OutgoingPayload, PayloadKind, PayloadToken};
use campfire_threads::{ThreadName, Worker};

use crate::datagram_io::DatagramIo;
use crate::endpoint_pieces::EndpointPieces;
use crate::endpoint_runtime::{EndpointRuntime, HoldTiming, IoPass};
use crate::fixtures::hold_clock::HoldClock;
use crate::fixtures::host_links::{CLIENT, HostLink, HostLinks};
use crate::signal::Signal;

/// A host with no engine, for the tests of an endpoint's protocol: it runs the runtime's frame
/// steps as `campfire_net_endpoint` does, with a number for each packet session where the ECS has
/// an entity and a [`HostLink`] where it has a link. Each payload a packet session opens is
/// accepted (11-net-stack/testing.md, A protocol's test runs on the plain host of
/// `net-packets::internals`).
#[derive(Debug)]
pub struct PlainHost<Io: DatagramIo> {
    runtime: Arc<EndpointRuntime<Io, u32>>,
    driver: Driver<Io>,
    links: HostLinks,
}

/// What runs the host's pass: its frame on a driven clock, which holds it, or a thread on the OS
/// clock, which owns it.
#[derive(Debug)]
enum Driver<Io> {
    Frame(IoPass<Io>),
    Thread(Worker),
}

impl<Io: DatagramIo> PlainHost<Io> {
    /// A host on a driven clock, whose frames run the pass at the instant each names.
    pub fn driven(pieces: EndpointPieces<Io>) -> Self {
        let (runtime, pass) = EndpointRuntime::new(pieces);
        Self::new(Arc::new(runtime), Driver::Frame(pass))
    }

    /// A host on the OS clock since `origin`, whose IO thread runs the pass; each of its frames
    /// names the time since `origin`.
    pub fn os(pieces: EndpointPieces<Io>, origin: OsInstant) -> Self {
        let (runtime, pass) = EndpointRuntime::new(pieces);
        let runtime = Arc::new(runtime);
        let thread = Arc::clone(&runtime);
        let driver = Driver::Thread(Worker::start(
            ThreadName::fixture("plain-host"),
            // No frame waits for the thread: the test's loop runs them.
            move || thread.run(origin, pass, &Signal::default()),
        ));
        Self::new(runtime, driver)
    }

    fn new(runtime: Arc<EndpointRuntime<Io, u32>>, driver: Driver<Io>) -> Self {
        Self {
            links: HostLinks::new(runtime.is_client()),
            runtime,
            driver,
        }
    }

    pub fn handle(&self) -> &Io::Handle {
        self.runtime.handle()
    }

    /// Starts the endpoint at `now`: a client connects, its packet session carried by [`CLIENT`],
    /// and a server accepts. A driven host runs its pass, so what the start sealed goes at once.
    pub fn start(&mut self, now: Instant) {
        self.links.start();
        self.runtime.start(now, CLIENT);
        self.pass_holding(now, &mut ());
    }

    /// One frame at `now`: the receive step, which accepts each opened payload and takes each
    /// fate, then the send step, as `campfire_net_endpoint`'s systems run them.
    pub fn frame(&mut self, now: Instant) {
        self.frame_holding(now, &mut ());
    }

    /// The frame of a driven host at `now`, the time of each of its holds of the endpoint's lock
    /// added to `clock`.
    pub fn timed_frame(&mut self, now: Instant, clock: &mut HoldClock) {
        assert!(
            matches!(self.driver, Driver::Frame(_)),
            "a driven host's frame is timed"
        );
        self.frame_holding(now, clock);
    }

    /// The pass of a driven host at `now` alone, as its frame starts with: its timers run and
    /// its datagrams cross with no frame step.
    pub fn pass(&mut self, now: Instant) {
        assert!(
            matches!(self.driver, Driver::Frame(_)),
            "a driven host runs its own pass"
        );
        self.pass_holding(now, &mut ());
    }

    /// The pass of a driven host at `now` alone, the time of each of its holds of the endpoint's
    /// lock added to `clock`.
    pub fn timed_pass(&mut self, now: Instant, clock: &mut HoldClock) {
        assert!(
            matches!(self.driver, Driver::Frame(_)),
            "a driven host's pass is timed"
        );
        self.pass_holding(now, clock);
    }

    /// Runs the pass where the frame holds it, and checks the thread that runs it elsewhere.
    fn pass_holding(&mut self, now: Instant, timing: &mut impl HoldTiming) {
        match &mut self.driver {
            Driver::Frame(pass) => self.runtime.pass_holding(now, pass, timing),
            Driver::Thread(worker) => worker.check(),
        }
    }

    fn frame_holding(&mut self, now: Instant, timing: &mut impl HoldTiming) {
        self.pass_holding(now, timing);
        self.runtime
            .frame_start_holding(now, &mut self.links, timing);
        self.links.read();
        self.runtime.frame_end_holding(now, &mut self.links, timing);
        if let Driver::Frame(pass) = &mut self.driver {
            self.runtime.pass_holding(now, pass, timing);
        }
    }

    /// The packet session `carrier` carries.
    pub fn link(&self, carrier: u32) -> Option<&HostLink> {
        self.links.get(carrier)
    }

    pub fn link_mut(&mut self, carrier: u32) -> Option<&mut HostLink> {
        self.links.get_mut(carrier)
    }

    /// Queues `data` as a payload of kind 1 on the packet session `carrier` carries, its fate
    /// reported as `token`.
    pub fn queue(&mut self, carrier: u32, token: u64, data: &[u8]) {
        let payload = OutgoingPayload::buffer(data);
        self.link_mut(carrier)
            .expect("the carrier holds a packet session")
            .queues
            .send(PayloadToken(token), PayloadKind::new(1), payload);
    }

    /// The carriers of the packet sessions a server took, which linked, in the order they linked.
    pub fn linked(&self) -> impl Iterator<Item = u32> + '_ {
        self.links
            .iter()
            .filter(|(carrier, link)| *carrier != CLIENT && link.linked)
            .map(|(carrier, _)| carrier)
    }
}

impl<Io: DatagramIo> Drop for PlainHost<Io> {
    fn drop(&mut self) {
        self.runtime.close_all();
        if let Driver::Frame(pass) = &mut self.driver {
            self.runtime.flush(pass);
        }
    }
}
