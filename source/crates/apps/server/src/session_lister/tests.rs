use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bevy_app::{App, Update};
use campfire_common::{PackageFingerprint, Version};
use campfire_host::{Os, SessionTimes};
use campfire_net_core::TlsKey;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Entropy, SessionId};
use campfire_relays::internals::TestRelay;

use super::*;

/// The relay's listings, each its phase, its open player slots and when it was signed, once it
/// holds one signed at `created_at`, waiting at most a second.
fn listed(relay: &TestRelay, created_at: u64) -> Vec<(ListingPhase, u16, u64)> {
    let until = Instant::now() + Duration::from_secs(1);
    loop {
        let listings: Vec<ServerListing> = (relay.events().into_iter())
            .map(|event| ServerListing::from_event(event).unwrap())
            .collect();
        if listings
            .iter()
            .any(|listing| listing.event().created_at() == created_at)
            || Instant::now() >= until
        {
            return (listings.iter())
                .map(|listing| {
                    let fields = listing.fields();
                    (fields.phase, fields.open, listing.event().created_at())
                })
                .collect();
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_lister_signs_at_the_open_at_each_change_of_its_standing_and_before_its_listing_expires() {
    // The relay refuses a listing that expired by its own clock.
    let now = (SystemTime::now().duration_since(UNIX_EPOCH))
        .unwrap()
        .as_secs();
    let relay = TestRelay::start();
    let clock = UnixClock::manual(now);
    let server = ServerSetup {
        signer: Arc::new(TestKey::server_signer()),
        times: SessionTimes::DEFAULT,
        os: Os {
            clock: clock.clone(),
            entropy: Entropy::Fixed(5),
        },
    };
    let fields = ListingFields {
        session_id: SessionId::new([1; 32]),
        address: "127.0.0.1:7000".parse().unwrap(),
        tls_key: TlsKey::new([9; 32]),
        tick_hz: 30.try_into().unwrap(),
        release: Version::new(0, 1, 0),
        mode: PackageFingerprint::new([2; 32]),
        map: "lane".parse().unwrap(),
        player_slots: 2,
        open: 0,
        phase: ListingPhase::Waiting,
    };
    let mut app = App::new();
    app.insert_resource(SessionStanding {
        phase: ListingPhase::Waiting,
        open: 2,
    });
    app.insert_resource(SessionLister::new(
        vec![relay.url().clone()],
        fields,
        &server,
    ));
    app.add_systems(Update, SessionLister::list);
    let waiting = |open, at| (ListingPhase::Waiting, open, at);
    app.update();
    assert_eq!(listed(&relay, now), [waiting(2, now)]);
    // A frame that changes nothing signs nothing; a player who joins in the same second is
    // listed in the next, which the relay keeps in the last one's place.
    app.update();
    app.world_mut().resource_mut::<SessionStanding>().open = 1;
    app.update();
    clock.set(now + 1);
    app.update();
    assert_eq!(listed(&relay, now + 1), [waiting(1, now + 1)]);
    // Half the listing's lifetime later, the lister signs it again, unchanged.
    clock.set(now + 1 + 299);
    app.update();
    clock.set(now + 1 + 300);
    app.update();
    assert_eq!(listed(&relay, now + 301), [waiting(1, now + 301)]);
    // The match's start, then its end in the same second, which takes the next at once.
    app.world_mut().resource_mut::<SessionStanding>().phase = ListingPhase::Playing;
    clock.set(now + 302);
    app.update();
    assert_eq!(
        listed(&relay, now + 302),
        [(ListingPhase::Playing, 1, now + 302)]
    );
    *app.world_mut().resource_mut::<SessionStanding>() = SessionStanding {
        phase: ListingPhase::Ended,
        open: 0,
    };
    app.update();
    assert_eq!(
        listed(&relay, now + 303),
        [(ListingPhase::Ended, 0, now + 303)]
    );
}
