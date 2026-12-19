use campfire_math::SplitMix64;

use super::*;

/// The cells `Grid::touches` visits from `from` to `to`, each column's rows found by dividing
/// its span's ends, as the walk did before it carried its quotient.
fn touched_by_division(grid: &Grid, from: Vec3, to: Vec3) -> Vec<usize> {
    let min = grid.bounds.min().map(|axis| i128::from(axis.to_bits()));
    let ground = |position: Vec3| {
        [
            i128::from(position.x.to_bits()) - min[0],
            i128::from(position.z.to_bits()) - min[1],
        ]
    };
    let (mut a, mut b) = (ground(from), ground(to));
    if a[0] > b[0] {
        (a, b) = (b, a);
    }
    let cell = i128::from(grid.cell.to_bits());
    let last = |axis: usize| i128::from(grid.size[axis]) - 1;
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let mut cells = Vec::new();
    for column in
        (Rounding::Ceiling.divide(a[0], cell) - 1).max(0)..=b[0].div_euclid(cell).min(last(0))
    {
        let (z_low, z_high, scale) = if dx == 0 {
            (a[1].min(b[1]), a[1].max(b[1]), cell)
        } else {
            let at = |x: i128| a[1] * dx + (x - a[0]) * dz;
            let start = at(a[0].max(column * cell));
            let end = at(b[0].min((column + 1) * cell));
            (start.min(end), start.max(end), dx * cell)
        };
        for row in (Rounding::Ceiling.divide(z_low, scale) - 1).max(0)
            ..=z_high.div_euclid(scale).min(last(1))
        {
            let at = row * i128::from(grid.size[0]) + column;
            cells.push(usize::try_from(at).unwrap());
        }
    }
    cells
}

#[test]
fn a_grid_covers_its_rectangle_in_whole_cells_and_reveals_exactly() {
    // 1 m cells over (−2, −1) to (2, 1.5): 4 along x, 3 along z, the last row half outside.
    let half = Num::HALF;
    let bounds = Bounds::new(
        [Num::int(-2), Num::int(-1)],
        [Num::int(2), Num::int(1) + half],
    )
    .unwrap();
    let grid = Grid::new(Num::int(1), bounds).unwrap();
    assert_eq!(grid.cells(), 12);
    // Cell (2, 1) is x from 0 to 1, z from 0 to 1: number 1 × 4 + 2 = 6.
    assert_eq!(grid.cell_of(Vec3::from((0, 0, 0))), Some(6));
    assert_eq!(
        grid.cell_of(Vec3::from((
            Num::int(1) - Num::EPSILON,
            0,
            Num::int(1) - Num::EPSILON
        ))),
        Some(6)
    );
    assert_eq!(grid.cell_of(Vec3::from((-2, 0, -1))), Some(0));
    // On the max edges: x = 2 ends cell column 3, the last, so (2, 0) is in 1 × 4 + 3 = 7;
    // z = 1.5 is inside row 2, so (0, 1.5) is in 2 × 4 + 2 = 10, and the corner in 11.
    let edges = [
        Vec3::from((2, 0, 0)),
        Vec3::from((0, 0, Num::int(1) + half)),
        Vec3::from((2, 0, Num::int(1) + half)),
    ];
    assert_eq!(
        edges.map(|position| grid.cell_of(position)),
        [Some(7), Some(10), Some(11)]
    );
    // Outside the bounds, even within the last row's cells, which reach z = 2.
    let off = [
        Vec3::from((Num::int(2) + Num::EPSILON, 0, 0)),
        Vec3::from((Num::int(-2) - Num::EPSILON, 0, 0)),
        Vec3::from((0, 0, Num::int(1) + half + Num::EPSILON)),
    ];
    assert_eq!(
        off.map(|position| grid.cell_of(position)),
        [None, None, None]
    );
    // The corners' grid holds the same 4 × 3 cells, each centered on the low corner of this
    // one's: cell 6's center (0.5, 0.5) becomes (0, 0), and (0, 0) lies in its cell 11, whose
    // square runs from (0.5, 0.5).
    let corners = grid.corners();
    assert_eq!([corners.columns(), corners.rows()], [4, 3]);
    assert_eq!(corners.center(6, Num::ZERO), Vec3::from((0, 0, 0)));
    assert_eq!(corners.cell_of(Vec3::from((0, 0, 0))), Some(6));
    assert_eq!(corners.cell_of(Vec3::from((half, 0, half))), Some(11));

    // From (0, 0) the nearest centers, (±0.5, ±0.5), are √0.5 ≈ 0.707 m away, the next
    // ones, such as (1.5, 0.5), √2.5 ≈ 1.58 m. A radius of 1.5 reaches only the four.
    let reveal = |radius: Num| {
        let mut cells = Vec::new();
        grid.spans_within(Vec3::from((0, 0, 0)), radius, |span| cells.extend(span));
        cells
    };
    assert_eq!(reveal(Num::int(1) + half), [1, 2, 5, 6]);
    // A radius of 1.59 reaches the centers √2.5 ≈ 1.581 away too: the ring around the four,
    // less the cells off the grid and the corners, √4.5 away.
    let reach = Num::from_bits((159 << 24) / 100);
    assert_eq!(reveal(reach), [0, 1, 2, 3, 4, 5, 6, 7, 9, 10]);
    assert!(reveal(Num::ZERO).is_empty());
    // A radius past every center, the largest number among them, reveals every cell: the
    // reach stops at 8 bounds before it doubles.
    let every: Vec<usize> = (0..grid.cells()).collect();
    assert_eq!(reveal(Num::MAX), every);
    assert_eq!(reveal(Vec3::BOUND), every);

    // Against each cell's center tested alone, in halves of a bit, from points on and off
    // the grid, on cell lines and between them, with radii that end on centers and between.
    let quarter = Num::QUARTER;
    let twice = |value: Num| 2 * i128::from(value.to_bits());
    for x in -12..12 {
        for z in -8..10 {
            let position = Vec3::from((quarter * x, 0, quarter * z));
            for radius in [0, 1, 2, 3, 5, 6, 7, 9, 12, 20].map(|r| quarter * r) {
                // Within the radius, and strictly closer than it.
                for strict in [false, true] {
                    let mut spans = Vec::new();
                    if strict {
                        grid.spans_closer(position, radius, |span| spans.extend(span));
                    } else {
                        grid.spans_within(position, radius, |span| spans.extend(span));
                    }
                    let alone: Vec<usize> = (0..grid.cells())
                        .filter(|&cell| {
                            let center = |index: usize, axis: usize| {
                                twice(grid.bounds.min()[axis])
                                    + i128::from(grid.cell.to_bits()) * (2 * index as i128 + 1)
                            };
                            let dx = twice(position.x) - center(cell % 4, 0);
                            let dz = twice(position.z) - center(cell / 4, 1);
                            let square = dx * dx + dz * dz;
                            let reach = twice(radius) * twice(radius);
                            if strict {
                                square < reach
                            } else {
                                square <= reach
                            }
                        })
                        .collect();
                    assert_eq!(spans, alone, "{x} {z} {radius:?} {strict}");
                }
            }
        }
    }

    // 2048 × 2049 cells are more than 2²² = 2048 × 2048.
    let wide = Bounds::new([Num::int(0), Num::int(0)], [Num::int(2048), Num::int(2049)]).unwrap();
    let square = Bounds::new([Num::int(0), Num::int(0)], [Num::int(2048), Num::int(2048)]).unwrap();
    assert_eq!(
        Grid::new(Num::int(1), square).map(|grid| grid.cells()),
        Some(1 << 22)
    );
    for (cell, bounds) in [
        (Num::ZERO, bounds),
        (Vec3::BOUND + Num::EPSILON, bounds),
        (Num::int(1), wide),
    ] {
        assert_eq!(Grid::new(cell, bounds), None, "{cell:?} {bounds:?}");
    }
}

#[test]
fn the_rows_in_lanes_are_the_rows_one_by_one() {
    // The 3v3's map, (−48, −68) to (48, 68), in the fog's 1 m cells and the pathing grid's half
    // meters. Discs centered on and off the grid, on cell lines and between, of radii from 0 to
    // the gate's last, within and strictly closer; and the gate's edges.
    let bounds = Bounds::new([Num::int(-48), Num::int(-68)], [Num::int(48), Num::int(68)]).unwrap();
    let mut words = SplitMix64::new(0x5EED);
    for cell in [Num::ONE, Num::HALF] {
        let grid = Grid::new(cell, bounds).unwrap();
        let bits = cell.to_bits();
        // A reach of 2·radius halves fits while 2·radius + 8·cell < 2³¹.
        let widest = (1 << 30) - 4 * bits - 1;
        let rows_of = |radius: i64| {
            grid.disc_rows(Vec3::from((0, 0, 0)), Num::from_bits(radius), DiscEdge::In)
        };
        assert!(rows_of(widest).fit_lanes(bits));
        assert!(!rows_of(widest + 1).fit_lanes(bits));
        let runs = |rows: &Rows, lanes: bool| {
            let mut runs = Vec::new();
            let mut keep = |run: Range<usize>| runs.push(run);
            if lanes {
                grid.rows_in_lanes(rows, &mut keep);
            } else {
                grid.rows_one_by_one(rows, &mut keep);
            }
            runs
        };
        let span = 120 * Num::ONE.to_bits().cast_unsigned();
        for case in 0..4000_u64 {
            let mut point = || {
                let along = (words.next_u64() % span).cast_signed() - 60 * Num::ONE.to_bits();
                // One case in three on a line between cells or through their centers.
                if case % 3 == 0 {
                    along - along % (bits / 2)
                } else {
                    along
                }
            };
            let position = Vec3::from((Num::from_bits(point()), 0, Num::from_bits(point())));
            let radius = match case % 4 {
                0 => widest - (words.next_u64() % 4).cast_signed(),
                1 => (words.next_u64() % (4 * Num::ONE.to_bits().cast_unsigned())).cast_signed(),
                _ => (words.next_u64() % widest.cast_unsigned()).cast_signed(),
            };
            for edge in [DiscEdge::In, DiscEdge::Out] {
                let rows = grid.disc_rows(position, Num::from_bits(radius), edge);
                assert!(rows.fit_lanes(bits));
                assert_eq!(
                    runs(&rows, true),
                    runs(&rows, false),
                    "{position:?} {radius} {edge:?}"
                );
            }
        }
    }
}

#[test]
fn a_segment_touches_the_cells_whose_closed_squares_it_meets() {
    // 1 m cells over (0, 0) to (4, 4), numbered 4 × row + column; points in halves of a meter.
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(4); 2]).unwrap();
    let grid = Grid::new(Num::ONE, bounds).unwrap();
    let half = |value: i64| Num::HALF * value;
    let touched = |from: [i64; 2], to: [i64; 2]| {
        let mut cells = Vec::new();
        let point = |[x, z]: [i64; 2]| Vec3::from((half(x), 0, half(z)));
        grid.touches(point(from), point(to), |cell| {
            cells.push(cell);
            false
        });
        cells
    };
    // Along row 0's middle from column 0 to 2.
    assert_eq!(touched([1, 1], [5, 1]), [0, 1, 2]);
    // A diagonal through the corners (1, 1) and (2, 2), column by column: each corner touches the
    // four cells round it.
    assert_eq!(touched([1, 1], [5, 5]), [0, 4, 1, 5, 9, 6, 10]);
    // Up the line x = 2 between columns 1 and 2, from z = 0.5 to 1.5.
    assert_eq!(touched([4, 1], [4, 3]), [1, 5, 2, 6]);
    // A point in a cell, and one on a corner.
    assert_eq!(touched([3, 3], [3, 3]), [5]);
    assert_eq!(touched([4, 4], [4, 4]), [5, 9, 6, 10]);
    // From (0.5, 0.5) to (3.5, 1.5), a third of a meter up a meter along: z is 2/3 at x = 1, 1
    // at x = 2, on the line between rows 0 and 1, and 4/3 at x = 3; either way round.
    assert_eq!(touched([1, 1], [7, 3]), [0, 1, 5, 2, 6, 7]);
    assert_eq!(touched([7, 3], [1, 1]), [0, 1, 5, 2, 6, 7]);
    // On grids of 1 m, half-meter and 0.3 m cells, whose last column and row reach past the
    // bounds, segments of every slope, on and off the lines between cells, and points, within
    // the grid and past each of its sides, visit the cells that dividing each column's span
    // gives, in its order.
    let mut words = SplitMix64::new(0x70C4);
    for cell in [
        Num::ONE,
        Num::HALF,
        Num::from_bits(Num::ONE.to_bits() * 3 / 10),
    ] {
        let bounds = Bounds::new([Num::int(-7), Num::int(-5)], [Num::int(9), Num::int(6)]).unwrap();
        let grid = Grid::new(cell, bounds).unwrap();
        let bits = cell.to_bits().cast_unsigned();
        for case in 0..2000 {
            let mut along = |low: i64, high: i64| {
                let span = (high - low).cast_unsigned() * Num::ONE.to_bits().cast_unsigned();
                let offset = words.next_u64() % (span + 1);
                // One point in four on a line between cells.
                let offset = if case % 4 == 0 {
                    offset - offset % bits
                } else {
                    offset
                };
                Num::int(low) + Num::from_bits(offset.cast_signed())
            };
            let from = Vec3::from((along(-12, 14), 0, along(-9, 10)));
            let to = match case % 5 {
                0 => from,
                1 => Vec3::from((from.x, 0, along(-5, 6))),
                _ => Vec3::from((along(-12, 14), 0, along(-9, 10))),
            };
            let mut cells = Vec::new();
            grid.touches(from, to, |cell| {
                cells.push(cell);
                false
            });
            assert_eq!(
                cells,
                touched_by_division(&grid, from, to),
                "{from:?} {to:?}"
            );
        }
    }

    // The visit ends at the first hit.
    let mut seen = 0;
    assert!(grid.touches(
        Vec3::from((half(1), 0, half(1))),
        Vec3::from((half(5), 0, half(1))),
        |cell| {
            seen += 1;
            cell == 1
        }
    ));
    assert_eq!(seen, 2);
}

/// The cells of `grid` that `test` keeps, from the runs `spans` gives, which must be in rows in
/// order, each run of one row, none empty.
fn from_runs(grid: &Grid, spans: impl FnOnce(&mut dyn FnMut(Range<usize>))) -> Vec<usize> {
    let mut cells = Vec::new();
    let mut last_row = None;
    spans(&mut |run| {
        assert!(!run.is_empty());
        let row = run.start / grid.columns();
        assert_eq!(
            (run.end - 1) / grid.columns(),
            row,
            "a run stays in its row"
        );
        assert!(
            last_row.is_none_or(|last| last < row),
            "one run a row, rows in order"
        );
        last_row = Some(row);
        cells.extend(run);
    });
    cells
}

#[test]
fn a_cell_disc_takes_the_rows_of_bresenhams_circle_round_its_cell_clipped_to_the_grid() {
    // 9 × 9 cells of 1 m. Radius 2: from x = 0, y = 2, d = −2, the steps take x 0 and 1 at y = 2,
    // 2 at y = 1 and 2 at y = 0, so rows of half widths 1, 2, 2, 2 and 1, 21 cells round the
    // center (4, 4).
    let grid = Grid::new(
        Num::ONE,
        Bounds::new([Num::ZERO; 2], [Num::int(9); 2]).unwrap(),
    )
    .unwrap();
    let mut widths = Vec::new();
    let disc = |center: [usize; 2], radius: u32, widths: &mut Vec<u32>| {
        from_runs(&grid, |reveal| {
            grid.cell_disc(center[1] * 9 + center[0], radius, widths, reveal);
        })
        .into_iter()
        .map(|cell| [cell % 9, cell / 9])
        .collect::<Vec<_>>()
    };
    let rows = |runs: &[(usize, Range<usize>)]| {
        runs.iter()
            .flat_map(|(z, xs)| xs.clone().map(move |x| [x, *z]))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        disc([4, 4], 2, &mut widths),
        rows(&[(2, 3..6), (3, 2..7), (4, 2..7), (5, 2..7), (6, 3..6)])
    );
    // Radius 1: from d = 0, x never rises, a column of 3; radius 0, the cell alone.
    assert_eq!(
        disc([4, 4], 1, &mut widths),
        rows(&[(3, 4..5), (4, 4..5), (5, 4..5)])
    );
    assert_eq!(disc([4, 4], 0, &mut widths), [[4, 4]]);
    // At the grid's corner the rows and columns off it are cut.
    assert_eq!(
        disc([0, 0], 2, &mut widths),
        rows(&[(0, 0..3), (1, 0..3), (2, 0..2)])
    );
}

#[test]
fn a_box_marks_exactly_the_cells_it_comes_closer_to_and_those_it_covers() {
    // Cells of 0.3 m over ±6 m, which puts centers at odd halves of a bit's grid; boxes at any
    // angle and place, some by the bounds' edge, every other one thin, down to the least size,
    // whose rows' runs may share no column or skip a row; reaches from 0: each run is a cell a
    // brute test of every cell keeps, and none is missed.
    let bounds = Bounds::new([Num::int(-6); 2], [Num::int(6); 2]).unwrap();
    let cell = Num::from_bits(3 * (1 << Num::FRAC_BITS) / 10);
    let grid = Grid::new(cell, bounds).unwrap();
    let mut words = SplitMix64::new(0xB0E5);
    let mut draw =
        |low: i64, span: i64| low + i64::try_from(words.next_u64() % span.cast_unsigned()).unwrap();
    let one = Num::ONE.to_bits();
    let (mut marked, mut covered) = (0, 0);
    for round in 0..80 {
        let narrow = if round % 2 == 1 {
            draw(BodyBox::MIN_SIZE.to_bits(), one / 16)
        } else {
            draw(one / 4, 4 * one)
        };
        let size = [narrow, draw(one / 4, 4 * one)].map(Num::from_bits);
        let body = BodyBox::new(size, Num::from_bits(draw(0, 360 * one))).unwrap();
        let center = Vec3::from((
            Num::from_bits(draw(-6 * one, 12 * one)),
            0,
            Num::from_bits(draw(-6 * one, 12 * one)),
        ));
        let reach = Num::from_bits(if round % 4 == 1 { 0 } else { draw(0, one) });
        let off = |cell: usize| grid.center_twice(cell) - halves::ground(center);
        let closer = from_runs(&grid, |mark| {
            grid.box_spans_closer(center, &body, reach, mark);
        });
        let expected: Vec<usize> = (0..grid.cells())
            .filter(|&cell| body.closer_twice(reach).holds_point(off(cell)))
            .collect();
        assert_eq!(closer, expected, "{body:?} at {center:?} within {reach:?}");
        let half = i128::from(cell.to_bits());
        let covers = from_runs(&grid, |mark| grid.box_covers(center, &body, mark));
        let expected: Vec<usize> = (0..grid.cells())
            .filter(|&cell| body.overlaps_square_twice(half)(off(cell)))
            .collect();
        assert_eq!(covers, expected, "{body:?} at {center:?}");
        let disc = Num::from_bits(draw(0, 3 * one));
        let disc_covers = from_runs(&grid, |mark| grid.disc_covers(center, disc, mark));
        // A square's nearest point to the disc's center is the center clamped to it.
        let expected: Vec<usize> = (0..grid.cells())
            .filter(|&cell| {
                let [x, z] = off(cell).to_array().map(|at| (at.abs() - half).max(0));
                x * x + z * z < halves::of(disc).pow(2)
            })
            .collect();
        assert_eq!(disc_covers, expected, "a disc of {disc:?} at {center:?}");
        covered += disc_covers.len();
        marked += closer.len();
        covered += covers.len();
    }
    assert!(marked > 1000 && covered > 1000, "{marked} {covered}");
}

#[test]
fn a_grid_lists_the_cells_whose_centers_lie_inside_a_polygon_or_on_its_edge() {
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(4); 2]).unwrap();
    let cells = |polygon: &Polygon, cell: Num| {
        let grid = Grid::new(cell, bounds).unwrap();
        let mut held = Vec::new();
        grid.polygon_cells(polygon, |cell| held.push(cell));
        held
    };
    // The triangle (0, 0), (4, 0), (0, 4) holds x + z ≤ 4. Its 1 m cells' centers are at
    // (i + ½, j + ½), held when i + j ≤ 3, those with i + j = 3 on the long edge: numbered 4j + i.
    let triangle = Polygon::new([[0, 0], [4, 0], [0, 4]].map(|point| point.map(Num::int))).unwrap();
    assert_eq!(cells(&triangle, Num::ONE), [0, 1, 2, 3, 4, 5, 6, 8, 9, 12]);
    // Half-meter cells, centers at ((i + ½) / 2, (j + ½) / 2), held when i + j ≤ 7: 8 + 7 + … + 1.
    let half: Vec<usize> = (0..64).filter(|cell| cell % 8 + cell / 8 <= 7).collect();
    assert_eq!(half.len(), 36);
    assert_eq!(cells(&triangle, Num::HALF), half);
    // The box from (1, 1) to (3, 3): 1 m centers at 1.5 and 2.5 are inside, 0.5 and 3.5 out; half
    // meter centers from 1.25 to 2.75, columns and rows 2 to 5; 2 m centers at 1 and 3, on its
    // corners, all four.
    let square =
        Polygon::new([[1, 1], [3, 1], [3, 3], [1, 3]].map(|point| point.map(Num::int))).unwrap();
    assert_eq!(cells(&square, Num::ONE), [5, 6, 9, 10]);
    let middle: Vec<usize> = (2..=5)
        .flat_map(|row| (2..=5).map(move |column| row * 8 + column))
        .collect();
    assert_eq!(cells(&square, Num::HALF), middle);
    assert_eq!(cells(&square, Num::int(2)), [0, 1, 2, 3]);
}

#[test]
fn the_runs_that_changed_are_the_cells_of_one_and_not_the_other() {
    // Cells of 1 m over 10 by 4 m, 10 a row. Row 0 goes from 0..3 to 1..4: 0 is lost and 3
    // gained; row 1 holds 10..13 only before, row 2 20..22 only after.
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(10), Num::int(4)]).unwrap();
    let grid = Grid::new(Num::ONE, bounds).unwrap();
    let changed = |was: &[Range<usize>], is: &[Range<usize>]| {
        let mut runs = Vec::new();
        grid.changed_runs(was, is, |cells, how| runs.push((cells, how)));
        runs
    };
    assert_eq!(
        changed(&[0..3, 10..13], &[1..4, 20..22]),
        [
            (0..1, RunChange::Lost),
            (3..4, RunChange::Gained),
            (10..13, RunChange::Lost),
            (20..22, RunChange::Gained),
        ]
    );
    // A run inside another loses or gains both its ends; the same runs change nothing.
    assert_eq!(
        changed(&[0..10, 30..31], &[2..5, 30..31]),
        [(0..2, RunChange::Lost), (5..10, RunChange::Lost)]
    );
    assert_eq!(
        changed(&[2..5, 30..31], &[0..10, 30..31]),
        [(0..2, RunChange::Gained), (5..10, RunChange::Gained)]
    );
    assert_eq!(changed(&[0..3, 11..14], &[0..3, 11..14]), []);
    assert_eq!(changed(&[], &[]), []);

    // Discs on cells of 0.25 m over ±6 m: the same, moved within their rows, a row up, grown, and
    // apart; the lost cells are exactly the first's not in the second, the gained the second's
    // not in the first, each once.
    let edge = Num::int(6);
    let grid = Grid::new(Num::ONE / 4, Bounds::new([-edge; 2], [edge; 2]).unwrap()).unwrap();
    let at = |x: Num, z: Num| Vec3::new(x, Num::ZERO, z);
    let start = at(Num::ONE / 10, Num::ZERO);
    let radius = Num::int(3) / 2;
    let discs = [
        (start, radius),
        (at(Num::int(3) / 5, Num::ZERO), radius),
        (at(Num::ONE / 10, Num::ONE / 4), radius),
        (start, Num::int(5) / 2),
        (at(Num::int(4), Num::int(-3)), radius),
    ];
    let runs = |(position, radius): (Vec3, Num)| {
        let mut runs = Vec::new();
        grid.spans_within(position, radius, |run| runs.push(run));
        runs
    };
    let was = runs((start, radius));
    let old: Vec<usize> = was.iter().cloned().flatten().collect();
    for disc in discs {
        let is = runs(disc);
        let new: Vec<usize> = is.iter().cloned().flatten().collect();
        let (mut lost, mut gained) = (Vec::new(), Vec::new());
        grid.changed_runs(&was, &is, |cells, how| match how {
            RunChange::Lost => lost.extend(cells),
            RunChange::Gained => gained.extend(cells),
        });
        let only = |of: &[usize], not: &[usize]| -> Vec<usize> {
            of.iter()
                .copied()
                .filter(|cell| !not.contains(cell))
                .collect()
        };
        assert_eq!(lost, only(&old, &new));
        assert_eq!(gained, only(&new, &old));
        assert_eq!(
            lost.is_empty() && gained.is_empty(),
            disc == (start, radius)
        );
    }
}

/// The cells an area covers are those its inside shares a point with: 1 m cells over (−2, −2) to
/// (2, 2), 4 a side, cells 0 to 15.
#[test]
fn a_grid_spans_the_cells_an_area_covers() {
    let area = |min: [Num; 2], max: [Num; 2]| Bounds::new(min, max).unwrap();
    let int = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let grid = Grid::new(Num::ONE, area(int(-2, -2), int(2, 2))).unwrap();
    let cells = |area: Bounds| grid.span_of(area).runs().flatten().collect::<Vec<_>>();
    // Whole cells touch those beside them, which are not counted.
    assert_eq!(cells(area(int(-1, -1), int(1, 1))), [5, 6, 9, 10]);
    // A part of a cell covers it: x −0.5 to 0.5 lies in columns 1 and 2, z 0 to 1.5 in rows 2, 3.
    let part = area([-Num::HALF, Num::ZERO], [Num::HALF, Num::HALF * 3]);
    assert_eq!(cells(part), [9, 10, 13, 14]);
    // Past the grid, the cells on it; off it, none.
    assert_eq!(cells(Bounds::WORLD).len(), 16);
    assert_eq!(cells(area(int(1, -9), int(9, -1))), [3]);
    assert!(cells(area(int(2, -2), int(9, 2))).is_empty());
    assert!(cells(area(int(-9, -9), int(-2, 9))).is_empty());
}
