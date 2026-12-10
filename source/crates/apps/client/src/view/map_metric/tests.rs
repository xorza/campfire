use bevy::math::Vec3;
use campfire_geometry::Metric;
use campfire_math::Num;
use campfire_sim::Position;
use campfire_units::HeightGrid;

use crate::view::ground_heights::GroundHeights;
use crate::view::map_metric::{self, MapMetric};

#[test]
fn a_position_stands_on_the_drawn_ground_of_a_planar_map_and_is_its_own_point_on_a_spatial_one() {
    // Ground 8 samples high everywhere, a step of 0.5 m: 4 m under every point. A position 2 m
    // up at (3, 0) draws at 4 + 2 = 6 m on a planar map, and at its own 2 m on a spatial one.
    let grid = HeightGrid::new(
        [Num::int(-10), Num::int(-10)],
        Num::int(10),
        Num::from_bits(1 << (Num::FRAC_BITS - 1)),
        4,
        vec![8; 16],
    )
    .unwrap();
    let heights = GroundHeights::of(grid, None);
    let position = Position::from((3, 2, 0));
    let planar = MapMetric(Metric::Planar).lifts(Some(&heights));
    assert_eq!(
        map_metric::ground(position, planar),
        Vec3::new(3.0, 6.0, 0.0)
    );
    let spatial = MapMetric(Metric::Spatial).lifts(Some(&heights));
    assert_eq!(
        map_metric::ground(position, spatial),
        Vec3::new(3.0, 2.0, 0.0)
    );
}
