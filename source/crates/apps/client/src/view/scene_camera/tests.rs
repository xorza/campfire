use std::num::NonZeroU32;

use campfire_common::Ticks;
use campfire_math::{Num, Vec3 as Point};
use campfire_sim::StableId;

use super::*;

/// A tick of 10 a second, so a second is 10 ticks.
const AT: ChangeAt = ChangeAt {
    begun: Duration::from_secs(2),
    rest: 0.5,
    rate: MatchRate::new(NonZeroU32::new(10).unwrap()),
};
/// Where the camera stands before a change.
const FROM: CameraStage = CameraStage {
    pivot: Vec3::new(100.0, 10.0, 200.0),
    eye: 320.0,
    pitch: 0.7,
    yaw: 0.0,
    tilt: 1.0,
};
const UNIT: CameraSpot = CameraSpot::Unit(StableId::MATCH);

fn point(x: i64, z: i64) -> CameraSpot {
    CameraSpot::Point(Point::new(Num::int(x), Num::ZERO, Num::int(z)))
}

/// The ground 20 m high everywhere, and the unit at (150, 30, 200), 50 m east of `FROM`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the tracks take a finder that may find none"
)]
fn find(spot: CameraSpot) -> Option<Vec3> {
    Some(match spot {
        CameraSpot::Point(at) => Vec3::new(at.x.float(), 20.0, at.z.float()),
        CameraSpot::Unit(_) => Vec3::new(150.0, 30.0, 200.0),
    })
}

/// A change of no part over `seconds`.
fn over(seconds: u64) -> CameraChange {
    CameraChange {
        place: None,
        facing: None,
        height: None,
        tilt: None,
        span: CameraSpan {
            lasts: Ticks::new(seconds * 10),
            ease_in: Ticks::ZERO,
            ease_out: Ticks::ZERO,
        },
    }
}

/// The tracks of `change`, taken at 2 s by `tracks` from `FROM`, and where they stand it at each of
/// `at`, in seconds from then.
fn stands<const N: usize>(
    tracks: &mut CameraTracks,
    change: CameraChange,
    at: [f32; N],
) -> [CameraStage; N] {
    tracks.take(&change, &FROM, &AT, find);
    let mut stage = FROM;
    at.map(|at| {
        tracks.step(AT.begun + Duration::from_secs_f32(at), &mut stage, find);
        stage
    })
}

#[test]
fn a_change_moves_each_part_it_gives_and_drops_it_as_it_arrives() {
    let mut tracks = CameraTracks::default();
    let change = CameraChange {
        place: Some(CameraPlace::Spot(point(180, 160))),
        height: Some(Num::int(120)),
        tilt: Some(Num::ONE / Num::int(2)),
        ..over(4)
    };
    // After 1 s of 4 a quarter of each way: 80 m east, 10 m up, 40 m north, 200 m down, half a
    // tilt, and 0.2 rad to the pitch at rest, the yaw standing; after 5 s all of it.
    let [quarter, whole] = stands(&mut tracks, change, [1.0, 5.0]);
    let near = |stage: CameraStage, pivot: Vec3, rest: [f32; 4]| {
        let held = [stage.eye, stage.tilt, stage.pitch, stage.yaw];
        let off = held.iter().zip(rest).map(|(a, b)| (a - b).abs());
        stage.pivot.distance(pivot) < 1e-4 && off.fold(0.0, f32::max) < 1e-4
    };
    let pivot = Vec3::new(120.0, 12.5, 190.0);
    assert!(
        near(quarter, pivot, [270.0, 0.875, 0.65, 0.0]),
        "{quarter:?}"
    );
    let pivot = Vec3::new(180.0, 20.0, 160.0);
    assert!(near(whole, pivot, [120.0, 0.5, 0.5, 0.0]), "{whole:?}");
    assert_eq!(tracks, CameraTracks::default());
    // At once: the first step stands it there.
    let change = CameraChange {
        height: Some(Num::int(50)),
        ..over(0)
    };
    let [at_once] = stands(&mut tracks, change, [0.0]);
    assert_eq!(at_once, CameraStage { eye: 50.0, ..FROM });
}

#[test]
fn a_camera_turns_the_short_way_toward_a_spot_and_by_as_many_degrees_as_it_is_told() {
    let yaws = |change: CameraChange, from: f32| {
        let mut tracks = CameraTracks::default();
        let stage = CameraStage {
            yaw: from.to_radians(),
            ..FROM
        };
        tracks.take(&change, &stage, &AT, find);
        let mut stage = stage;
        [1.0, 2.0].map(|at| {
            tracks.step(AT.begun + Duration::from_secs_f32(at), &mut stage, find);
            (stage.yaw.to_degrees() * 100.0).round() / 100.0
        })
    };
    let turned = |facing| CameraChange {
        facing: Some(facing),
        ..over(2)
    };
    let toward = |spot| CameraFacing::Toward {
        spot,
        hold: Ticks::ZERO,
    };
    // Counter-clockwise from north, the engine's −z: a point west, −x, lies at 90°, one east at
    // −90°, one south at 180°.
    assert_eq!(yaws(turned(toward(point(0, 200))), 0.0), [45.0, 90.0]);
    assert_eq!(yaws(turned(toward(point(200, 200))), 0.0), [-45.0, -90.0]);
    assert_eq!(yaws(turned(toward(point(100, 300))), 100.0), [140.0, 180.0]);
    // From 170° to one at −90° the short way, past the south: by 100°, to 270°.
    assert_eq!(yaws(turned(toward(point(200, 200))), 170.0), [220.0, 270.0]);
    // Toward where it stands, it stays.
    assert_eq!(yaws(turned(toward(point(100, 200))), 30.0), [30.0, 30.0]);
    // Seen from where the change takes it, not from where it stands: from (100, 300) the point
    // (200, 300) lies east.
    let moved = CameraChange {
        place: Some(CameraPlace::Spot(point(100, 300))),
        ..turned(toward(point(200, 300)))
    };
    assert_eq!(yaws(moved, 0.0), [-45.0, -90.0]);
    let degrees = Num::int;
    assert_eq!(
        yaws(turned(CameraFacing::Yaw(degrees(-20))), 20.0),
        [0.0, -20.0]
    );
    // Three quarters of a turn is no short way.
    assert_eq!(
        yaws(turned(CameraFacing::Turn(degrees(270))), 0.0),
        [135.0, 270.0]
    );
}

#[test]
fn a_camera_stays_over_a_unit_and_faces_one_while_it_holds_until_it_is_gone() {
    let mut tracks = CameraTracks::default();
    let follow = CameraChange {
        place: Some(CameraPlace::Spot(UNIT)),
        ..over(0)
    };
    let [over_it] = stands(&mut tracks, follow, [100.0]);
    assert_eq!(over_it.pivot, Vec3::new(150.0, 30.0, 200.0));
    // A turn leaves it over the unit, and the unit's end leaves it where it stood.
    let turn = CameraChange {
        facing: Some(CameraFacing::Turn(Num::int(90))),
        ..over(1)
    };
    tracks.take(&turn, &over_it, &AT, find);
    assert!(tracks.place.is_some());
    let mut stage = over_it;
    tracks.step(AT.begun, &mut stage, |_| None);
    assert_eq!((tracks.place, stage.pivot), (None, over_it.pivot));
    assert!(tracks.yaw.is_some());
    // Facing it over 1 s and 2 s more: at 3 s it faces it still, and past it no more.
    let watch = CameraChange {
        facing: Some(CameraFacing::Toward {
            spot: UNIT,
            hold: Ticks::new(20),
        }),
        ..over(1)
    };
    let [half, held] = stands(&mut tracks, watch, [0.5, 2.9]);
    assert!((half.yaw + PI / 4.0).abs() < 1e-5);
    assert!((held.yaw + PI / 2.0).abs() < 1e-5);
    assert!(tracks.yaw.is_some());
    tracks.step(AT.begun + Duration::from_secs(3), &mut stage, find);
    assert_eq!(tracks.yaw, None);
}

#[test]
fn a_move_ends_a_turn_a_turn_a_move_and_a_stand_the_move_alone() {
    let go = CameraChange {
        place: Some(CameraPlace::Spot(point(180, 160))),
        ..over(4)
    };
    let turn = CameraChange {
        facing: Some(CameraFacing::Turn(Num::int(90))),
        ..over(4)
    };
    let rise = CameraChange {
        height: Some(Num::int(500)),
        ..over(4)
    };
    let held = |changes: &[CameraChange]| {
        let mut tracks = CameraTracks::default();
        for change in changes {
            tracks.take(change, &FROM, &AT, find);
        }
        [
            tracks.place.is_some(),
            tracks.yaw.is_some(),
            tracks.eye.is_some(),
        ]
    };
    assert_eq!(held(&[turn, go]), [true, false, false]);
    assert_eq!(held(&[go, turn]), [false, true, false]);
    assert_eq!(held(&[go, rise]), [true, false, true]);
    assert_eq!(held(&[go, rise, CameraChange::STAND]), [false, false, true]);
    assert_eq!(held(&[turn, CameraChange::STAND]), [false, true, false]);
}

#[test]
fn a_change_speeds_up_and_slows_down_over_its_eases() {
    let span = |lasts, ease_in, ease_out| {
        let ticks = [lasts, ease_in, ease_out].map(Ticks::new);
        let [lasts, ease_in, ease_out] = ticks;
        TrackSpan::of(
            CameraSpan {
                lasts,
                ease_in,
                ease_out,
            },
            &AT,
        )
    };
    let shares = |span: TrackSpan| {
        [0.0, 1.0, 2.0, 3.0, 4.0].map(|at| span.share(AT.begun + Duration::from_secs_f32(at)))
    };
    assert_eq!(shares(span(40, 0, 0)), [0.0, 0.25, 0.5, 0.75, 1.0]);
    // Rising for 1 s of 4, then falling for 2: the way is half of 1, then 1, then half of 2, 2.5 in
    // all, so after 1 s 0.5 of it, after 2 s 1.5, and after 3 s what is left is a quarter of the
    // fall's 1, 2.25.
    let eased = shares(span(40, 10, 20));
    let want = [0.0, 0.2, 0.6, 0.9, 1.0];
    let off = eased
        .iter()
        .zip(want)
        .map(|(a, b): (&f32, f32)| (a - b).abs());
    assert!(off.fold(0.0, f32::max) < 1e-6, "{eased:?}");
    // One of no time is over as it begins.
    assert_eq!(span(0, 0, 0).share(AT.begun), 1.0);
    assert!(span(0, 0, 0).is_over(AT.begun));
}
