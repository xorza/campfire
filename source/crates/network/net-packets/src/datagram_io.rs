use core::fmt::Debug;
use core::net::{IpAddr, SocketAddr};
use core::num::NonZeroUsize;
use core::time::Duration;

use bytes::{Bytes, BytesMut};

use crate::io_failed::IoFailed;

/// A datagram to send, where, and the local address it leaves from: the one its peer's datagrams
/// came to, so a socket bound to an unspecified address answers from the address its peer sent to;
/// none for the OS's choice.
#[derive(Debug)]
pub struct Outbound {
    pub to: SocketAddr,
    pub from_ip: Option<IpAddr>,
    pub datagram: Bytes,
}

/// A datagram an IO received, the address it came from, and the local address it came to, which a
/// socket tells; none where the IO does not.
#[derive(Debug, Clone)]
pub struct Datagram {
    pub from: SocketAddr,
    pub local: Option<IpAddr>,
    pub payload: BytesMut,
}

/// What the threads other than the pass's hold of an IO: its wake.
pub trait IoHandle: Clone + Send + Sync + Debug + 'static {
    /// Ends the pass's [`wait`](DatagramIo::wait), or its next one.
    fn wake(&self);
}

/// The datagram IO one pass drives: the emulated network's wires, or a socket. Whoever runs the
/// pass owns it, the frame on a driven clock and the IO thread on the OS's, and every other thread
/// holds its handle (11-net-stack/packet-session.md, The pass owns the IO).
pub trait DatagramIo: Send + Debug + 'static {
    type Handle: IoHandle;

    fn handle(&self) -> Self::Handle;

    /// Appends the datagrams that arrived to `out`, or fails for good: at least `max` of them
    /// when as many wait, and at most one read of the IO beyond `max`, so a caller that finds
    /// fewer than `max` appended read all that waited.
    fn receive(&mut self, out: &mut Vec<Datagram>, max: usize) -> Result<(), IoFailed>;

    /// Sends each datagram of `outbound`, in order, and empties it: a socket joins the datagrams
    /// of one peer into one send where it can, through GSO.
    fn send(&mut self, outbound: &mut Vec<Outbound>);

    /// Blocks until a datagram may have arrived, `timeout` passed, or another thread woke its
    /// handle.
    fn wait(&mut self, timeout: Option<Duration>);

    /// The address the IO sends from.
    fn local_address(&self) -> SocketAddr;

    /// The largest datagram the IO carries to `peer`.
    fn mtu(&self, peer: SocketAddr) -> NonZeroUsize;
}
