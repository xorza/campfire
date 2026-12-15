use campfire_geometry::{Bounds, Radius, Shape};
use campfire_math::Distance;
use campfire_units::Layer;

use super::*;
use crate::walker::Walker;

impl WayFlood {
    /// Whether the walker reaches the cell `position` stands in; not one past the window.
    fn reaches(&self, position: Vec3) -> bool {
        let window = self.window.unwrap();
        window
            .at(position)
            .is_some_and(|at| self.reached[at / 64] & (1 << (at % 64)) != 0)
    }
}

impl Window {
    /// The place in the window of the cell `position` stands in; none past the window.
    fn at(&self, position: Vec3) -> Option<usize> {
        let cell = self.grid.cell_of(position)?;
        let columns = self.grid.columns();
        let [column, row] = [cell % columns, cell / columns];
        let column = column
            .checked_sub(self.low[0])
            .filter(|&at| at < self.size[0])?;
        let row = row
            .checked_sub(self.low[1])
            .filter(|&at| at < self.size[1])?;
        Some(row * self.size[0] + column)
    }
}

/// The 10 × 10 grid of 1 m cells over (−5, −5) to (5, 5).
fn grid() -> Grid {
    let bounds = Bounds::new([Num::int(-5), Num::int(-5)], [Num::int(5), Num::int(5)]).unwrap();
    Grid::new(Num::ONE, bounds).unwrap()
}

/// A wall round the cells of columns 3 to 5 and rows 3 to 5, open at column 4 of row 6, row by
/// row from z = −5: `#` a walled cell.
const POCKET: [&str; 10] = [
    "..........",
    "..........",
    "..#####...",
    "..#...#...",
    "..#...#...",
    "..#...#...",
    "..##.##...",
    "..........",
    "..........",
    "..........",
];

/// The cells `rows` draws walled, one bit a cell.
fn walled(rows: [&str; 10]) -> Vec<u64> {
    let mut cells = vec![0; 2];
    for (row, line) in rows.iter().enumerate() {
        for (column, mark) in line.chars().enumerate() {
            if mark == '#' {
                let at = row * 10 + column;
                cells[at / 64] |= 1 << (at % 64);
            }
        }
    }
    cells
}

/// A body of 0.5 m standing at the center of the cell at `column` and `row`, which blocks that
/// cell alone from a walker of 0.5 m: its neighbors' centers lie 1 m off, not closer.
fn body(column: usize, row: usize) -> Placed {
    let shape = Shape::Circle(Radius::new(Num::HALF).unwrap());
    Placed::new(grid().center(row * 10 + column, Num::ZERO), shape)
}

/// A flood of the whole grid for a walker of `radius` among `rows`' walls.
fn flood(radius: Num, walls: &[u64]) -> WayFlood {
    let walker = WalkerWalls {
        walker: Walker {
            layer: Layer::FIRST,
            radius: Distance::new(radius).unwrap(),
        },
        walled: walls,
    };
    let mut flood = WayFlood::default();
    flood.begin(grid(), walker, Vec3::ZERO, Num::int(10));
    flood.settle();
    flood
}

#[test]
fn a_body_keeps_a_way_unless_it_shuts_cells_the_walker_reached() {
    let walls = walled(POCKET);
    let mut flood = flood(Num::HALF, &walls);
    let window = flood.window.unwrap();
    // The window is the whole grid: its middle cell (5, 5), and 10 + 1 cells each way, clamped.
    assert_eq!(window.low, [0, 0]);
    assert_eq!(window.size, [10, 10]);
    let center = |column, row| body(column, row).position;
    // The pocket's cells are reached through its mouth, a wall's are not.
    assert!(flood.reaches(center(4, 4)));
    assert!(flood.reaches(center(4, 6)));
    assert!(!flood.reaches(center(2, 2)));
    // A body in the mouth shuts the pocket's eight cells; one in the open, or in the pocket's
    // middle, which its ring still reaches round, shuts none.
    assert!(!flood.keeps_way(body(4, 6)));
    assert!(flood.keeps_way(body(8, 8)));
    assert!(flood.keeps_way(body(4, 4)));
    // A body two cells below the mouth leaves it open to a walker of 0.5 m; to one of 1.5 m it
    // blocks the centers closer than 2 m, the cell below the mouth among them, the mouth at
    // 2 m not, and shuts the pocket.
    assert!(flood.keeps_way(body(4, 8)));
    assert!(!self::flood(Num::int(1) + Num::HALF, &walls).keeps_way(body(4, 8)));
    // Once a body stands in the mouth, the pocket is no cell the walker reaches, and a body in
    // it shuts no way.
    flood.block(body(4, 6));
    flood.settle();
    assert!(!flood.reaches(center(4, 4)));
    assert!(flood.reaches(center(4, 7)));
    assert!(flood.keeps_way(body(4, 5)));
}

#[test]
fn a_window_round_a_point_is_clamped_to_the_grid_and_walks_from_its_own_edge() {
    let open = vec![0; 2];
    let walker = WalkerWalls {
        walker: Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::HALF).unwrap(),
        },
        walled: &open,
    };
    let mut flood = WayFlood::default();
    // Round (−4.5, −4.5), the center of cell (0, 0), 1.5 m: two cells and one more each way,
    // clamped at the grid's low edge, so columns and rows 0 to 3.
    let corner = grid().center(0, Num::ZERO);
    flood.begin(grid(), walker, corner, Num::int(1) + Num::HALF);
    let window = flood.window.unwrap();
    assert_eq!(window.low, [0, 0]);
    assert_eq!(window.size, [4, 4]);
    // A ring of bodies round cell (1, 1) inside the window encloses it; cell (5, 5) lies past it.
    for (column, row) in [(0, 1), (2, 1), (1, 0), (1, 2)] {
        flood.block(body(column, row));
    }
    flood.settle();
    assert!(!flood.reaches(body(1, 1).position));
    assert!(flood.reaches(body(3, 3).position));
    assert!(!flood.reaches(body(5, 5).position));
}
