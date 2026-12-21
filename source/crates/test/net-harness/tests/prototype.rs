//! The prototype of milestone 1: the sim schedule in the network stack's `World`, a server and one
//! predicting client over in-process channels, and the server's session log replayed in a bare
//! `World` with the same state hash after every tick.
use std::panic;
use std::sync::Arc;

use bevy_app::{App, AppExit};
use bevy_ecs::entity::Entity;
use bevy_ecs::query::With;
use campfire_actions::{ActionProgress, AttackAim};
use campfire_capabilities::Order;
use campfire_combat::Respawn;
use campfire_common::{DeclaredName, PlayerSlot, Tick, Ticks};
use campfire_harness::{ArchetypeWatch, HeroWalk};
use campfire_host::{InputMessage, InputMessageRefused, JoinState, SessionEnd};
use campfire_math::{Num, Vec3};
use campfire_mode::{MatchResult, ModeState, ModeWorld};
use campfire_net_connection::{Client, Connected};
use campfire_net_emulator::LinkModel;
use campfire_net_harness::{InProcessMatch, InProcessSetup, InProcessSetupBuilder};
use campfire_net_messages::MessageSender;
use campfire_net_prediction::{PredictionSetup, RollbackMode};
use campfire_net_replication::{Predicted, PredictionTarget, Replicate};
use campfire_net_stepper::AppId;
use campfire_orders::OrdersDirective;
use campfire_players::{PlayerResources, PlayersWorld, ResourcesData};
use campfire_projectiles::Projectile;
use campfire_protocol::{InputError, Signature};
use campfire_script::StateValue;
use campfire_session::internals::SimServerWorldInternals;
use campfire_session::{InputChannel, LinkLost, PendingOrders, SimServerWorld, StopRequest};
use campfire_sim::{EntityIndex, Position, SimTick, SimWorld, StableId, Unpredicted};
use campfire_stats::{Applier, Modifiers, Stats, StatsWorld};
use campfire_store::internals::TestDir;
use campfire_test_packages::TestMode;
use campfire_units::{
    AudienceAll, AudienceNone, DashTo, Dead, Destination, ForcedMove, ForcedStep, GroundPoint,
    Life, MapBook, MoveStep, Owner, PoolId, Units, UnitsWorld,
};
use campfire_values::{Names, PackageIndex, Relation, Relations, ResourceId, Team};

/// Frames of match: one tick each.
const MATCH_FRAMES: usize = 120;
const fn move_to(x: i64, z: i64) -> OrdersDirective {
    OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        },
    }
}

/// Where client 0's hero stands and walks to in `end`.
fn hero(local: &InProcessMatch, end: AppId) -> HeroWalk {
    HeroWalk::of(local.unit(end, local.avatar(0)))
}

/// The ticks the client runs ahead of the server. An order shows on the server `lead + 1` steps
/// after the client sends it: it is stamped `lead` ticks ahead, and moves the hero in that tick's
/// step. The server's state of a tick the client predicted reaches it as many steps on.
fn lead(local: &InProcessMatch) -> u64 {
    local.next_tick(AppId::Client(0)) - local.next_tick(AppId::Server)
}

/// A match of a client that rolls back by `rollback`, against a server of `server_frames` frames a
/// tick that ran `shift` frames alone before it: the server and the replay of its log agree on
/// every tick. `Check` rolls the client back only on a misprediction; `Always` on every confirmed
/// update, so the client runs the sim again from the server's state many times. A server of 3
/// frames a tick receives an input in the step's first frame, and runs the tick in one of the
/// three, as the frames it ran alone before shift it: in two of the three, the input arrives in a
/// frame that runs no tick, and must be logged all the same. On the server, each unit spawns
/// whole, the parts its replication takes among them, which its kind's marker requires. Each case
/// is a test of its own, as the five ran past the bound of one (02-engine-core.md, A match test
/// past 1 s splits by its cases or joins its mode's scripted match).
fn server_and_replay_agree_on_every_tick(rollback: RollbackMode, server_frames: u32, shift: u32) {
    let packages = InProcessMatch::lane_packages(&InProcessSetup::SOLO);
    let case = format!("{rollback:?}, {server_frames} frames, shift {shift}");
    let setup = InProcessSetup::solo(rollback, server_frames, InProcessMatch::SEED_CHAIN);
    let mut local = InProcessMatch::of_mode(setup, Arc::clone(&packages));
    for _ in 0..shift {
        local.server_frame();
    }
    let mut watch = ArchetypeWatch::of(local.server_mut().world_mut());
    local.start_match();
    // The ticks the server ran while the client learned the match started.
    let started = local.server().world().resource::<SimTick>().start().get();
    for frame in 0..MATCH_FRAMES {
        match frame {
            10 => local.order(0, move_to(0, 5)),
            50 => local.order(0, move_to(-2, 5)),
            _ => {}
        }
        local.step();
        watch.tick(local.server().world(), u64::try_from(frame).unwrap());
    }
    watch.assert_kept();

    let arrived = HeroWalk {
        position: Vec3::from((-2, 0, 5)),
        destination: Destination::default(),
    };
    assert_eq!(hero(&local, AppId::Server), arrived, "{case}");
    assert_eq!(hero(&local, AppId::Client(0)), arrived, "{case}");
    let client_hero = local.unit(AppId::Client(0), local.avatar(0));
    assert!(
        client_hero.contains::<Predicted>() && !client_hero.contains::<Unpredicted>(),
        "{case}"
    );
    let rollbacks = local.rollbacks(0);
    // The client stamps each order with the tick it predicts it in, and runs ahead of the
    // server, so the server applies it in that tick: nothing is mispredicted, and a client
    // that checks rolls back never. One that always rolls back does so for each server
    // update it takes: one a frame of the match, and the one of its start.
    let expected = match rollback {
        RollbackMode::Check => 0,
        _ => u64::try_from(MATCH_FRAMES + 1).unwrap(),
    };
    assert_eq!(rollbacks, expected, "{case}");

    let link = local.link(0);
    let server_world = local.server().world();
    assert_eq!(
        server_world.link_player_slot(link),
        Some(PlayerSlot::new(0)),
        "{case}"
    );
    let record = local.server_record();
    let ticks = started + u64::try_from(MATCH_FRAMES).unwrap();
    assert_eq!(
        u64::try_from(record.live.totals().len()).unwrap(),
        ticks,
        "{case}"
    );
    assert_eq!(record.log().next_tick(), Tick::new(ticks), "{case}");
    let replayed = record.replayed(local.packages());
    assert_eq!(record.live.difference(&replayed), None, "{case}");
}

#[test]
fn a_client_that_checks_and_its_server_and_replay_agree_on_every_tick() {
    server_and_replay_agree_on_every_tick(RollbackMode::Check, 1, 0);
}

#[test]
fn a_client_that_always_rolls_back_and_its_server_and_replay_agree_on_every_tick() {
    server_and_replay_agree_on_every_tick(RollbackMode::Always, 1, 0);
}

#[test]
fn a_server_of_three_frames_a_tick_and_its_replay_agree_on_every_tick() {
    server_and_replay_agree_on_every_tick(RollbackMode::Check, 3, 0);
}

#[test]
fn a_server_of_three_frames_a_tick_shifted_a_frame_and_its_replay_agree_on_every_tick() {
    server_and_replay_agree_on_every_tick(RollbackMode::Check, 3, 1);
}

#[test]
fn a_server_of_three_frames_a_tick_shifted_two_frames_and_its_replay_agree_on_every_tick() {
    server_and_replay_agree_on_every_tick(RollbackMode::Check, 3, 2);
}

#[test]
fn a_burst_of_orders_waits_for_later_stamps_and_a_forged_message_ends_its_link() {
    let mut local = InProcessMatch::new(InProcessSetup::SOLO);
    local.start_match();
    // Six moves in one frame, past the session's 4 inputs a tick: the client stamps 4 now and 2
    // in the next tick, so the server refuses none, and the last move is where the hero ends.
    for x in 1..=5 {
        local.order(0, move_to(x, 1));
    }
    local.order(0, move_to(-2, 5));
    for _ in 0..=lead(&local) {
        local.step();
    }
    assert_ne!(
        hero(&local, AppId::Server).destination,
        Destination::default()
    );
    let mut frames = 0;
    while hero(&local, AppId::Server).destination != Destination::default() {
        assert!(frames < 80, "the hero arrives");
        local.step();
        frames += 1;
    }
    let arrived = HeroWalk {
        position: Vec3::from((-2, 0, 5)),
        destination: Destination::default(),
    };
    assert_eq!(hero(&local, AppId::Server), arrived);
    let link = local.link(0);
    let refused = |local: &InProcessMatch| {
        let world = local.server().world();
        (
            world.link_player_slot(link),
            world
                .get_entity(link)
                .is_ok_and(|link| link.contains::<Connected>()),
        )
    };
    assert_eq!(refused(&local), (Some(PlayerSlot::new(0)), true));

    // A message whose signature the player's session key did not make, stamped for the next tick
    // so that only its signature is wrong: the server refuses it, and ends the link.
    let next_tick = Tick::new(local.next_tick(AppId::Server));
    let forged = InputMessage::new([(next_tick, &b""[..])], Signature::from_bytes([0; 64]));
    let world = local.client_mut(0).world_mut();
    let mut clients = world.query_filtered::<Entity, With<Client>>();
    let client = clients.single(world).unwrap();
    MessageSender::send_in::<_, InputChannel>(world, client, forged);
    // A perfect link carries it in the step it is sent. The ended link carries the slot no more,
    // the connection layer despawns it, and its player's grace period runs.
    local.step();
    assert_eq!(refused(&local), (None, false));
    assert_eq!(
        local.log_check().take::<InputMessageRefused>(),
        [InputMessageRefused {
            player_slot: PlayerSlot::new(0),
            next_tick,
            error: InputError::BadSignature,
        }]
    );
}

#[test]
fn a_dead_hero_stays_where_it_died_then_respawns_at_its_spawn_on_the_server_and_its_client() {
    let mut local = InProcessMatch::new(InProcessSetup::SOLO);
    local.start_match();
    // The client predicts on the ground and with the life pool the server's mode installs.
    let (server, client) = (local.server().world(), local.client(0).world());
    assert_eq!(client.resource::<MapBook>(), server.resource::<MapBook>());
    assert_eq!(client.life_pool(), Some(PoolId::FIRST));
    assert_eq!(server.life_pool(), Some(PoolId::FIRST));
    // The hero walks to (4, 0), 4 m from the east tower at (8, 0), which reaches 6.25 m from its
    // edge and hits for 150 of its 600: the fourth hit kills it where it stands.
    local.order(0, move_to(4, 0));
    let hero_id = local.avatar(0);
    let dead = |local: &InProcessMatch, end| local.unit(end, hero_id).contains::<Dead>();
    let rollbacks = |local: &InProcessMatch| local.rollbacks(0);
    // While it attacks, the client holds the tower's target, the hero, and its projectiles in
    // flight, to draw them.
    let client_sees = |local: &InProcessMatch| {
        let world = local.client(0).world();
        let units = || world.resource::<EntityIndex>().iter();
        let aimed = units().any(|(_, entity)| {
            let unit = world.entity(entity);
            unit.get::<ActionProgress>()
                .and_then(ActionProgress::attack_target)
                == Some(AttackAim::Enemy(hero_id))
                && !unit.contains::<MoveStep>()
        });
        let shot = units().any(|(_, entity)| world.entity(entity).contains::<Projectile>());
        [aimed, shot]
    };
    let mut seen = [false; 2];
    let mut frames = 0;
    while !dead(&local, AppId::Server) {
        assert!(frames < 400, "the tower kills the hero");
        local.step();
        frames += 1;
        let now = client_sees(&local);
        seen = [seen[0] || now[0], seen[1] || now[1]];
    }
    assert_eq!(seen, [true, true]);
    let died_in = local.server().world().resource::<SimTick>().start().get() - 1;
    // The server sent the death in the step it ran it, and the client takes it in the next one:
    // it corrects the ticks it predicted ahead, once.
    local.step();
    assert_eq!(rollbacks(&local), 1);
    // An order after its death moves it on neither end, and needs no correction.
    local.order(0, move_to(-4, 0));
    for _ in 0..=lead(&local) {
        local.step();
    }
    let at = |x: i16, z: i16| HeroWalk {
        position: Vec3::from((x, 0, z)),
        destination: Destination::default(),
    };
    assert_eq!(hero(&local, AppId::Server), at(4, 0));
    assert_eq!(hero(&local, AppId::Client(0)), at(4, 0));
    assert!(dead(&local, AppId::Client(0)));
    let health = |local: &InProcessMatch| {
        let hero = local.unit(AppId::Client(0), hero_id);
        hero.get::<Life>().unwrap().current()
    };
    assert_eq!(health(&local), Num::ZERO);
    assert_eq!(rollbacks(&local), 1);

    // The lane mode respawns a hero 5000 ms later: 150 ticks at 30 a second, from the end of the
    // tick it died in. It stands at its team's spawn, (0, −2), with its 600 health, on both ends,
    // and the client, which learned the respawn ahead, needs no correction.
    let back = Respawn {
        at: Tick::new(died_in + 1 + 150),
    };
    assert_eq!(
        local.unit(AppId::Client(0), hero_id).get::<Respawn>(),
        Some(&back)
    );
    while dead(&local, AppId::Server) {
        local.step();
    }
    let respawned_in = local.server().world().resource::<SimTick>().start().get() - 1;
    assert_eq!(respawned_in, back.at.get());
    assert_eq!(hero(&local, AppId::Server), at(0, -2));
    assert_eq!(hero(&local, AppId::Client(0)), at(0, -2));
    assert!(!dead(&local, AppId::Client(0)));
    assert_eq!(health(&local), Num::int(600));
    assert_eq!(rollbacks(&local), 1);
}

#[test]
fn a_fallen_tower_ends_the_match_on_the_server_its_client_and_a_spectator() {
    let test_dir = TestDir::new();
    let mut local = InProcessMatch::new(
        InProcessSetup::SOLO
            .into_builder()
            .max_spectators(1)
            .build(),
    );
    local.keep_data(test_dir.path("data"));
    local.start_match();
    let spectator = local.add_spectator();
    local.step_until(300, |local| {
        let state = local.client(spectator).world().resource::<JoinState>();
        state.watching_clock().is_some()
    });
    // The east tower, of team 1, the one unit of that team that neither walks nor has an owner,
    // falls to one strike: the walker's attack on it ends the match, and the west, team 0, wins.
    let world = local.server().world();
    let tower = local.tower(Team::new(1));
    let tower_entity = world.entity_of(tower).unwrap();
    let frail = Life::full(Num::EPSILON);
    local
        .server_mut()
        .world_mut()
        .entity_mut(tower_entity)
        .insert(frail);
    // The tower, at (8, -3), stands out of the walker's sight at (0, -2): an attack on it does
    // nothing, on the server and on the client, which does not hold it.
    let hero_id = local.avatar(0);
    let slots =
        |local: &InProcessMatch, end| local.unit(end, hero_id).get::<ActionProgress>().copied();
    let attacking = |local: &InProcessMatch, end| slots(local, end)?.attacking();
    let start = hero(&local, AppId::Server);
    local.order(0, OrdersDirective::Attack { target: tower });
    for _ in 0..lead(&local) + 2 {
        local.step();
        assert_eq!(attacking(&local, AppId::Server), None);
        assert_eq!(attacking(&local, AppId::Client(0)), None);
    }
    assert_eq!(hero(&local, AppId::Server), start);
    // Once the walker walks east until its client holds the tower, the same attack takes effect.
    local.order(0, move_to(4, -2));
    let held = |local: &InProcessMatch| {
        let index = local.client(0).world().resource::<EntityIndex>();
        index.get(tower).is_some()
    };
    let mut frames = 0;
    while !held(&local) {
        assert!(frames < 200, "the walker comes to see the tower");
        local.step();
        frames += 1;
    }
    local.order(0, OrdersDirective::Attack { target: tower });
    // The client starts the walker's attack as the server does: the first windup each shows has
    // the same target, start and cooldowns.
    let mut windups = [None, None];
    let mut frames = 0;
    while local.server().world().match_end().is_none() {
        assert!(frames < 400, "the walker fells the tower");
        local.step();
        frames += 1;
        for (windup, end) in windups.iter_mut().zip([AppId::Server, AppId::Client(0)]) {
            if windup.is_none() {
                *windup = slots(&local, end)
                    .filter(|slots| slots.attacking() == Some(AttackAim::Enemy(tower)));
            }
        }
    }
    let [server, client] = windups;
    assert!(server.is_some());
    assert_eq!(client, server);
    let end = local.server().world().match_end().unwrap();
    assert_eq!(end.result(), MatchResult::Won(Team::new(0)));
    local.step();
    assert_eq!(local.client(0).world().match_end(), Some(end));
    // A spectator holds the match's entity, and its end with it (10-replication-audiences.md, The
    // match and each player are entities).
    assert_eq!(local.client(spectator).world().match_end(), Some(end));

    // After the end neither end moves the hero, and the server's tick still counts on.
    let still = hero(&local, AppId::Server);
    let tick = local.server().world().resource::<SimTick>().start();
    local.order(0, move_to(-6, 0));
    let steps = lead(&local) + 1;
    for _ in 0..steps {
        local.step();
    }
    assert_eq!(hero(&local, AppId::Server), still);
    assert_eq!(hero(&local, AppId::Client(0)).position, still.position);
    // A step runs one tick of the server's.
    let after = local.server().world().resource::<SimTick>().start();
    assert_eq!(after, tick.after(Ticks::new(steps)));

    // A second login of the player, which sits after the end, learns it as it sits.
    let second = local.add_client(0);
    let ended = |local: &InProcessMatch| local.client(second).world().match_end();
    local.step_until(300, |local| ended(local).is_some());
    assert_eq!(ended(&local), Some(end));
    // The first client loses its link once told of the newer login.
    for _ in 0..5 {
        local.step();
    }
    assert_eq!(local.log_check().take::<LinkLost>().len(), 1);
    // The session runs on while its players hold their links, and a stop ends it, as its match
    // ended.
    let world = local.server_mut().world_mut();
    assert_eq!(world.session_end(StopRequest::NotAsked), None);
    assert_eq!(
        world.session_end(StopRequest::Asked),
        Some(SessionEnd::MatchEnded)
    );
    assert_eq!(world.exit_due(StopRequest::Asked), Some(AppExit::Success));
}

#[test]
fn a_slow_and_a_stun_end_on_the_client_in_the_tick_they_end_on_the_server() {
    let mut local = InProcessMatch::new(InProcessSetup::SOLO);
    local.start_match();
    // The hero walks off the lane, where nothing meets it: 16.5 m at 0.25 m a tick, so it still
    // walks when both modifiers end, 30 and 15 ticks after the client learns each.
    local.order(0, move_to(-16, -6));
    for _ in 0..=lead(&local) {
        local.step();
    }
    assert_ne!(
        hero(&local, AppId::Server).destination,
        Destination::default()
    );
    let rollbacks = |local: &InProcessMatch| local.rollbacks(0);
    let avatar = local.avatar(0);
    let carries = |local: &InProcessMatch, end| {
        let modifiers = local.unit(end, avatar).get::<Modifiers>();
        modifiers.is_some_and(|modifiers| *modifiers != Modifiers::default())
    };
    for name in ["slow", "stun"] {
        let world = local.server_mut().world_mut();
        let modifier = Stats::modifier(world, PackageIndex::MODE, name).unwrap();
        Stats::give_modifier(world, avatar, modifier, Applier::MODE);
        let mut frames = 0;
        while !carries(&local, AppId::Client(0)) {
            local.step();
            frames += 1;
            assert!(frames < 30, "the client learns the {name}");
        }
        // Learning it may roll the client back; from then on it predicts the hero's walk with
        // the modifier, and without it once it ends, as the server runs it.
        let learned = rollbacks(&local);
        while carries(&local, AppId::Server) || carries(&local, AppId::Client(0)) {
            local.step();
            frames += 1;
            assert!(frames < 60, "the {name} ends");
        }
        for _ in 0..=lead(&local) {
            local.step();
        }
        assert_eq!(rollbacks(&local), learned, "{name}");
        assert_ne!(
            hero(&local, AppId::Server).destination,
            Destination::default()
        );
    }
}

#[test]
fn a_client_continues_a_dash_it_learns_of_as_the_server_runs_it() {
    let mut local = InProcessMatch::new(InProcessSetup::SOLO);
    local.start_match();
    // The hero walks off the lane, where nothing meets it, as in the stun's test. The server
    // dashes it 6 m along −x, a fifth of a meter a tick, 30 ticks: it learns the dash some
    // ticks in, and predicts the rest of it, and its walk again once it ends, as the server
    // runs them.
    local.order(0, move_to(-16, -6));
    for _ in 0..=lead(&local) {
        local.step();
    }
    let rollbacks = |local: &InProcessMatch| local.rollbacks(0);
    let hero_id = local.avatar(0);
    let dashing = |local: &InProcessMatch, end| local.unit(end, hero_id).contains::<ForcedMove>();
    let entity = local.server().world().entity_of(hero_id).unwrap();
    let world = local.server_mut().world_mut();
    let position = world.get::<Position>(entity).unwrap().get();
    let to = Vec3::new(position.x - Num::int(6), position.y, position.z);
    let step = ForcedStep::new(Num::ONE / 5).unwrap();
    world.entity_mut(entity).insert(ForcedMove::Dash {
        to: DashTo::Point(to),
        step,
    });
    let mut frames = 0;
    while !dashing(&local, AppId::Client(0)) {
        local.step();
        frames += 1;
        assert!(frames < 30, "the client learns the dash");
    }
    let learned = rollbacks(&local);
    while dashing(&local, AppId::Server) || dashing(&local, AppId::Client(0)) {
        local.step();
        frames += 1;
        assert!(frames < 60, "the dash ends");
    }
    for _ in 0..=lead(&local) {
        local.step();
    }
    assert_eq!(rollbacks(&local), learned);
    assert_ne!(
        hero(&local, AppId::Server).destination,
        Destination::default()
    );
}

#[test]
fn the_client_takes_the_relations_a_script_sets() {
    let mut local = InProcessMatch::new(InProcessSetup::SOLO);
    local.start_match();
    // The client holds the relations from its first replication, on the match's entity.
    let relations = |app: &App| {
        let world = app.world();
        let entity = world.match_entity()?;
        world.get::<Relations>(entity).cloned()
    };
    while relations(local.client(0)).is_none() {
        local.step();
    }
    assert_eq!(relations(local.client(0)), Some(Relations::default()));
    let (west, east) = (Team::new(0), Team::new(1));
    Units::set_relation(
        local.server_mut().world_mut(),
        west,
        east,
        Relation::Neutral,
    );
    // The server sends them in its frame of the next step, and the client takes them in the step
    // after.
    local.step();
    local.step();
    let set = relations(local.server());
    assert_ne!(set, Some(Relations::default()));
    assert_eq!(relations(local.client(0)), set);
}

#[test]
fn each_link_holds_its_own_players_resources_and_every_link_the_match_and_its_players() {
    // The proving mode for two players, with a server frame a tick: each holds its income of 100
    // gold from the start, and 100 more every 5 s, 100 ticks at its 20 Hz; its state's `joined`
    // goes to every client, and `left` to none.
    let packages = TestMode::Proving.packages();
    let resources = packages.data().section_or_default::<ResourcesData>();
    let resources: Names<ResourceId> = Names::unique(resources.0.iter().map(DeclaredName::as_str));
    let gold = resources.named("gold").unwrap();
    let setup = InProcessSetup::solo(RollbackMode::Check, 1, InProcessMatch::SEED_CHAIN)
        .into_builder()
        .players(2)
        .build();
    let mut local = InProcessMatch::of_mode(setup, Arc::new(packages));
    local.start_match();
    // A player's gold as `app` holds it: `None` for a player's entity it lacks, `Some(None)` for
    // one whose resources it lacks.
    let gold_of = |app: &App, slot| {
        let world = app.world();
        let entity = world.player_entity(PlayerSlot::new(slot))?;
        Some(
            world
                .get::<PlayerResources>(entity)
                .map(|held| held.amount(gold)),
        )
    };
    let both_held = |local: &InProcessMatch| {
        (0..2).all(|client| (0..2).all(|slot| gold_of(local.client(client), slot).is_some()))
    };
    while !both_held(&local) {
        local.step();
    }
    // Past the first income, every client holds both players' entities, its own player's gold
    // as the server holds it, and never the other's.
    let mut frames = 0;
    while gold_of(local.server(), 0) != Some(Some(200)) {
        assert!(frames < 200, "the income comes");
        local.step();
        frames += 1;
        for (client, other) in [(0, 1), (1, 0)] {
            assert_eq!(gold_of(local.client(client), other), Some(None));
        }
    }
    local.step();
    local.step();
    for client in 0..2 {
        let own = u32::try_from(client).unwrap();
        assert_eq!(gold_of(local.client(client), own), Some(Some(200)));
        assert_eq!(gold_of(local.client(client), 1 - own), Some(None));
    }
    // The mode's state that goes to all reaches each client, and the rest none.
    for app in [local.server(), local.client(0), local.client(1)] {
        let world = app.world();
        let entity = world.match_entity().unwrap();
        let all = world
            .get::<ModeState<AudienceAll>>(entity)
            .map(ModeState::values);
        assert_eq!(all, Some(&[StateValue::Int(-1)][..]));
    }
    let none = |app: &App| {
        let world = app.world();
        world
            .get::<ModeState<AudienceNone>>(world.match_entity().unwrap())
            .is_some()
    };
    assert!(none(local.server()) && !none(local.client(0)) && !none(local.client(1)));
}

#[test]
fn each_players_client_rolls_back_as_the_setup_gives_for_that_player() {
    let mut rollbacks = [RollbackMode::Check; InProcessSetup::MAX_PLAYERS];
    rollbacks[1] = RollbackMode::Always;
    let setup = InProcessSetup::duo(LinkModel::perfect(), InProcessMatch::SEED_CHAIN)
        .into_builder()
        .rollbacks(rollbacks)
        .build();
    // A setup past its bounds does not build: 7 players of 6 at most, a server of no frame.
    let builds = |builder: InProcessSetupBuilder| panic::catch_unwind(|| builder.build()).is_ok();
    let builder = || setup.clone().into_builder();
    assert!(builds(builder().players(6)));
    assert!(!builds(builder().players(7)));
    assert!(!builds(builder().server_frames(0)));
    let local = InProcessMatch::new(setup);
    let mode = |client: usize| {
        let world = local.client(client).world();
        world.resource::<PredictionSetup>().rollback_setup.mode
    };
    // `RollbackMode` compares by no `PartialEq`, so by its pattern.
    let modes = [mode(0), mode(1)];
    assert!(
        matches!(modes, [RollbackMode::Check, RollbackMode::Always]),
        "{modes:?}"
    );
}

/// How a client holds a unit: predicted, as the server sends it, or with no marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Predicted,
    Unpredicted,
    Unmarked,
}

/// A match of two players whose first player's hero changes owner, and the hero's stable id.
#[derive(Debug)]
struct Handoff {
    local: InProcessMatch,
    hero: StableId,
}

impl Handoff {
    /// Frames the scenario waits for a change to reach the clients, at most.
    const FRAMES: usize = 60;

    fn entity_in(&self, app: &App) -> Entity {
        app.world().entity_of(self.hero).unwrap()
    }

    fn held(&self, client: usize) -> Held {
        let app = self.local.client(client);
        let unit = app.world().entity(self.entity_in(app));
        match (unit.contains::<Predicted>(), unit.contains::<Unpredicted>()) {
            (true, false) => Held::Predicted,
            (false, true) => Held::Unpredicted,
            (false, false) => Held::Unmarked,
            (true, true) => panic!("a client holds a unit predicted and unpredicted"),
        }
    }

    fn at(&self, end: AppId) -> Vec3 {
        let app = self.local.app(end);
        app.world()
            .get::<Position>(self.entity_in(app))
            .unwrap()
            .get()
    }

    fn slot(&self, client: usize) -> PlayerSlot {
        let world = self.local.server().world();
        world.link_player_slot(self.local.link(client)).unwrap()
    }

    /// Gives the hero to `owner` on the server, or takes its owner, in the server's next tick, as
    /// the sim does.
    fn set_owner(&mut self, owner: Option<PlayerSlot>) {
        let hero = self.hero;
        self.local.server_fixed_update(move |world| {
            let mut unit = world.entity_mut(world.entity_of(hero).unwrap());
            match owner {
                Some(slot) => unit.insert(Owner::new(slot)),
                None => unit.remove::<Owner>(),
            };
        });
    }

    /// Steps every end until `done`.
    fn step_until(&mut self, done: impl Fn(&Self) -> bool) {
        for _ in 0..Self::FRAMES {
            if done(self) {
                return;
            }
            self.local.step();
        }
        assert!(done(self), "the change reaches the clients");
    }

    /// Steps the server and the first client alone until `done`.
    fn step_first_until(&mut self, done: impl Fn(&Self) -> bool) {
        for _ in 0..Self::FRAMES {
            if done(self) {
                return;
            }
            self.local.client_frame(0);
            for _ in 0..self.local.setup().server_frames() {
                self.local.server_frame();
            }
        }
        assert!(done(self), "the change reaches the first client");
    }
}

#[test]
fn a_unit_whose_owner_changes_mid_match_is_predicted_by_its_new_owners_client_alone() {
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    let hero = local.avatar(0);
    let mut game = Handoff { local, hero };
    let held_in = |app: &App| app.world().entity_of(hero).is_some();
    game.step_until(|game| held_in(game.local.client(0)) && held_in(game.local.client(1)));
    assert_eq!(
        (game.held(0), game.held(1)),
        (Held::Predicted, Held::Unpredicted)
    );
    let (first, second) = (game.slot(0), game.slot(1));

    // The hero walks under its first owner, and the server gives it to the second player's
    // player_slot on its way, as soon as it left its spawn: the second client takes it predicted,
    // with its state as the server last sent it, and rolls back once to bring it to its own tick;
    // the first takes it unpredicted. The second player's hero stands at its spawn, (0, 2), and
    // sees 6 m: the first hero walks within 5 m of it, so the second client, which receives what
    // its team sees, holds it throughout.
    let spawn = game.at(AppId::Server);
    game.local.order(0, move_to(-4, -1));
    game.step_until(|game| game.at(AppId::Server) != spawn);
    game.set_owner(Some(second));
    game.step_until(|game| (game.held(0), game.held(1)) == (Held::Unpredicted, Held::Predicted));
    // The second client orders it, predicts the walk, and agrees with the server and the first
    // client where it ends, with no more rollbacks.
    game.local
        .client_mut(1)
        .world_mut()
        .resource_mut::<PendingOrders>()
        .push(Order::one(hero, move_to(3, -1)));
    let end = Vec3::from((3, 0, -1));
    game.step_until(|game| {
        [AppId::Server, AppId::Client(0), AppId::Client(1)]
            .into_iter()
            .all(|at| game.at(at) == end)
    });
    assert_eq!((game.local.rollbacks(0), game.local.rollbacks(1)), (0, 1));

    // A unit with no owner is the server's alone: no client predicts it. Given back to the first
    // player's player slot, the first client predicts it again.
    game.set_owner(None);
    game.step_until(|game| (game.held(0), game.held(1)) == (Held::Unpredicted, Held::Unpredicted));
    game.set_owner(Some(first));
    game.step_until(|game| game.held(0) == Held::Predicted);
    // No client predicts a unit whose owner has no placed link: given to the second player's
    // slot as its link is gone, it leaves the first client's prediction, and none takes it. The
    // second client runs no more frames: one whose link is cut tries it again, which this
    // scenario does not follow.
    game.local.cut_link(1);
    game.step_first_until(|game| {
        let server = game.local.server().world();
        server.link_player_slot(game.local.link(1)).is_none()
    });
    game.set_owner(Some(second));
    game.step_first_until(|game| game.held(0) == Held::Unpredicted);
    let server = game.local.server();
    let unit = server.world().entity(game.entity_in(server));
    let none = PredictionTarget::to_links([]);
    assert!(unit.contains::<Replicate>() && unit.get::<PredictionTarget>() == Some(&none));
}
