use std::num::NonZeroU32;

use campfire_geometry::{Placed, Shape};
use campfire_names::{Filter, Filters};
use campfire_orders::OrdersDirective;
use campfire_sim::Position;
use campfire_units::{AtWork, Life, MapBook};
use campfire_values::RelationSet;

use super::construction::{Building, Rules};
use super::*;
use crate::{halves, share};

/// A repair of a quarter of its target's most life a second, of allied units, from 1 m of their
/// bodies, and the idle search of `idle`.
fn repair(idle: Option<RepairIdle>) -> RepairSpec {
    RepairSpec {
        rate: RepairRate::Share(share("0.25")),
        targets: Filters::from([Filter::of_release_relations(RelationSet::Allies)]),
        reach: Distance::new(Num::ONE).unwrap(),
        idle,
    }
}

/// A yard whose builders repair by `spec`, and player 0's hall at the origin, a box of 4 by 2 m
/// of 100 life, down to 50.
fn repair_yard(spec: RepairSpec) -> (Building, StableId) {
    let mut scene = Building::new(Rules::of(Style::Alone));
    Units::give_type(&mut scene.game, scene.yard.builder, spec);
    let hall = scene.shop.hall(&mut scene.game, Vec3::ZERO);
    scene.game.part_mut::<Life>(hall).take(Num::int(50));
    (scene, hall)
}

/// The repair order of `unit`, none when it repairs nothing.
fn order_of(game: &Match, unit: StableId) -> Option<RepairOrder> {
    game.part::<Repairer>(unit).order()
}

#[test]
fn a_builder_walks_to_a_hurt_building_and_repairs_a_share_a_second_alone_until_whole() {
    // Two builders at (−10, 0) and (10, 0), the first spawned first, repair the hall at the
    // origin, whose box spans x −2 to 2. Each walks a meter a tick into the hall, toward its
    // place, until within the repair's 1 m of the box from its body of a half meter. The
    // first holds the hall from the tick it comes within reach, the 7th after the order's; the
    // second, which stands mirrored across the hall a tick later, finds it held, and its order
    // ends, as one repairer heals a unit at a time. The hall regains 25 of its 100 life a second,
    // a 30th of it a tick, the remainder carried, so from 50 it holds 75 after 30 ticks held and
    // is whole after 60, and the order ends in the tick after.
    let (scene, hall) = repair_yard(repair(None));
    let Building { mut game, yard, .. } = scene;
    let first = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    let second = yard.builder(&mut game, halves(20, 0), Team::new(0), 0);
    let to_hall = OrdersDirective::Repair { target: hall };
    Production::give_orders(&mut game, 0, &[(first, to_hall), (second, to_hall)]);
    let ordered = RepairOrder {
        target: hall,
        holds: false,
    };
    let into_hall = Destination::to_unit(hall, Vec3::ZERO);
    let mut ticks = 0;
    while order_of(&game, first) == Some(ordered) {
        assert_eq!(order_of(&game, second), Some(ordered));
        assert_eq!(*game.part::<AtWork>(first), AtWork::Station);
        assert_eq!(game.part::<Life>(hall).current(), Num::int(50));
        game.step();
        ticks += 1;
        if order_of(&game, first) == Some(ordered) {
            assert_eq!(*game.part::<Destination>(first), into_hall);
        }
        assert!(ticks <= 7, "the first builder arrives within 7 ticks");
    }
    assert_eq!(ticks, 7);
    let holds = RepairOrder {
        holds: true,
        ..ordered
    };
    assert_eq!(order_of(&game, first), Some(holds));
    assert_eq!(order_of(&game, second), Some(ordered));
    game.step();
    assert_eq!(order_of(&game, first), Some(holds));
    assert_eq!(order_of(&game, second), None);
    assert_eq!(*game.part::<AtWork>(second), AtWork::Free);
    let [at, other] = [first, second].map(|unit| game.part::<Position>(unit).get());
    assert_eq!(other, Vec3::new(-at.x, at.y, at.z));
    let reach = Distance::new(Num::ONE).unwrap();
    let builder = Placed::new(at, Body::shape_of(Some(game.part::<Body>(first))));
    let box_shape = Body::shape_of(Some(game.part::<Body>(hall)));
    let held = Placed::new(Vec3::ZERO, box_shape);
    assert!(
        game.resource::<MapBook>()
            .metric()
            .reaches(builder, reach, held)
    );
    for _ in 2..30 {
        game.step();
    }
    assert_eq!(game.part::<Life>(hall).current(), Num::int(75));
    for _ in 0..30 {
        game.step();
    }
    assert_eq!(game.part::<Life>(hall).current(), Num::int(100));
    assert_eq!(order_of(&game, first), Some(holds));
    game.step();
    assert_eq!(order_of(&game, first), None);
    assert_eq!(*game.part::<AtWork>(first), AtWork::Free);
    // The builder stands where it repaired.
    assert_eq!(game.part::<Position>(first).get(), at);
}

#[test]
fn an_idle_builder_repairs_the_nearest_hurt_unit_of_its_own_player_once_its_wait_ends() {
    // A builder at (−10, 0) that searches within 20 m after 3 ticks idle: a hurt hall of player
    // 1, of its own team, stands 5 m off at (−10, 5), and a whole hall of player 0 4 m off at
    // (−10, −4); it takes its own player's hurt hall at the origin, 10 m off. Its wait starts
    // in the first tick the match runs, which finds it idle, and ends 3 ticks on, in the 4th,
    // which searches; no tick before orders it.
    let searches = RepairIdle {
        wait: Ticks::new(3),
        range: Distance::new(Num::int(20)).unwrap(),
    };
    let (scene, hall) = repair_yard(repair(Some(searches)));
    let Building {
        mut game,
        shop,
        yard,
    } = scene;
    let body = BodyForm::new(
        BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap(),
        Layer::FIRST,
    )
    .at(Num::ZERO);
    let theirs = Spawn::of(shop.depot, halves(-20, 10))
        .parts((Owner::new(PlayerSlot::new(1)), body))
        .place(&mut game);
    game.part_mut::<Life>(theirs).take(Num::int(50));
    shop.hall(&mut game, halves(-20, -8));
    let builder = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    let start = game.now().get();
    while order_of(&game, builder).is_none() {
        game.step();
        assert!(
            game.now().get() <= start + 4,
            "the search comes within 4 ticks"
        );
    }
    assert_eq!(game.now().get(), start + 4);
    let ordered = RepairOrder {
        target: hall,
        holds: false,
    };
    assert_eq!(order_of(&game, builder), Some(ordered));
    assert_eq!(game.part::<RepairWait>(builder).get(), None);
}

/// The dock order of `unit`, none when it docks nowhere.
fn dock_of(game: &Match, unit: StableId) -> Option<DockOrder> {
    game.part::<Docker>(unit).order()
}

/// A yard whose builders of 400 life dock, and player 0's whole hall at the origin, a box of 4 by
/// 2 m, a dock of allied units at `point`, within 1 m, that mends each over 5 s.
fn dock_yard(point: Option<FramePoint>) -> (Building, StableId) {
    let (mut scene, hall) = repair_yard(repair(None));
    let game = &mut scene.game;
    game.part_mut::<Life>(hall).fill();
    let dock = DockSpec {
        filter: Filter::of_release_relations(RelationSet::Allies),
        ms: NonZeroU32::new(5000).unwrap(),
        reach: Distance::new(Num::ONE).unwrap(),
        point,
    };
    Units::give_type(game, scene.shop.depot, dock);
    Units::give_type(game, scene.yard.builder, Docker::default());
    Units::give_type(game, scene.yard.builder, Life::full(Num::int(400)));
    (scene, hall)
}

#[test]
fn a_dock_mends_its_first_docker_over_its_time_while_the_next_waits_beside_it_then_docks() {
    // The hall at the origin, a box of x −2 to 2 and z −1 to 1, docks allied units at its point
    // (0, 3), within 1 m, mending each over 5 s. Two builders of a half meter and 400 life are
    // ordered there: the first, at 200 from (0, 10), walks a meter a tick to the point; the
    // second, at 100 from (10, 0), finds the dock held once the first docks, and waits within 1 m
    // of the hall's box; a third, whole, the dock refuses in the order's tick. The first docks in
    // the 6th tick after the order's, at (0, 4), its body within 1 m of the point. Docked, it
    // gains its 200 missing over 5 s, 40 a second, a 30th a tick, the remainder carried, from the
    // tick it docks: 300 after 75 ticks, whole after 150, and its order ends in the tick after, as
    // it leaves whole and stands; in that tick the second walks from beside the box to the point,
    // 3.9 m off, a meter a tick, and docks in the 3rd tick after, at 60 a second, its 300 missing
    // over 5 s.
    let (scene, hall) = dock_yard(FramePoint::new([Num::ZERO, Num::int(3)]));
    let Building { mut game, yard, .. } = scene;
    let first = yard.builder(&mut game, halves(0, 20), Team::new(0), 0);
    let second = yard.builder(&mut game, halves(20, 0), Team::new(0), 0);
    game.part_mut::<Life>(first).take(Num::int(200));
    game.part_mut::<Life>(second).take(Num::int(300));
    let whole = yard.builder(&mut game, halves(-20, 0), Team::new(0), 0);
    let to_hall = OrdersDirective::Dock { target: hall };
    let orders = [(first, to_hall), (second, to_hall), (whole, to_hall)];
    Production::give_orders(&mut game, 0, &orders);
    assert_eq!(dock_of(&game, whole), None);
    let ordered = DockOrder {
        dock: hall,
        docked: None,
    };
    let life = |game: &Match, unit| game.part::<Life>(unit).current();
    let mut ticks = 0;
    while dock_of(&game, first) == Some(ordered) {
        assert_eq!(dock_of(&game, second), Some(ordered));
        game.step();
        ticks += 1;
        assert!(ticks <= 6, "the first builder docks within 6 ticks");
    }
    assert_eq!(ticks, 6);
    let docked = DockOrder {
        docked: Some(Num::int(40)),
        ..ordered
    };
    assert_eq!(dock_of(&game, first), Some(docked));
    let docked_at = Vec3::new(Num::ZERO, Num::ZERO, Num::int(4));
    assert_eq!(game.part::<Position>(first).get(), docked_at);
    for _ in 1..75 {
        game.step();
    }
    assert_eq!(life(&game, first), Num::int(300));
    assert_eq!(dock_of(&game, second), Some(ordered));
    let waits = game.part::<Position>(second).get();
    let beside = Placed::new(waits, Body::shape_of(Some(game.part::<Body>(second))));
    let box_shape = Body::shape_of(Some(game.part::<Body>(hall)));
    let reach = Distance::new(Num::ONE).unwrap();
    assert!(game.resource::<MapBook>().metric().reaches(
        beside,
        reach,
        Placed::new(Vec3::ZERO, box_shape)
    ));
    for _ in 75..150 {
        game.step();
    }
    assert_eq!(life(&game, first), Num::int(400));
    assert_eq!(dock_of(&game, first), Some(docked));
    assert_eq!(life(&game, second), Num::int(100));
    game.step();
    assert_eq!(dock_of(&game, first), None);
    let mut walked = 0;
    while dock_of(&game, second) == Some(ordered) {
        game.step();
        walked += 1;
        assert!(walked <= 3, "the second builder docks within 3 ticks");
    }
    assert_eq!(walked, 3);
    // The first stands where it docked.
    assert_eq!(game.part::<Position>(first).get(), docked_at);
    let next = DockOrder {
        docked: Some(Num::int(60)),
        ..ordered
    };
    assert_eq!(dock_of(&game, second), Some(next));
}

#[test]
fn a_dock_of_no_point_docks_a_unit_within_its_reach_of_its_body() {
    // A builder at (0, 10) docks at the hall of no point as its body of a half meter comes
    // within 1 m of the box's side at z 1, at z 2.5 or nearer, 2 m and more from the middle: it
    // walks about a meter a tick, by its path, and docks in the 8th tick after the order's.
    let (scene, hall) = dock_yard(None);
    let Building { mut game, yard, .. } = scene;
    let unit = yard.builder(&mut game, halves(0, 20), Team::new(0), 0);
    game.part_mut::<Life>(unit).take(Num::int(100));
    Production::give_orders(
        &mut game,
        0,
        &[(unit, OrdersDirective::Dock { target: hall })],
    );
    let mut ticks = 0;
    while dock_of(&game, unit).is_some_and(|order| order.docked.is_none()) {
        game.step();
        ticks += 1;
        assert!(ticks <= 8, "the builder docks within 8 ticks");
    }
    assert_eq!(ticks, 8);
    let docked = DockOrder {
        dock: hall,
        docked: Some(Num::int(20)),
    };
    assert_eq!(dock_of(&game, unit), Some(docked));
    // Docked within its reach of the body, and out of its reach of the middle.
    let at = game.part::<Position>(unit).get();
    let unit_body = Placed::new(at, Body::shape_of(Some(game.part::<Body>(unit))));
    let hall_body = Placed::new(Vec3::ZERO, Body::shape_of(Some(game.part::<Body>(hall))));
    let reach = Distance::new(Num::ONE).unwrap();
    let metric = game.resource::<MapBook>().metric();
    assert!(metric.reaches(unit_body, reach, hall_body));
    assert!(!metric.reaches(unit_body, reach, Placed::new(Vec3::ZERO, Shape::POINT)));
}
