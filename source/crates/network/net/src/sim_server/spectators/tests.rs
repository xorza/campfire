use bevy_app::App;
use bevy_ecs::lifecycle::Insert;
use bevy_ecs::observer::On;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{EntityCommand, ResMut, RunSystemOnce};
use bevy_ecs::world::World;
use campfire_common::PlayerSlot;
use campfire_net_messages::AppMessageExt;
use campfire_net_replication::{RoomAllocator, Rooms};
use campfire_sim::EntityIndex;
use campfire_values::Team;
use campfire_visibility::{HostVisibility, ModeVisibility};

use super::*;
use crate::net_protocol::JoinChannel;
use crate::sim_server::team_rooms::TeamRooms;
use crate::sim_server::viewer::Viewer;

fn visibility(fog: &str, max_spectators: u32) -> Visibility {
    let host = HostVisibility {
        settings: vec![format!("spectators={fog}").parse().unwrap()],
        max_spectators: Some(max_spectators),
    };
    ModeVisibility::default().session(&host).unwrap()
}

#[test]
fn a_spectator_takes_a_place_while_the_session_admits_one_and_watches_as_its_fog_says() {
    // Two places: the first two spectators watch, the third finds none; none in a session
    // that admits none. Where every unit shows, the teams a spectator chose change nothing.
    let all = visibility("all", 2);
    let west = TeamSet::from([Team::new(0)]);
    let everything = Ok(Watching::Everything);
    assert_eq!(Spectators::place(&all, 0, TeamSet::ALL), everything);
    assert_eq!(Spectators::place(&all, 1, west), everything);
    assert_eq!(
        Spectators::place(&all, 2, TeamSet::ALL),
        Err(JoinError::NoSpectatorPlace)
    );
    assert_eq!(
        Spectators::place(&Visibility::DEFAULT, 0, TeamSet::ALL),
        Err(JoinError::NoSpectatorPlace)
    );
    // The teams' views: those it chose together, every team's for none.
    let teams = visibility("teams", 1);
    let watching = |teams| Ok(Watching::Teams(teams));
    assert_eq!(Spectators::place(&teams, 0, west), watching(west));
    assert_eq!(
        Spectators::place(&teams, 0, TeamSet::ALL),
        watching(TeamSet::ALL)
    );
    assert_eq!(
        Spectators::place(&teams, 0, TeamSet::NONE),
        watching(TeamSet::ALL)
    );
}

/// How many times a link took a seat, and a view.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Inserts {
    seats: u32,
    viewers: u32,
}

/// A spectator that watches teams' views takes the teams it names, in the lobby as in the match,
/// and one that names those it watches already takes no seat and no view again, so no room and
/// no filter of its link is written; a choice of no team, and one of a link that sees every unit
/// or plays, change nothing.
#[test]
fn a_spectator_takes_the_teams_it_names_once() {
    let mut app = App::new();
    app.register_message::<WatchTeams>();
    app.init_resource::<EntityIndex>();
    app.init_resource::<Inserts>();
    let rooms = TeamRooms::new(&mut RoomAllocator::default());
    app.insert_resource(rooms);
    app.add_observer(
        |_: On<'_, '_, Insert<Seat>>, mut inserts: ResMut<'_, Inserts>| inserts.seats += 1,
    );
    app.add_observer(
        |_: On<'_, '_, Insert<Viewer>>, mut inserts: ResMut<'_, Inserts>| inserts.viewers += 1,
    );
    let world = app.world_mut();
    let (west, east) = (TeamSet::from([Team::new(0)]), TeamSet::from([Team::new(1)]));
    let teams = |teams| Seat::Spectator(Watching::Teams(teams));
    let lobby = |teams| Seat::Lobby(LobbySeat::Spectator(Watching::Teams(teams)));
    let everything = Seat::Spectator(Watching::Everything);
    let player = Seat::Player {
        player_slot: PlayerSlot::new(1),
        team: Team::new(0),
    };
    let links = [teams(west), lobby(west), everything.clone(), player.clone()].map(|seat| {
        let link = world.spawn(MessageReceiver::<WatchTeams>::default()).id();
        seat.apply(world.entity_mut(link));
        link
    });
    world.flush();
    let choose = |world: &mut World, chosen: TeamSet| {
        let before = *world.resource::<Inserts>();
        for link in links {
            let mut receiver = world.get_mut::<MessageReceiver<WatchTeams>>(link).unwrap();
            receiver.bridge_push::<JoinChannel>(WatchTeams(chosen));
        }
        world.run_system_once(Spectators::choose_teams).unwrap();
        world.flush();
        let after = *world.resource::<Inserts>();
        Inserts {
            seats: after.seats - before.seats,
            viewers: after.viewers - before.viewers,
        }
    };
    let seats = |world: &World| links.map(|link| world.get::<Seat>(link).cloned().unwrap());
    let watched = |world: &World, link| world.get::<Rooms>(link).cloned();

    // The two that watch teams' views take the east's: two seats, two views.
    let taken = Inserts {
        seats: 2,
        viewers: 2,
    };
    assert_eq!(choose(world, east), taken);
    let chosen = [teams(east), lobby(east), everything, player];
    assert_eq!(seats(world), chosen);
    let of_east = world.resource::<TeamRooms>().watching(east);
    assert_eq!(watched(world, links[0]), Some(of_east));

    // The same choice again, and a choice of no team: nothing is written.
    assert_eq!(choose(world, east), Inserts::default());
    assert_eq!(choose(world, TeamSet::NONE), Inserts::default());
    assert_eq!(seats(world), chosen);
}
