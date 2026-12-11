use std::io;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::map_io::{MapIo, MapSocket};
use crate::router_url::RouterUrl;
use crate::ssdp_headers::SsdpHeaders;

/// What a search asks for, one search each: a router that maps ports by UPnP-IGD, as its gateway
/// device or its WAN connection service, as `igd-next` asked.
const TARGETS: [&str; 3] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:service:WANIPConnection:1",
    "urn:schemas-upnp-org:service:WANPPPConnection:1",
];
/// The longest a router waits before it answers, in seconds, which spreads the answers of many.
const MAX_WAIT: u8 = 3;
/// The largest answer read, a datagram that fits an Ethernet frame.
const ANSWER_MAX: usize = 1500;

/// An SSDP search for a UPnP-IGD router (11-net-stack/port-map.md, A router is found by its search
/// answer or by its announcement), from a socket of its own, which reads answers until its
/// deadline.
#[derive(Debug)]
pub(crate) struct SsdpSearch {
    io: MapIo,
    socket: MapSocket,
    deadline: Instant,
    /// The errors its reads may yet give and read on: one for each datagram it sent, which the
    /// OS may answer by an error of the next read, as Windows does an ICMP error.
    errors_left: usize,
}

impl SsdpSearch {
    /// Sends the search for each target to `ssdp`, through `io`, whose answers come within
    /// `timeout`. It fails only when no search went.
    pub(crate) fn send(io: &MapIo, ssdp: SocketAddr, timeout: Duration) -> io::Result<Self> {
        let socket = io.bind()?;
        let mut failed = None;
        let mut sent = 0;
        for target in TARGETS {
            let request = format!(
                "M-SEARCH * HTTP/1.1\r\nHOST: {ssdp}\r\nMAN: \"ssdp:discover\"\r\nMX: {MAX_WAIT}\r\nST: \
                 {target}\r\n\r\n"
            );
            match socket.send_to(request.as_bytes(), ssdp) {
                Ok(()) => sent += 1,
                Err(error) => failed = Some(error),
            }
        }
        if let (0, Some(error)) = (sent, failed) {
            return Err(error);
        }
        Ok(Self {
            deadline: io.now() + timeout,
            io: io.clone(),
            socket,
            errors_left: sent,
        })
    }

    /// What is left of the search's time.
    pub(crate) fn remaining(&self) -> Duration {
        self.deadline.saturating_duration_since(self.io.now())
    }

    /// The location of the next router that answers before the deadline: an answer of success
    /// whose location is at its sender's address. None once the deadline passed, or once its
    /// reads failed past an error for each datagram it sent, as a socket whose every read fails
    /// would spin its thread to the deadline.
    pub(crate) fn next_location(&mut self) -> Option<RouterUrl> {
        let mut buffer = [0; ANSWER_MAX];
        loop {
            let remaining = self.remaining();
            if remaining.is_zero() {
                return None;
            }
            let received = match self.socket.receive(&mut buffer, remaining) {
                Ok(Some(received)) => received,
                Ok(None) => return None,
                // An error of one datagram, as an ICMP error that Windows reports on the next read,
                // ends no search; one more than its datagrams can give does.
                Err(_) => {
                    self.errors_left = self.errors_left.checked_sub(1)?;
                    continue;
                }
            };
            if let Some(location) = Self::answer(&buffer[..received.len], received.from) {
                return Some(location);
            }
        }
    }

    /// The router's location in `datagram`, which came from `from`, when it is a search's answer of
    /// success at its sender's address.
    fn answer(datagram: &[u8], from: SocketAddr) -> Option<RouterUrl> {
        SsdpHeaders::of_success(datagram)?.location_of(from)
    }
}

#[cfg(test)]
mod tests;
