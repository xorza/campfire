//! The wanders of `orders`, of a type and ordered (04-capabilities/control.md, A unit may wander;
//! 04-capabilities/control.md, A wander may be ordered about a place).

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

/// A mode's `[wander]` of `x` and `z`, each a range of one value, so each draw is that value.
fn mode_wander(game: &mut Match, x: i16, z: i16) {
    let range = |value| WanderRange::new(value, value).unwrap();
    let ranges = WanderData {
        x: range(x),
        z: range(z),
    };
    Orders::load_wander(game, ranges);
}

/// Units ordered to wander by offsets of (3, 0, 4), 5 m off, walk each to its own place plus the
/// offset, a meter a tick: there in tick 4, and again there at each arrival, as the offset is from
/// the place, not from where the unit stands. The scan of one that stands between two walks takes
/// no enemy, and a restore holds the place. An evacuation keeps the wander, and a move ends it.
#[test]
fn an_ordered_wanderer_walks_about_its_place_until_another_order() {
    let build = || {
        let mut game = orders_match();
        mode_wander(&mut game, 3, 4);
        let walker = armed(&mut game, combatant(100, 2, 1, 30, 10), Some(meter()));
        Orders::load_acquire(&mut game, walker, 1, &["enemies"]);
        (game, walker)
    };
    let (mut game, walker) = build();
    let dummy = armed(&mut game, still_target(100), None);
    let place = |game: &mut Match, x: i16| {
        Spawn::of(walker, (x, 0, 0))
            .owner(PlayerSlot::new(0))
            .place(game)
    };
    let [first, second] = [0, 20].map(|x| place(&mut game, x));
    let wander = order_to(&[first, second], OrdersDirective::Wander);
    game.step_with(&[(PlayerSlot::new(0), &wander)]);
    let goal = |game: &Match, id| game.part::<Destination>(id).get();
    assert_eq!(goal(&game, first), Some(Vec3::from((3, 0, 4))));
    assert_eq!(goal(&game, second), Some(Vec3::from((23, 0, 4))));
    let about = |game: &Match, id| game.try_part::<WanderAbout>(id).map(|about| about.place());
    assert_eq!(about(&game, second), Some(Vec3::from((20, 0, 0))));
    Spawn::of(dummy, (3, 0, 5))
        .team(Team::new(1))
        .place(&mut game);
    game.steps(10);
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((3, 0, 4)));
    assert_eq!(game.part::<Position>(second).get(), Vec3::from((23, 0, 4)));
    let target = game.part::<ActionProgress>(first).attack_target();
    assert_eq!(target, None);
    let (mut restored, _) = build();
    armed(&mut restored, still_target(100), None);
    Release::restore_into(&game, &mut restored);
    assert_eq!(about(&restored, first), Some(Vec3::ZERO));
    let keep = order_to(&[first], OrdersDirective::Evacuate);
    game.step_with(&[(PlayerSlot::new(0), &keep)]);
    assert_eq!(about(&game, first), Some(Vec3::ZERO));
    game.step_with(&[(PlayerSlot::new(0), &move_to(first, -20, 0))]);
    assert_eq!(about(&game, first), None);
    assert_eq!(goal(&game, first), Some(Vec3::from((-20, 0, 0))));
    assert_eq!(about(&game, second), Some(Vec3::from((20, 0, 0))));
}

/// With no `[wander]` the order drops for the mode as a whole; with it, a unit that does not walk
/// drops it alone.
#[test]
fn a_wander_is_dropped_in_a_mode_of_no_wander_and_by_a_unit_that_does_not_walk() {
    for (rule, expected) in [
        (false, OrderDropCause::NoRule),
        (true, OrderDropCause::NoWalker),
    ] {
        let mut game = orders_match();
        if rule {
            mode_wander(&mut game, 3, 4);
        }
        let still = armed(&mut game, still_target(100), None);
        let still = Spawn::of(still, (0, 0, 0))
            .owner(PlayerSlot::new(0))
            .place(&mut game);
        let wander = order_to(&[still], OrdersDirective::Wander);
        game.step_with(&[(PlayerSlot::new(0), &wander)]);
        let causes: Vec<_> = (dropped(&game).into_iter().map(|(_, cause)| cause)).collect();
        assert_eq!(causes, [expected]);
        assert_eq!(game.try_part::<WanderAbout>(still), None);
    }
}
