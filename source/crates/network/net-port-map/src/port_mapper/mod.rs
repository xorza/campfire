use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
#[cfg(test)]
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use campfire_common::ErrorReport;
use campfire_net_core::Random;
use campfire_platform::{DefaultGateway, SharedPort};
use tracing::{debug, info, warn};

#[cfg(test)]
use crate::driven_net::DrivenNet;
use crate::epoch::Epoch;
use crate::error::PortMapError;
use crate::gateway::Gateway;
use crate::gateway_announcement::GatewayAnnouncement;
use crate::map_io::MapIo;
use crate::map_times::MapTimes;
use crate::map_turn::MapTurn;
use crate::mapping::{MapRequest, MappedBy, Mapping};
use crate::pcp_map::MapNonce;
use crate::ssdp_announcement::SsdpAnnouncement;
use crate::upnp_gateway::{SSDP, UpnpGateway};

/// The port PCP and NAT-PMP gateways answer on (RFC 6887 §19.1, RFC 6886 §3).
const PCP_PORT: u16 = 5351;
/// Where a gateway tells all its hosts that it started again, or that its address outside
/// changed: the all-hosts group, at the port its clients listen on (RFC 6887 §14.1.3, RFC 6886
/// §3.2.1).
const GATEWAY_ANNOUNCEMENTS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 1), 5350);
/// The least wait before a renewal, as RFC 6887 §11.2.1 has renewals never less than four seconds
/// apart; it holds a gateway that grants a very short lifetime, and a host that sends the
/// gateway's announcements for it, off a loop of requests.
const RENEWAL_MIN: Duration = Duration::from_secs(4);

/// Where the map finds its gateway and its router and hears their announcements, and what it
/// reaches them through.
#[derive(Debug, Clone)]
pub(crate) enum Routes {
    /// The default gateway the OS names at each turn, and SSDP's group, on port 1900, which the
    /// map shares with the host's other listeners.
    System,
    /// A gateway, a router and the listeners of their announcements at fixed addresses of
    /// loopback, through the OS's sockets: what a test of the map's thread runs on.
    #[cfg(test)]
    At {
        pcp: SocketAddrV4,
        ssdp: SocketAddr,
        announce: SocketAddrV4,
        gateway_announce: SocketAddrV4,
    },
    /// The gateway and the router of a test's net, which no thread waits on: a test gives the
    /// mapper each announcement itself.
    #[cfg(test)]
    Driven(Arc<DrivenNet>),
}

/// The port map's logic, which its thread runs a turn at a time: a mapping of `internal_port`
/// that it renews, or maps anew when it holds none or its renewal failed, by PCP or NAT-PMP at the
/// default gateway and else by UPnP.
#[derive(Debug)]
pub(crate) struct PortMapper {
    request: MapRequest,
    routes: Routes,
    times: MapTimes,
    /// What names the map's one mapping to a PCP gateway for as long as the map lives: a gateway
    /// refuses a mapping it holds to any other nonce (11-net-stack/port-map.md, The mapping's
    /// nonce is the mapper's, and the epoch is read).
    nonce: MapNonce,
    held: Option<Held>,
    /// The last router that announced itself, which a turn maps through when no search finds a
    /// router.
    heard: Option<SsdpAnnouncement>,
    /// The default gateway's address as the last turn read it, the one source an announcement is
    /// taken from; none before a turn, or when the OS names none.
    gateway: Option<Ipv4Addr>,
    /// The gateway's time as its last reply or announcement gave it, by which its next
    /// announcement says whether it started again; none until it gave one.
    epoch: Option<Epoch>,
    /// Whether the host was told that no router maps the port, since the last mapping.
    told: bool,
    /// Where the mapping's PCP nonce, each renewal's time and each UPnP port are drawn from
    /// (11-net-stack/port-map.md, The draws come from the mapper's `Random`).
    random: Random,
}

/// A mapping and the gateway or router that granted it.
#[derive(Debug)]
struct Held {
    by: Mapper,
    mapping: Mapping,
    /// When the gateway or router last granted it.
    granted_at: Instant,
}

/// A gateway or router that maps a port.
#[derive(Debug)]
enum Mapper {
    Gateway(Gateway),
    Upnp(UpnpGateway),
}

/// Why a turn mapped no port: PCP's and NAT-PMP's error, and UPnP's.
#[derive(Debug)]
struct Unmapped {
    pmp: PortMapError,
    upnp: PortMapError,
}

impl Routes {
    /// The sockets and the clock the map reaches its gateway and its router through.
    #[cfg_attr(
        not(test),
        expect(
            clippy::missing_const_for_fn,
            reason = "a test's routes clone their net"
        )
    )]
    fn io(&self) -> MapIo {
        match self {
            Self::System => MapIo::Os,
            #[cfg(test)]
            Self::At { .. } => MapIo::Os,
            #[cfg(test)]
            Self::Driven(net) => net.io(),
        }
    }

    fn pcp(&self) -> Result<SocketAddrV4, PortMapError> {
        match self {
            Self::System => {
                let gateway = DefaultGateway::ipv4().map_err(PortMapError::Routes)?;
                let address = gateway.ok_or(PortMapError::NoGateway)?;
                Ok(SocketAddrV4::new(address, PCP_PORT))
            }
            #[cfg(test)]
            Self::At { pcp, .. } => Ok(*pcp),
            #[cfg(test)]
            Self::Driven(_) => Ok(DrivenNet::GATEWAY),
        }
    }

    const fn ssdp(&self) -> SocketAddr {
        match self {
            Self::System => SSDP,
            #[cfg(test)]
            Self::At { ssdp, .. } => *ssdp,
            #[cfg(test)]
            Self::Driven(_) => SocketAddr::V4(DrivenNet::SSDP),
        }
    }

    /// The socket that hears routers' announcements: on SSDP's port, joined to its group, beside
    /// the host's other listeners.
    pub(crate) fn router_announcements(&self) -> io::Result<UdpSocket> {
        match self {
            Self::System => {
                let SocketAddr::V4(ssdp) = SSDP else {
                    unreachable!("SSDP's group is IPv4");
                };
                Self::group(ssdp)
            }
            #[cfg(test)]
            Self::At { announce, .. } => SharedPort::bind(*announce),
            #[cfg(test)]
            Self::Driven(_) => unreachable!("no thread waits on a driven net"),
        }
    }

    /// The socket that hears the gateway's announcements, beside the host's other listeners.
    pub(crate) fn gateway_announcements(&self) -> io::Result<UdpSocket> {
        match self {
            Self::System => Self::group(GATEWAY_ANNOUNCEMENTS),
            #[cfg(test)]
            Self::At {
                gateway_announce, ..
            } => SharedPort::bind(*gateway_announce),
            #[cfg(test)]
            Self::Driven(_) => unreachable!("no thread waits on a driven net"),
        }
    }

    /// A socket on `group`'s port that is joined to it.
    fn group(group: SocketAddrV4) -> io::Result<UdpSocket> {
        let port = SharedPort::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, group.port()))?;
        port.join_multicast_v4(group.ip(), &Ipv4Addr::UNSPECIFIED)?;
        Ok(port)
    }
}

impl PortMapper {
    /// A mapper whose draws come from `random`, the mapping's nonce the first of them.
    pub(crate) fn new(
        request: MapRequest,
        routes: Routes,
        times: MapTimes,
        mut random: Random,
    ) -> Self {
        Self {
            request,
            routes,
            times,
            nonce: MapNonce::random(&mut random),
            held: None,
            heard: None,
            gateway: None,
            epoch: None,
            told: false,
            random,
        }
    }

    pub(crate) const fn routes(&self) -> &Routes {
        &self.routes
    }

    /// One turn: the mapping it holds renewed, or the port mapped anew when it holds none or the
    /// renewal failed, each grant held as the router makes it, so the map's end deletes it
    /// whether its address outside read or not. How long until the next turn: a renewal's time;
    /// when no router mapped the port, the lifetime of a PCP refusal, for which RFC 6887 §7.2 has
    /// a client expect the same answer, or else `retry`. A server started again meets such a
    /// refusal for the mapping its last run left, under that run's nonce, which forwards to the
    /// same port until it ends: so a refusal's wait is at most the lifetime the map asks for, as a
    /// router's refusal may last for years. `stop` ends the turn between two requests.
    pub(crate) fn turn(&mut self, stop: &AtomicBool) -> Duration {
        let pcp = self.routes.pcp();
        let gateway = pcp.as_ref().ok().map(|pcp| *pcp.ip());
        if gateway != self.gateway {
            // Another gateway's time says nothing of this one's.
            self.gateway = gateway;
            self.epoch = None;
        }
        let io = self.routes.io();
        let mut turn = MapTurn {
            io: &io,
            stop,
            random: &mut self.random,
            times: self.times,
            epoch: &mut self.epoch,
        };
        if let Some(held) = &mut self.held {
            let known = held.mapping.external();
            match held.renew(self.request, &mut turn) {
                Ok(()) => {
                    held.read_address(&mut turn);
                    if held.mapping.external() != known {
                        Self::announce(&held.mapping);
                    }
                    let lifetime = held.mapping.lifetime;
                    return Self::renewal(lifetime, self.draw());
                }
                Err(PortMapError::Stopped) => return Duration::ZERO,
                Err(error) => {
                    warn!(error = %ErrorReport::of(&error), "the router did not renew the server's port mapping; the port is mapped anew");
                    self.held = None;
                }
            }
        }
        let mapped =
            Self::map_by_gateway(self.request, pcp, self.nonce, &mut turn).or_else(|pmp| {
                Self::map_by_upnp(
                    self.request,
                    self.routes.ssdp(),
                    self.heard.as_ref(),
                    &mut turn,
                )
                .map_err(|upnp| Unmapped { pmp, upnp })
            });
        match mapped {
            Ok(held) => {
                let held = self.held.insert(held);
                held.read_address(&mut turn);
                Self::announce(&held.mapping);
                let lifetime = held.mapping.lifetime;
                self.told = false;
                Self::renewal(lifetime, self.draw())
            }
            Err(_) if stop.load(Ordering::SeqCst) => Duration::ZERO,
            Err(unmapped) => {
                let pmp = ErrorReport::of(&unmapped.pmp);
                let upnp = ErrorReport::of(&unmapped.upnp);
                if self.told {
                    debug!(%pmp, %upnp, "no router mapped the server's port");
                } else {
                    warn!(port = self.request.internal_port, %pmp, %upnp, "no router mapped the server's port; a player outside reaches it only through a port its host forwards");
                    self.told = true;
                }
                match unmapped.pmp {
                    PortMapError::PcpRefused { lasts, .. } => {
                        lasts.clamp(RENEWAL_MIN, self.times.lifetime.max(RENEWAL_MIN))
                    }
                    _ => self.times.retry,
                }
            }
        }
    }

    /// Takes `datagram`, which came from `from` to the routers' announcements' socket: whether it
    /// starts a turn at once, an announcement of a router at an address not heard before while no
    /// router maps the port, so a host that varies its location starts one turn at most. Each
    /// announcement replaces the one before, for the next turn. Only the default gateway's is
    /// taken, from the address the last turn read: an announcement names the host the mapper then
    /// asks over HTTP, and any host that reaches the socket could name one (11-net-stack/port-map.md,
    /// Only the gateway announces a router).
    pub(crate) fn hear_router(&mut self, datagram: &[u8], from: SocketAddr) -> bool {
        if self
            .gateway
            .is_none_or(|gateway| from.ip() != IpAddr::V4(gateway))
        {
            return false;
        }
        let Some(announcement) = SsdpAnnouncement::parse(datagram, from) else {
            return false;
        };
        let ip = |heard: &SsdpAnnouncement| *heard.location().address().ip();
        let new = self
            .heard
            .as_ref()
            .is_none_or(|heard| ip(heard) != ip(&announcement));
        self.heard = Some(announcement);
        new && self.held.is_none()
    }

    /// Takes `datagram`, which came from `from` to the gateway's announcements' socket at `now`:
    /// how long until the turn it starts, none when it starts none. It starts one when the
    /// gateway's time shows that it started again since its last reply or announcement, and so
    /// lost its mappings, or when it is the first the map hears of the gateway's time, which a
    /// gateway that maps nothing yet gives as it starts. The turn waits a time drawn of the
    /// map's `restart`, as RFC 6887 §14.1.3 spreads a gateway's clients, and comes no sooner than
    /// `RENEWAL_MIN` after the mapping's last grant. An address outside that NAT-PMP announces
    /// anew is the mapping's from then on. Only an announcement from the gateway's own address
    /// is taken, as RFC 6886 §3.2.1 has a client check it (11-net-stack/port-map.md, The
    /// mapping's nonce is the mapper's, and the epoch is read).
    pub(crate) fn hear_gateway(
        &mut self,
        datagram: &[u8],
        from: SocketAddr,
        now: Instant,
    ) -> Option<Duration> {
        if self
            .gateway
            .is_none_or(|gateway| from.ip() != IpAddr::V4(gateway))
        {
            return None;
        }
        let announcement = GatewayAnnouncement::parse(datagram)?;
        let heard = Epoch {
            seconds: announcement.epoch(),
            read_at: now,
        };
        let lost = self
            .epoch
            .is_none_or(|earlier| announcement.lost_since(heard, earlier));
        self.epoch = Some(heard);
        if !lost {
            if let (GatewayAnnouncement::NatPmp { address, .. }, Some(held)) =
                (announcement, &mut self.held)
                && held.mapping.by == MappedBy::NatPmp
                && held.mapping.address != Some(address)
            {
                held.mapping.address = Some(address);
                Self::announce(&held.mapping);
            }
            return None;
        }
        info!(
            epoch_s = heard.seconds,
            "the gateway says it started; the server's port is mapped again"
        );
        let drawn = self.times.restart * u32::from(self.draw()) / u32::from(u16::MAX);
        let earliest = self.held.as_ref().map_or(Duration::ZERO, |held| {
            (held.granted_at + RENEWAL_MIN).saturating_duration_since(now)
        });
        Some(drawn.max(earliest))
    }

    /// Deletes the mapping it holds, if any, at the server's end.
    pub(crate) fn end(&mut self) {
        let Some(held) = self.held.take() else {
            return;
        };
        let deleted = held
            .by
            .delete(self.request, &held.mapping, self.times.delete);
        if let Err(error) = deleted {
            warn!(error = %ErrorReport::of(&error), external_port = held.mapping.external_port, "the router did not delete the server's port mapping; it ends with its lifetime");
        }
    }

    /// Maps the port by PCP or NAT-PMP at the gateway the OS named, under the mapper's nonce.
    fn map_by_gateway(
        request: MapRequest,
        pcp: Result<SocketAddrV4, PortMapError>,
        nonce: MapNonce,
        turn: &mut MapTurn<'_>,
    ) -> Result<Held, PortMapError> {
        let mut gateway = Gateway::connect(turn.io, pcp?, nonce).map_err(PortMapError::Io)?;
        let mapping = gateway.map(request, None, turn)?;
        Ok(Held {
            by: Mapper::Gateway(gateway),
            mapping,
            granted_at: turn.io.now(),
        })
    }

    /// Maps the port through the router a search finds, else through the last that announced
    /// itself, whose answer a host firewall may have dropped (11-net-stack/port-map.md, A server
    /// maps its own port).
    fn map_by_upnp(
        request: MapRequest,
        ssdp: SocketAddr,
        heard: Option<&SsdpAnnouncement>,
        turn: &mut MapTurn<'_>,
    ) -> Result<Held, PortMapError> {
        turn.running()?;
        let router = match UpnpGateway::search(ssdp, turn) {
            Ok(router) => router,
            Err(PortMapError::Stopped) => return Err(PortMapError::Stopped),
            Err(searched) => match heard {
                Some(heard) => UpnpGateway::announced(heard, turn)?,
                None => return Err(searched),
            },
        };
        let mapping = router.map(request, None, turn)?;
        Ok(Held {
            by: Mapper::Upnp(router),
            mapping,
            granted_at: turn.io.now(),
        })
    }

    /// Logs where a player outside joins through `mapping`, or that another NAT stands before the
    /// router, whose own address is then private (11-net-stack/port-map.md, The address outside is
    /// logged, and a private one warns).
    fn announce(mapping: &Mapping) {
        let Some(external) = mapping.external() else {
            return;
        };
        if Self::is_public(*external.ip()) {
            info!(%external, by = ?mapping.by, "the router forwards the server's port; a player outside joins at this address");
        } else {
            warn!(%external, by = ?mapping.by, "the router forwards the server's port, but its own address is private: another NAT stands before it, and a player outside joins only if that NAT forwards the port to the router");
        }
    }

    /// Whether a router's external address is one the internet routes to: none of the private
    /// ranges of RFC 1918, carrier-grade NAT's 100.64.0.0/10 of RFC 6598, link-local, loopback or
    /// unspecified.
    const fn is_public(address: Ipv4Addr) -> bool {
        let [first, second, ..] = address.octets();
        let carrier_grade = first == 100 && second & 0xc0 == 64;
        !(address.is_private()
            || carrier_grade
            || address.is_link_local()
            || address.is_loopback()
            || address.is_unspecified())
    }

    /// When a mapping of `lifetime` is renewed: at a point between 1/2 and 5/8 of it that `draw`
    /// picks, 0 the earliest and `u16::MAX` the latest, as RFC 6887 §11.2.1 has it; never sooner
    /// than `RENEWAL_MIN`.
    fn renewal(lifetime: Duration, draw: u16) -> Duration {
        let span = u128::from(u16::MAX);
        let nanos = lifetime.as_nanos() * (4 * span + u128::from(draw)) / (8 * span);
        Duration::from_nanos(u64::try_from(nanos).expect("a renewal's time fits u64 nanoseconds"))
            .max(RENEWAL_MIN)
    }

    fn draw(&mut self) -> u16 {
        u16::from_le_bytes(self.random.array())
    }
}

impl Held {
    /// Renews the mapping, as its gateway or router grants it again, its address outside to read
    /// again.
    fn renew(&mut self, request: MapRequest, turn: &mut MapTurn<'_>) -> Result<(), PortMapError> {
        self.mapping = self.by.map(request, Some(&self.mapping), turn)?;
        self.granted_at = turn.io.now();
        Ok(())
    }

    /// Reads the mapping's address outside, which a PCP grant names already; one that does not
    /// read is logged, and the mapping is held still, for its renewal and its deletion.
    fn read_address(&mut self, turn: &mut MapTurn<'_>) {
        if self.mapping.address.is_some() {
            return;
        }
        match self.by.address(turn) {
            Ok(address) => self.mapping.address = Some(address),
            Err(PortMapError::Stopped) => {}
            Err(error) => {
                warn!(error = %ErrorReport::of(&error), external_port = self.mapping.external_port, "the router forwards the server's port, but its address outside did not read; the map renews the mapping");
            }
        }
    }
}

impl Mapper {
    fn map(
        &mut self,
        request: MapRequest,
        renewed: Option<&Mapping>,
        turn: &mut MapTurn<'_>,
    ) -> Result<Mapping, PortMapError> {
        match self {
            Self::Gateway(gateway) => gateway.map(request, renewed, turn),
            Self::Upnp(router) => router.map(request, renewed, turn),
        }
    }

    /// The address outside of a mapping whose grant named none.
    fn address(&self, turn: &mut MapTurn<'_>) -> Result<Ipv4Addr, PortMapError> {
        match self {
            Self::Gateway(gateway) => gateway.address(turn),
            Self::Upnp(router) => router.address(),
        }
    }

    /// Deletes `mapping`, which it granted for `request`: one try, which a gateway's answer is
    /// awaited `wait` for, and a router's its action's time.
    fn delete(
        &self,
        request: MapRequest,
        mapping: &Mapping,
        wait: Duration,
    ) -> Result<(), PortMapError> {
        match self {
            Self::Gateway(gateway) => gateway.delete(request.internal_port, wait),
            Self::Upnp(router) => router.delete(mapping),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
