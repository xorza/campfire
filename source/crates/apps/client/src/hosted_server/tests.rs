//! A session a client hosts: its server on a thread, listed on a relay once its host's client
//! joined over the loopback, the host in player slot 0, a guest joining by the listing over UDP
//! in the slot the session waits for, and the match starting; dropped, the server lists the
//! session's end.
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bevy::app::App;
use bevy::state::app::StatesPlugin;
use bevy::time::TimePlugin;
use campfire_app_threads::OneThreadPlugins;
use campfire_bots::OrderScript;
use campfire_host::{BotPlan, Hosting, JoinRole, JoinState, PlannedBot, UnixClock};
use campfire_net_connection::Connect;
use campfire_net_endpoint::EndpointPlugin;
use campfire_net_socket::{ClientSocket, UdpIo};
use campfire_protocol::internals::TestKey;
use campfire_protocol::{Entropy, ListedSlot, MainKey, ServerListing, SlotHolder};
use campfire_relays::internals::TestRelay;
use campfire_session::{LocalServerError, SimClientSetup};
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;

use super::*;

/// How long the clients get to join and play.
const DEADLINE: Duration = Duration::from_secs(10);

/// The time between two frames of the clients, which the test runs by hand.
const FRAME: Duration = Duration::from_millis(2);

/// A client of the player of `player_slot`'s test keys, on `clock`, joining the server `pin`
/// at `address` over UDP to play.
fn client(player_slot: u32, pin: ServerPin, address: SocketAddr, clock: &UnixClock) -> App {
    let keys = TestKey::player(player_slot);
    let mut app = App::new();
    app.add_plugins((OneThreadPlugins, TimePlugin, StatesPlugin));
    SimClientSetup {
        main: Arc::new(TestKey::client_signer(keys.main)),
        name: None,
        session: TestKey::client_signer(keys.session),
        server: pin,
        role: JoinRole::Play,
        hosting: Hosting::Remote,
        packages: Arc::new(TestMode::Lane.packages()),
        os: Os {
            clock: clock.clone(),
            entropy: TestKey::client_entropy(),
        },
        data: None,
        bot: None,
    }
    .install(&mut app);
    app.add_plugins(EndpointPlugin::<UdpIo>::default());
    let entity = SimClientSetup::spawn(app.world_mut());
    let socket = ClientSocket::bind(address, UdpLinks::client(pin.tls_key)).unwrap();
    app.world_mut()
        .entity_mut(entity)
        .insert(Endpoint::from(socket.endpoint()));
    app.finish();
    app.cleanup();
    app.world_mut().trigger(Connect { entity });
    app
}

/// Runs a frame of each of `clients` until `done` holds of them and the relay's listing, which
/// it then gives; past the deadline, fails naming what it waited for.
fn until(
    clients: &mut [&mut App],
    relay: &TestRelay,
    waits: &str,
    done: impl Fn(&[&mut App], Option<&ServerListing>) -> bool,
) -> Option<ServerListing> {
    let start = Instant::now();
    loop {
        let listing = (relay.events().into_iter().next())
            .map(|event| ServerListing::from_event(event).unwrap());
        if done(clients, listing.as_ref()) {
            return listing;
        }
        assert!(
            start.elapsed() < DEADLINE,
            "the deadline passed while the test waited for {waits}"
        );
        for client in clients.iter_mut() {
            client.update();
        }
        thread::sleep(FRAME);
    }
}

fn playing(client: &App) -> bool {
    client
        .world()
        .resource::<JoinState>()
        .playing_clock()
        .is_some()
}

/// The listing's player slots, by the main key of each player.
fn held(player_slots: &[u32]) -> Vec<ListedSlot> {
    (player_slots.iter())
        .map(|&player_slot| ListedSlot {
            player_slot: u16::try_from(player_slot).unwrap(),
            holder: SlotHolder::Player {
                main: MainKey::new(
                    TestKey::player(player_slot)
                        .main
                        .x_only_public_key()
                        .0
                        .to_byte_array(),
                ),
                name: None,
            },
        })
        .collect()
}

#[test]
fn a_hosted_session_is_listed_once_its_host_joined_starts_as_its_guest_joins_and_lists_its_end() {
    let test_dir = TestDir::new();
    // The relay refuses a listing that expired by its own clock.
    let now = (SystemTime::now().duration_since(UNIX_EPOCH))
        .unwrap()
        .as_secs();
    let clock = UnixClock::manual(now);
    let relay = TestRelay::start();
    let setup = |waits: Vec<PlayerSlot>| HostedServerSetup {
        packages: Arc::new(TestMode::Lane.packages()),
        data: test_dir.path("data"),
        lobby: LocalLobby {
            bots: Vec::new(),
            role: JoinRole::Play,
            options: Vec::new(),
            player_slot_picks: Vec::new(),
            teams: Vec::new(),
        },
        waits,
        os: Os {
            clock: clock.clone(),
            entropy: Entropy::Fixed(7),
        },
        address: "127.0.0.1:0".parse().unwrap(),
        listed: "127.0.0.1".parse().unwrap(),
        relays: vec![relay.url().clone()],
    };
    // The lane has two player slots: a wait past them does not open.
    let past = HostedServer::start(setup(vec![PlayerSlot::new(2)])).unwrap_err();
    assert!(
        matches!(
            past,
            HostedServerError::Open(LocalServerError::WaitPastSlots(slot))
                if slot == PlayerSlot::new(2)
        ),
        "{past:?}"
    );

    // Nor does a wait for a bot's slot.
    let mut botted = setup(vec![PlayerSlot::new(1)]);
    botted.lobby.bots = vec![PlannedBot {
        player_slot: PlayerSlot::new(1),
        plan: BotPlan::Orders(OrderScript::parse("").unwrap()),
    }];
    let botted = HostedServer::start(botted).unwrap_err();
    assert!(
        matches!(
            botted,
            HostedServerError::Open(LocalServerError::WaitForBot(slot))
                if slot == PlayerSlot::new(1)
        ),
        "{botted:?}"
    );

    let server = HostedServer::start(setup(vec![PlayerSlot::new(1)])).unwrap();
    assert_eq!(server.joined_at().port(), server.local_address().port());
    let mut host = client(0, server.pin(), server.joined_at(), &clock);
    // The first listing names the host in player slot 0, and the slot it waits for open.
    let listing = until(
        &mut [&mut host],
        &relay,
        "the host's listing",
        |_, listing| listing.is_some(),
    )
    .unwrap();
    let fields = listing.fields();
    assert_eq!(fields.phase, ListingPhase::Waiting);
    assert_eq!(fields.open, 1);
    assert_eq!(fields.roster, held(&[0]));
    assert_eq!(fields.address, server.joined_at());
    assert_eq!(fields.tls_key, server.pin().tls_key);
    assert_eq!(*listing.server_key(), server.pin().key);
    assert_eq!(listing.event().created_at(), now);

    // The guest joins by the listing alone, and the match starts with both.
    let pin = ServerPin {
        key: *listing.server_key(),
        tls_key: fields.tls_key,
        tick_hz: fields.tick_hz,
    };
    let mut guest = client(1, pin, fields.address, &clock);
    until(
        &mut [&mut host, &mut guest],
        &relay,
        "the match",
        |clients, _| clients.iter().all(|client| playing(client)),
    );
    // A change in the second of the last listing waits for the next.
    clock.set(now + 1);
    let listing = until(
        &mut [&mut host, &mut guest],
        &relay,
        "the match's listing",
        |_, listing| listing.is_some_and(|listing| listing.event().created_at() == now + 1),
    )
    .unwrap();
    assert_eq!(listing.fields().phase, ListingPhase::Playing);
    assert_eq!(listing.fields().open, 0);
    assert_eq!(listing.fields().roster, held(&[0, 1]));

    // The host leaves: the server ends the session and lists its end in the next second.
    drop(host);
    assert_eq!(server.stop(), JoinOutcome::Joined);
    let listing = until(
        &mut [&mut guest],
        &relay,
        "the end's listing",
        |_, listing| listing.is_some_and(|listing| listing.fields().phase == ListingPhase::Ended),
    )
    .unwrap();
    assert_eq!(listing.event().created_at(), now + 2);
    assert_eq!(listing.fields().open, 0);
}
