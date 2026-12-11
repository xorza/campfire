use std::collections::VecDeque;
use std::fmt::{self, Debug, Formatter};
use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::map_io::{MapIo, SocketRead};

/// What answers the datagrams sent to an address: the datagrams it sends back for each.
type DatagramAnswer = Box<dyn FnMut(&[u8]) -> Vec<Vec<u8>> + Send>;
/// What answers a TCP connection to an address: its reply to the request written to it.
type StreamAnswer = Box<dyn FnMut(&[u8]) -> StreamReply + Send>;

/// A test's net, which the map's IO runs on in place of the OS's sockets and clock
/// (11-net-stack/port-map.md, The map's sockets and clock are its IO). A datagram sent is
/// answered before its send returns, by what the test put at its address, so no answer races
/// the wait for it; and the clock stands still but for a wait that nothing ends, which moves it
/// by the whole wait, so a test reads a try's or a deadline's time to the nanosecond. It runs
/// on the test's thread alone.
pub(crate) struct DrivenNet {
    state: Mutex<NetState>,
}

struct NetState {
    /// Where the clock starts: an origin alone, which no test's result reads.
    origin: Instant,
    /// How far the waits moved the clock.
    elapsed: Duration,
    datagram_servers: Vec<DatagramServer>,
    stream_servers: Vec<StreamServer>,
    /// The datagrams that wait on each socket, by the socket's number.
    inboxes: Vec<Inbox>,
    /// How many reads to come fail, of any socket, as the OS's errors of a socket that breaks.
    failing_reads: usize,
}

/// What answers datagrams at an address, and each datagram it was sent.
struct DatagramServer {
    address: SocketAddr,
    answer: DatagramAnswer,
    taken: Vec<Vec<u8>>,
}

struct StreamServer {
    address: SocketAddrV4,
    answer: StreamAnswer,
}

#[derive(Debug, Default)]
struct Inbox {
    datagrams: VecDeque<(SocketAddr, Vec<u8>)>,
    /// Whether the socket's last datagram went to an address nothing answers at, which its next
    /// read tells it, as the OS tells a connected socket by ICMP.
    refused: bool,
}

/// A server's reply on a connection: the parts it writes, one a read at most, and whether it
/// then closes the connection or holds it open, silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StreamReply {
    pub(crate) parts: Vec<Vec<u8>>,
    pub(crate) closes: bool,
}

/// A UDP socket on a driven net.
#[derive(Debug)]
pub(crate) struct DrivenSocket {
    net: Arc<DrivenNet>,
    inbox: usize,
    /// The peer it is connected to, none for a socket any host's datagrams reach.
    peer: Option<SocketAddr>,
}

/// A TCP connection on a driven net: its server answers at the first read, with all that was
/// written before it.
#[derive(Debug)]
pub(crate) struct DrivenStream {
    net: Arc<DrivenNet>,
    to: SocketAddrV4,
    request: Vec<u8>,
    reply: Option<PendingReply>,
}

/// What is left of a server's reply.
#[derive(Debug)]
struct PendingReply {
    parts: VecDeque<Vec<u8>>,
    closes: bool,
}

impl Debug for DrivenNet {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("DrivenNet").finish_non_exhaustive()
    }
}

impl DrivenNet {
    /// This host's address on the net.
    pub(crate) const HOST: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 10);
    /// Where the net's gateway answers PCP and NAT-PMP, once a test puts one there.
    pub(crate) const GATEWAY: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 5351);
    /// Where the net's router answers a search, at the gateway's address, as a home router is
    /// both.
    pub(crate) const SSDP: SocketAddrV4 = SocketAddrV4::new(*Self::GATEWAY.ip(), 1900);
    /// Where the net's router serves its documents and takes its actions.
    pub(crate) const ROUTER: SocketAddrV4 = SocketAddrV4::new(*Self::GATEWAY.ip(), 5000);

    pub(crate) fn start() -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(NetState {
                origin: Instant::now(),
                elapsed: Duration::ZERO,
                datagram_servers: Vec::new(),
                stream_servers: Vec::new(),
                inboxes: Vec::new(),
                failing_reads: 0,
            }),
        })
    }

    /// The map's IO on this net.
    pub(crate) fn io(self: &Arc<Self>) -> MapIo {
        MapIo::Driven(Arc::clone(self))
    }

    pub(crate) fn now(&self) -> Instant {
        let state = self.state.lock().unwrap();
        state.origin + state.elapsed
    }

    /// Has the next `reads` reads of any socket fail, `usize::MAX` for every one.
    pub(crate) fn fail_reads(&self, reads: usize) {
        self.state.lock().unwrap().failing_reads = reads;
    }

    /// How far the waits moved the clock since the net started.
    pub(crate) fn elapsed(&self) -> Duration {
        self.state.lock().unwrap().elapsed
    }

    /// Answers each datagram sent to `address` with the datagrams `answer` gives, none for
    /// silence, and keeps each. An address no test put a server at answers a connected socket
    /// as a closed port does, and any other socket with silence.
    pub(crate) fn serve_datagrams(
        &self,
        address: SocketAddr,
        answer: impl FnMut(&[u8]) -> Vec<Vec<u8>> + Send + 'static,
    ) {
        let mut state = self.state.lock().unwrap();
        assert!(
            state
                .datagram_servers
                .iter()
                .all(|server| server.address != address),
            "one server answers at {address}"
        );
        state.datagram_servers.push(DatagramServer {
            address,
            answer: Box::new(answer),
            taken: Vec::new(),
        });
    }

    /// The datagrams sent to the server at `address`, in order.
    pub(crate) fn datagrams_to(&self, address: SocketAddr) -> Vec<Vec<u8>> {
        let state = self.state.lock().unwrap();
        let server = state
            .datagram_servers
            .iter()
            .find(|server| server.address == address);
        server.expect("a server at the address").taken.clone()
    }

    /// Answers each connection to `address` with the reply `answer` gives the request written to
    /// it. An address no test put a server at refuses the connection.
    pub(crate) fn serve_streams(
        &self,
        address: SocketAddrV4,
        answer: impl FnMut(&[u8]) -> StreamReply + Send + 'static,
    ) {
        let mut state = self.state.lock().unwrap();
        assert!(
            state
                .stream_servers
                .iter()
                .all(|server| server.address != address),
            "one server answers at {address}"
        );
        state.stream_servers.push(StreamServer {
            address,
            answer: Box::new(answer),
        });
    }

    pub(crate) fn socket(self: &Arc<Self>, peer: Option<SocketAddr>) -> DrivenSocket {
        let mut state = self.state.lock().unwrap();
        state.inboxes.push(Inbox::default());
        DrivenSocket {
            net: Arc::clone(self),
            inbox: state.inboxes.len() - 1,
            peer,
        }
    }

    pub(crate) fn stream(self: &Arc<Self>, address: SocketAddrV4) -> io::Result<DrivenStream> {
        let state = self.state.lock().unwrap();
        if state
            .stream_servers
            .iter()
            .all(|server| server.address != address)
        {
            return Err(ErrorKind::ConnectionRefused.into());
        }
        Ok(DrivenStream {
            net: Arc::clone(self),
            to: address,
            request: Vec::new(),
            reply: None,
        })
    }
}

impl DrivenSocket {
    pub(crate) fn send(&self, datagram: &[u8]) {
        let peer = self
            .peer
            .expect("a socket that sends to its peer is connected");
        self.send_to(datagram, peer);
    }

    pub(crate) fn send_to(&self, datagram: &[u8], to: SocketAddr) {
        let mut state = self.net.state.lock().unwrap();
        let state = &mut *state;
        let inbox = &mut state.inboxes[self.inbox];
        match state
            .datagram_servers
            .iter_mut()
            .find(|server| server.address == to)
        {
            Some(server) => {
                let replies = (server.answer)(datagram);
                server.taken.push(datagram.to_vec());
                inbox
                    .datagrams
                    .extend(replies.into_iter().map(|reply| (to, reply)));
            }
            None => inbox.refused = self.peer.is_some(),
        }
    }

    pub(crate) fn receive(
        &self,
        buffer: &mut [u8],
        wait: Duration,
    ) -> io::Result<Option<SocketRead>> {
        let mut state = self.net.state.lock().unwrap();
        if state.failing_reads > 0 {
            state.failing_reads -= 1;
            return Err(io::Error::other("the socket failed"));
        }
        let inbox = &mut state.inboxes[self.inbox];
        if inbox.refused {
            inbox.refused = false;
            return Err(ErrorKind::ConnectionRefused.into());
        }
        let Some((from, datagram)) = inbox.datagrams.pop_front() else {
            state.elapsed += wait;
            return Ok(None);
        };
        let len = datagram.len().min(buffer.len());
        buffer[..len].copy_from_slice(&datagram[..len]);
        Ok(Some(SocketRead { len, from }))
    }

    pub(crate) fn drain(&self, max: usize) {
        let mut state = self.net.state.lock().unwrap();
        let inbox = &mut state.inboxes[self.inbox];
        inbox.refused = false;
        let waiting = inbox.datagrams.len().min(max);
        inbox.datagrams.drain(..waiting);
    }
}

impl DrivenStream {
    pub(crate) fn write_all(&mut self, bytes: &[u8]) {
        assert!(
            self.reply.is_none(),
            "a request is written whole before its reply is read"
        );
        self.request.extend_from_slice(bytes);
    }

    pub(crate) fn read(&mut self, buffer: &mut [u8], wait: Duration) -> io::Result<usize> {
        let mut state = self.net.state.lock().unwrap();
        let reply = self.reply.get_or_insert_with(|| {
            let server = state
                .stream_servers
                .iter_mut()
                .find(|server| server.address == self.to);
            let server = server.expect("the server the connection was made to");
            let StreamReply { parts, closes } = (server.answer)(&self.request);
            PendingReply {
                parts: parts.into_iter().filter(|part| !part.is_empty()).collect(),
                closes,
            }
        });
        let Some(part) = reply.parts.front_mut() else {
            if reply.closes {
                return Ok(0);
            }
            state.elapsed += wait;
            return Err(ErrorKind::TimedOut.into());
        };
        let len = part.len().min(buffer.len());
        buffer[..len].copy_from_slice(&part[..len]);
        part.drain(..len);
        if part.is_empty() {
            reply.parts.pop_front();
        }
        Ok(len)
    }
}
