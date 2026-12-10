use std::collections::{BTreeMap, BTreeSet};

use campfire_net_core::Instant;
use campfire_net_packets::ConnectionId;

use crate::secure_establishment::pending_handshake::{PendingHandshake, PendingKey};

/// A server's pending handshakes, by client, by the connection ID each holds, and by timer: the
/// one writer of the three, so none goes out of step with the others.
#[derive(Debug, Default)]
pub(crate) struct PendingHandshakes {
    by_client: BTreeMap<PendingKey, PendingHandshake>,
    /// The pending handshake of each connection ID one holds, which a datagram that comes before
    /// the handshake's end finds.
    by_id: BTreeMap<ConnectionId, PendingKey>,
    /// When each pending handshake's timer is due, and the handshake: a set, so a handshake that
    /// goes takes its timer with it.
    timers: BTreeSet<(Instant, PendingKey)>,
}

impl PendingHandshakes {
    pub(crate) fn len(&self) -> usize {
        self.by_client.len()
    }

    /// Holds `pending`, which no handshake of its client and none of its connection ID is.
    pub(crate) fn insert(&mut self, pending: PendingHandshake) {
        let key = pending.key();
        self.timers.insert((pending.deadline(), key));
        let held = self.by_id.insert(pending.connection_id(), key);
        debug_assert!(held.is_none(), "a connection ID has one pending handshake");
        let held = self.by_client.insert(key, pending);
        debug_assert!(held.is_none(), "a client's handshake is pending once");
    }

    /// Takes the pending handshake of `key` out, with its timer.
    pub(crate) fn take(&mut self, key: PendingKey) -> Option<PendingHandshake> {
        let pending = self.by_client.remove(&key)?;
        self.by_id.remove(&pending.connection_id());
        self.timers.remove(&(pending.deadline(), key));
        Some(pending)
    }

    /// Gives `edit` the pending handshake of `key`, and moves its timer to where `edit` left it:
    /// what `edit` returns, or none for no such handshake.
    pub(crate) fn edit<R>(
        &mut self,
        key: PendingKey,
        edit: impl FnOnce(&mut PendingHandshake) -> R,
    ) -> Option<R> {
        let pending = self.by_client.get_mut(&key)?;
        let before = pending.deadline();
        let result = edit(pending);
        let after = pending.deadline();
        if after != before {
            self.timers.remove(&(before, key));
            self.timers.insert((after, key));
        }
        Some(result)
    }

    /// The client whose pending handshake holds connection ID `id`.
    pub(crate) fn key_of(&self, id: ConnectionId) -> Option<PendingKey> {
        self.by_id.get(&id).copied()
    }

    /// The pending handshake whose timer is due first, when it is due by `now`.
    pub(crate) fn due(&self, now: Instant) -> Option<PendingKey> {
        let &(at, key) = self.timers.first()?;
        (at <= now).then_some(key)
    }

    /// When the first timer is due.
    pub(crate) fn next_deadline(&self) -> Option<Instant> {
        self.timers.first().map(|&(at, _)| at)
    }

    /// Takes every pending handshake out.
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = PendingHandshake> + use<> {
        self.by_id.clear();
        self.timers.clear();
        core::mem::take(&mut self.by_client).into_values()
    }
}
