use std::sync::Arc;

use bevy_app::AppExit;
use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::message::MessageReader;
use bevy_ecs::query::Changed;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::SystemCondition;
use bevy_ecs::system::{IntoSystem, Local, Query, Res, ResMut};
use campfire_common::ErrorReport;
use campfire_host::{ServerSetup, UnixClock};
use campfire_protocol::{ListingFields, ListingPhase, NostrWriter, ServerListing, Signer};
use tracing::warn;

use crate::sim_server::seat::Seat;
use crate::sim_server::session_standing::SessionStanding;

/// Lists the server's session: signs its listing as the session opens, each time its standing
/// changes, and again before the last one expires, and hands each to its writer, which publishes
/// the newest, as the relays' writer an app starts (08-sessions.md, A session is listed by its
/// server; 05-protocol-spec.md, A listing expires).
#[derive(Resource, Debug)]
pub struct SessionLister<W: NostrWriter> {
    writer: W,
    signer: Arc<Signer>,
    clock: UnixClock,
    /// The session's listing as it was last signed, or as it opens.
    fields: ListingFields,
    /// When the last listing was signed, in Unix seconds; none before the first.
    signed_at: Option<u64>,
    /// Whether the standing changed since the last listing.
    changed: bool,
}

impl<W: NostrWriter> SessionLister<W> {
    /// How long after a listing the lister signs it again, in seconds: half its lifetime, so one
    /// lost does not unlist the session.
    const RENEW_S: u64 = ServerListing::LIFETIME_S / 2;

    /// A lister of the session `fields` names, the standing in them the one it opens with, through
    /// `writer`, signed by the key of `server` at its clock.
    pub fn new(writer: W, fields: ListingFields, server: &ServerSetup) -> Self {
        Self {
            writer,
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
    pub fn list(mut lister: ResMut<'_, Self>, standing: Res<'_, SessionStanding>) {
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
            lister.sign(&standing, now);
        }
    }

    /// Signs the listing of `standing` at `now`, or a second after the last listing, when that is
    /// later.
    fn sign(&mut self, standing: &SessionStanding, now: u64) {
        self.fields.phase = standing.phase;
        self.fields.open = standing.open;
        self.fields.roster.clone_from(&standing.roster);
        self.publish(now);
    }

    /// Lists the session's end, of the players its last listing named, in the frame its server
    /// exits before the session ended, as a hosted session's host leaves, unless it listed
    /// nothing or already its end; its writer then sends it within its close's wait as the app
    /// drops (08-sessions.md, The host's server runs in the client).
    pub fn close(mut lister: ResMut<'_, Self>, mut exits: MessageReader<'_, '_, AppExit>) {
        if exits.read().next().is_none() {
            return;
        }
        if lister.signed_at.is_some() && lister.fields.phase != ListingPhase::Ended {
            lister.fields.phase = ListingPhase::Ended;
            lister.fields.open = 0;
            let now = lister.clock.unix_now();
            lister.publish(now);
        }
    }

    /// Whether a client took a seat, the first to, from then on through the session's end: a
    /// hosted server lists its session from then, as its host's client is the first, and no other
    /// has the listing yet.
    pub fn seated() -> impl SystemCondition<()> {
        IntoSystem::into_system(
            |mut seated: Local<'_, bool>, seats: Query<'_, '_, &Seat, Changed<Seat>>| {
                if !*seated {
                    *seated = (seats.iter()).any(|seat| {
                        matches!(
                            seat,
                            Seat::Lobby(_) | Seat::Player { .. } | Seat::Spectator(_)
                        )
                    });
                }
                *seated
            },
        )
    }

    /// Signs the listing of its fields at `now`, or a second after the last listing, when that
    /// is later, and hands it to its writer.
    fn publish(&mut self, now: u64) {
        let created_at = self.signed_at.map_or(now, |at| now.max(at + 1));
        let listing = ServerListing::sign(&self.signer, &self.fields, created_at);
        self.writer.give(listing.event().clone());
        self.signed_at = Some(created_at);
        self.changed = false;
    }
}

#[cfg(test)]
mod tests;
