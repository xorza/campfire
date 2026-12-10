use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
use std::sync::{Arc, Condvar, Mutex};

use campfire_threads::{ThreadName, Worker};

use crate::map_io::fixture::GUARD;

/// The most bytes of a request it reads: a datagram of a network's MTU.
const DATAGRAM: usize = 1500;

/// A gateway on a loopback port, for a test of the map's thread, which waits on the OS's
/// sockets: it answers each request it reads with the datagrams `answer` gives, none for
/// silence, and keeps each request. Its read blocks with no timeout, as a read that times out
/// on Windows may cancel as a datagram completes it and lose that datagram; the drop sends it
/// an empty datagram, which no client sends, to stop it.
pub(crate) struct LoopbackGateway {
    pub(crate) address: SocketAddrV4,
    /// The socket it answers on, from which it announces.
    socket: UdpSocket,
    requests: Arc<Requests>,
    _worker: Worker,
}

/// The requests a loopback gateway kept, and the signal of each new one.
#[derive(Debug, Default)]
struct Requests {
    kept: Mutex<Vec<Vec<u8>>>,
    added: Condvar,
}

impl LoopbackGateway {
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
                let mut buffer = [0; DATAGRAM];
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

    pub(crate) fn requests(&self) -> Vec<Vec<u8>> {
        self.requests.kept.lock().unwrap().clone()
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

impl Drop for LoopbackGateway {
    fn drop(&mut self) {
        let waker = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        waker.send_to(&[], self.address).unwrap();
    }
}
