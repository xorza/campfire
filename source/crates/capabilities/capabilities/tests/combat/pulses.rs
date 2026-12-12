//! A type's pulses (streams-fire-and-poison.md, A type may fire at its place).

use campfire_units::Unfinished;

use super::*;

/// A weapon of 10 damage each `period` ticks, splashing 3 m to every unit `affects` selects but
/// its own, its clip `clip`.
fn pulse_weapon(game: &mut Match, period: u64, clip: Option<ClipRule>, affects: &str) -> ActionId {
    let splash = Splash::new(Num::int(3), Filter::of_match(game, affects), true).unwrap();
    let weapon = TestWeapon {
        rate: Rate::Period {
            ticks: PerRank::of([Ticks::new(period)]),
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

/// The ticks from `from` before `until` in which `unit`'s health falls, the match at `from`.
fn hurt_ticks(game: &mut Match, unit: StableId, from: u64, until: u64) -> Vec<u64> {
    let mut health = Stats::health(game, unit);
    let mut ticks = Vec::new();
    for tick in from..until {
        game.run_until(tick + 1);
        let now = Stats::health(game, unit);
        if now != health {
            ticks.push(tick);
            health = now;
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
    };
    let [field, near, ally, far] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, near, 0, 16), [0, 5, 10, 15]);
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
    };
    let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
    assert_eq!(hurt_ticks(&mut game, near, 0, 32), [3, 7, 27, 31]);
    assert_eq!(Stats::health(&game, field), 100);

    // A splash spares a unit of a tag its filter refuses: of `all:!sheltered`, a sheltered enemy
    // 2 m off keeps its 100 as the plain one takes 10 a shot (streams-fire-and-poison.md, A splash
    // may spare by its tags).
    let mut game = fight_match();
    let sheltered = Units::tagged_type(&mut game, &["sheltered"], &[]);
    dummy().give(&mut game, sheltered);
    let weapon = pulse_weapon(&mut game, 5, None, "all:!sheltered");
    let pulse = Pulse {
        action: weapon,
        delay: Ticks::ZERO,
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
            assert_eq!(hurt_ticks(game, near, 1, 12), Vec::<u64>::new());
            mark(game, field, false);
            assert_eq!(hurt_ticks(game, near, 12, 18), [12, 17]);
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
    for mark in [dead, unfinished] {
        let mut game = fight_match();
        let weapon = pulse_weapon(&mut game, 5, None, "all");
        let pulse = Pulse {
            action: weapon,
            delay: Ticks::ZERO,
        };
        let [field, near, ..] = place_field(&mut game, Pulses::from([pulse]));
        waits(&mut game, [field, near], mark);
    }
}
