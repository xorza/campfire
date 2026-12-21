use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::str::FromStr;

use campfire_common::{DeclaredName, MapName, PackageFingerprint, TlsKey, Version};

use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::TagError;
use crate::public_key::PublicKey;
use crate::server_listing::error::ListingError;
use crate::server_listing::listed_slot::{ListedSlot, SlotHolder};
use crate::server_listing::listing_phase::ListingPhase;
use crate::server_listing::listing_tag::ListingTag;
use crate::session_id::SessionId;
use crate::signer::Signer;
use crate::trimmed_text::PlayerName;

pub(crate) mod error;
pub(crate) mod listed_slot;
pub(crate) mod listing_phase;
pub(crate) mod listing_tag;

/// What a server lists of its session: its id, what a player joins it by, its server's address, TLS
/// key and tick rate, what the player's client must hold, the engine's release, the mode and its
/// map, how many of its player slots are open in its phase, and who holds the others
/// (05-protocol-spec.md, A listing carries a join; 05-protocol-spec.md, A listing names its
/// players).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListingFields {
    pub session_id: SessionId,
    pub address: SocketAddr,
    pub tls_key: TlsKey,
    pub tick_hz: NonZeroU32,
    pub release: Version,
    pub mode: PackageFingerprint,
    pub map: MapName,
    pub player_slots: u16,
    /// The player slots no one has taken, at most those `roster` leaves of `player_slots`.
    pub open: u16,
    pub phase: ListingPhase,
    /// The player slots a player or a bot holds, in order, each once.
    pub roster: Vec<ListedSlot>,
}

/// A server's listing of its session: a Nostr event of the listing's kind, addressable by its
/// session's id, signed by the server's key, which a join pins, and expiring by NIP-40's tag
/// (05-protocol-spec.md, A listing is an addressable event; 05-protocol-spec.md, A listing expires).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerListing {
    event: NostrEvent,
    server_key: PublicKey,
    fields: ListingFields,
    /// Unix seconds.
    expires_at: u64,
}

impl ServerListing {
    /// The listing's kind, addressable, so a relay keeps the newest of each server's session.
    pub const KIND: u16 = 32_710;

    /// How long a listing of a session that has not ended stays listed, in seconds: twice the
    /// time between two listings of a live server, so one that is lost does not unlist it.
    pub const LIFETIME_S: u64 = 600;

    /// `fields` signed by `server`, the session's server's key, at `created_at`, in Unix seconds,
    /// expiring a lifetime later. An ended session's too: a relay refuses an event that expired as
    /// it comes, so the listing of an end that expires at once would leave the last one listed.
    pub fn sign(server: &Signer, fields: &ListingFields, created_at: u64) -> Self {
        assert!(
            usize::from(fields.open) + fields.roster.len() <= usize::from(fields.player_slots),
            "a session opens and holds no more player slots than it plays: {fields:?}"
        );
        assert!(
            (fields.roster.windows(2)).all(|pair| pair[0].player_slot < pair[1].player_slot),
            "a listing names each player slot's holder once, in order: {fields:?}"
        );
        let expires_at = created_at + Self::LIFETIME_S;
        let tags = [
            (ListingTag::Session, fields.session_id.to_string()),
            (ListingTag::Mode, fields.mode.to_string()),
            (ListingTag::Expiration, expires_at.to_string()),
            (ListingTag::Address, fields.address.to_string()),
            (ListingTag::TlsKey, fields.tls_key.to_string()),
            (ListingTag::TickHz, fields.tick_hz.to_string()),
            (ListingTag::Release, fields.release.to_string()),
            (ListingTag::Map, fields.map.to_string()),
            (ListingTag::PlayerSlots, fields.player_slots.to_string()),
            (ListingTag::Open, fields.open.to_string()),
            (ListingTag::Phase, fields.phase.name().to_owned()),
        ]
        .map(|(tag, value)| vec![tag.name().to_owned(), value]);
        let roster = fields.roster.iter().map(|listed| {
            let slot = listed.player_slot.to_string();
            match &listed.holder {
                SlotHolder::Player { main, name } => {
                    let tag = [ListingTag::Player.name().to_owned(), slot, main.to_string()];
                    tag.into_iter()
                        .chain(name.as_ref().map(ToString::to_string))
                        .collect()
                }
                SlotHolder::Bot { name } => {
                    let tag = [ListingTag::Bot.name().to_owned(), slot];
                    tag.into_iter()
                        .chain(name.as_ref().map(ToString::to_string))
                        .collect()
                }
            }
        });
        let tags = tags.into_iter().chain(roster).collect();
        let event = NostrEvent::sign(server, created_at, Self::KIND, tags, String::new());
        Self::from_event(event).expect("a signed listing reads back")
    }

    /// The listing `event` holds, once its kind is the listing's, each field's tag holds one value
    /// of its format, each holder's names a player slot of the session after the last one's, and
    /// its id and signature hold, checked in that order, the cheapest first, as a relay may send
    /// any event (05-protocol-spec.md, A relay is trusted for nothing). Other tags and the
    /// content are ignored.
    pub fn from_event(event: NostrEvent) -> Result<Self, ListingError> {
        if event.kind() != Self::KIND {
            return Err(ListingError::WrongKind);
        }
        let fields = ListingFields {
            session_id: Self::parsed(&event, ListingTag::Session)?,
            address: Self::parsed(&event, ListingTag::Address)?,
            tls_key: Self::parsed(&event, ListingTag::TlsKey)?,
            tick_hz: NonZeroU32::new(Self::small(&event, ListingTag::TickHz)?)
                .ok_or(Self::malformed(ListingTag::TickHz))?,
            release: Self::parsed(&event, ListingTag::Release)?,
            mode: Self::parsed(&event, ListingTag::Mode)?,
            map: Self::parsed(&event, ListingTag::Map)?,
            player_slots: Self::small(&event, ListingTag::PlayerSlots)?,
            open: Self::small(&event, ListingTag::Open)?,
            phase: Self::parsed(&event, ListingTag::Phase)?,
            roster: Vec::new(),
        };
        let roster = Self::roster(&event, fields.player_slots)?;
        let fields = ListingFields { roster, ..fields };
        let held =
            u16::try_from(fields.roster.len()).expect("a roster names slots of 16 bits once");
        if u32::from(fields.open) + u32::from(held) > u32::from(fields.player_slots) {
            return Err(ListingError::PastSlots {
                held,
                open: fields.open,
                player_slots: fields.player_slots,
            });
        }
        let expires_at = (event.decimal(ListingTag::Expiration.name()))
            .map_err(|error| Self::tag_error(ListingTag::Expiration, error))?;
        if !event.id_holds() {
            return Err(ListingError::WrongId);
        }
        if !event.signature_holds() {
            return Err(ListingError::BadSignature);
        }
        let server_key =
            PublicKey::from_bytes(event.author().as_bytes()).map_err(|_| ListingError::NoKey)?;
        Ok(Self {
            event,
            server_key,
            fields,
            expires_at,
        })
    }

    /// The listing `json` holds, as `from_event` reads its event.
    pub fn parse(json: &str) -> Result<Self, ListingError> {
        Self::from_event(NostrEvent::parse(json).map_err(ListingError::NotEvent)?)
    }

    pub const fn event(&self) -> &NostrEvent {
        &self.event
    }

    /// The key of its server, which signed it.
    pub const fn server_key(&self) -> &PublicKey {
        &self.server_key
    }

    pub const fn fields(&self) -> &ListingFields {
        &self.fields
    }

    /// When it expires, in Unix seconds.
    pub const fn expires_at(&self) -> u64 {
        self.expires_at
    }

    /// Whether it is still listed at `now`, in Unix seconds: before it expires.
    pub const fn live(&self, now: u64) -> bool {
        now < self.expires_at
    }

    /// The holders `event`'s player and bot tags name, of a session of `player_slots`: a player's
    /// tag its slot, its main key in lowercase hex and its name if any, trimmed; a bot's its slot
    /// and its name if any.
    fn roster(event: &NostrEvent, player_slots: u16) -> Result<Vec<ListedSlot>, ListingError> {
        let mut roster: Vec<ListedSlot> = Vec::new();
        for tag in event.tags() {
            let (kind, values) = match tag.as_slice() {
                [name, values @ ..] if name == ListingTag::Player.name() => {
                    (ListingTag::Player, values)
                }
                [name, values @ ..] if name == ListingTag::Bot.name() => (ListingTag::Bot, values),
                _ => continue,
            };
            let malformed = || Self::malformed(kind);
            let (slot, holder) = match (kind, values) {
                (ListingTag::Player, [slot, main, name @ ..]) => {
                    let parsed: MainKey = main.parse().map_err(|_| malformed())?;
                    if parsed.to_string() != *main {
                        return Err(malformed());
                    }
                    let name = match name {
                        [] => None,
                        [name] => {
                            let read = PlayerName::new(name).ok();
                            let trimmed = read.filter(|read| read.as_str() == name);
                            Some(trimmed.ok_or_else(malformed)?)
                        }
                        _ => return Err(malformed()),
                    };
                    (slot, SlotHolder::Player { main: parsed, name })
                }
                (ListingTag::Bot, [slot, name @ ..]) => {
                    let name = match name {
                        [] => None,
                        [name] => Some(DeclaredName::new(name).ok_or_else(malformed)?),
                        _ => return Err(malformed()),
                    };
                    (slot, SlotHolder::Bot { name })
                }
                _ => return Err(malformed()),
            };
            let decimal =
                NostrEvent::decimal_of(slot).map_err(|error| Self::tag_error(kind, error))?;
            let player_slot = u16::try_from(decimal).map_err(|_| malformed())?;
            if player_slot >= player_slots {
                return Err(ListingError::HolderPastSlots {
                    player_slot,
                    player_slots,
                });
            }
            if roster
                .last()
                .is_some_and(|last| last.player_slot >= player_slot)
            {
                return Err(ListingError::HolderOutOfOrder { player_slot });
            }
            roster.push(ListedSlot {
                player_slot,
                holder,
            });
        }
        Ok(roster)
    }

    /// The one value of `event`'s tag `tag`, read as a `T`.
    fn parsed<T: FromStr>(event: &NostrEvent, tag: ListingTag) -> Result<T, ListingError> {
        let text = event
            .tag(tag.name())
            .map_err(|error| Self::tag_error(tag, error))?;
        text.parse().map_err(|_| Self::malformed(tag))
    }

    /// The one decimal of `event`'s tag `tag`, which a `T` holds.
    fn small<T: TryFrom<u64>>(event: &NostrEvent, tag: ListingTag) -> Result<T, ListingError> {
        let value = event
            .decimal(tag.name())
            .map_err(|error| Self::tag_error(tag, error))?;
        T::try_from(value).map_err(|_| Self::malformed(tag))
    }

    const fn tag_error(tag: ListingTag, error: TagError) -> ListingError {
        ListingError::Tag { tag, error }
    }

    const fn malformed(tag: ListingTag) -> ListingError {
        Self::tag_error(tag, TagError::Malformed)
    }
}

#[cfg(test)]
mod tests;
