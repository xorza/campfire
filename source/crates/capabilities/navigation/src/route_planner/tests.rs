use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::num::NonZeroU64;

use campfire_common::{SegmentSeed, Tick};
use campfire_geometry::{Bounds, Polygon, Radius, Shape};
use campfire_math::{Rng, RngStream};
use campfire_sim::IdAllocator;
use campfire_units::{Deck, Layer, MapBook, Surfaces, Wall};
use campfire_values::Team;

use super::*;
use crate::body_index::opening::BodyOpening;
use crate::crowd_costs::{CrowdWalls, Stamp, Standing};
use crate::deck_book::{DeckBook, DeckLayer};
use crate::pathing_grid::PathingGrid;
use crate::terrain::WallGrid;
use crate::walker::Walker;
use crate::walker_kinds::WalkerKinds;

/// The point `(x, z)` in quarters of a meter.
fn quarters(x: i64, z: i64) -> Vec3 {
    let quarter = |value: i64| Num::from_bits(value << (Num::FRAC_BITS - 2));
    Vec3::new(quarter(x), Num::ZERO, quarter(z))
}

/// A walker of 0.25 m on the first layer.
fn walker() -> Walker {
    Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::QUARTER).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    }
}

/// A grid and the posts that block its cells.
#[derive(Debug)]
struct Walled {
    grid: PathingGrid,
    statics: BodyIndex,
}

/// 1 m cells from the origin, rows from z = 0, with a post of 0.25 m on the center of each
/// `#`, for walkers of 0.25 m: a post blocks its own cell, whose center is on it, and not its
/// neighbors', 1 m off; the walker's center keeps 0.5 m from it.
fn walled(rows: &[&str]) -> Walled {
    let quarter = Num::QUARTER;
    let size = |count: usize| Num::from_int(i64::try_from(count).unwrap()).unwrap();
    let bounds = Bounds::new([Num::ZERO; 2], [size(rows[0].len()), size(rows.len())]);
    let mut grid = PathingGrid::new(
        Grid::new(Num::ONE, bounds.unwrap()).unwrap(),
        WalkerKinds::from([walker()]),
        &WallGrid::default(),
    );
    let mut ids = IdAllocator::default();
    let mut posts = Vec::new();
    for (row, line) in rows.iter().enumerate() {
        for (column, mark) in line.chars().enumerate() {
            if mark == '#' {
                let center = |index: usize| i64::try_from(4 * index + 2).unwrap();
                posts.push(IndexedBody {
                    id: ids.allocate(),
                    position: quarters(center(column), center(row)),
                    shape: Shape::Circle(Radius::new(quarter).unwrap()),
                    layers: Layer::FIRST.into(),
                    opening: BodyOpening::NONE,
                });
            }
        }
    }
    let mut statics = BodyIndex::default();
    statics.update(&posts);
    grid.update(&statics);
    Walled { grid, statics }
}

#[test]
fn a_route_says_whether_it_goes_through_a_cell_its_teams_units_stand_in() {
    // A unit of team 0 of 0.25 m stands at (2.5, 1.5), holding its own cell. A walker of team 0
    // from (0.5, 1.5) to (4.5, 1.5) in a corridor one cell wide goes through it, at 42 past its
    // step, and its route says so; on open ground it goes round it, by two diagonal steps of 14
    // for two straight ones of 10, cheaper by 34, and its route goes through none
    // (04-capabilities/navigation.md, A walker that steps moves no unit that drives aside).
    let team = Team::new(0);
    let through = |rows: &[&str]| {
        let Walled { grid, statics } = walled(rows);
        let clearance = grid.clearance(walker());
        let mut costs = CrowdCosts::new(*clearance.grid(), &WalkerKinds::from([walker()]), [team]);
        costs.update([Stamp {
            body: IndexedBody {
                id: IdAllocator::default().allocate(),
                position: quarters(10, 6),
                shape: Shape::Circle(Radius::new(Num::QUARTER).unwrap()),
                layers: Layer::FIRST.into(),
                opening: BodyOpening::NONE,
            },
            team: Some(team),
            standing: Standing::Movable,
        }]);
        let price = costs.price(walker(), Some(team), CrowdWalls::Priced);
        let walkable = Walkable::of(clearance, &statics).priced(price);
        let mut planner = RoutePlanner::new(clearance.grid(), 1);
        let mut waypoints = PlannedLegs::default();
        let planned = planner.plan(walkable, quarters(2, 6), quarters(18, 6), &mut waypoints);
        assert!(planned.reached);
        planned.through
    };
    assert!(through(&["#####", ".....", "#####"]));
    assert!(!through(&[".....", ".....", "....."]));
}

#[test]
fn a_route_goes_through_the_gap_and_never_across_a_blocked_corner() {
    // A wall down column 3 over rows 0 to 2, then down column 4 over rows 3 and 4. Cells (3, 2)
    // and (4, 3) meet at a corner, which a diagonal step from (3, 3) to (4, 2) would cut: the
    // route must go round through row 5.
    let Walled { grid, statics } = walled(&[
        "...#....", "...#....", "...#....", "....#...", "....#...", "........",
    ]);
    let clearance = grid.clearance(walker());
    let walkable = Walkable::of(clearance, &statics);
    let mut planner = RoutePlanner::new(clearance.grid(), 1);
    let mut waypoints = PlannedLegs::default();
    let (start, goal) = (quarters(2, 10), quarters(29, 11));
    let first = planner.plan(walkable, start, goal, &mut waypoints);
    // From (0, 2) three diagonals to (3, 5), 42; a step to (4, 5), 10; a step to (5, 5), as a
    // diagonal to (5, 4) would pass the blocked (4, 4), 10; then diagonals to (6, 4) and
    // (7, 3), 28, and a step to (7, 2), 10: 100. Across the corner it would be (1, 3), (2, 3),
    // (3, 3) and (4, 2), 14 + 10 + 10 + 14, and 30 on to (7, 2): 78.
    assert_eq!(first.cost, 100);
    assert!(first.reached);
    // The route runs (4, 5), (5, 5), (6, 4), (7, 3), (7, 2): among the cells of total 100 the
    // one of lower estimate goes first, (5, 5) at 38, then (6, 4) at 24, then (7, 3) at 10.
    // From the start, (0.5, 2.5), the line to (4.5, 5.5), along (4, 3), passes the post at
    // (4.5, 4.5) |4·2 − 3·4| / 5 = 0.8 m off, and the line to (5.5, 5.5), along (5, 3),
    // |5·2 − 3·4| / √34 ≈ 0.34 m off, less than 0.5. From (4.5, 5.5) the line to the goal,
    // (7.25, 2.75), along (1, −1), passes that post √0.5 ≈ 0.71 m off, and the post at
    // (4.5, 3.5) √2 m off.
    assert_eq!(waypoints.points(), [quarters(18, 22), goal]);

    // The same route from a planner that planned others, and from a new one.
    let mut other = PlannedLegs::default();
    let _ = planner.plan(walkable, quarters(29, 1), quarters(1, 21), &mut other);
    let mut again = PlannedLegs::default();
    assert_eq!(planner.plan(walkable, start, goal, &mut again), first);
    assert_eq!(again, waypoints);
    let mut fresh = PlannedLegs::default();
    assert_eq!(
        RoutePlanner::new(clearance.grid(), 1).plan(walkable, start, goal, &mut fresh),
        first
    );
    assert_eq!(fresh, waypoints);

    // A goal on the post at (3.5, 1.5): the nearest open centers, (2.5, 1.5) and (4.5, 1.5),
    // are a meter off, and (2, 1) has the lower number. The search expands (0, 2), then (1, 1)
    // of total 14 + 10, before (1, 2) of 10 + 14, then (2, 1) of 24 + 0. Its work: the test of
    // the goal, which is blocked, so no line to it is tested, the one region, through row 5, and
    // its 48 cells scanned for the nearest, the 3 cells expanded, and one line tested, from the
    // start straight to (2.5, 1.5): 54. And what the two tests search of the static index, in
    // rows of a meter, within the two radii of each: the goal's, row 1 and the post it finds
    // there, 2; the line's, rows 1 to 3, and the posts of column 3 in rows 1 and 2, which its
    // columns there, 0 to 3, hold, where row 3's part of it, its end at x = 0.5, holds none, 5:
    // 61.
    let blocked = planner.plan(walkable, start, quarters(14, 6), &mut waypoints);
    assert_eq!(
        blocked,
        Planned {
            cost: 24,
            expanded: 3,
            work: 61,
            reached: false,
            through: false,
        }
    );
    assert_eq!(waypoints.points(), [quarters(10, 6)]);

    // A goal at (3.5, 3.25) in the open cell (3, 3), past the corner of the wall: a
    // walker may stand there, 0.75 m from (3.5, 2.5) and 1.03 m from (4.5, 3.5).
    let corner = planner.plan(walkable, start, quarters(14, 13), &mut waypoints);
    assert!(corner.reached);
    assert_eq!(waypoints.points(), [quarters(14, 13)]);

    // A goal in a blocked cell that a walker may stand on: (3.5, 0.5) is a post, but (3.85,
    // 0.0) is clear of it by √(0.35² + 0.5²) ≈ 0.61 m, so the route ends on it.
    let edge = Vec3::new(
        Num::from_bits((385 << Num::FRAC_BITS) / 100),
        Num::ZERO,
        Num::ZERO,
    );
    let tucked = planner.plan(walkable, start, edge, &mut waypoints);
    assert!(tucked.reached);
    assert_eq!(waypoints.points().last(), Some(&edge));

    // Behind a wall with no gap, down column 4: the regions tell before the search that
    // (6.5, 1.5) is out of reach, and the route goes to the nearest cell it reaches, (3, 1), a
    // meter from the wall. The search expands (0, 1), (1, 1) and (2, 1), each of total 30, then
    // (3, 1): 4 cells, where a search with no regions spreads over all 12 open cells left of
    // the wall to learn that it fails. Its work: the test of the goal, the line to it, which the
    // wall blocks, the 2 regions and the 12 cells of the start's scanned, the 4 cells expanded,
    // and two lines tested, to (2.5, 1.5) and to (3.5, 1.5): 22. And of the static index, in rows
    // of a meter: each test lies within the two radii of rows 1 and 2, which hold a post each.
    // The goal's searches both and finds none in its columns, 2; the line to it stops at row 1's
    // post, 2; the line to (2.5, 1.5) searches both, its columns 0 to 3 short of the wall, 2;
    // and the line to (3.5, 1.5), whose columns reach 4, tests both posts, 4: 32.
    let Walled {
        grid: closed,
        statics: closed_statics,
    } = walled(&["....#...", "....#...", "....#..."]);
    let closed_clearance = closed.clearance(walker());
    let closed_walkable = Walkable::of(closed_clearance, &closed_statics);
    let mut closed_planner = RoutePlanner::new(closed_clearance.grid(), 1);
    let walled_off = closed_planner.plan(
        closed_walkable,
        quarters(2, 6),
        quarters(26, 6),
        &mut waypoints,
    );
    assert_eq!(
        walled_off,
        Planned {
            cost: 30,
            expanded: 4,
            work: 32,
            reached: false,
            through: false,
        }
    );
    assert_eq!(waypoints.points(), [quarters(14, 6)]);

    // A goal in the start's cell is in sight: the line to it is the route, with no search, its
    // work the test of the goal and the line's (04-capabilities/navigation.md, A route in sight is
    // a line): 1 each, 2, and of the static index the rows of posts within
    // the two radii, which hold none in the tests' columns, rows 1 and 2 for the goal at
    // z = 2.25 and rows 1 to 3 for the line up to z = 2.5, 5: 7.
    let here = planner.plan(walkable, start, quarters(3, 9), &mut waypoints);
    assert_eq!(
        here,
        Planned {
            cost: 0,
            expanded: 0,
            work: 7,
            reached: true,
            through: false,
        }
    );
    assert_eq!(waypoints.points(), [quarters(3, 9)]);
}

#[test]
fn a_goal_seen_past_two_posts_that_meet_at_a_corner_is_the_line_the_cells_cannot_take() {
    // Posts on cells (1, 0) and (0, 1) meet at the corner (1, 1): no step of cells passes from
    // (0, 0) to (1, 1), as a diagonal past a blocked cell is none, so the regions part them. The
    // line from (0.5, 0.5) to (1.5, 1.5) keeps |1.5 − 0.5| / √2 ≈ 0.71 m off each post, past the
    // two radii, 0.5 m: the walker sees its goal, and its route is that line, reached, with no
    // search and the work of the goal's test and the line's (04-capabilities/navigation.md, A route
    // in sight is a line).
    let Walled { grid, statics } = walled(&[".#", "#."]);
    let clearance = grid.clearance(walker());
    let cells = clearance.grid();
    let regions = clearance.regions();
    assert!(!regions.reach(0).meets(regions.reach(3)));
    let mut planner = RoutePlanner::new(cells, 1);
    let mut waypoints = PlannedLegs::default();
    let (start, goal) = (quarters(2, 2), quarters(6, 6));
    let planned = planner.plan(
        Walkable::of(clearance, &statics),
        start,
        goal,
        &mut waypoints,
    );
    // Each test costs 1 with no wall, 2. Of the static index, the goal's searches row 1,
    // whose post lies a column below its span, 1; and the line's lies within the two radii of
    // rows 0 to 2, more than the two posts, so it passes over both, and tests both, 4: 7.
    assert_eq!(
        planned,
        Planned {
            cost: 14,
            expanded: 0,
            work: 7,
            reached: true,
            through: false,
        }
    );
    assert_eq!(waypoints.points(), [goal]);
}

/// Posts on a 9 by 7 grid, and windows of 2 cells each way around cells at its corners, edges
/// and middle.
fn scattered() -> Walled {
    walled(&[
        "#..#.##..",
        ".#...#..#",
        "..##..#..",
        "#....#.##",
        ".##.#....",
        "...#..##.",
        "#.#....#.",
    ])
}

fn windows(grid: &Grid) -> [Window; 7] {
    [0, 4, 8, 31, 54, 58, 62].map(|cell| Window::around(grid, cell, 2))
}

#[test]
fn the_nearest_open_cell_is_the_nearest_of_the_grid_or_the_window_by_every_cell() {
    // Goals at every quarter meter from (-1, -1) m to (10, 8) m, outside the grid too, over the
    // whole grid and over the windows: the rings must find what a scan of every cell a walker
    // may stand in finds, the nearest center, ties to the lower number.
    let Walled { grid, statics } = scattered();
    let clearance = grid.clearance(walker());
    let cells = clearance.grid();
    let columns = cells.columns();
    let mut planner = RoutePlanner::new(cells, 1);
    let windows = windows(cells);
    let shorts = [None].into_iter().chain(windows.map(Some));
    for window in shorts {
        let walkable = Walkable {
            clearance,
            statics: &statics,
            short: window.map(|window| Short {
                window,
                blockers: &[],
                crossed: &[],
            }),
            crowd: None,
            twin: None,
            ignores: None,
            area: None,
        };
        planner.mark_blockers(walkable);
        let open = |at: usize| {
            RoutePlanner::passable(
                (&planner.overlay, None),
                walkable,
                at % columns,
                at / columns,
            )
        };
        for x in -4..=40 {
            for z in -4..=32 {
                let goal = quarters(x, z);
                let scanned = (0..columns * cells.rows())
                    .filter(|&at| open(at))
                    .map(|at| (cells.center_distance(at, goal), at))
                    .min()
                    .map(|(_, at)| at);
                assert_eq!(
                    planner.nearest_open(walkable, goal).found,
                    scanned,
                    "{window:?} {x} {z}"
                );
            }
        }
    }

    // A window with no cell a walker may stand in holds no nearest cell, and a short route in
    // it plans nothing: no waypoint, not reached. Its work: the test of the goal, 1, with a row
    // of the static index and the post it finds there, 3, and the rings out from the goal's cell
    // (0, 0) to the window's 9 cells, 1, 3 and 5 of them.
    let Walled {
        grid: walls,
        statics,
    } = walled(&["#####"; 5]);
    let clearance = walls.clearance(walker());
    let walkable = Walkable {
        clearance,
        statics: &statics,
        short: Some(Short {
            window: Window::around(clearance.grid(), 12, 1),
            blockers: &[],
            crossed: &[],
        }),
        crowd: None,
        twin: None,
        ignores: None,
        area: None,
    };
    let mut planner = RoutePlanner::new(clearance.grid(), 1);
    let mut waypoints = PlannedLegs::default();
    waypoints.push(quarters(0, 0), Layer::FIRST);
    let nowhere = planner.plan(walkable, quarters(10, 10), quarters(2, 2), &mut waypoints);
    assert_eq!(
        nowhere,
        Planned {
            cost: 0,
            expanded: 0,
            work: 12,
            reached: false,
            through: false,
        }
    );
    assert_eq!(waypoints.points(), []);
    // A stand's scan in it, which must answer at once, finds none, at the plan's work before it:
    // the test of the point, 3 with the static index's part, and the 9 cells its rings visit.
    let stand = Scan {
        found: None,
        work: 12,
    };
    assert_eq!(planner.stand_at(walkable, quarters(2, 2)), stand);
    // A point a walker may stand on is the place, at its test's work: (4.5, 4.5) on the open
    // grid of the first test, of no post, 1.
    let open = walled(&["....."; 5]);
    let walkable = Walkable::of(open.grid.clearance(walker()), &open.statics);
    let stand = Scan {
        found: Some(quarters(18, 18)),
        work: 1,
    };
    assert_eq!(planner.stand_at(walkable, quarters(18, 18)), stand);
}

#[test]
fn a_window_marks_exactly_its_cells_among_all_its_blockers_cells() {
    // Posts of 0.25 m to 2.5 m inside, across the edges of and outside the windows: the marks
    // of each, each blocker's runs of cells cut to it, are its cells among all their cells.
    let Walled { grid, statics } = scattered();
    let clearance = grid.clearance(walker());
    let cells = clearance.grid();
    let columns = cells.columns();
    let mut planner = RoutePlanner::new(cells, 1);
    let mut ids = IdAllocator::default();
    let blockers =
        [(0, 0, 1), (6, 14, 4), (17, 9, 10), (30, 26, 3), (40, 30, 6)].map(|(x, z, radius)| {
            IndexedBody {
                id: ids.allocate(),
                position: quarters(x, z),
                shape: Shape::Circle(
                    Radius::new(Num::from_bits(radius << (Num::FRAC_BITS - 2))).unwrap(),
                ),
                layers: Layer::FIRST.into(),
                opening: BodyOpening::NONE,
            }
        });
    let radius = walker().radius;
    for window in windows(cells) {
        let walkable = Walkable {
            clearance,
            statics: &statics,
            short: Some(Short {
                window,
                blockers: &blockers,
                crossed: &[],
            }),
            crowd: None,
            twin: None,
            ignores: None,
            area: None,
        };
        planner.mark_blockers(walkable);
        let mut spanned = vec![false; window.cells()];
        for body in &blockers {
            cells.spans_closer(body.position, radius.get() + body.shape.bound(), |run| {
                for cell in run {
                    let (x, z) = (cell % columns, cell / columns);
                    if window.contains(x, z) {
                        spanned[window.local(x, z)] = true;
                    }
                }
            });
        }
        let marked: Vec<bool> = (0..window.cells())
            .map(|local| planner.overlay[local / 64] & (1 << (local % 64)) != 0)
            .collect();
        assert_eq!(marked, spanned, "{window:?}");
        assert!(marked.contains(&true), "{window:?}");
    }
}

/// The cheapest cost from cell `from` to each cell of `clearance`, by the moves a route takes:
/// 10 a straight step and 14 a diagonal one, a diagonal only past two open cells; `None` for a
/// cell no route from `from` reaches.
fn costs_from(clearance: Clearance<'_>, from: usize) -> Vec<Option<u32>> {
    let grid = clearance.grid();
    let (columns, rows) = (grid.columns(), grid.rows());
    let open = |x: usize, z: usize| x < columns && z < rows && clearance.open(z * columns + x);
    let mut costs = vec![None; grid.cells()];
    let mut heap = BinaryHeap::from([Reverse((0_u32, from))]);
    while let Some(Reverse((cost, cell))) = heap.pop() {
        if costs[cell].is_some() {
            continue;
        }
        costs[cell] = Some(cost);
        let (x, z) = (cell % columns, cell / columns);
        for (dx, dz) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (nx, nz) = (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz));
            if !open(nx, nz) {
                continue;
            }
            let diagonal = dx != 0 && dz != 0;
            if diagonal && !(open(nx, z) && open(x, nz)) {
                continue;
            }
            let step = if diagonal { 14 } else { 10 };
            heap.push(Reverse((cost + step, nz * columns + nx)));
        }
    }
    costs
}

#[test]
fn a_route_costs_what_a_search_of_every_cell_finds() {
    // Maps of 16 by 12 cells, a post on about one cell in 6, 4 and 3, routes between the centers
    // of open cells. A goal a route reaches costs the cheapest way there; one it does not ends on
    // the cell nearest it among those it reaches, ties to the lower number, at that cell's cost,
    // and so the regions say; one the start sees is the line to it, with no search, which no way
    // of cells is shorter than, and which may pass between posts no way of cells passes
    // (04-capabilities/navigation.md, A route in sight is a line). Every leg of
    // a route is clear of every post, and a search expands no more cells than are open.
    let stream = RngStream::new("posts");
    let mut rng = Rng::new(&SegmentSeed::ZERO, stream, 7, Tick::ZERO);
    let mut draw = |bound: u64| rng.below(NonZeroU64::new(bound).unwrap());
    for odds in [6, 4, 3] {
        let rows: Vec<String> = (0..12)
            .map(|_| {
                (0..16)
                    .map(|_| if draw(odds) == 0 { '#' } else { '.' })
                    .collect()
            })
            .collect();
        let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
        let Walled { grid, statics } = walled(&rows);
        let clearance = grid.clearance(walker());
        let cells = clearance.grid();
        let walkable = Walkable::of(clearance, &statics);
        let regions = clearance.regions();
        let mut planner = RoutePlanner::new(cells, 1);
        let open: Vec<usize> = (0..cells.cells())
            .filter(|&cell| clearance.open(cell))
            .collect();
        let mut waypoints = PlannedLegs::default();
        for &from in open.iter().step_by(7) {
            let costs = costs_from(clearance, from);
            let start = cells.center(from, Num::ZERO);
            for &to in open.iter().step_by(5) {
                let goal = cells.center(to, Num::ZERO);
                let route = planner.plan(walkable, start, goal, &mut waypoints);
                let connected = regions.reach(from).meets(regions.reach(to));
                assert_eq!(costs[to].is_some(), connected, "{rows:?} {from} {to}");
                let expected = costs[to].map_or_else(
                    || {
                        let found = (0..cells.cells()).filter(|&cell| costs[cell].is_some());
                        let nearest = found
                            .min_by_key(|&cell| (cells.center_distance(cell, goal), cell))
                            .unwrap();
                        (costs[nearest].unwrap(), false)
                    },
                    |cost| (cost, true),
                );
                if route.expanded == 0 {
                    assert_eq!(waypoints.points(), [goal], "{rows:?} {from} {to}");
                    assert!(route.reached, "{rows:?} {from} {to}");
                } else {
                    assert_eq!(
                        (route.cost, route.reached),
                        expected,
                        "{rows:?} {from} {to}"
                    );
                }
                assert!(route.expanded as usize <= open.len());
                let mut at = start;
                for &next in waypoints.points() {
                    assert!(
                        !walkable.blocks(Segment::new(at, next)),
                        "{rows:?} {from} {to}"
                    );
                    at = next;
                }
            }
        }
    }
}

#[test]
fn a_spiral_visits_each_cell_once_in_zero_hours_order() {
    // An open 5 × 5 grid from the center cell (2, 2): a step along the column, one along the row,
    // two back along each, three on along each, four back along each, then four of the five on
    // along the column, 1 + 1 + 1 + 2 + 2 + 3 + 3 + 4 + 4 + 4 = 25 cells, each once, as
    // `adjustToLandingDestination` walks them; none accepted, so none found, and 25 counted.
    let Walled { grid, statics } = walled(&["....."; 5]);
    let clearance = grid.clearance(walker());
    let walkable = Walkable::of(clearance, &statics);
    let planner = RoutePlanner::new(clearance.grid(), 1);
    let start = quarters(10, 10);
    let visited = RefCell::new(Vec::new());
    let mut work = 0;
    let found = planner.spiral_open_where(walkable, start, (25, &mut work), |cell| {
        visited.borrow_mut().push(cell);
        false
    });
    assert_eq!(found, None);
    assert_eq!(work, 25);
    let order = [
        (2, 2),
        (3, 2),
        (3, 3),
        (2, 3),
        (1, 3),
        (1, 2),
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 1),
        (4, 2),
        (4, 3),
        (4, 4),
        (3, 4),
        (2, 4),
        (1, 4),
        (0, 4),
        (0, 3),
        (0, 2),
        (0, 1),
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 0),
        (4, 0),
    ];
    assert_eq!(
        visited.into_inner(),
        order.map(|(column, row)| row * 5 + column)
    );

    // Posts on (2, 2) and (3, 2) leave them out, untested; the first cell accepted, (1, 1), the
    // 7th visited, is found with 7 counted, and a spiral of 6 cells stops short of it, with 6.
    let Walled { grid, statics } = walled(&[".....", ".....", "..##.", ".....", "....."]);
    let clearance = grid.clearance(walker());
    let walkable = Walkable::of(clearance, &statics);
    let planner = RoutePlanner::new(clearance.grid(), 1);
    let visited = RefCell::new(Vec::new());
    let accepts = |cell: usize| {
        visited.borrow_mut().push(cell);
        cell == 6
    };
    let mut work = 0;
    let found = planner.spiral_open_where(walkable, start, (7, &mut work), accepts);
    assert_eq!((found, work), (Some(6), 7));
    assert_eq!(visited.take(), [18, 17, 16, 11, 6]);
    let mut work = 0;
    let found = planner.spiral_open_where(walkable, start, (6, &mut work), accepts);
    assert_eq!((found, work), (None, 6));
}

#[test]
fn a_friend_steps_aside_to_no_place_another_friend_steps_aside_to() {
    // An open field of 1 m cells, 9 by 5. A friend of 0.25 m at (4.5, 2.5) steps off the way of a
    // walker of 0.25 m from (0.5, 2.5) to (8.5, 2.5), its center 0.5 m off it to clear it, to
    // (4.5, 3.25) when no place another friend of 0.25 m steps aside to comes within the two
    // radii, 0.5 m, of that point (04-capabilities/navigation.md, Friends step aside to places
    // apart). A place on (4.5, 3.5) holds it, 0.25 m off: the flood from the friend's cell takes
    // the nearest cell clear of the way, (4.5, 1.5), 10 a straight step, the lower number of the
    // two, row 1 before row 3. A place there too holds both: the next, a diagonal step of 14, is
    // (3.5, 1.5), 1 m from it. A place 0.5 m off, touching, leaves `to` free.
    let Walled { grid, statics } = walled(&["........."; 5]);
    let clearance = grid.clearance(walker());
    let cells = clearance.grid();
    let mut planner = RoutePlanner::new(cells, 1);
    let mut ids = IdAllocator::default();
    let mut body = |position| IndexedBody {
        id: ids.allocate(),
        position,
        shape: Shape::Circle(Radius::new(Num::QUARTER).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    };
    let friend = body(quarters(18, 10));
    let [over_to, below, touching] =
        [quarters(18, 14), quarters(18, 6), quarters(18, 15)].map(body);
    let points = [quarters(2, 10), quarters(34, 10)];
    let passage = Passage {
        points: &points,
        radius: walker().radius,
    };
    let window = Window::around(cells, cells.nearest_cell(friend.position), 16);
    let walkable = Walkable {
        clearance,
        statics: &statics,
        short: Some(Short {
            window,
            blockers: &[],
            crossed: &[],
        }),
        crowd: None,
        twin: None,
        ignores: None,
        area: None,
    };
    let to = quarters(18, 13);
    let cases = [
        (vec![], to),
        (vec![touching], to),
        (vec![over_to], quarters(18, 6)),
        (vec![over_to, below], quarters(14, 6)),
    ];
    for (goals, place) in cases {
        let found = planner
            .yield_place(walkable, friend, to, passage, &goals)
            .found;
        let placed = IndexedBody {
            position: place,
            ..friend
        };
        assert_eq!(found, Some(placed), "{goals:?}");
    }
}

#[test]
fn a_friend_steps_aside_across_the_friends_it_may_not_move_and_ends_on_none() {
    // The field above: a friend of 0.25 m at (4.5, 2.5) in the way of a walker of 0.25 m along
    // z = 2.5, its step onto the way, so it floods: with nothing about it, to the nearest cell
    // clear of the way, (4.5, 1.5), 10 a straight step, row 1 before row 3. A ring of friends of
    // 0.25 m on the centers of its eight neighbor cells each holds only its own cell, as a
    // neighbor's center is 1 m off, past the two radii. As blockers they wall it in: no place. As
    // friends it crosses, the flood pays 42 past its step to enter a cell one holds
    // (04-capabilities/navigation.md, A friend yields across the friends it may not move):
    // (4.5, 1.5), at 10 + 42, pops first and holds a friend, so the place is (4.5, 0.5), at
    // 52 + 10 = 62, before (3.5, 0.5) at 66, (2.5, 0.5) at 70 and (4.5, 4.5), also 62 but of a
    // higher number.
    let Walled { grid, statics } = walled(&["........."; 5]);
    let clearance = grid.clearance(walker());
    let cells = clearance.grid();
    let mut planner = RoutePlanner::new(cells, 1);
    let mut ids = IdAllocator::default();
    let mut body = |position| IndexedBody {
        id: ids.allocate(),
        position,
        shape: Shape::Circle(Radius::new(Num::QUARTER).unwrap()),
        layers: Layer::FIRST.into(),
        opening: BodyOpening::NONE,
    };
    let friend = body(quarters(18, 10));
    let ring: Vec<_> = [14, 18, 22]
        .into_iter()
        .flat_map(|x| [6, 10, 14].map(|z| (x, z)))
        .filter(|&at| at != (18, 10))
        .map(|(x, z)| body(quarters(x, z)))
        .collect();
    let points = [quarters(2, 10), quarters(34, 10)];
    let passage = Passage {
        points: &points,
        radius: walker().radius,
    };
    let window = Window::around(cells, cells.nearest_cell(friend.position), 16);
    let to = friend.position;
    let cases: [(&[IndexedBody], &[IndexedBody], _); 3] = [
        (&[], &[], Some(quarters(18, 6))),
        (&ring, &[], None),
        (&[], &ring, Some(quarters(18, 2))),
    ];
    for (blockers, crossed, place) in cases {
        let walkable = Walkable {
            clearance,
            statics: &statics,
            short: Some(Short {
                window,
                blockers,
                crossed,
            }),
            crowd: None,
            twin: None,
            ignores: None,
            area: None,
        };
        let found = planner
            .yield_place(walkable, friend, to, passage, &[])
            .found;
        let placed = place.map(|position| IndexedBody { position, ..friend });
        assert_eq!(
            found,
            placed,
            "{} blockers, {} crossed",
            blockers.len(),
            crossed.len()
        );
    }
}

#[test]
fn a_route_crosses_a_deck_at_its_entries_and_keeps_each_legs_layer() {
    // 1 m cells over x from −8 to 8 and z from −3.5 to 3.5, centers on whole z. A chasm walls the
    // ground's two columns of x from −1 to 1. A deck from (−4, 0) to (4, 0), 1 m wide, at the
    // ground's height, walls the ground's row z = 0 under it, x from −3.5 to 3.5. For a walker of
    // 0.5 m, its corridor is the row z = 0, x from −6.5 to 6.5, its half width less the radius
    // leaving its axis alone, lengthened 0.5 m and two cells; its entries x = ±4.5, ±5.5 and
    // ±6.5. From (−7.5, 0) to (7.5, 0), the search takes the ground to the last entry before the
    // deck's walls, x = −4.5, as the lower estimate goes first among equal totals, the deck to
    // the last entry past them, x = 6.5, and the ground to the goal: each leg a line on its layer.
    let bounds = Bounds::new(
        [Num::int(-8), -Num::int(7) / 2],
        [Num::int(8), Num::int(7) / 2],
    );
    let cells = Grid::new(Num::ONE, bounds.unwrap()).unwrap();
    let deck_layer = Layer::new(1);
    let deck = Deck::new(
        [Num::int(-4), Num::ZERO],
        [Num::int(4), Num::ZERO],
        Num::ONE,
        [Num::ZERO; 2],
    );
    let decks = DeckBook {
        layer: Some(DeckLayer {
            layer: deck_layer,
            over: Layer::FIRST,
            clearance: Num::int(2),
            decks: vec![deck.unwrap()],
        }),
    };
    let edge = Num::int(4);
    let chasm = Polygon::new([
        [-Num::ONE, -edge],
        [Num::ONE, -edge],
        [Num::ONE, edge],
        [-Num::ONE, edge],
    ]);
    let wall = Wall {
        layer: Layer::FIRST,
        surface: None,
        area: chasm.unwrap(),
    };
    let terrain = WallGrid::new(&cells, &[wall], &decks, &MapBook::default());
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let grid = PathingGrid::new(cells, WalkerKinds::from([walker]), &terrain);
    let statics = BodyIndex::default();
    let walkable = Walkable::of(grid.clearance(walker), &statics);
    let across = walkable.across(grid.twin(walker));
    let mut planner = RoutePlanner::new(&cells, grid.layers_searched());
    let mut waypoints = PlannedLegs::default();
    let point = |x: Num| Vec3::new(x, Num::ZERO, Num::ZERO);
    let (start, goal) = (point(-Num::int(15) / 2), point(Num::int(15) / 2));
    let crossed = planner.plan(across, start, goal, &mut waypoints);
    assert!(crossed.reached);
    let half = |halves: i64| point(Num::int(halves) / 2);
    assert_eq!(waypoints.points(), [half(-9), half(13), goal]);
    assert_eq!(waypoints.layers(), [Layer::FIRST, deck_layer, Layer::FIRST]);
    assert!(waypoints.crosses());
    // With no twin, the chasm keeps it on its side: it ends at the open cell nearest the goal it
    // reaches, x = −1.5 beside the chasm off the deck's row, z = −1 before z = 1 as the lower
    // number, short of the goal.
    let stopped = planner.plan(walkable, start, goal, &mut waypoints);
    assert!(!stopped.reached);
    assert_eq!(
        waypoints.points(),
        [Vec3::new(-Num::int(3) / 2, Num::ZERO, -Num::ONE)]
    );
    assert_eq!(waypoints.layers(), [Layer::FIRST]);
    // A goal on the deck, (0, 0), is the deck's: the route ends on it, on the deck layer.
    let on_deck = planner.plan(across, start, point(Num::ZERO), &mut waypoints);
    assert!(on_deck.reached);
    assert_eq!(waypoints.points(), [half(-9), point(Num::ZERO)]);
    assert_eq!(waypoints.layers(), [Layer::FIRST, deck_layer]);
    // From the deck, a goal past its end is the ground's: the walker of the deck layer leaves at
    // the far entry, x = 6.5.
    let deck_walker = Walker {
        layer: deck_layer,
        ..walker
    };
    let from_deck = Walkable::of(grid.clearance(deck_walker), &statics);
    let back = from_deck.across(grid.twin(deck_walker));
    let landed = planner.plan(back, point(Num::ZERO), goal, &mut waypoints);
    assert!(landed.reached);
    assert_eq!(waypoints.points(), [half(13), goal]);
    assert_eq!(waypoints.layers(), [deck_layer, Layer::FIRST]);

    // A friend of the deck layer at (3.5, 0) steps aside for a walker from (0.5, 0) along the deck
    // to the goal: no cell of the deck's row clears the way, so its flood crosses to the ground
    // at the entry x = 4.5, 10, and takes the nearest ground cell off the way, (4.5, −1), 20 and
    // the lower number of the two beside the entry, 1 m off the way, as far as the two radii; it
    // ends on the ground's layer (04-capabilities/navigation.md, A friend yields across the
    // decks). On the deck alone, it finds none. A place another friend of the ground steps aside
    // to there holds it: it takes (4.5, 1); one of the deck there does not.
    let mut ids = IdAllocator::default();
    let friend = IndexedBody {
        id: ids.allocate(),
        position: half(7),
        shape: Shape::Circle(Radius::new(Num::HALF).unwrap()),
        layers: deck_layer.into(),
        opening: BodyOpening::NONE,
    };
    let points = [half(1), goal];
    let passage = Passage {
        points: &points,
        radius: walker.radius,
    };
    let window = Window::around(&cells, cells.nearest_cell(friend.position), 16);
    let short = Walkable {
        short: Some(Short {
            window,
            blockers: &[],
            crossed: &[],
        }),
        ..back
    };
    let on_deck = Walkable {
        twin: None,
        ..short
    };
    let aside = |x: i64, z: i64, layer: Layer| IndexedBody {
        position: Vec3::new(Num::int(x) / 2, Num::ZERO, Num::int(z)),
        layers: layer.into(),
        ..friend
    };
    let mut off = |layer| IndexedBody {
        id: ids.allocate(),
        ..aside(9, -1, layer)
    };
    let cases = [
        (short, vec![], Some(aside(9, -1, Layer::FIRST))),
        (on_deck, vec![], None),
        (
            short,
            vec![off(Layer::FIRST)],
            Some(aside(9, 1, Layer::FIRST)),
        ),
        (
            short,
            vec![off(deck_layer)],
            Some(aside(9, -1, Layer::FIRST)),
        ),
    ];
    for (walkable, asides, place) in cases {
        let to = Vec3::new(Num::int(7) / 2, Num::ZERO, Num::ONE);
        let found = planner.yield_place(walkable, friend, to, passage, &asides);
        assert_eq!(found.found, place, "{asides:?}");
    }
    // A point past the deck's end lies on the ground for a walker of either layer, one on it on
    // the deck.
    assert_eq!(grid.layer_at(deck_walker, goal), Layer::FIRST);
    assert_eq!(grid.layer_at(walker, goal), Layer::FIRST);
    assert_eq!(grid.layer_at(walker, half(1)), deck_layer);
}

#[test]
fn a_held_route_keeps_to_its_area_and_crosses_into_it() {
    // A wall down column 3 over rows 0 to 3, open below in row 4. A walker from (1.5, 1.5) to
    // (6.5, 1.5) goes round through row 4; held to the area from (0, 0) to (8, 3.5), whose cells
    // are rows 0 to 3, it finds no way and ends on the cell it reached nearest the goal, (2, 1),
    // short of it. A goal past the area, (1.5, 4.5), is its nearest point, (1.5, 3.5), which the
    // walker sees and walks to, short of the goal asked. A walker past the area, at (6.5, 4.5),
    // walks into it to (6.5, 1.5) (04-capabilities/navigation.md, A person's routes stay in the
    // play area).
    let Walled { grid, statics } =
        walled(&["...#....", "...#....", "...#....", "...#....", "........"]);
    let clearance = grid.clearance(walker());
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(8), Num::HALF * 7]).unwrap();
    let area = HeldArea::of(clearance.grid(), bounds);
    let mut planner = RoutePlanner::new(clearance.grid(), 1);
    let mut waypoints = PlannedLegs::default();
    let mut route = |area: Option<&HeldArea>, from, to| {
        let walkable = Walkable::of(clearance, &statics).held_to(area);
        let planned = planner.plan(walkable, from, to, &mut waypoints);
        (planned.reached, waypoints.points().to_vec())
    };
    let (reached, points) = route(None, quarters(6, 6), quarters(26, 6));
    assert!(reached);
    assert!(
        points.iter().any(|point| point.z > Num::int(4)),
        "{points:?}"
    );
    assert_eq!(
        route(Some(&area), quarters(6, 6), quarters(26, 6)),
        (false, vec![quarters(10, 6)])
    );
    assert_eq!(
        route(Some(&area), quarters(6, 6), quarters(6, 18)),
        (false, vec![quarters(6, 14)])
    );
    assert_eq!(
        route(Some(&area), quarters(26, 18), quarters(26, 6)),
        (true, vec![quarters(26, 6)])
    );
}
