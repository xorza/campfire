use super::*;

#[test]
fn an_order_near_the_reach_between_the_ends_is_the_directions() {
    // Points within 2 bits on each axis of the point the reach straight out from each path's
    // middle, at reaches either side of its distance: where the bounds leave the order to the
    // path's direction, and either side of them, against the full approach's.
    let paths: [[i128; 3]; 3] = [
        [1 << 20, 0, 0],
        [5 << 18, 0, -(3 << 18)],
        [700_001, 300_007, -123_457],
    ];
    for path in paths {
        let [px, py, pz] = path;
        // Perpendicular to the path: its cross product with the vertical, or with x.
        let normal = if px == 0 && pz == 0 {
            [0, pz, -py]
        } else {
            [-pz, 0, px]
        };
        let length = normal
            .iter()
            .map(|&axis| (axis * axis).cast_unsigned())
            .sum::<u128>()
            .floor_root()
            .cast_signed();
        for distance in [3, 1000, 1 << 20] {
            let target = [0, 1, 2].map(|axis| path[axis] / 2 + normal[axis] * distance / length);
            for corner in 0..125 {
                let shift = [corner % 5, corner / 5 % 5, corner / 25].map(|step| step - 2);
                let off = [0, 1, 2].map(|axis| target[axis] + shift[axis]);
                let vector = |bits: [i128; 3]| {
                    let num = |axis: i128| Num::from_bits(i64::try_from(axis).unwrap());
                    Vec3::new(num(bits[0]), num(bits[1]), num(bits[2]))
                };
                let (path, off) = (vector(path), vector(off));
                for reach in [
                    distance - 3,
                    distance - 1,
                    distance,
                    distance + 1,
                    distance + 3,
                ] {
                    let reach = Num::from_bits(i64::try_from(reach).unwrap());
                    assert_eq!(
                        Approach::nearest_of(path, off, reach),
                        Approach::of(path, off, reach).nearest,
                        "{path:?} {off:?} {reach:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_point_orders_against_a_reach_by_squares_and_a_paths_end_as_a_point() {
    // Either side of `r²`, and of `r² − r`, below which alone a square's nearest root lies below
    // `r`: a point closer than `r` by under half a bit is closer.
    for reach in [3_u128, 1 << 40] {
        let square = reach * reach;
        let orders = [
            square - reach,
            square - reach + 1,
            square - 1,
            square,
            square + 1,
        ]
        .map(|square| Approach::point_order(square, reach));
        let expected = [
            Ordering::Less,
            Ordering::Less,
            Ordering::Less,
            Ordering::Equal,
            Ordering::Greater,
        ];
        assert_eq!(orders, expected, "{reach}");
    }
    assert_eq!(Approach::point_order(0, 0), Ordering::Equal);
    assert_eq!(Approach::point_order(1, 0), Ordering::Greater);
    assert_eq!(
        Approach::point_order((1 << 126) - 1, 1 << 63),
        Ordering::Less
    );

    // A path of 10 bits along x, and points at or behind its start, by their offset from it; the
    // same points past its end, mirrored. With a reach of 3 bits, `d²` of 6, 8, 9 and 10; with
    // one of 2³⁰, `r² − r + 2²⁸ + 1`, `r²`, `r² + 2²⁸` and `r² + 1`. No three squares sum to 7,
    // or to 2⁶⁰ − 1.
    let bits =
        |x: i64, y: i64, z: i64| Vec3::new(Num::from_bits(x), Num::from_bits(y), Num::from_bits(z));
    let path = bits(10, 0, 0);
    let big = 1 << 30;
    for (reach, behind, expected) in [
        (3, [-1, 1, 2], Ordering::Less),
        (3, [-2, 0, 2], Ordering::Less),
        (3, [-3, 0, 0], Ordering::Equal),
        (3, [0, 0, 3], Ordering::Equal),
        (3, [-1, 0, 3], Ordering::Greater),
        (big, [1 - big, 1 << 15, 1 << 14], Ordering::Less),
        (big, [-big, 0, 0], Ordering::Equal),
        (big, [-big, 1 << 14, 0], Ordering::Greater),
        (big, [-big, 0, 1], Ordering::Greater),
        (0, [0, 0, 0], Ordering::Equal),
        (-1, [0, 0, 0], Ordering::Greater),
    ] {
        let [x, y, z] = behind;
        let reach = Num::from_bits(reach);
        let (start, end) = (bits(x, y, z), bits(10 - x, y, z));
        let case = format!("{reach:?} {behind:?}");
        let at_start = Approach::of(path, start, reach);
        assert_eq!(
            (at_start.nearest, at_start.place),
            (expected, Num::ZERO),
            "{case}"
        );
        let at_end = Approach::of(path, end, reach);
        let length = Num::from_bits(10);
        let place = if reach < Num::ZERO { Num::ZERO } else { length };
        assert_eq!((at_end.nearest, at_end.place), (expected, place), "{case}");
        for off in [start, end] {
            assert_eq!(Approach::nearest_of(path, off, reach), expected, "{case}");
        }
        // A path of no length is its start, a point: the order `Vec3::distance_order` gives.
        assert_eq!(
            Approach::nearest_of(Vec3::ZERO, start, reach),
            expected,
            "{case}"
        );
        assert_eq!(Vec3::ZERO.distance_order(start, reach), expected, "{case}");
    }
}
