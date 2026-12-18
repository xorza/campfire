use std::num::{NonZeroI64, NonZeroU32};

use bevy_ecs::system::SystemState;

use campfire_actions::{ActionBook, ActionTarget};
use campfire_capabilities::Order;
use campfire_declarations::ByIdBuilder;
use campfire_geometry::{Bounds, Grid};
use campfire_names::Filter;
use campfire_navigation::{FlightData, FlightRise, Navigation, Walker};
use campfire_orders::OrdersDirective;
use campfire_players::PlayerResources;
use campfire_sim::{EntityIndex, MatchRate, Position};
use campfire_units::{AtWork, GroundPoint, Leaving, Life, MapBook, StatId, Surfaces, UnitsWorld};
use campfire_values::{Block, RelationSet, Share};

use super::*;
use crate::halves;

/// A mine's match: a worker's gather, and the type of the minerals it gathers at.
#[derive(Debug, Clone, Copy)]
struct Mine {
    gather: ActionId,
    mineral: UnitType,
    worker: UnitType,
}

/// How a mine's gather and minerals go: what a windup takes, the ticks a worker stands at a
/// drop-off, and what becomes of an empty mineral.
#[derive(Debug, Clone, Copy)]
struct Pace {
    unit: u32,
    deliver: u64,
    empty: EmptyNode,
}

/// A gathering scene: an ordering match with the shop's and the mine's types loaded.
#[derive(Debug)]
struct Mining {
    game: Match,
    shop: Shop,
    mine: Mine,
}

impl Mining {
    fn new() -> Self {
        let mut game = ordering_match();
        let shop = Shop::place(&mut game);
        let mine = Mine::place(&mut game, shop);
        Self { game, shop, mine }
    }
}

impl Mine {
    /// A match of production and its orders over 1 m cells from (−20, −20) to (20, 20), for walkers
    /// of a half meter. Its minerals are nodes of gold, boxes of 2 by 1 m of the neutral team 2,
    /// that go once they run out; its hall, player 0's, a box of 4 by 2 m, takes gold. A worker's
    /// gather takes 5 a trip in 3 ticks, within 1 m of its body's edge, and looks 4 m from its
    /// node for another.
    fn place(game: &mut Match, shop: Shop) -> Self {
        let pace = Pace {
            unit: 5,
            deliver: 0,
            empty: EmptyNode::Goes,
        };
        Self::place_paced(game, shop, pace)
    }

    /// The match of `place`, its gather and minerals as `pace` gives them.
    fn place_paced(game: &mut Match, shop: Shop, pace: Pace) -> Self {
        let bounds = Bounds::new([Num::int(-20); 2], [Num::int(20); 2]).unwrap();
        MapBook::amend(game, |_, map| map.bounds = bounds);
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::HALF).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let grid = Grid::new(Num::ONE, bounds).unwrap();
        Navigation::load_pathing(game, grid, [walker]);
        let gold = shop.gold;
        Players::spawn(game, 1, 1);
        let mineral = Units::load_type(game, TypeScope::Mode, "mineral", &UnitTypeCore::default());
        let mut nodes = NodeBook::default();
        let node = NodeSpec {
            resource: gold,
            empty: pace.empty,
            cripple: None,
        };
        nodes.nodes.set(mineral, node);
        nodes.drop_offs.set(shop.depot, ResourceSet::from([gold]));
        game.insert_resource(nodes);
        let spec = GatherSpec {
            resource: gold,
            take: NonZeroU32::new(5).unwrap(),
            unit: NonZeroU32::new(pace.unit).unwrap(),
            bounce: Distance::new(Num::int(4)).unwrap(),
            deliver: Ticks::new(pace.deliver),
            bonus: None,
            regroup: Box::default(),
        };
        let all = Filter::of_release_relations(RelationSet::All);
        let gather = Production::add_gather(game, spec, all, Num::ONE, Ticks::new(3));
        // Minerals are boxes of 2 by 1 m; workers, of a half meter, walk a meter a tick.
        let mineral_body = BodyForm::new(
            BodyShape::box_sized([Num::int(2), Num::ONE]).unwrap(),
            Layer::FIRST,
        );
        Units::give_type(game, mineral, mineral_body);
        let worker = Units::load_type(game, TypeScope::Mode, "worker", &UnitTypeCore::default());
        Units::give_type(
            game,
            worker,
            BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST),
        );
        Units::give_type(game, worker, MoveStep::new(Num::ONE).unwrap());
        Units::give_type(game, worker, Gatherer::default());
        Self {
            gather,
            mineral,
            worker,
        }
    }

    /// A worker of player `owner` at `position`, its gather learned.
    fn worker(self, game: &mut World, position: impl Into<Vec3>, owner: u32) -> StableId {
        let position = position.into();
        self.worker_ranked(game, position, owner, Rank::new(1))
    }

    /// A worker as `worker` gives, its gather at `rank`, or not learned with none.
    fn worker_ranked(
        self,
        game: &mut World,
        position: impl Into<Vec3>,
        owner: u32,
        rank: Option<Rank>,
    ) -> StableId {
        let position = position.into();
        let gather = self.gather;
        let slots = TimedSlots::new(ActionSlots::new([(gather, SlotKind::new(0), rank)]));
        let parts = (Owner::new(PlayerSlot::new(owner)), slots);
        Spawn::of(self.worker, position).parts(parts).place(game)
    }

    /// Gives its gather the bonus `stat`.
    fn bonus(self, game: &mut World, stat: StatId) {
        ById::<ActionId, GatherSpec>::amend(game, |_, book| {
            let mut built = mem::take(book).reopen();
            let spec = built.take(self.gather).unwrap();
            let bonus = Some(stat);
            built.set(self.gather, GatherSpec { bonus, ..spec });
            *book = built.build();
        });
    }

    /// Gives its gather the regroup `filters`, of the match's tags.
    fn regroup(self, game: &mut World, filters: &[&str]) {
        let regroup = filters
            .iter()
            .map(|&text| Filter::of_match(game, text))
            .collect();
        ById::<ActionId, GatherSpec>::amend(game, |_, book| {
            let mut built = mem::take(book).reopen();
            let spec = built.take(self.gather).unwrap();
            built.set(self.gather, GatherSpec { regroup, ..spec });
            *book = built.build();
        });
    }

    /// A mineral at `position` holding `amount`.
    fn mineral(self, game: &mut World, position: impl Into<Vec3>, amount: u32) -> StableId {
        Spawn::of(self.mineral, position)
            .team(Team::new(2))
            .parts(Node::new(amount))
            .place(game)
    }
}

/// Wood in a mine's match: its resource, a gather of it, and the type of the trees it is
/// gathered at.
#[derive(Debug, Clone, Copy)]
struct Wood {
    resource: ResourceId,
    gather: ActionId,
    tree: UnitType,
}

impl Wood {
    /// Adds wood to the match of `mine`: a second resource, of which player 0 holds none; trees,
    /// nodes of it of a mineral's body; the hall, which takes it beside gold; and a gather of it
    /// that goes as the mine's gather of gold does.
    fn place(game: &mut Match, shop: Shop, mine: Mine) -> Self {
        let resource = ResourceId::new(1);
        let player = game.player_entity(PlayerSlot::new(0)).unwrap();
        game.entity_mut(player).insert(PlayerResources::new(2));
        let tree = Units::load_type(game, TypeScope::Mode, "tree", &UnitTypeCore::default());
        let mut nodes = NodeBook::default();
        for (unit_type, resource) in [(mine.mineral, shop.gold), (tree, resource)] {
            let node = NodeSpec {
                resource,
                empty: EmptyNode::Goes,
                cripple: None,
            };
            nodes.nodes.set(unit_type, node);
        }
        let taken = ResourceSet::from([shop.gold, resource]);
        nodes.drop_offs.set(shop.depot, taken);
        game.insert_resource(nodes);
        let spec = GatherSpec {
            resource,
            take: NonZeroU32::new(5).unwrap(),
            unit: NonZeroU32::new(5).unwrap(),
            bounce: Distance::new(Num::int(4)).unwrap(),
            deliver: Ticks::ZERO,
            bonus: None,
            regroup: Box::default(),
        };
        let all = Filter::of_release_relations(RelationSet::All);
        let gather = Production::add_gather(game, spec, all, Num::ONE, Ticks::new(3));
        let body = BodyForm::new(
            BodyShape::box_sized([Num::int(2), Num::ONE]).unwrap(),
            Layer::FIRST,
        );
        Units::give_type(game, tree, body);
        Self {
            resource,
            gather,
            tree,
        }
    }
}

#[test]
fn a_worker_brings_its_loads_in_trip_by_trip_and_stops_as_its_node_runs_out() {
    // The hall spans z −1 to 1 at the origin, a mineral of 12 z 5.5 to 6.5 at (0, 6); a worker
    // at (0.5, 3) walks the line x = 0.5 a meter a tick. It reaches the mineral from z = 4,
    // its edge 1 m off, the hall from z = 2. Tick 0 walks it to 4; tick 1 takes the mineral and
    // gathers 3 ticks, ending in tick 4, which carries 5 and walks to 3; tick 5 to 2; tick 6
    // delivers, 5 gold, and walks back to 3; tick 7 to 4, tick 8 takes the mineral again: a
    // trip of 7 ticks. Tick 13 delivers 10; tick 18 takes the last 2, and the mineral despawns
    // as the tick ends; tick 20 delivers 12, and the worker, with no mineral within 4 m of its
    // mineral's place, stops. While its order holds, it is on an errand, which the idle scan
    // passes by, and free once it stops (04-capabilities/control.md, A unit at work does not
    // scan).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    shop.hall(&mut game, halves(0, 0));
    let node = mine.mineral(&mut game, halves(0, 12), 12);
    let worker = mine.worker(&mut game, halves(1, 6), 0);
    // A worker far off whose gather it has not learned holds no gather: its order stops in the
    // tick it applies.
    let unlearned = mine.worker_ranked(&mut game, halves(-20, 6), 0, None);
    Production::gather_at(&mut game, &[worker, unlearned], node);
    let mut seen = Vec::new();
    for tick in 1..=21 {
        game.step();
        seen.push((
            shop.gold(&game),
            game.try_part::<Node>(node).map(|node| node.amount()),
        ));
        if tick == 1 {
            assert_eq!(Production::gather_step(&game, unlearned), None);
            assert_eq!(*game.part::<AtWork>(unlearned), AtWork::Free);
        }
        if tick < 20 {
            assert_eq!(*game.part::<AtWork>(worker), AtWork::Errand, "{tick}");
        }
    }
    let at = |tick: usize| seen[tick - 1];
    assert_eq!(at(1), (0, Some(12)));
    assert_eq!([at(4), at(5)], [(0, Some(7)), (0, Some(7))]);
    assert_eq!([at(6), at(10)], [(5, Some(7)), (5, Some(7))]);
    assert_eq!([at(11), at(13)], [(5, Some(2)), (10, Some(2))]);
    assert_eq!([at(17), at(18)], [(10, Some(2)), (10, None)]);
    assert_eq!([at(19), at(20)], [(10, None), (12, None)]);
    assert_eq!(Production::gather_step(&game, worker), None);
    assert_eq!(game.part::<Gatherer>(worker).load(), None);
    assert_eq!(*game.part::<AtWork>(worker), AtWork::Free);
    // The loop's rule of a node, as a bot's search runs it: a worker's gather, learned or not,
    // takes a mineral with gold left, and neither an empty one nor a unit that is no node.
    let full = mine.mineral(&mut game, halves(10, 12), 12);
    let empty = mine.mineral(&mut game, halves(-10, 12), 0);
    let mut view = SystemState::<GatherView<'_, '_>>::new(&mut game);
    let view = view.get(&game).unwrap();
    assert!(view.gathers(worker, 0, full));
    assert!(view.gathers(unlearned, 0, full));
    assert!(!view.gathers(worker, 0, empty));
    assert!(!view.gathers(worker, 0, worker));

    // On a predicting client, which holds the mineral as the server sent it: its worker takes the
    // mineral and carries 5 of it from tick 4 as the server's does, and the mineral keeps its 12
    // and its holder, none, the server's word.
    let mut client = Match::builder(&ORDERING).role(Role::Client).build();
    let shop = Shop::place(&mut client);
    let mine = Mine::place(&mut client, shop);
    shop.hall(&mut client, halves(0, 0));
    let node = mine.mineral(&mut client, halves(0, 12), 12);
    client.insert_parts(node, Unpredicted);
    let worker = mine.worker(&mut client, halves(1, 6), 0);
    Production::gather_at(&mut client, &[worker], node);
    let mut loads = Vec::new();
    for _ in 1..=4 {
        client.step();
        loads.push(client.part::<Gatherer>(worker).load());
    }
    let five = Some(Load {
        resource: shop.gold,
        amount: 5,
    });
    assert_eq!(loads, [None, None, None, five]);
    assert_eq!(*client.part::<Node>(node), Node::new(12));
    // It takes its load to the hall and drops it in tick 6, as the server's does, and joins
    // nothing to its player's gold, which is the server's.
    let gold = shop.gold(&client);
    let delivered = (5..=40).find(|_| {
        client.step();
        client.part::<Gatherer>(worker).load().is_none()
    });
    assert_eq!(delivered, Some(6));
    assert_eq!(shop.gold(&client), gold);
}

#[test]
fn a_workers_player_gains_the_whole_part_of_its_bonus_beside_each_load_it_delivers() {
    // The trips of `a_worker_brings_its_loads_in_trip_by_trip_and_stops_as_its_node_runs_out`,
    // its gather's bonus the stat `haul`, 3.5 on the worker's type: each delivery joins its load
    // and 3, the whole part of 3.5, to the player's gold: 5 + 3 in tick 6, 8 more in tick 13, and
    // 2 + 3 in tick 20.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let haul = Stat::named("haul").unwrap();
    Stats::load_rules(
        &mut game,
        &BTreeMap::from([(haul.clone(), StatRule::default())]),
    );
    Stats::give_type_stats(&mut game, mine.worker, &[Num::int(7) / 2]);
    let bonus = Stats::stat_places(&game, [&haul])[&haul];
    mine.bonus(&mut game, bonus);
    shop.hall(&mut game, halves(0, 0));
    let node = mine.mineral(&mut game, halves(0, 12), 12);
    let worker = mine.worker(&mut game, halves(1, 6), 0);
    Production::gather_at(&mut game, &[worker], node);
    let mut gold = Vec::new();
    for _ in 1..=21 {
        game.step();
        gold.push(shop.gold(&game));
    }
    let at = |tick: usize| gold[tick - 1];
    assert_eq!([at(5), at(6), at(12), at(13)], [0, 8, 8, 16]);
    assert_eq!([at(19), at(20), at(21)], [16, 21, 21]);

    // A load that fits its player's gold but not with its bonus stays with its worker: the
    // player holds 7 short of the most, which takes 5 and not 8.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    Stats::load_rules(&mut game, &BTreeMap::from([(haul, StatRule::default())]));
    Stats::give_type_stats(&mut game, mine.worker, &[Num::int(3)]);
    mine.bonus(&mut game, bonus);
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    let near_most = i64::MAX - 7;
    let resources = game.player_resources_mut(PlayerSlot::new(0));
    resources
        .unwrap()
        .try_gain(shop.gold, near_most, GainKind::Script)
        .unwrap();
    Production::gather_at(&mut game, &[worker], node);
    game.steps(8);
    assert_eq!(shop.gold(&game), near_most);
    let load = game.part::<Gatherer>(worker).load();
    assert_eq!(load.map(|load| load.amount), Some(5));
}

#[test]
fn a_worker_docks_at_its_nodes_and_its_drop_offs_dock_points() {
    // The mineral at (0, 6) docks at (3, 0) of its frame, (3, 6), and the hall at the origin at
    // (0, −3), past its far side; the worker at (0.5, 3) walks to each point, gathers or delivers
    // within its gather's 1 m of it, not at the near side of either body
    // (04-capabilities/production.md, A dock has its point).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let point = |x: i64, z: i64| GatherDock {
        at: FramePoint::new([Num::int(x), Num::int(z)]).unwrap(),
        drive: None,
    };
    let mut book = game.resource::<NodeBook>().clone();
    let mut docks = ByIdBuilder::default();
    docks.set(mine.mineral, point(3, 0));
    docks.set(shop.depot, point(0, -3));
    book.docks = docks.build();
    game.insert_resource(book);
    shop.hall(&mut game, halves(0, 0));
    let node = mine.mineral(&mut game, halves(0, 12), 12);
    let worker = mine.worker(&mut game, halves(1, 6), 0);
    Production::gather_at(&mut game, &[worker], node);
    let (mut gathered, mut delivered) = (None, None);
    for _ in 1..=40 {
        // Where it stands as the tick starts, which it delivers from and then leaves.
        let before = game.part::<Position>(worker).get();
        game.step();
        let at = game.part::<Position>(worker).get();
        let step = Production::gather_step(&game, worker);
        if gathered.is_none() && matches!(step, Some(GatherStep::Gathering { .. })) {
            gathered = Some(at);
        }
        if delivered.is_none() && shop.gold(&game) > 0 {
            delivered = Some(before);
        }
    }
    // Within 1 m of its edge, a half meter, of each point: 1.5 m of its centre.
    let near = |at: Option<Vec3>, to: Vec3| at.is_some_and(|at| at.distance(to) <= Num::int(3) / 2);
    assert!(near(gathered, Vec3::from((3, 0, 6))), "{gathered:?}");
    assert!(near(delivered, Vec3::from((0, 0, -3))), "{delivered:?}");
}

#[test]
fn a_worker_drives_through_its_nodes_and_its_drop_offs_docks() {
    // The mineral at (0, 6) is entered at (−3, 6), docked at its centre and left by (3, 6); the
    // hall at the origin entered at (−4, 0), docked at its centre and left by (4, 0). The worker at
    // (0.5, 3) reaches each start within its gather's 1 m of its edge, 1.5 m of its centre, walks
    // into the dock to gather or deliver inside its body, which it stands in from its take or its
    // delivery, and walks out by the end, the mineral its own until it reaches the end
    // (04-capabilities/production.md, A dock may drive its gatherer through;
    // 04-capabilities/navigation.md, A worker inside its dock passes through it).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let point = |x: i64, z: i64| FramePoint::new([Num::int(x), Num::int(z)]).unwrap();
    let driven = |x: i64| GatherDock {
        at: point(0, 0),
        drive: Some(DockDrive {
            start: point(-x, 0),
            end: point(x, 0),
        }),
    };
    let mut book = game.resource::<NodeBook>().clone();
    let mut docks = ByIdBuilder::default();
    docks.set(mine.mineral, driven(3));
    docks.set(shop.depot, driven(4));
    book.docks = docks.build();
    game.insert_resource(book);
    let hall = shop.hall(&mut game, halves(0, 0));
    let node = mine.mineral(&mut game, halves(0, 12), 12);
    let worker = mine.worker(&mut game, halves(1, 6), 0);
    Production::gather_at(&mut game, &[worker], node);
    let mut changes = Vec::new();
    let mut last = Production::gather_step(&game, worker);
    let mut before = game.part::<Position>(worker).get();
    let near = |at: Vec3, x: i32, z: i32| at.distance(Vec3::from((x, 0, z))) <= Num::int(3) / 2;
    for tick in 1..=26 {
        game.step();
        let at = game.part::<Position>(worker).get();
        let step = Production::gather_step(&game, worker).unwrap();
        let inside = game.part::<Leaving>(worker).container();
        let holder = game.part::<Node>(node).holder();
        if last != Some(step) {
            changes.push((tick, step));
        }
        match step {
            GatherStep::Entering { dock } if last != Some(step) => {
                // It entered from within its reach of the dock's start.
                let start = if dock == node { (-3, 6) } else { (-4, 0) };
                assert!(near(before, start.0, start.1), "{tick}: {before:?}");
            }
            GatherStep::Gathering { .. } => {
                // It gathers inside the mineral's box of 2 by 1 m, within its reach of its centre.
                assert!(near(at, 0, 6), "{tick}: {at:?}");
                assert!(at.x.abs() < Num::ONE, "{tick}: {at:?}");
                assert_eq!(inside, Some(node));
            }
            _ => {}
        }
        // The mineral stays its own from its entry to its exit, and no one's after.
        let holds = (4..=11).contains(&tick);
        assert_eq!(holder, holds.then_some(worker), "{tick}");
        if tick == 22 {
            // It delivered as it stood inside the hall's box of 4 by 2 m, by its centre.
            assert_eq!(shop.gold(&game), 5);
            assert!(near(before, 0, 0), "{before:?}");
            assert_eq!(inside, Some(hall));
        }
        last = Some(step);
        before = at;
    }
    let exit = |dock, then| GatherStep::Exiting { dock, then };
    assert_eq!(
        changes,
        [
            (4, GatherStep::Entering { dock: node }),
            (
                6,
                GatherStep::Gathering {
                    since: Tick::new(6)
                }
            ),
            (9, exit(node, ExitTo::DropOff)),
            (
                12,
                GatherStep::ToDropOff {
                    drop_off: Some(hall)
                }
            ),
            (20, GatherStep::Entering { dock: hall }),
            (22, exit(hall, ExitTo::Node)),
            (26, GatherStep::ToNode),
        ]
    );
}

#[test]
fn a_flier_gathers_as_a_walker_does_at_its_height() {
    // The scene of the walker's first trips, its worker a flier of the air layer, of a flight at
    // 8 m that climbs a meter a tick: it reaches the mineral and the hall by its reach on the
    // ground between them, whatever its height, so its trips take the walker's ticks: 5 gold in
    // tick 6, 10 in tick 13 (04-capabilities/production.md, A flying gatherer docks over its dock).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let bounds = Bounds::new([Num::int(-20); 2], [Num::int(20); 2]).unwrap();
    let [ground, air] = [Layer::FIRST, Layer::new(1)].map(|layer| Walker {
        layer,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    });
    Navigation::load_pathing(
        &mut game,
        Grid::new(Num::ONE, bounds).unwrap(),
        [ground, air],
    );
    let flier = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "flier",
        &UnitTypeCore::default(),
    );
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), air.layer);
    Units::give_type(&mut game, flier, body);
    Units::give_type(&mut game, flier, MoveStep::new(Num::ONE).unwrap());
    Units::give_type(&mut game, flier, Gatherer::default());
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let flight =
        FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, flier, flight);
    shop.hall(&mut game, halves(0, 0));
    let node = mine.mineral(&mut game, halves(0, 12), 12);
    let slots = TimedSlots::new(ActionSlots::new([(
        mine.gather,
        SlotKind::new(0),
        Rank::new(1),
    )]));
    let parts = (Owner::new(PlayerSlot::new(0)), slots);
    let worker = Spawn::of(flier, halves(1, 6)).parts(parts).place(&mut game);
    Production::gather_at(&mut game, &[worker], node);
    let mut gold = Vec::new();
    for _ in 1..=13 {
        game.step();
        gold.push(shop.gold(&game));
    }
    assert_eq!([gold[4], gold[5], gold[11], gold[12]], [0, 5, 5, 10]);
    assert_eq!(game.part::<Position>(worker).get().y, Num::int(8));
}

#[test]
fn waiting_workers_take_a_freed_node_by_the_tick_they_waited_then_by_stable_id() {
    // A mineral at (0, 6), a hall at (0, 1.5), from z 0.5 to 2.5, and workers at x −1, 0 and 1
    // on z = 4, each in range of both: they never walk. In tick 0 the first takes the mineral,
    // the others wait from 0. Each gather ends 3 ticks on, delivers at once, and the worker
    // waits again from that tick: the node goes to the first, by its wait's tick, then by id.
    // The first frees it to the second in tick 3, the second to the third in tick 6, each of a
    // higher id than the one that frees it, and the third back to the first in tick 9, of a
    // lower id, which waited from tick 3, before the second, from 6.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let workers = [-2, 0, 2].map(|x| mine.worker(&mut game, halves(x, 8), 0));
    Production::gather_at(&mut game, &workers, node);
    let mut holders = vec![game.part::<Node>(node).holder()];
    let mut gold = vec![shop.gold(&game)];
    for _ in 1..=12 {
        game.step();
        holders.push(game.part::<Node>(node).holder());
        gold.push(shop.gold(&game));
    }
    let [first, second, third] = workers.map(Some);
    let by_tick = [
        first, first, first, second, second, second, third, third, third, first,
    ];
    assert_eq!(holders[..10], by_tick);
    assert_eq!(holders[12], second);
    assert_eq!(
        [gold[2], gold[3], gold[6], gold[9], gold[12]],
        [0, 5, 10, 15, 20]
    );
    let positions: Vec<Vec3> = workers
        .iter()
        .map(|&id| game.part::<Position>(id).get())
        .collect();
    assert_eq!(positions, [-2, 0, 2].map(|x| halves(x, 8)));
}

#[test]
fn a_nodes_waiting_workers_stand_at_its_places_by_their_rank_and_walk_in_as_it_frees() {
    // The scene of the waiting workers, the mineral at (0, 6) of waiting places at (4, 0) and
    // (7, 0) of its frame, (4, 6) and (7, 6). In tick 0 the first takes it, and the second and
    // the third wait from 0, ranked 0 and 1: each walks to its place. In tick 3 the first frees
    // it to the second, still on its way and in reach, which takes it at once; the third,
    // ranked 0 now, reaches (4, 6) in tick 4. The second frees it in tick 6 to the third, which
    // walks in from its place and takes it in tick 9, 3 ticks later; the first, waiting from 3,
    // the second from 7, moves up to (4, 6) by tick 10, and in tick 12 walks in, to take it in
    // tick 15, while the second moves up to (4, 6). So the node goes as it goes at a node of no
    // places, each take after the first two later by the walk from (4, 6)
    // (04-capabilities/production.md, A node's workers wait at its places).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let point = |x: i64, z: i64| FramePoint::new([Num::int(x), Num::int(z)]).unwrap();
    let mut book = game.resource::<NodeBook>().clone();
    let mut waiting = ByIdBuilder::default();
    waiting.set(mine.mineral, Box::from([point(4, 0), point(7, 0)]));
    book.waiting = waiting.build();
    game.insert_resource(book);
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let workers = [-2, 0, 2].map(|x| mine.worker(&mut game, halves(x, 8), 0));
    Production::gather_at(&mut game, &workers, node);
    let (mut holders, mut gold, mut at) = (Vec::new(), Vec::new(), Vec::new());
    let mut taken = Vec::new();
    for _ in 0..=16 {
        holders.push(game.part::<Node>(node).holder());
        gold.push(shop.gold(&game));
        at.push(workers.map(|id| game.part::<Position>(id).get()));
        let steps = workers.map(|id| Production::gather_step(&game, id));
        taken.push(steps.map(|step| match step {
            Some(GatherStep::Gathering { since }) => Some(since),
            _ => None,
        }));
        game.step();
    }
    let [first, second, third] = workers.map(Some);
    let by_tick = [
        first, first, first, second, second, second, third, third, third, third, third, third,
        first, first, first, first, first,
    ];
    assert_eq!(holders, by_tick);
    let place = Vec3::from((4, 0, 6));
    assert_eq!([at[4][2], at[10][0], at[16][1]], [place; 3]);
    let tick = |tick: u64| Some(Tick::new(tick));
    assert_eq!(
        [taken[3][1], taken[9][2], taken[15][0]],
        [tick(3), tick(9), tick(15)]
    );
    assert_eq!(taken[8][2], None);
    assert_eq!(
        [gold[2], gold[3], gold[6], gold[7], gold[13], gold[14]],
        [0, 5, 5, 10, 10, 15]
    );
}

#[test]
fn a_crippled_node_kills_the_holder_it_selects_lets_none_in_and_frees_as_it_heals() {
    // The scene of the waiting workers, the mineral of 100 life crippled at or below half, each
    // worker of 10 life: the first holds it from tick 0 and the second waits from tick 0
    // (04-capabilities/production.md, A node may be crippled).
    for kills in [RelationSet::All, RelationSet::Allies] {
        let Mining {
            mut game,
            shop,
            mine,
        } = Mining::new();
        let cripple = CrippleSpec {
            below: Share::billionths(500_000_000).unwrap(),
            kills: Filter::of_release_relations(kills),
        };
        let mut nodes = NodeBook::default();
        let spec = NodeSpec {
            resource: shop.gold,
            empty: EmptyNode::Goes,
            cripple: Some(cripple),
        };
        nodes.nodes.set(mine.mineral, spec);
        nodes
            .drop_offs
            .set(shop.depot, ResourceSet::from([shop.gold]));
        game.insert_resource(nodes);
        Units::give_type(&mut game, mine.mineral, Life::full(Num::int(100)));
        Units::give_type(&mut game, mine.worker, Life::full(Num::int(10)));
        shop.hall(&mut game, halves(0, 3));
        let node = mine.mineral(&mut game, halves(0, 12), 100);
        let [first, second] = [-2, 2].map(|x| mine.worker(&mut game, halves(x, 8), 0));
        Production::gather_at(&mut game, &[first, second], node);
        let waits = Some(GatherStep::Waiting {
            since: Tick::new(0),
        });
        assert_eq!(game.part::<Node>(node).holder(), Some(first));
        // At 51 life it stands; at 50, half its 100, it is crippled as tick 2 runs: a filter of
        // every relation kills its holder, whose life is gone, and one of allies alone, which
        // the neutral node does not regard the worker as, spares it, and it gathers on.
        game.part_mut::<Life>(node).take(Num::int(49));
        game.step();
        assert!(!game.part::<Node>(node).crippled());
        game.part_mut::<Life>(node).take(Num::ONE);
        game.step();
        let killed = kills == RelationSet::All;
        assert!(game.part::<Node>(node).crippled(), "{kills:?}");
        assert_eq!(game.part::<Life>(first).is_empty(), killed, "{kills:?}");
        assert_eq!(Production::gather_step(&game, second), waits, "{kills:?}");
        // The holder gone or done, the node frees to none, and its waiting worker waits on, as
        // the spared holder does once it brings its load back, its windup's 3 ticks from tick 0
        // done in tick 3.
        game.steps(5);
        assert_eq!(game.part::<Node>(node).holder(), None, "{kills:?}");
        assert_eq!(Production::gather_step(&game, second), waits, "{kills:?}");
        assert_eq!(shop.gold(&game), if killed { 0 } else { 5 }, "{kills:?}");
        if !killed {
            let back = Some(GatherStep::Waiting {
                since: Tick::new(3),
            });
            assert_eq!(Production::gather_step(&game, first), back);
        }
        // Healed past half in tick 8, it frees to the worker that waited first, the second,
        // whose gather runs from that tick.
        game.part_mut::<Life>(node).add(Num::ONE);
        game.step();
        assert!(!game.part::<Node>(node).crippled());
        assert_eq!(game.part::<Node>(node).holder(), Some(second), "{kills:?}");
        let gathers = Some(GatherStep::Gathering {
            since: Tick::new(8),
        });
        assert_eq!(Production::gather_step(&game, second), gathers, "{kills:?}");
    }
}

#[test]
fn a_worker_at_a_taken_node_goes_to_the_nearest_free_one_near_it_or_waits() {
    // Minerals at (0, 6), the one ordered, at (3.5, 6), 1.5 m from it, at (−5, 6), 3 m, and at
    // (12, 6), 10 m, past the bounce of 4 m. The first worker, at (0.5, 4), takes the first; the
    // second, at (−0.5, 4), finds it taken, and goes on to the nearest free node within 4 m of
    // it: to (3.5, 6), whose box is √11.25 m off, not to (−5, 6), √14.5 m off.
    let Mining { mut game, mine, .. } = Mining::new();
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let east = mine.mineral(&mut game, halves(7, 12), 100);
    mine.mineral(&mut game, halves(-10, 12), 100);
    mine.mineral(&mut game, halves(24, 12), 100);
    let first = mine.worker(&mut game, halves(1, 8), 0);
    let second = mine.worker(&mut game, halves(-1, 8), 0);
    Production::gather_at(&mut game, &[first, second], node);
    assert_eq!(game.part::<Node>(node).holder(), Some(first));
    assert_eq!(
        (
            Production::node_of(&game, second),
            Production::gather_step(&game, second)
        ),
        (Some(east), Some(GatherStep::ToNode))
    );

    // With only the far node free, the second waits at its own.
    let Mining { mut game, mine, .. } = Mining::new();
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    mine.mineral(&mut game, halves(24, 12), 100);
    let first = mine.worker(&mut game, halves(1, 8), 0);
    let second = mine.worker(&mut game, halves(-1, 8), 0);
    Production::gather_at(&mut game, &[first, second], node);
    let waits = GatherStep::Waiting {
        since: Tick::new(0),
    };
    assert_eq!(
        (
            Production::node_of(&game, second),
            Production::gather_step(&game, second)
        ),
        (Some(node), Some(waits))
    );
}

#[test]
fn a_node_frees_to_its_waiting_worker_as_its_holder_dies_or_takes_another_order() {
    // The first worker holds the mineral, and the second waits from tick 0. As tick 1's loop
    // runs, the holder is dead, or its loop ended by a move order of tick 1: the waiting worker
    // holds the node, and its gather runs from tick 1.
    for dies in [true, false] {
        let Mining { mut game, mine, .. } = Mining::new();
        let node = mine.mineral(&mut game, halves(0, 12), 100);
        let first = mine.worker(&mut game, halves(1, 8), 0);
        let second = mine.worker(&mut game, halves(-1, 8), 0);
        Production::gather_at(&mut game, &[first, second], node);
        if dies {
            game.insert_parts(first, Dead);
            game.step();
        } else {
            let away = OrdersDirective::Move {
                to: GroundPoint {
                    x: Num::int(10),
                    z: Num::ZERO,
                },
            };
            game.step_orders(PlayerSlot::new(0), &[Order::one(first, away)]);
        }
        let gathers = GatherStep::Gathering {
            since: Tick::new(1),
        };
        assert_eq!(
            game.part::<Node>(node).holder(),
            Some(second),
            "dies {dies}"
        );
        assert_eq!(
            Production::gather_step(&game, second),
            Some(gathers),
            "dies {dies}"
        );
    }
}

#[test]
fn a_block_of_use_ends_a_gather_with_no_load_and_the_loop_starts_again_as_it_ends() {
    // A worker in range gathers from tick 0. In tick 1 a tag blocks its `use` group: its gather
    // ends with no load, and the node frees. Its loop waits while blocked; once the block ends,
    // in tick 3, it takes the node again, its gather running from tick 3.
    let Mining { mut game, mine, .. } = Mining::new();
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    Units::set_blocks(&mut game, worker, &[Block::Use]);
    game.step();
    assert_eq!(
        (
            game.part::<Node>(node).holder(),
            Production::gather_step(&game, worker)
        ),
        (None, Some(GatherStep::ToNode))
    );
    game.step();
    assert_eq!(
        Production::gather_step(&game, worker),
        Some(GatherStep::ToNode)
    );
    Units::set_blocks(&mut game, worker, &[]);
    game.step();
    let gathers = GatherStep::Gathering {
        since: Tick::new(3),
    };
    assert_eq!(
        (
            game.part::<Node>(node).holder(),
            Production::gather_step(&game, worker)
        ),
        (Some(worker), Some(gathers))
    );
    assert_eq!(game.part::<Gatherer>(worker).load(), None);
}

#[test]
fn a_gather_whose_when_its_worker_fails_ends_with_no_load_and_starts_again_as_it_passes() {
    // The gather needs a worker of no `test_blocks_move` tag, whose block of moving keeps no
    // worker from a gather. A worker in range gathers from tick 0, its order's; in tick 2 it takes
    // the tag: its gather ends, and the node frees, as a block of `use` ends it. Once it loses the
    // tag, in tick 3, it takes the node again, its gather running from tick 3.
    let Mining { mut game, mine, .. } = Mining::new();
    Stats::load_test_modifiers(&mut game);
    let unmet = Filter::of_match(&game, "all:!test_blocks_move");
    ActionBook::amend(&mut game, |_, book| book.set_when(mine.gather, Some(unmet)));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    let state = |game: &Match| {
        (
            game.part::<Node>(node).holder(),
            Production::gather_step(game, worker),
        )
    };
    let gathers = |since| {
        Some(GatherStep::Gathering {
            since: Tick::new(since),
        })
    };
    game.step();
    assert_eq!(state(&game), (Some(worker), gathers(0)));
    Units::set_blocks(&mut game, worker, &[Block::Move]);
    game.step();
    assert_eq!(state(&game), (None, Some(GatherStep::ToNode)));
    Units::set_blocks(&mut game, worker, &[]);
    game.step();
    assert_eq!(state(&game), (Some(worker), gathers(3)));
    assert_eq!(game.part::<Gatherer>(worker).load(), None);
}

#[test]
fn a_load_past_what_an_amount_holds_stays_with_its_worker() {
    // The player holds 2 short of the most: the first load, 5, would pass it, so the worker,
    // in range of the hall, stands with it, and its loop keeps it at the drop-off. A worker no
    // player owns has no drop-off, and stands with its load too.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    let near_most = i64::MAX - 2;
    let resources = game.player_resources_mut(PlayerSlot::new(0));
    resources
        .unwrap()
        .try_gain(shop.gold, near_most, GainKind::Script)
        .unwrap();
    Production::gather_at(&mut game, &[worker], node);
    for _ in 1..=4 {
        game.step();
    }
    let stands = |game: &Match| {
        assert_eq!(shop.gold(game), near_most);
        let gatherer = *game.part::<Gatherer>(worker);
        assert_eq!(gatherer.load().map(|load| load.amount), Some(5));
        assert!(matches!(
            Production::gather_step(game, worker),
            Some(GatherStep::ToDropOff { .. })
        ));
        let to = game.try_part::<Destination>(worker).copied();
        assert_eq!(to.and_then(Destination::get), None);
    };
    stands(&game);
    let entity = game.unit_entity(worker);
    game.entity_mut(entity).remove::<Owner>();
    game.step();
    stands(&game);
}

#[test]
fn a_worker_sent_to_a_drop_off_returns_its_load_then_goes_back_and_keeps_one_none_takes() {
    // A worker that gathered the mineral carries 5 when its loop is cut by a move. Sent to the
    // hall, in range, it delivers at once and goes back to the mineral it gathered last, 1.5 m
    // off, though a free one spans x 1.5 to 3.5 at z 4, 1 m off and within 4 m of it.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let hall = shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    for _ in 1..=3 {
        game.step();
    }
    let nearer = mine.mineral(&mut game, halves(5, 8), 100);
    let mut gatherer = game.part_mut::<Gatherer>(worker);
    gatherer.set_unindexed(None);
    gatherer.carry(Some(Load {
        resource: shop.gold,
        amount: 5,
    }));
    Production::gather_at(&mut game, &[worker], hall);
    assert_eq!(shop.gold(&game), 10);
    // Both loads of 5 count as delivered, and as no other kind of gain.
    let held = game.player_resources(PlayerSlot::new(0)).unwrap();
    assert_eq!(held.gained(shop.gold, GainKind::Delivery), 10);
    assert_eq!(held.gained(shop.gold, GainKind::Script), 0);
    assert_eq!(Production::node_of(&game, worker), Some(node));
    assert_eq!(game.part::<Node>(nearer).holder(), None);
    assert_eq!(game.part::<Gatherer>(worker).load(), None);

    // A load no drop-off of its player takes, sent to gather gold, stays with its worker, which
    // stands with it and takes no gold.
    let stray = Load {
        resource: ResourceId::new(1),
        amount: 3,
    };
    let mut gatherer = game.part_mut::<Gatherer>(worker);
    gatherer.set_unindexed(None);
    gatherer.carry(Some(stray));
    Production::gather_at(&mut game, &[worker], node);
    for _ in 0..4 {
        game.step();
    }
    assert_eq!(game.part::<Gatherer>(worker).load(), Some(stray));
    assert_eq!(
        Production::gather_step(&game, worker),
        Some(GatherStep::ToDropOff { drop_off: None })
    );
    assert_eq!(
        (shop.gold(&game), game.part::<Node>(node).holder()),
        (10, None)
    );
}

#[test]
fn a_worker_delivers_a_load_of_another_resource_before_it_gathers() {
    // The hall spans z −1 to 1 at the origin, a tree of 100 wood z 5.5 to 6.5 at (0, 6); a worker
    // of a gather of gold and one of wood, at (0.5, 3) with 3 gold, is ordered to the tree in
    // tick 0, which walks it to the hall's reach, z = 2. Tick 1 delivers the 3 gold and walks
    // back; tick 3 takes the tree, tick 6 carries 5 wood, and tick 8 delivers them: no gold became
    // wood, and none was lost (04-capabilities/production.md, A worker delivers what it carries
    // before it gathers another resource).
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let wood = Wood::place(&mut game, shop, mine);
    let hall = shop.hall(&mut game, halves(0, 0));
    let tree = Spawn::of(wood.tree, halves(0, 12))
        .team(Team::new(2))
        .parts(Node::new(100))
        .place(&mut game);
    let learned = Rank::new(1);
    let gathers = [mine.gather, wood.gather].map(|gather| (gather, SlotKind::new(0), learned));
    let parts = (
        Owner::new(PlayerSlot::new(0)),
        TimedSlots::new(ActionSlots::new(gathers)),
    );
    let worker = Spawn::of(mine.worker, halves(1, 6))
        .parts(parts)
        .place(&mut game);
    let gold = |amount| Load {
        resource: shop.gold,
        amount,
    };
    game.part_mut::<Gatherer>(worker).carry(Some(gold(3)));
    let target = ActionTarget::Unit(tree);
    let to_tree = OrdersDirective::Slot { slot: 1, target };
    Production::tick_ordering(&mut game, 0, worker, to_tree);
    assert_eq!(
        (
            game.part::<Gatherer>(worker).load(),
            Production::gather_step(&game, worker)
        ),
        (
            Some(gold(3)),
            Some(GatherStep::ToDropOff {
                drop_off: Some(hall)
            })
        )
    );
    // What player 0 holds of gold and of wood, and what the tree has left.
    let seen = |game: &Match| {
        let held = game.player_resources(PlayerSlot::new(0)).unwrap();
        let left = game.part::<Node>(tree).amount();
        (held.amount(shop.gold), held.amount(wood.resource), left)
    };
    let mut by_tick = vec![seen(&game)];
    for tick in 1..=22 {
        game.step();
        by_tick.push(seen(&game));
        // The worker took the tree again in tick 10. A load of gold it holds as its windup runs,
        // as a restore or a slot whose gather changed leaves one, ends the windup with nothing
        // taken in tick 12, which frees the tree; tick 13 sets out for the hall, tick 15 delivers
        // the 2 gold, and tick 17 takes the tree again, for 5 wood in tick 20 that tick 22
        // delivers.
        if tick == 11 {
            let since = Tick::new(10);
            assert_eq!(
                Production::gather_step(&game, worker),
                Some(GatherStep::Gathering { since })
            );
            game.part_mut::<Gatherer>(worker).carry(Some(gold(2)));
        }
        if tick == 12 {
            assert_eq!(
                (
                    game.part::<Node>(tree).holder(),
                    game.part::<Gatherer>(worker).load(),
                    Production::gather_step(&game, worker)
                ),
                (None, Some(gold(2)), Some(GatherStep::ToNode))
            );
        }
    }
    let at = |tick: usize| by_tick[tick];
    assert_eq!([at(0), at(1)], [(0, 0, 100), (3, 0, 100)]);
    assert_eq!([at(5), at(6)], [(3, 0, 100), (3, 0, 95)]);
    assert_eq!([at(7), at(8)], [(3, 0, 95), (3, 5, 95)]);
    assert_eq!([at(14), at(15)], [(3, 5, 95), (5, 5, 95)]);
    assert_eq!([at(19), at(20)], [(5, 5, 95), (5, 5, 90)]);
    assert_eq!([at(21), at(22)], [(5, 5, 90), (5, 10, 90)]);
}

#[test]
fn a_node_that_runs_out_mid_trip_sends_its_worker_to_the_nearest_free_one() {
    // The mineral at (0, 6) holds 5, one trip; another at (3.5, 6), 1.5 m off, holds 100. The
    // worker, in range of the first and of the hall, takes the 5 as tick 3's gather ends and
    // delivers them; the first, with nothing left, is gone to the loop, so the worker goes on
    // to the second in the same tick, and the first despawns as the tick ends.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 5);
    let east = mine.mineral(&mut game, halves(7, 12), 100);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    for _ in 1..=3 {
        game.step();
    }
    assert_eq!(
        (
            shop.gold(&game),
            game.try_part::<Node>(node).map(|node| node.amount())
        ),
        (5, None)
    );
    assert_eq!(
        (
            Production::node_of(&game, worker),
            Production::gather_step(&game, worker)
        ),
        (Some(east), Some(GatherStep::ToNode))
    );
}

#[test]
fn a_worker_with_nowhere_to_go_regroups_at_its_players_unit_its_first_filter_to_select_one_selects()
{
    // The worker of `a_node_that_runs_out_mid_trip_sends_its_worker_to_the_nearest_free_one`
    // delivers the last 5 of its mineral in tick 3 with no other within 4 m. Its gather regroups
    // at a `camp`, else any ally: player 0's camp, a circle of 1 m at (−8, 6), though player 1's
    // camp at (−3, 6) and player 0's hall are nearer, as only its player's units count and the
    // first filter selects one. It walks there in the same tick, and stands within its gather's
    // 1 m of the camp's edge, x −7.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let tagged = UnitTypeCore {
        tags: vec![DeclaredName::new("camp").unwrap()],
        ..UnitTypeCore::default()
    };
    let camp_type = Units::load_type(&mut game, TypeScope::Mode, "camp", &tagged);
    let circle = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
    Units::give_type(&mut game, camp_type, circle);
    mine.regroup(&mut game, &["allies:camp", "allies"]);
    let hall = shop.hall(&mut game, halves(0, 3));
    let camp = |game: &mut Match, x, owner| {
        let parts = Owner::new(PlayerSlot::new(owner));
        Spawn::of(camp_type, halves(x, 12)).parts(parts).place(game)
    };
    let own = camp(&mut game, -16, 0);
    camp(&mut game, -6, 1);
    let node = mine.mineral(&mut game, halves(0, 12), 5);
    let worker = mine.worker(&mut game, halves(1, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    for _ in 1..=3 {
        game.step();
    }
    let regrouping = |at| Some(GatherStep::Regrouping { at: Some(at) });
    assert_eq!(shop.gold(&game), 5);
    assert_eq!(Production::gather_step(&game, worker), regrouping(own));
    let x = |game: &Match| game.part::<Position>(worker).get().x;
    for _ in 4..=20 {
        game.step();
    }
    assert_eq!(Production::gather_step(&game, worker), regrouping(own));
    assert!(
        x(&game) <= Num::int(-6) && x(&game) > Num::int(-7),
        "{}",
        x(&game)
    );
    assert_eq!(game.part::<Destination>(worker).get(), None);
    // Its camp gone, no camp of its player stands: it regroups at the nearest ally, the hall.
    let entity = game.unit_entity(own);
    game.remove_units(&[entity]);
    game.step();
    assert_eq!(Production::gather_step(&game, worker), regrouping(hall));
    // A mineral within 4 m of where it stands, though far from its first's place, is its next,
    // which it reaches at once and gathers from tick 22.
    let here = game.part::<Position>(worker).get();
    let near = mine.mineral(&mut game, here, 10);
    game.step();
    assert_eq!(
        (
            Production::node_of(&game, worker),
            Production::gather_step(&game, worker)
        ),
        (
            Some(near),
            Some(GatherStep::Gathering {
                since: Tick::new(22)
            })
        )
    );
}

#[test]
fn a_unit_trained_toward_a_node_gathers_there_by_its_first_gather() {
    // A barracks whose rally point is the mineral trains a worker at once; it spawns with the
    // gather in its slot 0, which gathers the mineral's gold, and its loop goes to the mineral
    // as the next tick's orders are checked.
    let Mining {
        mut game,
        shop,
        mine,
    } = Mining::new();
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let gather = mine.gather;
    let worker_type = shop.grunt;
    let slots = ActionSlots::new([(gather, SlotKind::new(0), Rank::new(1))]);
    Shop::give(&mut game, worker_type, slots);
    Shop::give(&mut game, worker_type, Gatherer::default());
    let train = Production::add_train(&mut game, worker_type, Ticks::ZERO, None);
    let barracks = Production::allocate_id(&mut game);
    let player = Some(PlayerSlot::new(0));
    shop.producer(
        &mut game,
        barracks,
        -10,
        Team::new(0),
        player,
        train,
        TrainQueue::default(),
    );
    game.insert_parts(barracks, Rally::new(Some(RallyTarget::Unit(node))));
    Production::order_train(&mut game, barracks);
    game.step();
    let index = game.resource::<EntityIndex>();
    let units = index
        .iter()
        .map(|(id, _)| id)
        .filter(|id| id.is_allocated());
    let trained = units.max().unwrap();
    assert_eq!(
        Production::gather_step(&game, trained),
        Some(GatherStep::Ordered)
    );
    game.step();
    assert_eq!(
        (
            Production::node_of(&game, trained),
            Production::gather_step(&game, trained)
        ),
        (Some(node), Some(GatherStep::ToNode))
    );
}

#[test]
fn a_predicting_clients_gather_loop_reads_only_what_it_holds() {
    // The client predicts player 0's hall and worker, and holds as the server sent them a mineral
    // and a rival worker that gathers it. Its worker is ordered to the same mineral.
    Release::sync_held(&ORDERING, 24, |game| {
        let shop = Shop::place(game);
        let mine = Mine::place(game, shop);
        shop.hall(game, halves(0, 0));
        let node = mine.mineral(game, halves(0, 12), 100);
        let rival = mine.worker(game, halves(2, 10), 0);
        Production::gather_at(game, &[rival], node);
        game.step();
        game.insert_parts(node, Unpredicted);
        game.insert_parts(rival, Unpredicted);
        let worker = mine.worker(game, halves(1, 6), 0);
        Production::gather_at(game, &[worker], node);
    });
}

#[test]
fn a_worker_that_dies_or_loses_its_node_ends_its_gather_and_frees_the_node() {
    // As in the first test, tick 0 walks the worker to the mineral and tick 1 takes it. In tick
    // 2 the worker dies: its order ends, as a dead unit takes none, and the mineral frees, so the
    // worker gathers from no node as it respawns. Or the mineral dies: the worker finds no node
    // it gathers near it and stops, and frees the mineral in that tick's step.
    for worker_dies in [true, false] {
        let Mining {
            mut game,
            shop,
            mine,
        } = Mining::new();
        shop.hall(&mut game, halves(0, 0));
        let node = mine.mineral(&mut game, halves(0, 12), 12);
        let worker = mine.worker(&mut game, halves(1, 6), 0);
        Production::gather_at(&mut game, &[worker], node);
        game.step();
        game.step();
        assert!(matches!(
            Production::gather_step(&game, worker),
            Some(GatherStep::Gathering { .. })
        ));
        assert_eq!(game.part::<Node>(node).holder(), Some(worker));
        game.insert_parts(if worker_dies { worker } else { node }, Dead);
        game.step();
        assert_eq!(
            Production::gather_step(&game, worker),
            None,
            "{worker_dies}"
        );
        assert_eq!(game.part::<Node>(node).holder(), None, "{worker_dies}");
    }
}

/// What a match shows after a tick: player 0's gold, what the mineral holds, none once it is
/// gone, and what the worker carries.
type Seen = (i64, Option<u32>, Option<u32>);

/// Gold, the mineral and the worker's load after each of ticks 0 to `ticks`, of a worker at
/// (0, 4), in range of a mineral of `amount` at (0, 6) and of the hall at (0, 1.5), so it never
/// walks, its gather paced by `pace` or left as it is with none.
fn gather_by_tick(amount: u32, pace: Option<(u32, u64)>, ticks: usize) -> Vec<Seen> {
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let (unit, deliver) = pace.unwrap_or((5, 0));
    let pace = Pace {
        unit,
        deliver,
        empty: EmptyNode::Goes,
    };
    let mine = Mine::place_paced(&mut game, shop, pace);
    shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), amount);
    let worker = mine.worker(&mut game, halves(0, 8), 0);
    let seen = |game: &Match| {
        let load = game.part::<Gatherer>(worker).load();
        (
            shop.gold(game),
            game.try_part::<Node>(node).map(|node| node.amount()),
            load.map(|load| load.amount),
        )
    };
    Production::gather_at(&mut game, &[worker], node);
    let mut by_tick = vec![seen(&game)];
    for _ in 1..=ticks {
        game.step();
        by_tick.push(seen(&game));
    }
    by_tick
}

#[test]
fn a_gathers_unit_fills_a_trip_windup_by_windup_and_the_last_trip_takes_what_is_left() {
    // A trip carries 5, each windup of 3 ticks taking 2 of it; the worker takes the mineral of 12
    // in tick 0. Ticks 3 and 6 take 2 each, tick 9 the last 1 of the trip, which it delivers at
    // once, and takes the mineral again: 7 left. Ticks 12, 15 and 18 take 2, 2 and 1, the second
    // trip, 10 delivered; tick 21 takes the last 2, a short trip, and delivers 12 as the mineral
    // runs out and goes.
    let by_tick = gather_by_tick(12, Some((2, 0)), 21);
    let at = |ticks: [usize; 7]| ticks.map(|tick| by_tick[tick]);
    assert_eq!(
        at([0, 3, 6, 8, 9, 12, 15]),
        [
            (0, Some(12), None),
            (0, Some(10), Some(2)),
            (0, Some(8), Some(4)),
            (0, Some(8), Some(4)),
            (5, Some(7), None),
            (5, Some(5), Some(2)),
            (5, Some(3), Some(4)),
        ]
    );
    assert_eq!(
        [by_tick[18], by_tick[20], by_tick[21]],
        [(10, Some(2), None), (10, Some(2), None), (12, None, None)]
    );
    // With no unit, each windup takes the whole trip's 5: 5 by tick 3, 10 by 6, and the last 2
    // by 9.
    let whole = gather_by_tick(12, None, 9);
    assert_eq!(
        [whole[2], whole[3], whole[6], whole[9]],
        [
            (0, Some(12), None),
            (5, Some(7), None),
            (10, Some(2), None),
            (12, None, None)
        ]
    );
}

#[test]
fn a_worker_stands_its_gathers_time_at_the_drop_off_before_its_load_joins() {
    // The worker's windup ends in tick 3, and it reaches the hall at once: it stands there 2
    // ticks, and its 5 join the gold in tick 5, as it takes the mineral again; its next load
    // joins in tick 10. The mineral frees as its windup ends, though the worker stands with its
    // load. With no time at the drop-off, the loads join in ticks 3 and 6.
    let gold = |by_tick: &[Seen]| by_tick.iter().map(|seen| seen.0).collect::<Vec<_>>();
    let stands = gather_by_tick(100, Some((5, 2)), 10);
    assert_eq!(gold(&stands), [0, 0, 0, 0, 0, 5, 5, 5, 5, 5, 10]);
    let at_once = gather_by_tick(100, None, 10);
    assert_eq!(gold(&at_once), [0, 0, 0, 5, 5, 5, 10, 10, 10, 15, 15]);

    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let pace = Pace {
        unit: 5,
        deliver: 2,
        empty: EmptyNode::Goes,
    };
    let mine = Mine::place_paced(&mut game, shop, pace);
    let hall = shop.hall(&mut game, halves(0, 3));
    let node = mine.mineral(&mut game, halves(0, 12), 100);
    let worker = mine.worker(&mut game, halves(0, 8), 0);
    Production::gather_at(&mut game, &[worker], node);
    for _ in 1..=3 {
        game.step();
    }
    let delivering = GatherStep::Delivering {
        drop_off: hall,
        since: Tick::new(3),
    };
    assert_eq!(Production::gather_step(&game, worker), Some(delivering));
    assert_eq!(game.part::<Node>(node).holder(), None);
}

#[test]
fn an_empty_node_that_stays_stands_and_no_worker_gathers_it() {
    // A mineral of 5, one trip, runs out in tick 3: one that goes despawns as the tick ends, and
    // one that stays stands, empty. A worker ordered to it then gathers nothing.
    for stays in [false, true] {
        let mut game = ordering_match();
        let shop = Shop::place(&mut game);
        let pace = Pace {
            unit: 5,
            deliver: 0,
            empty: if stays {
                EmptyNode::Stays
            } else {
                EmptyNode::Goes
            },
        };
        let mine = Mine::place_paced(&mut game, shop, pace);
        shop.hall(&mut game, halves(0, 3));
        let node = mine.mineral(&mut game, halves(0, 12), 5);
        let worker = mine.worker(&mut game, halves(0, 8), 0);
        Production::gather_at(&mut game, &[worker], node);
        for _ in 1..=3 {
            game.step();
        }
        assert_eq!(shop.gold(&game), 5, "stays {stays}");
        let left = game.try_part::<Node>(node).map(|node| node.amount());
        assert_eq!(left, stays.then_some(0), "stays {stays}");
        assert_eq!(
            Production::gather_step(&game, worker),
            None,
            "stays {stays}"
        );
        if stays {
            Production::gather_at(&mut game, &[worker], node);
            assert_eq!(Production::gather_step(&game, worker), None);
        }
    }
}

#[test]
fn a_producer_that_starts_its_gatherers_sends_each_to_the_nearest_free_node_within_its_bounce() {
    // A barracks at (−10, 0) with no exit trains a worker at once, which spawns in the cell by it
    // nearest its rally point at (−10, −8). Minerals stand at (−10, 3), at (−10, −4.5), farther
    // from the worker's cell, and at (−10, 8), past the bounce of 4 m from its body. A barracks
    // that starts its gatherers sends the worker to the nearest, though a rally point is set; one
    // that does not leaves it to the rally point. With only the mineral past the bounce, the
    // worker walks to the rally point.
    let near = halves(-20, 6);
    let farther = halves(-20, -9);
    let past = halves(-20, 16);
    let rally = GroundPoint {
        x: Num::int(-10),
        z: Num::int(-8),
    };
    let rally_point = Vec3::new(Num::int(-10), Num::ZERO, Num::int(-8));
    let cases = [
        (true, vec![near, farther, past], Some(0), None),
        (false, vec![near, farther, past], None, Some(rally_point)),
        (true, vec![past], None, Some(rally_point)),
    ];
    for (gathers, minerals, gathered, walks) in cases {
        let Mining {
            mut game,
            shop,
            mine,
        } = Mining::new();
        let nodes: Vec<StableId> = minerals
            .iter()
            .map(|&at| mine.mineral(&mut game, at, 100))
            .collect();
        let worker_type = shop.grunt;
        let slots = ActionSlots::new([(mine.gather, SlotKind::new(0), Rank::new(1))]);
        Shop::give(&mut game, worker_type, slots);
        Shop::give(&mut game, worker_type, Gatherer::default());
        let spec = ProducerSpec {
            queue: NonZeroU8::new(3).unwrap(),
            exit: None,
            rally: None,
            gathers,
            free: Box::new([]),
            places: Box::new([]),
            doors: None,
        };
        Shop::regive(&mut game, shop.barracks, spec);
        let train = Production::add_train(&mut game, worker_type, Ticks::ZERO, None);
        let barracks = Production::allocate_id(&mut game);
        let player = Some(PlayerSlot::new(0));
        let queue = TrainQueue::default();
        shop.producer(&mut game, barracks, -10, Team::new(0), player, train, queue);
        game.insert_parts(barracks, Rally::new(Some(RallyTarget::Point(rally))));
        Production::order_train(&mut game, barracks);
        game.step();
        let [trained] = <[Spawned; 1]>::try_from(Shop::spawned(&mut game, worker_type)).unwrap();
        let worker = trained.id;
        let to = game.part::<Destination>(worker).get();
        assert_eq!(to, walks, "gathers {gathers}, {minerals:?}");
        game.step();
        let node = gathered.map(|nth: usize| nodes[nth]);
        let step = node.map(|_| GatherStep::ToNode);
        assert_eq!(
            (
                Production::node_of(&game, worker),
                Production::gather_step(&game, worker)
            ),
            (node, step),
            "gathers {gathers}, {minerals:?}"
        );
    }
}
