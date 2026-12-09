use bevy_app::Update;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{ResMut, RunSystemOnce};
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use campfire_common::Tick;
use campfire_host::MatchClock;
use campfire_host::{ChainHead, PlayerSlotChain};
use campfire_net_connection::RemoteId;
use campfire_net_core::{NetTick, PeerId};
use campfire_net_messages::AppMessageExt;
use campfire_net_payload::AppCode;
use campfire_net_payload::UnlinkReason;
use campfire_net_replication::{RoomAllocator, Rooms};
use campfire_net_timeline::ClockPlugin;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{DelegationTerms, InputHash, InputSeq, SeedContribution, SessionId};
use campfire_sim::EntityIndex;
use campfire_values::TeamSet;

use super::*;
use crate::sim_server::team_rooms::TeamRooms;

/// Each link the systems closed, with its code and when, by the app's clock.
#[derive(Resource, Debug, Default)]
struct Closes(Vec<(Entity, AppCode, Duration)>);

/// How many times a link took a seat, and a view.
#[derive(Resource, Debug, Default, PartialEq, Eq)]
struct Inserts {
    seats: u32,
    viewers: u32,
}

/// An app whose links take seats: the seats' observers, the team rooms a view stands in, the
/// index a player's view finds its player by, the real clock at 0, and the messages a seat tells.
/// Each close is kept in `Closes`, and unlinks its link, as the stack's endpoint does.
fn app() -> App {
    let mut app = App::new();
    Seat::follow(&mut app);
    app.register_message::<MatchStart>();
    app.register_message::<WatchStart>();
    app.register_message::<Dismissed>();
    app.register_message::<LeaveMatch>();
    app.init_resource::<Clock>();
    app.init_resource::<EntityIndex>();
    app.init_resource::<Closes>();
    app.init_resource::<Inserts>();
    let rooms = TeamRooms::new(&mut RoomAllocator::default());
    app.insert_resource(rooms);
    app.add_observer(
        |close: On<'_, '_, Disconnect>,
         clock: Res<'_, Clock>,
         mut closes: ResMut<'_, Closes>,
         mut commands: Commands<'_, '_>| {
            closes
                .0
                .push((close.entity, close.reason, clock.now().elapsed()));
            commands.entity(close.entity).insert(Unlinked {
                reason: UnlinkReason::Closed(close.reason),
            });
        },
    );
    app.add_observer(
        |_: On<'_, '_, Insert<Seat>>, mut inserts: ResMut<'_, Inserts>| inserts.seats += 1,
    );
    app.add_observer(
        |_: On<'_, '_, Insert<Viewer>>, mut inserts: ResMut<'_, Inserts>| inserts.viewers += 1,
    );
    app
}

/// A connected client link, with the senders of what a seat tells its client.
fn link(world: &mut World) -> Entity {
    world
        .spawn((
            RemoteId(PeerId::Entity(1)),
            Connected,
            MessageSender::<MatchStart>::default(),
            MessageSender::<WatchStart>::default(),
            MessageSender::<Dismissed>::default(),
        ))
        .id()
}

fn offered(sent: Duration) -> Seat {
    Seat::Offered(Offered {
        challenge: ConnectChallenge::new([9; 32]),
        binding: ChannelBinding::new([3; 32]),
        sent,
    })
}

/// What a seat wrote on `link`: whether it joined, its view and its rooms, and how many match
/// starts, watch starts and dismissals its client was told, in that order.
#[derive(Debug, PartialEq, Eq)]
struct Parts {
    joined: bool,
    viewer: Option<Viewer>,
    rooms: Option<Rooms>,
    told: [usize; 3],
}

impl Parts {
    fn of(world: &World, link: Entity) -> Self {
        let link = world.entity(link);
        Self {
            joined: link.contains::<Joined>(),
            viewer: link.get::<Viewer>().copied(),
            rooms: link.get::<Rooms>().cloned(),
            told: [
                link.get::<MessageSender<MatchStart>>()
                    .unwrap()
                    .bridge_queued(),
                link.get::<MessageSender<WatchStart>>()
                    .unwrap()
                    .bridge_queued(),
                link.get::<MessageSender<Dismissed>>()
                    .unwrap()
                    .bridge_queued(),
            ],
        }
    }

    /// The parts of a link that views nothing.
    const fn unseeing(joined: bool, told: [usize; 3]) -> Self {
        Self {
            joined,
            viewer: None,
            rooms: None,
            told,
        }
    }

    /// The parts of a joined link that views the match as `viewer`, in `rooms`.
    const fn viewing(viewer: Viewer, rooms: Rooms, told: [usize; 3]) -> Self {
        Self {
            joined: true,
            viewer: Some(viewer),
            rooms: Some(rooms),
            told,
        }
    }
}

#[test]
fn each_seat_leaves_exactly_what_it_implies_and_a_link_that_ends_holds_none() {
    let mut app = app();
    let world = app.world_mut();
    let link = link(world);
    let (everything, teams) = (Watching::Everything, Watching::Teams(TeamSet::ALL));
    let rooms = |world: &World, of: fn(&TeamRooms) -> Rooms| of(world.resource::<TeamRooms>());
    assert_eq!(Parts::of(world, link), Parts::unseeing(false, [0, 0, 0]));

    // Offered: nothing follows, and an equal seat is not taken again.
    offered(Duration::ZERO).apply(world.entity_mut(link));
    offered(Duration::ZERO).apply(world.entity_mut(link));
    assert_eq!(Parts::of(world, link), Parts::unseeing(false, [0, 0, 0]));
    assert_eq!(world.resource::<Inserts>().seats, 1);

    // A lobby's player joined, and views nothing; a lobby's spectator views what it watches.
    let terms = DelegationTerms {
        session_key: TestKey::of(2).x_only_public_key().0,
        server_key: TestKey::server().x_only_public_key().0,
        session_id: SessionId::new([4; 32]),
        seed_contribution: SeedContribution::new([6; 32]),
        expiration: TestKey::NOW + 60,
    };
    let delegation = Box::new(TestKey::delegation(TestKey::of(1), &terms));
    let player = Seat::Lobby(LobbySeat::Player {
        delegation,
        place: 0,
    });
    player.apply(world.entity_mut(link));
    assert_eq!(Parts::of(world, link), Parts::unseeing(true, [0, 0, 0]));
    Seat::Lobby(LobbySeat::Spectator(everything)).apply(world.entity_mut(link));
    let all = rooms(world, TeamRooms::everything);
    assert_eq!(
        Parts::of(world, link),
        Parts::viewing(Viewer::Spectator(everything), all.clone(), [0, 0, 0])
    );

    // The match starts: the spectator is told its clock, and keeps its view, which no seat
    // writes again; one that watches teams' views stands in their rooms.
    let clock = MatchClock::new(NetTick(8), Tick::new(0)).unwrap();
    Seat::watch(world, link, everything, WatchStart { clock });
    assert_eq!(
        Parts::of(world, link),
        Parts::viewing(Viewer::Spectator(everything), all, [0, 1, 0])
    );
    assert_eq!(
        *world.resource::<Inserts>(),
        Inserts {
            seats: 4,
            viewers: 1
        }
    );
    Seat::Spectator(teams).apply(world.entity_mut(link));
    let of_teams = rooms(world, |rooms| rooms.watching(TeamSet::ALL));
    assert_eq!(
        Parts::of(world, link),
        Parts::viewing(Viewer::Spectator(teams), of_teams, [0, 1, 0])
    );

    // A player is told the start, and views the match as their player, in their team's room.
    let (player_slot, team) = (PlayerSlot::new(1), Team::new(0));
    let chain = PlayerSlotChain::Held(ChainHead {
        next_seq: InputSeq::ZERO,
        head: InputHash::new([5; 32]),
        last_stamp: None,
    });
    let start = MatchStart {
        clock,
        player_slot,
        team,
        chain,
        loaded: false,
    };
    Seat::play(world, link, start);
    let view = Viewer::Player(PlayerView {
        player_slot,
        team,
        out: false,
    });
    let of_team = rooms(world, |rooms| rooms.of(Team::new(0)));
    assert_eq!(
        Parts::of(world, link),
        Parts::viewing(view, of_team, [1, 1, 0])
    );
    assert_eq!(
        world.get::<Seat>(link).unwrap().player_slot(),
        Some(player_slot)
    );

    // Dismissed: told once, at the real clock's now, and nothing of the seat before is left.
    Seat::dismiss(world, link, Dismissed::Superseded);
    assert_eq!(Parts::of(world, link), Parts::unseeing(false, [1, 1, 1]));
    assert_eq!(
        world.get::<Seat>(link),
        Some(&Seat::Dismissed(Dismissing {
            dismissed: Dismissed::Superseded,
            told: Duration::ZERO
        }))
    );

    // A link that is no longer connected holds no seat, and nothing of one; a link that is gone
    // is dismissed to no effect.
    Seat::Spectator(everything).apply(world.entity_mut(link));
    assert!(Parts::of(world, link).joined);
    world.entity_mut(link).remove::<Connected>();
    assert_eq!(world.get::<Seat>(link), None);
    assert_eq!(Parts::of(world, link), Parts::unseeing(false, [1, 1, 1]));
    world.despawn(link);
    Seat::dismiss(world, link, Dismissed::JoinRefused);
    assert_eq!(
        *world.resource::<Inserts>(),
        Inserts {
            seats: 8,
            viewers: 4
        }
    );
}

#[test]
fn a_dismissed_link_ends_after_its_linger_and_a_silent_one_after_its_window() {
    // Frames of 500 ms from real time 0. A link the server dismissed, its client told at 1 s
    // and 2 s, ends at 1 + `LINGER`, 6 s, and 7 s, with the dismissal's code. A link offered at
    // 0.5 s and silent ends at 0.5 + `ANSWER_WINDOW`, 10.5 s, with `Unanswered`; one that
    // watches, and one offered at 1 s that takes a seat at 10.5 s, before its window ends at
    // 11 s, stay. Each closes once: a close unlinks the link.
    let mut app = app();
    app.add_plugins((TimePlugin, ClockPlugin));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    app.add_systems(Update, (Seat::end_dismissed, Seat::close_silent));
    let dismissing = |dismissed, told: u64| {
        Seat::Dismissed(Dismissing {
            dismissed,
            told: Duration::from_secs(told),
        })
    };
    let world = app.world_mut();
    let superseded = world.spawn(dismissing(Dismissed::Superseded, 1)).id();
    let refused = world.spawn(dismissing(Dismissed::JoinRefused, 2)).id();
    let silent = world.spawn(offered(Duration::from_millis(500))).id();
    world.spawn(Seat::Spectator(Watching::Everything));
    let answering = world.spawn(offered(Duration::from_secs(1))).id();
    for _ in 0..23 {
        app.update();
        let now = app.world().resource::<Clock>().now().elapsed();
        if now == Duration::from_millis(10_500) {
            Seat::Spectator(Watching::Everything).apply(app.world_mut().entity_mut(answering));
        }
    }
    assert_eq!(
        app.world().resource::<Closes>().0,
        [
            (
                superseded,
                CloseCode::Superseded.app(),
                Duration::from_secs(6)
            ),
            (
                refused,
                CloseCode::JoinRefused.app(),
                Duration::from_secs(7)
            ),
            (
                silent,
                CloseCode::Unanswered.app(),
                Duration::from_millis(10_500)
            ),
        ]
    );
}

#[test]
fn a_leave_ends_the_link_of_every_seat_but_a_players() {
    // A spectator's, a lobby spectator's and an offered link's leave close their links with
    // `Left`; a player's is left for the live match, which logs it, and a dismissed link's for
    // its dismissal's code; a spectator that asked nothing, and a link with no seat, stay.
    let mut app = app();
    let world = app.world_mut();
    let asked = |world: &mut World, seat: Option<Seat>, asks: bool| {
        let mut receiver = MessageReceiver::<LeaveMatch>::default();
        if asks {
            receiver.bridge_push::<MatchChannel>(LeaveMatch);
        }
        let link = world.spawn(receiver).id();
        if let Some(seat) = seat {
            seat.apply(world.entity_mut(link));
        }
        link
    };
    let watching = Watching::Everything;
    let spectator = asked(world, Some(Seat::Spectator(watching)), true);
    let lobby = asked(
        world,
        Some(Seat::Lobby(LobbySeat::Spectator(watching))),
        true,
    );
    let offered = asked(world, Some(offered(Duration::ZERO)), true);
    let player = Seat::Player {
        player_slot: PlayerSlot::new(0),
        team: Team::new(0),
    };
    let player = asked(world, Some(player), true);
    let dismissed = Seat::Dismissed(Dismissing {
        dismissed: Dismissed::Superseded,
        told: Duration::ZERO,
    });
    let dismissed = asked(world, Some(dismissed), true);
    asked(world, Some(Seat::Spectator(watching)), false);
    let unseated = asked(world, None, true);
    world.run_system_once(Seat::take_leaves).unwrap();
    let left = CloseCode::Left.app();
    let mut closes = world.resource::<Closes>().0.clone();
    let mut expected = [spectator, lobby, offered].map(|link| (link, left, Duration::ZERO));
    closes.sort_unstable_by_key(|&(link, ..)| link);
    expected.sort_unstable_by_key(|&(link, ..)| link);
    assert_eq!(closes, expected);
    let unread = |link| {
        !world
            .get::<MessageReceiver<LeaveMatch>>(link)
            .unwrap()
            .is_empty()
    };
    assert_eq!([player, dismissed, unseated].map(unread), [true; 3]);
}
