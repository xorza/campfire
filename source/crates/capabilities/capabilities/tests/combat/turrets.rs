use campfire_navigation::{LocomotorAppearance, ZeroHourLocomotor};
use campfire_sim::DueIndex;
use campfire_units::{Destination, Facing, MoveStep, TurnStep};

use super::*;

/// A gunner of 30 damage within 8 m, 2 ticks after an attack's start every 5 ticks, whose
/// weapon, at place 0 of the slot kind 0, turns with a turret of 180° a second and 2° of
/// tolerance when the turret's slot is `slot` and it carries that place, as `turret` makes its
/// data; the target 5 m along −z, 90° from its facing of 0°.
fn turret_fight(
    game: &mut Match,
    slot: u8,
    turret: impl FnOnce(TurretData) -> TurretData,
) -> [StableId; 2] {
    let [gunner, target] = load_types(game, [combatant(100, 8, 2, 5, 30), dummy()]);
    let rate = *game.resource::<MatchRate>();
    let slot_kind = DeclaredName::new("weapon").unwrap();
    let data = turret(TurretData::new(Num::int(180), Num::int(2), slot_kind).unwrap());
    Units::give_type(game, gunner, Turret::of(&data, SlotKind::new(slot), rate));
    let gunner = Spawn::of(gunner, (0, 0, 0)).place(game);
    let target = Spawn::of(target, (0, 0, -5)).team(Team::new(1)).place(game);
    Combat::attack(game, gunner, target);
    [gunner, target]
}

#[test]
fn a_turret_turns_toward_its_target_and_its_attack_starts_within_its_tolerance() {
    // At 30 ticks a second, 6° a tick: after tick k the turret lies at 6(k + 1)°, 84° after
    // tick 13, 6° from its aim, and 90° in tick 14, where the attack starts.
    let mut game = fight_match();
    let [gunner, target] = turret_fight(&mut game, 0, |data| data);
    game.steps(14);
    let angle = |game: &Match| game.part::<TurretAim>(gunner).angle();
    assert_eq!(angle(&game), Num::int(84));
    assert_eq!(Attack::of(&game, gunner).started(), None);
    game.step();
    assert_eq!(angle(&game), Num::int(90));
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(14)));
    // A target that is gone leaves the turret idle: it turns back at half its rate, 3° a tick.
    let entity = game.unit_entity(target);
    game.despawn(entity);
    game.step();
    assert_eq!(angle(&game), Num::int(87));
    // The turret is held while it turns back, 87 ÷ 3 = 29 ticks, and leaves the index at rest.
    let turning = |game: &Match| {
        game.resource::<DueIndex<TurretAim>>()
            .due_at(game.unit_entity(gunner))
    };
    assert_eq!(turning(&game), Some(Tick::ZERO));
    game.steps(29);
    assert_eq!((angle(&game), turning(&game)), (Num::ZERO, None));

    // A weapon of another slot kind than the turret's, or at a place of its kind the turret does
    // not carry, starts at once, and the turret, which aims for none of its weapons, stays at
    // rest, out of the index; one at a place it carries waits, its turret turning.
    for (slot, places, started, turned) in [
        (1, None, Some(Tick::new(0)), 0),
        (0, Some(vec![1]), Some(Tick::new(0)), 0),
        (0, Some(vec![0, 1]), None, 6),
    ] {
        let mut game = fight_match();
        let [gunner, _] = turret_fight(&mut game, slot, |data| match places {
            Some(places) => data.carrying(places).unwrap(),
            None => data,
        });
        game.step();
        assert_eq!(Attack::of(&game, gunner).started(), started, "{slot}");
        assert_eq!(angle(&game), Num::int(turned), "{slot}");
        let rests = turning(&game).is_none();
        assert_eq!(rests, turned == 0, "{slot}");
    }
    // A place past the last a turret holds is refused.
    let slot_kind = DeclaredName::new("weapon").unwrap();
    let data = TurretData::new(Num::int(180), Num::int(2), slot_kind).unwrap();
    assert!(data.carrying(vec![Turret::MOST_PLACES]).is_none());
}

#[test]
fn a_sweeping_turret_starts_within_its_sweep_and_swings_past_its_target_after_each_shot() {
    // A turret of 6° a tick that sweeps its weapon 60° either side at twice its turn, 12° a
    // tick: its angle after tick k is 6(k + 1)°, so in tick 5, at 36°, 54° short of its target's
    // bearing of 90°, within 60°, the attack starts, as it would not before 90° unswept. Its
    // shot 2 ticks on, in tick 7, lets it sweep in ticks 8 and 9, 12° a tick toward 150°, its
    // greater side, to 60° and 72°; in tick 10 it turns 6° toward 90°, at 78°.
    let mut game = fight_match();
    let sweep = TurretSweepData::new(0, Num::int(60), Num::int(2)).unwrap();
    let [gunner, _] = turret_fight(&mut game, 0, |data| data.sweeping(vec![sweep]).unwrap());
    let angle = |game: &Match| game.part::<TurretAim>(gunner).angle();
    game.steps(5);
    assert_eq!(Attack::of(&game, gunner).started(), None);
    game.step();
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(5)));
    let mut angles = vec![angle(&game)];
    for _ in 6..=10 {
        game.step();
        angles.push(angle(&game));
    }
    assert_eq!(angles, [36, 42, 48, 60, 72, 78].map(Num::int));
}

#[test]
fn a_pitching_turret_holds_its_attack_until_its_pitch_lies_within_its_tolerance() {
    // Its pitch turns 30° a second, 1° a tick, to its fire pitch of 30°: after n ticks it lies at
    // n°, 27° after 27 ticks, its angle at 90° since 15; in tick 27 it reaches 28°, within 2° of
    // 30°, and the attack starts.
    let mut game = fight_match();
    let pitch = TurretPitchData::new(Num::int(30), Some(Num::int(30)), Num::ZERO, Num::ZERO);
    let [gunner, target] = turret_fight(&mut game, 0, |data| data.pitched(pitch.unwrap()));
    let aim = |game: &Match| *game.part::<TurretAim>(gunner);
    game.steps(27);
    assert_eq!(aim(&game), TurretAim::of(Num::int(90), Num::int(27)));
    assert_eq!(Attack::of(&game, gunner).started(), None);
    game.step();
    assert_eq!(aim(&game).pitch(), Num::int(28));
    assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(27)));
    // With its target gone, it pitches back at half its rate, 0.5° a tick, as it turns back.
    game.steps(2);
    let entity = game.unit_entity(target);
    game.despawn(entity);
    game.step();
    let half = Num::HALF;
    assert_eq!(aim(&game), TurretAim::of(Num::int(87), Num::int(30) - half));
}

#[test]
fn a_restored_turret_aim_is_within_a_turn_level_bounds_and_of_a_type_with_a_turret() {
    let mut game = fight_match();
    let [gunner, target] = turret_fight(&mut game, 0, |data| data);
    game.step();
    let [gunner, target] = [gunner, target].map(|id| game.unit_entity(id));
    let aim = |angle: i64, pitch: i64| TurretAim::of(Num::int(angle), Num::int(pitch));
    let checks = [
        (aim(359, 90), gunner),
        (aim(359, -90), gunner),
        (aim(359, 91), gunner),
        (aim(359, 0), target),
    ]
    .map(|(aim, entity)| aim.check(&game, entity));
    assert_eq!(checks, [true, true, false, false]);
    // An aim of the angle of `bits`, level, its sweep's fields those of a level aim along the
    // body, which follow its angle and its pitch.
    let decoded = |bits: i64| {
        let level = Binary::encode(&TurretAim::of(Num::ZERO, Num::ZERO));
        let head = Binary::encode(&(Num::ZERO, Num::ZERO)).len();
        let mut encoded = Binary::encode(&(Num::from_bits(bits), Num::ZERO));
        encoded.extend_from_slice(&level[head..]);
        Binary::decode::<TurretAim>(&encoded)
    };
    let full = 360 << Num::FRAC_BITS;
    let read =
        [0, full - 1, full].map(|bits| decoded(bits).is_ok_and(|aim| aim.check(&game, gunner)));
    assert_eq!(read, [true, true, false]);
}

#[test]
fn an_attacker_of_no_turret_turns_toward_its_target_and_attacks_within_its_aim() {
    // A gunner facing 0° that turns 6° a tick and aims within 2°, its target 5 m along −z, 90°
    // round: it asks to face its target each tick, and the units turn it after the acts, so after
    // n ticks it faces 6n°, 84° after 14, which tick 14's start reads, and 90° in tick 14, which
    // tick 15's start reads and starts the attack. A turret that carries no place of its weapon's
    // leaves the body to aim it alike.
    for turret in [None, Some(vec![1])] {
        let mut game = fight_match();
        let [gunner, target] = load_types(
            &mut game,
            [combatant(100, 8, 2, 5, 30).aiming(Num::int(2)), dummy()],
        );
        Units::give_type(&mut game, gunner, TurnStep::new(Num::int(6)).unwrap());
        if let Some(places) = turret {
            let rate = *game.resource::<MatchRate>();
            let slot_kind = DeclaredName::new("weapon").unwrap();
            let data = TurretData::new(Num::int(180), Num::int(2), slot_kind).unwrap();
            let data = data.carrying(places).unwrap();
            Units::give_type(&mut game, gunner, Turret::of(&data, SlotKind::new(0), rate));
        }
        let gunner = Spawn::of(gunner, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(target, (0, 0, -5))
            .team(Team::new(1))
            .place(&mut game);
        let facing = |game: &Match| game.part::<Facing>(gunner).degrees();
        Combat::attack(&mut game, gunner, target);
        game.steps(14);
        assert_eq!(facing(&game), Num::int(84));
        assert_eq!(Attack::of(&game, gunner).started(), None);
        game.step();
        assert_eq!(facing(&game), Num::int(90));
        assert_eq!(Attack::of(&game, gunner).started(), None);
        game.step();
        assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(15)));
    }
}

#[test]
fn an_attacker_turns_to_aim_about_its_types_pivot() {
    // A gunner facing 0° at the origin, of no turn step, so it turns at once, and its target 5 m
    // behind it, at 180°: on a locomotor of a pivot 2 m behind its center, at (−2, 0, 0), it
    // turns about the pivot and its center swings to (−4, 0, 0), 1 m from the target; on one of
    // a pivot of 0, or on none, it turns where it stands. Each faces 180° once tick 0 ends and
    // starts its attack in tick 1.
    for (pivot, at) in [
        (Some(-2), (-4, 0, 0)),
        (Some(0), (0, 0, 0)),
        (None, (0, 0, 0)),
    ] {
        let mut game = Match::builder(&[
            Capability::Stats,
            Capability::Combat,
            Capability::Navigation,
        ])
        .build();
        Combat::load_weapon_stats(&mut game);
        let [gunner, target] = load_types(
            &mut game,
            [combatant(100, 8, 2, 5, 30).aiming(Num::int(2)), dummy()],
        );
        if let Some(pivot) = pivot {
            let wheels = ZeroHourLocomotor::of(LocomotorAppearance::FourWheels, Num::int(10));
            let locomotor = ZeroHourLocomotor {
                pivot: Num::int(pivot),
                ..wheels
            };
            Navigation::load_locomotor(&mut game, gunner, locomotor);
        }
        let gunner = Spawn::of(gunner, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(target, (-5, 0, 0))
            .team(Team::new(1))
            .place(&mut game);
        Combat::attack(&mut game, gunner, target);
        game.step();
        assert_eq!(game.part::<Facing>(gunner).degrees(), Num::int(180));
        assert_eq!(game.part::<Position>(gunner).get(), Vec3::from(at));
        assert_eq!(Attack::of(&game, gunner).started(), None);
        game.step();
        assert_eq!(Attack::of(&game, gunner).started(), Some(Tick::new(1)));
    }
}

#[test]
fn an_attacker_that_walks_is_turned_by_its_walk_alone() {
    // A gunner on wheels of a pivot 2 m behind its center, facing 0° and walking 50 m along 0°,
    // its target 5 m behind it, in its reach: its attack asks it to face 180°, which the turn
    // passes as it walks, so its walk drives it straight on, facing 0° on the line z = 0, and
    // its attack does not start.
    let mut game = Match::builder(&[
        Capability::Stats,
        Capability::Combat,
        Capability::Navigation,
    ])
    .build();
    Combat::load_weapon_stats(&mut game);
    let [gunner, target] = load_types(
        &mut game,
        [combatant(100, 8, 2, 5, 30).aiming(Num::int(2)), dummy()],
    );
    let wheels = ZeroHourLocomotor::of(LocomotorAppearance::FourWheels, Num::int(10));
    let locomotor = ZeroHourLocomotor {
        pivot: Num::int(-2),
        ..wheels
    };
    Navigation::load_locomotor(&mut game, gunner, locomotor);
    Units::give_type(&mut game, gunner, MoveStep::new(Num::ONE).unwrap());
    let gunner = Spawn::of(gunner, (0, 0, 0)).place(&mut game);
    let target = Spawn::of(target, (-5, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    *game.part_mut::<Destination>(gunner) = Destination::to(Some(Vec3::from((50, 0, 0))));
    Combat::attack(&mut game, gunner, target);
    game.steps(3);
    assert_eq!(game.part::<Facing>(gunner).degrees(), Num::ZERO);
    assert_eq!(game.part::<Position>(gunner).get().z, Num::ZERO);
    assert_eq!(
        game.part::<Destination>(gunner).get(),
        Some(Vec3::from((50, 0, 0)))
    );
    assert_eq!(Attack::of(&game, gunner).started(), None);
}
