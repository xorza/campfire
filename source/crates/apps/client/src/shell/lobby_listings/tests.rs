use super::samples::{MODE, SIGNED_AT, fields, listing};
use super::*;

/// The open player slots of each listed session, by its session's first byte, in its order.
fn listed(listings: &LobbyListings) -> Vec<(u8, u16)> {
    let mut listed: Vec<(u8, u16)> = (listings.listed())
        .map(|listing| {
            let fields = listing.fields();
            (fields.session_id.as_bytes()[0], fields.open)
        })
        .collect();
    listed.sort_unstable();
    listed
}

#[test]
fn the_lobby_keeps_the_newest_listing_of_each_session_it_takes_until_it_expires() {
    let maps = ShellMaps::sample();
    let offer = ListingOffer {
        mode: MODE,
        maps: &maps,
    };
    let mut listings = LobbyListings::default();
    let first = listing(1, &fields(1, "bay", 3), SIGNED_AT);
    assert!(listings.take(first.clone(), offer, SIGNED_AT));
    // The same again, or an older one of its session, is not taken.
    assert!(!listings.take(first, offer, SIGNED_AT));
    let older = listing(1, &fields(1, "bay", 1), SIGNED_AT - 1);
    assert!(!listings.take(older, offer, SIGNED_AT));
    // A newer one takes its place, and another server's of the same session id is another.
    let newer = listing(1, &fields(1, "bay", 2), SIGNED_AT + 1);
    let other = listing(2, &fields(1, "arena", 1), SIGNED_AT);
    assert!(listings.take(newer, offer, SIGNED_AT + 1));
    assert!(listings.take(other, offer, SIGNED_AT + 1));
    assert_eq!(listed(&listings), [(1, 1), (1, 2)]);
    // Of two of one second, the lower id is kept, in either order they come.
    let pair = [0, 3].map(|open| listing(3, &fields(3, "wide", open), SIGNED_AT));
    let lower = usize::from(pair[1].event().id() < pair[0].event().id());
    let open_kept = [0, 3][lower];
    for order in [[0, 1], [1, 0]] {
        let mut kept = LobbyListings::default();
        let took = order.map(|at| kept.take(pair[at].clone(), offer, SIGNED_AT));
        assert_eq!(took, [true, order[1] == lower]);
        assert_eq!(listed(&kept), [(3, open_kept)]);
    }
    // Another release, another mode, a map the shell lacks or an expired listing is not taken.
    let mut refused: Vec<ServerListing> = [
        ListingFields {
            release: Version::new(999, 0, 0),
            ..fields(4, "bay", 1)
        },
        ListingFields {
            mode: PackageFingerprint::new([8; 32]),
            ..fields(4, "bay", 1)
        },
        fields(4, "lake", 1),
    ]
    .iter()
    .map(|fields| listing(4, fields, SIGNED_AT))
    .collect();
    refused.push(listing(
        4,
        &fields(4, "bay", 1),
        SIGNED_AT - ServerListing::LIFETIME_S,
    ));
    for refused in refused {
        assert!(!listings.take(refused, offer, SIGNED_AT + 1));
    }
    // The listing of a session's end takes its place, and lists it not; an older one of the
    // session then is not taken.
    let ended = ListingFields {
        phase: ListingPhase::Ended,
        ..fields(1, "arena", 0)
    };
    assert!(listings.take(listing(2, &ended, SIGNED_AT + 2), offer, SIGNED_AT + 2));
    assert_eq!(listed(&listings), [(1, 2)]);
    let older = listing(2, &fields(1, "arena", 1), SIGNED_AT + 1);
    assert!(!listings.take(older, offer, SIGNED_AT + 2));
    // The listing at its session's place is found by its key; each expires a lifetime after it
    // was signed.
    let key = ListingKey::of(listings.listed().next().unwrap());
    assert_eq!(listings.get(key).unwrap().fields().open, 2);
    assert!(!listings.expire(SIGNED_AT + ServerListing::LIFETIME_S));
    assert!(listings.expire(SIGNED_AT + ServerListing::LIFETIME_S + 1));
    assert_eq!(listed(&listings), []);
    assert!(listings.get(key).is_none());
    assert!(listings.expire(SIGNED_AT + ServerListing::LIFETIME_S + 2));
    assert!(!listings.expire(SIGNED_AT + ServerListing::LIFETIME_S + 3));
}

#[test]
fn the_lobby_holds_no_more_sessions_than_its_most() {
    let maps = ShellMaps::sample();
    let offer = ListingOffer {
        mode: MODE,
        maps: &maps,
    };
    let mut listings = LobbyListings::default();
    // 256 sessions, 128 of each of two servers, fill it: a 257th is dropped, and a newer listing
    // of one it holds is still taken.
    for (server, session) in
        (1..=2).flat_map(|server| (0..128).map(move |session| (server, session)))
    {
        assert!(listings.take(
            listing(server, &fields(session, "bay", 1), SIGNED_AT),
            offer,
            SIGNED_AT
        ));
    }
    assert_eq!(listings.listed().count(), LobbyListings::MOST);
    assert!(!listings.take(
        listing(3, &fields(0, "bay", 1), SIGNED_AT),
        offer,
        SIGNED_AT
    ));
    let newer = listing(1, &fields(0, "bay", 0), SIGNED_AT + 1);
    assert!(listings.take(newer, offer, SIGNED_AT + 1));
    assert_eq!(listings.listed().count(), LobbyListings::MOST);
}
