use super::*;

#[test]
fn a_scatter_places_at_the_first_free_point_of_its_rings_or_at_its_center() {
    // About (0, 0, 0), near 20 to 30, far 40, a gap of 5: the draws 0 and 0 give the radius
    // 20 and the angle 0, so the first point tried is (20, 0, 0).
    let scatter = SpawnScatter {
        near: [Num::int(20), Num::int(30)],
        far: Num::int(40),
        gap: Num::int(5),
    };
    assert!(scatter.holds());
    let center = Vec3::from((0, 0, 0));
    let mut tried = Vec::new();
    let first = scatter.place(
        center,
        |_| 0,
        |point| {
            tried.push(point);
            true
        },
    );
    assert_eq!(first, Vec3::from((20, 0, 0)));
    assert_eq!(tried, [Vec3::from((20, 0, 0))]);
    // The draws span the whole range: of the radius, 10 m of bits and one, and of the angle,
    // a turn of bits; the draws' last entries give 30 and 360 − 2⁻²⁴ degrees.
    let mut lens = Vec::new();
    let last = scatter.place(
        center,
        |len| {
            lens.push(len.get());
            len.get() - 1
        },
        |_| true,
    );
    let ten = usize::try_from(Num::int(10).to_bits()).unwrap();
    let turn = usize::try_from(Num::int(360).to_bits()).unwrap();
    assert_eq!(lens, [ten + 1, turn]);
    assert_eq!(last.x, Num::int(30));
    // With the first ring full, the next, of radius 25, tries 3 · 25 ÷ 5 = 15 angles to
    // either side of the first, 60 · 5 ÷ 25 = 12 degrees apart: the angle 0 first, then 12
    // and −12, the fourth point tried, which is free.
    let mut probes = 0;
    let second = scatter.place(
        center,
        |_| 0,
        |_| {
            probes += 1;
            probes == 4
        },
    );
    let expected =
        Vec3::new(Num::int(25), Num::ZERO, Num::ZERO).rotated_y(SinCos::of_degrees(Num::int(-12)));
    assert_eq!(second, expected);
    // With no point free, it tries the first ring's 1, then the rings of 25, 30, 35 and 40,
    // each of 3r ÷ 5 angles, each but the first on both sides, and stands at the center.
    let mut probes = 0;
    let none = scatter.place(
        center,
        |_| 0,
        |_| {
            probes += 1;
            false
        },
    );
    assert_eq!(none, center);
    assert_eq!(
        probes,
        1 + (2 * 15 - 1) + (2 * 18 - 1) + (2 * 21 - 1) + (2 * 24 - 1)
    );
    // A gap of 2⁻²⁴ out to far stops at its most.
    let dense = SpawnScatter {
        gap: Num::EPSILON,
        ..scatter
    };
    let mut probes = 0;
    let stopped = dense.place(
        center,
        |_| 0,
        |_| {
            probes += 1;
            false
        },
    );
    assert_eq!(stopped, center);
    assert_eq!(probes, SpawnScatter::PROBES_MOST);
    // A gap of 0, a near out of order or past far, and a negative near do not hold.
    for broken in [
        SpawnScatter {
            gap: Num::ZERO,
            ..scatter
        },
        SpawnScatter {
            near: [Num::int(30), Num::int(20)],
            ..scatter
        },
        SpawnScatter {
            far: Num::int(25),
            ..scatter
        },
        SpawnScatter {
            near: [Num::int(-1), Num::int(20)],
            ..scatter
        },
    ] {
        assert!(!broken.holds(), "{broken:?}");
    }
}
