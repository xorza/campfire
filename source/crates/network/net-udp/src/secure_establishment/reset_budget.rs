use core::time::Duration;

use campfire_net_core::Instant;

/// The most stateless resets a server sends in one second, each an HMAC and a send for a datagram
/// any address may make up, as RFC 9000 §10.3 lets an endpoint bound them.
pub(crate) const RESETS_PER_SECOND: u32 = 1024;

/// The stateless resets a server sent in the running second.
#[derive(Debug)]
pub(crate) struct ResetBudget {
    /// When the second that counts began.
    second: Instant,
    sent: u32,
}

impl ResetBudget {
    pub(crate) const fn new() -> Self {
        Self {
            second: Instant::ZERO,
            sent: 0,
        }
    }

    /// Whether a stateless reset may go at `now`, within `RESETS_PER_SECOND` of its second, which
    /// it then counts.
    pub(crate) fn take(&mut self, now: Instant) -> bool {
        if now.saturating_duration_since(self.second) >= Duration::from_secs(1) {
            self.second = now;
            self.sent = 0;
        }
        if self.sent >= RESETS_PER_SECOND {
            return false;
        }
        self.sent += 1;
        true
    }
}
