//! The wander of `orders` (04-capabilities/control.md, A unit may wander).

use super::*;

/// A wanderer's type of a weapon that reaches 2 m, stepping a meter a tick, which wanders `x`
/// and `z`, each a range of one value, so each draw is that value.
fn wanderer(game: &mut Match, x: i16, z: i16) -> UnitType {
    let unit_type = armed(game, combatant(100, 2, 1, 30, 10), Some(meter()));
    let range = |value| WanderRange::new(value, value).unwrap();
    let wander = WanderData {
        x: range(x),
        z: range(z),
    };
    Units::give_type(game, unit_type, wander);
    unit_type
}

/// An idle wanderer walks to its place plus its offset, (5, 0, −3) from the origin, the first
/// tick it stands idle; a walker of no wander stays. One of offset (1, 0, 0), which arrives in
/// the tick it walks, walks again the next: a meter a tick, at (1, 0, 0) and then (2, 0, 0).
#[test]
fn an_idle_wanderer_walks_to_its_place_plus_its_offset_each_tick_it_stands_idle() {
    let mut game = orders_match();
    let far = wanderer(&mut game, 5, -3);
    let near = wanderer(&mut game, 1, 0);
    let still = armed(&mut game, still_target(100), Some(meter()));
    let far = Spawn::of(far, (0, 0, 0)).place(&mut game);
    let near = Spawn::of(near, (0, 0, 20)).place(&mut game);
    let still = Spawn::of(still, (20, 0, 0)).place(&mut game);
    assert_eq!(game.try_part::<Wanders>(far), Some(&Wanders));
    assert_eq!(game.try_part::<Wanders>(still), None);
    game.step_with(&[]);
    assert_eq!(
        game.part::<Destination>(far).get(),
        Some(Vec3::from((5, 0, -3)))
    );
    assert_eq!(game.part::<Position>(near).get(), Vec3::from((1, 0, 20)));
    assert_eq!(game.part::<Destination>(near).get(), None);
    assert_eq!(game.part::<Destination>(still).get(), None);
    assert_eq!(game.part::<Position>(still).get(), Vec3::from((20, 0, 0)));
    game.step_with(&[]);
    assert_eq!(game.part::<Position>(near).get(), Vec3::from((2, 0, 20)));
}

/// A wanderer with an attack target, in reach and so walking nowhere, wanders not; one its
/// player orders to (20, 0, 7) walks there, as the order comes after the wander's draw in the
/// tick, and its walk keeps it from wandering the next.
#[test]
fn a_wanderer_that_attacks_or_walks_wanders_not() {
    let mut game = orders_match();
    let wanders = wanderer(&mut game, 5, -3);
    let dummy = armed(&mut game, still_target(100), None);
    let attacker = Spawn::of(wanders, (0, 0, 0)).place(&mut game);
    let walker = Spawn::of(wanders, (20, 0, 0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let prey = Spawn::of(dummy, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, attacker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(prey))), dues);
    });
    game.step_with(&[(PlayerSlot::new(0), &move_to(walker, 20, 7))]);
    assert_eq!(game.part::<Destination>(attacker).get(), None);
    assert_eq!(game.part::<Position>(attacker).get(), Vec3::from((0, 0, 0)));
    assert_eq!(
        game.part::<Destination>(walker).get(),
        Some(Vec3::from((20, 0, 7)))
    );
    game.step_with(&[]);
    assert_eq!(
        game.part::<Destination>(walker).get(),
        Some(Vec3::from((20, 0, 7)))
    );
    assert_eq!(game.part::<Position>(walker).get(), Vec3::from((20, 0, 2)));
}
