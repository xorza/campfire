use std::cmp::Ordering;

use campfire_common::{PackageFingerprint, Version};
use campfire_protocol::{ListingFields, ListingPhase, NostrEvent, ServerListing, SessionId};
use secp256k1::XOnlyPublicKey;

use crate::shell::shell_maps::ShellMaps;

/// The listings the lobby holds: of each server's session the newest that the lobby takes, as a
/// relay keeps the newest of an addressable event, an ended one too, which takes the last one's
/// place until it expires; at most `MOST` sessions (05-protocol-spec.md, A listing is an addressable event;
/// 05-protocol-spec.md, A relay is trusted for nothing).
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

    /// The most events a take checks: a signature's check takes tens of microseconds, so a frame
    /// checks no more than a millisecond's.
    pub(crate) const MOST_CHECKED: usize = 16;

    /// Checks the last `MOST_CHECKED` of `events`, removed, and takes each that is a listing
    /// `offer` takes, live at `now`, in Unix seconds, and newer than the one it holds of its
    /// session, in any order, as which of two is newer is not their order; whether it took one.
    pub(crate) fn take(
        &mut self,
        events: &mut Vec<NostrEvent>,
        offer: ListingOffer<'_>,
        now: u64,
    ) -> bool {
        let mut took = false;
        let first = events.len().saturating_sub(Self::MOST_CHECKED);
        for event in events.drain(first..) {
            let Ok(listing) = ServerListing::from_event(event) else {
                continue;
            };
            if !listing.live(now) || !offer.takes(listing.fields()) {
                continue;
            }
            let key = ListingKey::of(&listing);
            match self
                .held
                .iter()
                .position(|held| ListingKey::of(held) == key)
            {
                Some(at) if Self::newer(&listing, &self.held[at]) => self.held[at] = listing,
                Some(_) => continue,
                None if self.held.len() < Self::MOST => self.held.push(listing),
                None => continue,
            }
            took = true;
        }
        took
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

    /// Whether `listing` takes the place of `held`, of its session, as a relay keeps the newer
    /// of two, and of one second the lower id (NIP-01).
    fn newer(listing: &ServerListing, held: &ServerListing) -> bool {
        let (event, held) = (listing.event(), held.event());
        match event.created_at().cmp(&held.created_at()) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => event.id() < held.id(),
        }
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
        }
    }

    /// The event of `fields` signed by the test key of `server` at `created_at`.
    pub(crate) fn event(server: u8, fields: &ListingFields, created_at: u64) -> NostrEvent {
        let signer = TestKey::signer(TestKey::of(server));
        ServerListing::sign(&signer, fields, created_at)
            .event()
            .clone()
    }
}
#[cfg(test)]
mod tests;
