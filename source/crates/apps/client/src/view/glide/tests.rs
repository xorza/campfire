use campfire_math::Num;

use super::*;

/// A spot at `point`, turned none.
const fn at_rest(point: Vec3) -> Spot {
    Spot { point, yaw: 0.0 }
}

/// The stop of tick `tick` at `x` along x.
const fn stop(tick: u64, x: f32) -> StateStop {
    StateStop {
        tick: Tick::new(tick),
        spot: at_rest(Vec3::new(x, 0.0, 0.0)),
    }
}

/// A frame's clock of ticks of 1/16 s, exact in binary, showing `share` past `tick`, or nothing
/// shown before the timeline syncs.
fn shown(at: Option<(u64, Num)>) -> FrameClock {
    FrameClock {
        timestep: Duration::from_micros(62_500),
        fraction: 0.0,
        shown: at.map(|(tick, share)| ShownAt::new(Tick::new(tick), share)),
    }
}

/// Where a glide stands along x, and how fast it moves along it, at `share` past `tick`.
fn drawn(glide: &Glide, tick: u64, share: Num) -> [f32; 2] {
    let clock = shown(Some((tick, share)));
    [glide.at(clock).point.x, glide.velocity(clock).x]
}

#[test]
fn a_received_glide_draws_its_states_at_the_shown_instant() {
    // States at x = 0 before tick 10 and x = 4 before 12: at 11.5, 1.5 of the 2 ticks, x = 3,
    // at 4 m over 2 ticks of 1/16 s, 32 m/s; before the first it stands at it, after the last at
    // the last, moving none; before the timeline syncs it stands at the newest.
    let mut glide = Glide::rest(stop(10, 0.0).spot, Follows::Receipts(Tick::new(10)));
    glide.receive(stop(12, 4.0), Some(Tick::new(10)), shown(None));
    assert_eq!(drawn(&glide, 11, Num::HALF), [3.0, 32.0]);
    assert_eq!(drawn(&glide, 10, Num::ZERO), [0.0, 32.0]);
    assert_eq!(drawn(&glide, 9, Num::HALF), [0.0, 0.0]);
    assert_eq!(drawn(&glide, 12, Num::ZERO), [4.0, 0.0]);
    assert_eq!(drawn(&glide, 13, Num::HALF), [4.0, 0.0]);
    assert_eq!(glide.at(shown(None)).point.x, 4.0);
    assert_eq!(glide.speed(shown(Some((11, Num::ZERO)))), 32.0);

    // It stood through the state before 18 and moves to x = 8 before 20: it stands at 4 until
    // 18, and moves over the 2 ticks after, x = 6 at 19, not over the 8 since 12.
    glide.receive(stop(20, 8.0), Some(Tick::new(18)), shown(None));
    assert_eq!(drawn(&glide, 15, Num::ZERO), [4.0, 0.0]);
    assert_eq!(drawn(&glide, 19, Num::ZERO), [6.0, 32.0]);
    // Whether a stop lies ahead of the shown instant, which a drawing whose unit left trails on
    // to: before 20 at 19.5, none at 20, and none before the timeline syncs.
    assert!(glide.ends_after(shown(Some((19, Num::HALF)))));
    assert!(!glide.ends_after(shown(Some((20, Num::ZERO)))));
    assert!(!glide.ends_after(shown(None)));

    // A state of the newest stop's tick replaces it; one taken at 19 shown forgets the stops
    // before 18, so 11 stands at the first kept, x = 4, not at 3.
    glide.receive(stop(20, 10.0), None, shown(None));
    assert_eq!(drawn(&glide, 19, Num::ZERO), [7.0, 48.0]);
    glide.receive(
        stop(21, 10.0),
        Some(Tick::new(20)),
        shown(Some((19, Num::ZERO))),
    );
    assert_eq!(drawn(&glide, 11, Num::HALF), [4.0, 0.0]);
    assert_eq!(drawn(&glide, 19, Num::ZERO), [7.0, 48.0]);

    // A tick of no length moves it none, where it stands.
    let still = FrameClock {
        timestep: Duration::ZERO,
        ..shown(Some((19, Num::ZERO)))
    };
    assert_eq!(glide.velocity(still), Vec3::ZERO);
}

#[test]
fn a_track_holds_its_last_eight_stops() {
    // States before ticks 0 to 9 at x = the tick: the oldest two go, and the drawing stands at
    // the first kept, x = 2, at tick 0.
    let mut glide = Glide::rest(stop(0, 0.0).spot, Follows::Receipts(Tick::new(0)));
    for tick in 1..=9_u16 {
        glide.receive(stop(u64::from(tick), f32::from(tick)), None, shown(None));
    }
    assert_eq!(drawn(&glide, 0, Num::ZERO), [2.0, 0.0]);
    assert_eq!(drawn(&glide, 8, Num::HALF), [8.5, 16.0]);
}

#[test]
fn a_drawing_handed_over_glides_from_where_it_stood() {
    // A predicted unit's drawing between x = 1 and 3, a quarter of the way, at 1.5, that becomes
    // received with a state at x = 5 before tick 6, having held through 4: it stands at 1.5
    // until 4, then moves over 2 ticks, x = 3.25 at 5.
    let mut glide = Glide::ticked(at_rest(Vec3::X));
    glide.tick(at_rest(Vec3::X * 3.0));
    let clock = FrameClock {
        fraction: 0.25,
        ..shown(Some((3, Num::ZERO)))
    };
    glide.receive(stop(6, 5.0), Some(Tick::new(4)), clock);
    assert_eq!(drawn(&glide, 3, Num::ZERO), [1.5, 0.0]);
    assert_eq!(drawn(&glide, 5, Num::ZERO), [3.25, 28.0]);
    // A stand-in at x = 2, shown at 7.5, hands its place to its projectile's first state, x = 4
    // before 9: from 7 to 9, x = 3.5 at 8.5; one shown at or after the state starts there.
    let from = at_rest(Vec3::X * 2.0);
    let handed = Glide::handed(from, stop(9, 4.0), shown(Some((7, Num::HALF))));
    assert_eq!(drawn(&handed, 8, Num::HALF), [3.5, 16.0]);
    let late = Glide::handed(from, stop(9, 4.0), shown(Some((9, Num::ZERO))));
    assert_eq!(
        late,
        Glide::rest(stop(9, 4.0).spot, Follows::Receipts(Tick::new(9)))
    );
}

#[test]
fn a_ticked_glide_draws_one_tick_late_by_the_share_of_the_next() {
    // A received unit's drawing that becomes predicted starts at its first tick's place. Ticks
    // put the unit at x = 1, then 3: drawn 0.25 of the way from 1 to 3, 1.5, whatever the
    // instant received units are shown at.
    let mut glide = Glide::rest(at_rest(Vec3::ZERO), Follows::Receipts(Tick::new(0)));
    glide.tick(at_rest(Vec3::X));
    assert_eq!(glide, Glide::ticked(at_rest(Vec3::X)));
    glide.tick(at_rest(Vec3::X * 3.0));
    let clock = |fraction, shown: Option<ShownAt>| FrameClock {
        timestep: Duration::from_millis(50),
        fraction,
        shown,
    };
    for at in [None, Some(ShownAt::new(Tick::new(7), Num::HALF))] {
        assert_eq!(glide.at(clock(0.25, at)).point.x, 1.5);
        // Its last tick's step, 2 m along x in 50 ms: 40 m a second.
        assert_eq!(glide.speed(clock(0.25, at)), 40.0);
        assert_eq!(glide.velocity(clock(0.25, at)), Vec3::X * 40.0);
        assert!(!glide.ends_after(clock(0.25, at)));
    }
    // A share past a whole tick, which a frame long enough to catch up may give, stops at
    // the last place.
    assert_eq!(glide.at(clock(1.5, None)).point.x, 3.0);
    // A tick that does not move it brings it to rest at its last place.
    glide.tick(at_rest(Vec3::X * 3.0));
    assert_eq!(glide.at(clock(0.0, None)).point.x, 3.0);
    assert_eq!(glide.speed(clock(0.0, None)), 0.0);
}

#[test]
fn a_spot_turns_the_shorter_way_round() {
    // From 3π/2 to 0 is a quarter turn up through 2π, not three quarters down: halfway is
    // 7π/4; and from 0 to 3π/2 the same quarter, down, halfway −π/4.
    let turned = |yaw| Spot {
        point: Vec3::ZERO,
        yaw,
    };
    let three_quarters = 1.5 * PI;
    let half = turned(three_quarters).lerp(turned(0.0), 0.5).yaw;
    assert!((half - 1.75 * PI).abs() < 1e-6, "{half}");
    let back = turned(0.0).lerp(turned(three_quarters), 0.5).yaw;
    assert!((back + 0.25 * PI).abs() < 1e-6, "{back}");
    // All the way, the yaw of the end, a whole turn apart at most.
    let end = turned(three_quarters).lerp(turned(0.0), 1.0).yaw;
    assert!((end - TAU).abs() < 1e-6, "{end}");
}
