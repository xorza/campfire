//! A session over the network stack: its messages on the stack's channels, the server's and the
//! client's plugins on their links, and the servers a client runs: a singleplayer client's local
//! one, and a host's.

mod close_code;
mod events;
mod link_section;
mod local;
mod local_pace;
mod net_protocol;
mod net_vitals;
mod paced_runner;
#[cfg(feature = "internals")]
mod protocol_client;
#[cfg(feature = "hosting")]
mod session_lister;
mod sim_client;
mod sim_server;
mod udp_links;

pub use crate::close_code::CloseCode;
pub use crate::events::link_lost::{LinkLossCause, LinkLost};
pub use crate::events::orders_dropped::OrdersDropped;
pub use crate::link_section::LinkSection;
#[cfg(feature = "hosting")]
pub use crate::local::hosted_server::error::HostedServerError;
#[cfg(feature = "hosting")]
pub use crate::local::hosted_server::{HostedServer, HostedServerSetup};
pub use crate::local::local_link::LocalLink;
pub use crate::local::local_server::error::LocalServerError;
pub use crate::local::local_server::{
    LocalLobby, LocalReplay, LocalServer, LocalServerSetup, LocalSession,
};
pub use crate::local_pace::LocalPacePlugin;
pub use crate::net_protocol::{InputChannel, NetProtocolPlugin};
pub use crate::net_vitals::{NetSection, NetVitals};
pub use crate::paced_runner::PacedRunnerPlugin;
#[cfg(feature = "hosting")]
pub use crate::session_lister::SessionLister;
pub use crate::sim_client::SimClientPlugin;
pub use crate::sim_client::client_chat::ClientChat;
pub use crate::sim_client::client_console::{ClientConsole, ViewAsk, ViewRequest, VitalsRequest};
pub use crate::sim_client::join_link::{LeaveRequest, PendingJournalCommands};
pub use crate::sim_client::pending_orders::PendingOrders;
pub use crate::sim_server::input_vitals::InputSection;
pub use crate::sim_server::lobby::error::{KeepFilesError, LobbyError, LobbyOpenError};
pub use crate::sim_server::lobby::{Lobby, LobbyOpening, LobbySetup, LobbyStart};
pub use crate::sim_server::pending_replay::PendingReplay;
pub use crate::sim_server::pending_restore::{PendingRestore, UncheckedRestore};
pub use crate::sim_server::server_app_setup::{ServerAppSetup, ServerRun};
pub use crate::sim_server::server_pace::ServerPacePlugin;
pub use crate::sim_server::server_vitals::ServerVitals;
pub use crate::sim_server::session_standing::SessionStanding;
pub use crate::sim_server::sim_server_plugins::SimServerPlugins;
pub use crate::sim_server::sim_server_world::{SessionOpening, SimServerWorld, StopRequest};
pub use crate::udp_links::UdpLinks;

#[cfg(feature = "internals")]
pub mod internals {
    pub use crate::protocol_client::{ProtocolClient, ProtocolClientState};
    #[expect(
        clippy::module_name_repetitions,
        reason = "a module's world trait for tests and benches is `<Module>WorldInternals` (AGENTS.md)"
    )]
    pub use crate::sim_server::sim_server_world::internals::SimServerWorldInternals;
}
