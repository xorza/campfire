use campfire_common::{PackageFingerprint, Version};
use campfire_protocol::{ListingFields, ListingPhase, ServerListing, SessionId};
use secp256k1::XOnlyPublicKey;

use crate::shell::shell_maps::ShellMaps;

/// The listings the lobby holds: of each server's session the newest that the lobby takes, as a
/// relay keeps the newest of an addressable event, an ended one too, which takes the last one's
/// place until it expires; at most `MOST` sessions (05-protocol-spec.md, A listing is an
/// addressable event; 05-protocol-spec.md, A relay is trusted for nothing).
#[derive(Debug, Default)]
pub(crate) struct LobbyListings {
    held: Vec<ServerListing>,
}

/// What a listing names for the lobby to take it: the engine's own release, the mode's
/// fingerprint, and a map of the shell's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ListingOffer<'a> {
    pub(crate) mode: PackageFingerprint,
    pub(crate) maps: &'a ShellMaps,
}

/// A listed session: its server's key and its id, which a relay keys its listing by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ListingKey {
    server: XOnlyPublicKey,
    session: SessionId,
}

impl LobbyListings {
    /// The most sessions it holds: a listing of another session past them is dropped, so a relay
    /// that sends many costs the lobby no more.
    pub(crate) const MOST: usize = 256;

    /// Takes `listing` if `offer` takes it, it is live at `now`, in Unix seconds, and it is newer
    /// than the one it holds of its session, in any order, as which of two is newer is not their
    /// order; whether it took it.
    pub(crate) fn take(
        &mut self,
        listing: ServerListing,
        offer: ListingOffer<'_>,
        now: u64,
    ) -> bool {
        if !listing.live(now) || !offer.takes(listing.fields()) {
            return false;
        }
        let key = ListingKey::of(&listing);
        match (self.held.iter()).position(|held| ListingKey::of(held) == key) {
            Some(at) if listing.event().replaces(self.held[at].event()) => self.held[at] = listing,
            None if self.held.len() < Self::MOST => self.held.push(listing),
            Some(_) | None => return false,
        }
        true
    }

    /// Drops each listing that expired at `now`, in Unix seconds; whether one did.
    pub(crate) fn expire(&mut self, now: u64) -> bool {
        let held = self.held.len();
        self.held.retain(|listing| listing.live(now));
        self.held.len() != held
    }

    /// The listings of the sessions that have not ended, in no order.
    pub(crate) fn listed(&self) -> impl Iterator<Item = &ServerListing> {
        (self.held.iter()).filter(|listing| listing.fields().phase != ListingPhase::Ended)
    }

    /// The listing of the session `key`, none of one it does not list.
    pub(crate) fn get(&self, key: ListingKey) -> Option<&ServerListing> {
        self.listed().find(|listing| ListingKey::of(listing) == key)
    }
}

impl ListingOffer<'_> {
    /// Whether a listing of `fields` is one the lobby takes.
    fn takes(self, fields: &ListingFields) -> bool {
        fields.release == Version::ENGINE
            && fields.mode == self.mode
            && self.maps.named(&fields.map).is_some()
    }
}

impl ListingKey {
    /// The key of the session `listing` lists.
    pub(crate) const fn of(listing: &ServerListing) -> Self {
        Self {
            server: *listing.server_key(),
            session: listing.fields().session_id,
        }
    }
}

#[cfg(test)]
pub(crate) mod samples {
    use std::num::NonZeroU32;

    use campfire_common::{MapName, PackageFingerprint, Version};
    use campfire_net_core::TlsKey;
    use campfire_protocol::internals::TestKey;
    use campfire_protocol::{ListingFields, ListingPhase, NostrEvent, ServerListing, SessionId};

    /// The Unix seconds the samples are signed at.
    pub(crate) const SIGNED_AT: u64 = TestKey::NOW;

    /// The fingerprint of the samples' mode.
    pub(crate) const MODE: PackageFingerprint = PackageFingerprint::new([7; 32]);

    /// The fields of the session `session` on `map`, of the engine's release and the samples'
    /// mode, at `127.0.0.1:<7000 + session>`, of 30 ticks a second, waiting with `open` of its 4
    /// player slots open.
    pub(crate) fn fields(session: u8, map: &str, open: u16) -> ListingFields {
        ListingFields {
            session_id: SessionId::new([session; 32]),
            address: format!("127.0.0.1:{}", 7000 + u16::from(session))
                .parse()
                .unwrap(),
            tls_key: TlsKey::new([9; 32]),
            tick_hz: NonZeroU32::new(30).unwrap(),
            release: Version::ENGINE,
            mode: MODE,
            map: MapName::parse(map).unwrap(),
            player_slots: 4,
            open,
            phase: ListingPhase::Waiting,
            roster: Vec::new(),
        }
    }

    /// The listing of `fields` signed by the test key of `server` at `created_at`.
    pub(crate) fn listing(server: u8, fields: &ListingFields, created_at: u64) -> ServerListing {
        ServerListing::sign(&TestKey::signer(TestKey::of(server)), fields, created_at)
    }

    /// The event of `fields` signed by the test key of `server` at `created_at`.
    pub(crate) fn event(server: u8, fields: &ListingFields, created_at: u64) -> NostrEvent {
        listing(server, fields, created_at).event().clone()
    }
}
#[cfg(test)]
mod tests;
