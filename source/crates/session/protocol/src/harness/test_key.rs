use std::array;

use secp256k1::Keypair;

use crate::delegation::{Delegation, DelegationTerms};
use crate::entropy::Entropy;
use crate::public_key::PublicKey;
use crate::seed_chain::SeedChain;
use crate::seed_chain::segment_count::SegmentCount;
use crate::signer::Signer;

/// The tests' fixed identities: the key of one byte repeated, the keys of the tests' server, of
/// each player and of each spectator, the time they sign at, and the server's seed chain.
#[derive(Debug)]
pub struct TestKey;

/// A test player's keys: the main key that names them, and the session key it delegates to.
#[derive(Debug, Clone, Copy)]
pub struct PlayerKeys {
    pub main: Keypair,
    pub session: Keypair,
}

impl TestKey {
    /// The byte the key of the tests' servers repeats.
    const SERVER: u8 = 41;
    /// The players `player` gives keys to: as many as a game of the most sides plays, fifteen past
    /// its neutral one, and one more.
    pub const PLAYERS: u32 = 16;
    /// The Unix time, in seconds, every test signs at and its clocks start from.
    pub const NOW: u64 = 1_700_000_000;

    /// The key whose secret is 32 bytes of `byte`: every byte but 0 and 255 gives one, as 32
    /// bytes of 255 pass the curve's order.
    pub fn of(byte: u8) -> Keypair {
        Keypair::from_secret_bytes([byte; 32]).expect("a secret key below the order")
    }

    /// The key whose secret is 32 bytes of 1 but its last two, `n` big-endian: one for each of
    /// 65,536 numbers, where `of` gives 254.
    pub fn numbered(n: u16) -> Keypair {
        let mut secret = [1; 32];
        secret[30..].copy_from_slice(&n.to_be_bytes());
        Keypair::from_secret_bytes(secret).expect("a secret key below the order")
    }

    /// The key the tests' servers sign with.
    pub fn server() -> Keypair {
        Self::of(Self::SERVER)
    }

    /// The public key of `key`.
    pub fn public(key: &Keypair) -> PublicKey {
        PublicKey::new(key.x_only_public_key().0)
    }

    /// A signer of `key` whose auxiliary randomness is 32 zero bytes, so each run signs alike.
    pub fn signer(key: Keypair) -> Signer {
        Signer::new(key, Entropy::Fixed(0))
    }

    /// A signer of `key` whose randomness is the fixed byte `fixed`, as a test that pins its
    /// signatures picks it.
    pub fn signer_with(key: Keypair, fixed: u8) -> Signer {
        Signer::new(key, Entropy::Fixed(fixed))
    }

    /// The fixed randomness of the tests' servers, which their signer and their draws take.
    pub const fn server_entropy() -> Entropy {
        Entropy::Fixed(5)
    }

    /// The fixed randomness of the tests' clients, which their signers and their draws take.
    pub const fn client_entropy() -> Entropy {
        Entropy::Fixed(4)
    }

    /// The signer of the tests' server key, of the servers' randomness.
    pub fn server_signer() -> Signer {
        Signer::new(Self::server(), Self::server_entropy())
    }

    /// A signer of `key`, a test client's, of the clients' randomness.
    pub fn client_signer(key: Keypair) -> Signer {
        Signer::new(key, Self::client_entropy())
    }

    /// The keys of every player by player slot, each main key sorting after every lower player
    /// slot's, as a server orders the joins of one frame by main key. The main keys take the odd
    /// bytes below `2 × PLAYERS`, and each session key the byte after its main key's.
    pub fn players() -> [PlayerKeys; Self::PLAYERS as usize] {
        let mut players: [PlayerKeys; Self::PLAYERS as usize] =
            array::from_fn(|player_slot| Self::pair(u8::try_from(2 * player_slot + 1).unwrap()));
        players.sort_by_key(|keys| Self::public(&keys.main).to_bytes());
        players
    }

    /// The keys of the player of `player_slot`, as `players` gives them.
    pub fn player(player_slot: u32) -> PlayerKeys {
        Self::players()[usize::try_from(player_slot).unwrap()]
    }

    /// The keys of the `n`th spectator, past every player's, the server's among them.
    pub fn spectator(n: u32) -> PlayerKeys {
        Self::pair(u8::try_from(100 + 2 * n).expect("a few spectators"))
    }

    /// The delegation of `terms` that the main key `main` signs at `NOW`.
    pub fn delegation(main: Keypair, terms: &DelegationTerms) -> Delegation {
        Delegation::sign(&Self::signer(main), terms, Self::NOW)
    }

    /// The seed chain the tests' servers commit to, of room for `room` segments.
    pub const fn seed_chain(room: SegmentCount) -> SeedChain {
        SeedChain::new([9; 32], room)
    }

    fn pair(main: u8) -> PlayerKeys {
        PlayerKeys {
            main: Self::of(main),
            session: Self::of(main + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_sort_by_player_slot_and_no_two_identities_share_a_key() {
        // The odd bytes 1 to 31 sort by their keys as 15, 1, 19, 13, 17, 31, 3, 11, 9, 23, 5, 29,
        // 27, 7, 21, 25.
        let players = TestKey::players();
        assert_eq!(players[3].main, TestKey::player(3).main);
        let mains: Vec<[u8; 32]> = players
            .iter()
            .map(|keys| TestKey::public(&keys.main).to_bytes())
            .collect();
        assert!(mains.is_sorted());
        assert_eq!(players[0].main, TestKey::of(15));
        assert_eq!(players[0].session, TestKey::of(16));
        assert_eq!(players[7].main, TestKey::of(11));
        assert_eq!(players[15].main, TestKey::of(25));
        assert_eq!(players[15].session, TestKey::of(26));
        let spectators = [TestKey::spectator(0), TestKey::spectator(1)];
        assert_eq!(spectators[1].main, TestKey::of(102));
        assert_eq!(spectators[1].session, TestKey::of(103));
        let mut keys: Vec<Keypair> = players
            .iter()
            .chain(&spectators)
            .flat_map(|keys| [keys.main, keys.session])
            .chain([TestKey::server()])
            .collect();
        keys.sort_by_key(Keypair::to_secret_bytes);
        keys.dedup();
        assert_eq!(keys.len(), 2 * 16 + 2 * 2 + 1);
    }
}
