use campfire_protocol::internals::TestKey;
use campfire_protocol::{PresenceFields, PresenceState, Signer};
use secp256k1::{Keypair, Secp256k1, SecretKey};

use super::*;

const MODE: PackageFingerprint = PackageFingerprint::new([7; 32]);

const AT: u64 = TestKey::NOW;

/// The signer of the player `player`, whose secret is 32 bytes of 1 but its last two, `player`.
fn signer(player: u16) -> Signer {
    let mut secret = [1; 32];
    secret[30..].copy_from_slice(&player.to_be_bytes());
    let secret = SecretKey::from_byte_array(&secret).unwrap();
    TestKey::client_signer(Keypair::from_secret_key(&Secp256k1::new(), &secret))
}

/// The presence of the player `player` in the lobby of `mode`, `state`, named `name`, signed at
/// `created_at`.
fn presence(
    player: u16,
    (mode, state): (PackageFingerprint, PresenceState),
    name: Option<&str>,
    created_at: u64,
) -> LobbyPresence {
    let fields = PresenceFields {
        mode,
        state,
        name: name.map(|name| PlayerName::new(name).unwrap()),
    };
    LobbyPresence::sign(&signer(player), &fields, created_at)
}

const HERE: (PackageFingerprint, PresenceState) = (MODE, PresenceState::Here);

/// The names of the players here at `now`, sorted.
fn here(people: &LobbyPeople, now: u64) -> Vec<String> {
    let mut names: Vec<String> = (people.here(now))
        .map(|presence| people.name_of(presence.author()).to_string())
        .collect();
    names.sort_unstable();
    names
}

fn key(player: u16) -> MainKey {
    MainKey::new(signer(player).public_key().serialize())
}

#[test]
fn the_lobby_keeps_each_player_s_newest_presence_until_it_expires() {
    let mut people = LobbyPeople::default();
    assert!(people.take(presence(1, HERE, Some("Kassad"), AT), MODE, AT));
    assert!(people.take(presence(2, HERE, None, AT), MODE, AT));
    // The player of no name shows as their key's.
    let unnamed = PlayerName::of_key(&key(2)).to_string();
    assert_eq!(here(&people, AT), ["Kassad".to_owned(), unnamed.clone()]);
    // An older presence, or the same again, is not taken; a newer one takes its place, its name
    // with it.
    assert!(!people.take(presence(1, HERE, Some("Silenus"), AT - 1), MODE, AT));
    assert!(!people.take(presence(1, HERE, Some("Kassad"), AT), MODE, AT));
    assert!(people.take(presence(1, HERE, Some("Lamia"), AT + 1), MODE, AT + 1));
    assert_eq!(here(&people, AT + 1), ["Lamia".to_owned(), unnamed.clone()]);
    // Another mode's, or one expired, is not taken.
    let other = PackageFingerprint::new([8; 32]);
    let elsewhere = presence(3, (other, PresenceState::Here), None, AT);
    assert!(!people.take(elsewhere, MODE, AT));
    let expired = presence(3, HERE, None, AT - LobbyPresence::LIFETIME_S);
    assert!(!people.take(expired, MODE, AT));
    // A player who left is not here, and keeps their name until their presence expires.
    let left = presence(1, (MODE, PresenceState::Gone), Some("Lamia"), AT + 2);
    assert!(people.take(left, MODE, AT + 2));
    assert_eq!(here(&people, AT + 2), [unnamed]);
    assert_eq!(people.name_of(&key(1)).as_str(), "Lamia");
    // Player 2's expires two minutes after it was signed; the leaver's two seconds later.
    assert!(!people.expire(AT + LobbyPresence::LIFETIME_S - 1));
    assert!(people.expire(AT + LobbyPresence::LIFETIME_S));
    assert_eq!(
        here(&people, AT + LobbyPresence::LIFETIME_S),
        Vec::<String>::new()
    );
    assert!(people.expire(AT + LobbyPresence::LIFETIME_S + 2));
    assert_eq!(people.name_of(&key(1)), PlayerName::of_key(&key(1)));
}

#[test]
fn the_lobby_holds_no_more_players_than_its_most() {
    let mut people = LobbyPeople::default();
    for player in 0..256 {
        assert!(people.take(presence(player, HERE, None, AT), MODE, AT));
    }
    assert_eq!(people.here(AT).count(), LobbyPeople::MOST);
    // A 257th player's is dropped; a newer one of a player it holds is still taken.
    assert!(!people.take(presence(256, HERE, None, AT), MODE, AT));
    assert!(people.take(presence(0, HERE, Some("Kassad"), AT + 1), MODE, AT + 1));
    assert_eq!(people.here(AT + 1).count(), LobbyPeople::MOST);
}
