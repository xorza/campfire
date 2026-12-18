use campfire_math::Num;

use super::*;

#[test]
fn a_region_is_a_simple_polygon_of_points_within_the_bounds() {
    let bounds = Bounds::new([Num::ZERO; 2], [Num::int(10); 2]).unwrap();
    let ground = |x, z| MapPoint::ground(x, z);
    let triangle = RegionData(vec![ground(1, 1), ground(5, 1), ground(1, 5)]);
    let polygon = triangle.region(Metric::Planar, bounds).unwrap();
    let int = Num::int;
    assert_eq!(
        polygon.points(),
        [[int(1), int(1)], [int(5), int(1)], [int(1), int(5)]]
    );
    // Two points make no polygon, a point past the bounds none, a crossed square none, and a
    // ground point on a spatial map none.
    let line = RegionData(vec![ground(1, 1), ground(5, 1)]);
    assert_eq!(line.region(Metric::Planar, bounds), None);
    let past = RegionData(vec![ground(1, 1), ground(11, 1), ground(1, 5)]);
    assert_eq!(past.region(Metric::Planar, bounds), None);
    let crossed = RegionData(vec![ground(1, 1), ground(5, 5), ground(5, 1), ground(1, 5)]);
    assert_eq!(crossed.region(Metric::Planar, bounds), None);
    assert_eq!(triangle.region(Metric::Spatial, bounds), None);
}
