use std::io;
use std::net::{Ipv4Addr, SocketAddr, UdpSocket};

use crate::os::Native;

/// The OS's IPv4 default gateway: the next hop of the default route a packet to the internet
/// takes, which PCP and NAT-PMP ask for a mapping (11-net-stack/port-map.md, PCP, then NAT-PMP,
/// then UPnP-IGD). On Linux the lowest metric's default route of `/proc/net/route`; on macOS the
/// unscoped default route of the routing table's `sysctl`, else the first scoped one; on Windows
/// the route `GetBestRoute` takes to `0.0.0.0`.
#[derive(Debug)]
pub struct DefaultGateway;

impl DefaultGateway {
    /// The gateway's address; none when the OS holds no IPv4 default route through a gateway; an
    /// error when its routes cannot be read.
    pub fn ipv4() -> io::Result<Option<Ipv4Addr>> {
        Native::default_gateway()
    }

    /// This host's address on the route to its gateway, the source the OS gives a packet sent
    /// there, as a UDP socket connected to the gateway reads it, which sends nothing: the
    /// address a LAN's other hosts reach it by (08-sessions.md, A hosted session lists its LAN
    /// address). None when the OS holds no IPv4 default route; an error when its routes cannot be
    /// read or the socket does not open.
    pub fn own_ipv4() -> io::Result<Option<Ipv4Addr>> {
        let Some(gateway) = Self::ipv4()? else {
            return Ok(None);
        };
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.connect((gateway, Self::DISCARD_PORT))?;
        match socket.local_addr()? {
            SocketAddr::V4(own) => Ok(Some(*own.ip())),
            SocketAddr::V6(_) => unreachable!("a socket bound to an IPv4 address keeps one"),
        }
    }

    /// The port of the discard service (RFC 863), which the connect of `own_ipv4` names, as a
    /// UDP connect needs one and sends nothing to it.
    const DISCARD_PORT: u16 = 9;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hosts_own_routes_read_whatever_they_hold_and_name_its_own_address_on_them() {
        // Each OS's own table, on each runner: an address or none, never an error.
        let gateway = DefaultGateway::ipv4().unwrap();
        // The host's own address is on the gateway's route: a host's, never the wildcard's or
        // the loopback's; none with no gateway.
        let own = DefaultGateway::own_ipv4().unwrap();
        assert_eq!(own.is_some(), gateway.is_some());
        if let Some(own) = own {
            assert!(!own.is_unspecified(), "{own}");
            assert!(!own.is_loopback(), "{own}");
        }
    }
}
