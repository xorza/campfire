//! The orders of `orders` to a group, and the selects that command it.

use campfire_math::Distance;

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
    // (04-capabilities/navigation.md, A route in sight is a line).
    let half = |x: i64, z: i64| Vec3::new(Num::HALF * x, Num::ZERO, Num::HALF * z);
    let away = [half(37, 16), half(43, 24), half(39, 18)];
    for (goal, goals, one_each, searched) in [
        ((20, 10), away, false, 1),
        ((3, 4), [Vec3::from((3, 0, 4)); 3], false, 0),
        ((20, 10), [Vec3::from((20, 0, 10)); 3], true, 3),
    ] {
        let mut game = orders_match();
        let bounds = Bounds::new([Num::int(-30); 2], [Num::int(30); 2]).unwrap();
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::ZERO).unwrap(),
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
