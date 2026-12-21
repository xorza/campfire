use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bevy_app::{App, Update};
use campfire_common::{PackageFingerprint, Version};
use campfire_host::{Os, SessionTimes};
use campfire_net_core::TlsKey;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Entropy, ListedSlot, MainKey, SessionId, SlotHolder};
use campfire_relays::internals::TestRelay;

use super::*;

/// What a listing on the relay says: its phase, its open player slots, how many it names the
/// holder of, and when it was signed.
#[derive(Debug, PartialEq, Eq)]
struct Listed {
    phase: ListingPhase,
    open: u16,
    held: usize,
    at: u64,
}

/// The relay's listings, once it holds one signed at `created_at`, waiting at most a second.
fn listed(relay: &TestRelay, created_at: u64) -> Vec<Listed> {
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
                    Listed {
                        phase: fields.phase,
                        open: fields.open,
                        held: fields.roster.len(),
                        at: listing.event().created_at(),
                    }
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
        roster: Vec::new(),
    };
    let mut app = App::new();
    app.insert_resource(SessionStanding {
        phase: ListingPhase::Waiting,
        open: 2,
        roster: Vec::new(),
    });
    app.insert_resource(SessionLister::new(
        vec![relay.url().clone()],
        fields,
        &server,
    ));
    app.add_systems(Update, SessionLister::list);
    let waiting = |open, held, at| Listed {
        phase: ListingPhase::Waiting,
        open,
        held,
        at,
    };
    app.update();
    assert_eq!(listed(&relay, now), [waiting(2, 0, now)]);
    // A frame that changes nothing signs nothing; a player who joins in the same second is
    // listed in the next, with their slot, which the relay keeps in the last one's place.
    app.update();
    let joined = ListedSlot {
        player_slot: 0,
        holder: SlotHolder::Player {
            main: MainKey::new([4; 32]),
            name: None,
        },
    };
    let mut standing = app.world_mut().resource_mut::<SessionStanding>();
    standing.open = 1;
    standing.roster = vec![joined];
    app.update();
    clock.set(now + 1);
    app.update();
    assert_eq!(listed(&relay, now + 1), [waiting(1, 1, now + 1)]);
    // Half the listing's lifetime later, the lister signs it again, unchanged.
    clock.set(now + 1 + 299);
    app.update();
    clock.set(now + 1 + 300);
    app.update();
    assert_eq!(listed(&relay, now + 301), [waiting(1, 1, now + 301)]);
    // The match's start, then its end in the same second, which takes the next at once.
    app.world_mut().resource_mut::<SessionStanding>().phase = ListingPhase::Playing;
    clock.set(now + 302);
    app.update();
    let playing = Listed {
        phase: ListingPhase::Playing,
        open: 1,
        held: 1,
        at: now + 302,
    };
    assert_eq!(listed(&relay, now + 302), [playing]);
    *app.world_mut().resource_mut::<SessionStanding>() = SessionStanding {
        phase: ListingPhase::Ended,
        open: 0,
        roster: Vec::new(),
    };
    app.update();
    let ended = Listed {
        phase: ListingPhase::Ended,
        open: 0,
        held: 0,
        at: now + 303,
    };
    assert_eq!(listed(&relay, now + 303), [ended]);
}
