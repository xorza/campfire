use super::*;
use crate::view::effects::chassis_run::overlap::RiddenOver;

/// A step of 1/32 s, exact in binary.
const STEP: f32 = 1.0 / 32.0;

/// The seed of the run's dice.
const SEED: u64 = 11;

/// Zero Hour's ride, as the import writes it.
const RIDES: RidePhysics = RidePhysics {
    overlap_share: 0.8,
    rough: 5.0,
    rough_most: 0.5,
    ramp_end: 0.5,
    ramp_rise: 0.2,
    leave_kick: PI / 128.0,
    lift_fall: 0.2,
    still_climb: 0.001,
    wheel_spring: 0.9,
    wheel_steer: 0.1,
};

/// Springs of a pitch's stiffness 0.5 and a roll's 0.25, each damped by half, axes kept whole, no
/// kick, and limits of 0.05 rad.
const PLAY: SprungPlay = SprungPlay {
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
    rock: None,
};

/// The poses at the steps of a chassis of `play`, facing `x`, as `velocities` and `normal` carry
/// it, one step for each velocity, from a start at none moving at the first.
fn tilts(play: SprungPlay, normal: Vec3, velocities: &[Vec3]) -> Vec<Pose> {
    let root = Entity::from_raw_u32(1).unwrap();
    let mut run = ChassisRun::new(RIDES, SEED);
    let first = velocities.first().copied().unwrap_or(Vec3::ZERO);
    run.add(root, ChassisPlay::Sprung(play), first);
    velocities
        .iter()
        .map(|&velocity| {
            run.step(STEP, |_| {
                Some(Ride {
                    yaw: 0.0,
                    velocity,
                    normal,
                    turning: Turning::Straight,
                    over: None,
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
    let halved = SprungPlay {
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
    let rocking = SprungPlay {
        forward_pitch: 1.0,
        ..PLAY
    };
    let ahead = Vec3::new(4.0, 0.0, 0.0);
    let pitched = tilts(rocking, Vec3::Y, &[Vec3::ZERO, ahead, ahead, ahead]);
    close(&pitched, &[0.0, 0.0, -0.0625, -0.05625], &[0.0; 4]);
    // Across, to 4 m/s along its left, −z, by a roll's factor of 0.4: a kick of −0.05 to the roll's
    // rate, at the roll's springs, −0.05 + 0.25 × 0 + 0.5 × 0.05 = −0.025.
    let leaning = SprungPlay {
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
        suspension: None,
        length: 4.0,
        width: 2.0,
    };
    let play = |ride| SprungPlay { ride, ..PLAY };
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
    let air = |air| SprungPlay {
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
    // A quarter of the way from the first step's tilt, −0.05π, to the second's, −0.1π; and two
    // floating drawings, one added after the first step, whose rock of a pitch of 0.5 rad at
    // 0.4π a step and a roll of no rate stands, a quarter past the first step, at a phase of
    // 1.25 × 0.4π = π/2 for both: pitched 0.5 rad down, rolled none.
    let [root, floating, late] = [1, 2, 3].map(|at| Entity::from_raw_u32(at).unwrap());
    let sway = |rate| SwayPlay { angle: 0.5, rate };
    let rocking = ChassisPlay::Sprung(SprungPlay {
        rock: Some(RockPlay {
            pitch: sway(0.4 * PI),
            roll: sway(0.0),
        }),
        ..PLAY
    });
    let mut run = ChassisRun::new(RIDES, SEED);
    run.add(root, ChassisPlay::Sprung(PLAY), Vec3::ZERO);
    run.add(floating, rocking, Vec3::ZERO);
    let carried = |_| {
        Some(Ride {
            yaw: 0.0,
            velocity: Vec3::ZERO,
            normal: Vec3::new(-0.2, 1.0, 0.0),
            turning: Turning::Straight,
            over: None,
        })
    };
    run.step(STEP, carried);
    run.add(late, rocking, Vec3::ZERO);
    run.step(STEP, carried);
    let poses: Vec<ChassisDrawn> = run.poses(0.25).collect();
    let roots: Vec<Entity> = poses.iter().map(|drawn| drawn.root).collect();
    assert_eq!(roots, [root, floating, late]);
    let quarter = poses[0].pose;
    assert!((quarter.pitch + 0.0625 * PI).abs() < 1e-6, "{poses:?}");
    assert_eq!([quarter.roll, quarter.yaw, quarter.height], [0.0; 3]);
    assert_eq!(poses[0].rock, Quat::IDENTITY);
    let pitched = Pose {
        pitch: 0.5,
        ..Pose::default()
    };
    for drawn in &poses[1..] {
        assert!(drawn.rock.abs_diff_eq(pitched.turn(), 1e-6), "{poses:?}");
    }
    // Their springs' poses are their own: the late one has stepped once.
    assert_eq!(poses[1].pose, quarter);
    assert_ne!(poses[2].pose, quarter);
    // A drawing gone takes its chassis with it.
    run.step(STEP, |_| None);
    assert_eq!(run.poses(0.0).count(), 0);
}

#[test]
fn a_thrust_wobbles_its_pitch_and_yaw_between_its_ends_and_spins_the_short_way() {
    // A wobble of 0.25 rad a step between −1 and 1, and a spin of 1 rad a step; a spin of −1 rad
    // a step that does not wobble.
    let wobbly = ThrustPlay {
        wobble: Some(WobblePlay {
            rate: 0.25,
            least: -1.0,
            most: 1.0,
        }),
        roll: 1.0,
    };
    let spinning = ThrustPlay {
        wobble: None,
        roll: -1.0,
    };
    let [first, second] = [1, 2].map(|at| Entity::from_raw_u32(at).unwrap());
    let mut run = ChassisRun::new(RIDES, SEED);
    run.add(first, ChassisPlay::Thrust(wobbly), Vec3::ZERO);
    run.add(second, ChassisPlay::Thrust(spinning), Vec3::ZERO);
    let carried = |_| {
        Some(Ride {
            yaw: 0.0,
            velocity: Vec3::ZERO,
            normal: Vec3::Y,
            turning: Turning::Straight,
            over: None,
        })
    };
    let mut wobbles = Vec::new();
    let mut rolls = Vec::new();
    for _ in 0..16 {
        run.step(STEP, carried);
        let [wobbled, spun] = [0, 1].map(|at| run.thrusts[at].now);
        assert_eq!(wobbled.yaw, wobbled.pitch);
        assert_eq!(wobbled.height, 0.0);
        assert_eq!([spun.pitch, spun.yaw, spun.height], [0.0; 3]);
        wobbles.push(wobbled.pitch);
        rolls.push([wobbled.roll, spun.roll]);
    }
    // Up by 0.25 below 1 − 2 × 0.25 = 0.5, then by 0.125 to 1, where it turns; down by 0.25 while
    // at or above −1 + 0.5 = −0.5, then by 0.125 to −1, where it turns again.
    assert_eq!(
        wobbles,
        [
            0.25, 0.5, 0.625, 0.75, 0.875, 1.0, 0.75, 0.5, 0.25, 0.0, -0.25, -0.5, -0.75, -0.875,
            -1.0, -0.75
        ]
    );
    // The spin past π, at 4 rad, turns a whole turn back, 4 − 2π, and so does −4 the other way.
    assert_eq!(rolls[..3], [[1.0, -1.0], [2.0, -2.0], [3.0, -3.0]]);
    assert_eq!(rolls[3], [4.0 - TAU, -4.0 + TAU]);
    // Its pose before turns with it, so halfway from its third step to its fourth it stands at
    // 3.5 − 2π, not halfway round the other way.
    let mut fresh = ChassisRun::new(RIDES, SEED);
    fresh.add(first, ChassisPlay::Thrust(wobbly), Vec3::ZERO);
    for _ in 0..4 {
        fresh.step(STEP, carried);
    }
    let poses: Vec<ChassisDrawn> = fresh.poses(0.5).collect();
    assert_eq!(poses.len(), 1);
    assert!((poses[0].pose.roll - (3.5 - TAU)).abs() < 1e-6, "{poses:?}");
    // A thrust has no wheels.
    assert_eq!(poses[0].wheels, None);
    // A drawing gone takes its thrust with it.
    run.step(STEP, |root| {
        (root == first).then(|| carried(root)).flatten()
    });
    let left: Vec<Entity> = run.poses(0.0).map(|drawn| drawn.root).collect();
    assert_eq!(left, [first]);
}

/// The wheels at the steps of a chassis of the wheels `wheels` and `PLAY`'s springs, facing `x`,
/// on ground of `normal`, one step for each of `rides`' velocity and turning, from a start at
/// none moving at the first.
fn rolls(ride: RidePlay, normal: Vec3, rides: &[(Vec3, Turning)]) -> Vec<WheelPose> {
    let root = Entity::from_raw_u32(1).unwrap();
    let mut run = ChassisRun::new(RIDES, SEED);
    let first = rides.first().map_or(Vec3::ZERO, |&(velocity, _)| velocity);
    run.add(
        root,
        ChassisPlay::Sprung(SprungPlay { ride, ..PLAY }),
        first,
    );
    rides
        .iter()
        .map(|&(velocity, turning)| {
            run.step(STEP, |_| {
                Some(Ride {
                    yaw: 0.0,
                    velocity,
                    normal,
                    turning,
                    over: None,
                })
            });
            run.sprung[0].wheels.now
        })
        .collect()
}

#[test]
fn a_suspension_steers_and_lowers_its_wheels_and_its_tires_roll_and_slide() {
    // Wheels 4 m long and 2 m wide by half, of no bounce, on a suspension that steers 0.5 rad
    // and lowers them 0.5 m at most.
    let suspended = WheelPlay {
        bounce: None,
        suspension: Some(SuspensionPlay {
            lowest: -0.5,
            steer: 0.5,
        }),
        length: 4.0,
        width: 2.0,
    };
    let wheels = RidePlay::Wheels(suspended);
    // At 4 m/s ahead, 0.125 m a step, turning left two steps and then straight two: it rolls
    // 0.125 m a step; its rear slides a step for each step its unit turned the step before, so
    // from the second step to the third; its front steers a tenth of the way to 0.5, then to 0.
    let ahead = Vec3::new(4.0, 0.0, 0.0);
    let turns = [
        Turning::Left,
        Turning::Left,
        Turning::Straight,
        Turning::Straight,
    ];
    let driven = rolls(wheels, Vec3::Y, &turns.map(|turning| (ahead, turning)));
    let rolled: Vec<f64> = driven.iter().map(|pose| pose.rolled).collect();
    assert_eq!(rolled, [0.125, 0.25, 0.375, 0.5]);
    let slid: Vec<f64> = driven.iter().map(|pose| pose.slid).collect();
    assert_eq!(slid, [0.0, 1.0, 2.0, 2.0]);
    let steers: Vec<f32> = driven.iter().map(|pose| pose.steer).collect();
    let steered = [0.05, 0.05 + 0.045, 0.095 - 0.0095, 0.0855 - 0.00855];
    for (steer, expected) in steers.iter().zip(steered) {
        assert!((steer - expected).abs() < 1e-6, "{steers:?}");
    }
    // On level ground its offsets stay 0.
    assert!(driven.iter().all(|pose| pose.heights == [0.0; 4]));
    // Backing, turning right: it rolls back and steers the other way, left, 0.05; and turning
    // the step before, its rear slides back.
    let back = Vec3::new(-4.0, 0.0, 0.0);
    let backed = rolls(
        wheels,
        Vec3::Y,
        &[(back, Turning::Right), (back, Turning::Right)],
    );
    assert_eq!([backed[1].rolled, backed[1].slid], [-0.25, -1.0]);
    assert!((backed[0].steer - 0.05).abs() < 1e-6, "{backed:?}");
    // Treads roll and slide too, but neither steer nor lower.
    let treads = rolls(RidePlay::Treads, Vec3::Y, &[(ahead, Turning::Left); 2]);
    assert_eq!([treads[1].rolled, treads[1].slid], [0.25, 1.0]);
    assert_eq!(treads[1].steer, 0.0);
    // Uphill, a ground pitch of −0.1π, it pitches −0.05π its first step, 0.05π above the ground:
    // a pitch's lift of p = 4 sin 0.05π, its front up p/4 at once, its rear down by half of
    // 0.9 × (−p/2 − p/3) = −0.75p; then level with the ground, its front down half its way to 0
    // and its rear up to 0 at once.
    let still = [(Vec3::ZERO, Turning::Straight); 2];
    let uphill = rolls(wheels, Vec3::new(-0.2, 1.0, 0.0), &still);
    let p = 4.0 * (0.05 * PI).sin();
    let [front, rear] = [p / 4.0, -0.375 * p];
    let close = |heights: [f32; 4], expected: [f32; 4]| {
        for (height, expected) in heights.iter().zip(expected) {
            assert!((height - expected).abs() < 1e-6, "{heights:?}");
        }
    };
    close(uphill[0].heights, [front, front, rear, rear]);
    close(uphill[1].heights, [front / 2.0, front / 2.0, 0.0, 0.0]);
    // A suspension that lowers 0.1 m at most holds its rear there.
    let shallow = RidePlay::Wheels(WheelPlay {
        suspension: Some(SuspensionPlay {
            lowest: -0.1,
            steer: 0.5,
        }),
        ..suspended
    });
    let held = rolls(shallow, Vec3::new(-0.2, 1.0, 0.0), &still[..1]);
    close(held[0].heights, [front, front, -0.1, -0.1]);
    // Its left down, a ground roll of 0.1π, it rolls 0.025π its first step, 0.075π short: a
    // roll's lift of r = 2 sin −0.075π, its left down by half of 0.9 × (r/3 + r/2) = 0.75r and its
    // right up −r/4 at once. A motorcycle's roll lowers none.
    let tilted = Vec3::new(0.0, 1.0, -0.2);
    let rolled = rolls(wheels, tilted, &still[..1]);
    let r = 2.0 * (-0.075 * PI).sin();
    let [left, right] = [0.375 * r, -r / 4.0];
    close(rolled[0].heights, [left, right, left, right]);
    let biked = rolls(RidePlay::Motorcycle(suspended), tilted, &still[..1]);
    close(biked[0].heights, [0.0; 4]);
    // A tire of 0.25 rad a metre and a slide of 0.5 rad a step turns its front 0.5 × 0.25 at
    // the fourth step and its rear 2 × 0.5 more; one rolled back a metre, a turn less one.
    assert_eq!(driven[3].spin(Axle::Front, 0.25, 0.5), 0.125);
    assert_eq!(driven[3].spin(Axle::Rear, 0.25, 0.5), 1.125);
    let behind = WheelPose {
        rolled: -1.0,
        ..WheelPose::default()
    };
    assert!((behind.spin(Axle::Front, 1.0, 0.0) - (TAU - 1.0)).abs() < 1e-6);
    // Drawn a quarter of the way from its third step to its fourth.
    let mut run = ChassisRun::new(RIDES, SEED);
    let root = Entity::from_raw_u32(1).unwrap();
    run.add(
        root,
        ChassisPlay::Sprung(SprungPlay {
            ride: wheels,
            ..PLAY
        }),
        ahead,
    );
    for turning in turns {
        run.step(STEP, |_| {
            Some(Ride {
                yaw: 0.0,
                velocity: ahead,
                normal: Vec3::Y,
                turning,
                over: None,
            })
        });
    }
    let drawn = run.poses(0.25).next().unwrap().wheels.unwrap();
    assert_eq!([drawn.rolled, drawn.slid], [0.40625, 2.0]);
}

/// The poses at the steps of a chassis of `play` riding by `rides`, facing `x` on level ground at
/// `velocity`, as each step's unit it drives over is.
fn overrun(
    rides: RidePhysics,
    play: SprungPlay,
    velocity: Vec3,
    overs: &[Option<Overlap>],
) -> Vec<Pose> {
    let root = Entity::from_raw_u32(1).unwrap();
    let mut run = ChassisRun::new(rides, SEED);
    run.add(root, ChassisPlay::Sprung(play), velocity);
    overs
        .iter()
        .map(|&over| {
            run.step(STEP, |_| {
                Some(Ride {
                    yaw: 0.0,
                    velocity,
                    normal: Vec3::Y,
                    turning: Turning::Straight,
                    over,
                })
            });
            run.sprung[0].now
        })
        .collect()
}

#[test]
fn a_tread_rides_up_the_unit_it_drives_over_sits_on_it_and_drops_as_it_leaves() {
    // A unit 2 m tall 3 m ahead, of radii 5 together, a reach of 0.8 × 5 = 4: a share of
    // 1 − 3/4 = 0.25, below half, so a ramp, a lift of 2 × 2 × 0.25 = 1; still, it shakes none,
    // so the way (1, 0.2, 0) under the up (0, 1, 0) gives across (0, 0, 1) and a normal of
    // (−0.2, 1, 0) over √1.04, a ground pitch g of −0.2/√1.04 × π/2, nose up.
    let ramp = |at: f32| Overlap {
        toward: Vec3::new(at, 0.0, 0.0),
        radii: 5.0,
        ridden: RiddenOver::Ramp(2.0),
    };
    let g = -0.2 / 1.04_f32.sqrt() * FRAC_PI_2;
    let kick = PI / 128.0;
    // Two steps up the ramp: the rate 0.5g, then 0.5g + 0.25g − 0.25g, the pitch 0.5g and g. Then
    // 1 m off, a share of 0.75, its top, level: −0.5g − 0.25g = −0.25g down, halved, −0.125g, the
    // pitch 0.875g. Then it leaves, lifted: its rate kicked by π/128 and no spring while it falls,
    // so its pitch goes on by its rate, −0.125g + π/128, each step to the ground, 0.75g + π/128,
    // 0.625g + 2π/128, 0.5g + 3π/128.
    let rate = -0.125 * g + kick;
    let pitches = [
        0.5 * g,
        g,
        0.875 * g,
        0.875 * g + rate,
        0.875 * g + 2.0 * rate,
        0.875 * g + 3.0 * rate,
    ];
    // Its lift rises to 1, drawn at half, falls 0.2 to 0.8 and rises to 1 again; to the top's 2,
    // drawn at 1, falls to 1.8; then falls by a rate 0.2 lower each step, 1.4, 0.8, and to the
    // ground, drawn at 0.9, 0.7 and 0.4.
    let heights = [0.5, 0.5, 1.0, 0.9, 0.7, 0.4];
    let over = [
        Some(ramp(3.0)),
        Some(ramp(3.0)),
        Some(ramp(1.0)),
        None,
        None,
        None,
        None,
    ];
    let ridden = overrun(RIDES, PLAY, Vec3::ZERO, &over);
    close(&ridden[..6], &pitches, &[0.0; 6]);
    for (pose, height) in ridden.iter().zip(heights) {
        assert!((pose.height - height).abs() < 1e-6, "{ridden:?}");
    }
    // On the ground again its spring pulls: −0.5 × its pitch, less half its rate, down, halved.
    let back = 0.5 * (0.5 * rate - 0.5 * pitches[5]);
    close(&ridden[6..], &[pitches[5] + back], &[0.0]);
    assert_eq!(ridden[6].height, 0.0);
    // A lift that falls 0.1 a step rises to 1 again, drawn at half, falls to 0.9 and rises to 1
    // again; to 2, drawn at 1, falls to 1.9; then by a rate 0.1 lower each step, 1.7, 1.4, 1,
    // drawn at 0.95, 0.85 and 0.7.
    let slow = RidePhysics {
        lift_fall: 0.1,
        ..RIDES
    };
    let floated = overrun(slow, PLAY, Vec3::ZERO, &over[..6]);
    let heights = [0.5, 0.5, 1.0, 0.95, 0.85, 0.7];
    for (pose, height) in floated.iter().zip(heights) {
        assert!((pose.height - height).abs() < 1e-6, "{floated:?}");
    }
    // Two centers that lie within half their radii alone, 2.5 m, ride none of a unit 3 m off.
    let near = RidePhysics {
        overlap_share: 0.5,
        ..RIDES
    };
    let passed = overrun(near, PLAY, Vec3::ZERO, &over[..2]);
    assert_eq!(passed, overrun(near, PLAY, Vec3::ZERO, &[None, None]));
    // A unit ridden flat at 0.5 m sits on it at any share, level, drawn at 0.25; one 4 m off,
    // past the reach, lifts it none but keeps its spring, as an overlap does.
    let flat = Overlap {
        ridden: RiddenOver::Flat(0.5),
        ..ramp(3.0)
    };
    let sits = overrun(RIDES, PLAY, Vec3::ZERO, &[Some(flat), Some(ramp(4.0))]);
    close(&sits, &[0.0, 0.0], &[0.0, 0.0]);
    assert_eq!([sits[0].height, sits[1].height], [0.25, 0.15]);
    // At 8 m/s, 0.25 m a step, it shakes 5 × 0.25² = 0.3125 each way on its top: the normal
    // (x, 1, z) of the dice's first two draws, its ground pitch x × π/2 and its roll −z × π/2,
    // each spring's first step toward it, a rate down halved.
    let mut dice = ViewDice::new(SEED);
    let [x, z] = [(); 2].map(|()| dice.between(-0.3125, 0.3125));
    let normal = Vec3::new(x, 1.0, z).normalize();
    let pitch = 0.5 * normal.x * FRAC_PI_2;
    let pitch = if pitch > 0.0 { pitch * 0.5 } else { pitch };
    let roll = 0.25 * -normal.z * FRAC_PI_2;
    let shaken = overrun(RIDES, PLAY, Vec3::new(8.0, 0.0, 0.0), &[Some(ramp(1.0))]);
    close(&shaken, &[pitch], &[roll]);
    assert_ne!(normal, Vec3::Y);
    // Wheels ride nothing they drive over, a ramp that tilts treads among it: on level ground,
    // still, they stand as they would.
    let wheels = SprungPlay {
        ride: RidePlay::Wheels(WheelPlay {
            bounce: None,
            suspension: None,
            length: 4.0,
            width: 2.0,
        }),
        ..PLAY
    };
    let rolled = overrun(RIDES, wheels, Vec3::ZERO, &[Some(ramp(3.0)), None]);
    assert_eq!(rolled, overrun(RIDES, wheels, Vec3::ZERO, &[None, None]));
}
