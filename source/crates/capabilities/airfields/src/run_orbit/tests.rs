use super::*;

/// A plan of a circle of 100 m led by 3/4, of 11 ticks, its mark within 60 m, looking every 3
/// ticks, its shot walking 20 m a tick, its second past 2 ticks.
fn plan() -> OrbitPlan {
    OrbitPlan {
        radius: Num::int(100),
        lead: Num::int(3) / Num::int(4),
        time: Ticks::new(11),
        fire: FirePlan {
            reach: Num::int(60),
            sight: Num::int(25),
            clear: Num::int(75),
            every: Ticks::new(3),
            step: Num::int(20),
            lag: Ticks::new(2),
            second: Some(SecondPlan {
                action: ActionId::new(0),
                rank: Rank::FIRST,
                spread: Num::int(20),
            }),
        },
    }
}

fn point(x: i64, y: i64, z: i64) -> Vec3 {
    Vec3::new(Num::int(x), Num::int(y), Num::int(z))
}

fn flies(to: Vec3) -> OrbitStep {
    OrbitStep::Flies { to, fire: None }
}

fn looks(to: Vec3, shot: Vec3, second: bool) -> OrbitStep {
    let look = OrbitFire {
        look: point(30, 0, 40),
        shot,
        second,
    };
    OrbitStep::Flies {
        to,
        fire: Some(look),
    }
}

#[test]
fn an_orbit_circles_its_target_looks_about_its_mark_and_walks_its_shot_to_it() {
    let mut orbit = RunOrbit::new(plan(), Vec3::ZERO);
    // East of its target, 50 m up: 3/4 of 100 m out east and 1/4 a quarter turn on, north, which
    // is −z, at its own height.
    let east = point(75, 50, -25);
    assert_eq!(orbit.step(Tick::new(0), point(300, 50, 0)), flies(east));
    assert_eq!(orbit.phase, OrbitPhase::Inserting);
    // An aim within 60 m of its target is its mark; 100 m exactly off is not within its radius.
    orbit.aim([Num::int(30), Num::int(40)]);
    assert_eq!(orbit.mark, point(30, 0, 40));
    assert_eq!(orbit.step(Tick::new(1), point(100, 50, 0)), flies(east));
    // 99 m off in tick 2 it circles, its time from now, its shot at its target, where it stands;
    // its first look is in tick 3, the first count of ticks 3 divides.
    assert_eq!(orbit.step(Tick::new(2), point(99, 50, 0)), flies(east));
    let OrbitPhase::Orbiting(firing) = orbit.phase else {
        panic!("it circles");
    };
    assert_eq!(firing.until, Tick::new(13));
    assert_eq!(firing.next, Tick::new(3));
    assert_eq!((firing.shot, firing.stood), (Vec3::ZERO, 1));
    // South of its target, a quarter on is east: (1/4 · 100, 3/4 · 100). Its look finds its shot
    // stood 1 tick, not past 2; then the shot walks 20 m toward the mark, 50 m off: to (12, 16).
    let south = point(25, 50, 75);
    let first = looks(south, Vec3::ZERO, false);
    assert_eq!(orbit.step(Tick::new(3), point(0, 50, 99)), first);
    let shot = |orbit: &RunOrbit| match orbit.phase {
        OrbitPhase::Orbiting(firing) => (firing.shot, firing.stood),
        OrbitPhase::Inserting => panic!("it circles"),
    };
    assert_eq!(shot(&orbit), (point(12, 0, 16), 0));
    // To (24, 32), then, 10 m off, strictly within its step, it stands at the mark.
    for tick in 4..6 {
        assert_eq!(orbit.step(Tick::new(tick), point(0, 50, 99)), flies(south));
    }
    assert_eq!(shot(&orbit), (point(30, 0, 40), 1));
    // Its look in tick 6 finds it stood 1 tick, not past 2: no second; then 2, 3, 4 ticks.
    assert_eq!(
        orbit.step(Tick::new(6), point(0, 50, 99)),
        looks(south, point(30, 0, 40), false)
    );
    for tick in 7..9 {
        assert_eq!(orbit.step(Tick::new(tick), point(0, 50, 99)), flies(south));
    }
    assert_eq!(shot(&orbit), (point(30, 0, 40), 4));
    // In tick 9 it stood 4 ticks, past 2: its second fires.
    assert_eq!(
        orbit.step(Tick::new(9), point(0, 50, 99)),
        looks(south, point(30, 0, 40), true)
    );
    // An aim between looks moves the mark, and the shot walks toward the old one till the next.
    orbit.aim([Num::int(30), Num::int(-20)]);
    assert_eq!(orbit.step(Tick::new(10), point(0, 50, 99)), flies(south));
    assert_eq!(shot(&orbit), (point(30, 0, 40), 6));
    assert_eq!(orbit.step(Tick::new(11), point(0, 50, 99)), flies(south));
    // Its look in tick 12 takes the new mark, the shot standing yet where it stood; then it walks
    // 20 m toward it, and its count starts again.
    let moved = OrbitFire {
        look: point(30, 0, -20),
        shot: point(30, 0, 40),
        second: true,
    };
    let look = OrbitStep::Flies {
        to: south,
        fire: Some(moved),
    };
    assert_eq!(orbit.step(Tick::new(12), point(0, 50, 99)), look);
    assert_eq!(shot(&orbit), (point(30, 0, 20), 0));
    // In tick 13 its time is up.
    assert_eq!(
        orbit.step(Tick::new(13), point(0, 50, 99)),
        OrbitStep::Departs
    );
}

#[test]
fn an_orbit_s_mark_holds_within_its_reach_and_a_flight_over_its_target_aims_at_it() {
    let mut orbit = RunOrbit::new(plan(), point(10, 5, 10));
    // 100 m south of its target is past its reach of 60: it stops 60 m on.
    orbit.aim([Num::int(10), Num::int(110)]);
    assert_eq!(orbit.mark, point(10, 5, 70));
    orbit.aim([Num::int(10), Num::int(-40)]);
    assert_eq!(orbit.mark, point(10, 5, -40));
    assert!(orbit.holds());
    // Straight over its target it has no way out, so it flies at the target, at its own height.
    let OrbitStep::Flies { to, .. } = orbit.step(Tick::new(0), point(10, 80, 10)) else {
        panic!("it flies");
    };
    assert_eq!(to, point(10, 80, 10));
    // A lead of 1 flies straight onto its circle.
    let mut straight = RunOrbit::new(
        OrbitPlan {
            lead: Num::ONE,
            ..plan()
        },
        Vec3::ZERO,
    );
    let on = straight.step(Tick::new(0), point(0, 30, -400));
    assert_eq!(on, flies(point(0, 30, -100)));
    // Of no second, a shot stood past its lag fires none.
    let mut quiet = RunOrbit::new(
        OrbitPlan {
            time: Ticks::new(30),
            fire: FirePlan {
                second: None,
                every: Ticks::ONE,
                ..plan().fire
            },
            ..plan()
        },
        Vec3::ZERO,
    );
    for tick in 0..8 {
        let OrbitStep::Flies { fire, .. } = quiet.step(Tick::new(tick), point(50, 0, 0)) else {
            panic!("it circles");
        };
        assert!(fire.is_some_and(|fire| !fire.second));
    }
}
