//! Whole matches of the lane mode between two scripted players, through perfect links and through
//! delayed ones, checked on the server, on both clients and in the replayed log.

use std::sync::Arc;

use bevy_app::App;
use campfire_actions::SlotTimes;
use campfire_bots::OrderScript;
use campfire_common::{PlayerSlot, Tick};
use campfire_host::VitalsSampler;
use campfire_math::{Num, Vec3};
use campfire_net_emulator::LinkModel;
use campfire_net_harness::{InProcessMatch, InProcessSetup, LinkLayout};
use campfire_net_stepper::AppId;
use campfire_orders::OrdersDirective;
use campfire_package::ModePackages;
use campfire_players::CommandedUnits;
use campfire_protocol::LogReplay;
use campfire_runner::Session;
use campfire_session::ServerVitals;
use campfire_sim::{Addressee, Command, MatchRate, Position, SimWorld, StableId, UnreadCounts};
use campfire_stats::Pools;
use campfire_threads::Parallel;
use campfire_units::{Body, Dead, GroundPoint, Life, PoolId, SeenBy};
use campfire_values::{NameId, Team};
use campfire_vitals::HistogramSummary;

/// The ticks of the 1v1, to its last assertion: each hero's second order, of tick 450, sends it
/// from its spawn to its end, the east's the further, √13 m, which a quarter meter a tick walks
/// in the 15 ticks from 450 to 464.
const MATCH_TICKS: u64 = 465;
/// The lane mode's respawn, 5000 ms at 30 ticks a second, from the end of the tick of death.
const RESPAWN_TICKS: u64 = 150;

/// Where a hero stands in an app, and whether it is dead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hero {
    position: Vec3,
    dead: bool,
}

fn hero(app: &App, id: StableId) -> Hero {
    let world = app.world();
    let unit = world.entity_ref_of(id).unwrap();
    Hero {
        position: unit.get::<Position>().unwrap().get(),
        dead: unit.contains::<Dead>(),
    }
}

fn signed(tick: u64) -> i64 {
    i64::try_from(tick).unwrap()
}

/// When a hero died and came back in one app, by that app's ticks.
#[derive(Debug, Default, Clone, Copy)]
struct Downtime {
    died: Option<u64>,
    back: Option<u64>,
}

impl Downtime {
    /// Notes the hero's state after `tick`; `true` when it just died.
    const fn note(&mut self, dead: bool, tick: u64) -> bool {
        if dead && self.died.is_none() {
            self.died = Some(tick);
            return true;
        }
        if !dead && self.died.is_some() && self.back.is_none() {
            self.back = Some(tick);
        }
        false
    }
}

/// Plays the match of `setup` on `packages` and checks it; gives each client's rollbacks.
fn play(setup: InProcessSetup, packages: Arc<ModePackages>) -> [u64; 2] {
    let link = setup.link().clone();
    let mut local = InProcessMatch::of_mode(setup, packages);
    local.start_match();
    let heroes = [local.avatar(0), local.avatar(1)];
    let teams = local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    let mut on_server = [Downtime::default(); 2];
    let mut on_client = [Downtime::default(); 2];
    // Each client's lead on the server, in ticks, when it learned its hero died; below 0 when it
    // runs behind.
    let mut lead = [0_i64; 2];
    while local.next_tick(AppId::Server) < MATCH_TICKS {
        local.step();
        let server_tick = local.next_tick(AppId::Server);
        for (index, &id) in heroes.iter().enumerate() {
            on_server[index].note(hero(local.server(), id).dead, server_tick - 1);
            let client = local.client(index);
            let client_tick = local.next_tick(AppId::Client(index));
            // A client that has not run a tick of the match yet has nothing to note.
            let Some(ran) = client_tick.checked_sub(1) else {
                continue;
            };
            if on_client[index].note(hero(client, id).dead, ran) {
                lead[index] = signed(client_tick) - signed(server_tick);
            }
        }
    }

    let selected = check_log(&mut local, InProcessMatch::SCENARIO_SCRIPTS);
    // Each player's two orders go to its hero, 390 ticks apart: the first carries a select, and
    // the second, sent once the server's ack said it applied the select, none
    // (04-capabilities/control.md, A select goes with each order until its sender knows the server
    // commands those units).
    for player_slot in [0, 1] {
        let selects: Vec<bool> = selected
            .iter()
            .filter(|&&(of, _)| of == player_slot)
            .map(|&(_, selects)| selects)
            .collect();
        assert_eq!(selects, [true, false], "player {player_slot}");
    }

    // Each client holds the units its player commands as the server does: its hero, which the
    // orders of its script select (10-replication-audiences.md, The commanded units are their
    // player's prediction).
    for (index, &id) in heroes.iter().enumerate() {
        let player = StableId::of_player(local.player_slot(index));
        let commanded = |app: &App| {
            let entity = app.world().entity_ref_of(player).unwrap();
            entity.get::<CommandedUnits>().unwrap().get().to_vec()
        };
        assert_eq!(commanded(local.server()), [id], "player {index}");
        assert_eq!(
            commanded(local.client(index)),
            [id],
            "client of player {index}"
        );
    }

    // The downlink's worst delay in whole ticks: its latency and its jitter.
    let tick = MatchRate::new(local.packages().manifest().tick_hz.default()).length();
    let worst = u64::try_from(
        (link.latency() + link.jitter())
            .as_nanos()
            .div_ceil(tick.as_nanos()),
    )
    .expect("a delay of a few ticks");
    for index in 0..2 {
        let died = on_server[index].died.expect("the tower kills the hero");
        // Back at the start of the tick 1 + 150 after the tick of death, on the server and on its
        // client, which learned the respawn ahead.
        assert_eq!(
            on_server[index].back,
            Some(died + 1 + RESPAWN_TICKS),
            "hero {index}"
        );
        assert_eq!(
            on_client[index].back, on_server[index].back,
            "client {index}"
        );
        // A client learns of its own death at its own tick, which leads the server's, once the
        // state crossed the downlink: its lead, then the downlink's delay up to its worst case,
        // and a frame for the state to apply, after the death.
        let learned = signed(on_client[index].died.unwrap()) - lead[index];
        let died = signed(died);
        assert!(
            (died..=died + signed(worst) + 1).contains(&learned),
            "client {index}: {learned} after {died}, lead {}",
            lead[index]
        );
    }
    // Each ends where its last order sent it, alive, on the server and on its client.
    for (index, (&id, &team)) in heroes.iter().zip(&teams).enumerate() {
        let end = [Vec3::from((-3, 0, -2)), Vec3::from((3, 0, 4))][team];
        let end = Hero {
            position: end,
            dead: false,
        };
        assert_eq!(hero(local.server(), id), end, "hero {index} on the server");
        assert_eq!(
            hero(local.client(index), id),
            end,
            "hero {index} on its client"
        );
    }

    [0, 1].map(|client| local.rollbacks(client))
}

/// Checks the server's log: every order of the two `scripts` was logged in time, and took effect
/// in the tick of its stamp; the replayed log gives the server's hash after every tick.
/// Whether each input the log applied carries a select, by player slot, in the order applied.
fn check_log(local: &mut InProcessMatch, scripts: [&str; 2]) -> Vec<(u32, bool)> {
    let inputs: usize = scripts
        .map(|script| OrderScript::parse(script).unwrap().orders().len())
        .iter()
        .sum();
    let record = local.server_record();
    let decoded = record.log();
    let mut replay = LogReplay::of(&decoded).unwrap();
    let mut applied = Vec::new();
    let mut selected = Vec::new();
    while !replay.is_done(&decoded) {
        let tick = replay.next_tick().get();
        for input in replay.seal_tick(&decoded) {
            applied.push((input.stamp, tick));
            let mut selects = false;
            assert!(Command::read(input.payload, |command, _| {
                selects |= command.to == Addressee::Players;
            }));
            selected.push((input.player_slot.get(), selects));
        }
    }
    assert_eq!(applied.len(), inputs, "{applied:?}");
    // A player's first order carries a select, as its client knows nothing the server commands
    // for it yet.
    for player_slot in [0, 1] {
        let mut selects = selected.iter().filter(|&&(of, _)| of == player_slot);
        let first = selects.next().map(|&(_, selects)| selects);
        assert!(first.is_none_or(|selects| selects), "player {player_slot}");
    }
    assert!(
        applied
            .iter()
            .all(|&(stamp, tick)| stamp == Tick::new(tick)),
        "{applied:?}"
    );
    assert_eq!(
        record.live.totals().len(),
        usize::try_from(decoded.next_tick().get()).unwrap()
    );
    record.assert_replays(local.packages());
    selected
}

/// The orders by team, the west, whose hero is the walker, then the east, whose is the runner:
/// both order a point past the map's edge at z = 12, and stop on the edge, 8 m off the lane, out
/// of reach of creeps and towers, 1.5 m apart, so their bodies of 0.5 m never touch; there each
/// sees the other.
///
/// Each first learns its first ability, with the point it spawns with, in tick 60.
///
/// The walker casts its first ability, 100 true damage within 2 m for 40 of its 100 mana, every
/// 90 ticks: in tick 100 it hits; in 120 it is on cooldown; in 190 its cooldown has ended, and it
/// hits; in 280 the 20 mana left do not pay. In tick 300 it attacks the nearest enemy hero, the
/// runner: 60 damage 8 ticks
/// into each attack of 20, in 308, 328 and 348; in 350 it walks to where it stands, which ends
/// the attack.
///
/// The runner casts its first ability at the nearest enemy hero, the walker, in tick 140: 80 true
/// damage for 30 of its 100 mana, every 60 ticks.
const CAST_SCRIPTS: [&str; 2] = [
    "[[order]]\ntick = 60\ndirective.progression.learn.slot = \"first\"\n\
     [[order]]\ntick = 60\ndirective.orders.move.to = [0, 12]\n\
     [[order]]\ntick = 100\ndirective.orders.slot = { slot = \"first\", target = \"none\" }\n\
     [[order]]\ntick = 120\ndirective.orders.slot = { slot = \"first\", target = \"none\" }\n\
     [[order]]\ntick = 190\ndirective.orders.slot = { slot = \"first\", target = \"none\" }\n\
     [[order]]\ntick = 280\ndirective.orders.slot = { slot = \"first\", target = \"none\" }\n\
     [[order]]\ntick = 300\ndirective.orders.attack.target = \"enemies:avatar\"\n\
     [[order]]\ntick = 350\ndirective.orders.move.to = [0, 12]\n",
    "[[order]]\ntick = 60\ndirective.progression.learn.slot = \"first\"\n\
     [[order]]\ntick = 60\ndirective.orders.move.to = [\"1.5\", 12]\n\
     [[order]]\ntick = 140\n\
     directive.orders.slot = { slot = \"first\", target.unit = \"enemies:avatar\" }\n",
];
const CAST_TICKS: u64 = 360;

/// Where a unit stands, its health and mana, the lane mode's pools in the order of their names,
/// and the first tick its first ability may be cast again, as an app holds them: the mana and
/// the tick none but its owner's client and the server hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Caster {
    position: Vec3,
    health: Num,
    mana: Option<Num>,
    ready_at: Option<Tick>,
}

fn caster(app: &App, id: StableId) -> Caster {
    let world = app.world();
    let unit = world.entity_ref_of(id).unwrap();
    let mana = PoolId::new(1).unwrap();
    Caster {
        position: unit.get::<Position>().unwrap().get(),
        health: unit.get::<Life>().unwrap().current(),
        mana: unit.get::<Pools>().and_then(|pools| pools.current(mana)),
        ready_at: unit
            .get::<SlotTimes>()
            .and_then(|times| times.slot(0))
            .map(|time| time.ready_at),
    }
}

/// Plays the cast and attack scenario through `link` and checks it; gives the rollbacks of the
/// walker's client, then of the runner's.
fn cast(link: &LinkModel) -> [u64; 2] {
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        link.clone(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    // Player 0 plays the walker, of the west.
    let clients = [0, 1].map(|team| {
        (0..2)
            .find(|&client| local.team(client).index() == team)
            .unwrap()
    });
    let [walker, runner] = clients.map(|client| local.avatar(client));
    let [west, east] = CAST_SCRIPTS;
    local.play_by_team([west, east]);
    // The ticks after which each hero's health changed on the server, the walker's then the
    // runner's.
    let mut hits = [Vec::new(), Vec::new()];
    let mut health = [walker, runner].map(|id| caster(local.server(), id).health);
    while local.next_tick(AppId::Server) < CAST_TICKS {
        local.step();
        for (index, id) in [walker, runner].into_iter().enumerate() {
            let now = caster(local.server(), id).health;
            if now != health[index] {
                hits[index].push(local.next_tick(AppId::Server) - 1);
                health[index] = now;
            }
        }
    }
    let _ = check_log(&mut local, [west, east]);

    // Each order took effect in its stamp tick: each hero stands on the edge, z = 8; the walker
    // lost 80 health to the runner's cast;
    // the runner 100 to each of the walker's two casts that paid, and 60 to each of its three
    // strikes. The walker spent 40 mana twice, the runner 30 once, and each ability is ready
    // again after its last cast's cooldown: on the server and on both clients, the mana and the
    // cooldown on its owner's client alone.
    assert_eq!(hits, [vec![140], vec![100, 190, 308, 328, 348]]);
    let edge = |x| Vec3::new(x, Num::ZERO, Num::int(8));
    let expected = [
        (
            walker,
            Caster {
                position: edge(Num::ZERO),
                health: Num::int(600 - 80),
                mana: Some(Num::int(100 - 40 - 40)),
                ready_at: Some(Tick::new(190 + 90)),
            },
        ),
        (
            runner,
            Caster {
                position: edge(Num::int(1) + Num::HALF),
                health: Num::int(600 - 100 - 100 - 3 * 60),
                mana: Some(Num::int(100 - 30)),
                ready_at: Some(Tick::new(140 + 60)),
            },
        ),
    ];
    for ((id, expected), owner) in expected.into_iter().zip(clients) {
        assert_eq!(caster(local.server(), id), expected, "{id:?} on the server");
        for client in 0..2 {
            let held = if client == owner {
                expected
            } else {
                Caster {
                    mana: None,
                    ready_at: None,
                    ..expected
                }
            };
            assert_eq!(
                caster(local.client(client), id),
                held,
                "{id:?} on client {client}"
            );
        }
    }
    // On the edge, in the grid's last row, each is seen by both teams.
    for id in [walker, runner] {
        let world = local.server().world();
        let unit = world.entity_ref_of(id).unwrap();
        let seen = unit.get::<SeenBy>().unwrap().get().unwrap();
        let teams = [0, 1].map(|team| seen.contains(Team::new(team)));
        assert_eq!(teams, [true, true], "{id:?}");
    }
    clients.map(|client| local.rollbacks(client))
}

/// The ticks of the route scenario: the west hero walks some 12 m at 0.117 m a tick from tick 60.
const ROUTE_TICKS: u64 = 240;

/// Plays the route scenario through `link` and checks it; gives each client's rollbacks. In tick
/// 60 the west hero, from (0, −2), is ordered to (−12, −4), behind its own tower at (−8, −3),
/// whose body the straight line passes a third of a meter from its center; the east hero walks
/// off to (12, 7), out of every unit's reach.
fn route(link: &LinkModel) -> [u64; 2] {
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        link.clone(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    let scripts = [
        "[[order]]\ntick = 60\ndirective.orders.move.to = [-12, -4]\n",
        "[[order]]\ntick = 60\ndirective.orders.move.to = [12, 7]\n",
    ];
    local.play_by_team(scripts);
    let client = local.client_of(Team::new(0));
    let walker = local.avatar(client);
    let world = local.server().world();
    let tower = world.entity(world.entity_of(local.tower(Team::new(0))).unwrap());
    let tower_at = tower.get::<Position>().unwrap().get();
    let walker_body = world.entity_ref_of(walker).unwrap();
    let reach = tower.get::<Body>().unwrap().radius().unwrap()
        + walker_body.get::<Body>().unwrap().radius().unwrap();
    let reach = u128::from(reach.to_bits().unsigned_abs());
    let mut closest = u128::MAX;
    while local.next_tick(AppId::Server) < ROUTE_TICKS {
        local.step();
        let offset = hero(local.server(), walker).position - tower_at;
        closest = closest.min(offset.length_squared_bits());
    }
    let _ = check_log(&mut local, scripts);

    // It went round the tower, never touching it, and stands on its goal, on the server and on
    // its client.
    assert!(
        closest >= reach * reach,
        "{closest} against {}",
        reach * reach
    );
    let end = Hero {
        position: Vec3::from((-12, 0, -4)),
        dead: false,
    };
    assert_eq!(hero(local.server(), walker), end);
    assert_eq!(hero(local.client(client), walker), end);
    [0, 1].map(|client| local.rollbacks(client))
}

/// The ticks of the steering scenario: the creeps, 7.25 m off the middle, have yet to come within
/// their 6 m aggro range of a hero, 6.85 m between centers.
const ROUND_TICKS: u64 = 70;

/// Plays the steering scenario through `link` and checks it; gives the rollbacks of the walker's
/// client, then of the runner's. In tick 1 the west hero, from (0, −2), is ordered to (0, 5),
/// through the east hero, which stands on its spawn at (0, 2).
fn round(link: &LinkModel) -> [u64; 2] {
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        link.clone(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    let scripts = [
        "[[order]]\ntick = 1\ndirective.orders.move.to = [0, 5]\n",
        "",
    ];
    local.play_by_team(scripts);
    let clients = [0, 1].map(|team| local.client_of(Team::new(team)));
    let [walker, stander] = clients.map(|client| local.avatar(client));
    let world = local.server().world();
    let radius = |id| {
        let unit = world.entity_ref_of(id).unwrap();
        unit.get::<Body>().unwrap().radius().unwrap()
    };
    let reach = radius(walker) + radius(stander);
    let reach = u128::from(reach.to_bits().unsigned_abs());
    let mut closest = u128::MAX;
    while local.next_tick(AppId::Server) < ROUND_TICKS {
        local.step();
        let [walking, standing] = [walker, stander].map(|id| hero(local.server(), id).position);
        closest = closest.min(walking.ground_offset(standing).length_squared_bits());
    }
    let _ = check_log(&mut local, scripts);

    // It went round the hero that stands, never touching it, and stands on its goal; the other
    // never moved: on the server and on both clients.
    assert!(
        closest >= reach * reach,
        "{closest} against {}",
        reach * reach
    );
    for (id, end) in [
        (walker, Vec3::from((0, 0, 5))),
        (stander, Vec3::from((0, 0, 2))),
    ] {
        let end = Hero {
            position: end,
            dead: false,
        };
        assert_eq!(hero(local.server(), id), end, "{id:?} on the server");
        for client in 0..2 {
            assert_eq!(
                hero(local.client(client), id),
                end,
                "{id:?} on client {client}"
            );
        }
    }
    clients.map(|client| local.rollbacks(client))
}

#[test]
fn a_hero_round_a_hero_that_stands_through_delayed_links() {
    // The walker's client sees the other hero stand where the server has it, so it plans the same
    // way round, and neither client corrects.
    let rollbacks = round(&InProcessSetup::DELAYED_LINK);
    assert_eq!(rollbacks, [0, 0]);
}

#[test]
fn a_route_round_a_tower_through_delayed_links() {
    // The client plans its hero's route as the server does, so it corrects nothing.
    let rollbacks = route(&InProcessSetup::DELAYED_LINK);
    assert_eq!(rollbacks, [0, 0]);
}

#[test]
fn a_server_stall_runs_at_most_its_bound_and_its_held_orders_apply() {
    // The lane mode at 30 ticks a second: a frame advances the server 9 ticks at most
    // (08-sessions.md, A burst after a stall runs 9 ticks at most). A stall of 8 ticks from tick
    // 56, through which the first orders go out, stamped 60, runs all 8 in one frame, which
    // reads the orders the link held before it runs its ticks: each applies in the tick of its
    // stamp, so the match plays on as it does with no stall.
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    while local.next_tick(AppId::Server) < 56 {
        local.step();
    }
    let ran = |local: &mut InProcessMatch, ticks: u32| {
        let before = local.next_tick(AppId::Server);
        local.stall_server(ticks);
        local.next_tick(AppId::Server) - before
    };
    assert_eq!(ran(&mut local, 8), 8);
    local.step();
    // Each player's order: its slot, its stamp and the tick it applied in.
    let applied: Vec<(u32, u64, u64)> = local
        .applied_inputs()
        .iter()
        .map(|input| (input.player_slot.get(), input.stamp.get(), input.tick.get()))
        .collect();
    assert_eq!(applied, [(0, 60, 60), (1, 60, 60)]);
}

/// The lane mode at 30 ticks a second, its players ordering their heroes by hand once the
/// clients' lead on the server settles, by tick 60: the match, and each client's hero and team.
struct StallMatch {
    local: InProcessMatch,
    heroes: [StableId; 2],
    teams: [usize; 2],
}

impl StallMatch {
    fn new() -> Self {
        let mut local = InProcessMatch::new(InProcessSetup::duo(
            LinkModel::perfect(),
            InProcessMatch::SEED_CHAIN,
        ));
        local.start_match();
        let heroes = [local.avatar(0), local.avatar(1)];
        let teams = [0, 1].map(|client| local.team(client).index());
        while local.next_tick(AppId::Server) < 60 {
            local.step();
        }
        Self {
            local,
            heroes,
            teams,
        }
    }

    /// Each team's target away from the one it ends at, and that one: on its own side of the
    /// lane, out of the enemy tower's reach.
    fn targets() -> [[Vec3; 2]; 2] {
        [
            [Vec3::from((-3, 0, -1)), Vec3::from((3, 0, 1))],
            [Vec3::from((-3, 0, 2)), Vec3::from((3, 0, 0))],
        ]
    }

    /// The ticks the server runs of a stall of `ticks`.
    fn ran(&mut self, ticks: u32) -> u64 {
        let before = self.local.next_tick(AppId::Server);
        self.local.stall_server(ticks);
        self.local.next_tick(AppId::Server) - before
    }

    /// Each player orders its hero to its team's of `targets`.
    fn order(&mut self, targets: [Vec3; 2]) {
        for (client, &team) in self.teams.iter().enumerate() {
            let Vec3 { x, z, .. } = targets[team];
            self.local.order(
                client,
                OrdersDirective::Move {
                    to: GroundPoint { x, z },
                },
            );
        }
    }

    /// After 100 frames, the clients roll back no more, and each hero stands at its team's of
    /// `targets`, alive, on the server and on its client.
    fn ends(&mut self, targets: [Vec3; 2]) {
        let local = &mut self.local;
        for _ in 0..100 {
            local.step();
        }
        let settled = [local.rollbacks(0), local.rollbacks(1)];
        for _ in 0..100 {
            local.step();
        }
        assert_eq!([local.rollbacks(0), local.rollbacks(1)], settled);
        for (index, (&id, &team)) in self.heroes.iter().zip(&self.teams).enumerate() {
            let end = Hero {
                position: targets[team],
                dead: false,
            };
            assert_eq!(hero(local.server(), id), end, "hero {index} on the server");
            assert_eq!(
                hero(local.client(index), id),
                end,
                "hero {index} on its client"
            );
        }
    }
}

#[test]
fn a_stall_past_its_bound_drops_the_rest_and_the_clients_step_back_to_the_server() {
    let mut stall = StallMatch::new();
    let [away, targets] = StallMatch::targets();
    // A stall of 2 s, 60 ticks, runs 9, and drops the rest: the clients run 51 ticks ahead of
    // the server, past the max input lead, until the network stack steps their timelines back. Each
    // player orders its hero on: the order waits until it is within the lead of the server, its
    // stamp never goes back past the last the log holds, and the server acknowledges the tick it
    // applies in, so the client corrects while its timeline steps back, and then no more. An
    // order goes every 5 frames from before the stall on, so some go out as a timeline steps back.
    for frame in 0..60 {
        if frame % 5 == 0 {
            stall.order(away);
        }
        if frame == 10 {
            assert_eq!(stall.ran(60), 9);
        }
        stall.local.step();
    }
    stall.order(targets);
    stall.ends(targets);
    // Another stall, and one order as the clients run ahead of it, and none after: it waits
    // until it is within the lead of the server, where an order sent at once would be logged as
    // early and never apply; and the client, more than its rollback window ahead of the server
    // meanwhile, keeps no stale confirmed state past what the server confirmed.
    assert_eq!(stall.ran(60), 9);
    stall.order(away);
    stall.ends(away);
}

#[test]
fn a_stall_of_the_whole_host_steps_each_clients_timeline_to_its_objective() {
    // A stall of the whole host for 17 ticks, as the CI run's macOS runner stalled the server and
    // both bots for 0.55 s: the server runs the 17 it missed, and each client's virtual clock
    // gives it 250 ms of them, its `max_delta`, 7.5 ticks, 9.5 fewer than the server ran. Its
    // input timeline steps to its objective at the first sample of the deficit, and its first
    // frame's order goes out stamped for that frame's last tick, so each of the 12 orders a client
    // sends from then on, one each 5 frames, takes effect in the tick it was stamped for
    // (11-net-stack/time.md, A client behind steps, a client ahead slews; 11-net-stack/time.md,
    // An input is stamped for the frame's last tick). A timeline that slews its deficit sends each
    // of them late, by 5 ticks to 2.
    let mut stall = StallMatch::new();
    let [_, targets] = StallMatch::targets();
    let stalled = stall.local.next_tick(AppId::Server);
    stall.local.stall_host(17);
    for frame in 0..60 {
        if frame % 5 == 0 {
            stall.order(targets);
        }
        stall.local.step();
    }
    let late: Vec<u64> = (stall.local.applied_inputs().into_iter())
        .filter(|input| input.stamp.get() >= stalled)
        .map(|input| input.tick.get() - input.stamp.get())
        .collect();
    assert_eq!(late, [0; 2 * 12]);
    stall.ends(targets);
}

#[test]
fn a_client_frame_of_many_ticks_sends_its_inputs_in_time() {
    // Client 0 orders its hero on, then stalls 5 ticks, 167 ms, while the server runs on time, and
    // runs the ticks it missed in one frame, as a slow runner's client does, 12 times over: the
    // order goes out stamped for the frame's last tick, the one it predicts, so no stall spends
    // its lead, and every input takes effect in the tick it was stamped for.
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    while local.next_tick(AppId::Server) < 70 {
        local.step();
    }
    for at in 0..12_i16 {
        let to = GroundPoint {
            x: Num::int((at % 3).into()),
            z: Num::int(-2),
        };
        local.order(0, OrdersDirective::Move { to });
        local.stall_client(0, 5);
        for _ in 0..10 {
            local.step();
        }
    }
    let ordered = local.applied_inputs();
    let ordered: Vec<_> = ordered
        .iter()
        .filter(|input| input.player_slot == PlayerSlot::new(0) && input.stamp.get() > 70)
        .collect();
    assert_eq!(ordered.len(), 12);
    let late: Vec<_> = ordered
        .iter()
        .filter(|input| input.tick != input.stamp)
        .collect();
    assert!(late.is_empty(), "{late:?}");
}

#[test]
fn a_client_whose_packets_stall_holds_its_inputs_so_none_is_refused() {
    // Client 0's packets stall for 60 ticks while the server's still reach it, and its player
    // gives 240 orders, 4 a tick, which it stamps as they come. Sent as they come, they would
    // land late together and spill 4 a tick past the max lead of 30, which the server refuses
    // with the link. The client holds them while the server may hold (30 + 1) × 4, at most 116
    // of them waiting unsent, within the 120 its server takes in a second, so all 240 apply, in
    // the order given (05-protocol-spec.md, A late input applies at the next tick).
    let mut local = InProcessMatch::new(InProcessSetup::duo(
        LinkModel::perfect(),
        InProcessMatch::SEED_CHAIN,
    ));
    local.start_match();
    local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
    while local.next_tick(AppId::Server) < 70 {
        local.step();
    }
    local.hold_client_packets(0);
    for tick in 0..60_i64 {
        for at in 0..4 {
            let to = GroundPoint {
                x: Num::int((4 * tick + at) % 5),
                z: Num::int(-2),
            };
            local.order(0, OrdersDirective::Move { to });
        }
        local.step();
    }
    local.pass_client_packets(0);
    for _ in 0..90 {
        local.step();
    }
    let applied: Vec<_> = local
        .applied_inputs()
        .into_iter()
        .filter(|input| input.player_slot == PlayerSlot::new(0) && input.stamp.get() > 70)
        .collect();
    assert_eq!(applied.len(), 240);
    assert!(
        applied
            .windows(2)
            .all(|pair| (pair[0].stamp, pair[0].tick) <= (pair[1].stamp, pair[1].tick))
    );
}

#[test]
fn a_1v1_plays_through_perfect_links_and_through_delayed_ones() {
    // Through perfect links each client corrects once, when it learns its own hero died, a tick
    // after the server at most. Through links of 3 steps each way and up to 2 more the orders
    // still land in time, and each client still corrects only for its hero's death; seed 5's
    // jitter brings a client's first sealed datagram to the server before its handshake's end,
    // which the server holds for the packet session.
    let perfect = InProcessSetup::duo(LinkModel::perfect(), InProcessMatch::SEED_CHAIN);
    let delayed = InProcessSetup::duo(InProcessSetup::DELAYED_LINK, InProcessMatch::SEED_CHAIN)
        .into_builder()
        .seed(5)
        .build();
    let packages = InProcessMatch::lane_packages(&perfect);
    let cases = [("perfect", perfect), ("delayed", delayed)];
    // The cases share the packages alone, which no match changes, so they play in parallel.
    let rollbacks = Parallel::map(cases.len(), |case| {
        play(cases[case].1.clone(), Arc::clone(&packages))
    });
    for ((name, _), rollbacks) in cases.iter().zip(rollbacks) {
        assert_eq!(rollbacks, [1, 1], "{name}");
    }
}

#[test]
fn a_cast_through_delayed_links() {
    let rollbacks = cast(&InProcessSetup::DELAYED_LINK);
    // The casts need no correction. In tick 60 the walker sets off north through the runner's
    // spawn as the runner leaves it; its client, which has yet to learn the runner's order, sees
    // the runner stand in its way and goes round it, and corrects once to the server's straight
    // walk.
    assert_eq!(rollbacks, [1, 0]);
}

#[test]
fn a_match_plays_the_same_however_the_server_lays_its_links_out() {
    // Reversed, the clients connect in reverse, and the server's links lie in its tables the other
    // way in every frame. Each player takes the same slot, so client 0, player 1's in reverse,
    // plays the east, and the log of the first 100 ticks, whose two orders of tick 60 arrive in
    // one frame, is the same.
    let lane = InProcessSetup::duo(LinkModel::perfect(), InProcessMatch::SEED_CHAIN);
    let packages = InProcessMatch::lane_packages(&lane);
    let played = |links: LinkLayout| {
        let setup = lane.clone().into_builder().links(links).build();
        let mut local = InProcessMatch::of_mode(setup, Arc::clone(&packages));
        local.start_match();
        let teams = local.play_by_team(InProcessMatch::SCENARIO_SCRIPTS);
        while local.next_tick(AppId::Server) < 100 {
            local.step();
        }
        let mut log = Vec::new();
        local
            .server()
            .world()
            .resource::<Session>()
            .log()
            .encode(&mut log);
        // The server's latest second of vitals reads its one endpoint and each player's link,
        // whose packet session sent and heard its round trip, and whose channels each way carried
        // packets, the bytes of each sender's messages fewer than the packets'.
        let sampler = (local.server().world()).resource::<VitalsSampler<ServerVitals>>();
        let net = &sampler.ring().latest().unwrap().net;
        assert_eq!(net.endpoints.len(), 1);
        assert_eq!(net.links.len(), 2);
        for link in &net.links {
            assert!(link.session.sent > 0, "{link:?}");
            assert!(link.session.rtt.is_some(), "{link:?}");
            let channels = link.channels.as_ref().unwrap();
            assert!(channels.sent_packets > 0, "{channels:?}");
            assert!(channels.received_packets > 0, "{channels:?}");
            let messages: u64 = channels.senders.iter().map(|sender| sender.bytes).sum();
            assert!(messages < channels.sent_bytes, "{channels:?}");
        }
        // Each input the ring's seconds logged came in time through the perfect links, at most
        // as many as the log applied, as the last second is not taken yet.
        let inputs = sampler.ring().iter().map(|sample| sample.inputs);
        let on_time: u64 = (inputs.clone())
            .filter_map(|inputs| inputs.slack_ticks)
            .map(|slack| slack.count.get())
            .sum();
        assert!(inputs.clone().all(|inputs| inputs.late_ticks.is_none()));
        assert!(on_time > 0);
        assert!(on_time <= u64::try_from(local.applied_inputs().len()).unwrap());
        // The server encoded components each second it replicated.
        let written: u64 = (sampler.ring().iter())
            .flat_map(|sample| &sample.net.replication)
            .map(|component| component.written_bytes)
            .sum();
        assert!(written > 0);
        // The server's sim timed each tick its seconds logged, every stage of it, of at most the
        // 100 it ran, read no command it could not and failed no call, and held units.
        let count = |summary: Option<HistogramSummary>| summary.map_or(0, |at| at.count.get());
        let sims = sampler.ring().iter().map(|sample| sample.sim);
        let ticks: u64 = sims.clone().map(|sim| count(sim.clock.tick_ns)).sum();
        assert!((1..=100).contains(&ticks), "{ticks}");
        for sim in sims.clone() {
            assert_eq!(count(sim.clock.vision_ns), count(sim.clock.tick_ns));
            assert_eq!(sim.unread, UnreadCounts::default());
            assert_eq!(sim.script_failures, 0);
        }
        let units = sampler.ring().latest().unwrap().sim.units;
        assert!(units.idle + units.walking + units.fighting > 0, "{units:?}");
        (teams, log)
    };
    let (teams, log) = played(LinkLayout::InOrder);
    let (reversed_teams, reversed_log) = played(LinkLayout::Reversed);
    assert_eq!((teams, reversed_teams), ([0, 1], [1, 0]));
    let differs = log.iter().zip(&reversed_log).position(|(a, b)| a != b);
    assert_eq!(
        (log.len(), differs),
        (reversed_log.len(), None),
        "the logs' lengths, and the first byte where they differ"
    );
}
