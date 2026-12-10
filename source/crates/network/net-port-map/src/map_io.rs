use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, UdpSocket};
#[cfg(test)]
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(test)]
use crate::driven_net::{DrivenNet, DrivenSocket, DrivenStream};

/// What the map reaches its gateway and its router through, and the clock its waits read: the
/// OS's sockets and clock, or a test's net, which answers within the call that asks it and whose
/// clock only a wait moves (11-net-stack/port-map.md, The map's sockets and clock are its IO).
#[derive(Debug, Clone)]
pub(crate) enum MapIo {
    Os,
    #[cfg(test)]
    Driven(Arc<DrivenNet>),
}

/// A UDP socket connected to a peer on IPv4, and this host's address that faces it, which the OS
/// picks by its routes.
#[derive(Debug)]
pub(crate) struct FacingSocket {
    pub(crate) socket: MapSocket,
    pub(crate) host: Ipv4Addr,
}

/// A UDP socket of the map's IO.
#[derive(Debug)]
pub(crate) enum MapSocket {
    Os(UdpSocket),
    #[cfg(test)]
    Driven(DrivenSocket),
}

/// A datagram a socket read: its length in the buffer it was read into, and its sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SocketRead {
    pub(crate) len: usize,
    pub(crate) from: SocketAddr,
}

/// A TCP connection of the map's IO.
#[derive(Debug)]
pub(crate) enum MapStream {
    Os(TcpStream),
    #[cfg(test)]
    Driven(DrivenStream),
}

impl MapIo {
    pub(crate) fn now(&self) -> Instant {
        match self {
            Self::Os => Instant::now(),
            #[cfg(test)]
            Self::Driven(net) => net.now(),
        }
    }

    /// A UDP socket connected to `peer`, which only `peer`'s datagrams reach.
    pub(crate) fn connect(&self, peer: SocketAddrV4) -> io::Result<FacingSocket> {
        match self {
            Self::Os => {
                let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
                socket.connect(peer)?;
                let SocketAddr::V4(local) = socket.local_addr()? else {
                    unreachable!("a socket bound to an IPv4 address keeps one");
                };
                Ok(FacingSocket {
                    socket: MapSocket::Os(socket),
                    host: *local.ip(),
                })
            }
            #[cfg(test)]
            Self::Driven(net) => Ok(FacingSocket {
                socket: MapSocket::Driven(net.socket(Some(peer.into()))),
                host: DrivenNet::HOST,
            }),
        }
    }

    /// A UDP socket on a port of the OS's choice, which any host's datagrams reach.
    pub(crate) fn bind(&self) -> io::Result<MapSocket> {
        match self {
            Self::Os => UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map(MapSocket::Os),
            #[cfg(test)]
            Self::Driven(net) => Ok(MapSocket::Driven(net.socket(None))),
        }
    }

    /// A TCP connection to `address`, made within `wait`.
    pub(crate) fn open(&self, address: SocketAddrV4, wait: Duration) -> io::Result<MapStream> {
        match self {
            Self::Os => TcpStream::connect_timeout(&address.into(), wait).map(MapStream::Os),
            #[cfg(test)]
            Self::Driven(net) => net.stream(address).map(MapStream::Driven),
        }
    }
}

impl MapSocket {
    /// Sends `datagram` to the peer the socket is connected to.
    pub(crate) fn send(&self, datagram: &[u8]) -> io::Result<()> {
        match self {
            Self::Os(socket) => socket.send(datagram).map(|_| ()),
            #[cfg(test)]
            Self::Driven(socket) => {
                socket.send(datagram);
                Ok(())
            }
        }
    }

    /// Sends `datagram` to `to`, from a socket connected to no peer.
    pub(crate) fn send_to(&self, datagram: &[u8], to: SocketAddr) -> io::Result<()> {
        match self {
            Self::Os(socket) => socket.send_to(datagram, to).map(|_| ()),
            #[cfg(test)]
            Self::Driven(socket) => {
                socket.send_to(datagram, to);
                Ok(())
            }
        }
    }

    /// The next datagram, read into `buffer`, awaited `wait`, which is more than zero; none when
    /// none came within it. An error is one datagram's, as the ICMP answer to a datagram sent,
    /// and the socket reads on after it.
    pub(crate) fn receive(
        &self,
        buffer: &mut [u8],
        wait: Duration,
    ) -> io::Result<Option<SocketRead>> {
        debug_assert!(
            !wait.is_zero(),
            "the OS takes a wait of zero as none at all"
        );
        match self {
            Self::Os(socket) => {
                socket.set_read_timeout(Some(wait))?;
                match socket.recv_from(buffer) {
                    Ok((len, from)) => Ok(Some(SocketRead { len, from })),
                    Err(error)
                        if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                    {
                        Ok(None)
                    }
                    Err(error) => Err(error),
                }
            }
            #[cfg(test)]
            Self::Driven(socket) => socket.receive(buffer, wait),
        }
    }

    /// Reads off up to `max` of the datagrams that wait on the socket, and of the OS's errors
    /// for the datagrams it sent, through `buffer`, without a wait.
    pub(crate) fn drain(&self, buffer: &mut [u8], max: usize) -> io::Result<()> {
        match self {
            Self::Os(socket) => {
                socket.set_nonblocking(true)?;
                for _ in 0..max {
                    if let Err(error) = socket.recv(buffer)
                        && error.kind() == ErrorKind::WouldBlock
                    {
                        break;
                    }
                }
                socket.set_nonblocking(false)
            }
            #[cfg(test)]
            Self::Driven(socket) => {
                socket.drain(max);
                Ok(())
            }
        }
    }
}

impl MapStream {
    /// Writes all of `bytes`, each write within `wait`, which is more than zero.
    pub(crate) fn write_all(&mut self, bytes: &[u8], wait: Duration) -> io::Result<()> {
        match self {
            Self::Os(stream) => {
                stream.set_write_timeout(Some(wait))?;
                stream.write_all(bytes)
            }
            #[cfg(test)]
            Self::Driven(stream) => {
                stream.write_all(bytes);
                Ok(())
            }
        }
    }

    /// Reads into `buffer` within `wait`, which is more than zero: how many bytes came, none
    /// once the peer closed the connection.
    pub(crate) fn read(&mut self, buffer: &mut [u8], wait: Duration) -> io::Result<usize> {
        match self {
            Self::Os(stream) => {
                stream.set_read_timeout(Some(wait))?;
                stream.read(buffer)
            }
            #[cfg(test)]
            Self::Driven(stream) => stream.read(buffer, wait),
        }
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    use super::*;

    /// The longest a test on the OS's sockets waits for what must come, another thread's answer
    /// or the OS's own: a guard against a hang, which a run that works never reaches, so a
    /// loaded runner fails no test by it (02-engine-core.md, A test waits for what must happen
    /// with no bound of its own).
    pub(crate) const GUARD: Duration = Duration::from_secs(10);

    /// An address of loopback no server listens on: a port bound and let go.
    pub(crate) fn closed() -> SocketAddrV4 {
        let socket = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let SocketAddr::V4(address) = socket.local_addr().unwrap() else {
            unreachable!("a socket bound to an IPv4 address keeps one")
        };
        address
    }
}
