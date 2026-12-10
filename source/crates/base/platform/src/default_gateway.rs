use std::io;
use std::net::Ipv4Addr;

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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hosts_own_routes_read_whatever_they_hold() {
        // Each OS's own table, on each runner: an address or none, never an error.
        DefaultGateway::ipv4().unwrap();
    }
}
