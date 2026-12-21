use std::time::Duration;

use bevy_ecs::system::EntityCommand;
use bevy_time::{Time, Virtual};
use campfire_common::{ChannelBinding, PlayerSlot};
use campfire_host::PaceSpeed;
use campfire_net_connection::{ClientOf, Connected, RemoteId};
use campfire_net_core::PeerId;
use campfire_net_messages::{MessagePlugin, MessageRegistry};
use campfire_net_replication::RoomAllocator;
use campfire_net_timeline::TimelineRate;
use campfire_net_timeline::internals::TestTimelinePlugins;
use campfire_net_transport::{Transport, TransportPlugin};
use campfire_protocol::ConnectChallenge;
use campfire_sim::EntityIndex;
use campfire_values::{Team, TeamSet};

use super::*;
use crate::local_pace::frame_most;
use crate::net_protocol::NetProtocolPlugin;
use crate::sim_server::seat::Offered;
use crate::sim_server::team_rooms::TeamRooms;
use crate::sim_server::viewer::Watching;

#[test]
fn a_server_ticks_at_its_paces_rate_and_tells_each_seated_link_as_it_is_seated_and_moves() {
    // A 30 Hz session, a player's link, a spectator's, and a link offered the terms, which is
    // told nothing.
    let hz = |hz| TickRate::hertz(NonZeroU32::new(hz).unwrap());
    let session = hz(30);
    let pace = Arc::new(Pace::default());
    let mut app = App::new();
    app.add_plugins((TransportPlugin, MessagePlugin));
    app.add_plugins(TestTimelinePlugins { tick_rate: session });
    NetProtocolPlugin::register_messages(&mut app);
    Seat::follow(&mut app);
    app.init_resource::<EntityIndex>();
    let rooms = TeamRooms::new(&mut RoomAllocator::default());
    app.insert_resource(rooms);
    app.add_plugins(ServerPacePlugin {
        pace: Arc::clone(&pace),
        tick_rate: session,
    });
    let world = app.world_mut();
    let seats = [
        Seat::Player {
            player_slot: PlayerSlot::new(0),
            team: Team::new(0),
        },
        Seat::Spectator(Watching::Teams(TeamSet::ALL)),
        Seat::Offered(Offered {
            challenge: ConnectChallenge::new([9; 32]),
            binding: ChannelBinding::new([3; 32]),
            sent: Duration::ZERO,
        }),
    ];
    let links = seats.map(|seat| {
        let peer = PeerId::Entity(world.entities().len().into());
        let parts = (ClientOf, Transport::default(), RemoteId(peer), Connected);
        let link = world.spawn(parts).id();
        seat.apply(world.entity_mut(link));
        link
    });
    let told = |app: &App| {
        let registry = app.world().resource::<MessageRegistry>();
        links.map(|link| registry.staged::<ServerRate>(app.world().get::<Transport>(link).unwrap()))
    };
    let clock = |app: &App| {
        let virtual_time = app.world().resource::<Time<Virtual>>();
        (
            app.world().resource::<TimelineRate>().0,
            virtual_time.max_delta(),
        )
    };
    // The seated links are told the session's rate in their first frame, and not again while it
    // stands.
    app.update();
    assert_eq!(told(&app), [1, 1, 0]);
    app.update();
    assert_eq!(told(&app), [1, 1, 0]);
    // Each speed's rate, bounded to 9 of its ticks a frame, is told as it comes and as the
    // normal speed comes back, which gives the session's bound to the nanosecond, as no bound is
    // scaled from the last; the normal speed, which moves nothing, tells nothing.
    let mut sent = 1;
    for speed in PaceSpeed::ALL {
        pace.set_speed(speed);
        app.update();
        let rate = speed.rate(session);
        assert_eq!(clock(&app), (rate, frame_most(rate)), "{speed:?}");
        pace.set_speed(PaceSpeed::Normal);
        app.update();
        assert_eq!(clock(&app), (session, Duration::from_nanos(299_999_997)));
        if speed != PaceSpeed::Normal {
            sent += 2;
        }
        assert_eq!(told(&app), [sent, sent, 0], "{speed:?}");
    }
    // A server that sustains 100 Hz caps the fastest speed's 480 Hz, and leaves the normal
    // speed's 30 Hz: it ticks at its pace's rate, not its speed's.
    let sustain = |app: &mut App, hz| {
        let mut pace = app.world_mut().resource_mut::<ServerPace>();
        pace.sustain(NonZeroU32::new(hz).unwrap());
    };
    pace.set_speed(PaceSpeed::Fastest);
    sustain(&mut app, 100);
    app.update();
    assert_eq!(clock(&app), (hz(100), frame_most(hz(100))));
    pace.set_speed(PaceSpeed::Normal);
    sustain(&mut app, 20);
    app.update();
    assert_eq!(clock(&app).0, hz(20));
    assert_eq!(told(&app), [sent + 2, sent + 2, 0]);
    // The offered link takes a player slot, and is told the rate then, the others not again.
    let player = Seat::Player {
        player_slot: PlayerSlot::new(1),
        team: Team::new(0),
    };
    player.apply(app.world_mut().entity_mut(links[2]));
    app.update();
    assert_eq!(told(&app), [sent + 2, sent + 2, 1]);
}

/// The asked rate is the speed's until the server measured one, then the lesser of the two: at
/// 21 Hz, a server that sustains 100 Hz caps the fastest speed's 336 Hz and leaves the quadruple
/// speed's 84 Hz, and one that sustains 10 Hz caps half speed's 10.5 Hz too.
#[test]
fn a_servers_rate_is_its_speeds_at_most_what_it_sustains() {
    let rate = |ticks, seconds| {
        TickRate::new(
            NonZeroU32::new(ticks).unwrap(),
            NonZeroU32::new(seconds).unwrap(),
        )
    };
    let session = rate(21, 1);
    let mut server = ServerPace {
        pace: Arc::new(Pace::default()),
        session,
        sustained_hz: None,
        rate: session,
        told: session,
    };
    server.pace.set_speed(PaceSpeed::Fastest);
    assert_eq!(server.asked_rate(), rate(336, 1));
    server.sustain(NonZeroU32::new(100).unwrap());
    let rates = PaceSpeed::ALL.map(|speed| {
        server.pace.set_speed(speed);
        server.asked_rate()
    });
    assert_eq!(
        rates,
        [
            rate(21, 2),
            rate(21, 1),
            rate(42, 1),
            rate(84, 1),
            rate(100, 1)
        ]
    );
    server.sustain(NonZeroU32::new(10).unwrap());
    server.pace.set_speed(PaceSpeed::Half);
    assert_eq!(server.asked_rate(), rate(10, 1));
}
