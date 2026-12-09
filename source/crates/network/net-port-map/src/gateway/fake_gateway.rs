use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use campfire_threads::{ThreadName, Worker};

use crate::gateway::MESSAGE_MAX;

/// The longest a test waits for a fake's thread: a guard against a hang, which a run that works
/// never reaches, so a loaded runner fails no test by it.
pub(crate) const GUARD: Duration = Duration::from_secs(10);

/// A gateway on a loopback port: it answers each request it reads with the datagrams `answer`
/// gives, none for silence, and keeps each request. Its read blocks with no timeout, as a read
/// that times out on Windows may cancel as a datagram completes it and lose that datagram; the
/// drop sends it an empty datagram, which no client sends, to stop it.
pub(crate) struct FakeGateway {
    pub(crate) address: SocketAddrV4,
    /// The socket it answers on, from which it announces.
    socket: UdpSocket,
    requests: Arc<Requests>,
    _worker: Worker,
}

/// The requests a fake gateway kept, and the signal of each new one.
#[derive(Debug, Default)]
struct Requests {
    kept: Mutex<Vec<Vec<u8>>>,
    added: Condvar,
}

impl FakeGateway {
    pub(crate) fn start(mut answer: impl FnMut(&[u8]) -> Vec<Vec<u8>> + Send + 'static) -> Self {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let SocketAddr::V4(address) = socket.local_addr().unwrap() else {
            unreachable!()
        };
        let requests = Arc::new(Requests::default());
        let worker = {
            let requests = Arc::clone(&requests);
            let socket = socket.try_clone().unwrap();
            Worker::start(ThreadName::fixture("fake-gateway"), move || {
                let mut buffer = [0; MESSAGE_MAX];
                loop {
                    // A reply to a client gone reaches Windows as a reset on the next read.
                    let Ok((len, from)) = socket.recv_from(&mut buffer) else {
                        continue;
                    };
                    if len == 0 {
                        break;
                    }
                    // Kept before the replies go, so a client that has its answer finds its
                    // request.
                    let replies = answer(&buffer[..len]);
                    requests.kept.lock().unwrap().push(buffer[..len].to_vec());
                    requests.added.notify_all();
                    for reply in replies {
                        socket.send_to(&reply, from).unwrap();
                    }
                }
            })
        };
        Self {
            address,
            socket,
            requests,
            _worker: worker,
        }
    }

    /// Sends `announcement` to `listener` from the address it answers on, as a gateway sends
    /// one to its hosts.
    pub(crate) fn announce(&self, announcement: &[u8], listener: SocketAddrV4) {
        self.socket.send_to(announcement, listener).unwrap();
    }

    /// PCP's announcement that the gateway started `epoch` seconds ago (RFC 6887 §14.1.1): the
    /// header alone, version 2, the reply bit and opcode 0.
    pub(crate) fn pcp_announcement(epoch: u32) -> Vec<u8> {
        let mut announcement = vec![2, 0x80, 0, 0, 0, 0, 0, 0];
        announcement.extend(epoch.to_be_bytes());
        announcement.extend([0; 12]);
        announcement
    }

    /// A PCP reply to `request`: its nonce, protocol and internal port, with `result`, a lifetime
    /// of the request's, and `external` as granted.
    pub(crate) fn pcp_reply(request: &[u8], result: u8, external: SocketAddrV4) -> Vec<u8> {
        let mut reply = request.to_vec();
        reply[1] = 0x81;
        reply[2] = 0;
        reply[3] = result;
        reply[8..24].fill(0);
        reply[8..12].copy_from_slice(&1000_u32.to_be_bytes());
        reply[42..44].copy_from_slice(&external.port().to_be_bytes());
        reply[44..60].copy_from_slice(&external.ip().to_ipv6_mapped().octets());
        reply
    }

    pub(crate) fn requests(&self) -> Vec<Vec<u8>> {
        self.requests.kept.lock().unwrap().clone()
    }

    /// The requests it kept, each sent again right after itself dropped: a client sends a
    /// request again when its answer comes past its wait, as a loaded runner may run the
    /// gateway's thread late (RFC 6887, 8.1.1; RFC 6886, 3.1).
    pub(crate) fn distinct_requests(&self) -> Vec<Vec<u8>> {
        let mut requests = self.requests();
        requests.dedup();
        requests
    }

    /// The requests it kept, once it kept `count` or `GUARD` passed: it reads each on a thread
    /// of its own, which a loaded runner may run after the client stopped waiting for an answer.
    pub(crate) fn requests_once(&self, count: usize) -> Vec<Vec<u8>> {
        let kept = self.requests.kept.lock().unwrap();
        let (kept, _) = self
            .requests
            .added
            .wait_timeout_while(kept, GUARD, |kept| kept.len() < count)
            .unwrap();
        kept.clone()
    }
}

impl Drop for FakeGateway {
    fn drop(&mut self) {
        let waker = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        waker.send_to(&[], self.address).unwrap();
    }
}
