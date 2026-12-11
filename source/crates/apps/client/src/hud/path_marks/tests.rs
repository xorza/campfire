use super::*;

#[test]
fn a_path_lays_a_quad_along_each_leg_and_a_ring_at_each_point_past_the_units_place() {
    // From the unit at the origin to its destination 4 m along x, then to a point 3 m along z
    // from there, 1 m higher; a point on the last skips its empty leg but keeps its ring.
    let points = [
        Vec3::ZERO,
        Vec3::new(4.0, 0.0, 0.0),
        Vec3::new(4.0, 1.0, 3.0),
        Vec3::new(4.0, 1.0, 3.0),
    ];
    let mut shapes = PathShapes::default();
    shapes.add(&points);
    assert_eq!(shapes.lines.len(), 2);
    assert_eq!(shapes.rings.len(), 3);
    // The first leg's quad centers at (2, lift, 0), 4 m long along its local z, which points
    // down x: −z of a transform looking down x is +x.
    let first = shapes.lines[0];
    assert_eq!(first.translation, Vec3::new(2.0, PATH_LIFT, 0.0));
    assert_eq!(first.scale, Vec3::new(LINE_WIDTH, 1.0, 4.0));
    assert!((first.forward().as_vec3() - Vec3::X).length() < 1e-6);
    // The second leg rises 1 m over 3 m: its quad is √10 m long, at the leg's middle, and its
    // local x stays level, so the quad lies flat across the leg.
    let second = shapes.lines[1];
    assert_eq!(second.translation, Vec3::new(4.0, 0.5 + PATH_LIFT, 1.5));
    assert_eq!(second.scale.z, 10.0_f32.sqrt());
    assert!(second.right().as_vec3().y.abs() < 1e-6);
    // Each ring lies flat, its normal up, at its point.
    for (ring, point) in shapes.rings.iter().zip(&points[1..]) {
        assert_eq!(ring.translation, *point + Vec3::Y * PATH_LIFT);
        assert!((ring.rotation * Vec3::Z - Vec3::Y).length() < 1e-6);
        assert_eq!(ring.scale, Vec3::splat(RING_RADIUS));
    }
    // A unit's place alone draws nothing.
    let mut alone = PathShapes::default();
    alone.add(&points[..1]);
    assert_eq!(alone, PathShapes::default());
}
