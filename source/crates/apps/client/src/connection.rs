use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use bevy::app::App;
use bevy::ecs::entity::Entity;
use campfire_host::{ClientDir, Hosting, JoinRole, LogSeen, Os, Pace, PlayerSlotBotArg, ServerPin};
use campfire_net::{
    LocalLobby, LocalPacePlugin, LocalReplay, LocalServer, LocalServerError, LocalServerSetup,
    LocalSession, UdpLinks,
};
use campfire_net_endpoint::Endpoint;
use campfire_net_socket::{BindError, ClientSocket};
use campfire_package::ModePackages;
use campfire_sim::MatchRate;
use campfire_store::DataDirError;

use crate::client_module::WindowKeeps;
use crate::command_line::PlayedServer;
use crate::error::ClientLaunchError;

/// The server the client plays on, once it is open, with the client's data directory: a remote
/// one, by its pin and its address, or a local one, running, its data in the directory, with the
/// pace both ends follow. Dropped, a local server ends the session and publishes its log.
#[derive(Debug)]
pub(crate) enum Connection {
    Remote {
        pin: ServerPin,
        address: SocketAddr,
        data: Option<Arc<ClientDir>>,
    },
    Local {
        server: LocalServer,
        data: Arc<ClientDir>,
        pace: Arc<Pace>,
    },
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
            PlayedServer::Local {
                bots,
                options,
                player_slot_picks,
                teams,
                data,
            } => {
                let data = Self::open_dir(&data)?;
                let bots = bots
                    .iter()
                    .map(PlayerSlotBotArg::read)
                    .collect::<Result<_, _>>()?;
                let session = LocalSession::New(LocalLobby {
                    bots,
                    role,
                    options,
                    player_slot_picks,
                    teams,
                });
                Ok(Self::open_local(&data, packages, session, console)?)
            }
            PlayedServer::Replay {
                log, through, data, ..
            } => {
                let data = Self::open_dir(&data)?;
                let session = LocalSession::Replay(Box::new(LocalReplay { log: *log, through }));
                Ok(Self::open_local(&data, packages, session, console)?)
            }
        }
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
            Self::Local { data, .. } => Some(Arc::clone(data)),
        }
    }

    /// Whether the server runs on a thread of the client's process.
    pub(crate) const fn hosting(&self) -> Hosting {
        match self {
            Self::Remote { .. } => Hosting::Remote,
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
            } => WindowKeeps::Remote {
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
            Self::Local { server, .. } => server.pin(),
        }
    }

    /// Links `client`, the client entity of `app`, to the server: over the stack's sealed UDP to a
    /// remote one, which takes only the TLS key the pin names; over the sealed emulated link to a
    /// local one, whose pace the app then follows, at the session's rate, and whose link a load
    /// keeps; an error when the client's socket does not open.
    pub(crate) fn link(&mut self, app: &mut App, client: Entity) -> Result<(), BindError> {
        match self {
            Self::Remote { pin, address, .. } => {
                let socket = ClientSocket::bind(*address, UdpLinks::client(pin.tls_key))?;
                app.world_mut()
                    .entity_mut(client)
                    .insert(Endpoint::from(socket.endpoint()));
            }
            Self::Local { server, pace, .. } => {
                app.world_mut()
                    .entity_mut(client)
                    .insert(server.take_link());
                app.add_plugins(LocalPacePlugin {
                    pace: Arc::clone(pace),
                    tick_rate: MatchRate::new(server.pin().tick_hz).rate(),
                });
            }
        }
        Ok(())
    }
}
