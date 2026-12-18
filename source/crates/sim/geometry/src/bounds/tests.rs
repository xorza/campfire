use super::*;
use crate::body_box::BodyBox;
use crate::radius::Radius;

#[test]
fn bounds_hold_their_closed_rectangle_and_clamp_to_it() {
    let bounds = Bounds::new([Num::int(-2), Num::int(-1)], [Num::int(4), Num::int(3)]).unwrap();
    let e = Num::EPSILON;
    // Corners and edges are inside; a bit past any edge is not. Height counts only past the
    // world's bound: 50 m up is inside, a bit past 2²⁰ m, up or down, is not.
    for (x, z, inside) in [
        (Num::int(-2), Num::int(-1), true),
        (Num::int(4), Num::int(3), true),
        (Num::int(4), Num::int(0), true),
        (Num::int(4) + e, Num::int(0), false),
        (Num::int(-2) - e, Num::int(0), false),
        (Num::int(0), Num::int(3) + e, false),
        (Num::int(0), Num::int(-1) - e, false),
    ] {
        assert_eq!(
            bounds.contains(Vec3::from((x, 50, z))),
            inside,
            "{x:?} {z:?}"
        );
    }
    // (9, 9) clamps to the corner (4, 3), (−5, 1) to the left edge at z = 1, and a point
    // inside stays, each at its own height.
    assert_eq!(bounds.clamp(Vec3::from((9, 7, 9))), Vec3::from((4, 7, 3)));
    assert_eq!(bounds.clamp(Vec3::from((-5, 5, 1))), Vec3::from((-2, 5, 1)));
    assert_eq!(bounds.clamp(Vec3::from((1, 0, 2))), Vec3::from((1, 0, 2)));
    assert_eq!(
        bounds.clamp_ground([Num::int(-9), Num::int(-9)]),
        [Num::int(-2), Num::int(-1)]
    );
    assert_eq!(
        bounds.ground_point([Num::int(9), Num::int(-9)], Vec3::from((1, 6, 2))),
        Vec3::from((4, 6, -1))
    );

    let past = Vec3::BOUND + e;
    for (min, max) in [
        ([Num::int(0), Num::int(0)], [Num::int(0), Num::int(1)]),
        ([Num::int(1), Num::int(0)], [Num::int(0), Num::int(1)]),
        ([Num::int(0), Num::int(0)], [past, Num::int(1)]),
        ([Num::int(0), -past], [Num::int(1), Num::int(1)]),
    ] {
        assert_eq!(Bounds::new(min, max), None, "{min:?} {max:?}");
    }
    assert!(Bounds::WORLD.contains(Vec3::from((-Vec3::BOUND, 0, Vec3::BOUND))));
    // A box of 2 × 1 m, half extents of 1 and 0.5, lies within them from x = −1 to 3 and
    // z = −0.5 to 2.5, its edges on theirs; a bit past either end is out.
    let boxed = BodyBox::new([Num::int(2), Num::ONE], Num::ZERO).unwrap();
    let half = Num::HALF;
    for (x, z, held) in [
        (Num::int(-1), -half, true),
        (Num::int(3), Num::int(3) - half, true),
        (Num::int(3) + e, Num::ZERO, false),
        (Num::int(-1) - e, Num::ZERO, false),
        (Num::ZERO, Num::int(3) - half + e, false),
        (Num::ZERO, -half - e, false),
    ] {
        let position = Vec3::new(x, Num::ZERO, z);
        assert_eq!(
            bounds.holds(position, &Shape::Box(boxed)),
            held,
            "{x:?} {z:?}"
        );
    }
    // A circle of 1.5 m reaches 1.5 along each axis: within them from x = −0.5 to 2.5 and z = 0.5
    // to 1.5, its edge on theirs; a bit past either is out.
    let circle = Shape::Circle(Radius::new(Num::int(3) / 2).unwrap());
    for (x, z, held) in [
        (-half, half, true),
        (Num::int(5) / 2, Num::int(3) / 2, true),
        (-half - e, Num::ONE, false),
        (Num::ONE, Num::int(3) / 2 + e, false),
    ] {
        let position = Vec3::new(x, Num::ZERO, z);
        assert_eq!(bounds.holds(position, &circle), held, "{x:?} {z:?}");
    }
    for height in [Vec3::BOUND, -Vec3::BOUND] {
        assert!(bounds.contains(Vec3::new(Num::ZERO, height, Num::ZERO)));
    }
    for height in [past, -past] {
        assert!(!bounds.contains(Vec3::new(Num::ZERO, height, Num::ZERO)));
    }

    // From (0, 0, 1): 4 to the right edge along +x, 2 to the bottom along −z, and from the
    // right edge on along +x, 0. From a point past the right edge, 0, also back along −x and
    // straight up, which no ground axis bounds. Straight up, the path leaves at the world's
    // height.
    let x = Vec3::new(Num::ONE, Num::ZERO, Num::ZERO);
    let z = Vec3::new(Num::ZERO, Num::ZERO, -Num::ONE);
    let up = Vec3::new(Num::ZERO, Num::ONE, Num::ZERO);
    let origin = Vec3::from((0, 0, 1));
    assert_eq!(bounds.exit(origin, x), Num::int(4));
    assert_eq!(bounds.exit(origin, z), Num::int(2));
    assert_eq!(bounds.exit(Vec3::from((4, 0, 1)), x), Num::ZERO);
    let past = Vec3::from((5, 0, 1));
    for direction in [x, -x, up] {
        assert_eq!(bounds.exit(past, direction), Num::ZERO, "{direction:?}");
    }
    assert_eq!(bounds.exit(origin, up), Vec3::BOUND);
    // Along (0.6, 0, 0.8), each rounded once, the right edge lies 3 / 0.600 000 02 =
    // 4.999 999 8 m on, 3 · 2⁴⁸ / 10 066 330 = 83 886 076.67 bits, rounded down, as the
    // nearest, 83 886 077, would carry the path a hair past it: the distance times the
    // step's x stays within the 3 m.
    let slant = Vec3::new(
        Num::from_bits(10_066_330),
        Num::ZERO,
        Num::from_bits(13_421_773),
    );
    let from = Vec3::from((1, 0, -1));
    let exit = bounds.exit(from, slant);
    assert_eq!(exit, Num::from_bits(83_886_076));
    let reached = i128::from(exit.to_bits()) * i128::from(slant.x.to_bits());
    assert!(reached <= 3 << 48);
    assert!(reached + i128::from(slant.x.to_bits()) > 3 << 48);
}

#[test]
fn the_nearest_side_takes_the_first_on_a_tie_and_the_farthest_corner_the_opposite_halves() {
    let bounds = Bounds::new([Num::int(0), Num::int(-10)], [Num::int(20), Num::int(0)]).unwrap();
    let side = |x, z| bounds.nearest_side([Num::int(x), Num::int(z)]);
    // (3, −4): 4 to the most z, 17 to the most x, 6 to the least z, 3 to the least x.
    assert_eq!(side(3, -4), [Num::int(0), Num::int(-4)]);
    // (15, −2): 2 to the most z, 5 to the most x.
    assert_eq!(side(15, -2), [Num::int(15), Num::int(0)]);
    // (18, −8): 8, 2, 2, 18: the most x before the least z on their tie.
    assert_eq!(side(18, -8), [Num::int(20), Num::int(-8)]);
    // (10, −5): 5 to every side but the x's 10: the most z, first.
    assert_eq!(side(10, -5), [Num::int(10), Num::int(0)]);
    // Outside, (25, −3): 3 to the most z, 5 to the most x past it.
    assert_eq!(side(25, -3), [Num::int(25), Num::int(0)]);
    // The farthest corner, by the middle (10, −5): (3, −4) is of less x and more z, so the most
    // x and the least z; (15, −8) of more x and less z, the least x and the most z; the middle
    // itself, of neither, the least x and the most z.
    let corner = |x, z| bounds.farthest_corner([Num::int(x), Num::int(z)]);
    assert_eq!(corner(3, -4), [Num::int(20), Num::int(-10)]);
    assert_eq!(corner(15, -8), [Num::int(0), Num::int(0)]);
    assert_eq!(corner(10, -5), [Num::int(0), Num::int(0)]);
    // Within: the bounds themselves and an inner box; a box past one edge is not.
    assert!(bounds.encloses(bounds));
    let inner = Bounds::new([Num::int(1), Num::int(-9)], [Num::int(19), Num::int(-1)]).unwrap();
    assert!(bounds.encloses(inner));
    assert!(!inner.encloses(bounds));
    let past = Bounds::new([Num::int(1), Num::int(-9)], [Num::int(21), Num::int(-1)]).unwrap();
    assert!(!bounds.encloses(past));
}

#[test]
fn a_path_enters_the_bounds_past_the_farthest_near_edge_it_crosses() {
    let bounds = Bounds::new([Num::int(0), Num::int(-10)], [Num::int(20), Num::int(0)]).unwrap();
    let entry = |x, z, direction: [Num; 2]| bounds.entry([Num::int(x), Num::int(z)], direction);
    let (x, z) = ([Num::ONE, Num::ZERO], [Num::ZERO, Num::ONE]);
    // Within, 0; from (−5, −3) along +x, 5 to the least x; from (5, 4) along −z, 4 to the most z.
    assert_eq!(entry(5, -3, x), Some(Num::ZERO));
    assert_eq!(entry(-5, -3, x), Some(Num::int(5)));
    assert_eq!(entry(5, 4, z.map(|axis| -axis)), Some(Num::int(4)));
    // Away, beside, or past one span before the other's: none. From (−5, 4) along (0.6, −0.8),
    // x enters at 5 / 0.6 and z at 4 / 0.8 = 5, and the farther, 8.33, holds; from (−5, 14)
    // along the same, z enters at 14 / 0.8 = 17.5, before x leaves at 25 / 0.6 = 41.67 and z at
    // 30, so it holds too; from (−30, 2), x enters at 50, past z's leave at 12 / 0.8 = 15: none.
    assert_eq!(entry(-5, -3, x.map(|axis| -axis)), None);
    assert_eq!(entry(-5, 4, x), None);
    let slant = [Num::int(3) / 5, -Num::int(4) / 5];
    let x_enters = Num::int(5)
        .checked_div(slant[0], Rounding::Ceiling)
        .unwrap();
    assert_eq!(entry(-5, 4, slant), Some(x_enters));
    assert_eq!(
        entry(-5, 14, slant),
        Some(
            Num::int(14)
                .checked_div(-slant[1], Rounding::Ceiling)
                .unwrap()
        )
    );
    assert_eq!(entry(-30, 2, slant), None);
}

#[test]
fn a_polygons_bounds_are_its_points_least_and_most() {
    // The arrow (0, 0), (4, 2), (0, 4), (1, 2): x and z from 0 to 4, its notch's point inside.
    let polygon = |points: [[i64; 2]; 3]| Polygon::new(points.map(|point| point.map(Num::int)));
    let arrow = [[0, 0], [4, 2], [0, 4], [1, 2]].map(|point| point.map(Num::int));
    let arrow = Bounds::of(&Polygon::new(arrow).unwrap());
    assert_eq!(arrow.min(), [Num::ZERO; 2]);
    assert_eq!(arrow.max(), [Num::int(4); 2]);
    // The triangle (-2, 1), (4, 1), (1, 6): its lows from two points, its highs from two others.
    let triangle = Bounds::of(&polygon([[-2, 1], [4, 1], [1, 6]]).unwrap());
    assert_eq!(triangle.min(), [Num::int(-2), Num::int(1)]);
    assert_eq!(triangle.max(), [Num::int(4), Num::int(6)]);
}
