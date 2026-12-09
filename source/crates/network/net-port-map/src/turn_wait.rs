#![expect(
    unsafe_code,
    reason = "`polling` registers a socket with its poller by an unsafe call (02-engine-core.md, Unsafe only where an outside API asks)"
)]

use std::io::{self, ErrorKind};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use campfire_common::ErrorReport;
use campfire_platform::SharedPort;
use polling::{Event, Events, PollMode};
use tracing::{error, info, warn};

use crate::port_mapper::{PortMapper, Routes};
use crate::thread_stop::ThreadStop;

/// The poller's key of the routers' announcements' socket.
const ROUTERS: usize = 0;
/// The poller's key of the gateway's announcements' socket.
const GATEWAY: usize = 1;
/// The most bytes of an announcement the thread reads: a datagram of a network's MTU.
const DATAGRAM: usize = 1500;
/// The most datagrams the thread reads off a socket before it looks at its stop and its next
/// turn's time again, so no host that sends without end holds the thread in its read.
const BATCH: usize = 16;

/// What the thread waits on between its turns: the stop, and the sockets that hear routers'
/// announcements and the gateway's, each when it opened.
#[derive(Debug)]
pub(crate) struct TurnWait {
    stop: Arc<ThreadStop>,
    routers: Option<SharedPort>,
    gateway: Option<SharedPort>,
    events: Events,
    datagram: Box<[u8; DATAGRAM]>,
}

impl TurnWait {
    /// The wait of `stop`, and the announcements' sockets of `routes`, non-blocking and watched;
    /// a socket that does not open is logged, and the map hears none of its announcements.
    pub(crate) fn open(stop: Arc<ThreadStop>, routes: Routes) -> io::Result<Self> {
        let routers = match routes.router_announcements() {
            Ok(port) => Some(Self::watch(&stop, port, ROUTERS)?),
            Err(error) => {
                info!(error = %ErrorReport::of(&error), "the server hears no router's announcement; it finds a router by its searches alone");
                None
            }
        };
        let gateway = match routes.gateway_announcements() {
            Ok(port) => Some(Self::watch(&stop, port, GATEWAY)?),
            Err(error) => {
                info!(error = %ErrorReport::of(&error), "the server hears no gateway's announcement; a gateway that starts again maps the port at the mapping's renewal");
                None
            }
        };
        Ok(Self {
            stop,
            routers,
            gateway,
            events: Events::new(),
            datagram: Box::new([0; DATAGRAM]),
        })
    }

    /// `port`, non-blocking, which wakes the stop's poller under `key` for as long as a datagram
    /// waits on it, so a wait after a batch reads the next.
    fn watch(stop: &ThreadStop, port: SharedPort, key: usize) -> io::Result<SharedPort> {
        assert!(
            stop.poller.supports_level(),
            "each OS the engine runs on polls by level"
        );
        port.socket().set_nonblocking(true)?;
        // SAFETY: `TurnWait::drop` deletes the socket from this poller before it drops
        // (11-net-stack/api.md, No `unsafe` but what an outside API requires).
        unsafe {
            stop.poller
                .add_with_mode(port.socket(), Event::readable(key), PollMode::Level)?;
        }
        Ok(port)
    }

    /// The thread: a turn of `mapper`, then a wait until its next, which a stop ends, and an
    /// announcement that starts a turn cuts short; at the stop, the mapping deleted.
    pub(crate) fn run(mut self, mut mapper: PortMapper) {
        while self.turn(&mut mapper) {}
        mapper.end();
    }

    /// A turn of `mapper` and the wait after it: whether another turn comes, which none does once
    /// stopped, or once the wait fails.
    fn turn(&mut self, mapper: &mut PortMapper) -> bool {
        let mut next = Instant::now() + mapper.turn(&self.stop.stopped);
        loop {
            if self.stop.stopped.load(Ordering::SeqCst) {
                return false;
            }
            let timeout = next.saturating_duration_since(Instant::now());
            if timeout.is_zero() {
                return true;
            }
            self.events.clear();
            if let Err(error) = self.stop.poller.wait(&mut self.events, Some(timeout)) {
                error!(error = %ErrorReport::of(&error), "the port map's thread cannot wait; it deletes its mapping and ends");
                return false;
            }
            let now = Instant::now();
            if let Some(wait) = self.hear(mapper, now) {
                next = next.min(now + wait);
            }
        }
    }

    /// Reads a batch of each socket's announcements: how long until the turn they start, none
    /// when they start none.
    fn hear(&mut self, mapper: &mut PortMapper, now: Instant) -> Option<Duration> {
        let datagram = self.datagram.as_mut_slice();
        let by_router = Self::read(self.routers.as_ref(), datagram, |datagram, from| {
            mapper.hear_router(datagram, from).then_some(Duration::ZERO)
        });
        let by_gateway = Self::read(self.gateway.as_ref(), datagram, |datagram, from| {
            mapper.hear_gateway(datagram, from, now)
        });
        [by_router, by_gateway].into_iter().flatten().min()
    }

    /// Gives `hear` up to `BATCH` datagrams that wait on `port`: the soonest turn it starts.
    fn read(
        port: Option<&SharedPort>,
        datagram: &mut [u8],
        mut hear: impl FnMut(&[u8], SocketAddr) -> Option<Duration>,
    ) -> Option<Duration> {
        let port = port?;
        let mut soonest: Option<Duration> = None;
        for _ in 0..BATCH {
            match port.socket().recv_from(datagram) {
                Ok((read, from)) => {
                    if let Some(wait) = hear(&datagram[..read], from) {
                        soonest = Some(soonest.map_or(wait, |soonest| soonest.min(wait)));
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => break,
                Err(error) => {
                    warn!(error = %ErrorReport::of(&error), "an announcements' socket failed");
                    break;
                }
            }
        }
        soonest
    }
}

impl Drop for TurnWait {
    fn drop(&mut self) {
        for port in self.routers.iter().chain(&self.gateway) {
            self.stop.poller.delete(port.socket()).ok();
        }
    }
}
