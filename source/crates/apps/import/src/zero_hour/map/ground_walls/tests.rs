use super::*;

#[test]
fn cliffs_grow_a_ring_water_does_not_and_both_merge_row_by_row() {
    // 7 × 4 cells, cliffs at [1, 1] and [5, 1]: each grows over the 3 × 3 cells round it, so
    // rows 0 to 2 each hold the runs 0 to 2 and 4 to 6, two rectangles of three rows.
    let cells = |at: &[[usize; 2]]| {
        let mut cells = vec![false; 7 * 4];
        for &[x, y] in at {
            cells[y * 7 + x] = true;
        }
        cells
    };
    let at = |at: &[[usize; 2]]| GroundWalls::of(&cells(at), &cells(&[]), 7);
    let rect = |columns, rows| CellRect { columns, rows };
    assert_eq!(
        at(&[[1, 1], [5, 1]]).rects,
        [rect(0..=2, 0..=2), rect(4..=6, 0..=2)]
    );
    // A third at [3, 2] grows over columns 2 to 4 of rows 1 to 3: row 0 keeps its two runs,
    // rows 1 and 2 are one run of every column, and row 3 the run 2 to 4.
    let walls = at(&[[1, 1], [5, 1], [3, 2]]);
    assert_eq!(
        walls.rects,
        [
            rect(0..=2, 0..=0),
            rect(4..=6, 0..=0),
            rect(0..=6, 1..=2),
            rect(2..=4, 3..=3),
        ]
    );
    assert_eq!(at(&[]).rects, []);
    // Water at [3, 1] and [3, 3] grows none: it joins row 1's runs into one, and row 3 holds
    // its own cell.
    let wet = GroundWalls::of(&cells(&[[1, 1], [5, 1]]), &cells(&[[3, 1], [3, 3]]), 7);
    assert_eq!(
        wet.rects,
        [
            rect(0..=2, 0..=0),
            rect(4..=6, 0..=0),
            rect(0..=6, 1..=1),
            rect(0..=2, 2..=2),
            rect(4..=6, 2..=2),
            rect(3..=3, 3..=3),
        ]
    );

    // On a frame of 10 m cells of a border of 1: sample `x` lies at x −10 + 10 x and sample
    // `y` at z 10 − 10 y, so row `y`'s cells span z −10 y to 10 − 10 y. In bounds from
    // (−10, −30) to (40, 0), row 0's runs, z 0 to 10, lie wholly past them, so they are none;
    // the run of every column of rows 1 and 2, x −10 to 60 and z −20 to 0, is cut at x 40;
    // the run 2 to 4 of row 3 spans x 10 to 40 and z −30 to −20.
    let frame = CellFrame {
        border: 1,
        cell: Num::int(10),
    };
    let bounds = Bounds::new([Num::int(-10), Num::int(-30)], [Num::int(40), Num::int(0)]).unwrap();
    let square = |[x0, z0, x1, z1]: [i64; 4]| {
        [[x0, z0], [x1, z0], [x1, z1], [x0, z1]]
            .map(|[x, z]| MapPoint::Ground([Num::int(x), Num::int(z)]))
            .to_vec()
    };
    let points: Vec<_> = walls
        .walls(frame, bounds)
        .into_iter()
        .map(|wall| (wall.layer, wall.points))
        .collect();
    assert_eq!(
        points,
        [
            (None, square([-10, -20, 40, 0])),
            (None, square([10, -30, 40, -20])),
        ]
    );
}
