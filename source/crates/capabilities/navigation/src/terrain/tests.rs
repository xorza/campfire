use campfire_geometry::Polygon;
use campfire_geometry::internals::KernelScene;
use campfire_geometry::{Bounds, Grid};
use campfire_math::{Distance, Num, Vec3};
use campfire_units::{Layer, MapBook, Surface, Surfaces, Wall};

use crate::deck_book::DeckBook;
use crate::terrain::WallGrid;
use crate::walker::Walker;

#[test]
fn the_walls_split_a_scene_into_two_lanes_and_a_jungle() {
    // Half side 60 m: the walls stand at x from -32 to -28 and from 28 to 32, each from
    // z = -50 to -5 and from 5 to 50, on a grid of 1 m cells over 120 m square.
    let edge = Num::int(60);
    let grid = Grid::new(Num::ONE, Bounds::new([-edge; 2], [edge; 2]).unwrap()).unwrap();
    let walls: Vec<Wall> = KernelScene::walls(60)
        .into_iter()
        .map(|area| Wall {
            layer: Layer::FIRST,
            surface: None,
            area,
        })
        .collect();
    let terrain = WallGrid::new(&grid, &walls, &DeckBook::default(), &MapBook::default());
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::ZERO,
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    let blocked = terrain.blocked(&grid, walker).unwrap();
    let at = |x: i64, z: i64| {
        let position = Vec3::new(Num::int(x) + Num::HALF, Num::ZERO, Num::int(z) + Num::HALF);
        let cell = grid.cell_of(position).unwrap();
        blocked[cell / 64] & (1 << (cell % 64)) != 0
    };
    // Inside each of the four pieces.
    for (x, z) in [(-30, -20), (-30, 20), (30, -20), (30, 20)] {
        assert!(at(x, z), "({x}, {z}) is walled");
    }
    // Just past each face, the lanes, the jungle, the gaps and the ends where all meet.
    for (x, z) in [
        (-33, -20),
        (-28, -20),
        (27, 20),
        (32, 20),
        (-45, 0),
        (0, 0),
        (45, 0),
        (-30, 0),
        (30, 0),
        (-30, 51),
        (30, -52),
    ] {
        assert!(!at(x, z), "({x}, {z}) is open");
    }
}

#[test]
fn a_walker_is_blocked_from_the_surfaces_it_does_not_move_on() {
    // 4 × 4 cells of 1 m: a wall of no surface over column 0, water over columns 2 and 3, and
    // column 1 the ground, which no wall of a surface covers. Each row alike, so row 0's columns
    // tell the whole: the ground walker is blocked from the wall and the water, a boat from the
    // wall and the ground, an amphibian from the wall alone; on the second layer, where no wall
    // stands, every cell is ground, so a walker of the first surface is blocked from none and a
    // boat from each.
    let grid = Grid::new(
        Num::ONE,
        Bounds::new([Num::ZERO; 2], [Num::int(4); 2]).unwrap(),
    )
    .unwrap();
    let square = |x0: i64, x1: i64| {
        let at = |x: i64, z: i64| [Num::int(x), Num::int(z)];
        Polygon::new(vec![at(x0, 0), at(x1, 0), at(x1, 4), at(x0, 4)]).unwrap()
    };
    let water = Surface::new(1);
    let walls = [
        Wall {
            layer: Layer::FIRST,
            surface: None,
            area: square(0, 1),
        },
        Wall {
            layer: Layer::FIRST,
            surface: Some(water),
            area: square(2, 4),
        },
    ];
    let terrain = WallGrid::new(&grid, &walls, &DeckBook::default(), &MapBook::default());
    let on = |layer: u8, surfaces: Surfaces| Walker {
        layer: Layer::new(layer),
        radius: Distance::ZERO,
        tramples: false,
        surfaces,
    };
    let columns = |walker: Walker| -> Option<[bool; 4]> {
        let blocked = terrain.blocked(&grid, walker)?;
        for cell in 4..16 {
            let bit = |cell: usize| (blocked[0] >> cell) & 1;
            assert_eq!(bit(cell), bit(cell % 4), "rows alike");
        }
        Some([0, 1, 2, 3].map(|column| blocked[0] & (1 << column) != 0))
    };
    assert_eq!(
        columns(on(0, Surfaces::FIRST)),
        Some([true, false, true, true])
    );
    assert_eq!(
        columns(on(0, Surfaces::NONE.with(water))),
        Some([true, true, false, false])
    );
    assert_eq!(
        columns(on(0, Surfaces::FIRST.with(water))),
        Some([true, false, false, false])
    );
    assert_eq!(columns(on(1, Surfaces::FIRST)), None);
    assert_eq!(columns(on(1, Surfaces::NONE.with(water))), Some([true; 4]));
    // The cells past the grid's 16 are none of a boat's, though no wall of a surface covers them.
    let boat = terrain
        .blocked(&grid, on(0, Surfaces::NONE.with(water)))
        .unwrap();
    assert_eq!(boat[0] >> 16, 0);
}
