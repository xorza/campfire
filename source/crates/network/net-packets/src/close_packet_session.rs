use campfire_net_core::Instant;
use campfire_net_payload::AppCode;

use crate::endpoint_core::PeerKey;

/// Closes a packet session of an endpoint of any IO, as a host's handle to one packet session holds
/// it (11-net-stack/packet-session.md, A close carries its code).
pub trait ClosePacketSession: Send + Sync + core::fmt::Debug {
    /// Closes packet session `key` with `code` at `now`.
    fn close(&self, now: Instant, key: PeerKey, code: AppCode);
}
