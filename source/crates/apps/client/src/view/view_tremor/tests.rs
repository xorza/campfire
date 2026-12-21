use bevy::app::Update;
use bevy::ecs::schedule::IntoScheduleConfigs;
use campfire_client_files::ShakeCarry;
use campfire_common::{Tick, Ticks};
use campfire_math::{Num, Vec3 as Point};
use campfire_mode::MatchCues;

use super::*;
use crate::test_app;
use crate::view::view_clock::ViewClockPlugin;

fn cue(radius: i64, degrees: i64) -> CueTremor {
    CueTremor {
        at: Point::ZERO,
        radius: Num::int(radius),
        degrees: Num::int(degrees),
        lasts: Ticks::new(30),
    }
}

#[test]
fn a_tremor_turns_the_view_less_the_further_and_the_later_and_goes_at_its_time() {
    // 20 degrees over a second of 30 steps, from the place itself: the sway reaches the axis's
    // share of the angle left, and the three draws half of it each.
    let angle = 20.0_f32.to_radians();
    let mut view = ViewTremor::default();
    view.add(&cue(200, 20), Vec3::ZERO, 1.0);
    let mut turned = Vec3::ZERO;
    for step in 1..30_u8 {
        view.turn_from(Vec3::ZERO);
        let left = 1.0 - f32::from(step) / 30.0;
        let most = (ViewTremor::SWAY + Vec3::splat(1.5)) * angle * left + Vec3::splat(1e-6);
        assert!(view.turn.abs().cmple(most).all(), "step {step}: {view:?}");
        assert_ne!(view.turn, turned);
        turned = view.turn;
    }
    view.turn_from(Vec3::ZERO);
    assert_eq!((view.turn, view.tremors.len()), (Vec3::ZERO, 0));
    assert_eq!(view.rotation(), Quat::IDENTITY);
    // Halfway out, the same draws turn it by half; at its radius, not at all.
    let turn = |x: f32| {
        let mut view = ViewTremor::default();
        view.add(&cue(200, 20), Vec3::ZERO, 1.0);
        view.turn_from(Vec3::new(x, 0.0, 0.0));
        view.turn
    };
    assert!((turn(100.0) * 2.0 - turn(0.0)).length() < 1e-6);
    assert_eq!(turn(200.0), Vec3::ZERO);
    // A ninth takes the oldest's place.
    let mut view = ViewTremor::default();
    for radius in 1..=9 {
        view.add(&cue(radius, 1), Vec3::ZERO, 1.0);
    }
    let radii: Vec<f32> = view.tremors.iter().map(|tremor| tremor.radius).collect();
    assert_eq!(radii, [2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]);
}

#[test]
fn the_cues_shake_the_view_where_they_say_or_where_it_looks() {
    let carry = ShakeCarry {
        range: 100.0,
        most: 10.0,
        keep: 0.75,
        still: 0.01,
    };
    let mut app = test_app::view();
    test_app::at_rate(&mut app, 30);
    app.add_plugins(ViewClockPlugin);
    app.insert_resource(ViewShake::new(Some(carry), 7));
    app.init_resource::<ViewTremor>();
    let pivot = Vec2::new(50.0, 0.0);
    app.insert_resource(CameraRig::new(CameraRig::DEFAULT, pivot, None));
    app.add_systems(Update, (ViewTremor::play, ViewTremor::step).chain());
    let entity = app.world_mut().spawn(MatchCues::default()).id();
    app.update();
    let mut given = |cue| {
        app.insert_resource(ViewShake::new(Some(carry), 7));
        let mut cues = app.world_mut().get_mut::<MatchCues>(entity).unwrap();
        cues.hold(cue, Tick::new(0));
        app.update();
        let mut shake = app.world_mut().resource_mut::<ViewShake>();
        shake.step();
        shake.offset().length()
    };
    // Of 4, whole where the view looks; half of it 50 of 100 away.
    let strength = Num::int(4);
    let near = given(Cue::Shake { strength, at: None });
    assert!((near - 4.0).abs() < 1e-6, "{near}");
    let at = Some(Point::ZERO);
    let far = given(Cue::Shake { strength, at });
    assert!((far - 2.0).abs() < 1e-6, "{far}");
    // A tremor of 30 ticks of 30 a second lasts a second, and shakes nothing.
    assert_eq!(given(Cue::Tremor(cue(200, 20))), 0.0);
    let tremors = &app.world().resource::<ViewTremor>().tremors;
    let lasts: Vec<f32> = tremors.iter().map(|tremor| tremor.lasts).collect();
    assert_eq!(lasts, [1.0]);
}
