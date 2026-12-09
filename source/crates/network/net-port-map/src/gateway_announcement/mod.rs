use std::net::Ipv4Addr;

use crate::epoch::Epoch;
use crate::nat_pmp_map::{NatPmpAnswer, NatPmpMap};
use crate::pcp_map::PcpAnnounce;

/// What a gateway sends all its hosts, unasked, at 224.0.0.1:5350: PCP's announcement that it
/// started again (RFC 6887 §14.1), or NAT-PMP's of its address outside, which it sends when it
/// starts again and when the address changes (RFC 6886 §3.2.1). Each carries the seconds since
/// the gateway started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GatewayAnnouncement {
    Pcp { epoch: u32 },
    NatPmp { epoch: u32, address: Ipv4Addr },
}

impl GatewayAnnouncement {
    /// The announcement a datagram of untrusted bytes holds, none for any other datagram.
    pub(crate) fn parse(datagram: &[u8]) -> Option<Self> {
        if datagram.first() == Some(&0) {
            let reply = NatPmpMap::decode_address(datagram).ok()?;
            let NatPmpAnswer::Granted(granted) = reply.answer else {
                return None;
            };
            return Some(Self::NatPmp {
                epoch: reply.epoch,
                address: granted.address,
            });
        }
        let PcpAnnounce { epoch } = PcpAnnounce::decode(datagram).ok()?;
        Some(Self::Pcp { epoch })
    }

    pub(crate) const fn epoch(self) -> u32 {
        match self {
            Self::Pcp { epoch } | Self::NatPmp { epoch, .. } => epoch,
        }
    }

    /// Whether the gateway lost its mappings between `earlier` and this announcement, read at
    /// `heard`'s time, each protocol by its own rule.
    pub(crate) fn lost_since(self, heard: Epoch, earlier: Epoch) -> bool {
        match self {
            Self::Pcp { .. } => heard.pcp_lost_since(earlier),
            Self::NatPmp { .. } => heard.nat_pmp_lost_since(earlier),
        }
    }
}

#[cfg(test)]
mod tests;
