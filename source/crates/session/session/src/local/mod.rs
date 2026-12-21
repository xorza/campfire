//! The servers on a thread of a client's process: its only player's, linked in the process, and
//! what its host's, which the client app composes, shares with it.

pub(crate) mod local_link;
pub(crate) mod local_server;
pub(crate) mod server_thread;
