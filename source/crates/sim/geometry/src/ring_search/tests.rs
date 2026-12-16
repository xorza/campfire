use super::*;

fn tried(search: RingSearch) -> Vec<Vec3> {
    let mut tried = Vec::new();
    let none = search.first(|point| {
        tried.push(point);
        false
    });
    assert_eq!(none, None);
    tried
}

#[test]
fn rings_sample_each_way_in_turn_from_their_start_through_the_outer() {
    // Rings 1 m apart about the origin through 2 m: the center, then rings of 1 and 2 m, sampled
    // 60° / 2 and / 3 apart, 30° and 20°, so ⌈180 / 30⌉ = 6 and 9 samples, each but the first
    // tried both ways: 11 and 17 points after the center, 29 in all.
    let rings = Rings::new(Num::ZERO, Num::int(2), Num::ONE).unwrap();
    let search = RingSearch {
        center: Vec3::ZERO,
        rings,
        start: Num::ZERO,
    };
    let all = tried(search);
    assert_eq!(all.len(), 29);
    assert_eq!(
        all[..2],
        [Vec3::ZERO, Vec3::new(Num::ONE, Num::ZERO, Num::ZERO)]
    );
    // Each angle but the start is tried turned one way, then the other, at one x, so the z of
    // each pair are opposite, the first below 0, as a facing turns from +x toward −z; the x falls
    // as the angle grows.
    let first_ring = &all[2..12];
    for pair in first_ring.chunks(2) {
        assert_eq!((pair[0].x, pair[0].z), (pair[1].x, -pair[1].z));
        assert!(pair[0].z < Num::ZERO);
    }
    assert!(first_ring.chunks(2).is_sorted_by(|a, b| a[0].x > b[0].x));
    // The second ring starts at 0°, 2 m off.
    assert_eq!(all[12], Vec3::new(Num::int(2), Num::ZERO, Num::ZERO));

    // A center that passes is the point, the one tried; a test that takes only points of a
    // positive z takes the first one turned the other way, −30° on the ring of 1 m, the fourth
    // tried.
    let center = Vec3::new(Num::int(3), Num::ZERO, Num::int(4));
    let mut calls = 0;
    let found = RingSearch { center, ..search }.first(|_| {
        calls += 1;
        true
    });
    assert_eq!((found, calls), (Some(center), 1));
    let mut calls = 0;
    let found = search.first(|point| {
        calls += 1;
        point.z > Num::ZERO
    });
    assert_eq!((found, calls), (Some(all[3]), 4));

    // Started at 90°, the first ring's first point is 1 m along −z, and its second and third
    // 30° each way of it; an inner ring of 1 m is sampled at its start alone, so the next point
    // is the ring of 2 m's.
    let turned = tried(RingSearch {
        start: Num::int(90),
        ..search
    });
    assert_eq!(turned.len(), 29);
    assert_eq!(turned[1], Vec3::new(Num::ZERO, Num::ZERO, -Num::ONE));
    let at = |degrees: i64| {
        let SinCos { sin, cos } = SinCos::of_degrees(Num::int(degrees));
        Vec3::new(cos, Num::ZERO, -sin)
    };
    assert_eq!(turned[2..4], [at(120), at(60)]);
    let inner = Rings::new(Num::ONE, Num::int(2), Num::ONE).unwrap();
    let from_one = tried(RingSearch {
        rings: inner,
        ..search
    });
    assert_eq!(from_one.len(), 18);
    assert_eq!(
        from_one[..2],
        [
            Vec3::new(Num::ONE, Num::ZERO, Num::ZERO),
            Vec3::new(Num::int(2), Num::ZERO, Num::ZERO)
        ]
    );
}

#[test]
fn rings_take_a_gap_above_0_ordered_radii_and_a_bounded_count_of_samples() {
    let rings =
        |inner: i64, outer: i64, gap: Num| Rings::new(Num::int(inner), Num::int(outer), gap);
    assert_eq!(rings(0, 1, Num::ZERO), Err(RingsError::Gap(Num::ZERO)));
    assert_eq!(rings(0, 1, -Num::ONE), Err(RingsError::Gap(-Num::ONE)));
    let radii = |inner: i64, outer: i64| RingsError::Radii {
        inner: Num::int(inner),
        outer: Num::int(outer),
    };
    assert_eq!(rings(-1, 1, Num::ONE), Err(radii(-1, 1)));
    assert_eq!(rings(2, 1, Num::ONE), Err(radii(2, 1)));
    // One ring of the inner alone, one sample.
    assert!(rings(3, 3, Num::ONE).is_ok());
    // A ring of 1365 m a metre apart takes ⌈180 / (60 / 1366)⌉ = 4098 samples, past the most,
    // and one of 1364 m 4095; at a gap of 10 m, one of 13,650 m 4096.
    assert_eq!(rings(0, 1365, Num::ONE), Err(RingsError::Samples));
    assert!(rings(0, 13650, Num::int(10)).is_ok());
    assert!(rings(0, 1364, Num::ONE).is_ok());
}
