use std::io::{self, ErrorKind};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use crate::error::PortMapError;
use crate::facing_socket::FacingSocket;
use crate::map_turn::MapTurn;
use crate::mapping::{MapRequest, MappedBy, Mapping};
use crate::nat_pmp_map::{NatPmpAnswer, NatPmpMap, NatPmpMapping, NatPmpReply};
use crate::pcp_map::{MapNonce, PcpMap, PcpMapReply, PcpReply, PcpResult};

/// The longest PCP message, which bounds a NAT-PMP one too (RFC 6887 §7).
const MESSAGE_MAX: usize = 1100;
const NO_EXTERNAL: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);
/// The most datagrams a request reads off the socket before it is sent: the answers that came
/// past the tries of the requests before it, one a try at most.
const STALE_MAX: usize = 64;

/// A client of a gateway's port mappings (11-net-stack/port-map.md, PCP, then NAT-PMP, then
/// UPnP-IGD): it speaks PCP, and NAT-PMP to a gateway that answers PCP with NAT-PMP's version, from
/// a socket that only the gateway's replies reach.
#[derive(Debug)]
pub(crate) struct Gateway {
    socket: UdpSocket,
    /// The address of this host on the gateway's side, which a PCP request names.
    client: Ipv4Addr,
    speaks: Speaks,
}

/// The protocol the gateway answers.
#[derive(Debug, Clone, Copy)]
enum Speaks {
    /// PCP, where `nonce` names the one mapping this client makes, in its renewals and its
    /// deletion.
    Pcp { nonce: MapNonce },
    /// NAT-PMP, as the gateway answered PCP with NAT-PMP's version: each later request speaks it.
    NatPmp,
}

impl Gateway {
    /// A client of the gateway at `gateway`, from this host's address that faces it, whose
    /// mapping `nonce` names.
    pub(crate) fn connect(gateway: SocketAddrV4, nonce: MapNonce) -> io::Result<Self> {
        let FacingSocket { socket, host } = FacingSocket::connect(gateway)?;
        Ok(Self {
            socket,
            client: host,
            speaks: Speaks::Pcp { nonce },
        })
    }

    /// Maps `request`'s port for the turn's lifetime, anew, or `renewed` again at its port
    /// outside. A PCP grant names its address outside; a NAT-PMP one does not, and `address`
    /// reads it.
    pub(crate) fn map(
        &mut self,
        request: MapRequest,
        renewed: Option<&Mapping>,
        turn: &mut MapTurn<'_>,
    ) -> Result<Mapping, PortMapError> {
        let lifetime = turn.times.lifetime;
        if let Speaks::Pcp { nonce } = self.speaks {
            let map = PcpMap {
                nonce,
                client: self.client,
                internal_port: request.internal_port,
                external: renewed.and_then(Mapping::external).unwrap_or(NO_EXTERNAL),
                lifetime,
            };
            let reply =
                self.exchange(&map.encode(), turn, |reply| Self::pcp_answer(&map, reply))?;
            match reply {
                PcpReply::Map(reply) => {
                    turn.read_epoch(reply.epoch);
                    return Self::pcp_mapping(reply);
                }
                PcpReply::NatPmpOnly { epoch } => {
                    turn.read_epoch(epoch);
                    self.speaks = Speaks::NatPmp;
                }
            }
        }
        let map = NatPmpMap {
            internal_port: request.internal_port,
            external_port: renewed.map_or(0, |mapping| mapping.external_port),
            lifetime,
        };
        let reply = self.exchange(&map.encode(), turn, |reply| {
            Self::nat_pmp_answer(&map, reply)
        })?;
        turn.read_epoch(reply.epoch);
        let granted = Self::nat_pmp_granted(reply)?;
        Ok(Mapping {
            external_port: granted.external_port,
            address: None,
            lifetime: granted.lifetime,
            by: MappedBy::NatPmp,
        })
    }

    /// The gateway's address outside, by NAT-PMP.
    pub(crate) fn address(&self, turn: &mut MapTurn<'_>) -> Result<Ipv4Addr, PortMapError> {
        let reply = self.exchange(&NatPmpMap::ADDRESS_REQUEST, turn, |reply| {
            NatPmpMap::decode_address(reply).ok()
        })?;
        turn.read_epoch(reply.epoch);
        Ok(Self::nat_pmp_granted(reply)?.address)
    }

    /// Deletes the mapping of `internal_port` by the protocol the gateway speaks, which granted
    /// the mapping it holds, as a renewal maps again by NAT-PMP once PCP says it speaks NAT-PMP
    /// alone: one request, its answer awaited `wait`, which no stop cuts short, as a deletion
    /// comes when the map stops.
    pub(crate) fn delete(&self, internal_port: u16, wait: Duration) -> Result<(), PortMapError> {
        self.read_stale()?;
        match self.speaks {
            Speaks::Pcp { nonce } => {
                let map = PcpMap {
                    nonce,
                    client: self.client,
                    internal_port,
                    external: NO_EXTERNAL,
                    lifetime: Duration::ZERO,
                };
                let reply = self
                    .ask(&map.encode(), wait, |reply| Self::pcp_answer(&map, reply))?
                    .ok_or(PortMapError::NoAnswer)?;
                match reply {
                    PcpReply::Map(reply) => Self::pcp_mapping(reply).map(|_| ()),
                    PcpReply::NatPmpOnly { .. } => Err(PortMapError::NatPmpOnly),
                }
            }
            Speaks::NatPmp => {
                let map = NatPmpMap {
                    internal_port,
                    external_port: 0,
                    lifetime: Duration::ZERO,
                };
                let reply = self
                    .ask(&map.encode(), wait, |reply| {
                        Self::nat_pmp_answer(&map, reply)
                    })?
                    .ok_or(PortMapError::NoAnswer)?;
                Self::nat_pmp_granted(reply).map(|_| ())
            }
        }
    }

    /// `datagram` as the answer to `map`: a reply that names another mapping than the request's,
    /// whether it grants or refuses, or that does not read, answers some other request. NAT-PMP's
    /// version names no request, and answers any.
    fn pcp_answer(map: &PcpMap, datagram: &[u8]) -> Option<PcpReply> {
        match PcpReply::decode(datagram).ok()? {
            PcpReply::Map(reply)
                if reply.nonce != map.nonce || reply.internal_port != map.internal_port =>
            {
                None
            }
            reply => Some(reply),
        }
    }

    /// `datagram` as the answer to `map`: a grant of another port than the request's answers
    /// some other request. A refusal is read by its header alone, and names none.
    fn nat_pmp_answer(map: &NatPmpMap, datagram: &[u8]) -> Option<NatPmpReply<NatPmpMapping>> {
        let reply = NatPmpMap::decode(datagram).ok()?;
        match reply.answer {
            NatPmpAnswer::Granted(granted) if granted.internal_port != map.internal_port => None,
            _ => Some(reply),
        }
    }

    const fn pcp_mapping(reply: PcpMapReply) -> Result<Mapping, PortMapError> {
        match reply.result {
            PcpResult::Granted { external } => Ok(Mapping {
                external_port: external.port(),
                address: Some(*external.ip()),
                lifetime: reply.lifetime,
                by: MappedBy::Pcp,
            }),
            PcpResult::Refused(refusal) => Err(PortMapError::PcpRefused {
                refusal,
                lasts: reply.lifetime,
            }),
        }
    }

    fn nat_pmp_granted<T>(reply: NatPmpReply<T>) -> Result<T, PortMapError> {
        match reply.answer {
            NatPmpAnswer::Granted(granted) => Ok(granted),
            NatPmpAnswer::Refused(refusal) => Err(PortMapError::NatPmpRefused(refusal)),
        }
    }

    /// Sends `request` once a try of the turn's, each answer awaited twice as long as the last,
    /// until `answer` takes a reply as its answer, or the map stops before a try. What the socket
    /// held before the first try answers an earlier request, and is read off first.
    fn exchange<T>(
        &self,
        request: &[u8],
        turn: &MapTurn<'_>,
        mut answer: impl FnMut(&[u8]) -> Option<T>,
    ) -> Result<T, PortMapError> {
        turn.running()?;
        self.read_stale()?;
        let mut awaited = turn.times.tries.first;
        for _ in 0..turn.times.tries.count {
            turn.running()?;
            if let Some(answer) = self.ask(request, awaited, &mut answer)? {
                return Ok(answer);
            }
            awaited *= 2;
        }
        Err(PortMapError::NoAnswer)
    }

    /// Reads off what the socket holds: the answers that came past their requests' tries, as a
    /// gateway slow to answer sends one for each try, and the OS's errors for those requests.
    fn read_stale(&self) -> Result<(), PortMapError> {
        self.socket
            .set_nonblocking(true)
            .map_err(PortMapError::Io)?;
        let mut buffer = [0; MESSAGE_MAX];
        for _ in 0..STALE_MAX {
            if let Err(error) = self.socket.recv(&mut buffer)
                && error.kind() == ErrorKind::WouldBlock
            {
                break;
            }
        }
        self.socket.set_nonblocking(false).map_err(PortMapError::Io)
    }

    /// One try: `request` sent, and the first reply within `awaited` that `answer` takes as its
    /// answer; none when none came.
    fn ask<T>(
        &self,
        request: &[u8],
        awaited: Duration,
        mut answer: impl FnMut(&[u8]) -> Option<T>,
    ) -> Result<Option<T>, PortMapError> {
        let mut buffer = [0; MESSAGE_MAX];
        self.socket.send(request).map_err(Self::fault)?;
        let deadline = Instant::now() + awaited;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            self.socket
                .set_read_timeout(Some(left))
                .map_err(PortMapError::Io)?;
            match self.socket.recv(&mut buffer) {
                Ok(len) => {
                    if let Some(answer) = answer(&buffer[..len]) {
                        return Ok(Some(answer));
                    }
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(Self::fault(error)),
            }
        }
    }

    /// A socket error as the mapping's: the ICMP answer of a port no server listens on reaches a
    /// connected socket as a refused or reset connection, as each OS names it.
    fn fault(error: io::Error) -> PortMapError {
        match error.kind() {
            ErrorKind::ConnectionRefused | ErrorKind::ConnectionReset => PortMapError::NoServer,
            _ => PortMapError::Io(error),
        }
    }
}

#[cfg(test)]
pub(crate) mod fake_gateway;

#[cfg(test)]
mod tests;
