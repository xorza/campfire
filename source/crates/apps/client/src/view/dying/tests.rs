use std::f32::consts::FRAC_PI_2;

use bevy::ecs::entity::Entity;
use campfire_codec::Toml;

use super::*;
use crate::view::dying::dying_play::DyingPlay;

/// A curve from upright at no speed, its speed growing 2 radians a second each second, to lie at
/// 1 radian, bouncing back at `bounce` of its speed and still below 0.5 radians a second.
const fn curve(bounce: f32) -> ToppleCurve {
    ToppleCurve {
        velocity: 0.0,
        acceleration: 2.0,
        limit: 1.0,
        bounce,
        rest: 0.5,
    }
}

#[test]
fn a_fall_reaches_its_limit_and_bounces_until_its_bounce_is_below_its_rest() {
    // From no speed at 2 rad/s², it reaches 1 rad when t² = 1, at 1 s, at 2 rad/s; before, at
    // 0.5 s, it lies at 2 × 0.5² / 2 = 0.25, and upright before its start.
    let half = curve(0.5);
    assert_eq!(half.angle(-1.0), 0.0);
    assert_eq!(half.angle(0.5), 0.25);
    // Its first bounce rises at 2 × 0.5 = 1 rad/s and falls back after 2 × 1 / 2 = 1 s: at
    // 1.5 s it stands at 1 − 1 × 0.5 + 2 × 0.5² / 2 = 0.75. Its second rises at 0.5, not below
    // its rest, back after 0.5 s: at 2.25 s, 1 − 0.5 × 0.25 + 2 × 0.25² / 2 = 0.9375. Its third
    // would rise at 0.25, below its rest, so from 2.5 s it lies at its limit.
    assert_eq!(half.angle(1.5), 0.75);
    assert_eq!(half.angle(2.25), 0.9375);
    assert_eq!(half.angle(2.5), 1.0);
    assert_eq!(half.angle(60.0), 1.0);
    // A bounce of none lies at the limit from its first touch; one of all its speed rises to
    // its height again each 2 s, at 2.5 s at 1 − 2 × 0.5 + 2 × 0.5² / 2 = 0.25, and lies still
    // after its most bounces, 32 of 2 s each from its first touch at 1 s.
    assert_eq!(curve(0.0).angle(1.5), 1.0);
    assert_eq!(curve(1.0).angle(2.5), 0.25);
    assert_eq!(curve(1.0).angle(1.0 + 64.0 - 1.0), 0.0);
    assert_eq!(curve(1.0).angle(1.0 + 64.0), 1.0);
    // A speed of 1 rad/s and no acceleration reaches 2 rad at 2 s, and bounces none; neither
    // speed nor acceleration never falls.
    let steady = ToppleCurve {
        velocity: 1.0,
        acceleration: 0.0,
        limit: 2.0,
        bounce: 0.5,
        rest: 0.0,
    };
    assert_eq!(steady.angle(1.0), 1.0);
    assert_eq!(steady.angle(3.0), 2.0);
    let none = ToppleCurve {
        velocity: 0.0,
        ..steady
    };
    assert_eq!(none.angle(10.0), 0.0);
}

#[test]
fn a_dying_drawing_sinks_collapses_or_falls_from_its_start() {
    let since = Duration::from_secs(10);
    let at = |dying: DyingDrawing, secs: f32| dying.pose(since + Duration::from_secs_f32(secs));
    // A sink of 2 s at 0.5 m/s: still before its delay, and at 4 s 2 × 0.5 = 1 m down.
    let sink = Sinking {
        delay: 2.0,
        rate: 0.5,
    };
    let sinks = DyingDrawing {
        since,
        motion: DyingMotion::Sink(sink),
    };
    assert_eq!(at(sinks, 1.0), DyingPose::STILL);
    assert_eq!(at(sinks, 4.0).offset, Vec3::new(0.0, -1.0, 0.0));
    assert_eq!(sinks.pose(Duration::ZERO), DyingPose::STILL);
    // A collapse of 64 m/s² from 0.5 s drops 64 × 0.5² / 2 = 8 m by 1 s; its shudder of 0.25 m
    // is one place through each period of 0.125 s, another the next, each within 0.25 m.
    let collapse = Collapsing {
        delay: 0.5,
        gravity: 64.0,
        shudder: Some(ShudderPlay {
            every: 0.125,
            distance: 0.25,
        }),
        seed: 7,
    };
    let collapses = DyingDrawing {
        since,
        motion: DyingMotion::Collapse(collapse),
    };
    let [first, same, next] = [1.0, 1.0625, 1.125].map(|secs| at(collapses, secs).offset);
    assert_eq!(first.y, -8.0);
    assert_eq!([first.x, first.z], [same.x, same.z]);
    assert_ne!([first.x, first.z], [next.x, next.z]);
    for shudder in [first.x, first.z, next.x, next.z] {
        assert!((-0.25..0.25).contains(&shudder), "{shudder}");
    }
    let mut dice = ViewDice::new(7 ^ 8_u64.wrapping_mul(SPREAD));
    let drawn = [(); 2].map(|()| dice.between(-0.25, 0.25));
    assert_eq!([first.x, first.z], drawn);
    let still = Collapsing {
        shudder: None,
        ..collapse
    };
    let no_shudder = at(
        DyingDrawing {
            since,
            motion: DyingMotion::Collapse(still),
        },
        1.0,
    );
    assert_eq!(no_shudder.offset, Vec3::new(0.0, -8.0, 0.0));
    // A fall toward yaw 0, along x, about -z: at 0.5 s it leans 0.25 rad, its top toward x, and
    // from its sink's delay of 3 s it sinks 2 m/s.
    let topple = Toppling {
        curve: curve(0.5),
        axis: Toppling::axis(0.0),
        sink: Some(Sinking {
            delay: 3.0,
            rate: 2.0,
        }),
    };
    assert_eq!(topple.axis, Vec3::NEG_Z);
    let falls = DyingDrawing {
        since,
        motion: DyingMotion::Topple(topple),
    };
    let leaning = at(falls, 0.5);
    assert_eq!(leaning.tilt, Quat::from_axis_angle(Vec3::NEG_Z, 0.25));
    assert_eq!(leaning.offset, Vec3::ZERO);
    assert_eq!(at(falls, 4.0).offset, Vec3::new(0.0, -2.0, 0.0));
    // A quarter turn about its axis lays its top along the way it falls: x of yaw 0, -z of
    // yaw π/2, whose way turns x a quarter turn about y.
    let laid = |yaw: f32| Quat::from_axis_angle(Toppling::axis(yaw), FRAC_PI_2) * Vec3::Y;
    assert!(laid(0.0).abs_diff_eq(Vec3::X, 1e-6), "{}", laid(0.0));
    assert!(
        laid(FRAC_PI_2).abs_diff_eq(Vec3::NEG_Z, 1e-6),
        "{}",
        laid(FRAC_PI_2)
    );
}

#[test]
fn a_dying_play_draws_its_delays_by_the_dice_of_its_root() {
    let look = |delay: [&str; 2]| -> campfire_client_files::DeathMotion {
        let text = format!(
            "sink = {{ delay = [\"{}\", \"{}\"], rate = \"0.5\" }}",
            delay[0], delay[1]
        );
        Toml::parse(&text).unwrap()
    };
    let root = Entity::from_raw_u32(5).unwrap();
    let since = Duration::from_secs(1);
    // A delay of 2 s to 2 s is 2 s; one of 1 s to 3 s, 1 + 2 × the first share of the root's
    // dice.
    let fixed = DyingPlay::of(&look(["2", "2"])).start(root, since);
    let sink = Sinking {
        delay: 2.0,
        rate: 0.5,
    };
    assert_eq!(
        fixed,
        DyingDrawing {
            since,
            motion: DyingMotion::Sink(sink)
        }
    );
    let drawn = DyingPlay::of(&look(["1", "3"])).start(root, since);
    let delay = ViewDice::new(root.to_bits()).between(1.0, 3.0);
    let sink = Sinking { delay, rate: 0.5 };
    assert_eq!(
        drawn,
        DyingDrawing {
            since,
            motion: DyingMotion::Sink(sink)
        }
    );
}
