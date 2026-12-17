use std::num::NonZeroU32;

use campfire_codec::Toml;
use campfire_common::{DeclaredName, Tick};
use campfire_units::Facing;
use campfire_values::{ActionId, Rank};

use super::*;
use crate::turret::turret_aim::SweepSide;

fn data(turn_rate: i64, tolerance: i64) -> TurretData {
    TurretData::new(
        Num::int(turn_rate),
        Num::int(tolerance),
        DeclaredName::new("weapon").unwrap(),
    )
    .unwrap()
}

fn rate() -> MatchRate {
    MatchRate::new(NonZeroU32::new(30).unwrap())
}

/// A turret of 180° a second and 2° of tolerance at 30 ticks a second, 6° a tick, which pitches
/// 60° a second, 2° a tick, from a least of −20° up, back to a rest of 10°, at `fire` when given.
fn pitched(fire: Option<i64>) -> Turret {
    let pitch = TurretPitchData::new(
        Num::int(60),
        fire.map(Num::int),
        Num::int(-20),
        Num::int(10),
    )
    .unwrap();
    Turret::of(&data(180, 2).pitched(pitch), SlotKind::new(0), rate())
}

#[test]
fn a_turret_turns_its_rate_a_tick_and_back_at_half_of_it() {
    // 180° a second at 30 ticks a second: 6° a tick toward a target, 3° back to rest.
    let turret = Turret::of(&data(180, 2), SlotKind::new(0), rate());
    assert_eq!(
        [turret.turn, turret.back].map(TurnStep::get),
        [Num::int(6), Num::int(3)]
    );
    // A rate below a bit a tick still turns, by a bit.
    let slow = Turret::of(
        &TurretData {
            turn_rate: Num::EPSILON,
            ..data(1, 2)
        },
        SlotKind::new(0),
        rate(),
    );
    assert_eq!(slow.turn.get(), Num::EPSILON);
    // A pitch of 60° a second: 2° a tick toward its aim, 1° back to its rest.
    let pitch = pitched(None).pitch.unwrap();
    assert_eq!(
        [pitch.turn, pitch.back].map(TurnStep::get),
        [Num::int(2), Num::int(1)]
    );
}

#[test]
fn a_turrets_angle_points_against_the_body_and_turns_the_shorter_way() {
    // A unit at the origin facing 90°, toward −z: a target along `x` lies at 0°, so at −90°,
    // 270°, against the body; one along −z at 0°. A turret that does not pitch aims level.
    let turret = Turret::of(&data(180, 2), SlotKind::new(0), rate());
    let facing = Facing::of(Num::int(90));
    let toward = |x: i32, y: i32, z: i32| {
        TurretAim::toward(&turret, facing, Vec3::ZERO, Vec3::from((x, y, z)))
    };
    let aim = |angle: i64| TurretAim::of(Num::int(angle), Num::ZERO);
    assert_eq!(toward(5, 0, 0), Some(aim(270)));
    assert_eq!(toward(0, 9, -5), Some(aim(0)));
    assert_eq!(toward(0, 5, 0), None);
    // From 0° toward 270°, the shorter way is back, 6° a tick to 354°; within 6° of 270°, it
    // reaches it.
    let rest = TurretAim::rest(&turret);
    assert_eq!(rest, aim(0));
    assert_eq!(rest.aimed(aim(270), &turret, None, Tick::ZERO), aim(354));
    assert_eq!(
        aim(275).aimed(aim(270), &turret, None, Tick::ZERO),
        aim(270)
    );
    // Back to rest at 3° a tick.
    assert_eq!(aim(270).rested(&turret, Tick::ZERO), aim(273));
    // Within 2° of an aim either way, across 0° too; 2° and a bit is past it.
    let two = Num::int(2);
    let near = |angle: i64, toward: i64| aim(angle).within(aim(toward), two);
    assert!(near(359, 1) && near(1, 359) && near(10, 12));
    assert!(!near(10, 13));
    let past = TurretAim::of(Num::int(12) + Num::EPSILON, Num::ZERO);
    assert!(!aim(10).within(past, two));
}

#[test]
fn a_turret_pitches_to_its_fire_pitch_or_toward_its_target_no_lower_than_its_least() {
    // Its top 4 m up, a target 3 m along `x` at the ground: 4 down over 3 along, the pitch of
    // atan2(−4, 3) = −53.13°, below the least of −20°; 4 up over 3, 53.13°; with a fire pitch of
    // 70°, 70° whatever the way.
    let facing = Facing::of(Num::ZERO);
    let top = Vec3::from((0, 4, 0));
    let toward = |turret: &Turret, y: i32| {
        TurretAim::toward(turret, facing, top, Vec3::from((3, y, 0)))
            .unwrap()
            .pitch()
    };
    let free = pitched(None);
    assert_eq!(toward(&free, 0), Num::int(-20));
    let up = toward(&free, 8);
    let near: Num = "53.130102".parse().unwrap();
    let slack: Num = "0.00001".parse().unwrap();
    assert!(near - slack < up && up < near + slack);
    let fixed = pitched(Some(70));
    assert_eq!([toward(&fixed, 0), toward(&fixed, 8)], [Num::int(70); 2]);
    // Its rest is 10°; from there to 70° at 2° a tick, 12° after one, and 70° after 30; back
    // at 1° a tick.
    let rest = TurretAim::rest(&fixed);
    assert_eq!(rest, TurretAim::of(Num::ZERO, Num::int(10)));
    let aim = TurretAim::of(Num::ZERO, Num::int(70));
    let once = rest.aimed(aim, &fixed, None, Tick::ZERO);
    assert_eq!(once.pitch(), Num::int(12));
    let all = (1..30).fold(once, |turned, _| {
        turned.aimed(aim, &fixed, None, Tick::ZERO)
    });
    assert_eq!(all, aim);
    assert_eq!(all.rested(&fixed, Tick::ZERO).pitch(), Num::int(69));
    // An aim of the right bearing 3° short of its pitch is past a tolerance of 2°; 2° short
    // is within it.
    let short = |by: i64| TurretAim::of(Num::ZERO, Num::int(70 - by));
    assert_eq!(
        [
            short(3).within(aim, Num::int(2)),
            short(2).within(aim, Num::int(2))
        ],
        [false, true]
    );
}

#[test]
fn a_turret_sweeps_the_weapon_of_its_place_while_its_shots_let_it_and_lets_it_start_in_its_sweep() {
    // A turret of 180° a second, 6° a tick, of 2° of tolerance, carrying the slots of kind 0,
    // which sweeps the weapon of place 1 60° either side at twice its turn, 12° a tick; a shot
    // lets it sweep 100 ms, 3 ticks at 30 a second.
    let sweep = |place, deg| TurretSweepData::new(place, Num::int(deg), Num::int(2)).unwrap();
    let data = data(180, 2).sweeping(vec![sweep(1, 60)]).unwrap();
    let turret = Turret::of(&data, SlotKind::new(0), rate());
    assert_eq!(turret.swept(), Ticks::new(3));
    let weapon = |kind| (ActionId::new(0), SlotKind::new(kind), Some(Rank::FIRST));
    // Of slots of kinds 0, 0 and 1, the second is place 1 of kind 0, which it sweeps; the first,
    // place 0, it does not, nor the third, of another kind.
    let slots = ActionSlots::new([weapon(0), weapon(0), weapon(1)]);
    let swept = turret.sweep(&slots, 1).unwrap();
    assert_eq!([swept.deg, swept.turn.get()], [Num::int(60), Num::int(12)]);
    assert_eq!(
        (turret.sweep(&slots, 0), turret.sweep(&slots, 2)),
        (None, None)
    );
    // At a target at 0°, firing each tick from tick 0: it swings 12° a tick to the greater side,
    // 60° in 5 ticks, then back to the lesser, −60°, 300°, in 10 more, then toward the greater
    // again.
    let target = TurretAim::of(Num::ZERO, Num::ZERO);
    let mut aim = TurretAim::rest(&turret);
    let mut angles = Vec::new();
    for tick in 1..=17 {
        aim = aim.fired(&turret, Tick::new(tick - 1)).aimed(
            target,
            &turret,
            Some(swept),
            Tick::new(tick),
        );
        angles.push(aim.angle());
    }
    let expected: Vec<Num> = [
        12, 24, 36, 48, 60, 48, 36, 24, 12, 0, 348, 336, 324, 312, 300, 312, 324,
    ]
    .map(Num::int)
    .into();
    assert_eq!(angles, expected);
    // Its last shot at tick 17 lets it sweep at ticks 18 and 19, not 20: then it turns its own
    // 6° a tick toward the target, its side kept while it is not there.
    let fired = aim.fired(&turret, Tick::new(17));
    let at = |tick| fired.aimed(target, &turret, Some(swept), Tick::new(tick));
    assert_eq!(
        [at(18).angle(), at(19).angle(), at(20).angle()],
        [Num::int(336), Num::int(336), Num::int(330)]
    );
    assert_eq!(at(20).side(), at(19).side());
    // Not sweeping, it turns to the side once it comes within its tolerance of the target, as it
    // does of a side.
    let near = TurretAim::of(Num::ONE, Num::ZERO);
    let onto = near.aimed(target, &turret, Some(swept), Tick::ZERO);
    assert_eq!((onto.angle(), onto.side()), (Num::ZERO, SweepSide::Lesser));
    assert_eq!(
        near.aimed(target, &turret, None, Tick::ZERO).side(),
        SweepSide::Greater
    );
    // Its weapon starts within 60° of its target's bearing, short of it, either way; its pitch
    // within the turret's 2°.
    let aim_at = |angle: i64, pitch: i64| TurretAim::of(Num::int(angle), Num::int(pitch));
    let starts = |aim: TurretAim| aim.within_sweep(target, swept, &turret);
    assert!(starts(aim_at(59, 0)) && starts(aim_at(301, 2)));
    assert!(!starts(aim_at(60, 0)) && !starts(aim_at(300, 0)) && !starts(aim_at(0, 3)));
    // It rests at its rest whichever side it sweeps to next, but not while a shot lets it sweep,
    // and its rest's turn forgets a shot whose sweep ended.
    let rest = TurretAim::rest(&turret);
    assert!(onto.rests(&turret));
    let shot = rest.fired(&turret, Tick::ZERO);
    assert!(!shot.rests(&turret));
    assert!(!shot.rested(&turret, Tick::new(2)).rests(&turret));
    assert!(shot.rested(&turret, Tick::new(3)).rests(&turret));
}

#[test]
fn a_turrets_sweeps_hold_their_bounds_go_by_place_and_sweep_only_what_it_carries() {
    // A sweep is of a place below 64, an angle above 0 and up to 180°, and a positive speed.
    let new = |place, deg, speed| TurretSweepData::new(place, Num::int(deg), Num::int(speed));
    assert!(new(63, 180, 1).is_some());
    let refused = [new(64, 60, 1), new(0, 0, 1), new(0, 181, 1), new(0, 60, 0)];
    assert_eq!(refused, [None; 4]);
    let sweep = |place| new(place, 60, 1).unwrap();
    // Sweeps go by their places, each once, each of a place the turret carries.
    assert!(data(180, 2).sweeping(vec![sweep(0), sweep(2)]).is_some());
    assert!(data(180, 2).sweeping(vec![sweep(2), sweep(0)]).is_none());
    assert!(data(180, 2).sweeping(vec![sweep(1), sweep(1)]).is_none());
    let carrying = data(180, 2).carrying(vec![1]).unwrap();
    assert!(carrying.clone().sweeping(vec![sweep(1)]).is_some());
    assert!(carrying.sweeping(vec![sweep(0)]).is_none());
    // Read from data, its speed is its turret's own by default, and an angle of none fails.
    let read = |text: &str| Toml::parse::<TurretSweepData>(text).ok();
    assert_eq!(
        read("place = 1\ndeg = \"60\""),
        Some(new(1, 60, 1).unwrap())
    );
    assert_eq!(read("place = 1\ndeg = \"0\""), None);
}
