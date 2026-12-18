use bevy_app::{App, Update};
use bevy_ecs::system::EntityCommand;
use bevy_time::{TimePlugin, TimeUpdateStrategy};
use campfire_common::{ChannelBinding, PlayerSlot};
use campfire_net_connection::{ClientOf, Connected, RemoteId};
use campfire_net_core::PeerId;
use campfire_net_messages::{MessagePlugin, MessageRegistry};
use campfire_net_replication::RoomAllocator;
use campfire_net_timeline::ClockPlugin;
use campfire_net_transport::{Transport, TransportPlugin};
use campfire_protocol::ChatText;
use campfire_protocol::ConnectChallenge;
use campfire_sim::EntityIndex;
use campfire_values::{TeamSet, VisionShare};

use super::*;
use crate::net_protocol::{JoinChannel, NetProtocolPlugin};
use crate::sim_server::seat::Offered;
use crate::sim_server::team_rooms::TeamRooms;
use crate::sim_server::viewer::Watching;

#[test]
fn a_line_goes_to_those_it_is_to_and_a_link_says_one_each_talk_interval() {
    // Frames of 500 ms. Players 0 and 1 of team 0, 2 of team 1, hostile, and 3 of team 2,
    // friendly to team 0; a spectator, and a link offered the terms, which hears nothing.
    let mut app = App::new();
    Seat::follow(&mut app);
    app.add_plugins((TransportPlugin, MessagePlugin, TimePlugin, ClockPlugin));
    NetProtocolPlugin::register_messages(&mut app);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        500,
    )));
    app.init_resource::<EntityIndex>();
    let rooms = TeamRooms::new(&mut RoomAllocator::default());
    app.insert_resource(rooms);
    app.add_systems(Update, ChatRelay::relay);
    let world = app.world_mut();
    let mut relations = Relations::default();
    let friend = Relation::Friendly;
    relations.set(Team::new(0), Team::new(2), friend, VisionShare::Apart);
    world.spawn(relations);
    let player = |player_slot, team| Seat::Player {
        player_slot: PlayerSlot::new(player_slot),
        team: Team::new(team),
    };
    let offered = Seat::Offered(Offered {
        challenge: ConnectChallenge::new([9; 32]),
        binding: ChannelBinding::new([3; 32]),
        sent: Duration::ZERO,
    });
    let seats = [
        player(0, 0),
        player(1, 0),
        player(2, 1),
        player(3, 2),
        Seat::Spectator(Watching::Teams(TeamSet::ALL)),
        offered,
    ];
    let links = seats.map(|seat| {
        let peer = PeerId::Entity(world.entities().len().into());
        let parts = (ClientOf, Transport::default(), RemoteId(peer), Connected);
        let link = world.spawn(parts).id();
        seat.apply(world.entity_mut(link));
        link
    });
    let say = |app: &mut App, link: usize, to, text: &str| {
        let mut speaker = app.world_mut().entity_mut(links[link]);
        let mut receiver = speaker.get_mut::<MessageReceiver<ChatSay>>().unwrap();
        let text = ChatText::new(text).unwrap();
        receiver.bridge_push::<JoinChannel>(ChatSay { to, text });
    };
    let heard = |app: &App| {
        let registry = app.world().resource::<MessageRegistry>();
        links.map(|link| {
            let transport = app.world().get::<Transport>(link).unwrap();
            registry.staged::<ChatHeard>(transport)
        })
    };
    // Player 0's two lines of one frame: the first to everyone goes to every player and the
    // spectator; the second, within 0.66 s of it, is dropped.
    say(&mut app, 0, ChatTo::Everyone, "gl hf");
    say(&mut app, 0, ChatTo::Everyone, "again");
    app.update();
    assert_eq!(heard(&app), [1, 1, 1, 1, 1, 0]);
    // 0.5 s later its line to its allies is dropped; 1 s later one goes to its team and to
    // team 2's player, not to team 1's nor the spectator.
    say(&mut app, 0, ChatTo::Allies, "early");
    app.update();
    assert_eq!(heard(&app), [1, 1, 1, 1, 1, 0]);
    say(&mut app, 0, ChatTo::Allies, "push mid");
    app.update();
    assert_eq!(heard(&app), [2, 2, 1, 2, 1, 0]);
    // Team 1's player's line to its allies goes to it alone; the spectator's and the offered
    // link's lines are dropped.
    say(&mut app, 2, ChatTo::Allies, "alone");
    say(&mut app, 4, ChatTo::Everyone, "watching");
    say(&mut app, 5, ChatTo::Everyone, "early bird");
    app.update();
    assert_eq!(heard(&app), [2, 2, 2, 2, 1, 0]);
}
