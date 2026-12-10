use bevy_replicon::shared::replication::registry::ctx::WriteCtx;
use bevy_replicon::shared::replication::storage::ReplicationStorage;

/// What the write functions count of a peer's data over the app's life: each value or diff that
/// did not decode, or did not apply. It lives in Replicon's `ReplicationStorage::global`, the
/// one place a write reaches mutably: a write reads the world shared, and the storage is out of
/// the world while Replicon applies a message (11-net-stack/replication.md, A write function
/// counts a peer's faults in Replicon's storage).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReceiveFaults {
    pub(crate) undecodable_values: u64,
}

impl ReceiveFaults {
    /// Counts a value of the message `ctx` writes that did not decode.
    pub(crate) fn count_undecodable(ctx: &mut WriteCtx<'_>) {
        ctx.storage
            .global
            .get_or_default::<Self>()
            .undecodable_values += 1;
    }

    /// The faults `storage` holds; none before a write counted one.
    pub(crate) fn of(storage: &ReplicationStorage) -> Self {
        storage.global.get::<Self>().copied().unwrap_or_default()
    }
}
