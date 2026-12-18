use campfire_geometry::{BodyBox, Bounds, Radius, Shape};
use campfire_math::{SplitMix64, Vec3};
use campfire_units::{Layer, Surfaces};

use super::*;

/// The 10 × 10 grid of 1 m cells over (0, 0) to (10, 10).
fn grid() -> Grid {
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(10); 2]).unwrap();
    Grid::new(Num::ONE, bounds).unwrap()
}

/// Rooms one cell wide below a diameter of 1 m, then each width from two at each whole meter.
fn cells() -> RoomRule {
    RoomRule::Cells(CellWidths::new((1..=4).map(Num::int).collect()).unwrap())
}

/// The room of a walker of `radius` meters by `rule`.
fn room(rule: &RoomRule, radius: Num) -> KindRoom {
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(radius).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    KindRoom::new(grid(), rule, walker)
}

fn runs(room: &KindRoom, body: Placed) -> Vec<usize> {
    let mut cells = Vec::new();
    room.body_runs(body, |run| cells.extend(run));
    cells
}

#[test]
fn a_room_of_whole_cells_stands_on_centers_or_corners_and_reaches_half_its_width() {
    // Diameters 1 to 2 m are two cells, centered on corners: the lattice moves half a meter back.
    let two = room(&cells(), Num::HALF + Num::QUARTER);
    assert_eq!(two.lattice().center(0, Num::ZERO), Vec3::ZERO);
    assert_eq!(two.reach(), Distance::new(Num::ONE).unwrap());
    // A diameter of 2.5 m is three cells, on centers; one of 3 m four, on corners.
    let three = room(&cells(), Num::int(1) + Num::QUARTER);
    assert_eq!(
        three.lattice().center(0, Num::ZERO),
        Vec3::from((Num::HALF, 0, Num::HALF))
    );
    assert_eq!(
        three.reach(),
        Distance::new(Num::int(1) + Num::HALF).unwrap()
    );
    assert_eq!(
        room(&cells(), Num::int(1) + Num::HALF).lattice(),
        &grid().corners()
    );
    // Two cells reach 3 past a body's bound, three 4; a radius its own.
    assert_eq!(two.margin(), Num::int(3));
    assert_eq!(three.margin(), Num::int(4));
    let radius = room(&RoomRule::Radius, Num::int(1) + Num::QUARTER);
    assert_eq!(radius.lattice(), &grid());
    assert_eq!(radius.margin(), Num::int(1) + Num::QUARTER);
}

#[test]
fn a_body_blocks_the_points_whose_rooms_hold_a_cell_it_covers() {
    // A box filling cell (5, 5) blocks, for a room of three cells, the points of columns and rows
    // 4 to 6; for one of two, on corners, the corners of columns and rows 5 and 6, each of whose
    // rooms holds the cell; for one of one, the cell alone.
    let boxed = BodyBox::new([Num::ONE; 2], Num::ZERO).unwrap();
    let body = Placed::new(
        Vec3::from((Num::int(5) + Num::HALF, 0, Num::int(5) + Num::HALF)),
        Shape::Box(boxed),
    );
    let square = |low: usize, high: usize| -> Vec<usize> {
        (low..=high)
            .flat_map(|row| (low..=high).map(move |column| row * 10 + column))
            .collect()
    };
    assert_eq!(
        runs(&room(&cells(), Num::int(1) + Num::QUARTER), body),
        square(4, 6)
    );
    assert_eq!(
        runs(&room(&cells(), Num::HALF + Num::QUARTER), body),
        square(5, 6)
    );
    assert_eq!(runs(&room(&cells(), Num::QUARTER), body), [55]);
}

#[test]
fn the_points_a_body_blocks_are_those_a_brute_test_of_its_cells_finds() {
    // Boxes at any angle and circles, at any place, by the grid's edges too, for each width: a
    // point is blocked when a cell of its room is one the body covers.
    let mut words = SplitMix64::new(0x0C11);
    let mut draw =
        |low: i64, span: i64| low + i64::try_from(words.next_u64() % span.cast_unsigned()).unwrap();
    let one = Num::ONE.to_bits();
    let mut blocked = 0;
    for round in 0..200 {
        let shape = if round % 2 == 0 {
            let size = [draw(one / 8, 4 * one), draw(one / 8, 4 * one)].map(Num::from_bits);
            Shape::Box(BodyBox::new(size, Num::from_bits(draw(0, 360 * one))).unwrap())
        } else {
            Shape::Circle(Radius::new(Num::from_bits(draw(one / 8, 2 * one))).unwrap())
        };
        let at = Vec3::from((
            Num::from_bits(draw(-one, 12 * one)),
            0,
            Num::from_bits(draw(-one, 12 * one)),
        ));
        let body = Placed::new(at, shape);
        let mut covered = [false; 100];
        grid().body_covers(body, |run| run.for_each(|cell| covered[cell] = true));
        for width in 1_i64..=5 {
            let rule = cells();
            let radius = Num::from_bits(width * one / 2 - 1);
            let room = room(&rule, radius);
            let (below, above) = (width / 2, (width - 1) / 2);
            let expected: Vec<usize> = (0..100)
                .filter(|&point| {
                    let [column, row] =
                        [point % 10, point / 10].map(|at| i64::try_from(at).unwrap());
                    (row - below..=row + above).any(|z| {
                        (column - below..=column + above).any(|x| {
                            (0..10).contains(&x)
                                && (0..10).contains(&z)
                                && covered[usize::try_from(z * 10 + x).unwrap()]
                        })
                    })
                })
                .collect();
            assert_eq!(
                runs(&room, body),
                expected,
                "{shape:?} at {at:?}, {width} cells"
            );
            blocked += expected.len();
        }
    }
    assert!(blocked > 1000, "{blocked}");
}

#[test]
fn the_walls_block_the_points_whose_rooms_hold_a_blocked_cell_or_leave_the_grid() {
    // The cell (2, 7) is blocked.
    let mut blocked = vec![0_u64; 2];
    blocked[72 / 64] |= 1 << (72 % 64);
    let walled = |room: KindRoom, blocked: Option<&[u64]>| {
        let mut cells = vec![0_u64; 2];
        room.walls(blocked, &mut cells);
        (0..100)
            .filter(|&point| cells[point / 64] & (1 << (point % 64)) != 0)
            .collect::<Vec<usize>>()
    };
    // Three cells: the grid's edge ring, and columns 1 to 3 of rows 6 to 8.
    let edge = |point: usize| {
        [point % 10, point / 10]
            .iter()
            .any(|&at| at == 0 || at == 9)
    };
    let near = |point: usize| (1..=3).contains(&(point % 10)) && (6..=8).contains(&(point / 10));
    let three = room(&cells(), Num::int(1) + Num::QUARTER);
    let expected: Vec<usize> = (0..100)
        .filter(|&point| edge(point) || near(point))
        .collect();
    assert_eq!(walled(three, Some(&blocked)), expected);
    // Two cells, on corners: column and row 0, whose rooms hold a cell before the grid, and the
    // corners of columns 2 and 3 and rows 7 and 8.
    let two = room(&cells(), Num::HALF + Num::QUARTER);
    let low = |point: usize| point.is_multiple_of(10) || point / 10 == 0;
    let corner = |point: usize| (2..=3).contains(&(point % 10)) && (7..=8).contains(&(point / 10));
    let expected: Vec<usize> = (0..100)
        .filter(|&point| low(point) || corner(point))
        .collect();
    assert_eq!(walled(two, Some(&blocked)), expected);
    // With no wall, the edges alone; a room of one cell, the blocked cell alone, and no edge.
    let edges: Vec<usize> = (0..100).filter(|&point| low(point)).collect();
    assert_eq!(walled(two, None), edges);
    assert_eq!(walled(room(&cells(), Num::QUARTER), Some(&blocked)), [72]);
    assert!(walled(room(&RoomRule::Radius, Num::ONE), None).is_empty());
}
