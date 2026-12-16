use std::f32::consts::PI;

use super::*;

/// A step of 1/32 s, exact in binary.
const STEP: f32 = 1.0 / 32.0;

/// The seed of the run's dice.
const SEED: u64 = 11;

/// Springs of a pitch's stiffness 0.5 and a roll's 0.25, each damped by half, axes kept whole, no
/// kick, and limits of 0.05 rad.
const PLAY: ChassisPlay = ChassisPlay {
    pitch_stiffness: 0.5,
    roll_stiffness: 0.25,
    pitch_damping: 0.5,
    roll_damping: 0.5,
    axial_damping: 1.0,
    forward_pitch: 0.0,
    lateral_roll: 0.0,
    accelerating: 0.05,
    braking: 0.05,
    ride: RidePlay::Treads,
};

/// The poses at the steps of a chassis of `play`, facing `x`, as `velocities` and `normal` carry
/// it, one step for each velocity, from a start at none moving at the first.
fn tilts(play: ChassisPlay, normal: Vec3, velocities: &[Vec3]) -> Vec<Pose> {
    let root = Entity::from_raw_u32(1).unwrap();
    let mut run = ChassisRun::new(SEED);
    let first = velocities.first().copied().unwrap_or(Vec3::ZERO);
    run.add(root, play, first);
    velocities
        .iter()
        .map(|&velocity| {
            run.step(STEP, |_| {
                Some(Ride {
                    yaw: 0.0,
                    velocity,
                    normal,
                })
            });
            run.sprung[0].now
        })
        .collect()
}

fn close(tilts: &[Pose], pitches: &[f32], rolls: &[f32]) {
    assert_eq!(tilts.len(), pitches.len());
    assert_eq!(tilts.len(), rolls.len());
    for ((tilt, pitch), roll) in tilts.iter().zip(pitches).zip(rolls) {
        assert!((tilt.pitch - pitch).abs() < 1e-6, "{tilts:?}");
        assert!((tilt.roll - roll).abs() < 1e-6, "{tilts:?}");
    }
}

#[test]
fn a_chassis_settles_on_its_springs_toward_the_slope_under_it() {
    let still = [Vec3::ZERO; 3];
    // Uphill ahead, a normal of −0.2 along its facing: a ground pitch of −0.2 × π/2 = −0.1π, nose
    // up. The rate is 0.5 × 0.1π = 0.05π down the first step, −0.05π; then −0.05π − 0.5 × 0.05π +
    // 0.5 × 0.05π, the same, −0.1π; then −0.05π + 0.025π, −0.125π, past the ground's, a spring's.
    let up = tilts(PLAY, Vec3::new(-0.2, 1.0, 0.0), &still);
    close(&up, &[-0.05 * PI, -0.1 * PI, -0.125 * PI], &[0.0; 3]);
    // Downhill, a rate down is halved: 0.05π halved, 0.025π.
    let down = tilts(PLAY, Vec3::new(0.2, 1.0, 0.0), &still[..1]);
    close(&down, &[0.025 * PI], &[0.0]);
    // Its left down, a normal of 0.2 along its left, −z: a ground roll of 0.1π, at the roll's 0.25,
    // 0.025π, with no halving.
    let left = tilts(PLAY, Vec3::new(0.0, 1.0, -0.2), &still[..1]);
    close(&left, &[0.0], &[0.025 * PI]);
    // Axes kept half, the pitch moves half its rate: −0.025π.
    let halved = ChassisPlay {
        axial_damping: 0.5,
        ..PLAY
    };
    close(
        &tilts(halved, Vec3::new(-0.2, 1.0, 0.0), &still[..1]),
        &[-0.025 * PI],
        &[0.0],
    );
}

#[test]
fn a_chassis_rocks_as_it_accelerates_held_within_its_limits() {
    // From rest to 4 m/s along its facing in a step, a change of 4 × 1/32 = 0.125 a step: by a
    // factor of 1, a kick of −0.125 to the pitch's rate after the first step's tilt, 0. The next,
    // its spring and damper take −0.125 to −0.0625, the tilt −0.0625, then the kick is held at the
    // accelerating limit, −0.05; the next, −0.0625 + 0.025 + 0.03125 = −0.00625, a tilt of
    // −0.05625, held at −0.05 again.
    let rocking = ChassisPlay {
        forward_pitch: 1.0,
        ..PLAY
    };
    let ahead = Vec3::new(4.0, 0.0, 0.0);
    let pitched = tilts(rocking, Vec3::Y, &[Vec3::ZERO, ahead, ahead, ahead]);
    close(&pitched, &[0.0, 0.0, -0.0625, -0.05625], &[0.0; 4]);
    // Across, to 4 m/s along its left, −z, by a roll's factor of 0.4: a kick of −0.05 to the roll's
    // rate, at the roll's springs, −0.05 + 0.25 × 0 + 0.5 × 0.05 = −0.025.
    let leaning = ChassisPlay {
        lateral_roll: 0.4,
        ..PLAY
    };
    let left = Vec3::new(0.0, 0.0, -4.0);
    let rolled = tilts(leaning, Vec3::Y, &[Vec3::ZERO, left, left]);
    close(&rolled, &[0.0; 3], &[0.0, 0.0, -0.025]);
}

#[test]
fn a_wheel_bounces_by_its_share_of_its_speed_and_lifts_its_body_off_the_ground() {
    // Wheels of a kick of 0.08 rad a step at 10 m/s, 4 m long and 2 m wide by half.
    let wheels = WheelPlay {
        bounce: Some(BouncePlay {
            kick: 0.08,
            speed: 10.0,
        }),
        length: 4.0,
        width: 2.0,
    };
    let play = |ride| ChassisPlay { ride, ..PLAY };
    let corner = ViewDice::new(SEED).below(NonZeroUsize::new(4).unwrap());
    let sign = |minus: bool| if minus { -1.0 } else { 1.0 };
    let (pitch_sign, roll_sign) = (sign(corner.is_multiple_of(2)), sign(corner < 2));
    // At 5 m/s on level ground, a share of ½: a kick of 0.04, both rates 0 below 0.01 and 0.005,
    // by the corner drawn. The pitch's spring damps its rate by half, to ±0.02, and a rate down
    // halves again, to 0.01; the roll's to ±0.01.
    let at_five = [Vec3::new(5.0, 0.0, 0.0)];
    let pitch = if pitch_sign > 0.0 { 0.01 } else { -0.02 };
    let roll = 0.01 * roll_sign;
    let bounced = tilts(play(RidePlay::Wheels(wheels)), Vec3::Y, &at_five);
    close(&bounced, &[pitch], &[roll]);
    // Its body stands at its half length and half width by the sines of its tilt, over 4.
    let height = (4.0 * pitch.sin().abs() + 2.0 * roll.sin().abs()) / 4.0;
    assert!((bounced[0].height - height).abs() < 1e-7, "{bounced:?}");
    // A motorcycle halves no rate and never rolls: ±0.02 of pitch, its height of it alone.
    let biked = tilts(play(RidePlay::Motorcycle(wheels)), Vec3::Y, &at_five);
    close(&biked, &[0.02 * pitch_sign], &[0.0]);
    let height = 4.0 * 0.02_f32.sin() / 4.0;
    assert!((biked[0].height - height).abs() < 1e-7, "{biked:?}");
    // At a tenth of its speed or of no bounce, it does not bounce: level, at none.
    let level = Pose::default();
    let slow = tilts(play(RidePlay::Wheels(wheels)), Vec3::Y, &[Vec3::X]);
    assert_eq!(slow, [level]);
    let still = WheelPlay {
        bounce: None,
        ..wheels
    };
    assert_eq!(
        tilts(play(RidePlay::Wheels(still)), Vec3::Y, &at_five),
        [level]
    );
    // Past π/8 of pitch off the ground its divisor falls below 4: at 0.5, (π/2 + 0.5 − π/8)/0.5.
    let pitched = Pose {
        pitch: 0.5,
        ..level
    };
    let divisor = (4.0 * FRAC_PI_8 + (0.5 - FRAC_PI_8)) / 0.5;
    assert!((wheels.height(pitched, level) - 4.0 * 0.5_f32.sin() / divisor).abs() < 1e-7);
    assert!((wheels.height(pitched, pitched)).abs() < 1e-7);
}

#[test]
fn a_chassis_in_the_air_levels_tilts_by_its_velocity_and_sways() {
    // A pitch of −0.1 and a roll of 0.2 a metre a step along and across its facing, its climb's
    // angle whole, a rudder of 0.2 rad at 0.5 rad a step and an elevator of 0.1 at 0.25.
    let swaying = AirPlay {
        speed_pitch: -0.1,
        speed_roll: 0.2,
        climb_pitch: 1.0,
        rudder: Some(SwayPlay {
            angle: 0.2,
            rate: 0.5,
        }),
        elevator: Some(SwayPlay {
            angle: 0.1,
            rate: 0.25,
        }),
    };
    let air = |air| ChassisPlay {
        ride: RidePlay::Air(air),
        ..PLAY
    };
    // At 3.2 m/s ahead, 0.1 m a step, over a slope it ignores: the first step's pitch its
    // elevator's alone, 0.1 cos 0.25, its yaw 0.2 sin 0.5, and its speed adds 0.01 to its pitch;
    // the next, its spring takes half of that back, 0.005, under 0.1 cos 0.5, at a yaw of 0.2 sin 1.
    let ahead = Vec3::new(3.2, 0.0, 0.0);
    let flown = tilts(air(swaying), Vec3::new(-0.2, 1.0, 0.0), &[ahead; 2]);
    let pitches = [0.1 * 0.25_f32.cos(), 0.005 + 0.1 * 0.5_f32.cos()];
    close(&flown, &pitches, &[0.0; 2]);
    assert!(
        (flown[0].yaw - 0.2 * 0.5_f32.sin()).abs() < 1e-7,
        "{flown:?}"
    );
    assert!(
        (flown[1].yaw - 0.2 * 1.0_f32.sin()).abs() < 1e-7,
        "{flown:?}"
    );
    assert_eq!([flown[0].height, flown[1].height], [0.0; 2]);
    // Climbing at 45° ahead, 0.1 m a step each way, with no sway: −π/4 + 0.01 to its pitch, which
    // its spring takes halfway back, −π/8 + 0.005. Moving left, −z, by 0.1 m a step: −0.02 to its
    // roll, of which its spring takes a quarter back, −0.015.
    let still = AirPlay {
        rudder: None,
        elevator: None,
        ..swaying
    };
    let climbing = Vec3::new(3.2, 3.2, 0.0);
    let climbed = tilts(air(still), Vec3::Y, &[climbing; 2]);
    close(&climbed, &[0.0, -FRAC_PI_8 + 0.005], &[0.0; 2]);
    let left = Vec3::new(0.0, 0.0, -3.2);
    let rolled = tilts(air(still), Vec3::Y, &[left; 2]);
    close(&rolled, &[0.0; 2], &[0.0, -0.015]);
    assert_eq!([rolled[0].yaw, rolled[1].yaw], [0.0; 2]);
}

#[test]
fn a_tilt_pitches_its_nose_and_rolls_its_left_down_and_draws_between_its_steps() {
    // A pitch of 0.1 takes its facing, x, down; a roll of 0.1 its left, −z, down; a yaw of 0.1
    // its facing toward its left.
    let level = Pose::default();
    let turned = |pose: Pose, way: Vec3| pose.turn() * way;
    let nose = turned(
        Pose {
            pitch: 0.1,
            ..level
        },
        Vec3::X,
    );
    assert!((nose - Vec3::new(0.1_f32.cos(), -0.1_f32.sin(), 0.0)).length() < 1e-6);
    let side = turned(Pose { roll: 0.1, ..level }, Vec3::NEG_Z);
    assert!((side - Vec3::new(0.0, -0.1_f32.sin(), -0.1_f32.cos())).length() < 1e-6);
    let yawed = turned(Pose { yaw: 0.1, ..level }, Vec3::X);
    assert!((yawed - Vec3::new(0.1_f32.cos(), 0.0, -0.1_f32.sin())).length() < 1e-6);
    // A quarter of the way from the first step's tilt, −0.05π, to the second's, −0.1π.
    let root = Entity::from_raw_u32(1).unwrap();
    let mut run = ChassisRun::new(SEED);
    run.add(root, PLAY, Vec3::ZERO);
    let carried = |_| {
        Some(Ride {
            yaw: 0.0,
            velocity: Vec3::ZERO,
            normal: Vec3::new(-0.2, 1.0, 0.0),
        })
    };
    run.step(STEP, carried);
    run.step(STEP, carried);
    let poses: Vec<(Entity, Pose)> = run.poses(0.25).collect();
    assert_eq!(poses.len(), 1);
    assert_eq!(poses[0].0, root);
    let quarter = poses[0].1;
    assert!((quarter.pitch + 0.0625 * PI).abs() < 1e-6, "{poses:?}");
    assert_eq!([quarter.roll, quarter.yaw, quarter.height], [0.0; 3]);
    // A drawing gone takes its chassis with it.
    run.step(STEP, |_| None);
    assert_eq!(run.poses(0.0).count(), 0);
}
