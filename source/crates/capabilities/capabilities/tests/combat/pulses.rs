//! A type's pulses (04-capabilities/combat.md, A type may fire at its place) and defenses
//! (04-capabilities/combat.md, A type may defend with a weapon of its own).

use campfire_actions::ActionBook;
use campfire_math::Distance;
use campfire_names::Filters;
use campfire_stats::Applier;
use campfire_units::{Lifespan, Unfinished};

use super::*;

/// A weapon of 10 damage each `period` ticks, splashing 3 m to every unit `affects` selects but
/// its own, its clip `clip`.
fn pulse_weapon(game: &mut Match, period: u64, clip: Option<ClipRule>, affects: &str) -> ActionId {
    let splash = Splash::new(Num::int(3), Filter::of_match(game, affects), true).unwrap();
    let weapon = TestWeapon {
        rate: Rate::Period {
            ticks: PerRank::of([Ticks::new(period)]),
            most: None,
            bonus: None,
        },
        damage: WeaponDamage::amount([Num::int(10)]),
        splash: Some(splash),
        clip,
        ..TestWeapon::new(
            Filter::of_match_relations(game, RelationSet::Enemies),
            ActionRange::meters(Num::int(2)),
            Ticks::ZERO,
        )
    };
    Combat::add_weapon(game, weapon)
}

/// A field of `pulses` at the origin of team 0, spawned before tick 0; an enemy 2 m from it, an
/// ally 2 m from it, and an enemy 6 m from it, past its splash.
fn place_field(game: &mut Match, pulses: Pulses) -> [StableId; 4] {
    let [field, dummy] = load_types(game, [dummy(), dummy()]);
    Units::give_type(game, field, pulses);
    let field = Spawn::of(field, (0, 0, 0)).place(game);
    let place = |game: &mut Match, x, team| {
        Spawn::of(dummy, (x, 0, 0))
            .team(Team::new(team))
            .place(game)
    };
    let near = place(game, 2, 1);
    let ally = place(game, -2, 0);
    let far = place(game, 6, 1);
    [field, near, ally, far]
}

/// The modifier `armed`, of the tag `armed`, in `game`, and gives the attack `action` the test
/// `all:armed`, so its unit fires it only while it holds the modifier.
fn arm(game: &mut Match, action: ActionId) -> ModifierId {
    let data = ModifierData {
        tags: vec![DeclaredName::new("armed").unwrap()],
        ..ModifierData::default()
    };
    Stats::load_modifier(game, PackageIndex::MODE, "armed", &data, None);
    let when = Filter::of_match(game, "all:armed");
    ActionBook::amend(game, |_, book| book.set_when(action, Some(when)));
    Stats::modifier(game, PackageIndex::MODE, "armed").unwrap()
}

/// The ticks from `from` before `until` in which the health of each of `units` falls, the match
/// at `from`.
fn hurt_ticks<const N: usize>(
    game: &mut Match,
    units: [StableId; N],
    from: u64,
    until: u64,
) -> [Vec<u64>; N] {
    let mut healths = units.map(|unit| Stats::health(game, unit));
    let mut ticks = [(); N].map(|()| Vec::new());
    for tick in from..until {
        game.run_until(tick + 1);
        for ((&unit, health), hurt) in units.iter().zip(&mut healths).zip(&mut ticks) {
            let now = Stats::health(game, unit);
            if now != *health {
                hurt.push(tick);
                *health = now;
            }
        }
    }
    ticks
}

#[test]
fn a_pulse_splashes_about_its_unit_each_period_from_its_delay() {
    // A pulse of a 5-tick period from its spawn on fires in ticks 0, 5, 10 and 15, 10 to each unit
    // within 3 m but its own, the ally too, and not to the enemy 6 m away.
    let mut game = fight_match();
    let weapon = pulse_weapon(&mut game, 5, None, "all");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ZERO,
        swell: None,
        spread: None,
        aim: PulseAim::Place,
    };
    let [field, near, ally, far] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, [near], 0, 16), [[0, 5, 10, 15]]);
    let healths = [field, near, ally, far].map(|unit| Stats::health(&game, unit));
    assert_eq!(healths, [100, 60, 60, 100]);

    // Delayed 3 ticks, of a clip of 2 shots that reloads in 20: shots in ticks 3 and 7, the clip
    // empty, then 7 + 20 = 27 and 31.
    let mut game = fight_match();
    let clip = ClipRule {
        shots: NonZeroU16::new(2).unwrap(),
        reload: Ticks::new(20),
        refill: ClipRefill::Time,
    };
    let weapon = pulse_weapon(&mut game, 4, Some(clip), "all");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::new(3),
        swell: None,
        spread: None,
        aim: PulseAim::Place,
    };
    let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, [near], 0, 32), [[3, 7, 27, 31]]);
    assert_eq!(Stats::health(&game, field), 100);

    // A pulse that swells over 5 ticks each way, every 2 ticks, of a field whose life ends at tick
    // 20: its 3 m reach 0.6 m a tick from tick 0 on, first past the enemy 2 m off at tick 4, 2.4 m,
    // and the last 5 ticks of its life shrink it by as much, 2.4 m left at tick 16 and 1.2 m at
    // tick 18, short of the enemy: 7 shots, 70 of its 100 (04-capabilities/combat.md, A pulse may
    // swell).
    let mut game = fight_match();
    let weapon = pulse_weapon(&mut game, 2, None, "all");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ZERO,
        swell: Some(Swell {
            grow: Ticks::new(5),
            shrink: Ticks::new(5),
        }),
        spread: None,
        aim: PulseAim::Place,
    };
    let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    let clock = |game: &Match| *game.part::<Swelling>(field);
    assert_eq!(
        (clock(&game).starts(), clock(&game).ends()),
        (Tick::ZERO, None)
    );
    game.insert_parts(field, Lifespan::until(Tick::new(20)));
    // Its clock takes the life's end, which its clients draw its width by.
    assert_eq!(clock(&game).ends(), Some(Tick::new(20)));
    assert_eq!(
        hurt_ticks(&mut game, [near], 0, 21),
        [[4, 6, 8, 10, 12, 14, 16]]
    );
    assert_eq!(Stats::health(&game, near), 30);

    // A pulse that spreads 3 shots over 10 ticks from its delay of 1 fires in ticks 1, 1 + ⌊10 / 3⌋
    // = 4 and 1 + ⌊20 / 3⌋ = 7, whatever its weapon's period of 2, and none after its count
    // (04-capabilities/combat.md, A pulse may spread its shots).
    let mut game = fight_match();
    let weapon = pulse_weapon(&mut game, 2, None, "all");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ONE,
        swell: None,
        spread: Some(PulseSpread {
            count: NonZeroU16::new(3).unwrap(),
            over: Ticks::new(10),
        }),
        aim: PulseAim::Place,
    };
    let [_, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, [near], 0, 21), [[1, 4, 7]]);
    assert_eq!(Stats::health(&game, near), 70);

    // A splash spares a unit of a tag its filter refuses: of `all:!sheltered`, a sheltered enemy
    // 2 m off keeps its 100 as the plain one takes 10 a shot (04-capabilities/combat.md, A splash
    // may spare by its tags).
    let mut game = fight_match();
    let sheltered = Units::tagged_type(&mut game, &["sheltered"], &[]);
    dummy().give(&mut game, sheltered);
    let weapon = pulse_weapon(&mut game, 5, None, "all:!sheltered");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ZERO,
        swell: None,
        spread: None,
        aim: PulseAim::Place,
    };
    let [_, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    let covered = Spawn::of(sheltered, (0, 0, 2))
        .team(Team::new(1))
        .place(&mut game);
    game.run_until(6);
    let healths = [near, covered].map(|unit| Stats::health(&game, unit));
    assert_eq!(healths, [80, 100]);

    // A dead field fires none until it lives again, nor an unfinished one until it is finished,
    // then at once, as its next shot is past.
    let waits =
        |game: &mut Match, [field, near]: [StableId; 2], mark: fn(&mut Match, StableId, bool)| {
            game.run_until(1);
            mark(game, field, true);
            assert_eq!(hurt_ticks(game, [near], 1, 12), [Vec::<u64>::new()]);
            mark(game, field, false);
            assert_eq!(hurt_ticks(game, [near], 12, 18), [[12, 17]]);
        };
    let dead = |game: &mut Match, field: StableId, holds: bool| {
        if holds {
            game.insert_parts(field, Dead);
        } else {
            let entity = game.unit_entity(field);
            game.entity_mut(entity).remove::<Dead>();
        }
    };
    let unfinished = |game: &mut Match, field: StableId, holds: bool| {
        if holds {
            game.insert_parts(field, Unfinished);
        } else {
            let entity = game.unit_entity(field);
            game.entity_mut(entity).remove::<Unfinished>();
        }
    };
    // A pulse whose attack asks for a tag its unit lacks fires none until its unit holds it, then
    // at once, as its next shot is past (04-capabilities/combat.md, A pulse fires under its
    // attack's when).
    let mut game = fight_match();
    let weapon = pulse_weapon(&mut game, 5, None, "all");
    let armed = arm(&mut game, weapon);
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ZERO,
        swell: None,
        spread: None,
        aim: PulseAim::Place,
    };
    let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, [near], 0, 8), [Vec::<u64>::new()]);
    Stats::give_modifier(&mut game, field, armed, Applier::MODE);
    assert_eq!(hurt_ticks(&mut game, [near], 8, 14), [[8, 13]]);
    for mark in [dead, unfinished] {
        let mut game = fight_match();
        let weapon = pulse_weapon(&mut game, 5, None, "all");
        let pulse = Pulse {
            action: weapon,
            delay: Ticks::ZERO,
            swell: None,
            spread: None,
            aim: PulseAim::Place,
        };
        let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
        waits(&mut game, [field, near], mark);
    }
}

/// A defense of a weapon of 10 damage each 5 ticks within 4 m, dealing its unit `suicide` as it
/// fires, whose first rank of targets is an enemy `missile`, its second an enemy `soldier`,
/// scanning each `scan` ticks within 8 m; and the types of a missile of 20 health, which stays
/// when it dies, and of a soldier of 100.
fn defense(game: &mut Match, scan: u64, suicide: Option<i64>) -> (Pulse, [UnitType; 2]) {
    let missile = Units::tagged_type(game, &["missile"], &[]);
    combatant(20, 0, 0, 1, 0)
        .on_death(OnDeath::Stay)
        .give(game, missile);
    let soldier = Units::tagged_type(game, &["soldier"], &[]);
    dummy().give(game, soldier);
    let weapon = TestWeapon {
        rate: Rate::Period {
            ticks: PerRank::of([Ticks::new(5)]),
            most: None,
            bonus: None,
        },
        damage: WeaponDamage::amount([Num::int(10)]),
        suicide: suicide.map(Num::int),
        ..TestWeapon::new(
            Filter::of_match_relations(game, RelationSet::Enemies),
            ActionRange::meters(Num::int(4)),
            Ticks::ZERO,
        )
    };
    let action = Combat::add_weapon(game, weapon);
    let rank = |text| Filters::from(Filter::of_match(game, text));
    let defense = Defense {
        targets: Box::new([rank("enemies:missile"), rank("enemies:soldier")]),
        scan: Ticks::new(scan),
        scan_range: Distance::new(Num::int(8)).unwrap(),
    };
    let pulse = Pulse {
        action,
        delay: Ticks::ZERO,
        swell: None,
        spread: None,
        aim: PulseAim::Defense(defense),
    };
    (pulse, [missile, soldier])
}

#[test]
fn a_defense_fires_at_the_nearest_of_its_first_rank_within_range_whatever_its_unit_does() {
    // A field of the defense at the origin, which attacks a plain enemy of 200 health 2 m off with
    // its own weapon of 30 each 5 ticks; enemy missiles 3 m and 4 m off and one 7 m off, past the
    // range; a soldier 2 m off. Its scan comes at its spawn and not again before tick 100, so
    // each new target is one a death made it scan for.
    let mut game = fight_match();
    let (pulse, [missile, soldier]) = defense(&mut game, 100, None);
    let [field, plain] = load_types(&mut game, [fighter(), combatant(200, 0, 0, 1, 0)]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    let field = Spawn::of(field, (0, 0, 0)).place(&mut game);
    let enemy = |game: &mut Match, unit_type, at: (i32, i32, i32)| {
        Spawn::of(unit_type, at).team(Team::new(1)).place(game)
    };
    let plain = enemy(&mut game, plain, (0, 0, 2));
    let near = enemy(&mut game, missile, (-3, 0, 0));
    let next = enemy(&mut game, missile, (0, 0, -4));
    let far = enemy(&mut game, missile, (7, 0, 0));
    let soldier = enemy(&mut game, soldier, (2, 0, 0));
    Combat::attack(&mut game, field, plain);
    // No shot is held before the first.
    assert_eq!(
        game.part::<DefenseShots>(field).iter().collect::<Vec<_>>(),
        [None]
    );
    // The nearest missile within 4 m takes 10 at the spawn and 10 at tick 5, and dies; the
    // next, 4 m off, at ticks 10 and 15. With no missile left within range, the soldier is
    // taken over the one 7 m off, as one within range comes first: 10 each 5 ticks from tick
    // 20. The field's own attack strikes the plain enemy beside it, its windup of 2 ticks after
    // each start, as it would with no defense.
    let hurt = hurt_ticks(&mut game, [near, next, far, soldier, plain], 0, 31);
    let expected: [&[u64]; 5] = [
        &[0, 5],
        &[10, 15],
        &[],
        &[20, 25, 30],
        &[2, 7, 12, 17, 22, 27],
    ];
    assert_eq!(hurt, expected);
    let healths = [soldier, plain].map(|unit| Stats::health(&game, unit));
    assert_eq!(healths, [70, 20]);
    // Its last shot, which its clients draw, is the one of tick 30, at the soldier.
    let last = DefenseShot {
        tick: Tick::new(30),
        target: soldier,
    };
    assert_eq!(
        game.part::<DefenseShots>(field).iter().collect::<Vec<_>>(),
        [Some(last)]
    );
}

#[test]
fn a_defense_tracks_a_target_beyond_its_range_until_it_comes_within() {
    // The spawn's scan finds only the missile 7 m off, past the range of 4 m, within the scan's 8:
    // the defense fires none, but tracks it, and fires as it stands within range, at once, in
    // the tick it comes 3 m off; its next shot 5 ticks later.
    let mut game = fight_match();
    let (pulse, [missile, _]) = defense(&mut game, 100, None);
    let [field] = load_types(&mut game, [dummy()]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    let field = Spawn::of(field, (0, 0, 0)).place(&mut game);
    let far = Spawn::of(missile, (7, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    assert_eq!(hurt_ticks(&mut game, [far], 0, 7), [Vec::<u64>::new()]);
    // A target tracked beyond the range is no shot.
    assert_eq!(
        game.part::<DefenseShots>(field).iter().collect::<Vec<_>>(),
        [None]
    );
    *game.part_mut::<Position>(far) = Position::from((3, 0, 0));
    assert_eq!(hurt_ticks(&mut game, [far], 7, 13), [[7, 12]]);

    // A target that leaves the range it stood in is scanned for again as the weapon is ready:
    // the missile 3 m off takes the spawn's shot, then stands 7 m off, so the shot of tick 5 goes
    // to the one 3.5 m off, though the scan's own time is tick 100.
    let mut game = fight_match();
    let (pulse, [missile, _]) = defense(&mut game, 100, None);
    let [field] = load_types(&mut game, [dummy()]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    Spawn::of(field, (0, 0, 0)).place(&mut game);
    let enemy = |game: &mut Match, at: Vec3| Spawn::of(missile, at).team(Team::new(1)).place(game);
    let first = enemy(&mut game, Vec3::from((3, 0, 0)));
    let second = enemy(
        &mut game,
        Vec3::new(Num::ZERO, Num::ZERO, Num::int(3) + Num::HALF),
    );
    assert_eq!(
        hurt_ticks(&mut game, [first, second], 0, 1),
        [vec![0], vec![]]
    );
    *game.part_mut::<Position>(first) = Position::from((7, 0, 0));
    assert_eq!(
        hurt_ticks(&mut game, [first, second], 1, 11),
        [vec![], vec![5, 10]]
    );

    // A defense whose attack asks for a tag its unit lacks neither scans nor fires, though a
    // missile stands 3 m off; as its unit comes to hold the tag, it scans and fires at once, in
    // tick 5, then 5 ticks later.
    let mut game = fight_match();
    let (pulse, [missile, _]) = defense(&mut game, 100, None);
    let armed = arm(&mut game, pulse.action);
    let [field] = load_types(&mut game, [dummy()]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    let field = Spawn::of(field, (0, 0, 0)).place(&mut game);
    let near = Spawn::of(missile, (3, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    assert_eq!(hurt_ticks(&mut game, [near], 0, 5), [Vec::<u64>::new()]);
    assert_eq!(
        game.part::<DefenseShots>(field).iter().collect::<Vec<_>>(),
        [None]
    );
    Stats::give_modifier(&mut game, field, armed, Applier::MODE);
    assert_eq!(hurt_ticks(&mut game, [near], 5, 11), [[5, 10]]);

    // A defense of a suicide of no splash spends its unit as it fires and strikes it alone: the
    // missile 3 m off keeps its 20 as the field dies in the spawn's tick (09-zero-hour.md,
    // A demo trap is a defense that spends its unit).
    let mut game = fight_match();
    let (pulse, [missile, _]) = defense(&mut game, 100, Some(1000));
    let [field] = load_types(&mut game, [combatant(100, 0, 0, 1, 0)]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    let field = Spawn::of(field, (0, 0, 0)).place(&mut game);
    let near = Spawn::of(missile, (3, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.run_until(1);
    assert!(game.try_part::<Dead>(field).is_some());
    assert_eq!(Stats::health(&game, near), 20);

    // A missile 10 m off lies past the scan's range: none is tracked, and one that comes within
    // range is taken only by the next scan, at tick 10.
    let mut game = fight_match();
    let (pulse, [missile, _]) = defense(&mut game, 10, None);
    let [field] = load_types(&mut game, [dummy()]);
    Units::give_type(&mut game, field, Pulses::from([pulse]));
    Spawn::of(field, (0, 0, 0)).place(&mut game);
    let far = Spawn::of(missile, (10, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.run_until(3);
    *game.part_mut::<Position>(far) = Position::from((3, 0, 0));
    assert_eq!(hurt_ticks(&mut game, [far], 3, 16), [[10, 15]]);
}
