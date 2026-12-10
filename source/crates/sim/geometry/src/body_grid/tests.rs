use campfire_math::Distance;

use super::*;
use crate::body_box::BodyBox;
use crate::kernel_scene::KernelScene;
use crate::radius::Radius;
use crate::shape::Shape;

/// `tenths` of a meter.
fn m(tenths: i64) -> Num {
    Num::from_int(tenths).unwrap() / 10
}

/// A body of `radius` tenths at `[x, z]` tenths, with the next id.
fn placed(ids: &mut u64, [x, z]: [i64; 2], radius: i64) -> Indexed<(), u64> {
    *ids += 1;
    Indexed {
        id: *ids,
        key: (),
        body: Placed::new(
            Vec3::new(m(x), Num::ZERO, m(z)),
            Shape::Circle(Radius::new(m(radius)).unwrap()),
        ),
    }
}

/// The ids `grid` visits for the box from `low` to `high`, in tenths, sorted, each once.
fn visited(grid: &BodyGrid<(), u64>, low: [i64; 2], high: [i64; 2]) -> Vec<u64> {
    let mut ids = Vec::new();
    grid.visit(low.map(m), high.map(m), |body| {
        ids.push(body.id);
        ControlFlow::Continue(())
    });
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "each body once");
    ids
}

#[test]
fn a_box_visits_the_bodies_of_the_cells_it_covers_grown_by_the_widest() {
    let mut ids = 0;
    let mut grid = BodyGrid::default();
    assert!(visited(&grid, [0, 0], [10, 10]).is_empty());
    // Bodies of radius 0.5 m: a cell is 2 × 0.5 = 1 m.
    let at = [[0, 0], [20, 0], [50, 0], [-30, 0], [0, 40]];
    let bodies = at.map(|at| placed(&mut ids, at, 5));
    grid.rebuild(bodies);
    let [a, b, _, d, e] = bodies.map(|body| body.id);
    // x 1 to 3 m, grown to 0.5 to 3.5, columns 0 to 3; z -1 to 1 m, grown to -1.5 to 1.5,
    // rows -2 to 1, 4 rows of 5 bodies: the cells of a, at column 0, and b, at 2.
    assert_eq!(visited(&grid, [10, -10], [30, 10]), [a, b]);
    // z -10 to 10 m covers 22 rows, more than the 5 bodies, so one pass over them all finds
    // the same cells: e, at column 0 row 4, too.
    assert_eq!(visited(&grid, [10, -100], [30, 100]), [a, b, e]);
    // A visit that breaks reads no body after: the box of a and b, by rows, read to its first
    // body, its second and past both; the box of three, by one pass, to its first, second and
    // past all three.
    let reads = |low: [i64; 2], high: [i64; 2], stop: usize| {
        let mut read = 0;
        grid.visit(low.map(m), high.map(m), |_| {
            read += 1;
            if read == stop {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        read
    };
    assert_eq!(
        [1, 2, 3].map(|stop| reads([10, -10], [30, 10], stop)),
        [1, 2, 2]
    );
    assert_eq!(
        [1, 2, 4].map(|stop| reads([10, -100], [30, 100], stop)),
        [1, 2, 3]
    );
    // Cells below 0 round down: -3.2 to -2.8 m, grown to -3.7 to -2.3, columns -4 to -3.
    assert_eq!(visited(&grid, [-32, -2], [-28, 2]), [d]);
    // Points alone take cells of a meter: -0.4 to 0.4 m is columns and rows -1 to 0.
    grid.rebuild(at.map(|at| placed(&mut ids, at, 0)));
    assert_eq!(visited(&grid, [-4, -4], [4, 4]).len(), 1);

    // Bodies of 0.4 m to 2,048 m mixed, within 600 m of the origin: from a base of a meter, twice
    // each radius rounded up to a power of two of meters, 0.4 m takes level 0, 0.8 m level 1,
    // 3 m 3, 17 m 6, 120 m 8 and 2,048 m 12. Every box meets every body whose square overlaps it,
    // each once.
    let sizes = [4, 8, 30, 170, 1_200, 20_480];
    let bodies: Vec<_> = (0..60_i64)
        .map(|at| {
            let spread = |prime: i64| (at * prime).rem_euclid(12_001) - 6_000;
            let size = sizes[usize::try_from(at).unwrap() % sizes.len()];
            placed(&mut ids, [spread(7_919), spread(104_729)], size)
        })
        .collect();
    grid.rebuild(bodies.iter().copied());
    let levels: Vec<u8> = grid.widest.iter().map(|level| level.level).collect();
    assert_eq!(levels, [0, 1, 3, 6, 8, 12]);
    for (low, high) in [
        ([0, 0], [0, 0]),
        ([-3_000, 2_000], [-2_500, 2_600]),
        ([5_000, -6_000], [6_000, -5_000]),
        ([-20, -20], [20, 20]),
    ] {
        let got = visited(&grid, low, high);
        let overlaps = |entry: &&Indexed<(), u64>| {
            let (at, bound) = (entry.body.position, entry.body.shape.bound());
            let near =
                |axis: Num, low: i64, high: i64| m(low) <= axis + bound && axis - bound <= m(high);
            near(at.x, low[0], high[0]) && near(at.z, low[1], high[1])
        };
        let missed = bodies
            .iter()
            .filter(overlaps)
            .find(|body| got.binary_search(&body.id).is_err());
        assert_eq!(missed, None, "{low:?} {high:?}");
        assert!(got.len() < bodies.len(), "{low:?} {high:?}");
    }
}

#[test]
fn a_box_meets_every_body_whose_square_overlaps_it() {
    let mut ids = 0;
    // A lattice 0.7 m apart from -5.6 to 5.6 m, radii 0 to 1.2 m: points make the base a meter,
    // and radii up to 0.5 m take its cells, up to 1 m cells of 2 m, and up to 1.2 m cells of 4 m.
    let mut lattice = Vec::new();
    for row in -8_i64..=8 {
        for column in -8..=8 {
            let radius = (row * 3 + column * 5).rem_euclid(13);
            lattice.push(placed(&mut ids, [column * 7, row * 7], radius));
        }
    }
    // Two points 50 km away either way spread the base's rows over 100,000, more than 4 times its
    // bodies and 64, so it keeps no row starts and searches all its bodies for each row.
    let far = [-500_000, 500_000].map(|z| placed(&mut ids, [0, z], 0));
    // One grid refreshed over every pass: the outliers join the bodies it holds, then leave, and
    // each pass refreshes it twice, the second time keeping what the first built, as a fresh grid
    // builds it.
    let mut grid = BodyGrid::default();
    for outliers in [false, true, false] {
        let mut bodies = lattice.clone();
        if outliers {
            bodies.extend(far);
        }
        for _ in 0..2 {
            grid.refresh(bodies.iter().copied());
            let mut fresh = BodyGrid::default();
            fresh.rebuild(bodies.iter().copied());
            assert_eq!(
                (&grid.entries, &grid.cells, &grid.widest, &grid.placed),
                (&fresh.entries, &fresh.cells, &fresh.widest, &fresh.placed)
            );
        }
        let levels: Vec<u8> = grid.widest.iter().map(|level| level.level).collect();
        assert_eq!(levels, [0, 1, 2]);
        let kept = grid.rows.layers().next().unwrap().row(0);
        assert_eq!(matches!(kept, Some(RowEntries::Layer(_))), outliers);
        for (low, high) in [
            ([0, 0], [0, 0]),
            ([-13, 4], [9, 21]),
            ([-60, -60], [60, 60]),
            ([-200, -3], [200, 3]),
            ([33, -47], [34, -46]),
            // Past the last row, in part and wholly.
            ([0, 50], [10, 300]),
            ([0, 500], [10, 600]),
        ] {
            let got = visited(&grid, low, high);
            let overlaps = |entry: &&Indexed<(), u64>| {
                let at = entry.body.position;
                let near = |axis: Num, low: i64, high: i64| {
                    m(low) <= axis + entry.body.shape.bound()
                        && axis - entry.body.shape.bound() <= m(high)
                };
                near(at.x, low[0], high[0]) && near(at.z, low[1], high[1])
            };
            for body in bodies.iter().filter(overlaps) {
                assert!(
                    got.binary_search(&body.id).is_ok(),
                    "{low:?} {high:?} {body:?}"
                );
            }
            // Exactly the bodies of the cells of their level that the box covers grown by the
            // level's widest body, 0.5, 1 and 1.2 m, whether row starts or searches find them.
            let inside = |entry: &&Indexed<(), u64>| {
                let (at, level) = (
                    entry.body.position,
                    grid.levels.level(entry.body.shape.bound()),
                );
                let grow = m([5, 10, 12][usize::from(level)]);
                let cell = |at: Num| grid.levels.index(level, at.to_bits());
                let within = |axis: Num, low: i64, high: i64| {
                    (cell(m(low) - grow)..=cell(m(high) + grow)).contains(&cell(axis))
                };
                within(at.x, low[0], high[0]) && within(at.z, low[1], high[1])
            };
            let mut expected: Vec<_> = bodies.iter().filter(inside).map(|body| body.id).collect();
            expected.sort_unstable();
            assert_eq!(got, expected, "{low:?} {high:?}");
        }
        // Columns past the cell keys' 28 bits clamp to their ends: a band of z -0.3 to 0.3 m
        // over every x covers rows -1 to 0 of the base, and is searched row by row, as it spans
        // fewer rows than the level has bodies; it finds each body of its rows, in every column.
        let mut got = Vec::new();
        grid.visit([Num::MIN, m(-3)], [Num::MAX, m(3)], |body| {
            got.push(body.id);
            ControlFlow::Continue(())
        });
        got.sort_unstable();
        let in_band = |entry: &&Indexed<(), u64>| {
            let level = grid.levels.level(entry.body.shape.bound());
            let grow = m([5, 10, 12][usize::from(level)]);
            let row = |at: Num| grid.levels.index(level, at.to_bits());
            (row(m(-3) - grow)..=row(m(3) + grow)).contains(&row(entry.body.position.z))
        };
        let mut expected: Vec<_> = bodies.iter().filter(in_band).map(|body| body.id).collect();
        expected.sort_unstable();
        assert_eq!(got, expected, "outliers {outliers}");
    }
}

/// The ids `grid` visits along the segment from `from` to `to` within `reach`, sorted, each
/// once, and what the visit cost.
fn along(grid: &BodyGrid<(), u64>, from: Vec3, to: Vec3, reach: Num) -> (Vec<u64>, Visited) {
    let mut ids = Vec::new();
    let cost = grid.visit_along(from, to, reach, |body| {
        ids.push(body.id);
        ControlFlow::Continue(())
    });
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "each body once");
    assert_eq!(cost.bodies as usize, count);
    assert!(!cost.broke);
    (ids, cost)
}

#[test]
fn a_segment_visits_every_body_within_its_reach_and_few_others() {
    // 600 bodies within 60 m of the origin: circles and boxes, twice as wide as deep and turned
    // a whole degree, of three sizes, which take three levels, and segments between two points
    // of the scene, a point and a step of under 2 m each way among them, at reaches of 0, 0.5
    // and 3 m. The narrowest of 0.3 m makes the base cell a meter; the narrowest of 0.7 m too,
    // the power of two below its 1.4 m, where its bodies take the cells of 2 m.
    let mut grid = BodyGrid::default();
    for sizes in [[3, 15, 60], [7, 15, 60]] {
        let mut scene = KernelScene::new(7);
        let bodies: Vec<Indexed<(), u64>> = (1..=600)
            .map(|id| {
                let position = scene.point(60);
                let size = m(sizes[scene.below(3) as usize]);
                let shape = if scene.below(2) == 0 {
                    Shape::Circle(Radius::new(size).unwrap())
                } else {
                    let angle = Num::from_int(scene.below(360).cast_signed()).unwrap();
                    Shape::Box(BodyBox::new([size + size, size], angle).unwrap())
                };
                Indexed {
                    id,
                    key: (),
                    body: Placed::new(position, shape),
                }
            })
            .collect();
        grid.rebuild(bodies.iter().copied());
        assert_eq!((grid.len(), grid.is_empty()), (600, false));
        assert_eq!(grid.widest.len(), 3);
        assert_eq!(grid.levels.cell(0), Num::ONE.to_bits());
        let mut visited = 0;
        for case in 0..300 {
            let from = scene.point(70);
            let to = match case % 10 {
                0 => from,
                5 => {
                    let step = |scene: &mut KernelScene| m(scene.below(40).cast_signed() - 20);
                    from + Vec3::new(step(&mut scene), Num::ZERO, step(&mut scene))
                }
                _ => scene.point(70),
            };
            let reach = m([0, 5, 30][case % 3]);
            let (got, _) = along(&grid, from, to, reach);
            visited += got.len();
            // Every body whose shape, and whose bound's disc, comes closer than the reach to
            // the segment, by a check of all.
            let within = Distance::new(reach).unwrap();
            for entry in &bodies {
                let disc = Shape::Circle(Radius::new(entry.body.shape.bound()).unwrap());
                let disc = Placed::new(entry.body.position, disc);
                let near = entry.body.comes_closer(from, to, within)
                    || disc.comes_closer(from, to, within);
                assert!(
                    !near || got.binary_search(&entry.id).is_ok(),
                    "{sizes:?} {from:?} {to:?} {reach:?} {entry:?}"
                );
            }
            // A segment of one point visits what a visit near the point does.
            if from == to {
                let mut near = Vec::new();
                grid.visit_near(from, reach, |body| {
                    near.push(body.id);
                    ControlFlow::Continue(())
                });
                near.sort_unstable();
                assert_eq!(got, near, "{sizes:?} {from:?} {reach:?}");
            }
        }
        // And few others: the 300 segments visit under a tenth of the bodies each, where the
        // boxes round them hold a third.
        assert!(visited < 300 * 60, "{sizes:?} {visited}");
    }
    // An end or a reach of 2³⁶ m, which no world holds, searches every body, and an end a bit
    // short of it only those along its line: the 54 in the rows about `z` = 0 from the origin
    // east.
    let wide = Num::from_bits(1 << 60);
    let past = Vec3::new(wide, Num::ZERO, Num::ZERO);
    assert_eq!(along(&grid, Vec3::ZERO, past, Num::ZERO).0.len(), 600);
    assert_eq!(along(&grid, Vec3::ZERO, Vec3::ZERO, wide).0.len(), 600);
    let short = Vec3::new(wide - Num::EPSILON, Num::ZERO, Num::ZERO);
    let (met, _) = along(&grid, Vec3::ZERO, short, Num::ZERO);
    assert_eq!(met.len(), 54);
    // A visit that breaks reads no body after, and says so.
    let far = Num::from_int(70).unwrap();
    let ends = [
        Vec3::new(-far, Num::ZERO, -far),
        Vec3::new(far, Num::ZERO, far),
    ];
    let mut read = 0;
    let cost = grid.visit_along(ends[0], ends[1], Num::ZERO, |_| {
        read += 1;
        ControlFlow::Break(())
    });
    assert_eq!((read, cost.bodies, cost.broke), (1, 1, true));
    // An empty grid costs nothing.
    let none = BodyGrid::<(), u64>::default();
    assert_eq!(
        along(&none, ends[0], ends[1], Num::ONE),
        (Vec::new(), Visited::default())
    );
}

#[test]
fn a_line_across_a_lattice_costs_by_its_length() {
    // 4,096 circles of 1 m on a lattice of 4 m, 64 by 64, from the origin: cells of 2 m, and
    // the diagonal from (0, 0) to (256, 256) at a reach of 1 m lies within 2 m, the reach and
    // the widest bound, of the centers it may meet. Each of its 131 rows, from −1 to 129, spans
    // the 6 columns from two below its own to three above; a lattice row is every second row,
    // from 0 to 126, and holds a circle in every second column, so 3 of the 6, but the first
    // row, with no column −2, and the last, with no column 128: 64 × 3 − 2 bodies, in the 64
    // rows that hold some.
    let mut ids = 0;
    let mut lattice = Vec::new();
    for row in 0..64 {
        for column in 0..64 {
            lattice.push(placed(&mut ids, [column * 40, row * 40], 10));
        }
    }
    let mut grid = BodyGrid::default();
    grid.rebuild(lattice);
    let end = Num::from_int(256).unwrap();
    let diagonal = [Vec3::ZERO, Vec3::new(end, Num::ZERO, end)];
    let (got, cost) = along(&grid, diagonal[0], diagonal[1], Num::ONE);
    assert_eq!((got.len(), cost.rows), (190, 64));
    // The box round the diagonal holds every body.
    assert_eq!(visited(&grid, [0, 0], [2560, 2560]).len(), 4096);
    // The other diagonal, whose `x` falls as its `z` grows from 256, where the lattice ends at
    // 252, finds column 126 alone in the first row and two columns in the next: three fewer
    // than every row's three. Each diagonal read from its far end costs the same.
    let anti = [
        Vec3::new(end, Num::ZERO, Num::ZERO),
        Vec3::new(Num::ZERO, Num::ZERO, end),
    ];
    for ([from, to], met) in [(diagonal, 190), (anti, 189)] {
        let (there, cost) = along(&grid, from, to, Num::ONE);
        let (back, back_cost) = along(&grid, to, from, Num::ONE);
        assert_eq!((there.len(), cost.rows), (met, 64));
        assert_eq!((&there, cost), (&back, back_cost));
    }
    // A line along a row, of no extent in `z`, spans its ends' columns in each row within
    // 2 m of it: z = 8 m meets rows 3 to 5, of which row 4 holds the lattice's 64.
    let along_row = [
        Vec3::new(Num::ZERO, Num::ZERO, Num::from_int(8).unwrap()),
        Vec3::new(end, Num::ZERO, Num::from_int(8).unwrap()),
    ];
    let (got, cost) = along(&grid, along_row[0], along_row[1], Num::ONE);
    assert_eq!((got.len(), cost.rows), (64, 1));
}
