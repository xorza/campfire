use std::error::Error;
use std::fmt;

use crate::nostr_event::NostrEvent;

/// What publishes the Nostr events it is given, off the frame that gives them, and keeps why one
/// did not reach every reader: the port a session's lister holds, so the session crate names no
/// relay's IO (11-net-stack/api.md, An IO is added by the crate that names it).
pub trait NostrWriter: fmt::Debug + Send + Sync + 'static {
    /// Why an event did not reach every reader.
    type Failure: Error + 'static;

    /// Takes `event` to publish, after those it has not sent yet.
    fn give(&self, event: NostrEvent);

    /// Why the last event that failed since the last call did not reach every reader.
    fn take_failure(&self) -> Option<Self::Failure>;
}
