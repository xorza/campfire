use std::cell::Cell;

use campfire_geometry::{GridOrder, GridReach, GridSearch};
use campfire_math::{Num, Vec3};

use crate::search_flood::SearchFlood;

fn search(steps: u32) -> GridSearch {
    GridSearch {
        position: Vec3::ZERO,
        reach: GridReach::new(Num::ONE, steps).unwrap(),
    }
}

fn point(x: i64, z: i64) -> Vec3 {
    Vec3::new(Num::int(x), Num::ZERO, Num::int(z))
}

/// Whether `at` lies on the ring of the square of `side` meters round the origin.
fn on_ring(at: Vec3, side: i64) -> bool {
    let [x, z] = [at.x, at.z].map(|axis| axis.to_int().unwrap().abs());
    x.max(z) == side
}

#[test]
fn a_flood_reaches_the_rooms_that_connect_to_the_searchs_edge() {
    // A search of 3 steps of a meter round the origin; room everywhere but a ring of the
    // square of 2 m, which encloses the 9 points within 1 m: those do not connect, as no step
    // along the axes leaves them, and the nearest that does lies 3 m off, along +x
    // (04-capabilities/navigation.md, A room near a point connects).
    let grid = search(3);
    let room = |at: Vec3| !on_ring(at, 2);
    let mut flood = SearchFlood::default();
    flood.begin(grid);
    let enclosed = [point(0, 0), point(1, -1), point(2, 0)];
    assert_eq!(
        enclosed.map(|at| flood.connects(grid, at, room)),
        [false; 3]
    );
    let reached = [point(3, 0), point(0, -3)];
    assert_eq!(reached.map(|at| flood.connects(grid, at, room)), [true; 2]);
    // A point past the search connects to nothing of it.
    assert!(!flood.connects(grid, point(3, 1), room));
    // The points within the ring have room, and those of the ring none.
    assert_eq!(
        enclosed.map(|at| flood.has_room(grid, at)),
        [true, true, false]
    );

    let order = GridOrder::build();
    flood.begin(grid);
    let nearest = grid.nearest(&order, |at| flood.connects(grid, at, room));
    assert_eq!(nearest, Some(point(3, 0)));
    // With no ring, the origin itself connects.
    flood.begin(grid);
    assert!(flood.connects(grid, point(0, 0), |_| true));
}

#[test]
fn a_flood_asks_the_room_of_each_point_once_and_of_one_line_on_open_ground() {
    let asked = Cell::new(0);
    let counting = |room: fn(Vec3) -> bool| {
        let asked = &asked;
        move |at: Vec3| {
            asked.set(asked.get() + 1);
            room(at)
        }
    };
    // Open ground at 8 steps: the walk from the center goes down one axis to the edge, the
    // center and 8 points, where the square the search lies in has 17 × 17 = 289.
    let grid = search(8);
    let mut flood = SearchFlood::default();
    flood.begin(grid);
    assert!(flood.connects(grid, point(0, 0), counting(|_| true)));
    assert_eq!(asked.get(), 9);
    // Each point of that line connects, and asks nothing; a point beside it asks of itself
    // alone, as its first step meets the line.
    assert!(flood.connects(grid, point(0, -8), counting(|_| true)));
    assert_eq!(asked.get(), 9);
    assert!(flood.connects(grid, point(1, 0), counting(|_| true)));
    assert_eq!(asked.get(), 10);

    // A center walled one step out, by the ring of the square of 1 m: it asks of itself and of
    // the 4 points a step along the axes, does not connect, and a second ask tests no room.
    asked.set(0);
    flood.begin(grid);
    let walled = |at: Vec3| !on_ring(at, 1);
    assert!(!flood.connects(grid, point(0, 0), counting(walled)));
    assert_eq!(asked.get(), 5);
    assert!(!flood.connects(grid, point(0, 0), counting(walled)));
    assert!(!flood.connects(grid, point(1, 0), counting(walled)));
    assert_eq!(asked.get(), 5);
    assert!(flood.has_room(grid, point(0, 0)));
    assert!(!flood.has_room(grid, point(1, 0)));
    // A point outside the wall still connects, past the points the first walk asked of.
    assert!(flood.connects(grid, point(2, 0), counting(walled)));

    // A search of no steps: its center is its edge, and connects where it has room.
    let alone = search(0);
    for (room, connects) in [(true, true), (false, false)] {
        asked.set(0);
        flood.begin(alone);
        let found = flood.connects(
            alone,
            point(0, 0),
            counting(if room { |_| true } else { |_| false }),
        );
        assert_eq!((found, asked.get()), (connects, 1), "room {room}");
        assert_eq!(flood.has_room(alone, point(0, 0)), room);
    }
}
