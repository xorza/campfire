//! The servers on a thread of a client's process: its only player's, linked in the process, and
//! its host's, which players join over the network.

#[cfg(feature = "hosting")]
pub(crate) mod hosted_server;
pub(crate) mod local_link;
pub(crate) mod local_server;
pub(crate) mod server_thread;
