use campfire_geometry::{Radius, Shape};
use campfire_math::Vec3;

use super::*;
use crate::map::surface::Surface;

#[test]
fn a_body_overlaps_a_wall_as_the_walls_polygon_says_its_rectangle_first() {
    // The triangle (0, 0), (4, 0), (0, 4), its rectangle from (0, 0) to (4, 4), and a body of
    // radius 1 at each whole point from (−3, −3) to (6, 6): the rectangle's test passes over
    // the bodies far from it, and the book says what the polygon's own test says, on its
    // layer alone. At (3, 3) a body meets the rectangle and not the triangle.
    let at = |x: i64, z: i64| Vec3::new(Num::int(x), Num::ZERO, Num::int(z));
    let point = |x: i64, z: i64| [Num::int(x), Num::int(z)];
    let area = Polygon::new(vec![point(0, 0), point(4, 0), point(0, 4)]).unwrap();
    let ground = Layer::new(0);
    let book = WallBook::new(&[Wall {
        layer: ground,
        surface: None,
        area: area.clone(),
    }]);
    let circle = Shape::Circle(Radius::new(Num::ONE).unwrap());
    for x in -3..=6 {
        for z in -3..=6 {
            let body = Placed::new(at(x, z), circle);
            assert_eq!(
                book.overlaps(body, ground, Surfaces::NONE),
                body.overlaps_polygon(&area),
                "({x}, {z})"
            );
            assert!(!book.overlaps(body, Layer::new(1), Surfaces::NONE));
        }
    }
    // Touching the rectangle's edge, at x = 5, is no overlap; within it, at (1, 1), is, for
    // a body of any surfaces, as the wall is of none.
    let inside = Placed::new(at(1, 1), circle);
    assert!(!book.overlaps(Placed::new(at(3, 3), circle), ground, Surfaces::NONE));
    assert!(!book.overlaps(Placed::new(at(5, 1), circle), ground, Surfaces::NONE));
    assert!(book.overlaps(inside, ground, Surfaces::NONE));
    let all = Surfaces::FIRST.with(Surface::new(1));
    assert!(book.overlaps(inside, ground, all));
    // A wall of water blocks a body that stands and one that moves on the ground alone, and
    // not one that moves on water.
    let water = Surface::new(1);
    let lake = WallBook::new(&[Wall {
        layer: ground,
        surface: Some(water),
        area,
    }]);
    assert!(lake.overlaps(inside, ground, Surfaces::NONE));
    assert!(lake.overlaps(inside, ground, Surfaces::FIRST));
    assert!(!lake.overlaps(inside, ground, Surfaces::NONE.with(water)));
    assert!(!lake.overlaps(inside, ground, all));
}
