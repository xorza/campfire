use campfire_common::{DomainHasher, HashDomain, PlayerSlot, Tick};
use serde::{Deserialize, Serialize};

use crate::delegation::delegation_id::DelegationId;
use crate::input_hash::InputHash;
use crate::input_seq::InputSeq;
use crate::player_input::PlayerInput;
use crate::server_input::InputPlace;
use crate::session_id::SessionId;
use crate::signed::{SignatureDomain, Signed};

/// Starts every input hash, so no other BLAKE3 use can produce a chain link.
const HASH_DOMAIN: HashDomain<InputHash> = HashDomain::new("campfire/input-hash/v1");
/// Starts every root of a chain a join starts, so no other BLAKE3 use can produce one.
const JOIN_DOMAIN: HashDomain<InputHash> = HashDomain::new("campfire/join-root/v1");

/// A player's input chain: the hash its next input links to, and that input's seq. The player
/// extends it with each input it sends, and the log extends its own copy with each input it
/// records, so both reach the same head, which the player's signature covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputChain {
    player_slot: PlayerSlot,
    head: InputHash,
    next_seq: InputSeq,
}

impl InputChain {
    /// A chain with no input yet: the first one links to `root`.
    pub const fn new(player_slot: PlayerSlot, root: InputHash) -> Self {
        Self {
            player_slot,
            head: root,
            next_seq: InputSeq::ZERO,
        }
    }

    /// The chain a `Join` at `place` starts for the player of `delegation`: its root is
    /// `BLAKE3(domain ‖ delegation id ‖ u64 tick ‖ u32 index)`, little-endian, of the join's
    /// place, which no other join of the log holds. A player who joins again with the same
    /// delegation so starts a chain that none of their earlier packets extends, and the host
    /// cannot log those again.
    pub fn joined(player_slot: PlayerSlot, delegation: &DelegationId, place: InputPlace) -> Self {
        let mut hasher = DomainHasher::new(JOIN_DOMAIN);
        hasher
            .update(delegation.as_bytes())
            .update(&place.tick.get().to_le_bytes())
            .update(&place.index.to_le_bytes());
        Self::new(player_slot, hasher.finish())
    }

    /// A chain whose next input is the `next_seq`th, linking to `head`: as the log holds it, for
    /// a player who takes their chain up again from there.
    pub const fn resume(player_slot: PlayerSlot, head: InputHash, next_seq: InputSeq) -> Self {
        Self {
            player_slot,
            head,
            next_seq,
        }
    }

    /// How many inputs the chain holds: the seq of its next.
    pub const fn next_seq(&self) -> InputSeq {
        self.next_seq
    }

    pub const fn player_slot(&self) -> PlayerSlot {
        self.player_slot
    }

    /// The hash of the last input, or the root before the first.
    pub const fn head(&self) -> InputHash {
        self.head
    }

    /// The player's next input, stamped for `stamp`. The head moves on to `BLAKE3(domain ‖ previous
    /// head ‖ u32 player slot ‖ u64 seq ‖ u64 stamp ‖ payload)`, little-endian, seq counting the
    /// player's inputs from 0; the payload comes last, so it needs no length.
    pub fn extend<'a>(&mut self, stamp: Tick, payload: &'a [u8]) -> PlayerInput<'a> {
        let mut hasher = DomainHasher::new(HASH_DOMAIN);
        hasher
            .update(self.head.as_bytes())
            .update(&self.player_slot.get().to_le_bytes())
            .update(&self.next_seq.get().to_le_bytes())
            .update(&stamp.get().to_le_bytes())
            .update(payload);
        self.head = hasher.finish();
        self.next_seq = self.next_seq.next();
        PlayerInput {
            player_slot: self.player_slot,
            stamp,
            payload,
        }
    }

    /// The chain head of session `session_id`, as the player's session key signs it. The chain
    /// holds at least one input: a packet ends with one.
    pub const fn signed_head(&self, session_id: SessionId) -> SignedHead<'_> {
        SignedHead {
            chain: self,
            session_id,
        }
    }
}

/// A chain's head as its player's session key signs it, after a packet, in session
/// `session_id`.
#[derive(Debug, Clone, Copy)]
pub struct SignedHead<'a> {
    pub chain: &'a InputChain,
    pub session_id: SessionId,
}

/// `domain ‖ session id ‖ u32 player slot ‖ u64 seq ‖ head`, little-endian, where seq is the last
/// input's.
impl Signed for SignedHead<'_> {
    const DOMAIN: SignatureDomain = SignatureDomain::new("campfire/input/v1");

    fn write_body(&self, message: &mut Vec<u8>) {
        let chain = self.chain;
        let seq = chain
            .next_seq
            .back(1)
            .expect("a signed chain head follows an input");
        message.extend_from_slice(self.session_id.as_bytes());
        message.extend_from_slice(&chain.player_slot.get().to_le_bytes());
        message.extend_from_slice(&seq.get().to_le_bytes());
        message.extend_from_slice(chain.head.as_bytes());
    }
}

#[cfg(feature = "internals")]
pub(crate) mod bench;

#[cfg(test)]
mod tests;
