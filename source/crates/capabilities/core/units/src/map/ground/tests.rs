use campfire_geometry::internals::KernelScene;
use campfire_geometry::{BodyBox, Radius};

use super::*;
use crate::map::lowered_samples::LoweredSamples;

/// `tenths` of a meter.
fn m(tenths: i64) -> Num {
    Num::from_int(tenths).unwrap() / 10
}

/// 3 × 3 samples 10 m apart, a step of 0.625 m, the first at `x = −10`, `z = −20`: the sample
/// `[u, v]` lies at `x = −10 + 10u`, `z = −20 + 10v`. Its heights, in steps and in meters:
///
/// ```text
/// v = 0:  0 16 32    0 10 20
/// v = 1:  0 16 32    0 10 20
/// v = 2:  0  0  0    0  0  0
/// ```
fn slope() -> HeightGrid {
    let step = Num::from_bits(5 << (Num::FRAC_BITS - 3));
    let samples = vec![0, 16, 32, 0, 16, 32, 0, 0, 0];
    HeightGrid::new([m(-100), m(-200)], m(100), step, 3, samples).unwrap()
}

/// 5 × 5 samples 10 m apart from the origin, a step of 1 m, all at 0 but the sample `[2, 1]` at
/// 100 m and `[4, 4]` at 7 m.
fn spike() -> HeightGrid {
    let mut samples = vec![0; 25];
    samples[5 + 2] = 100;
    samples[4 * 5 + 4] = 7;
    HeightGrid::new([Num::ZERO; 2], m(100), Num::ONE, 5, samples).unwrap()
}

#[test]
fn a_height_lies_on_the_triangle_of_the_maps_split_and_the_grids_edge_runs_on_past_it() {
    let at = |split, x, z| {
        let ground = Ground::new(slope(), split, None).unwrap();
        ground.height(m(x), m(z))
    };
    let [zero_two, one_three] = [CellSplit::ZeroTwo, CellSplit::OneThree];
    // The cell of column 0 and row 1 has corners of 0, 10, 0 and 0 m. At (−5, −7.5), its
    // fractions 0.5 and 0.25: split from corner 0 to 2, the lower triangle, 0 + 0.5 · 10 + 0.25 ·
    // (0 − 10) = 2.5; split from 1 to 3, the triangle of corner 0, 0 + 0.5 · 10 + 0.25 · 0 = 5.
    assert_eq!(at(zero_two, -50, -75), m(25));
    assert_eq!(at(one_three, -50, -75), m(50));
    // At (−2.5, −2.5), fractions 0.75 and 0.75: on the diagonal from 0 to 2, 0 + 7.5 + 0.75 · (0 −
    // 10) = 0; past the diagonal from 1 to 3, 0 + 0.25 · 0 + 0.25 · (10 − 0) = 2.5.
    assert_eq!(at(zero_two, -25, -25), Num::ZERO);
    assert_eq!(at(one_three, -25, -25), m(25));
    // On a sample, its height on either split: `[1, 1]`, at (0, −10), 10 m.
    assert_eq!(at(zero_two, 0, -100), m(100));
    assert_eq!(at(one_three, 0, -100), m(100));
    // Past the grid, the nearest point of its edge: east of it at `v = 1.5`, halfway from `[2,
    // 1]`'s 20 m to `[2, 2]`'s 0; beyond a corner, the corner's sample.
    assert_eq!(at(zero_two, 1000, -50), m(100));
    assert_eq!(at(one_three, 1000, -50), m(100));
    assert_eq!(at(zero_two, 1000, -1000), m(200));
    assert_eq!(at(zero_two, -1000, 1000), Num::ZERO);
    // A flat ground is at 0 everywhere.
    assert_eq!(Ground::default().height(m(5), m(-5)), Num::ZERO);
}

#[test]
fn a_height_rounds_once_to_the_nearest_even_bit() {
    // 2 × 2 samples 10 m apart, a step of 0.625 m, the sample `[1, 0]` one step up: on the row of
    // `z = 0`, the height at `x` bits is 0.625 · x ÷ 10 = x ÷ 16 bits. 1 bit gives 0.0625, 8 the
    // tie 0.5, 9 0.5625, 24 the tie 1.5 and 40 the tie 2.5: 0, 0, 1, 2 and 2.
    let step = Num::from_bits(5 << (Num::FRAC_BITS - 3));
    let grid = HeightGrid::new([Num::ZERO; 2], m(100), step, 2, vec![0, 1, 0, 0]).unwrap();
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    let heights = [1, 8, 9, 24, 40].map(|bits| ground.height(Num::from_bits(bits), Num::ZERO));
    assert_eq!(heights, [0, 0, 1, 2, 2].map(Num::from_bits));
}

#[test]
fn a_line_clears_the_ground_unless_a_cell_it_crosses_rises_past_it_by_more_than_the_slack() {
    // 6 × 3 samples 10 m apart from the origin, a step of 1 m, the column 3 at 20 m: the cells
    // `[2, j]` and `[3, j]`, of the samples 2 to 3 and 3 to 4, have a corner of 20 m.
    let mut samples = vec![0; 18];
    for row in 0..3 {
        samples[row * 6 + 3] = 20;
    }
    let grid = HeightGrid::new([Num::ZERO; 2], m(100), Num::ONE, 6, samples).unwrap();
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    let slack = m(5);
    let clear = |from: [i64; 3], to: [i64; 3]| {
        let [from, to] = [from, to].map(|[x, y, z]| Vec3::new(m(x), m(y), m(z)));
        ground.clear_line(from, to, slack)
    };
    // From the cell `[0, 0]` to `[4, 0]`, 4 steps, the cells 0 to 3: level at 19.5 m, the ridge's
    // 20 m is 0.5 above it, no more than the slack; at 19.4 m it is 0.6 above, and fails.
    assert!(clear([50, 195, 50], [450, 195, 50]));
    assert!(!clear([50, 194, 50], [450, 194, 50]));
    // Climbing from 0 to 40 m, 10 a step, it is at 20 m over the cell 2, clear; climbing to 38
    // m, 9.5 a step, at 19 m there, 1 m under the ridge, it fails.
    assert!(clear([50, 0, 50], [450, 400, 50]));
    assert!(!clear([50, 0, 50], [450, 380, 50]));
    // The last cell is not tested: at 0 m, a line to the cell 2 clears, one to the cell 3 fails
    // over the cell 2, and so does one back from the cell 3, the ridge's own.
    assert!(clear([50, 0, 50], [250, 0, 50]));
    assert!(!clear([50, 0, 50], [350, 0, 50]));
    assert!(!clear([350, 0, 50], [50, 0, 50]));
    // The walk ends at the first cell off the grid: from the cell −2 it ends at once, clear,
    // and from the cell 5, past the last of the 5 cells on x, too.
    assert!(clear([-150, 0, 50], [450, 0, 50]));
    assert!(clear([550, 0, 50], [50, 0, 50]));
    // A line within one cell takes no step, and a flat ground clears every line.
    assert!(clear([310, 0, 50], [390, 0, 50]));
    let far = Vec3::new(m(450), Num::ZERO, m(50));
    assert!(Ground::default().clear_line(Vec3::ZERO, far, Num::ZERO));
}

#[test]
fn the_walk_takes_bresenhams_cells_from_the_first_to_the_last() {
    let clipped = |start, end, counts| {
        let mut cells = Vec::new();
        Ground::walk(start, end, counts, |at| cells.push(at));
        cells
    };
    let walked = |start, end| clipped(start, end, [i64::MAX; 2]);
    // Shallow, x the major axis: the numerator starts at 3 / 2 = 1 and steps y as it reaches 3.
    assert_eq!(walked([0, 0], [3, 1]), [[0, 0], [1, 0], [2, 1], [3, 1]]);
    // Steep, y the major axis, by the same rule.
    assert_eq!(walked([0, 0], [1, 3]), [[0, 0], [0, 1], [1, 2], [1, 3]]);
    // Toward −x it is the shallow walk reversed, and toward −z its mirror.
    assert_eq!(walked([3, 1], [0, 0]), [[3, 1], [2, 1], [1, 0], [0, 0]]);
    assert_eq!(walked([0, 1], [3, 0]), [[0, 1], [1, 1], [2, 0], [3, 0]]);
    // A diagonal steps both axes each time, and one cell is itself.
    assert_eq!(walked([0, 0], [2, 2]), [[0, 0], [1, 1], [2, 2]]);
    assert_eq!(walked([2, 2], [2, 2]), [[2, 2]]);

    // Clipped to the major indices `0..counts`, a walk is the same cells, those outside left:
    // shallow over x `0..2`, steep over z `1..3` after its shift, and reversed over x `1..3`.
    let within = |cells: Vec<[i64; 2]>, axis: usize, range: Range<i64>| {
        cells
            .into_iter()
            .filter(|cell| range.contains(&cell[axis]))
            .collect::<Vec<_>>()
    };
    for (start, end, counts, major) in [
        ([-2, 0], [5, 3], [2, 9], 0),
        ([0, -1], [3, 6], [9, 3], 1),
        ([6, 2], [-1, 0], [3, 9], 0),
    ] {
        let unclipped = |shift: [i64; 2]| {
            let moved = |at: [i64; 2]| [at[0] + shift[0], at[1] + shift[1]];
            walked(moved(start), moved(end))
                .into_iter()
                .map(|at| [at[0] - shift[0], at[1] - shift[1]])
                .collect()
        };
        let expected = within(unclipped([10, 10]), major, 0..counts[major]);
        assert_eq!(
            clipped(start, end, counts),
            expected,
            "{start:?} to {end:?}"
        );
        assert!(!expected.is_empty());
    }
    // A line across the world over cells of one bit visits only the cells it can meet: 2⁴⁵ steps
    // long, it takes the 2 of `0..2`.
    let far = 1 << 45;
    assert_eq!(clipped([-far, 0], [far, 0], [2, 1]), [[0, 0], [1, 0]]);
}

#[test]
fn a_line_meets_the_highest_of_the_coarse_cells_it_crosses() {
    // With no span, the coarse cells are the grid's own: the cell `[i, j]` holds the samples `i`
    // to `i + 1` and `j` to `j + 1`, so the spike `[2, 1]` lies in the cells `[1, 0]`, `[2, 0]`,
    // `[1, 1]` and `[2, 1]`.
    let ground = Ground::new(spike(), CellSplit::ZeroTwo, None).unwrap();
    let along = |a: [i64; 2], b: [i64; 2]| ground.highest_along(a.map(m), b.map(m));
    // From the cell `[0, 0]` to `[3, 1]`: through `[1, 0]`, so 100 m.
    assert_eq!(along([50, 50], [350, 150]), Some(m(1000)));
    // From `[0, 0]` to `[1, 3]`, steep: `[0, 1]` and `[1, 2]`, which miss it, so 0.
    assert_eq!(along([50, 50], [150, 350]), Some(Num::ZERO));
    // From `[−2, 1]`, off the cells, to `[1, 1]`: the cells off them skipped, `[1, 1]` meets it;
    // a line off every cell meets none.
    assert_eq!(along([-150, 150], [150, 150]), Some(m(1000)));
    assert_eq!(along([-500, -500], [-600, -500]), None);
    // A flat ground's highest is 0.
    assert_eq!(
        Ground::default().highest_along([Num::ZERO; 2], [m(10); 2]),
        Some(Num::ZERO)
    );

    // Cells of 20 m from (40, 40) toward (0, 0): the cell `[0, 0]` spans x and z 20 to 40, so it
    // holds the samples 2 to 4 of each axis, `[4, 4]` among them, 7 m; `[1, 0]` spans x 0 to 20
    // and z 20 to 40, 0; `[0, 1]` and `[1, 1]` hold the spike.
    let span = CoarseSpan {
        cell: m(200),
        from: [m(400); 2],
        to: [Num::ZERO; 2],
    };
    let mirrored = Ground::new(spike(), CellSplit::ZeroTwo, Some(span)).unwrap();
    let along = |a: [i64; 2], b: [i64; 2]| mirrored.highest_along(a.map(m), b.map(m));
    assert_eq!(along([350, 350], [250, 300]), Some(m(70)));
    // A point on a cell's edge lies in the cell it starts, counted from `from`: x = 20 is the
    // cell `[1, 0]`'s, x = 21 still `[0, 0]`'s.
    assert_eq!(along([200, 350], [200, 350]), Some(Num::ZERO));
    assert_eq!(along([210, 350], [210, 350]), Some(m(70)));
    assert_eq!(along([350, 350], [350, 50]), Some(m(1000)));

    // Cells of 10 m from (40, 40) toward (60, 60), past the grid's far corner at (40, 40): each
    // holds the samples of the grid's edge it clamps to, the corner `[4, 4]`'s 7 m.
    let span = CoarseSpan {
        cell: m(100),
        from: [m(400); 2],
        to: [m(600); 2],
    };
    let past = Ground::new(spike(), CellSplit::ZeroTwo, Some(span)).unwrap();
    assert_eq!(past.highest_along([m(550); 2], [m(550); 2]), Some(m(70)));
    assert_eq!(
        past.highest_along([m(450); 2], [m(550), m(450)]),
        Some(m(70))
    );
}

#[test]
fn coarse_cells_are_no_smaller_than_the_grids_cells_nor_more_than_its_samples() {
    let span = |cell: i64, from: [i64; 2], to: [i64; 2]| {
        let span = CoarseSpan {
            cell: m(cell),
            from: from.map(m),
            to: to.map(m),
        };
        Ground::new(spike(), CellSplit::ZeroTwo, Some(span)).err()
    };
    // The spike's grid has 25 samples: 5 × 5 cells of 10 m are as many, 6 × 5 more. A span may
    // reach past the grid, as from (−1, 0).
    assert_eq!(span(100, [0, 0], [500, 500]), None);
    assert_eq!(span(100, [-10, 0], [400, 400]), None);
    assert_eq!(
        span(100, [0, 0], [600, 500]),
        Some(GroundError::CoarseCount)
    );
    assert_eq!(span(50, [0, 0], [400, 400]), Some(GroundError::CoarseCell));
    assert_eq!(span(100, [0, 0], [0, 400]), Some(GroundError::CoarseSpan));
    // A span past the world's bound, 2²⁰ m, at an end or by its cell.
    let past = Vec3::BOUND + Num::ONE;
    let beyond = |cell: Num, to: [Num; 2]| {
        let span = CoarseSpan {
            cell,
            from: [Num::ZERO; 2],
            to,
        };
        Ground::new(spike(), CellSplit::ZeroTwo, Some(span)).err()
    };
    assert_eq!(
        beyond(m(100), [past, m(400)]),
        Some(GroundError::CoarseBound)
    );
    assert_eq!(beyond(past, [m(400); 2]), Some(GroundError::CoarseBound));
    assert_eq!(beyond(Vec3::BOUND, [m(400); 2]), None);
}

/// 5 × 5 samples 10 m apart from the origin, a step of 1 m, the sample `[u, v]` of index
/// `5v + u` at `x = 10u`, `z = 10v`, the one at `[2, 2]` of `center` steps:
///
/// ```text
/// v = 0:  9 9 9 9 9
/// v = 1:  9 4 6 8 9
/// v = 2:  9 4 c 8 9
/// v = 3:  9 4 6 8 9
/// v = 4:  9 9 9 9 2
/// ```
fn basin(center: u8) -> HeightGrid {
    let mut samples = vec![9; 25];
    for row in 1..4 {
        samples[row * 5 + 1..row * 5 + 4].copy_from_slice(&[4, 6, 8]);
    }
    samples[12] = center;
    samples[24] = 2;
    HeightGrid::new([Num::ZERO; 2], m(100), Num::ONE, 5, samples).unwrap()
}

/// The samples a building of `shape` at `x`, `z` lowers on `grid`, each `[index, height]`.
fn flattened(grid: HeightGrid, shape: Shape, [x, z]: [Num; 2]) -> Vec<[u32; 2]> {
    let ground = Ground::new(grid, CellSplit::ZeroTwo, None).unwrap();
    let mut pushed = Vec::new();
    ground.flatten(Vec3::new(x, Num::ZERO, z), shape, &mut pushed);
    let mut lowered = LoweredSamples::default();
    lowered.lower(&mut pushed);
    let sample = |sample: &LoweredSample| [sample.index, u32::from(sample.height)];
    lowered.iter().map(sample).collect()
}

#[test]
fn a_building_lowers_the_samples_under_it_and_their_neighbours_to_their_mean() {
    let boxed = |size: i64| Shape::Box(BodyBox::new([m(size); 2], Num::ZERO).unwrap());
    let circle = |radius: Num| Shape::Circle(Radius::new(radius).unwrap());
    let at = |x: i64, z: i64| [m(x), m(z)];
    let with = |flat: &[u32], height: u32| -> Vec<[u32; 2]> {
        flat.iter().map(|&index| [index, height]).collect()
    };
    // A box of 20 × 20 m at (20, 20) holds the 9 samples of `[1..=3, 1..=3]`, its edge's among
    // them, of 4, 6 and 8 on each row and 7 at its center: 55 ÷ 9 = 6.1, rounded half up 6,
    // below the 7 m at the center. Each sample of the grid neighbours one of them, and those
    // above 6 go down to it: the 9s but the corner's 2, the 8s and the 7.
    let lowered = [
        0, 1, 2, 3, 4, 5, 8, 9, 10, 12, 13, 14, 15, 18, 19, 20, 21, 22, 23,
    ];
    assert_eq!(
        flattened(basin(7), boxed(200), at(200, 200)),
        with(&lowered, 6)
    );
    // At 3 m at its center, 51 ÷ 9 = 5.7 rounds to 6, and the box goes no higher than its
    // center's floor, 3: all but the center and the corner go down to it.
    let all_but = (0..25).filter(|index| ![12, 24].contains(index));
    let below = all_but.map(|index| [index, 3]).collect::<Vec<_>>();
    assert_eq!(flattened(basin(3), boxed(200), at(200, 200)), below);
    // A circle holds only the samples closer than its radius: of 10 m at (20, 20), the center
    // alone, whose 8 neighbours go down to its 3 m; a bit wider, the 4 at 10 m too, 3, 4, 8, 6
    // and 6, 27 ÷ 5 = 5.4, to 5, which no center caps.
    let ring = [6, 7, 8, 11, 13, 16, 17, 18];
    assert_eq!(
        flattened(basin(3), circle(m(100)), at(200, 200)),
        with(&ring, 3)
    );
    let wider = m(100) + Num::EPSILON;
    let lowered = [1, 2, 3, 5, 7, 8, 9, 10, 13, 14, 15, 17, 18, 19, 21, 22, 23];
    assert_eq!(
        flattened(basin(3), circle(wider), at(200, 200)),
        with(&lowered, 5)
    );
    // A mean halfway between two steps rounds up: a circle of 6 m at (15, 20) holds the 4 and the
    // 3 at 5 m, 3.5, to 4.
    let halfway = flattened(basin(3), circle(m(60)), at(150, 200));
    assert!(
        halfway.iter().all(|&[_, height]| height == 4),
        "{halfway:?}"
    );
    assert_eq!(halfway.len(), 8);
    // At the grid's corner, a box of 10 × 10 m holds the 2 alone, and only its neighbours on the
    // grid go down to it: the 8 and the two 9s.
    assert_eq!(
        flattened(basin(7), boxed(100), at(400, 400)),
        with(&[18, 19, 23], 2)
    );
    // A box between the samples, and a flat ground, lower none.
    assert_eq!(
        flattened(basin(7), boxed(20), at(50, 50)),
        Vec::<[u32; 2]>::new()
    );
    let mut pushed = Vec::new();
    let center = Vec3::new(m(200), Num::ZERO, m(200));
    Ground::default().flatten(center, boxed(200), &mut pushed);
    assert_eq!(pushed, Vec::new());
}

#[test]
fn a_ground_lowered_in_steps_is_the_ground_built_of_its_lowered_samples() {
    // Over 6 × 6 samples 10 m apart from the origin, coarse cells of each kind: the grid's own;
    // of 20 m from (0, 0) toward (50, 50), the last row and column reaching 10 m past the grid;
    // of 20 m from (50, 50) toward (0, 0), each axis the other way; of 30 m from (−10, 50) toward
    // (50, −10), x one way and z the other, the first column starting 10 m before the grid; and of
    // 10 m from (50, 50) toward (70, 70), wholly past the grid, each holding its corner sample.
    let span = |cell: i64, from: [i64; 2], to: [i64; 2]| CoarseSpan {
        cell: m(cell),
        from: from.map(m),
        to: to.map(m),
    };
    let spans = [
        None,
        Some(span(200, [0, 0], [500, 500])),
        Some(span(200, [500, 500], [0, 0])),
        Some(span(300, [-100, 500], [500, -100])),
        Some(span(100, [500, 500], [700, 700])),
    ];
    let grid = |samples: Vec<u8>| HeightGrid::new([Num::ZERO; 2], m(100), Num::ONE, 6, samples);
    let mut scene = KernelScene::new(3);
    let height = |scene: &mut KernelScene| u8::try_from(scene.below(50)).unwrap();
    for _ in 0..20 {
        let mut samples: Vec<u8> = (0..36).map(|_| height(&mut scene)).collect();
        let mut grounds = spans.map(|span| {
            Ground::new(grid(samples.clone()).unwrap(), CellSplit::ZeroTwo, span).unwrap()
        });
        // Four steps of up to 8 samples each, some twice in a step, some no lower than they
        // stand, which stay.
        for _ in 0..4 {
            let lowered: Vec<LoweredSample> = (0..scene.below(9))
                .map(|_| LoweredSample {
                    index: u32::try_from(scene.below(36)).unwrap(),
                    height: height(&mut scene),
                })
                .collect();
            for sample in &lowered {
                let held = &mut samples[sample.index as usize];
                *held = (*held).min(sample.height);
            }
            for (ground, span) in grounds.iter_mut().zip(spans) {
                ground.lower(&lowered);
                let built = Ground::new(grid(samples.clone()).unwrap(), CellSplit::ZeroTwo, span);
                assert_eq!(*ground, built.unwrap(), "{span:?}");
            }
        }
    }
    let mut flat = Ground::default();
    flat.lower(&[]);
    assert_eq!(flat, Ground::default());
}
