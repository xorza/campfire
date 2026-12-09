use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4};
use std::time::Duration;

use campfire_net_core::Random;

use crate::reply_error::ReplyError;

/// PCP's version; a gateway that speaks NAT-PMP alone answers with its own, 0 (RFC 6887 §9).
const VERSION: u8 = 2;
/// The opcode a gateway announces with that it started again (RFC 6887 §14.1).
const ANNOUNCE: u8 = 0;
const MAP: u8 = 1;
/// The opcode octet's high bit, set in a reply.
const REPLY: u8 = 0x80;
const UDP: u8 = 17;
/// NAT-PMP's result code of a request whose version it does not speak (RFC 6886 §3.5).
const NAT_PMP_UNSUPPORTED_VERSION: u16 = 1;
/// The length of NAT-PMP's reply to such a request: its header.
const NAT_PMP_HEADER_LEN: usize = 8;
/// A header's length, the whole of an announcement.
const HEADER_LEN: usize = 24;
/// A MAP request's and its reply's length: the header and a body of 36 (RFC 6887 §11.1).
pub(crate) const MAP_LEN: usize = 60;

/// A PCP MAP request for a UDP port (RFC 6887 §11.1): the client at `client` asks its gateway for
/// `internal_port` outside, at `external` where it can, for `lifetime`. A lifetime of 0 deletes
/// the mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PcpMap {
    pub(crate) nonce: MapNonce,
    pub(crate) client: Ipv4Addr,
    pub(crate) internal_port: u16,
    /// The external address to suggest: `0.0.0.0:0` for none, the assigned one for a renewal.
    pub(crate) external: SocketAddrV4,
    pub(crate) lifetime: Duration,
}

/// The random value that names a mapping to its gateway, the same in its renewals and its
/// deletion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MapNonce([u8; 12]);

/// A gateway's reply to a MAP request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcpReply {
    Map(PcpMapReply),
    /// The gateway speaks NAT-PMP alone: it answered with version 0 that it does not speak the
    /// request's (RFC 6887 §9), `epoch` seconds after it started.
    NatPmpOnly {
        epoch: u32,
    },
}

/// A PCP gateway's answer to the MAP request that its nonce and internal port name, which a
/// refusal copies from the request as a grant does (RFC 6887 §11.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PcpMapReply {
    pub(crate) nonce: MapNonce,
    pub(crate) internal_port: u16,
    /// The seconds since the gateway started.
    pub(crate) epoch: u32,
    /// How long the mapping lasts, or, of a refusal, how long the gateway expects to give the
    /// same answer.
    pub(crate) lifetime: Duration,
    pub(crate) result: PcpResult,
}

/// What a gateway answered a MAP request with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcpResult {
    Granted { external: SocketAddrV4 },
    Refused(PcpRefusal),
}

/// A gateway's announcement that it started again, `epoch` seconds ago: a reply to no request,
/// of the header alone (RFC 6887 §14.1.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PcpAnnounce {
    pub(crate) epoch: u32,
}

/// The header each PCP reply starts with (RFC 6887 §7.2).
#[derive(Debug, Clone, Copy)]
struct PcpHeader {
    /// The opcode the reply answers.
    opcode: u8,
    result: u8,
    lifetime: Duration,
    epoch: u32,
}

/// Why a gateway refused a request: each result code but SUCCESS (RFC 6887 §7.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PcpRefusal {
    UnsupportedVersion,
    NotAuthorized,
    MalformedRequest,
    UnsupportedOpcode,
    UnsupportedOption,
    MalformedOption,
    NetworkFailure,
    NoResources,
    UnsupportedProtocol,
    UserExceededQuota,
    CannotProvideExternal,
    AddressMismatch,
    ExcessiveRemotePeers,
}

impl PcpMap {
    pub(crate) fn encode(&self) -> [u8; MAP_LEN] {
        let lifetime = u32::try_from(self.lifetime.as_secs())
            .expect("a mapping's lifetime fits PCP's 32 bits of seconds");
        let mut bytes = [0; MAP_LEN];
        bytes[0] = VERSION;
        bytes[1] = MAP;
        bytes[4..8].copy_from_slice(&lifetime.to_be_bytes());
        bytes[8..24].copy_from_slice(&self.client.to_ipv6_mapped().octets());
        bytes[24..36].copy_from_slice(&self.nonce.0);
        bytes[36] = UDP;
        bytes[40..42].copy_from_slice(&self.internal_port.to_be_bytes());
        bytes[42..44].copy_from_slice(&self.external.port().to_be_bytes());
        bytes[44..60].copy_from_slice(&self.external.ip().to_ipv6_mapped().octets());
        bytes
    }
}

impl MapNonce {
    /// A nonce of 12 bytes from `random`, unguessable from the OS, as RFC 6887 §11.2 asks.
    pub(crate) fn random(random: &mut Random) -> Self {
        Self(random.array())
    }
}

impl PcpReply {
    /// A gateway's reply to a MAP request, from a datagram of untrusted bytes. A refusal takes
    /// its whole body too, as it names the request it answers, and its address is not read: it is
    /// the one the request suggested.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, ReplyError> {
        if bytes.first() == Some(&0) {
            if bytes.len() < NAT_PMP_HEADER_LEN {
                return Err(ReplyError::TooShort {
                    len: bytes.len(),
                    needed: NAT_PMP_HEADER_LEN,
                });
            }
            return match u16::from_be_bytes([bytes[2], bytes[3]]) {
                NAT_PMP_UNSUPPORTED_VERSION => Ok(Self::NatPmpOnly {
                    epoch: u32_at(bytes, 4),
                }),
                code => Err(ReplyError::Result(code)),
            };
        }
        let header = PcpHeader::decode(bytes)?;
        if header.opcode != MAP {
            return Err(ReplyError::Opcode(bytes[1]));
        }
        let refusal = PcpRefusal::of(header.result)?;
        if bytes.len() < MAP_LEN {
            return Err(ReplyError::TooShort {
                len: bytes.len(),
                needed: MAP_LEN,
            });
        }
        if bytes[36] != UDP {
            return Err(ReplyError::Protocol(bytes[36]));
        }
        let mut nonce = [0; 12];
        nonce.copy_from_slice(&bytes[24..36]);
        let result = if let Some(refusal) = refusal {
            PcpResult::Refused(refusal)
        } else {
            let mut address = [0; 16];
            address.copy_from_slice(&bytes[44..60]);
            let address = Ipv6Addr::from(address)
                .to_ipv4_mapped()
                .ok_or(ReplyError::NotIpv4)?;
            PcpResult::Granted {
                external: SocketAddrV4::new(address, u16::from_be_bytes([bytes[42], bytes[43]])),
            }
        };
        Ok(Self::Map(PcpMapReply {
            nonce: MapNonce(nonce),
            internal_port: u16::from_be_bytes([bytes[40], bytes[41]]),
            epoch: header.epoch,
            lifetime: header.lifetime,
            result,
        }))
    }
}

impl PcpAnnounce {
    /// A gateway's announcement, from a datagram of untrusted bytes.
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, ReplyError> {
        let header = PcpHeader::decode(bytes)?;
        if header.opcode != ANNOUNCE {
            return Err(ReplyError::Opcode(bytes[1]));
        }
        if header.result != 0 {
            return Err(ReplyError::Result(u16::from(header.result)));
        }
        Ok(Self {
            epoch: header.epoch,
        })
    }
}

impl PcpHeader {
    fn decode(bytes: &[u8]) -> Result<Self, ReplyError> {
        let too_short = ReplyError::TooShort {
            len: bytes.len(),
            needed: HEADER_LEN,
        };
        match bytes.first() {
            Some(&VERSION) => {}
            Some(&version) => return Err(ReplyError::Version(version)),
            None => return Err(too_short),
        }
        if bytes.len() < HEADER_LEN {
            return Err(too_short);
        }
        if bytes[1] & REPLY == 0 {
            return Err(ReplyError::Opcode(bytes[1]));
        }
        Ok(Self {
            opcode: bytes[1] & !REPLY,
            result: bytes[3],
            lifetime: Duration::from_secs(u64::from(u32_at(bytes, 4))),
            epoch: u32_at(bytes, 8),
        })
    }
}

impl PcpRefusal {
    /// The refusal a result code names, none for SUCCESS.
    fn of(code: u8) -> Result<Option<Self>, ReplyError> {
        Ok(Some(match code {
            0 => return Ok(None),
            1 => Self::UnsupportedVersion,
            2 => Self::NotAuthorized,
            3 => Self::MalformedRequest,
            4 => Self::UnsupportedOpcode,
            5 => Self::UnsupportedOption,
            6 => Self::MalformedOption,
            7 => Self::NetworkFailure,
            8 => Self::NoResources,
            9 => Self::UnsupportedProtocol,
            10 => Self::UserExceededQuota,
            11 => Self::CannotProvideExternal,
            12 => Self::AddressMismatch,
            13 => Self::ExcessiveRemotePeers,
            code => return Err(ReplyError::Result(u16::from(code))),
        }))
    }
}

const fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
mod tests;
