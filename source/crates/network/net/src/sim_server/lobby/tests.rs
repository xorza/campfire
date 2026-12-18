use std::mem;
use std::time::Duration;

use bevy_app::App;
use campfire_bots::OrderScript;
use campfire_common::{ChannelBinding, DeclaredName};
use campfire_host::Os;
use campfire_host::PlannedBot;
use campfire_host::SessionTimes;
use campfire_host::UnixClock;
use campfire_host::{Join, JoinRole, Joined};
use campfire_mode::{PickError, PlayerSlotPickError, TeamPickError};
use campfire_net_connection::{Connected, RemoteId};
use campfire_net_core::PeerId;
use campfire_net_messages::MessagePlugin;
use campfire_net_timeline::Clock;
use campfire_net_transport::TransportPlugin;
use campfire_protocol::internals::TestKey;
use campfire_protocol::{
    ConnectAnswer, ConnectChallenge, ConnectError, DelegationError, DelegationTerms, Entropy,
    SeedContribution, Signer,
};
use campfire_store::internals::TestDir;
use campfire_test_packages::{Edit, PackageTree, TestMode};
use campfire_values::Scalar;
use campfire_visibility::DataKind;
use campfire_visibility::{OutView, Setting, SpectatorFog, Visibility, VisibilityError};

use bevy_ecs::system::RunSystemOnce;
use campfire_protocol::{ListedSlot, ListingPhase, SlotHolder};

use super::*;
use crate::net_protocol::NetProtocolPlugin;
use crate::sim_server::offering::CheckedJoins;
use crate::sim_server::seat::Offered;
use crate::sim_server::server_session::ServerSession;
use crate::sim_server::session_standing::SessionStanding;

/// A session of the lane mode's 2 player slots, with bots in player slots `bots` and player slots
/// `open` open.
fn setup(bots: &[u32], open: &[u32]) -> LobbySetup {
    LobbySetup {
        opening: opening(bots, open),
        seed_chain: SeedChain::new([7; 32], SegmentCount::MIN),
        tick_hz: NonZeroU32::new(30).unwrap(),
        inputs: InputRules::LAN,
        player_slots: 2,
    }
}

/// The opening of a session of the lane mode, with bots in player slots `bots` and player slots
/// `open` open.
fn opening(bots: &[u32], open: &[u32]) -> LobbyOpening {
    let script = OrderScript::parse("end = 1").unwrap();
    let packages = TestMode::Lane.packages();
    let player_slots = bots
        .iter()
        .map(|&player_slot| PlannedBot::orders(player_slot, script.clone()));
    LobbyOpening {
        bots: ServerBots::new(player_slots, None, &packages).unwrap(),
        packages: Arc::new(packages),
        open: open.iter().copied().map(PlayerSlot::new).collect(),
        host: HostVisibility::default(),
        options: Vec::new(),
        player_slot_picks: Vec::new(),
        teams: Vec::new(),
        server: ServerSetup {
            signer: Arc::new(Signer::new(TestKey::server(), Entropy::Fixed(5))),
            times: SessionTimes::DEFAULT,
            os: Os {
                clock: UnixClock::manual(TestKey::NOW),
                entropy: Entropy::Fixed(5),
            },
        },
        start: LobbyStart::Players,
    }
}

#[test]
fn the_lobby_plans_each_player_slot_once_and_leaves_one_to_a_player_unless_it_is_watched() {
    let plan = |bots: &[u32], open: &[u32]| {
        Lobby::new(setup(bots, open)).map(|lobby| lobby.terms().player_slots.clone())
    };
    assert_eq!(
        plan(&[1], &[]),
        Ok(vec![PlayerSlotPlan::Player, PlayerSlotPlan::Bot])
    );
    assert_eq!(
        plan(&[], &[0]),
        Ok(vec![PlayerSlotPlan::Open, PlayerSlotPlan::Player])
    );
    let player_slot = PlayerSlot::new;
    assert_eq!(
        plan(&[2], &[]),
        Err(LobbyError::NoSuchPlayerSlot(player_slot(2)))
    );
    assert_eq!(
        plan(&[1, 1], &[]),
        Err(LobbyError::PlayerSlotNamedTwice(player_slot(1)))
    );
    assert_eq!(
        plan(&[1], &[1]),
        Err(LobbyError::PlayerSlotNamedTwice(player_slot(1)))
    );
    assert_eq!(plan(&[0], &[1]), Err(LobbyError::NoPlayer));
    // A local watch holds bots alone.
    let mut watched = setup(&[0], &[1]);
    watched.opening.start = LobbyStart::Watched;
    let watched = Lobby::new(watched).map(|lobby| lobby.terms().player_slots.clone());
    assert_eq!(watched, Ok(vec![PlayerSlotPlan::Bot, PlayerSlotPlan::Open]));
}

#[test]
fn the_lobby_takes_the_hosts_visibility_where_the_mode_leaves_it() {
    // The lane mode sets no visibility: it leaves its host the spectators' fog and what a player
    // out of play sees, and no kind.
    let hosted = |settings: &[&str], max_spectators| {
        let mut setup = setup(&[], &[]);
        setup.opening.host = HostVisibility {
            settings: settings.iter().map(|text| text.parse().unwrap()).collect(),
            max_spectators: Some(max_spectators),
        };
        Lobby::new(setup).map(|lobby| {
            let terms = Visibility::decode(&lobby.terms().visibility).unwrap();
            assert_eq!(terms, lobby.checked().visibility);
            terms
        })
    };
    let visibility = hosted(&["spectators=teams", "out=spectators"], 2).unwrap();
    assert_eq!(visibility.spectators(), SpectatorFog::Teams);
    assert_eq!(visibility.out(), OutView::Spectators);
    assert_eq!(visibility.max_spectators(), 2);
    assert_eq!(hosted(&[], 0), Ok(Visibility::DEFAULT));
    let inventory = Setting::Kind(DataKind::Inventory);
    assert_eq!(
        hosted(&["inventory=allies"], 0),
        Err(LobbyError::Visibility(VisibilityError::NotLeft(inventory)))
    );
    assert_eq!(
        hosted(&["out=spectators", "out=team"], 0),
        Err(LobbyError::Visibility(VisibilityError::Repeated(
            Setting::Out
        )))
    );
}

#[test]
fn the_lobby_records_the_hosts_picks_of_the_modes_options() {
    let picked = |packages: ModePackages, player_slots, options: &[&str]| {
        let mut setup = setup(&[], &[]);
        setup.opening.packages = Arc::new(packages);
        setup.player_slots = player_slots;
        setup.opening.options = options.iter().map(|text| text.parse().unwrap()).collect();
        Lobby::new(setup).map(|lobby| lobby.terms().options.clone())
    };
    // The skirmish's 3 player slots, its difficulty's default, its second value, its limit's, its
    // first, then its money of 100 by default, or the 5,000 its host picks, its second value.
    let skirmish = || TestMode::Skirmish.packages();
    assert_eq!(picked(skirmish(), 3, &[]), Ok(vec![1, 0, 0]));
    assert_eq!(
        picked(skirmish(), 3, &["start_money=5000"]),
        Ok(vec![1, 0, 1])
    );
    assert_eq!(
        picked(skirmish(), 3, &["start_money=7"]),
        Err(LobbyError::Options(PickError::NoValue {
            option: DeclaredName::new("start_money").unwrap(),
            value: Scalar::Int(7),
        }))
    );
    // The lane declares no option: a pick of one is refused.
    assert_eq!(
        picked(TestMode::Lane.packages(), 2, &["start_money=5000"]),
        Err(LobbyError::Options(PickError::Unknown(
            DeclaredName::new("start_money").unwrap()
        )))
    );
    // The lane declares no choice of values: a player slot's pick of one is refused, and none makes
    // no player slot pick in the terms.
    let mut setup = setup(&[], &[]);
    setup.opening.player_slot_picks = vec!["0:faction=china".parse().unwrap()];
    assert_eq!(
        Lobby::new(setup).err(),
        Some(LobbyError::PlayerSlotPicks(PlayerSlotPickError::Unknown(
            DeclaredName::new("faction").unwrap()
        )))
    );
    let lobby = Lobby::new(self::setup(&[], &[])).unwrap();
    assert!(lobby.terms().player_slot_picks.is_empty());
    // A team is picked by its name: the lane's west and east hold one player each, so both on
    // the west is refused, and player slot 0 on the east sends player slot 1 to the west.
    let teamed = |teams: &[&str]| {
        let mut setup = self::setup(&[], &[]);
        setup.opening.teams = teams.iter().map(|team| team.parse().unwrap()).collect();
        Lobby::new(setup).map(|lobby| lobby.terms().teams.clone())
    };
    assert_eq!(
        teamed(&["0=west", "1=west"]).err(),
        Some(LobbyError::Teams(TeamPickError::Most {
            team: DeclaredName::new("west").unwrap(),
            most: 1,
        }))
    );
    assert_eq!(teamed(&["0=east"]).ok(), Some(vec![1, SlotTeams::NONE]));
    assert_eq!(teamed(&[]).ok(), Some(vec![SlotTeams::NONE; 2]));
}

#[test]
fn a_lobby_on_a_map_of_players_plans_and_picks_as_the_map_fixes() {
    // The hooks arena declares Alpha, a person's, and Bravo of team a, and Charlie of b, the two
    // no one's; the lobby's own count of 2 player slots gives way to the map's 3.
    let mut tree = PackageTree::of(TestMode::Hooks);
    tree.edit(
        "modes/hooks/map/arena/map.toml",
        Edit::Append(
            "\n[[players]]\nname = \"Alpha\"\nteam = \"a\"\nplays = \"person\"\n\n[[players]]\n\
             name = \"Bravo\"\nteam = \"a\"\n\n[[players]]\nname = \"Charlie\"\nteam = \"b\"\n",
        ),
    );
    let packages = Arc::new(tree.packages());
    let tick_hz = packages.manifest().tick_hz.default();
    let script = OrderScript::parse("end = 1").unwrap();
    let bots = |slots: &[u32]| {
        let planned = (slots.iter()).map(|&slot| PlannedBot::orders(slot, script.clone()));
        ServerBots::new(planned, None, &packages).unwrap()
    };
    let lobby = |bot: &[u32], open: &[u32], teams: &[&str]| {
        let mut setup = setup(&[], open);
        setup.tick_hz = tick_hz;
        setup.opening.bots = bots(bot);
        setup.opening.packages = Arc::clone(&packages);
        setup.opening.teams = teams.iter().map(|team| team.parse().unwrap()).collect();
        Lobby::new(setup)
    };
    let [player, bot] = [PlayerSlotPlan::Player, PlayerSlotPlan::Bot];
    let fixed = lobby(&[], &[], &[]).unwrap();
    assert_eq!(fixed.terms().player_slots, [player, bot, bot]);
    assert_eq!(fixed.terms().teams, [0, 0, 1]);
    assert_eq!(fixed.checked().picks.teams.places(), [0, 0, 1]);
    // The host gives Charlie a bot to play.
    let hosted = lobby(&[2], &[], &[]).unwrap();
    assert_eq!(hosted.terms().player_slots, [player, bot, bot]);
    assert_eq!(hosted.bots().player_slots.len(), 1);
    // A bot or an open player slot in the person's leaves no player, and a team of the host's own
    // is not the map's.
    assert_eq!(lobby(&[0], &[], &[]).err(), Some(LobbyError::NoPlayer));
    assert_eq!(lobby(&[], &[0], &[]).err(), Some(LobbyError::NoPlayer));
    assert_eq!(
        lobby(&[], &[], &["0=a"]).err(),
        Some(LobbyError::Terms(TermsError::OtherPlayers))
    );
}

/// What a lobby's players join with: the terms their delegations grant, and the challenge it
/// offered them over their links' channel binding, of bytes 3.
#[derive(Debug)]
struct Joining {
    granted: DelegationTerms,
    offered: Offered,
}

impl Joining {
    fn new(lobby: &Lobby) -> Self {
        let granted = DelegationTerms {
            session_key: TestKey::of(2).x_only_public_key().0,
            server_key: TestKey::server().x_only_public_key().0,
            session_id: lobby.terms().session_id(),
            seed_contribution: SeedContribution::new([6; 32]),
            expiration: TestKey::NOW + 60,
            name: None,
        };
        Self {
            granted,
            offered: Offered {
                challenge: ConnectChallenge::new([9; 32]),
                binding: ChannelBinding::new([3; 32]),
                sent: Duration::ZERO,
            },
        }
    }

    /// The delegation of the main key of byte `main` to the session key of byte `session`.
    fn delegation(&self, main: u8, session: u8) -> Delegation {
        let terms = DelegationTerms {
            session_key: TestKey::of(session).x_only_public_key().0,
            ..self.granted.clone()
        };
        TestKey::delegation(TestKey::of(main), &terms)
    }

    /// A join of `json`, whose answer the session key of byte `session` signs over the
    /// channel binding of bytes `binding`.
    fn join(&self, json: &str, session: u8, binding: u8) -> Join {
        Join {
            delegation: json.to_owned(),
            answer: TestKey::signer(TestKey::of(session)).sign(&ConnectAnswer {
                challenge: &self.offered.challenge,
                binding: &ChannelBinding::new([binding; 32]),
            }),
            role: JoinRole::Play,
        }
    }

    /// The join of the main key of byte `main` from the session key of byte `session`, over the
    /// link's binding.
    fn signed(&self, main: u8, session: u8) -> Join {
        self.join(self.delegation(main, session).json(), session, 3)
    }
}

fn links(world: &mut World) -> [Entity; 4] {
    [1, 2, 3, 4].map(|peer| {
        let remote = RemoteId(PeerId::Entity(peer));
        world.spawn((remote, Connected)).id()
    })
}

#[test]
fn one_frames_joins_go_in_the_order_of_their_keys_however_a_query_gives_them() {
    // In either order, the answered joins go in the order of their main keys, then their
    // session keys, and the join over another session's binding is refused. The x-only keys begin
    // 46… for byte 4 and 53… for byte 3, and the session keys 4d… for byte 2 and f9… for byte 8.
    let mut lobby = Lobby::new(setup(&[], &[])).unwrap();
    let joining = Joining::new(&lobby);
    let links = links(&mut World::new());
    let frame = [
        (links[0], joining.signed(4, 2)),
        (links[1], joining.signed(3, 8)),
        (
            links[2],
            joining.join(joining.delegation(1, 2).json(), 2, 4),
        ),
        (links[3], joining.signed(3, 2)),
    ];
    let expected = [links[0], links[3], links[1]];
    let mut checked = CheckedJoins::default();
    for reversed in [false, true] {
        let mut joins = frame.clone();
        if reversed {
            joins.reverse();
        }
        let joins = joins
            .into_iter()
            .map(|(link, join)| (link, joining.offered, join));
        lobby.offering.check_all(joins, &mut checked);
        let answered: Vec<Entity> = checked.answered.drain(..).map(|(link, _)| link).collect();
        assert_eq!(answered, expected, "reversed: {reversed}");
        assert_eq!(
            mem::take(&mut checked.refused),
            [(links[2], JoinError::Connect(ConnectError::BadAnswer))],
            "reversed: {reversed}"
        );
    }
}

#[test]
fn the_lobby_takes_a_join_only_with_a_delegation_and_an_answer_for_it() {
    let mut lobby = Lobby::new(setup(&[], &[])).unwrap();
    let joining = Joining::new(&lobby);
    let offered = joining.offered;
    assert_eq!(lobby.players, 2);
    let delegation = joining.delegation(1, 2);
    let join = |binding: u8, json: &str| joining.join(json, 2, binding);
    assert_eq!(
        lobby.offering.check(&offered, &join(3, delegation.json())),
        Ok(delegation.clone())
    );
    // An answer over another TLS session's binding, as a relay between two sessions gives, and a
    // delegation that is not an event.
    assert_eq!(
        lobby.offering.check(&offered, &join(4, delegation.json())),
        Err(JoinError::Connect(ConnectError::BadAnswer))
    );
    assert!(matches!(
        lobby.offering.check(&offered, &join(3, "{}")),
        Err(JoinError::Delegation(DelegationError::NotEvent(_)))
    ));
}

/// The place of the lobby's player seated at `link` in `world`, and whether the link joined; no
/// place of a link that is no lobby's player.
fn place(world: &World, link: Entity) -> (Option<u64>, bool) {
    let place = match world.get::<Seat>(link) {
        Some(Seat::Lobby(LobbySeat::Player { place, .. })) => Some(*place),
        _ => None,
    };
    (place, world.entity(link).contains::<Joined>())
}

#[test]
fn the_lobbys_players_take_its_player_slots_in_the_order_of_their_places() {
    // Two player slots. Each player takes the next place; a second join of one main key, from
    // another link, takes its place back, and dismisses its older link; a third player finds both
    // taken, and holds no seat.
    let lobby = Lobby::new(setup(&[], &[])).unwrap();
    let joining = Joining::new(&lobby);
    let mut app = App::new();
    Seat::follow(&mut app);
    app.add_plugins((TransportPlugin, MessagePlugin));
    NetProtocolPlugin::register_messages(&mut app);
    app.init_resource::<Clock>();
    let world = app.world_mut();
    let links = links(world);
    let take = |world: &mut World, link: Entity, main: u8| {
        lobby.seat_player(world, link, joining.delegation(main, main + 20))
    };
    assert_eq!(take(world, links[2], 1), Ok(()));
    assert_eq!(place(world, links[2]), (Some(0), true));
    assert_eq!(take(world, links[0], 1), Ok(()));
    assert_eq!(place(world, links[0]), (Some(0), true));
    assert!(matches!(
        world.get::<Seat>(links[2]),
        Some(Seat::Dismissed(_))
    ));
    assert_eq!(place(world, links[2]), (None, false));
    assert_eq!(take(world, links[1], 3), Ok(()));
    assert_eq!(place(world, links[1]), (Some(1), true));
    assert_eq!(take(world, links[3], 4), Err(JoinError::Full));
    assert_eq!(world.get::<Seat>(links[3]), None);
    assert!(lobby.is_full(2, 0));
    assert!(!lobby.is_full(1, 0));

    // The first player's link disconnects: it holds no seat and is no longer joined, so their
    // place is free, and a fourth player takes the next one, after every place still held.
    world.entity_mut(links[0]).remove::<Connected>();
    assert_eq!(world.get::<Seat>(links[0]), None);
    assert_eq!(place(world, links[0]), (None, false));
    assert_eq!(take(world, links[3], 5), Ok(()));
    assert_eq!(place(world, links[3]), (Some(2), true));

    // The match starts with the players in the order of their places, whatever order the world
    // gives their links in: the link of place 1 takes player slot 0, and the one of place 2
    // player slot 1.
    let mut seats = world.query::<(Entity, &Seat)>();
    let mut held: Vec<(Entity, &Seat)> = seats.iter(world).collect();
    held.reverse();
    let started = lobby.start(held);
    assert_eq!(
        started.clients,
        [
            (PlayerSlot::new(0), links[1]),
            (PlayerSlot::new(1), links[3])
        ]
    );
    let players: Vec<(PlayerSlot, Delegation)> = started
        .log
        .header()
        .players()
        .map(|(player_slot, delegation)| (player_slot, delegation.clone()))
        .collect();
    assert_eq!(
        players,
        [
            (PlayerSlot::new(0), joining.delegation(3, 23)),
            (PlayerSlot::new(1), joining.delegation(5, 25))
        ]
    );
}

#[test]
fn a_sessions_standing_counts_its_lobbys_open_player_slots_names_their_holders_then_its_phase() {
    // Two player slots, the mode's bot `walk` in one: one is open until a player takes it, who
    // then holds slot 0; the match names each slot's controller; a match that ended opens none and
    // names no one.
    let mut setup = setup(&[1], &[]);
    let walk = DeclaredName::new("walk").unwrap();
    let packages = TestMode::Lane.packages();
    setup.opening.bots =
        ServerBots::new([PlannedBot::mode(1, walk.clone())], None, &packages).unwrap();
    let lobby = Lobby::new(setup).unwrap();
    let joining = Joining::new(&lobby);
    let delegation = joining.delegation(1, 21);
    let mut app = App::new();
    Seat::follow(&mut app);
    app.add_plugins((TransportPlugin, MessagePlugin));
    NetProtocolPlugin::register_messages(&mut app);
    app.init_resource::<Clock>();
    app.insert_resource(SessionStanding::OPENING);
    app.insert_resource(ServerSession::Lobby(Box::new(lobby)));
    let world = app.world_mut();
    let follow = |world: &mut World| {
        world.run_system_once(SessionStanding::follow).unwrap();
        world.resource::<SessionStanding>().clone()
    };
    let bot = ListedSlot {
        player_slot: 1,
        holder: SlotHolder::Bot { name: Some(walk) },
    };
    let player = ListedSlot {
        player_slot: 0,
        holder: SlotHolder::Player {
            main: *delegation.main_key(),
            name: delegation.terms().name.clone(),
        },
    };
    let standing = |phase, open, roster: &[ListedSlot]| SessionStanding {
        phase,
        open,
        roster: roster.to_vec(),
    };
    assert_eq!(
        follow(world),
        standing(ListingPhase::Waiting, 1, std::slice::from_ref(&bot))
    );
    let link = links(world)[0];
    let ServerSession::Lobby(lobby) = mem::take(&mut *world.resource_mut::<ServerSession>()) else {
        unreachable!("the lobby just inserted");
    };
    assert_eq!(lobby.seat_player(world, link, delegation), Ok(()));
    *world.resource_mut::<ServerSession>() = ServerSession::Lobby(lobby);
    let seated = [player.clone(), bot];
    assert_eq!(follow(world), standing(ListingPhase::Waiting, 0, &seated));
    // The match's log names the player and the bot; of no server's bots, the bot by no name.
    let ServerSession::Lobby(lobby) = mem::take(&mut *world.resource_mut::<ServerSession>()) else {
        unreachable!("the lobby seated its player");
    };
    let mut seats = world.query::<(Entity, &Seat)>();
    let started = lobby.start(seats.iter(world));
    assert_eq!(
        SessionStanding::of_log(&started.log, Some(&started.bots)),
        seated
    );
    let nameless = ListedSlot {
        player_slot: 1,
        holder: SlotHolder::Bot { name: None },
    };
    assert_eq!(
        SessionStanding::of_log(&started.log, None),
        [player, nameless]
    );
    *world.resource_mut::<ServerSession>() = ServerSession::Ended;
    assert_eq!(follow(world), standing(ListingPhase::Ended, 0, &[]));
}

#[test]
fn a_watched_lobby_starts_only_with_its_watcher() {
    let mut watched = setup(&[0], &[1]);
    watched.opening.start = LobbyStart::Watched;
    let lobby = Lobby::new(watched).unwrap();
    assert_eq!(lobby.players, 0);
    assert!(!lobby.is_full(0, 0));
    assert!(lobby.is_full(0, 1));
    assert!(!lobby.is_full(1, 1));
}

#[test]
fn a_servers_new_session_opens_every_player_slot_by_the_lan_rules_and_keeps_its_files() {
    let test_dir = TestDir::new();
    let data = ServerDir::open(&test_dir.path("data")).unwrap();
    let opening = |bots: &[u32]| opening(bots, &[]);
    // The lane mode's 2 player slots, both players', at its default and only rate of 30 Hz; the
    // seed chain of 1024 segments from the server's entropy, every byte 5.
    let lobby = Lobby::open(opening(&[]), &data).unwrap();
    let terms = lobby.terms();
    assert_eq!(
        terms.player_slots,
        [PlayerSlotPlan::Player, PlayerSlotPlan::Player]
    );
    assert_eq!(terms.tick_hz.get(), 30);
    assert_eq!(terms.inputs, InputRules::LAN);
    let seed_chain = SeedChain::new([5; 32], SegmentCount::new(1024).unwrap());
    assert_eq!(terms.seed_commitment, seed_chain.commitment());
    assert!(lobby.files.is_some());
    // A bot of a player slot the mode does not have opens no session.
    assert!(matches!(
        Lobby::open(opening(&[2]), &data),
        Err(LobbyOpenError::Lobby(LobbyError::NoSuchPlayerSlot(player_slot))) if player_slot.get() == 2
    ));
}
