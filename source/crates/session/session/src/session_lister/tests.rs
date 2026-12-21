use std::mem;
use std::sync::Mutex;

use bevy_app::{App, Update};
use campfire_common::{PackageFingerprint, Version};
use campfire_host::{Os, SessionTimes};
use campfire_net_core::TlsKey;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Entropy, ListedSlot, MainKey, NostrEvent, SessionId, SlotHolder};
use thiserror::Error;

use super::*;

/// A relay's refusal, which a writer holds until it is taken.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("a relay refused")]
struct Refused;

/// A writer that keeps every event it is given, in order, and the refusal it is told to hold.
#[derive(Debug, Default)]
struct KeptWriter {
    given: Mutex<Vec<NostrEvent>>,
    failure: Mutex<Option<Refused>>,
}

impl NostrWriter for KeptWriter {
    type Failure = Refused;

    fn give(&self, event: NostrEvent) {
        self.given.lock().unwrap().push(event);
    }

    fn take_failure(&self) -> Option<Refused> {
        self.failure.lock().unwrap().take()
    }
}

/// What a listing says: its phase, its open player slots, how many it names the holder of, and
/// when it was signed.
#[derive(Debug, PartialEq, Eq)]
struct Listed {
    phase: ListingPhase,
    open: u16,
    held: usize,
    at: u64,
}

/// The listings `app`'s lister gave its writer since the last call, in order.
fn listed(app: &App) -> Vec<Listed> {
    let lister = app.world().resource::<SessionLister<KeptWriter>>();
    let given = mem::take(&mut *lister.writer.given.lock().unwrap());
    (given.into_iter())
        .map(|event| {
            let listing = ServerListing::from_event(event).unwrap();
            let fields = listing.fields();
            Listed {
                phase: fields.phase,
                open: fields.open,
                held: fields.roster.len(),
                at: listing.event().created_at(),
            }
        })
        .collect()
}

#[test]
fn a_lister_signs_at_the_open_at_each_change_of_its_standing_and_before_its_listing_expires() {
    let now = 1_700_000_000;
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
    app.insert_resource(SessionLister::new(KeptWriter::default(), fields, &server));
    app.add_systems(Update, SessionLister::<KeptWriter>::list);
    let waiting = |open, held, at| Listed {
        phase: ListingPhase::Waiting,
        open,
        held,
        at,
    };
    app.update();
    assert_eq!(listed(&app), [waiting(2, 0, now)]);
    // A frame that changes nothing signs nothing; a player who joins in the same second is
    // listed in the next, with their slot.
    app.update();
    assert_eq!(listed(&app), []);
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
    assert_eq!(listed(&app), []);
    clock.set(now + 1);
    app.update();
    assert_eq!(listed(&app), [waiting(1, 1, now + 1)]);
    // Half the listing's lifetime, 600 / 2 seconds, later, the lister signs it again, unchanged,
    // and not a second before.
    clock.set(now + 1 + 299);
    app.update();
    assert_eq!(listed(&app), []);
    clock.set(now + 1 + 300);
    app.update();
    assert_eq!(listed(&app), [waiting(1, 1, now + 301)]);
    // A failure its writer holds is taken once, by the next frame.
    let lister = app.world().resource::<SessionLister<KeptWriter>>();
    *lister.writer.failure.lock().unwrap() = Some(Refused);
    app.update();
    let lister = app.world().resource::<SessionLister<KeptWriter>>();
    assert_eq!(*lister.writer.failure.lock().unwrap(), None);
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
    assert_eq!(listed(&app), [playing]);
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
    assert_eq!(listed(&app), [ended]);
}
