use super::*;

/// A deck's surface from (0, 1, 2) to (10, 3, 2), 4 wide, rising 2 over its 10 along `x`.
const SURFACE: [Vec3; 4] = [
    Vec3::new(0.0, 1.0, 2.0),
    Vec3::new(10.0, 3.0, 2.0),
    Vec3::new(10.0, 3.0, -2.0),
    Vec3::new(0.0, 1.0, -2.0),
];

#[test]
fn a_ray_meets_a_deck_s_surface_within_its_corners_ahead_of_it() {
    let down = Vec3::NEG_Y;
    // Straight down at x 5, z 1: the surface 1 + 2 × 5 / 10 = 2 high there.
    let hit = surface_hit(Vec3::new(5.0, 50.0, 1.0), down, SURFACE);
    assert_eq!(hit, Some(Vec3::new(5.0, 2.0, 1.0)));
    // Its edges in, at its first end's left corner.
    let hit = surface_hit(Vec3::new(0.0, 50.0, 2.0), down, SURFACE);
    assert_eq!(hit, Some(Vec3::new(0.0, 1.0, 2.0)));
    // Down a slope of 1 in 1 along `−x` from (12, 7, 0): it meets the surface where 7 − s =
    // 1 + 2 (12 − s) / 10, at s = 4.5, x 7.5, height 2.5.
    let slant = Vec3::new(-1.0, -1.0, 0.0);
    let hit = surface_hit(Vec3::new(12.0, 7.0, 0.0), slant, SURFACE);
    assert_eq!(hit, Some(Vec3::new(7.5, 2.5, 0.0)));
    // Past a side, past an end, behind the ray, and along the plane.
    assert_eq!(surface_hit(Vec3::new(5.0, 50.0, 2.5), down, SURFACE), None);
    assert_eq!(surface_hit(Vec3::new(10.5, 50.0, 0.0), down, SURFACE), None);
    assert_eq!(surface_hit(Vec3::new(5.0, 0.0, 0.0), down, SURFACE), None);
    let flat = [
        Vec3::X * 10.0,
        Vec3::X * 10.0 + Vec3::Z,
        Vec3::Z,
        Vec3::ZERO,
    ];
    assert_eq!(surface_hit(Vec3::new(-1.0, 0.0, 0.5), Vec3::X, flat), None);
}
