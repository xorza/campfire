use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use bevy_app::{AppExit, Last};
use bevy_ecs::query::Changed;
use bevy_ecs::schedule::IntoScheduleConfigs;
use bevy_ecs::system::{Local, Query};
use campfire_common::PlayerSlot;
use campfire_host::{Os, ServerPin};
use campfire_net_endpoint::Endpoint;
use campfire_net_socket::ServerSocket;
use campfire_package::ModePackages;
use campfire_protocol::{ListingFields, ListingPhase, RelayUrl};
use campfire_threads::{Job, JoinOutcome, WorkerWatch};
use tracing::error;

use crate::local::hosted_server::error::HostedServerError;
use crate::local::local_server::LocalLobby;
use crate::local::local_server::opened_server::OpenedServer;
use crate::local::server_thread::ServerThread;
use crate::session_lister::SessionLister;
use crate::sim_server::seat::Seat;
use crate::sim_server::server_app_setup::{ServerAppSetup, ServerRun};
use crate::sim_server::sim_server_world::SessionOpening;
use crate::udp_links::UdpLinks;

pub(crate) mod error;

/// A session's server on a thread of its host's client, which players join over UDP, the host's
/// client among them over the loopback, at the clock's pace, its session listed on the host's
/// relays once the host's client joined, so the host takes the first player slot (08-sessions.md,
/// The host's server runs in the client). Its data directory holds what a local server's does, and
/// each start opens a new session. Stopped or dropped, it ends the session as a stop does and
/// lists its end, and its thread ends, which its holder waits a bound for.
#[derive(Debug)]
pub struct HostedServer {
    pin: ServerPin,
    /// The address its socket is bound to.
    local: SocketAddr,
    thread: ServerThread,
}

/// What a hosted server starts with.
#[derive(Debug)]
pub struct HostedServerSetup {
    pub packages: Arc<ModePackages>,
    /// Its data directory, which it holds locked while it runs.
    pub data: PathBuf,
    pub lobby: LocalLobby,
    /// The player slots past the host's whose players the match waits for.
    pub waits: Vec<PlayerSlot>,
    pub os: Os,
    /// The address its socket binds to: every interface, as a LAN's players reach it, its port
    /// the OS's choice when 0.
    pub address: SocketAddr,
    /// The host's address its listing names, at its socket's port, which players join by
    /// (08-sessions.md, A hosted session lists its LAN address).
    pub listed: IpAddr,
    /// The relays it lists its session on.
    pub relays: Vec<RelayUrl>,
}

impl HostedServer {
    /// Opens the hosted server's data directory, binds its socket and opens its session, and
    /// starts its thread. An error when the directory, its key or the session does not open, or
    /// the socket does not bind.
    pub fn start(setup: HostedServerSetup) -> Result<Self, HostedServerError> {
        let HostedServerSetup {
            packages,
            data,
            lobby,
            waits,
            os,
            address,
            listed,
            relays,
        } = setup;
        let OpenedServer { dir, server } = OpenedServer::open(&data, &packages, os)?;
        // The socket binds before the session opens, so a port in use leaves no session behind.
        let socket = ServerSocket::bind(address, UdpLinks::server(&server.signer))
            .map_err(HostedServerError::Bind)?;
        let local = socket.local_address();
        let tls_key = socket.tls_key().expect("a raw key's identity");
        let lobby = lobby.open(&waits, &packages, &server, &dir)?;
        let terms = lobby.terms();
        let player_slots =
            u32::try_from(terms.player_slots.len()).expect("a session's player slots fit u32");
        let seats = player_slots
            .checked_add(lobby.checked().visibility.max_spectators())
            .and_then(NonZeroU32::new)
            .expect("a session's seats fit u32, one at least");
        let fields = ListingFields {
            session_id: terms.session_id(),
            address: SocketAddr::new(listed, local.port()),
            tls_key,
            tick_hz: terms.tick_hz,
            release: terms.release,
            mode: terms.mode,
            map: terms.map.clone(),
            player_slots: u16::try_from(terms.player_slots.len())
                .expect("a session's player slots fit 16 bits"),
            open: 0,
            phase: ListingPhase::Waiting,
            roster: Vec::new(),
        };
        let lister = SessionLister::new(relays, fields, &server);
        let pin = ServerPin {
            key: server.signer.public_key(),
            tls_key,
            tick_hz: terms.tick_hz,
        };
        let admission = UdpLinks::admission(seats, server.times.grace());
        let opening = SessionOpening::New(Box::new(lobby));
        let session = opening.span();
        let stop = Arc::new(AtomicBool::new(false));
        let setup = ServerAppSetup {
            opening,
            data: dir,
            endpoint: Endpoint::from(socket.endpoint(admission)),
            run: ServerRun::Hosted {
                stop: Arc::clone(&stop),
            },
        };
        let thread = ServerThread::start(Job::HostedServer, stop, move || {
            let _session = session.entered();
            let mut app = setup.build();
            app.insert_resource(lister);
            app.add_systems(
                Last,
                (
                    SessionLister::list.run_if(Self::host_joined),
                    SessionLister::close,
                )
                    .chain(),
            );
            if let AppExit::Error(code) = app.run() {
                error!(code = code.get(), "the hosted server stopped with an error");
            }
        });
        Ok(Self { pin, local, thread })
    }

    /// Whether the host's client joined, the first to, as no other client has the listing yet;
    /// from then on, through the session's end.
    fn host_joined(
        mut joined: Local<'_, bool>,
        seats: Query<'_, '_, &Seat, Changed<Seat>>,
    ) -> bool {
        if !*joined {
            *joined = (seats.iter()).any(|seat| {
                matches!(
                    seat,
                    Seat::Lobby(_) | Seat::Player { .. } | Seat::Spectator(_)
                )
            });
        }
        *joined
    }

    /// What its clients pin: the server's key, its TLS key and its tick rate.
    pub const fn pin(&self) -> ServerPin {
        self.pin
    }

    /// The address its socket is bound to, which a port map forwards.
    pub const fn local_address(&self) -> SocketAddr {
        self.local
    }

    /// The address its host's client joins by: the loopback, at its socket's port.
    pub const fn joined_at(&self) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), self.local.port())
    }

    /// A watch of the server's thread, which ends before a stop only as the server fails or its
    /// session ends by itself.
    pub fn watch(&self) -> WorkerWatch {
        self.thread.watch()
    }

    /// Asks the server to stop, as a drop does, and waits for its thread as `ServerThread::stop`
    /// does: joined, its session's log is published or its failure logged.
    pub fn stop(self) -> JoinOutcome {
        self.thread.stop()
    }
}

#[cfg(test)]
mod tests;
