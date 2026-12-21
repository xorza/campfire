use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use campfire_common::PlayerSlot;
use campfire_host::{
    ClientDir, Hosting, JoinRole, LogSeen, Os, Pace, PlayerSlotBotArg, ServerPin, SharedPace,
};
use campfire_net_endpoint::{Endpoint, EndpointPlugin};
use campfire_net_port_map::PortMap;
use campfire_net_socket::{BindError, ClientSocket, UdpIo};
use campfire_package::ModePackages;
use campfire_platform::DefaultGateway;
use campfire_session::{
    LocalLobby, LocalPacePlugin, LocalReplay, LocalServer, LocalServerError, LocalServerSetup,
    LocalSession, UdpLinks,
};
use campfire_store::DataDirError;
use campfire_threads::{JoinOutcome, WorkerWatch};

use crate::client_module::WindowKeeps;
use crate::command_line::{OwnServerArgs, PlayedServer};
use crate::error::ClientLaunchError;
use crate::hosted_server::{HostedServer, HostedServerSetup};
use crate::player_settings;

/// The server the client plays on, once it is open, with the client's data directory: a remote
/// one, by its pin and its address; one the client hosts, running, its data in the directory, its
/// port forwarded while a router maps it; or a local one, running, its data in the directory, with
/// the pace both ends follow. Stopped, a hosted server ends the session and lists its end, and a
/// local server ends the session and publishes its log.
#[derive(Debug)]
pub(crate) enum Connection {
    Remote {
        pin: ServerPin,
        address: SocketAddr,
        data: Option<Arc<ClientDir>>,
    },
    Hosted {
        /// Stopped first: its links close before the port's mapping goes.
        server: HostedServer,
        port_map: Option<PortMap>,
        data: Arc<ClientDir>,
    },
    Local {
        server: LocalServer,
        data: Arc<ClientDir>,
        pace: Arc<Pace>,
    },
}

/// What a hosted session opens with: its lobby, the player slots it waits for, and its port.
#[derive(Debug)]
struct HostedLobby {
    lobby: LocalLobby,
    waits: Vec<PlayerSlot>,
    port: u16,
}

impl Connection {
    /// The server `server` names, its data directory open; a local one starts, of the mode
    /// `packages` holds, for a client of `role`, its data in that directory, at a pace of its
    /// own; an error when the directory does not open or a local server does not start.
    pub(crate) fn open(
        server: PlayedServer,
        role: JoinRole,
        packages: &Arc<ModePackages>,
        console: Option<&Arc<LogSeen>>,
    ) -> Result<Self, ClientLaunchError> {
        match server {
            PlayedServer::Remote {
                address,
                tls_key,
                key,
                tick_hz,
                data,
            } => Ok(Self::Remote {
                pin: ServerPin {
                    key,
                    tls_key,
                    tick_hz,
                },
                address,
                data: data.as_deref().map(Self::open_dir).transpose()?,
            }),
            PlayedServer::Local(server) => {
                let data = Self::open_dir(&server.data)?;
                let session = LocalSession::New(Self::lobby(server, role)?);
                Ok(Self::open_local(&data, packages, session, console)?)
            }
            PlayedServer::Hosted {
                server,
                waits,
                port,
            } => {
                let data = Self::open_dir(&server.data)?;
                let lobby = Self::lobby(server, role)?;
                Self::host(data, packages, HostedLobby { lobby, waits, port })
            }
            PlayedServer::Replay {
                log,
                source,
                through,
                data,
                ..
            } => {
                let data = Self::open_dir(&data)?;
                let replay = LocalReplay {
                    log: *log,
                    source,
                    through,
                };
                let session = LocalSession::Replay(Box::new(replay));
                Ok(Self::open_local(&data, packages, session, console)?)
            }
        }
    }

    /// The lobby `server` names, for a client of `role`; an error when a bot's orders do not
    /// read.
    fn lobby(server: OwnServerArgs, role: JoinRole) -> Result<LocalLobby, ClientLaunchError> {
        let bots = (server.bots.iter())
            .map(PlayerSlotBotArg::read)
            .collect::<Result<_, _>>()?;
        Ok(LocalLobby {
            bots,
            role,
            options: server.options,
            player_slot_picks: server.player_slot_picks,
            teams: server.teams,
        })
    }

    /// The server the client hosts of the mode `packages` holds, opening `hosted`'s lobby, its
    /// data in the client's data directory `data`, listening on its port of every interface,
    /// listed at the host's address on its LAN on the relays of the directory's settings, its port
    /// forwarded where a router maps it; an error when the host has no LAN address or the server
    /// does not start (08-sessions.md, A hosted session lists its LAN address).
    fn host(
        data: Arc<ClientDir>,
        packages: &Arc<ModePackages>,
        hosted: HostedLobby,
    ) -> Result<Self, ClientLaunchError> {
        let HostedLobby { lobby, waits, port } = hosted;
        let own = DefaultGateway::own_ipv4().map_err(ClientLaunchError::HostAddress)?;
        let own = own.ok_or(ClientLaunchError::NoHostAddress)?;
        let settings = player_settings::read(data.layout());
        let server = HostedServer::start(HostedServerSetup {
            packages: Arc::clone(packages),
            data: data.layout().local_server_dir(),
            lobby,
            waits,
            os: Os::SYSTEM,
            address: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), port),
            listed: IpAddr::V4(own),
            relays: settings.relays().to_vec(),
        })?;
        let port_map = PortMap::start(server.local_address(), "campfire");
        Ok(Self::Hosted {
            server,
            port_map,
            data,
        })
    }

    /// The local server of the mode `packages` holds, opening `session`, its data in the
    /// client's data directory `data`, at a pace of its own, answering the client's `console`
    /// when it has one.
    fn open_local(
        data: &Arc<ClientDir>,
        packages: &Arc<ModePackages>,
        session: LocalSession,
        console: Option<&Arc<LogSeen>>,
    ) -> Result<Self, LocalServerError> {
        let pace = Arc::new(Pace::default());
        let reports = data.layout().clone();
        let server = LocalServer::start(LocalServerSetup {
            packages: Arc::clone(packages),
            data: reports.local_server_dir(),
            session,
            pace: Arc::clone(&pace),
            os: Os::SYSTEM,
            reports,
            console: console.map(Arc::clone),
        })?;
        Ok(Self::Local {
            server,
            data: Arc::clone(data),
            pace,
        })
    }

    /// The client's data directory, if it has one.
    pub(crate) fn data(&self) -> Option<Arc<ClientDir>> {
        match self {
            Self::Remote { data, .. } => data.clone(),
            Self::Hosted { data, .. } | Self::Local { data, .. } => Some(Arc::clone(data)),
        }
    }

    /// Whether the server runs on a thread of the client's process as its only player's: one it
    /// hosts is as remote as any other its players join over the network.
    pub(crate) const fn hosting(&self) -> Hosting {
        match self {
            Self::Remote { .. } | Self::Hosted { .. } => Hosting::Remote,
            Self::Local { .. } => Hosting::Local,
        }
    }

    /// What a window of the match keeps: the client's data directory, if it has one, and the pace
    /// of a local match, which the player's keys set.
    pub(crate) fn keeps(&self) -> WindowKeeps {
        match self {
            Self::Remote { data: None, .. } => WindowKeeps::Nothing,
            Self::Remote {
                data: Some(data), ..
            }
            | Self::Hosted { data, .. } => WindowKeeps::Remote {
                data: data.layout().clone(),
            },
            Self::Local { data, pace, .. } => WindowKeeps::Local {
                data: data.layout().clone(),
                pace: Arc::clone(pace),
            },
        }
    }

    /// The client's data directory at `path`.
    fn open_dir(path: &Path) -> Result<Arc<ClientDir>, DataDirError> {
        ClientDir::open(path).map(Arc::new)
    }

    /// What the client pins of the server.
    pub(crate) const fn pin(&self) -> ServerPin {
        match self {
            Self::Remote { pin, .. } => *pin,
            Self::Hosted { server, .. } => server.pin(),
            Self::Local { server, .. } => server.pin(),
        }
    }

    /// The thread of its own server, of a hosted or a local match; none for a server elsewhere.
    pub(crate) fn watch(&self) -> Option<WorkerWatch> {
        match self {
            Self::Remote { .. } => None,
            Self::Hosted { server, .. } => Some(server.watch()),
            Self::Local { server, .. } => Some(server.watch()),
        }
    }

    /// Stops its own server, which then ends its session, and waits a bound for its thread, as
    /// `LocalServer::stop` does; none for a server elsewhere.
    pub(crate) fn stop(self) -> Option<JoinOutcome> {
        match self {
            Self::Remote { .. } => None,
            Self::Hosted {
                server, port_map, ..
            } => {
                let outcome = server.stop();
                drop(port_map);
                Some(outcome)
            }
            Self::Local { server, .. } => Some(server.stop()),
        }
    }

    /// Links `client`, the client entity of `app`, to the server: over the stack's sealed UDP to a
    /// remote one, which takes only the TLS key the pin names, and to one it hosts over the
    /// loopback; over the sealed emulated link to a local one, whose pause the app then follows,
    /// and whose link a load keeps; an error when the client's socket does not open.
    pub(crate) fn link(&mut self, app: &mut App, client: Entity) -> Result<(), BindError> {
        match self {
            Self::Remote { pin, address, .. } => Self::link_udp(app, client, *pin, *address)?,
            Self::Hosted { server, .. } => {
                Self::link_udp(app, client, server.pin(), server.joined_at())?;
            }
            Self::Local { server, pace, .. } => {
                server.take_link().link(app, client);
                app.insert_resource(SharedPace(Arc::clone(pace)));
                app.add_plugins(LocalPacePlugin);
            }
        }
        Ok(())
    }

    /// Links `client`, the client entity of `app`, to the server `pin` names at `address`, over
    /// the stack's sealed UDP, which takes only the pin's TLS key, and whose plugin it adds
    /// (11-net-stack/api.md, An IO is added by the crate that names it).
    fn link_udp(
        app: &mut App,
        client: Entity,
        pin: ServerPin,
        address: SocketAddr,
    ) -> Result<(), BindError> {
        let socket = ClientSocket::bind(address, UdpLinks::client(pin.tls_key))?;
        app.add_plugins(EndpointPlugin::<UdpIo>::default());
        app.world_mut()
            .entity_mut(client)
            .insert(Endpoint::from(socket.endpoint()));
        Ok(())
    }
}
