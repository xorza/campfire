use campfire_common::NamedEnum;
use serde::{Serialize, Serializer};

/// A revision of MCP this server speaks, named by its date (02-engine-core.md, Our own MCP
/// server): those before 2026-07-28 open by the `initialize` handshake, and 2026-07-28 names
/// itself in each request's `_meta`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, NamedEnum)]
pub(crate) enum Revision {
    #[name = "2024-11-05"]
    V20241105,
    #[name = "2025-03-26"]
    V20250326,
    #[name = "2025-06-18"]
    V20250618,
    #[name = "2025-11-25"]
    V20251125,
    #[name = "2026-07-28"]
    V20260728,
}

impl Revision {
    /// The latest revision whose clients open by `initialize`, which the handshake gives a client
    /// that asks for one this server does not speak or one with no handshake.
    pub(crate) const LATEST_HANDSHAKE: Self = Self::V20251125;

    /// Whether its requests name it and the client's capabilities in their `_meta`, and its
    /// results name their type, as 2026-07-28 removed the handshake and its session.
    pub(crate) const fn stateless(self) -> bool {
        matches!(self, Self::V20260728)
    }
}

impl Serialize for Revision {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.serialize_member(serializer)
    }
}
