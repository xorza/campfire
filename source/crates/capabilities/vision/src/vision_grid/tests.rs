use campfire_geometry::Bounds;

use super::*;

/// The cells, `[column, row]`, a sight of `range` from `(x, z)` reveals on 10 × 10 cells of
/// 40 m from the origin, as the grid `looks`.
fn sight(looks: GridLooks, [x, z]: [i64; 2], range: i64) -> Vec<[usize; 2]> {
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(400); 2]).unwrap();
    let grid = Grid::new(Num::int(40), bounds).unwrap();
    let vision = VisionGrid {
        grid,
        looks,
        brush: BrushMap::new(&grid, &[]),
        teams: 1,
        shroud: false,
        neutral_in_fog: false,
    };
    let from = vision.look_from(Vec3::new(Num::int(x), Num::ZERO, Num::int(z)));
    let mut cells = Vec::new();
    vision.sight_runs(from, Num::int(range), &mut Vec::new(), |run| {
        cells.extend(run.map(|cell| [cell % 10, cell / 10]));
    });
    cells
}

/// By cells, a sight of 41 m is ⌈41 / 40⌉ = 2 cells: Bresenham's disc of radius 2 round the
/// cell (2, 2), wherever in it the seer stands; 40 m is 1 cell, a column of 3, and 0 m
/// reveals nothing. Exactly, 41 m from the cell's center, (100, 100), reaches the 4 centers
/// 40 m off and not the diagonal ones, 56.6 m off.
#[test]
fn a_grid_that_looks_by_cells_reveals_the_disc_of_the_seers_cell() {
    let disc: Vec<[usize; 2]> = [(0, 1..4), (1, 0..5), (2, 0..5), (3, 0..5), (4, 1..4)]
        .into_iter()
        .flat_map(|(row, columns)| columns.map(move |column| [column, row]))
        .collect();
    assert_eq!(sight(GridLooks::Cells, [100, 100], 41), disc);
    assert_eq!(sight(GridLooks::Cells, [119, 81], 41), disc);
    assert_eq!(
        sight(GridLooks::Cells, [100, 100], 40),
        [[2, 1], [2, 2], [2, 3]]
    );
    assert_eq!(
        sight(GridLooks::Cells, [100, 100], 0),
        Vec::<[usize; 2]>::new()
    );
    assert_eq!(
        sight(GridLooks::Exact, [100, 100], 41),
        [[2, 1], [1, 2], [2, 2], [3, 2], [2, 3]]
    );
}
