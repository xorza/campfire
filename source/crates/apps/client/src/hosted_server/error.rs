use campfire_net_socket::BindError;
use campfire_session::LocalServerError;
use thiserror::Error;

/// Why a hosted server does not start.
#[derive(Debug, Error)]
pub(crate) enum HostedServerError {
    /// Its data directory, its key or its session does not open, as a local server's.
    #[error(transparent)]
    Open(#[from] LocalServerError),
    /// Its socket does not bind, as its port is in use.
    #[error("the hosted server's socket")]
    Bind(#[source] BindError),
}
