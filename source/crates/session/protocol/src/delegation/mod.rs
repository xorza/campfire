use std::str::FromStr;

use campfire_common::Bytes32;

use crate::delegation::delegation_id::DelegationId;
use crate::delegation::delegation_tag::DelegationTag;
use crate::delegation::error::{DelegationError, ScopeError};
use crate::delegation::seed_contribution::SeedContribution;
use crate::input_hash::InputHash;
use crate::main_key::MainKey;
use crate::nostr_event::NostrEvent;
use crate::nostr_event::error::TagError;
use crate::public_key::PublicKey;
use crate::session_id::SessionId;
use crate::signer::Signer;
use crate::trimmed_text::PlayerName;

pub(crate) mod delegation_id;
pub(crate) mod delegation_tag;
pub(crate) mod error;
pub(crate) mod seed_contribution;

/// The Nostr kind of a delegation. Ephemeral, so a relay sent one by mistake does not keep it.
const KIND: u16 = 22_710;

/// What a delegation grants: its session key signs for its main key in one session on one server,
/// until it expires. It also carries the player's seed contribution, so the main key signs it,
/// and the player's name, when they set one (05-protocol-spec.md, A join carries its name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationTerms {
    pub session_key: PublicKey,
    pub server_key: PublicKey,
    pub session_id: SessionId,
    pub seed_contribution: SeedContribution,
    /// Unix seconds.
    pub expiration: u64,
    pub name: Option<PlayerName>,
}

/// A session-key delegation: a Nostr event of the delegation kind, signed by the player's main key,
/// with one tag for each term. The log holds its JSON verbatim, so a verifier links every input
/// to the player's identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delegation {
    json: String,
    id: DelegationId,
    main_key: MainKey,
    terms: DelegationTerms,
}

impl Delegation {
    /// The most bytes a delegation's JSON holds: several times what one with no content and no
    /// other tag takes. The log keeps the JSON whole, so this bounds each record that holds one.
    pub const MAX_JSON: usize = 4096;

    /// `terms` signed by `main`, the player's main key, at `created_at`, in Unix seconds.
    pub fn sign(main: &Signer, terms: &DelegationTerms, created_at: u64) -> Self {
        let tags = [
            custom(
                DelegationTag::SessionKey,
                Bytes32::new(terms.session_key.to_bytes()).to_string(),
            ),
            custom(
                DelegationTag::ServerKey,
                Bytes32::new(terms.server_key.to_bytes()).to_string(),
            ),
            custom(DelegationTag::SessionId, terms.session_id.to_string()),
            custom(
                DelegationTag::SeedContribution,
                terms.seed_contribution.to_string(),
            ),
            custom(DelegationTag::Expiration, terms.expiration.to_string()),
        ];
        let name = (terms.name.as_ref()).map(|name| custom(DelegationTag::Name, name.to_string()));
        let tags = tags.into_iter().chain(name).collect();
        let event = NostrEvent::sign(main, created_at, KIND, tags, String::new());
        Self::parse(&event.json()).expect("a signed delegation parses")
    }

    /// Reads a delegation from its event's JSON, at most `MAX_JSON` bytes and in the one spelling
    /// its event writes, checking its kind, each term's tag, the event's id and its signature, and
    /// last that each key is a point, in that order, the cheapest first, as a relay may send any
    /// event (05-protocol-spec.md, A relay is trusted for nothing). Other tags and the content
    /// are ignored.
    pub fn parse(json: &str) -> Result<Self, DelegationError> {
        if json.len() > Self::MAX_JSON {
            return Err(DelegationError::TooLong);
        }
        let event = NostrEvent::parse(json).map_err(DelegationError::NotEvent)?;
        if event.kind != KIND {
            return Err(DelegationError::WrongKind);
        }
        if event.json() != json {
            return Err(DelegationError::NotCanonical);
        }
        let bytes = |delegation_tag: DelegationTag| -> Result<[u8; 32], DelegationError> {
            let parsed = tag(&event, delegation_tag)?.parse::<Bytes32>().ok();
            parsed
                .map(Bytes32::get)
                .ok_or(DelegationError::MalformedTag(delegation_tag))
        };
        let session_key = bytes(DelegationTag::SessionKey)?;
        let server_key = bytes(DelegationTag::ServerKey)?;
        let session_id = parsed(&event, DelegationTag::SessionId)?;
        let seed_contribution = parsed(&event, DelegationTag::SeedContribution)?;
        let expiration = (event.decimal(DelegationTag::Expiration.name()))
            .map_err(|error| DelegationError::of_tag(error, DelegationTag::Expiration))?;
        let name = Self::name(&event)?;
        if !event.id_holds() {
            return Err(DelegationError::WrongId);
        }
        if !event.signature_holds() {
            return Err(DelegationError::BadSignature);
        }
        let key = |delegation_tag, bytes: [u8; 32]| {
            PublicKey::from_bytes(&bytes)
                .ok()
                .ok_or(DelegationError::MalformedTag(delegation_tag))
        };
        Ok(Self {
            json: json.to_owned(),
            id: DelegationId::new(event.id.get()),
            main_key: MainKey::new(event.pubkey.get()),
            terms: DelegationTerms {
                session_key: key(DelegationTag::SessionKey, session_key)?,
                server_key: key(DelegationTag::ServerKey, server_key)?,
                session_id,
                seed_contribution,
                expiration,
                name,
            },
        })
    }

    /// The name of its `name` tag, none of no tag; an error for one the player's name does not
    /// spell, untrimmed, too long or of a control character.
    fn name(event: &NostrEvent) -> Result<Option<PlayerName>, DelegationError> {
        let text = match event.tag(DelegationTag::Name.name()) {
            Ok(text) => text,
            Err(TagError::Missing) => return Ok(None),
            Err(error) => return Err(DelegationError::of_tag(error, DelegationTag::Name)),
        };
        let name = PlayerName::new(text)
            .ok()
            .filter(|name| name.as_str() == text);
        name.map(Some)
            .ok_or(DelegationError::MalformedTag(DelegationTag::Name))
    }

    /// The event's JSON, as the player signed it.
    pub fn json(&self) -> &str {
        &self.json
    }

    /// The event's id, which a receipt names.
    pub const fn id(&self) -> &DelegationId {
        &self.id
    }

    /// What the player's first input links to: the event id, so the chain covers the delegation.
    pub const fn chain_root(&self) -> InputHash {
        InputHash::new(*self.id.as_bytes())
    }

    /// The x-only public key of the player's Nostr identity.
    pub const fn main_key(&self) -> &MainKey {
        &self.main_key
    }

    pub const fn terms(&self) -> &DelegationTerms {
        &self.terms
    }

    /// Whether the delegation grants its session key the session `session_id` on the server
    /// `server_key`.
    pub fn check(&self, server_key: &PublicKey, session_id: &SessionId) -> Result<(), ScopeError> {
        if self.terms.server_key != *server_key {
            return Err(ScopeError::OtherServer);
        }
        if self.terms.session_id != *session_id {
            return Err(ScopeError::OtherSession);
        }
        Ok(())
    }
}

/// The tag `delegation_tag` with its one value.
fn custom(delegation_tag: DelegationTag, value: String) -> Vec<String> {
    vec![delegation_tag.name().to_owned(), value]
}

/// The one value of the tag `delegation_tag`, read as a `T`.
fn parsed<T: FromStr>(
    event: &NostrEvent,
    delegation_tag: DelegationTag,
) -> Result<T, DelegationError> {
    tag(event, delegation_tag)?
        .parse()
        .ok()
        .ok_or(DelegationError::MalformedTag(delegation_tag))
}

/// The one value of the tag `delegation_tag`.
fn tag(event: &NostrEvent, delegation_tag: DelegationTag) -> Result<&str, DelegationError> {
    (event.tag(delegation_tag.name()))
        .map_err(|error| DelegationError::of_tag(error, delegation_tag))
}

#[cfg(test)]
mod tests;
