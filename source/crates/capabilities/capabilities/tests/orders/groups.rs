//! The orders of `orders` to a group, and the selects that command it.

use std::num::NonZeroI64;

use campfire_math::Distance;
use campfire_navigation::{FlightData, FlightRise};
use campfire_sim::MatchRate;
use campfire_units::{MapBook, PlayArea, Surfaces, WalkPace};
use campfire_values::TypeScope;

use super::*;

#[test]
fn a_move_to_a_group_keeps_its_shape_away_from_its_box_and_shares_one_route_search() {
    // Player 0's walkers at (1, 2), (4, 6) and (2, 3), player 1's at (3, 3), and player 0's unit
    // that does not walk at (0, 0), all named by one order, on a pathing grid with a wall from
    // x = 10 to 12 and z = −4 to 16. The box of player 0's walkers runs from (1, 2) to (4, 6),
    // center (2.5, 4). A move to (20, 10) sends each to its offset from the center added to it:
    // (18.5, 8), (21.5, 12) and (19.5, 9); a move to (3, 4), inside the box, sends each to (3, 4)
    // itself. The others stay. Past the wall the three plan one search, where three orders of one
    // unit each plan three; (3, 4) each sees, so its route is the line, with no search
    // (04-capabilities/navigation.md, A route in sight is a line). In a play area that ends at
    // x = 15 the move's point is (15, 10), and each offset from it is held to the area too:
    // (13.5, 8), (15, 12) and (14.5, 9) (04-capabilities/navigation.md, A person's routes stay in
    // the play area).
    let half = |x: i64, z: i64| Vec3::new(Num::HALF * x, Num::ZERO, Num::HALF * z);
    let away = [half(37, 16), half(43, 24), half(39, 18)];
    let held = [half(27, 16), half(30, 24), half(29, 18)];
    for (goal, goals, one_each, searched, area_x) in [
        ((20, 10), away, false, 1, 30),
        ((3, 4), [Vec3::from((3, 0, 4)); 3], false, 0, 30),
        ((20, 10), [Vec3::from((20, 0, 10)); 3], true, 3, 30),
        ((20, 10), held, false, 1, 15),
    ] {
        let mut game = orders_match();
        let bounds = Bounds::new([Num::int(-30); 2], [Num::int(30); 2]).unwrap();
        MapBook::amend(&mut game, |_, map| map.bounds = bounds);
        let area = Bounds::new([Num::int(-30); 2], [Num::int(area_x), Num::int(30)]).unwrap();
        PlayArea::set(&mut game, area);
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::ZERO).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        let grid = Grid::new(Num::ONE, bounds).unwrap();
        Navigation::load_pathing(&mut game, grid, [walker]);
        let wall = Units::load_next_type(&mut game, &UnitTypeCore::default());
        let body = BodyShape::box_sized([Num::int(2), Num::int(20)]).unwrap();
        Units::give_type(&mut game, wall, BodyForm::new(body, Layer::FIRST));
        let hero = armed(&mut game, still_target(10), Some(meter()));
        let still = armed(&mut game, still_target(10), None);
        Spawn::of(wall, Vec3::from((11, 0, 6))).place(&mut game);
        let walkers = [
            Vec3::from((1, 0, 2)),
            Vec3::from((4, 0, 6)),
            Vec3::from((2, 0, 3)),
        ]
        .map(|at| {
            Spawn::of(hero, at)
                .team(Team::new(0))
                .owner(PlayerSlot::new(0))
                .place(&mut game)
        });
        let other = Spawn::of(hero, (3, 0, 3))
            .team(Team::new(1))
            .owner(PlayerSlot::new(1))
            .place(&mut game);
        let still = Spawn::of(still, (0, 0, 0))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let action = OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(goal.0),
                z: Num::int(goal.1),
            },
        };
        let payload = if one_each {
            let orders = walkers.map(|unit| Order::one(unit, action));
            Order::payload(&orders)
        } else {
            order_to(&[walkers.as_slice(), &[other, still]].concat(), action)
        };
        game.step_with(&[(PlayerSlot::new(0), &payload)]);
        assert_eq!(
            walkers.map(|id| game.part::<Destination>(id).get()),
            goals.map(Some),
            "{goal:?}"
        );
        assert_eq!(game.part::<Destination>(other).get(), None);
        let searches = game.resource::<RoutePlanner>().searches();
        assert_eq!(searches, searched, "{goal:?}");
    }
}

/// The payload of `directive` alone, with no select, to the units its player commands.
fn commanded_to(directive: OrdersDirective) -> Vec<u8> {
    let order = Binary::encode(&directive);
    Command::encode(&[Command {
        to: Addressee::Capability(Capability::Orders),
        body: &order,
    }])
}

/// The payload of a select alone, of `selecting` and `units`.
fn select_alone(selecting: Selecting, units: &[StableId]) -> Vec<u8> {
    let select = Binary::encode(&(selecting, units));
    Command::encode(&[Command {
        to: Addressee::Players,
        body: &select,
    }])
}

#[test]
fn a_select_commands_what_its_player_controls_and_an_order_the_units_commanded_at_its_place() {
    // Players 0 and 1, whose entities hold what they command; player 0's heroes at (0, 0) and
    // (2, 0), the second dead, and player 1's at (4, 2), on no wall; heroes walk 1 m a tick
    // (04-capabilities/control.md, A select holds what its player controls).
    let mut game = orders_match();
    Players::spawn(&mut game, 2, 0);
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    let hero = *game.part::<UnitType>(first);
    let dead = Spawn::of(hero, (2, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.insert_parts(dead, Dead);
    let commanded = |game: &Match| -> Vec<StableId> {
        let player = StableId::of_player(PlayerSlot::new(0));
        game.part::<CommandedUnits>(player).get().to_vec()
    };
    let to = |x: i64, z: i64| OrdersDirective::Move {
        to: GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        },
    };
    // No unit, units out of order and a unit twice select nothing, so their orders command none,
    // and each select is a body the players do not decode (02-engine-core.md, A command nothing
    // reads is counted).
    let refused = [UnreadCommand {
        player_slot: PlayerSlot::new(0),
        cause: UnreadCause::Undecodable(Addressee::Players),
    }];
    for units in [vec![], vec![second, first], vec![first, first]] {
        let unread = game.step_with_unread(&[(PlayerSlot::new(0), &order_to(&units, to(0, 5)))]);
        assert_eq!(unread, refused, "{units:?}");
        assert_eq!(game.part::<Destination>(first).get(), None, "{units:?}");
        assert_eq!(commanded(&game), [], "{units:?}");
    }
    // A select of its two, the other player's and an id no unit holds keeps its own two, the
    // dead one among them, as a dead hero still learns and buys.
    let unheld = game.resource_mut::<IdAllocator>().allocate();
    let named = [first, second, dead, unheld];
    assert!(named.is_sorted());
    game.step_with(&[(PlayerSlot::new(0), &order_to(&named, to(0, 5)))]);
    assert_eq!(commanded(&game), [first, dead]);
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 5)))
    );
    assert_eq!(game.part::<Destination>(second).get(), None);

    // In one tick, an order with no select, then a select of a fourth hero and an order: the
    // first goes to the units commanded before the select, the second to the fourth alone, and
    // the tick ends with the fourth commanded (04-capabilities/control.md, An order goes to the
    // units commanded at its place).
    let fourth = Spawn::of(hero, (6, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_with(&[
        (PlayerSlot::new(0), &commanded_to(to(0, 9))),
        (PlayerSlot::new(0), &order_to(&[fourth], to(6, 9))),
    ]);
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, 9)))
    );
    assert_eq!(
        game.part::<Destination>(fourth).get(),
        Some(Vec3::from((6, 0, 9)))
    );
    assert_eq!(commanded(&game), [fourth]);
    // A select that continues one adds its units, and an order then goes to all of them; a
    // select refused leaves them.
    let unread = game.step_with_unread(&[
        (PlayerSlot::new(0), &select_alone(Selecting::More, &[first])),
        (
            PlayerSlot::new(0),
            &select_alone(Selecting::New, &[first, first]),
        ),
        (PlayerSlot::new(0), &commanded_to(OrdersDirective::Stop)),
    ]);
    assert_eq!(unread, refused);
    assert_eq!(commanded(&game), [first, fourth]);
    assert_eq!(game.part::<Destination>(first).get(), None);
    assert_eq!(game.part::<Destination>(fourth).get(), None);
}

#[test]
fn a_group_moves_by_one_select_and_one_order_or_by_a_select_split_past_one_payload() {
    // Player 0's heroes on a grid of 2 m from (0, 0), 50 a row, and one move of them all to
    // (100, 100) (04-capabilities/control.md, A player's orders go to its commanded units).
    let group = |count: i32| {
        let mut game = orders_match();
        let hero = armed(&mut game, fighter_stats(), Some(meter()));
        let units: Vec<StableId> = (0..count)
            .map(|at| {
                let place = (2 * (at % 50), 0, 2 * (at / 50));
                Spawn::of(hero, place)
                    .team(Team::new(0))
                    .owner(PlayerSlot::new(0))
                    .place(&mut game)
            })
            .collect();
        let order = Order {
            units: OrderUnits::new(&units).unwrap(),
            directive: Directive::Orders(OrdersDirective::Move {
                to: GroundPoint {
                    x: Num::int(100),
                    z: Num::int(100),
                },
            }),
        };
        let mut payloads = OrderPayloads::default();
        assert!(order.write_payloads(1024, &mut payloads));
        let lengths: Vec<usize> = payloads.iter().map(<[u8]>::len).collect();
        let inputs: Vec<(PlayerSlot, &[u8])> = payloads
            .iter()
            .map(|payload| (PlayerSlot::new(0), payload))
            .collect();
        game.step_with(&inputs);
        let walking = units
            .iter()
            .filter(|&&unit| game.part::<Destination>(unit).get().is_some())
            .count();
        (units, lengths, walking)
    };
    // 300 heroes take ids 0 to 299: 128 of 1 byte and 172 of 2, 472 bytes, so the select's body,
    // its kind and its count of 2 bytes besides, is 475 bytes, and its command 478 with its
    // addressee and its length of 2 bytes; the move, its variant and two coordinates of 100 m of
    // 5 bytes each, is 11, its command 14; with the count of commands, one payload of 493 bytes,
    // within the LAN terms' 1,024, and every hero walks.
    let (units, lengths, walking) = group(300);
    assert_eq!((units[0].get(), units[299].get()), (0, 299));
    assert_eq!(lengths, [493]);
    assert_eq!(walking, 300);
    // 700 heroes' ids take 128 + 2 × 572 = 1,272 bytes, past one payload: the select splits in
    // two, and every hero walks as the second's order commands them all. A first part of k ids,
    // k past 128, is 128 + 2(k − 128) bytes of ids and 7 besides, 2k − 121, so it holds 572 ids
    // in 1,023 bytes; the last 128 ids' 256 bytes make a body of 259 with the
    // select's kind and its count of 2 bytes, a command of 262, and, with the move's 14 and the
    // count of commands, a payload of 277.
    let (_, lengths, walking) = group(700);
    assert_eq!(lengths, [1023, 277]);
    assert_eq!(walking, 700);
}

/// The point `(x, z)` on the ground plane, in whole meters.
const fn ground(x: i64, z: i64) -> GroundPoint {
    GroundPoint {
        x: Num::int(x),
        z: Num::int(z),
    }
}

/// The payload of each of `directives` in turn, each an order of `units`.
fn orders_of(units: &[StableId], directives: &[OrdersDirective]) -> Vec<u8> {
    let units = OrderUnits::new(units).unwrap();
    let orders: Vec<Order> = directives
        .iter()
        .map(|&directive| Order {
            units: units.clone(),
            directive: Directive::Orders(directive),
        })
        .collect();
    Order::payload(&orders)
}

#[test]
fn a_waypoint_appends_to_a_move_and_any_other_order_drops_the_path() {
    // A hero at the origin, a meter a tick, moves to (3, 0), then in the same tick takes
    // waypoints (3, 3) and (0, 3): it walks the three in turn, 3 m each, losing no tick at a
    // point, as it walks on in the next tick's Think before it walks, and its move ends the tick
    // after it stands at the last (04-capabilities/control.md, A waypoint appends a move).
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let target = armed(&mut game, still_target(100), None);
    let unit = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let path = |game: &Match| game.part::<Waypoints>(unit).path().map(<[Vec3]>::to_vec);
    let walk = [
        OrdersDirective::Move { to: ground(3, 0) },
        OrdersDirective::Waypoint { to: ground(3, 3) },
        OrdersDirective::Waypoint { to: ground(0, 3) },
    ];
    game.step_with(&[(PlayerSlot::new(0), &orders_of(&[unit], &walk))]);
    assert_eq!(
        game.part::<Destination>(unit).get(),
        Some(Vec3::from((3, 0, 0)))
    );
    assert_eq!(
        path(&game),
        Some(vec![Vec3::from((3, 0, 3)), Vec3::from((0, 0, 3))])
    );
    assert_eq!(game.part::<Position>(unit).get(), Vec3::from((1, 0, 0)));
    let mut stood = Vec::new();
    for _ in 0..8 {
        game.steps(1);
        stood.push((
            game.part::<Position>(unit).get(),
            game.part::<Destination>(unit).get(),
        ));
    }
    let at = |x: i32, z: i32| Vec3::from((x, 0, z));
    assert_eq!(
        stood,
        [
            (at(2, 0), Some(at(3, 0))),
            (at(3, 0), None),
            (at(3, 1), Some(at(3, 3))),
            (at(3, 2), Some(at(3, 3))),
            (at(3, 3), None),
            (at(2, 3), Some(at(0, 3))),
            (at(1, 3), Some(at(0, 3))),
            (at(0, 3), None),
        ]
    );
    assert_eq!(path(&game), Some(vec![]));
    game.steps(1);
    assert_eq!(path(&game), None);

    // A waypoint to a unit on no move starts one; an attack drops the path; a waypoint then
    // walks again, the attack dropped; a move starts a path of none, and a stop drops it.
    let enemy = Spawn::of(target, (0, 0, 9))
        .team(Team::new(1))
        .place(&mut game);
    let step = |game: &mut Match, directives: &[OrdersDirective]| {
        game.step_with(&[(PlayerSlot::new(0), &orders_of(&[unit], directives))]);
    };
    step(&mut game, &[OrdersDirective::Waypoint { to: ground(0, 6) }]);
    assert_eq!(path(&game), Some(vec![]));
    assert_eq!(
        game.part::<Destination>(unit).get(),
        Some(Vec3::from((0, 0, 6)))
    );
    step(&mut game, &[OrdersDirective::Waypoint { to: ground(6, 6) }]);
    assert_eq!(path(&game), Some(vec![Vec3::from((6, 0, 6))]));
    step(&mut game, &[OrdersDirective::Attack { target: enemy }]);
    assert_eq!(path(&game), None);
    assert_eq!(
        game.part::<ActionProgress>(unit)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );
    step(&mut game, &[OrdersDirective::Waypoint { to: ground(5, 5) }]);
    assert_eq!(path(&game), Some(vec![]));
    assert_eq!(game.part::<ActionProgress>(unit).attack_target(), None);
    assert_eq!(
        game.part::<Destination>(unit).get(),
        Some(Vec3::from((5, 0, 5)))
    );
    step(&mut game, &[OrdersDirective::Waypoint { to: ground(1, 1) }]);
    step(&mut game, &[OrdersDirective::Move { to: ground(2, 2) }]);
    assert_eq!(path(&game), Some(vec![]));
    step(&mut game, &[OrdersDirective::Stop]);
    assert_eq!(path(&game), None);
}

#[test]
fn a_path_holds_64_points_past_its_move() {
    // A move and 65 waypoints in one tick: the move's path takes 64, the 65th drops with its
    // cause, and so does one in a later tick (04-capabilities/control.md, A path holds 64 points).
    // A second unit, in the waypoints' group alone, starts a move of none with the first, so its
    // path holds the other 64, the 65th's among them: each unit's path counts its own orders.
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let [unit, other] = [0, 4].map(|x| {
        Spawn::of(hero, (x, 0, 0))
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game)
    });
    let order = |units: &[StableId], directive| Order {
        units: OrderUnits::new(units).unwrap(),
        directive: Directive::Orders(directive),
    };
    let mut walk = vec![order(&[unit], OrdersDirective::Move { to: ground(0, 9) })];
    walk.extend((0..65).map(|x| {
        order(
            &[unit, other],
            OrdersDirective::Waypoint { to: ground(x, 2) },
        )
    }));
    game.step_with(&[(PlayerSlot::new(0), &Order::payload(&walk))]);
    let path = game.part::<Waypoints>(unit).path().unwrap().to_vec();
    assert_eq!(path.len(), 64);
    assert_eq!(path[63].z, Num::int(2));
    assert_eq!(game.part::<Waypoints>(other).path().unwrap().len(), 64);
    // The 65th order drops for the first unit, and the second takes it.
    let drops = game.resource::<DroppedOrders<OrderDropCause>>().iter();
    let drops: Vec<_> = drops
        .map(|drop| (drop.unit, drop.cause, drop.untaken))
        .collect();
    assert_eq!(drops, [(Some(unit), OrderDropCause::PathFull, false)]);
    let late = [OrdersDirective::Waypoint { to: ground(9, 9) }];
    game.step_with(&[(PlayerSlot::new(0), &orders_of(&[unit], &late))]);
    assert_eq!(dropped(&game), [(Some(unit), OrderDropCause::PathFull)]);
}

#[test]
fn a_groups_waypoint_keeps_each_units_offset_inside_its_box_too() {
    // Heroes of bodies 1/8 m round at (0, 0) and (2, 0), the box's center (1, 0): a waypoint to
    // (10, 0) starts each one's move to (9, 0) and (11, 0), and one to (1, 0), inside the box,
    // appends (0, 0) and (2, 0), where a move would send both to (1, 0) (04-capabilities/control.md,
    // A group's waypoint keeps each unit's offset). With a `[group_offset]` of 6 radii, each
    // offset of 1 m reaches 0.75 m: the waypoint and a move to (10, 0) alike send them to
    // (9.25, 0) and (10.75, 0) (04-capabilities/navigation.md, A group's offset reaches a few of
    // its unit's radii).
    let order = |radii: Option<u8>, directives: &[OrdersDirective]| {
        let mut game = orders_match();
        if let Some(radii) = radii {
            Orders::load_group_offset(&mut game, radii);
        }
        let hero = armed(&mut game, fighter_stats(), Some(meter()));
        let body = BodyShape::circle(Num::ONE / 8).unwrap();
        Units::give_type(&mut game, hero, BodyForm::new(body, Layer::FIRST));
        let units = [(0, 0, 0), (2, 0, 0)].map(|at| {
            Spawn::of(hero, at)
                .team(Team::new(0))
                .owner(PlayerSlot::new(0))
                .place(&mut game)
        });
        game.step_with(&[(PlayerSlot::new(0), &orders_of(&units, directives))]);
        let goals = units.map(|unit| game.part::<Destination>(unit).get());
        let paths = units.map(|unit| game.part::<Waypoints>(unit).path().map(<[Vec3]>::to_vec));
        (goals, paths)
    };
    let waypoint = OrdersDirective::Waypoint { to: ground(10, 0) };
    let (goals, paths) = order(
        None,
        &[waypoint, OrdersDirective::Waypoint { to: ground(1, 0) }],
    );
    assert_eq!(
        goals,
        [Some(Vec3::from((9, 0, 0))), Some(Vec3::from((11, 0, 0)))]
    );
    assert_eq!(
        paths,
        [
            Some(vec![Vec3::from((0, 0, 0))]),
            Some(vec![Vec3::from((2, 0, 0))])
        ]
    );
    let quarters = |quarters: i64| Some(Vec3::new(Num::ONE / 4 * quarters, Num::ZERO, Num::ZERO));
    let cut = [quarters(37), quarters(43)];
    assert_eq!(order(Some(6), &[waypoint]).0, cut);
    let move_to = OrdersDirective::Move { to: ground(10, 0) };
    assert_eq!(order(Some(6), &[move_to]).0, cut);
    assert_eq!(
        order(None, &[move_to]).0,
        [Some(Vec3::from((9, 0, 0))), Some(Vec3::from((11, 0, 0)))]
    );
}

#[test]
fn a_scatter_steps_each_unit_its_radii_from_the_groups_center() {
    // Three heroes of bodies 1 m round at (0, 0), (2, 0) and (4, 0), and one of no body at (2, 0);
    // the center of the four, (2, 0). With no `[scatter]` the order drops; with 4 radii, the ends
    // step 4 m outward, the middle hero, at the center, 4 m along x, and the bodiless one by
    // nothing, so it stands where it arrived at once (04-capabilities/control.md, Scatter steps
    // each unit away from the group's center).
    let scatter = |radii: Option<u8>| {
        let mut game = orders_match();
        if let Some(radii) = radii {
            Orders::load_scatter(&mut game, radii);
        }
        let hero = armed(&mut game, fighter_stats(), Some(meter()));
        let body = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
        Units::give_type(&mut game, hero, body);
        let bare = armed(&mut game, fighter_stats(), Some(meter()));
        let placed = [
            (hero, (0, 0, 0)),
            (hero, (2, 0, 0)),
            (hero, (4, 0, 0)),
            (bare, (2, 0, 0)),
        ];
        let units = placed.map(|(kind, at)| {
            Spawn::of(kind, at)
                .team(Team::new(0))
                .owner(PlayerSlot::new(0))
                .place(&mut game)
        });
        let payload = orders_of(&units, &[OrdersDirective::Scatter]);
        game.step_with(&[(PlayerSlot::new(0), &payload)]);
        let goals = units.map(|unit| game.part::<Destination>(unit).get());
        (game, goals)
    };
    let (game, goals) = scatter(None);
    assert_eq!(dropped(&game), [(None, OrderDropCause::NoRule)]);
    assert_eq!(goals, [None; 4]);
    let (game, goals) = scatter(Some(4));
    assert_eq!(dropped(&game), []);
    assert_eq!(
        goals,
        [
            Some(Vec3::from((-4, 0, 0))),
            Some(Vec3::from((6, 0, 0))),
            Some(Vec3::from((8, 0, 0))),
            None
        ]
    );
}

#[test]
fn a_formation_moves_by_its_offsets_at_its_slowest_step_until_it_breaks() {
    // Heroes of steps 0.5 and 0.25 m at (0, 0) and (4, 0) make a formation, each 2 m from its
    // center (2, 0); a move to (1, 0), inside their box, sends them to (−1, 0) and (3, 0), both at
    // 0.25 m a tick. A second formation order breaks it, leaving the walk it shaped, and a move
    // then sends both to (1, 0), inside their box, at their own steps (04-capabilities/control.md,
    // A formation keeps its offsets at its slowest pace).
    let mut game = orders_match();
    let quarter = Num::HALF * Num::HALF;
    let fast = armed(&mut game, fighter_stats(), MoveStep::new(Num::HALF));
    let slow = armed(&mut game, fighter_stats(), MoveStep::new(quarter));
    let flier = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "flier",
        &UnitTypeCore::default(),
    );
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let flight =
        FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, flier, flight);
    Units::give_type(&mut game, flier, meter());
    let units = [(fast, (0, 0, 0)), (slow, (4, 0, 0))].map(|(hero, at)| {
        Spawn::of(hero, at)
            .team(Team::new(0))
            .owner(PlayerSlot::new(0))
            .place(&mut game)
    });
    let order = |game: &mut Match, directive| {
        let payload = orders_of(&units, &[directive]);
        game.step_with(&[(PlayerSlot::new(0), &payload)]);
    };
    order(&mut game, OrdersDirective::Formation);
    let places = units.map(|unit| game.part::<Formation>(unit).get().unwrap());
    assert_eq!(places[0].key, places[1].key);
    assert_eq!(
        places.map(|place| place.offset),
        [[Num::int(-2), Num::ZERO], [Num::int(2), Num::ZERO]]
    );
    order(&mut game, OrdersDirective::Move { to: ground(1, 0) });
    assert_eq!(
        units.map(|unit| game.part::<Destination>(unit).get()),
        [Some(Vec3::from((-1, 0, 0))), Some(Vec3::from((3, 0, 0)))]
    );
    let quarters = |game: &Match| {
        units.map(|unit| {
            let at = game.part::<Position>(unit).get();
            assert_eq!(at.z, Num::ZERO);
            at.x.to_bits() / quarter.to_bits()
        })
    };
    assert_eq!(quarters(&game), [-1, 15]);
    game.steps(1);
    assert_eq!(quarters(&game), [-2, 14]);
    order(&mut game, OrdersDirective::Formation);
    assert_eq!(
        units.map(|unit| game.part::<Formation>(unit).get()),
        [None, None]
    );
    assert_eq!(quarters(&game), [-3, 13]);
    order(&mut game, OrdersDirective::Move { to: ground(1, 0) });
    assert_eq!(
        units.map(|unit| game.part::<Destination>(unit).get()),
        [Some(Vec3::from((1, 0, 0))); 2]
    );
    assert_eq!(quarters(&game), [-1, 12]);
    assert_eq!(
        units.map(|unit| *game.part::<WalkPace>(unit)),
        [WalkPace::NONE; 2]
    );

    // With a flier at (2, 6) in it, the formation's center is (2, 2), the flier's offset (0, 4):
    // a move to (1, 0), inside the three's box, sends the heroes by their offsets at the slower's
    // step, and the flier to (1, 0) itself at its own, as a member of none.
    let flier = Spawn::of(flier, (2, 0, 6))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let three = [units[0], units[1], flier];
    let order = |game: &mut Match, directive| {
        let payload = orders_of(&three, &[directive]);
        game.step_with(&[(PlayerSlot::new(0), &payload)]);
    };
    // The center's x is the mean of −0.25, 3 and 2, the heroes' as the order comes, 1.58⅓ rounded
    // down to a bit, so the flier's offset is 2 less it.
    let sum: i64 = three
        .iter()
        .map(|&unit| game.part::<Position>(unit).get().x.to_bits())
        .sum();
    assert_eq!(sum, (Num::int(19) / 4).to_bits());
    order(&mut game, OrdersDirective::Formation);
    let offset = |game: &Match, unit| game.part::<Formation>(unit).get().unwrap().offset;
    let center = Num::from_bits(sum.div_euclid(3));
    assert_eq!(offset(&game, flier), [Num::int(2) - center, Num::int(4)]);
    order(&mut game, OrdersDirective::Move { to: ground(1, 0) });
    let goal = |unit| game.part::<Destination>(unit).get().unwrap();
    assert_eq!([goal(flier).x, goal(flier).z], [Num::ONE, Num::ZERO]);
    assert_eq!(*game.part::<WalkPace>(flier), WalkPace::NONE);
    for unit in units {
        let [x, z] = offset(&game, unit);
        assert_eq!([goal(unit).x, goal(unit).z], [Num::ONE + x, z]);
        let pace = game.part::<WalkPace>(unit).get().unwrap();
        assert_eq!(pace.step.get(), quarter);
    }
}
