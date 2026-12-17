use std::sync::Arc;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{Res, ResMut};
use campfire_common::ErrorReport;
use campfire_host::{ServerSetup, UnixClock};
use campfire_net::SessionStanding;
use campfire_protocol::{ListingFields, ListingPhase, RelayUrl, ServerListing, Signer};
use campfire_relays::RelayWriter;
use tracing::warn;

/// Lists the server's session on its relays: signs its listing as the session opens, each time
/// its standing changes, and again before the last one expires, and hands each to a writer of its
/// own, which publishes the newest (08-sessions.md, A session is listed by its server; 05-protocol-spec.md, A
/// listing expires).
#[derive(Resource, Debug)]
pub(crate) struct SessionLister {
    writer: RelayWriter,
    signer: Arc<Signer>,
    clock: UnixClock,
    /// The session's listing as it was last signed, or as it opens.
    fields: ListingFields,
    /// When the last listing was signed, in Unix seconds; none before the first.
    signed_at: Option<u64>,
    /// Whether the standing changed since the last listing.
    changed: bool,
}

impl SessionLister {
    /// How long after a listing the lister signs it again, in seconds: half its lifetime, so one
    /// lost does not unlist the session.
    const RENEW_S: u64 = ServerListing::LIFETIME_S / 2;

    /// A lister of the session `fields` names, the standing in them the one it opens with, on
    /// `relays`, signed by the key of `server` at its clock.
    pub(crate) fn new(relays: Vec<RelayUrl>, fields: ListingFields, server: &ServerSetup) -> Self {
        Self {
            writer: RelayWriter::start(relays),
            signer: Arc::clone(&server.signer),
            clock: server.os.clock.clone(),
            fields,
            signed_at: None,
            changed: false,
        }
    }

    /// Signs the listing at the first frame, once `standing` changed in a second after the last
    /// listing's, and once the last is due to be renewed; logs the relays that did not take the
    /// last one. A change in the second of the last listing waits for the next, as a relay keeps
    /// of two listings of one second the one of the lower id, not the newer, and a listing signed
    /// ahead of the clock would outlive a restart's, which a relay then refuses as older; but the
    /// end, after which the server lists nothing, as it exits, takes the next second at once.
    pub(crate) fn list(mut lister: ResMut<'_, Self>, standing: Res<'_, SessionStanding>) {
        if let Some(failure) = lister.writer.take_failure() {
            let report = ErrorReport::of(&failure);
            warn!(error = %report, "the session's listing is not on every relay");
        }
        lister.changed |= standing.is_changed();
        let now = lister.clock.unix_now();
        let ended = standing.phase == ListingPhase::Ended;
        let due = lister
            .signed_at
            .is_none_or(|at| (lister.changed && (now > at || ended)) || now >= at + Self::RENEW_S);
        if due {
            lister.sign(*standing, now);
        }
    }

    /// Signs the listing of `standing` at `now`, or a second after the last listing, when that is
    /// later.
    fn sign(&mut self, standing: SessionStanding, now: u64) {
        let created_at = self.signed_at.map_or(now, |at| now.max(at + 1));
        self.fields.phase = standing.phase;
        self.fields.open = standing.open;
        let listing = ServerListing::sign(&self.signer, &self.fields, created_at);
        self.writer.give(listing.event().clone());
        self.signed_at = Some(created_at);
        self.changed = false;
    }
}

#[cfg(test)]
mod tests;
