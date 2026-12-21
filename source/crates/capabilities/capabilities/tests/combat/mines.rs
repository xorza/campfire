//! A type's mine (04-capabilities/combat.md, A mine is a unit its toucher sets off).

use campfire_abilities::Abilities;
use campfire_math::Distance;
use campfire_names::Filters;
use campfire_units::Orphaned;

use super::*;
use crate::abilities::{abilities_match_with_modifiers, scripted};

/// A weapon of 10 damage: of a splash of 3 m to every enemy when `splash`, else to the unit it
/// strikes.
fn mine_weapon(game: &mut Match, splash: bool) -> ActionId {
    let splash = splash.then(|| Splash::new(Num::int(3), Filter::of_match(game, "enemies"), true));
    let weapon = TestWeapon {
        splash: splash.map(Option::unwrap),
        ..weapon_of_ten(game)
    };
    Combat::add_weapon(game, weapon)
}

/// A weapon of 10 damage to the unit it strikes, at an enemy.
fn weapon_of_ten(game: &Match) -> TestWeapon {
    TestWeapon {
        damage: WeaponDamage::amount([Num::int(10)]),
        ..TestWeapon::new(
            Filter::of_match_relations(game, RelationSet::Enemies),
            ActionRange::meters(Num::ZERO),
            Ticks::ZERO,
        )
    }
}

/// A field of 4 mines of `weapon` at the origin of team 0, of a body of radius 2 and 100 life,
/// that an enemy sets off once until it moves 2 m, its spends never below `least`, but once
/// orphaned with a `drain`, which it then loses a second; an enemy of a body of radius 1 2 m off,
/// which touches it, an ally that touches it, and an enemy 8 m off.
fn place_mine(
    game: &mut Match,
    weapon: ActionId,
    least: Option<Num>,
    drain: Option<Num>,
) -> [StableId; 4] {
    let [mine, unit] = load_types(game, [dummy(), dummy()]);
    for (unit_type, radius) in [(mine, 2), (unit, 1)] {
        let body = BodyShape::circle(Num::int(radius)).unwrap();
        Units::give_type(game, unit_type, BodyForm::new(body, Layer::FIRST));
    }
    let spec = MineSpec {
        action: weapon,
        touchers: Filters::from(Filter::of_match(game, "enemies")),
        count: NonZeroU16::new(4).unwrap(),
        moved: Distance::new(Num::int(2)).unwrap(),
        spend: DamageKind::new(0),
        least,
        drain,
    };
    Units::give_type(game, mine, spec);
    let mine = Spawn::of(mine, (0, 0, 0)).place(game);
    let place = |game: &mut Match, at: (i32, i32, i32), team| {
        Spawn::of(unit, at).team(Team::new(team)).place(game)
    };
    let toucher = place(game, (2, 0, 0), 1);
    let ally = place(game, (-2, 0, 0), 0);
    let far = place(game, (8, 0, 0), 1);
    [mine, toucher, ally, far]
}

/// Moves `unit` to `to`, as a move of the tick before would.
fn move_to(game: &mut Match, unit: StableId, to: (i32, i32, i32)) {
    let entity = game.unit_entity(unit);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(to);
}

/// The health of each of `units`.
fn healths<const N: usize>(game: &Match, units: [StableId; N]) -> [i64; N] {
    units.map(|unit| Stats::health(game, unit))
}

#[test]
fn a_mine_goes_off_at_each_toucher_once_until_it_moves_and_spends_its_life() {
    // In tick 0 the enemy that touches the mine sets one off, 10 to it alone, and the mine spends
    // a share of its life, 100 / 4 = 25; the ally that touches it and the enemy 8 m off set none
    // off.
    let mut game = fight_match();
    let weapon = mine_weapon(&mut game, false);
    let [mine, toucher, ally, far] = place_mine(&mut game, weapon, None, None);
    game.run_until(1);
    assert_eq!(
        healths(&game, [mine, toucher, ally, far]),
        [75, 90, 100, 100]
    );
    assert_eq!(game.part::<Mines>(mine).left(), 3);

    // It stands still: none more. It moves 1 m, within the 2 m of where it set the mine off:
    // none. It moves √8 m from there: a second, 80, the mine at 50.
    game.run_until(5);
    assert_eq!(healths(&game, [mine, toucher]), [75, 90]);
    move_to(&mut game, toucher, (2, 0, 1));
    game.run_until(6);
    assert_eq!(healths(&game, [mine, toucher]), [75, 90]);
    move_to(&mut game, toucher, (0, 0, 2));
    game.run_until(7);
    assert_eq!(healths(&game, [mine, toucher]), [50, 80]);

    // It steps off and back onto the same point: a unit that left the mine sets it off afresh,
    // a third, 70, the mine at 25; and once more, the last, which spends the mine's whole life
    // with no least: it dies.
    for (tick, healths_after) in [(8, [25, 70]), (10, [0, 60])] {
        move_to(&mut game, toucher, (0, 0, 10));
        game.run_until(tick);
        move_to(&mut game, toucher, (0, 0, 2));
        game.run_until(tick + 1);
        assert_eq!(healths(&game, [mine, toucher]), healths_after, "{tick}");
    }
    assert!(game.get::<Dead>(game.unit_entity(mine)).is_some());

    // With a least life of 1, the last mine's spend leaves 1, and the mine holds none: the
    // toucher's moves set off no more.
    let mut game = fight_match();
    let weapon = mine_weapon(&mut game, false);
    let [mine, toucher, ..] = place_mine(&mut game, weapon, Some(Num::ONE), None);
    game.run_until(1);
    for tick in [1, 3, 5, 7, 9] {
        move_to(&mut game, toucher, (0, 0, 10));
        game.run_until(tick + 1);
        move_to(&mut game, toucher, (2, 0, 0));
        game.run_until(tick + 2);
    }
    assert_eq!(healths(&game, [mine, toucher]), [1, 60]);
    assert_eq!(game.part::<Mines>(mine).left(), 0);

    // A spent mine still forgets the toucher that left it: healed to 100, it holds its 4 mines
    // again, ⌊4 · 100 / 100⌋, and the toucher, back on the point where it set off the last, sets
    // one off afresh, 50, the mine at ⌈3 · 100 / 4⌉ = 75.
    Combat::heal_unit(&mut game, mine, Num::int(99));
    game.run_until(12);
    assert_eq!(game.part::<Mines>(mine).left(), 4);
    game.run_until(13);
    assert_eq!(healths(&game, [mine, toucher]), [75, 50]);
    assert_eq!(game.part::<Mines>(mine).left(), 3);
}

#[test]
fn a_mine_sets_off_the_mines_its_life_loses_and_holds_those_it_heals() {
    // A mine of a splash: the toucher at (3, 0, 0), whose body just touches the mine's, sets off
    // 10 about the point of the mine's body nearest it, (2, 0, 0), its splash to every enemy whose
    // body lies within 3 m: the toucher, and not the enemy at (7, 0, 0), 4 m off, which a splash
    // about the toucher's center would reach; the mine at 75, 3 left.
    let mut game = fight_match();
    let weapon = mine_weapon(&mut game, true);
    let [mine, toucher, ally, far] = place_mine(&mut game, weapon, Some(Num::ONE), None);
    move_to(&mut game, toucher, (3, 0, 0));
    move_to(&mut game, far, (7, 0, 0));
    game.run_until(1);
    assert_eq!(
        healths(&game, [mine, toucher, ally, far]),
        [75, 90, 100, 100]
    );

    // 30 of damage takes it to 45, ⌈4 · 45 / 100⌉ = 2 mines: the one it lost goes off about its
    // own place in the next tick, as a detonation lands, the toucher 2 m from it at 80.
    Combat::damage(&mut game, None, mine, 30, DamageCause::Upkeep);
    game.run_until(2);
    assert_eq!(healths(&game, [mine, toucher]), [45, 90]);
    assert_eq!(game.part::<Mines>(mine).left(), 2);
    game.run_until(3);
    assert_eq!(
        healths(&game, [mine, toucher, ally, far]),
        [45, 80, 100, 100]
    );

    // A heal to 70 rises past no share, ⌊4 · 70 / 100⌋ = 2; to 80, past one, 3. The toucher then
    // sets one off afresh: 2 left, the mine spent down to 50, which it would not be with 1 left.
    Combat::heal_unit(&mut game, mine, Num::int(25));
    game.run_until(4);
    assert_eq!(game.part::<Mines>(mine).left(), 2);
    Combat::heal_unit(&mut game, mine, Num::int(10));
    game.run_until(5);
    assert_eq!(game.part::<Mines>(mine).left(), 3);
    move_to(&mut game, toucher, (0, 0, 10));
    game.run_until(6);
    move_to(&mut game, toucher, (2, 0, 0));
    game.run_until(7);
    assert_eq!(healths(&game, [mine, toucher]), [50, 70]);
    assert_eq!(game.part::<Mines>(mine).left(), 2);
}

#[test]
fn an_orphaned_mine_of_a_drain_ditches_the_mines_it_drains_and_keeps_no_least() {
    // A mine of a splash, a least of 1 and a drain of 3 a second, 100 · 3 / 30 = 10 a tick once
    // orphaned; the enemy at (4, 0, 0), 1 m off its body, is within the splash of a mine that goes
    // off about its place. Not orphaned, it drains nothing.
    let mut game = fight_match();
    let weapon = mine_weapon(&mut game, true);
    let [mine, toucher, ..] = place_mine(&mut game, weapon, Some(Num::ONE), Some(Num::int(3)));
    move_to(&mut game, toucher, (4, 0, 0));
    game.run_until(2);
    assert_eq!(healths(&game, [mine, toucher]), [100, 100]);
    assert_eq!(game.part::<Mines>(mine).left(), 4);

    // Orphaned, it drains 10 a tick: in 3 ticks to 70, ⌈4 · 70 / 100⌉ = 3 mines, in 8 to 20, 1
    // mine, and the 3 it lost go with no detonation, the enemy whole.
    let entity = game.unit_entity(mine);
    game.entity_mut(entity).insert(Orphaned);
    game.run_until(5);
    assert_eq!(healths(&game, [mine, toucher]), [70, 100]);
    assert_eq!(game.part::<Mines>(mine).left(), 3);
    game.run_until(10);
    assert_eq!(healths(&game, [mine, toucher]), [20, 100]);
    assert_eq!(game.part::<Mines>(mine).left(), 1);

    // The enemy touches it: its last mine goes off, 10 to the enemy, and its spend, of no least
    // for an orphan, takes the 20 its life held with the tick's drain: it dies in this tick, where
    // the drain alone would have taken two.
    move_to(&mut game, toucher, (3, 0, 0));
    game.run_until(11);
    assert_eq!(healths(&game, [mine, toucher]), [0, 90]);
    assert!(game.get::<Dead>(game.unit_entity(mine)).is_some());
}

#[test]
fn mines_spend_their_life_in_stable_id_order_whatever_their_archetypes() {
    // Two fields at the origin, each touched by the enemy in tick 0, so each spends its life by a
    // damage of no source, whose hook fails: the failures list the spends in the order the pass
    // dealt them, which is the order the mines met their toucher. The lower id's part, inserted
    // after the higher id's spawn, puts it in a later archetype, which a query meets after.
    let log = r#"fn on_damage_taken(ctx, m, d) { throw "taken"; }"#;
    let mut game = abilities_match_with_modifiers(log, &[("log", scripted(None, &[]))]);
    let weapon = mine_weapon(&mut game, false);
    let [first, ..] = place_mine(&mut game, weapon, None, None);
    let mine = *game.part::<UnitType>(first);
    let second = Spawn::of(mine, (0, 0, 0)).place(&mut game);
    assert!(first < second);
    for mine in [first, second] {
        Abilities::give(&mut game, mine, "log");
    }
    game.insert_parts(first, Apart);
    game.step();
    let taken = Release::hook("on_damage_taken");
    assert_eq!(
        Abilities::calls(&mut game),
        [(first, taken), (second, taken)]
    );
    assert_eq!(healths(&game, [first, second]), [75, 75]);
}

#[test]
fn a_mine_of_no_splash_lands_the_suicide_its_fall_holds() {
    // A weapon of no splash that spends 5 of its unit's life: alone in the match, nothing but the
    // mine's fall holds a hit. 30 of damage takes it to 70, ⌈4 · 70 / 100⌉ = 3 mines; the one it
    // lost holds its suicide, which lands in the next tick, the mine at 65, ⌈4 · 65 / 100⌉ = 3.
    let mut game = fight_match();
    let weapon = TestWeapon {
        suicide: Some(Num::int(5)),
        ..weapon_of_ten(&game)
    };
    let weapon = Combat::add_weapon(&mut game, weapon);
    let [mine, toucher, ..] = place_mine(&mut game, weapon, None, None);
    move_to(&mut game, toucher, (0, 0, 20));
    game.run_until(1);
    Combat::damage(&mut game, None, mine, 30, DamageCause::Upkeep);
    game.run_until(2);
    assert_eq!(healths(&game, [mine]), [70]);
    assert_eq!(
        (game.part::<Mines>(mine).left(), Combat::held_hits(&game)),
        (3, 1)
    );
    game.run_until(3);
    assert_eq!(healths(&game, [mine]), [65]);
    assert_eq!(
        (game.part::<Mines>(mine).left(), Combat::held_hits(&game)),
        (3, 0)
    );
}
