use campfire_geometry::PolygonError;
use campfire_units::{MapPoint, MapPointError, MapSpace};

use super::*;
use crate::grid_data::BrushData;
use crate::grid_looks::GridLooks;

#[test]
fn a_brush_loads_only_as_a_simple_polygon_within_the_bounds() {
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(4); 2]).unwrap();
    let map = MapBook {
        space: MapSpace::default(),
        bounds,
        play: bounds,
    };
    let with = |points: &[(i64, i64)]| {
        let sections = Sections::default().with(GridData {
            cell: Num::ONE,
            corner: None,
            looks: GridLooks::Exact,
            shroud: false,
            neutral_in_fog: false,
            brush: vec![BrushData {
                points: points
                    .iter()
                    .map(|&(x, z)| MapPoint::ground(x, z))
                    .collect(),
            }],
        });
        VisionBook::of(&map, &sections, 2)
    };
    let fault = |problem| Err(VisionDataError::Brush { brush: 0, problem });
    assert_eq!(
        with(&[(0, 0), (4, 0), (0, 5)]),
        Err(VisionDataError::Point(MapPointError::OutOfBounds))
    );
    assert_eq!(with(&[(0, 0), (4, 0)]), fault(PolygonError::TooFewPoints));
    let crossed = PolygonError::EdgesMeet {
        first: 0,
        second: 2,
    };
    assert_eq!(with(&[(0, 0), (4, 4), (4, 0), (0, 4)]), fault(crossed));
    let triangle = with(&[(0, 0), (4, 0), (0, 4)]).unwrap();
    let grid = triangle.grid().unwrap();
    assert_eq!((grid.teams, grid.grid.cells()), (2, 16));
    // A map with no `[grid]` has no vision grid.
    assert_eq!(
        VisionBook::of(&map, &Sections::default(), 2),
        Ok(VisionBook(None))
    );
    // A grid holds 64 teams, and refuses a 65th.
    let grid = Sections::default().with(GridData {
        cell: Num::ONE,
        corner: None,
        looks: GridLooks::Exact,
        brush: Vec::new(),
        shroud: false,
        neutral_in_fog: false,
    });
    assert!(VisionBook::of(&map, &grid, 64).is_ok());
    assert_eq!(
        VisionBook::of(&map, &grid, 65),
        Err(VisionDataError::TooManyTeams)
    );
    // 2²³ cells times teams are the most: a grid of 2²¹ cells, 2,048 by 1,024 of them, holds
    // four teams, and refuses a fifth.
    let wide = MapBook {
        space: MapSpace::default(),
        bounds: Bounds::new([Num::ZERO; 2], [Num::int(2_048), Num::int(1_024)]).unwrap(),
        play: Bounds::new([Num::ZERO; 2], [Num::int(2_048), Num::int(1_024)]).unwrap(),
    };
    assert!(VisionBook::of(&wide, &grid, 4).is_ok());
    assert_eq!(
        VisionBook::of(&wide, &grid, 5),
        Err(VisionDataError::TooLarge)
    );
}

/// A corner anchors the cells' edges: over bounds from (1, 1) to (5, 5), cells of 2 m from the
/// corner (0, 0) start at (0, 0), 3 a row to cover 5 m, where from the bounds' min they start at
/// (1, 1), 2 a row; a corner past the min anchors them the same, (4, 6) giving (0, 0) again.
#[test]
fn a_corner_anchors_the_grids_cells_at_or_before_the_bounds_min() {
    let map = MapBook {
        space: MapSpace::default(),
        bounds: Bounds::new([Num::ONE; 2], [Num::int(5); 2]).unwrap(),
        play: Bounds::new([Num::ONE; 2], [Num::int(5); 2]).unwrap(),
    };
    let data = |cell: i64, corner: Option<[i64; 2]>| {
        Sections::default().with(GridData {
            cell: Num::int(cell),
            corner: corner.map(|corner| corner.map(Num::int)),
            looks: GridLooks::Cells,
            brush: Vec::new(),
            shroud: false,
            neutral_in_fog: false,
        })
    };
    let grid = |corner: Option<[i64; 2]>| {
        let book = VisionBook::of(&map, &data(2, corner), 2).unwrap();
        let grid = book.grid().unwrap();
        (grid.grid.bounds().min(), grid.grid.columns(), grid.looks)
    };
    assert_eq!(grid(None), ([Num::ONE; 2], 2, GridLooks::Cells));
    assert_eq!(grid(Some([0, 0])), ([Num::ZERO; 2], 3, GridLooks::Cells));
    assert_eq!(grid(Some([4, 6])), ([Num::ZERO; 2], 3, GridLooks::Cells));
    // A cell of 0 anchors nothing: the grid fails, with a corner as without.
    for corner in [None, Some([0, 0])] {
        assert_eq!(
            VisionBook::of(&map, &data(0, corner), 2),
            Err(VisionDataError::Grid)
        );
    }
}
