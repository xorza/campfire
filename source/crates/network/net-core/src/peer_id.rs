#[cfg(feature = "reflect")]
use bevy_reflect::Reflect;
use core::fmt::{Display, Formatter};
use core::net::SocketAddr;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "reflect", derive(Reflect))]
pub enum PeerId {
    /// A peer that its link's entity names, by the entity's bits: a server's name of each
    /// client, which no other link of its app shares.
    Entity(u64),
    /// A peer that a link names by its address: a client's name of itself.
    #[cfg_attr(feature = "reflect", reflect(ignore))]
    Address(SocketAddr),
    /// The server.
    Server,
}

impl Display for PeerId {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self, f)
    }
}
