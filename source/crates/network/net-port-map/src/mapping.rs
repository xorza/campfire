use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

/// A port a gateway maps: its port outside, its router's address outside once read, how long
/// until it is renewed, and by which protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mapping {
    pub(crate) external_port: u16,
    /// The router's address outside; none for a grant whose address did not read, which is
    /// still the router's to delete.
    pub(crate) address: Option<Ipv4Addr>,
    /// The lifetime the gateway granted; for a UPnP lease that never ends, the one asked for.
    pub(crate) lifetime: Duration,
    pub(crate) by: MappedBy,
}

/// What the map asks routers to forward: the server socket's port, at the same port outside where
/// it can, and the name the mapping goes by in a UPnP router's list of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MapRequest {
    pub(crate) internal_port: u16,
    pub(crate) name: &'static str,
}

/// The protocol a mapping was granted by, which its renewal and deletion speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MappedBy {
    Pcp,
    NatPmp,
    Upnp,
}

impl Mapping {
    /// Where a player outside reaches the port, once its address read.
    pub(crate) fn external(&self) -> Option<SocketAddrV4> {
        Some(SocketAddrV4::new(self.address?, self.external_port))
    }
}
