use campfire_client_files::SwayLookFields;
use campfire_math::Num;

use super::*;

/// A sway toward `x` of a lean of 0.25 rad and a swing of 0.5 rad each 4 s, in `frame`, of no
/// spread, or of a spread of 1.
fn look(frame: SwayFrame, spread: Num) -> SwayLook {
    SwayLook::new(SwayLookFields {
        toward: [Num::ONE, Num::ZERO],
        frame,
        lean: Num::ONE / Num::int(4),
        swing: Num::ONE / Num::int(2),
        period_s: Num::int(4),
        spread,
    })
    .unwrap()
}

#[test]
fn a_sway_leans_its_top_toward_its_way_by_its_lean_and_its_swing() {
    let mut dice = ViewDice::new(3);
    let rest = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let top = |sway: &DrawingSway, s: f32| sway.turn(rest, Duration::from_secs_f32(s)) * Vec3::Y;
    let leant = |angle: f32| Vec3::new(angle.sin(), angle.cos(), 0.0);
    // In the world: at 0 s, 0.25 + 0.5 = 0.75 rad toward x; at 2 s, half a turn, 0.25 − 0.5 =
    // −0.25 rad, away from it; at 1 s, a quarter, the lean alone; at 4 s, a turn, 0.75 again.
    let world = DrawingSway::new(&look(SwayFrame::World, Num::ZERO), &mut dice);
    for (s, angle) in [(0.0, 0.75), (1.0, 0.25), (2.0, -0.25), (4.0, 0.75)] {
        assert!(top(&world, s).abs_diff_eq(leant(angle), 1e-6), "{s}");
    }
    // The world's way is the same whatever its rest: its own forward turns with it.
    let forward = world.turn(rest, Duration::ZERO) * Vec3::X;
    assert!(forward.abs_diff_eq(Quat::from_rotation_z(-0.75) * rest * Vec3::X, 1e-6));
    // In its own frame, turned a quarter about y, its way `x` is the world's −z: at 0 s its top
    // leans 0.75 rad toward −z.
    let own = DrawingSway::new(&look(SwayFrame::Own, Num::ZERO), &mut dice);
    let toward = Vec3::new(0.0, 0.75_f32.cos(), -0.75_f32.sin());
    assert!(top(&own, 0.0).abs_diff_eq(toward, 1e-6));
    // A spread of 1 draws each factor from 0.5 to 1.5, each its own, the dice's next three
    // draws past the six factors of 1 the two before drew.
    let spread = DrawingSway::new(&look(SwayFrame::World, Num::ONE), &mut dice);
    let mut again = ViewDice::new(3);
    for _ in 0..6 {
        again.share();
    }
    let [lean, swing, pace] = [(); 3].map(|()| again.between(0.5, 1.5));
    assert_eq!(spread.lean, 0.25 * lean);
    assert_eq!(spread.swing, 0.5 * swing);
    assert_eq!(spread.pace, std::f32::consts::TAU / 4.0 * pace);
    assert_ne!(lean, swing);
    assert_eq!([world.lean, world.swing], [0.25, 0.5]);
}
