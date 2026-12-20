use campfire_units::internals::Spawn;
use campfire_units::{DashTo, Deck, ForcedMove, ForcedStep, Spawner};

use super::*;
use crate::ONE;

const HALF: Num = Num::HALF;
const QUARTER: Num = Num::QUARTER;

/// A box form of `width` by `height` meters.
fn boxed(width: i64, height: i64) -> BodyForm {
    BodyForm::new(
        BodyShape::box_sized([Num::int(width), Num::int(height)]).unwrap(),
        Layer::FIRST,
    )
}

/// The point `(x, z)` in quarters of a meter, on the ground.
fn quarters(x: i64, z: i64) -> Vec3 {
    let quarter = |value: i64| Num::from_bits(value * ONE / 4);
    Vec3::new(quarter(x), Num::ZERO, quarter(z))
}

/// Whether the circle of `radius` at `position` comes into `body`, a box at `center`, by more than
/// two bits, as a push of collision rounds.
fn is_sunk(position: Vec3, radius: Num, center: Vec3, body: &Body) -> bool {
    let Shape::Box(boxed) = body.shape() else {
        panic!("a box");
    };
    boxed.closer(center, position, radius - Num::from_bits(2))
}

#[test]
fn a_walker_routes_round_a_box_and_never_stands_inside_it() {
    // Half-meter cells over ±8 m; a box of 4 by 1 m turned 30° at the origin, across the way of
    // a walker of 0.5 m from (-6, 0) to (6, 0), a quarter meter a tick. It goes round, never
    // inside the box, its center at least 0.5 m off it every tick, and arrives.
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, HALF, [-8, -8], [8, 8], [ground(HALF)]);
    let turn = Num::int(30);
    let body = boxed(4, 1).at(turn);
    Navigation::walker_at(&mut game, (0, 0, 0))
        .angle(turn)
        .body(boxed(4, 1))
        .place(&mut game);
    let walker = Navigation::walker_at(&mut game, (-6, 0, 0))
        .circle(HALF)
        .walks(QUARTER, Some(Vec3::from((6, 0, 0))))
        .place(&mut game);
    let mut widest = Num::ZERO;
    for _ in 0..200 {
        game.step();
        let position = game.part::<Position>(walker).get();
        assert!(
            !is_sunk(position, HALF, Vec3::from((0, 0, 0)), &body),
            "{position:?}"
        );
        widest = widest.max(position.z.max(-position.z));
    }
    assert_eq!(game.part::<Position>(walker).get(), Vec3::from((6, 0, 0)));
    // The box's half sides of 2 and 0.5 m, turned 30°, reach 2 · sin 30° + 0.5 · cos 30° =
    // 1.433 m off the line along z, so the walker's center keeps 1.933 m off it as it passes;
    // the route goes through the centers of the half-meter cells, the first clear one 2.25 m off
    // the line, which the walker turns back from before it reaches it.
    let clear = Num::int(1) + Num::int(1) / Num::int(2) * Num::from_bits(14_529_495) + HALF;
    assert!(widest >= clear, "{widest:?}");
    assert!(widest <= Num::int(9) / Num::int(4), "{widest:?}");
}

#[test]
fn a_walker_routes_round_a_box_wider_than_a_map_and_collides_with_it() {
    // A box of 1,117 by 100 m at the origin, a Zero Hour bridge's size, across the way of a
    // walker of 0.5 m from (540, −56) to (540, 56), a meter a tick, over meter cells from −600 to
    // 600 along x and −80 to 80 along z. It goes round the box's end at x = 558.5, never inside
    // it, and arrives.
    let mut game = walk_match();
    Navigation::load_open_pathing(
        &mut game,
        Num::ONE,
        [-600, -80],
        [600, 80],
        vec![ground(HALF)],
    );
    let bridge = boxed(1117, 100);
    Navigation::walker_at(&mut game, (0, 0, 0))
        .body(bridge)
        .place(&mut game);
    let bridge = bridge.at(Num::ZERO);
    let walker = Navigation::walker_at(&mut game, (540, 0, -56))
        .circle(HALF)
        .walks(Num::ONE, Some(Vec3::from((540, 0, 56))))
        .place(&mut game);
    let mut farthest = Num::ZERO;
    for _ in 0..200 {
        game.step();
        let position = game.part::<Position>(walker).get();
        assert!(
            !is_sunk(position, HALF, Vec3::from((0, 0, 0)), &bridge),
            "{position:?}"
        );
        farthest = farthest.max(position.x);
    }
    assert_eq!(
        game.part::<Position>(walker).get(),
        Vec3::from((540, 0, 56))
    );
    // The box's end lies at x = 558.5 and the walker's radius is 0.5 m, so its center keeps to
    // x ≥ 559 round it, and the route runs through the centers of meter cells: the first clear one
    // spans x from 559 to 560, its center at 559.5.
    assert_eq!(farthest, Num::int(1119) / Num::int(2));
    // A walker of 1 m that stands half a meter into its long edge at z = 50, far from its ends:
    // the Collide stage moves it out to touch, to z = 51, and a bit past, the push's slack.
    let pushed = Navigation::walker_at(&mut game, quarters(-1600, 198))
        .circle(Num::ONE)
        .walks(QUARTER, None)
        .place(&mut game);
    game.step();
    assert_eq!(
        game.part::<Position>(pushed).get(),
        past((-400, 0, 51), [0, 1])
    );
}

#[test]
fn collision_pushes_a_walker_out_of_a_box_to_touch_it() {
    // A box of 4 by 2 m at the origin, square to the axes, and a walker of 1 m that stands half a
    // meter into its edge at x = 2: the Collide stage moves it out to touch, to x = 3, and a bit
    // past, the push's slack, and leaves the box where it stands.
    let mut game = walk_match();
    let building = Navigation::walker_at(&mut game, (0, 0, 0))
        .body(boxed(4, 2))
        .place(&mut game);
    let walker = Navigation::walker_at(&mut game, quarters(10, 0))
        .circle(Num::ONE)
        .walks(QUARTER, None)
        .place(&mut game);
    // A walker of a quarter meter inside the box at x = −1, as a worker docked in it, passes
    // through it and stands (04-capabilities/navigation.md, A worker inside its dock passes through it).
    let inside = Navigation::walker_at(&mut game, (-1, 0, 0))
        .circle(QUARTER)
        .walks(QUARTER, None)
        .place(&mut game);
    Leaving::enter(&mut game.part_mut::<Leaving>(inside), building);
    game.step();
    assert_eq!(game.part::<Position>(walker).get(), past((3, 0, 0), [1, 0]));
    assert_eq!(game.part::<Position>(building).get(), Vec3::from((0, 0, 0)));
    assert_eq!(game.part::<Position>(inside).get(), Vec3::from((-1, 0, 0)));
    assert_eq!(game.part::<Leaving>(inside).container(), Some(building));
    // Walked out a quarter meter a tick to x = −3, it overlaps the box until its centre passes
    // x = −2.25, after 5 ticks, and is no longer inside it from then.
    *game.part_mut::<Destination>(inside) = Destination::to(Some(Vec3::from((-3, 0, 0))));
    game.steps(4);
    assert_eq!(game.part::<Leaving>(inside).container(), Some(building));
    game.step();
    assert_eq!(game.part::<Position>(inside).get(), quarters(-9, 0));
    assert_eq!(game.part::<Leaving>(inside).container(), None);
}

#[test]
fn a_walker_wedged_between_boxes_stands_clear_and_one_in_a_narrow_gap_walks_out() {
    // Half-meter cells over ±12 m, for walkers of 1 m. Boxes of 4 by 2 m at the origin and at
    // (5, 0) leave a gap of 1 m, x 2 to 3, and a walker of 1 m at (2.5, 0) overlaps both: the
    // first box's contact pushes it out to x = 3, the second's back to x = 2, less the push's
    // slack, so it stands at the cell nearest there whose center keeps 1 m off both boxes. The
    // rows within 1 m of z ±1 are blocked, so the nearest open centers lie at z ±2.25, x 1.75 a
    // quarter meter less the slack off, x 2.25 a quarter meter and the slack: in the lower row,
    // (1.75, −2.25).
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, HALF, [-12, -12], [12, 12], [ground(Num::ONE)]);
    for x in [0, 5] {
        Navigation::walker_at(&mut game, (x, 0, 0))
            .body(boxed(4, 2))
            .place(&mut game);
    }
    game.step();
    let wedged = Navigation::walker_at(&mut game, quarters(10, 0))
        .circle(Num::ONE)
        .walks(QUARTER, None)
        .place(&mut game);
    game.step();
    assert_eq!(game.part::<Position>(wedged).get(), quarters(7, -9));

    // Boxes of 4 by 10 m at (0, 0) and (6, 0) leave a corridor 2 m wide, x 2 to 4, from z −5 to
    // 5, where every cell's center comes closer than 1 m to a box. A walker of 1 m at (3, 0)
    // touches both and overlaps neither: its route to (3, 10) leaves from the open cell nearest
    // it, out of the corridor's end, and it arrives.
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, HALF, [-12, -12], [12, 12], [ground(Num::ONE)]);
    for x in [0, 6] {
        Navigation::walker_at(&mut game, (x, 0, 0))
            .body(boxed(4, 10))
            .place(&mut game);
    }
    game.step();
    let goal = Vec3::from((3, 0, 10));
    let walker = Navigation::walker_at(&mut game, (3, 0, 0))
        .circle(Num::ONE)
        .walks(HALF, Some(goal))
        .place(&mut game);
    let arrived = (0..80).find(|_| {
        game.step();
        game.part::<Position>(walker).get() == goal
    });
    assert!(
        arrived.is_some(),
        "{:?}",
        game.part::<Position>(walker).get()
    );
}

#[test]
fn a_box_that_spawns_over_a_walker_moves_it_to_the_nearest_open_cell() {
    // Half-meter cells over ±4 m and a walker of 0.25 m at (0.25, 0.25), as a box of 2 by 2 m
    // spawns at the origin. The cells whose centers come closer than 0.25 m to the box are
    // blocked to it: the nearest open centers are (1.25, 0.25) and (0.25, 1.25), each 1 m off,
    // and the first, in the lower row, is the lower cell. It goes there as the box spawns, not by
    // collision.
    let mut game = walk_match();
    Navigation::load_open_pathing(&mut game, HALF, [-4, -4], [4, 4], [ground(QUARTER)]);
    let walker = Navigation::walker_at(&mut game, quarters(1, 1))
        .circle(QUARTER)
        .walks(QUARTER, None)
        .place(&mut game);
    game.step();
    Navigation::walker_at(&mut game, (0, 0, 0))
        .body(boxed(2, 2))
        .place(&mut game);
    assert_eq!(game.part::<Position>(walker).get(), quarters(5, 1));
    // Two boxes of 2 by 2 m placed in one batch, as a map places its units, at (0.5, 0) and
    // (−0.5, 0), over a walker at the origin: both stand before the walker moves, so it goes to a
    // cell clear of both, which cover x from −1.5 to 1.5 and z from −1 to 1. The nearest open
    // centers are (±0.25, ±1.25), and the first, in the lower row, is the lower cell; one box
    // alone would leave it at x = ∓0.75, inside the other.
    let mut placed = walk_match();
    Navigation::load_open_pathing(&mut placed, HALF, [-4, -4], [4, 4], [ground(QUARTER)]);
    let walker = Navigation::walker_at(&mut placed, (0, 0, 0))
        .circle(QUARTER)
        .walks(QUARTER, None)
        .place(&mut placed);
    placed.step();
    let unit_type = Navigation::walker_type(&mut placed);
    let body = boxed(2, 2).at(Num::ZERO);
    let boxes = Spawner::spawn_all(&mut placed, |batch| {
        [quarters(2, 0), quarters(-2, 0)]
            .map(|at| Spawn::of(unit_type, at).parts(body).place_in(batch))
    });
    assert_eq!(placed.part::<Position>(walker).get(), quarters(-1, -5));
    for id in boxes {
        let center = placed.part::<Position>(id).get();
        assert!(!is_sunk(quarters(-1, -5), QUARTER, center, &body));
    }
    // With no pathing grid, the box pushes it out through its nearest edge, x = 1, to touch, and
    // a bit past.
    let mut bare = walk_match();
    let walker = Navigation::walker_at(&mut bare, quarters(1, 0))
        .circle(QUARTER)
        .walks(QUARTER, None)
        .place(&mut bare);
    Navigation::walker_at(&mut bare, (0, 0, 0))
        .body(boxed(2, 2))
        .place(&mut bare);
    let touching = quarters(5, 0);
    let past_it = Vec3::new(touching.x + Num::EPSILON, touching.y, touching.z);
    assert_eq!(bare.part::<Position>(walker).get(), past_it);
}

#[test]
fn a_dash_at_a_box_ends_touching_it() {
    // A walker of 0.5 m dashes a meter a tick at a box of 2 by 2 m at the origin from (-5, 0):
    // at its nearest point, (-1, 0), each tick, through -4, -3 and -2, to -1.5, where the
    // bodies touch, in tick 3, and the dash ends.
    let mut game = walk_match();
    let building = Navigation::walker_at(&mut game, (0, 0, 0))
        .body(boxed(2, 2))
        .place(&mut game);
    let dasher = Navigation::walker_at(&mut game, (-5, 0, 0))
        .circle(HALF)
        .walks(QUARTER, None)
        .place(&mut game);
    game.insert_parts(
        dasher,
        ForcedMove::Dash {
            to: DashTo::Unit(building),
            step: ForcedStep::new(Num::ONE).unwrap(),
        },
    );
    let mut path = Vec::new();
    for _ in 0..4 {
        game.step();
        path.push(game.part::<Position>(dasher).get());
    }
    assert_eq!(
        path,
        [
            Vec3::from((-4, 0, 0)),
            Vec3::from((-3, 0, 0)),
            Vec3::from((-2, 0, 0)),
            quarters(-6, 0)
        ]
    );
    assert!(game.try_part::<ForcedMove>(dasher).is_none());
}

/// `at`, in meters, moved by `bits` along x and z.
fn past(at: (i16, i16, i16), bits: [i64; 2]) -> Vec3 {
    Vec3::from(at) + Vec3::new(Num::from_bits(bits[0]), Num::ZERO, Num::from_bits(bits[1]))
}

#[test]
fn a_walker_of_whole_cells_passes_a_gap_its_room_fits_whatever_its_body() {
    // 10 m cells over ±100 m, rooms of Zero Hour's widths: two 40 m boxes, each 4 cells square,
    // leave a gap of 2 cells from x = −10 to 10, across the way of walkers from (0, −60) to
    // (0, 60), 2 m a tick. One of 13 m is 26 m wide, two cells by its room: it stands on the
    // cells' corners and walks the gap's middle line, 10 m from each box, by its room's reach,
    // though its body overlaps both by 3 m. One of 14 m is three cells, which the gap shuts: it
    // goes round a box's end, its center at least 15 m past it at x = ±65. By its radius, the
    // 13 m walker needs 26 m and goes round too.
    let widths = [Num::from_bits(167_772_176), Num::int(27), Num::int(37)];
    let cells = RoomRule::Cells(CellWidths::new(widths.to_vec()).unwrap());
    let walk = |rule: RoomRule, radius: i64| {
        let mut game = walk_match();
        let bounds = Bounds::new([Num::int(-100); 2], [Num::int(100); 2]).unwrap();
        let grid = Grid::new(Num::int(10), bounds).unwrap();
        let kinds = WalkerKinds::from([ground(Num::int(13)), ground(Num::int(14))]).ruled(rule);
        Navigation::load_pathing(&mut game, grid, kinds);
        for x in [-30, 30] {
            Navigation::walker_at(&mut game, (x, 0, 0))
                .body(boxed(40, 40))
                .place(&mut game);
        }
        let walker = Navigation::walker_at(&mut game, (0, 0, -60))
            .circle(Num::int(radius))
            .walks(Num::int(2), Some(Vec3::from((0, 0, 60))))
            .place(&mut game);
        let mut widest = Num::ZERO;
        for _ in 0..300 {
            game.step();
            let x = game.part::<Position>(walker).get().x;
            widest = widest.max(x.max(-x));
        }
        assert_eq!(
            game.part::<Position>(walker).get(),
            Vec3::from((0, 0, 60)),
            "{radius} m"
        );
        widest
    };
    assert_eq!(walk(cells.clone(), 13), Num::ZERO);
    assert!(walk(cells, 14) >= Num::int(65));
    assert!(walk(RoomRule::Radius, 13) >= Num::int(63));
}

#[test]
fn a_walker_of_whole_cells_walks_into_a_box_through_the_cells_it_alone_blocks() {
    // 10 m cells over ±100 m, rooms of Zero Hour's widths, a box of 44 m square at the origin and
    // a post of 2 m at (0, −50), across the way of a walker of 13 m, two cells wide, from (0, −80)
    // to (0, −22) on the box's edge, 2 m a tick. Its room stands on the cells' corners, each
    // room's two cells along z reaching 10 m each way, so the box blocks the corners at z = −20
    // and −30, and a walk to the point ends short on (0, −40), the corner nearest it that it
    // reaches; a walk into the box passes the cells the box alone blocks, and the box, and ends
    // on the point, which collision then parts from the box, the walk over, to its room's reach
    // of 10 m and a bit past, at −32, as a box's push rounds away from it.
    let widths = [Num::from_bits(167_772_176), Num::int(27), Num::int(37)];
    let cells = RoomRule::Cells(CellWidths::new(widths.to_vec()).unwrap());
    let walk = |into: bool| {
        let mut game = walk_match();
        let bounds = Bounds::new([Num::int(-100); 2], [Num::int(100); 2]).unwrap();
        let grid = Grid::new(Num::int(10), bounds).unwrap();
        let kinds = WalkerKinds::from([ground(Num::int(13))]).ruled(cells.clone());
        Navigation::load_pathing(&mut game, grid, kinds);
        let target = Navigation::walker_at(&mut game, (0, 0, 0))
            .body(boxed(44, 44))
            .place(&mut game);
        Navigation::walker_at(&mut game, (0, 0, -50))
            .body(boxed(2, 2))
            .place(&mut game);
        let walker = Navigation::walker_at(&mut game, (0, 0, -80))
            .circle(Num::int(13))
            .walks(Num::int(2), None)
            .place(&mut game);
        let goal = Vec3::from((0, 0, -22));
        *game.part_mut::<Destination>(walker) = if into {
            Destination::to_unit(target, goal)
        } else {
            Destination::to(Some(goal))
        };
        game.step();
        let reached = game.part::<Route>(walker).is_reached();
        game.steps(200);
        assert_eq!(game.part::<Destination>(walker).get(), None, "{into}");
        let end = if into {
            Num::int(-32) - Num::EPSILON
        } else {
            Num::int(-40)
        };
        assert_eq!(game.part::<Position>(walker).get().z, end);
        reached
    };
    assert!(!walk(false));
    assert!(walk(true));
}

/// A match of 10 m cells over ±150 by ±100 m, rooms of Zero Hour's widths, a deck from (−50, 0) to
/// (50, 0), 150 m wide and 2 m high, and the ground walled from x = −70 to 70. A walker of 14 m is
/// 28 m wide, three cells, so its room reaches 15 m and its corridor 15 + 20 m past each end, to
/// the centers at x = ±85, the only ones past the walls its room keeps off; the corridor of its
/// body would end at ±84.
fn deck_match() -> Match {
    let widths = [Num::from_bits(167_772_176), Num::int(27), Num::int(37)];
    let cells = RoomRule::Cells(CellWidths::new(widths.to_vec()).unwrap());
    let at = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let mut game = walk_match();
    game.insert_resource(DeckBook {
        layer: Some(DeckLayer {
            layer: AIR,
            over: Layer::FIRST,
            clearance: Num::ONE,
            decks: vec![Deck::new(at(-50, 0), at(50, 0), Num::int(150), [Num::int(2); 2]).unwrap()],
        }),
    });
    let chasm = Wall {
        layer: Layer::FIRST,
        surface: None,
        area: Polygon::new([at(-70, -100), at(70, -100), at(70, 100), at(-70, 100)]).unwrap(),
    };
    Navigation::load_walls(&mut game, &[chasm]);
    let bounds = Bounds::new(at(-150, -100), at(150, 100)).unwrap();
    let grid = Grid::new(Num::int(10), bounds).unwrap();
    let kinds = WalkerKinds::from([ground(Num::int(14))]).ruled(cells);
    Navigation::load_pathing(&mut game, grid, kinds);
    game
}

#[test]
fn a_walker_of_whole_cells_crosses_a_deck_its_room_reaches_past_its_body_to_enter() {
    // From (−100, 0) to (100, 0), 2 m a tick, it walks the deck over the walls at its height, and
    // the ground past them.
    let mut game = deck_match();
    let walker = Navigation::walker_at(&mut game, (-100, 0, 0))
        .circle(Num::int(14))
        .walks(Num::int(2), Some(Vec3::from((100, 0, 0))))
        .place(&mut game);
    let mut crossed = 0;
    for _ in 0..200 {
        game.step();
        let stands = game.part::<Position>(walker).get();
        let layer = game.part::<Body>(walker).layer();
        if stands.x.max(-stands.x) < Num::int(70) {
            assert_eq!((layer, stands.y), (AIR, Num::int(2)), "{stands:?}");
            crossed += 1;
        }
    }
    assert!(crossed > 0);
    assert_eq!(game.part::<Position>(walker).get(), Vec3::from((100, 0, 0)));
    assert_eq!(game.part::<Body>(walker).layer(), Layer::FIRST);
}

#[test]
fn a_walker_on_a_decks_end_and_one_on_the_ground_there_keep_apart() {
    // Two cross the deck one behind the other, from (−100, 5) and (−140, 5) to (130, 5) and
    // (90, 5), the one ahead a quarter meter a tick, the one behind 2 m: it comes up to the first
    // as that one stands on the deck's layer past its end and it on the ground, and follows it,
    // their centers the two radii, 28 m, apart all the way.
    let mut game = deck_match();
    let mut walker = |x: i16, step| {
        Navigation::walker_at(&mut game, (x, 0, 5))
            .circle(Num::int(14))
            .walks(step, Some(Vec3::from((x + 230, 0, 5))))
            .place(&mut game)
    };
    let ahead = walker(-100, QUARTER);
    let behind = walker(-140, Num::int(2));
    let mut across_layers = 0;
    for _ in 0..1000 {
        game.step();
        let [one, other] = [ahead, behind].map(|unit| game.part::<Position>(unit).get());
        let off = one.ground_offset(other).length();
        assert!(off >= Num::int(28), "{one:?} {other:?}");
        let [one, other] = [ahead, behind].map(|unit| game.part::<Body>(unit).layer());
        across_layers += usize::from(off == Num::int(28) && one != other);
    }
    assert!(across_layers > 0);
    let at = game.part::<Position>(ahead).get();
    assert_eq!(at, Vec3::from((130, 0, 5)));
    assert_eq!(game.part::<Position>(behind).get(), Vec3::from((90, 0, 5)));
}

#[test]
fn a_raised_body_leaves_its_ground_free() {
    // A box across the whole map from x = −2 to 2, over the ground by the deck layer's clearance,
    // 1 m, and just under it. From (−100, 75), 2 m a tick, a walker of 14 m passes under the first
    // and stands at (100, 75) after 100 ticks; the second closes the ground, whose nearest cell
    // its room of 15 m keeps is centered at x = −25, 23 m off the box.
    let ends = [Num::ONE, Num::ONE - Num::EPSILON].map(|height| {
        let mut game = walk_match();
        game.insert_resource(DeckBook {
            layer: Some(DeckLayer {
                layer: AIR,
                over: Layer::FIRST,
                clearance: Num::ONE,
                decks: Vec::new(),
            }),
        });
        let bounds = Bounds::new([Num::int(-150); 2], [Num::int(150); 2]).unwrap();
        let grid = Grid::new(Num::int(10), bounds).unwrap();
        let kinds = WalkerKinds::from([ground(Num::int(14))]);
        Navigation::load_pathing(&mut game, grid, kinds);
        let over = Vec3::new(Num::ZERO, height, Num::ZERO);
        Navigation::walker_at(&mut game, over)
            .body(boxed(4, 300))
            .place(&mut game);
        let walker = Navigation::walker_at(&mut game, (-100, 0, 75))
            .circle(Num::int(14))
            .walks(Num::int(2), Some(Vec3::from((100, 0, 75))))
            .place(&mut game);
        game.steps(100);
        game.part::<Position>(walker).get()
    });
    assert_eq!(ends[0], Vec3::from((100, 0, 75)));
    assert_eq!(ends[1], Vec3::from((-25, 0, 75)));
}
