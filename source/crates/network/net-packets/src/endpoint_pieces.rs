use core::net::SocketAddr;

use crate::endpoint_setup::EndpointSetup;
use crate::establish::{ClientEstablish, Establish, ServerEstablish};

/// What an endpoint is made of: its IO, the establishment that makes its packet sessions, its side
/// and its setup. An IO crate gives the parts, and a host builds its endpoint from them, so no IO
/// crate depends on the host (11-net-stack/packet-session.md, An IO crate gives the parts of an
/// endpoint).
#[derive(Debug)]
pub struct EndpointPieces<Io> {
    pub(crate) io: Io,
    pub(crate) side: EndpointSide,
    pub(crate) setup: EndpointSetup,
}

/// Whether an endpoint opens one packet session to its server or takes packet sessions, with the
/// establishment of that side.
#[derive(Debug)]
pub(crate) enum EndpointSide {
    Client {
        server: SocketAddr,
        establish: Box<dyn ClientEstablish>,
    },
    Server {
        establish: Box<dyn ServerEstablish>,
    },
}

impl EndpointSide {
    /// The establishment, in the calls both sides take.
    pub(crate) fn establish(&mut self) -> &mut dyn Establish {
        match self {
            Self::Client { establish, .. } => establish.as_mut(),
            Self::Server { establish } => establish.as_mut(),
        }
    }

    pub(crate) fn establish_ref(&self) -> &dyn Establish {
        match self {
            Self::Client { establish, .. } => establish.as_ref(),
            Self::Server { establish } => establish.as_ref(),
        }
    }
}

impl<Io> EndpointPieces<Io> {
    /// A client's endpoint over `io`, toward `server`, whose packet sessions `establish` makes.
    pub fn client(
        io: Io,
        server: SocketAddr,
        establish: Box<dyn ClientEstablish>,
        setup: EndpointSetup,
    ) -> Self {
        Self {
            io,
            side: EndpointSide::Client { server, establish },
            setup,
        }
    }

    /// A server's endpoint over `io`, whose packet sessions `establish` makes.
    pub fn server(io: Io, establish: Box<dyn ServerEstablish>, setup: EndpointSetup) -> Self {
        Self {
            io,
            side: EndpointSide::Server { establish },
            setup,
        }
    }
}

#[cfg(feature = "internals")]
pub(crate) mod internals {
    use campfire_net_emulator::EmulatedIo;

    use crate::emulated_wires::EmulatedWires;
    use crate::endpoint_pieces::EndpointPieces;
    use crate::endpoint_setup::EndpointSetup;
    use crate::plain_establishment::PlainEstablishment;

    impl EndpointPieces<EmulatedWires> {
        /// A client's endpoint of plain packet sessions over the emulated network's `wire`.
        pub fn plain_client(wire: EmulatedIo, setup: EndpointSetup) -> Self {
            let server = wire.remote_address();
            Self::client(
                EmulatedWires::client(wire),
                server,
                Box::new(PlainEstablishment::default()),
                setup,
            )
        }

        /// A server's endpoint of plain packet sessions over the emulated network, which takes each
        /// client's wire as its host adds it.
        pub fn plain_server(setup: EndpointSetup) -> Self {
            Self::server(
                EmulatedWires::server(),
                Box::new(PlainEstablishment::default()),
                setup,
            )
        }
    }
}
