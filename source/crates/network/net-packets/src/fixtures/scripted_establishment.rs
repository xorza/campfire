use core::net::SocketAddr;
use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use campfire_common::{ChannelBinding, Secret};
use campfire_net_core::Instant;

use crate::connection_id::ConnectionId;
use crate::datagram_io::Datagram;
use crate::establish::{
    ClientEstablish, Establish, Established, Establishing, PathCheck, ReadCost, ServerEstablish,
};
use crate::established_route::EstablishedRoute;
use crate::protection::Protection;
use crate::stateless_reset;

/// When a scripted establishment makes a packet session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Opens {
    /// As a client connects, and as an unknown peer's first datagram comes to a server that
    /// accepts.
    #[default]
    AtOnce,
    /// At its next poll, as a handshake that takes a round trip: a server's with the datagrams
    /// that came before it, in the order they came.
    AtNextPoll,
}

/// An establishment of plain packet sessions a test scripts, of either side: what each packet
/// session it makes carries, when it makes one, whether it checks a peer's new path, and what its
/// read of a handshake's datagram costs. Unscripted, it is the plain establishment.
#[derive(Debug, Default)]
pub struct ScriptedEstablishment {
    /// The route of each packet session it makes; by address when none.
    route: Option<EstablishedRoute>,
    binding: Option<ChannelBinding>,
    opens: Opens,
    checks_paths: bool,
    cost: Option<ReadCost>,
    accepting: bool,
    /// The server a client connects to, until the poll that opens its packet session.
    connecting: Option<SocketAddr>,
    /// The datagrams of an unknown peer, until the poll that opens its packet session.
    held: Vec<Datagram>,
    received: Arc<AtomicUsize>,
}

impl ScriptedEstablishment {
    /// Routes each packet session it makes by `route`, as a server's that checks paths.
    #[must_use]
    pub fn with_route(mut self, route: ConnectionId) -> Self {
        self.route = Some(EstablishedRoute::ById(route));
        self
    }

    /// Makes each packet session a client's whose datagrams start with `prefix`, which a
    /// stateless reset that ends in `token` ends.
    #[must_use]
    pub fn with_client_route(
        mut self,
        prefix: ConnectionId,
        token: [u8; stateless_reset::TOKEN_LEN],
    ) -> Self {
        self.route = Some(EstablishedRoute::Client {
            prefix,
            reset_token: Secret::new(token),
        });
        self
    }

    /// Gives each packet session it makes `binding`, as a sealed establishment's carry their TLS
    /// packet session's.
    #[must_use]
    pub const fn with_binding(mut self, binding: ChannelBinding) -> Self {
        self.binding = Some(binding);
        self
    }

    #[must_use]
    pub const fn with_opens(mut self, opens: Opens) -> Self {
        self.opens = opens;
        self
    }

    /// Checks a peer's new path, with a challenge of eight 3s.
    #[must_use]
    pub const fn with_path_check(mut self) -> Self {
        self.checks_paths = true;
        self
    }

    /// Reads each handshake datagram at `cost`.
    #[must_use]
    pub const fn with_cost(mut self, cost: ReadCost) -> Self {
        self.cost = Some(cost);
        self
    }

    /// The count of the handshake datagrams it read, which a test keeps as it gives the
    /// establishment away.
    pub fn received(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.received)
    }

    fn established(&self, peer: SocketAddr, early: Vec<Datagram>) -> Established {
        Established {
            peer,
            local: None,
            protection: Protection::Plain,
            route: self.route.clone().unwrap_or(EstablishedRoute::ByAddress),
            binding: self.binding,
            early,
        }
    }
}

impl Establish for ScriptedEstablishment {
    fn receive(&mut self, _: Instant, _: Datagram, _: &mut Establishing) -> ReadCost {
        self.received.fetch_add(1, Ordering::Relaxed);
        self.cost.unwrap_or(ReadCost::Light)
    }

    fn poll(&mut self, _: Instant, out: &mut Establishing) {
        if let Some(server) = self.connecting.take() {
            out.established.push(self.established(server, Vec::new()));
        }
        if let Some(first) = self.held.first() {
            let peer = first.from;
            let early = core::mem::take(&mut self.held);
            out.established.push(self.established(peer, early));
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        None
    }

    fn ended(&mut self, _: &EstablishedRoute) {}

    fn abandon(&mut self, _: &mut Establishing) {
        self.accepting = false;
        self.connecting = None;
        self.held.clear();
    }
}

impl ClientEstablish for ScriptedEstablishment {
    fn connect(&mut self, _: Instant, server: SocketAddr, out: &mut Establishing) {
        match self.opens {
            Opens::AtOnce => out.established.push(self.established(server, Vec::new())),
            Opens::AtNextPoll => self.connecting = Some(server),
        }
    }
}

impl ServerEstablish for ScriptedEstablishment {
    fn unknown(&mut self, _: Instant, datagram: &Datagram, out: &mut Establishing) {
        if !self.accepting {
            return;
        }
        match self.opens {
            Opens::AtOnce => out
                .established
                .push(self.established(datagram.from, Vec::new())),
            Opens::AtNextPoll => self.held.push(datagram.clone()),
        }
    }

    fn accept(&mut self) {
        self.accepting = true;
    }

    fn path_check(&mut self) -> Option<&mut dyn PathCheck> {
        let checks_paths = self.checks_paths;
        let check: &mut dyn PathCheck = self;
        checks_paths.then_some(check)
    }
}

impl PathCheck for ScriptedEstablishment {
    fn challenge(&mut self) -> [u8; 8] {
        [3; 8]
    }
}
