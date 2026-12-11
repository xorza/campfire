use campfire_geometry::Placed;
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
        share: share("0.25"),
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
    // origin, whose box spans x −2 to 2. Each walks a meter a tick to the point of the box
    // nearest it, until within the repair's 1 m of the box from its body of a half meter. The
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
    let mut ticks = 0;
    while order_of(&game, first) == Some(ordered) {
        assert_eq!(order_of(&game, second), Some(ordered));
        assert!(game.part::<AtWork>(first).get());
        assert_eq!(game.part::<Life>(hall).current(), Num::int(50));
        game.step();
        ticks += 1;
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
    assert!(!game.part::<AtWork>(second).get());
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
    assert!(!game.part::<AtWork>(first).get());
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
