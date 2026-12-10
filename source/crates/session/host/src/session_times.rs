use std::time::Duration;

use serde::{Deserialize, Serialize};

/// How long a session waits, in whole seconds: a player whose link failed keeps their player slot
/// for its grace period, by the server's real clock; a server that stops restores the session
/// within its restore window of its journal's last write. The offer gives both, so a client knows
/// how long to try again. A server sends them and a host types them, and 32 bits of seconds each
/// overflow no sum with each other or with a clock (08-sessions.md, The session's times are whole
/// seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTimes {
    grace_s: u32,
    restore_window_s: u32,
}

impl SessionTimes {
    pub const DEFAULT_GRACE_S: u32 = 60;
    pub const DEFAULT_RESTORE_WINDOW_S: u32 = 120;
    /// What a server waits unless its host says: a minute of grace, two of restore window.
    pub const DEFAULT: Self = Self::new(Self::DEFAULT_GRACE_S, Self::DEFAULT_RESTORE_WINDOW_S);

    pub const fn new(grace_s: u32, restore_window_s: u32) -> Self {
        Self {
            grace_s,
            restore_window_s,
        }
    }

    pub const fn grace(self) -> Duration {
        Duration::from_secs(self.grace_s as u64)
    }

    pub const fn restore_window(self) -> Duration {
        Duration::from_secs(self.restore_window_s as u64)
    }

    /// How long a client whose link failed tries again: the grace period and the restore window,
    /// at most 2³³ − 2 s.
    pub const fn patience(self) -> Duration {
        Duration::from_secs(self.grace_s as u64 + self.restore_window_s as u64)
    }
}
