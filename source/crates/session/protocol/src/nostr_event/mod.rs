use std::borrow::Cow;
use std::cmp::Ordering;

use campfire_codec::Json;
use campfire_common::Bytes32;
use secp256k1::XOnlyPublicKey;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::event_id::EventId;
use crate::nostr_event::error::{EventError, TagError};
use crate::signature::Signature;
use crate::signer::Signer;
use crate::verifier::Verifier;

pub(crate) mod error;

/// A Nostr event as NIP-01 gives it: its id, the SHA-256 of the array of its other fields but the
/// signature; its author's x-only key; its time in Unix seconds; its kind; its tags, each a name
/// and its values; its content; and the author's BIP-340 signature over the id. Its JSON is the
/// one spelling it writes, the fields in NIP-01's order with no space between tokens and each
/// text escaped as `codec`'s JSON escapes it, which is the spelling `nostr` 0.45 writes and the
/// one its id hashes; as a delegation's and a server's listing are (05-protocol-spec.md, Session
/// key delegation; 05-protocol-spec.md, A listing is an addressable event). It serializes as that object, so
/// a relay's message carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NostrEvent {
    pub(crate) id: EventId,
    pub(crate) pubkey: Bytes32,
    pub(crate) created_at: u64,
    pub(crate) kind: u16,
    pub(crate) tags: Vec<Vec<String>>,
    pub(crate) content: String,
    pub(crate) sig: Signature,
}

/// An event's JSON object, its keys in NIP-01's order, its keys and its signature as hex.
#[derive(Debug, Serialize, Deserialize)]
struct EventText<'a> {
    id: Cow<'a, str>,
    pubkey: Cow<'a, str>,
    created_at: u64,
    kind: u16,
    tags: Cow<'a, [Vec<String>]>,
    content: Cow<'a, str>,
    sig: Cow<'a, str>,
}

/// The hex digits of a signature: two 32-byte halves.
const SIG_HEX_LEN: usize = 128;

impl NostrEvent {
    /// The event of `kind` with `tags` and `content` that `signer`'s key writes at `created_at`, in
    /// Unix seconds: its id hashed, and signed.
    pub fn sign(
        signer: &Signer,
        created_at: u64,
        kind: u16,
        tags: Vec<Vec<String>>,
        content: String,
    ) -> Self {
        let pubkey = Bytes32::new(signer.public_key().to_byte_array());
        let id = Self::id_of(&pubkey, created_at, kind, &tags, &content);
        let sig = signer.sign_event_id(id.as_bytes());
        Self {
            id,
            pubkey,
            created_at,
            kind,
            tags,
            content,
            sig,
        }
    }

    /// The event `json` holds, its hex read in either case. Malformed for a text that is no JSON
    /// object of an event's fields and types; invalid for a key or a signature that is not hex of
    /// its length, or a tag of no name.
    pub fn parse(json: &str) -> Result<Self, EventError> {
        let text: EventText<'static> = Json::parse(json).map_err(|_| EventError::Malformed)?;
        Self::read(text)
    }

    /// The event `text` writes; invalid as `parse` says.
    fn read(text: EventText<'_>) -> Result<Self, EventError> {
        let id = Self::hex32(&text.id).ok_or(EventError::Invalid)?;
        let pubkey = Self::hex32(&text.pubkey).ok_or(EventError::Invalid)?;
        let sig = Self::signature(&text.sig).ok_or(EventError::Invalid)?;
        if text.tags.iter().any(Vec::is_empty) {
            return Err(EventError::Invalid);
        }
        Ok(Self {
            id: EventId::new(id.get()),
            pubkey,
            created_at: text.created_at,
            kind: text.kind,
            tags: text.tags.into_owned(),
            content: text.content.into_owned(),
            sig,
        })
    }

    /// Its JSON, in its one spelling.
    pub fn json(&self) -> String {
        Json::write(self)
    }

    pub const fn id(&self) -> &EventId {
        &self.id
    }

    /// Its author's x-only key, as it writes it.
    pub const fn author(&self) -> &Bytes32 {
        &self.pubkey
    }

    /// Its time, in Unix seconds.
    pub const fn created_at(&self) -> u64 {
        self.created_at
    }

    pub const fn kind(&self) -> u16 {
        self.kind
    }

    /// Its tags, each a name and its values.
    pub fn tags(&self) -> &[Vec<String>] {
        &self.tags
    }

    pub fn content(&self) -> &str {
        &self.content
    }

    /// Whether it takes the place of `held`, an event of its author's of the same address, as a
    /// relay keeps the newer of two, and of one second the lower id (NIP-01).
    pub fn replaces(&self, held: &Self) -> bool {
        match self.created_at.cmp(&held.created_at) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => self.id < held.id,
        }
    }

    /// Whether its id is the hash of its fields.
    pub fn id_holds(&self) -> bool {
        let id = Self::id_of(
            &self.pubkey,
            self.created_at,
            self.kind,
            &self.tags,
            &self.content,
        );
        id == self.id
    }

    /// Whether its signature is its author's over its id; never for an author's key that is no
    /// curve point.
    pub fn signature_holds(&self) -> bool {
        let Ok(key) = XOnlyPublicKey::from_byte_array(*self.pubkey.as_bytes()) else {
            return false;
        };
        Verifier::new().verifies_message(&self.sig, &key, self.id.as_bytes())
    }

    /// The one value of its tag `name`.
    pub(crate) fn tag(&self, name: &str) -> Result<&str, TagError> {
        let mut found = None;
        for tag in &self.tags {
            let [tag_name, values @ ..] = tag.as_slice() else {
                continue;
            };
            if tag_name != name {
                continue;
            }
            let [value] = values else {
                return Err(TagError::Malformed);
            };
            if found.replace(value.as_str()).is_some() {
                return Err(TagError::Repeated);
            }
        }
        found.ok_or(TagError::Missing)
    }

    /// The one value of its tag `name`, in the one decimal spelling `to_string` writes: no sign
    /// and no leading zero, so each value has one event and one id.
    pub(crate) fn decimal(&self, name: &str) -> Result<u64, TagError> {
        Self::decimal_of(self.tag(name)?)
    }

    /// The decimal `text` writes in its one spelling, of no sign and no leading zero.
    pub(crate) fn decimal_of(text: &str) -> Result<u64, TagError> {
        let canonical = text == "0"
            || (text.starts_with(|first: char| first.is_ascii_digit() && first != '0')
                && text.bytes().all(|byte| byte.is_ascii_digit()));
        (canonical.then(|| text.parse().ok()).flatten()).ok_or(TagError::Malformed)
    }

    /// NIP-01's id: the SHA-256 of `[0, pubkey, created_at, kind, tags, content]` as JSON, its key
    /// as hex.
    fn id_of(
        pubkey: &Bytes32,
        created_at: u64,
        kind: u16,
        tags: &[Vec<String>],
        content: &str,
    ) -> EventId {
        let fields = (0_u8, pubkey.to_string(), created_at, kind, tags, content);
        EventId::of(Json::write(&fields).as_bytes())
    }

    /// The 32 bytes the 64 hex digits `text` write, in either case.
    fn hex32(text: &str) -> Option<Bytes32> {
        text.to_ascii_lowercase().parse().ok()
    }

    /// The signature the 128 hex digits `text` write, in either case.
    fn signature(text: &str) -> Option<Signature> {
        if text.len() != SIG_HEX_LEN || !text.is_ascii() {
            return None;
        }
        let (r, s) = text.split_at(SIG_HEX_LEN / 2);
        let [r, s] = [Self::hex32(r)?, Self::hex32(s)?];
        let mut bytes = [0; 64];
        bytes[..32].copy_from_slice(r.as_bytes());
        bytes[32..].copy_from_slice(s.as_bytes());
        Some(Signature::from_bytes(bytes))
    }

    /// The two halves of `sig`, `R.x` and `s`.
    fn halves(sig: Signature) -> [Bytes32; 2] {
        let bytes = sig.to_bytes();
        let half = |at: usize| Bytes32::new(bytes[at..at + 32].try_into().expect("32 bytes"));
        [half(0), half(32)]
    }
}

/// Its JSON object, in its one spelling.
impl Serialize for NostrEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let [r, s] = Self::halves(self.sig);
        EventText {
            id: Cow::Owned(self.id.to_string()),
            pubkey: Cow::Owned(self.pubkey.to_string()),
            created_at: self.created_at,
            kind: self.kind,
            tags: Cow::Borrowed(&self.tags),
            content: Cow::Borrowed(&self.content),
            sig: Cow::Owned(format!("{r}{s}")),
        }
        .serialize(serializer)
    }
}

/// An event's JSON object, as `parse` reads it; its id and signature unchecked, as `parse`'s.
impl<'de> Deserialize<'de> for NostrEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read(EventText::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests;
