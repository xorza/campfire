use campfire_units::Meter;

use super::*;

/// A follow of a guard of 35 m, settled within 15 m, an attack and a scout of 75 m, each wandering
/// 10 m, and a mend below 0.61 of its maker's life.
fn drone() -> FollowSpec {
    let meters = |m| Distance::new(Num::int(m)).unwrap();
    let reach = FollowReachData {
        range: meters(75),
        wander: meters(10),
    };
    FollowSpec {
        period: Ticks::new(7),
        guard: FollowGuardData {
            range: meters(35),
            settle: meters(15),
        },
        attack: Some(reach),
        scout: Some(reach),
        mend: Some("0.61".parse().unwrap()),
    }
}

/// A life of `current` of 100.
fn life(current: i64) -> Life {
    let mut life = Life::new(Meter::new(Num::int(100)).unwrap());
    life.take(Num::int(100 - current));
    life
}

/// A busy follower 50 m above its whole maker at the origin, which attacks nothing and walks
/// nowhere.
fn above() -> FollowAt {
    FollowAt {
        follower: Vec3::from((0, 50, 0)),
        idle: false,
        maker: Vec3::ZERO,
        victim: None,
        goal: None,
        life: Some(life(100)),
        offset: None,
    }
}

/// The step of `spec` at `at`, each draw `share` of a turn.
fn step(spec: &FollowSpec, at: FollowAt, share: &str) -> FollowStep {
    let share: Num = share.parse().unwrap();
    spec.step(&at, || share)
}

#[test]
fn a_follower_mends_below_its_share_then_goes_over_its_makers_victim_toward_its_goal() {
    // At 60 of 100, below 0.61, it mends whatever its maker attacks; at 61, not below, it goes
    // over the victim 100 m off: past its 75 m, to the point 75 m from its maker toward it, moved
    // by its 10 m wander along the x axis, at a draw of none: (85, 0, 0). Within 75 m of the
    // victim, from 40 m, it goes over the victim itself: (110, 0, 0).
    let spec = drone();
    let attacks = |current, follower| FollowAt {
        follower,
        victim: Some(Vec3::from((100, 0, 0))),
        life: Some(life(current)),
        ..above()
    };
    let far = Vec3::from((0, 50, 0));
    assert_eq!(step(&spec, attacks(60, far), "0"), FollowStep::Mend);
    let over = |x| FollowStep::Go(Vec3::from((x, 0, 0)));
    assert_eq!(step(&spec, attacks(61, far), "0"), over(85));
    assert_eq!(
        step(&spec, attacks(61, Vec3::from((40, 50, 0))), "0"),
        over(110)
    );
    // A goal 100 m off, past half its guard's 35 m, is scouted as a victim is, its wander a
    // quarter turn, (0, 0, −10): (75, 0, −10); of no attack, the victim is passed over for it.
    let scouts = FollowAt {
        goal: Some(Vec3::from((100, 0, 0))),
        ..above()
    };
    let scouted = FollowStep::Go(Vec3::from((75, 0, -10)));
    assert_eq!(step(&spec, scouts, "0.25"), scouted);
    let unarmed = FollowSpec {
        attack: None,
        ..spec
    };
    let both = FollowAt {
        victim: Some(Vec3::from((-100, 0, 0))),
        ..scouts
    };
    assert_eq!(step(&unarmed, both, "0.25"), scouted);
    assert_eq!(
        step(&spec, both, "0.25"),
        FollowStep::Go(Vec3::from((-75, 0, -10)))
    );
    // A goal 17 m off lies within half the guard, 17.5 m, and is not scouted: the follower
    // stands, 50 m from its maker, within twice its guard.
    let near = FollowAt {
        goal: Some(Vec3::from((17, 0, 0))),
        ..above()
    };
    assert_eq!(step(&spec, near, "0"), FollowStep::Stay);
}

#[test]
fn a_follower_mends_its_hurt_maker_and_guards_when_idle_and_away_or_past_its_leash() {
    // A maker at 99 of 100 is mended once nothing else holds, by a follow of a mend alone.
    let spec = drone();
    let hurt = FollowAt {
        life: Some(life(99)),
        ..above()
    };
    assert_eq!(step(&spec, hurt, "0"), FollowStep::Mend);
    let unmended = FollowSpec { mend: None, ..spec };
    assert_eq!(step(&unmended, hurt, "0"), FollowStep::Stay);
    // Idle and 50 m in space from its point, its maker's place of no offset, past its settle of
    // 15 m, it draws a new offset of 35 m, half a turn: (−35, 0, 0). Within 15 m of its point, 10
    // m above it, it stands.
    let idle = FollowAt {
        idle: true,
        ..above()
    };
    assert_eq!(
        step(&spec, idle, "0.5"),
        FollowStep::Guard(Vec3::from((-35, 0, 0)))
    );
    let settled = FollowAt {
        follower: Vec3::from((35, 10, 0)),
        offset: Some(Vec3::from((35, 0, 0))),
        ..idle
    };
    assert_eq!(step(&spec, settled, "0.5"), FollowStep::Stay);
    // Busy, it guards only past twice its guard, 70 m: 50 m above and 60 m aside is √6100, 78.1 m.
    let strays = FollowAt {
        follower: Vec3::from((0, 50, 60)),
        ..above()
    };
    assert_eq!(
        step(&spec, strays, "0"),
        FollowStep::Guard(Vec3::from((35, 0, 0)))
    );
}
