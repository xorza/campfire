//! A player's orders in `orders`: which are taken, which are dropped, and what each starts.

use super::*;

/// The heroes of `TwoHeroes`, placed into `game`, the first with its weapon in slot 0 and a train
/// in slot 1.
fn trainer(game: &mut Match) -> TwoHeroes {
    let heroes = TwoHeroes::place(game);
    let train = Production::add_train(game, UnitType::new(0), Ticks::ZERO, None);
    let entity = game.unit_entity(heroes.first);
    let mut unit = game.entity_mut(entity);
    let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
    held.grant(SlotKind::new(0), &[train], Some(Rank::FIRST));
    heroes
}

#[test]
fn a_slot_order_of_an_action_whose_when_its_unit_fails_is_refused() {
    // The train in slot 1 needs an avatar, and the hero, of a type of no tags, is none.
    let mut game = orders_match();
    let TwoHeroes { first: hero, .. } = trainer(&mut game);
    let train = game
        .part::<ActionSlots>(hero)
        .slot(1)
        .unwrap()
        .action
        .unwrap();
    let unmet = Filter::of_match(&game, "all:avatar");
    ActionBook::amend(&mut game, |_, book| book.set_when(train, Some(unmet)));
    game.step_orders(
        PlayerSlot::new(0),
        &[Order::one(
            hero,
            OrdersDirective::Slot {
                slot: 1,
                target: ActionTarget::None,
            },
        )],
    );
    let progress = game.part::<ActionProgress>(hero);
    assert_eq!(progress.in_progress(), None);
    assert_eq!(dropped(&game), [(Some(hero), OrderDropCause::Unusable)]);
}

#[test]
fn a_slot_order_starts_a_cast_or_a_train_and_no_other_kind() {
    let mut game = orders_match();
    let TwoHeroes {
        first: hero,
        second: other,
    } = trainer(&mut game);
    let ordered = |game: &Match| game.part::<ActionProgress>(hero).in_progress();
    let slot = |slot| {
        Order::payload(&[Order::one(
            hero,
            OrdersDirective::Slot {
                slot,
                target: ActionTarget::None,
            },
        )])
    };
    // The weapon's slot, a slot it does not have and a train it has not learned, in slot 2,
    // order nothing; the train's orders a train, which no capability here starts.
    let train = game
        .part::<ActionSlots>(hero)
        .slot(1)
        .unwrap()
        .action
        .unwrap();
    let entity = game.unit_entity(hero);
    let mut unit = game.entity_mut(entity);
    let mut held = unit.get_components_mut::<SlotsMut>().unwrap();
    held.grant(SlotKind::new(0), &[train], None);
    let train_order = InProgress::Order {
        aim: SlotAim {
            slot: 1,
            target: ActionTarget::None,
        },
        phase: OrderPhase::Ordered,
    };
    for (at, order) in [(0, None), (7, None), (2, None), (1, Some(train_order))] {
        game.step_with(&[(PlayerSlot::new(0), &slot(at))]);
        assert_eq!(ordered(&game), order, "slot {at}");
        let kind = [(Some(hero), OrderDropCause::SlotKind)];
        assert_eq!(
            dropped(&game),
            if order.is_some() { &[][..] } else { &kind },
            "slot {at}"
        );
    }

    // With a vision grid, the train at a unit: at the other hero while no team sees it, nothing
    // changes; at the hero itself, of its own team with no `SeenBy`, and at the other once team 0
    // sees it, the order takes its target.
    Vision::fog_grid(&mut game, 1);
    game.insert_parts(other, SeenBy::new(TeamSet::NONE));
    let at_unit = |unit| {
        Order::payload(&[Order::one(
            hero,
            OrdersDirective::Slot {
                slot: 1,
                target: ActionTarget::Unit(unit),
            },
        )])
    };
    let aimed = |unit| InProgress::Order {
        aim: SlotAim {
            slot: 1,
            target: ActionTarget::Unit(unit),
        },
        phase: OrderPhase::Ordered,
    };
    game.step_with(&[(PlayerSlot::new(0), &at_unit(other))]);
    assert_eq!(ordered(&game), Some(train_order));
    assert_eq!(dropped(&game), [(Some(hero), OrderDropCause::Hidden)]);
    // The same order from the mode's scripts takes its target (04-capabilities/control.md, A mode's
    // order sees what the server holds); a player's train order then puts the hero back.
    let mut body = Vec::new();
    let directive: OrdersDirective = OrdersDirective::Slot {
        slot: 1,
        target: ActionTarget::Unit(other),
    };
    Binary::encode_into(&directive, &mut body);
    (game.resource_mut::<ScriptedCommands>())
        .push(PlayerSlot::new(0), Capability::Orders, &[hero], &body)
        .unwrap();
    game.step_with(&[]);
    assert_eq!(ordered(&game), Some(aimed(other)));
    assert_eq!(dropped(&game), []);
    game.step_with(&[(PlayerSlot::new(0), &slot(1))]);
    assert_eq!(ordered(&game), Some(train_order));
    // A player's entity of the hero's team holds a team and no `SeenBy`, and is no unit: an order
    // at it changes nothing either.
    let own = PlayerSlot::new(0);
    Players::spawn(&mut game, 1, 0);
    game.step_with(&[(PlayerSlot::new(0), &at_unit(StableId::of_player(own)))]);
    assert_eq!(ordered(&game), Some(train_order));
    game.step_with(&[(PlayerSlot::new(0), &at_unit(hero))]);
    assert_eq!(ordered(&game), Some(aimed(hero)));
    game.insert_parts(other, SeenBy::new(TeamSet::of(Team::new(0))));
    game.step_with(&[(PlayerSlot::new(0), &at_unit(other))]);
    assert_eq!(ordered(&game), Some(aimed(other)));

    // A predicting client holds only what its team sees, and takes each unit it holds as seen:
    // the train at the other hero, which no team's vision sees and which the client holds as the
    // server sent it, takes its target, where the server above dropped it.
    let mut client = Match::builder(&ORDERS).role(Role::Client).build();
    Combat::load_weapon_stats(&mut client);
    let TwoHeroes { second: held, .. } = trainer(&mut client);
    assert_eq!(held, other);
    Vision::fog_grid(&mut client, 1);
    client.insert_parts(held, (SeenBy::new(TeamSet::NONE), Unpredicted));
    client.step_with(&[(PlayerSlot::new(0), &at_unit(held))]);
    assert_eq!(ordered(&client), Some(aimed(held)));
}

#[test]
fn only_its_players_orders_in_the_orders_capability_move_a_unit() {
    let mut game = orders_match();
    let TwoHeroes { first, second } = TwoHeroes::place(&mut game);
    game.step_with(&[
        (PlayerSlot::new(0), &move_to(first, 0, 5)),
        (PlayerSlot::new(0), &move_to(first, 0, -5)),
    ]);
    // The last order in a tick wins.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((0, 0, -1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::from((0, 0, -5)))
    );

    // Past the world's bound, which bounds a match without a map: it clamps to the edge.
    let beyond = Order::payload(&[Order::one(
        first,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Vec3::BOUND + Num::EPSILON,
                z: -Num::int(1),
            },
        },
    )]);
    let edge = Order::payload(&[Order::one(
        second,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Vec3::BOUND,
                z: Num::ZERO,
            },
        },
    )]);
    let not_an_order = Command::encode(&[Command {
        to: Addressee::Capability(Capability::Orders),
        body: b"not an order",
    }]);
    // A valid order, sent to a capability the mode did not declare.
    let order = Order::one(
        first,
        OrdersDirective::Move {
            to: GroundPoint {
                x: Num::int(9),
                z: Num::int(9),
            },
        },
    )
    .encode();
    let undeclared = Command::encode(&[Command {
        to: Addressee::Capability(Capability::Items),
        body: &order,
    }]);
    let unread = game.step_with_unread(&[
        (PlayerSlot::new(0), &beyond),
        (PlayerSlot::new(0), &not_an_order),
        (PlayerSlot::new(0), &undeclared),
        (PlayerSlot::new(0), &order),
        (PlayerSlot::new(0), &move_to(second, 9, 9)),
        (PlayerSlot::new(2), &move_to(first, 9, 9)),
        (PlayerSlot::new(1), &edge),
    ]);
    // Nothing reads three of player 0's: the order's body sent as a payload, which is no list of
    // commands, first, then, in their order, the body the orders do not decode and the order to
    // items, which the match does not install (02-engine-core.md, A command nothing reads is
    // counted).
    let unread_of = |cause| UnreadCommand {
        player_slot: PlayerSlot::new(0),
        cause,
    };
    assert_eq!(
        unread,
        [
            unread_of(UnreadCause::Flawed),
            unread_of(UnreadCause::Undecodable(Addressee::Capability(
                Capability::Orders
            ))),
            unread_of(UnreadCause::Unaddressed(Addressee::Capability(
                Capability::Items
            ))),
        ]
    );
    // Only the order past the bound reaches the first hero, which walks 1 m along z = −1 towards
    // the edge; the second takes only its own player's.
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((1, 0, -1)));
    assert_eq!(
        game.part::<Destination>(first).get(),
        Some(Vec3::new(Vec3::BOUND, Num::ZERO, -Num::int(1)))
    );
    assert_eq!(
        game.part::<Destination>(second).get(),
        Some(Vec3::new(Vec3::BOUND, Num::int(2), Num::ZERO))
    );

    // Player 0 out of play: its order applies while it sees what its team sees, the default, and
    // none does once it sees what a spectator sees; player 1's applies either way.
    assert_eq!(
        game.resource::<MatchFacts>().visibility.out(),
        OutView::Team
    );
    Players::spawn(&mut game, 2, 0);
    let out = game.player_entity(PlayerSlot::new(0)).unwrap();
    game.entity_mut(out).insert(OutOfPlay);
    let destination = |game: &Match, unit| game.part::<Destination>(unit).get();
    for (view, x) in [(OutView::Team, 3_i16), (OutView::Spectators, 6)] {
        game.resource_mut::<MatchFacts>()
            .visibility
            .set(SettingValue::Out(view))
            .unwrap();
        let before = destination(&game, first);
        game.step_with(&[
            (PlayerSlot::new(0), &move_to(first, x.into(), 3)),
            (PlayerSlot::new(1), &move_to(second, x.into(), 3)),
        ]);
        let ordered = Some(Vec3::from((x, 0, 3)));
        let first_to = if view == OutView::Team {
            ordered
        } else {
            before
        };
        assert_eq!(destination(&game, first), first_to, "{view:?}");
        assert_eq!(
            destination(&game, second),
            Some(Vec3::from((x, 2, 3))),
            "{view:?}"
        );
    }
}

#[test]
fn an_attack_chases_winds_up_and_strikes_each_period() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let dummy = armed(&mut game, still_target(100), None);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let dummy = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // Ticks 0 to 3 walk 4 m, to 2 m from the dummy. Tick 4 starts an attack: it strikes in tick
    // 6, and the next may start in tick 4 + 5 = 9.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    game.run_until(4);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((4, 0, 0)));
    assert_eq!(Orders::strikes_at(&game, fighter), None);
    game.run_until(6);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(6)));
    assert_eq!(Stats::health(&game, dummy), 100);
    game.run_until(7);
    assert_eq!(Stats::health(&game, dummy), 70);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(9));
    assert_eq!(game.part::<Destination>(fighter).get(), None);

    // Strikes in ticks 11, 16 and 21 take 70 to 40, 10 and 0: the dummy dies in tick 21.
    game.run_until(21);
    assert_eq!(Stats::health(&game, dummy), 10);
    game.run_until(22);
    assert!(game.try_part::<Dead>(dummy).is_some());
    // The next tick finds the target dead, drops it, and stays.
    game.run_until(23);
    assert_eq!(
        game.part::<ActionProgress>(fighter)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((4, 0, 0)));
}

#[test]
fn a_move_cancels_a_windup_but_not_a_back_swing() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let dummy = armed(&mut game, still_target(100), None);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let dummy = Spawn::of(dummy, (2, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // An attack starts in tick 0, in range; a move in tick 1 cancels it before its strike in
    // tick 2, and leaves the fighter ready: the attack ordered in tick 2 starts at once.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(2)));
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, 0, 0))]);
    assert_eq!(
        game.part::<ActionProgress>(fighter)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    assert_eq!(Orders::strikes_at(&game, fighter), None);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(0));
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(Stats::health(&game, dummy), 100);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(4)));
    game.run_until(5);
    assert_eq!(Stats::health(&game, dummy), 70);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(7));

    // A move in tick 5, after the strike, costs nothing: back to the dummy in tick 6, 2 m
    // away, the next attack starts in tick 7, when ready, and strikes in tick 9.
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, -1, 0))]);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((-1, 0, 0)));
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, dummy))]);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((0, 0, 0)));
    game.run_until(9);
    assert_eq!(Orders::strikes_at(&game, fighter), Some(Tick::new(9)));
    assert_eq!(Stats::health(&game, dummy), 70);
    game.run_until(10);
    assert_eq!(Stats::health(&game, dummy), 40);
}

#[test]
fn attack_orders_need_a_living_enemy() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let [weak, strong] = [30, 100].map(|health| armed(&mut game, still_target(health), None));
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let ally = Spawn::of(hero, (1, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(1))
        .place(&mut game);
    let gone = Spawn::of(weak, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let enemy = Spawn::of(strong, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);

    // The fighter kills `gone` in tick 9: it reaches 7 m in tick 6, 2 m from it, starts an
    // attack in tick 7 and strikes 2 ticks later.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, gone))]);
    game.run_until(9);
    assert_eq!(Stats::health(&game, gone), 30);
    game.run_until(10);
    assert!(game.try_part::<Dead>(gone).is_some());

    for (order, cause) in [
        (attack(fighter, ally), OrderDropCause::NoWeapon),
        (attack(fighter, fighter), OrderDropCause::Itself),
        (attack(fighter, gone), OrderDropCause::NoWeapon),
    ] {
        game.step_with(&[(PlayerSlot::new(0), &order)]);
        assert_eq!(
            game.part::<ActionProgress>(fighter)
                .attack_target()
                .and_then(AttackAim::unit),
            None,
            "{order:?}"
        );
        assert_eq!(dropped(&game), [(Some(fighter), cause)], "{order:?}");
    }

    // With a vision grid, an attack aims only at a unit the fighter's team sees as the order
    // applies. The enemy has no `SeenBy`, as a unit spawned after the last Vision stage, so its
    // own team alone sees it; then team 1 alone sees it; then team 0 does too.
    Vision::fog_grid(&mut game, 2);
    let enemies = TeamSet::of(Team::new(1));
    for seers in [None, Some(enemies), Some(enemies.with(Team::new(0)))] {
        if let Some(seers) = seers {
            game.insert_parts(enemy, SeenBy::new(seers));
        }
        game.step_with(&[(PlayerSlot::new(0), &attack(fighter, enemy))]);
        let expected = seers.is_some_and(|seers| seers.contains(Team::new(0)));
        assert_eq!(
            game.part::<ActionProgress>(fighter)
                .attack_target()
                .and_then(AttackAim::unit),
            expected.then_some(enemy),
            "{seers:?}"
        );
        let hidden = [(Some(fighter), OrderDropCause::Hidden)];
        assert_eq!(
            dropped(&game),
            if expected { &[][..] } else { &hidden },
            "{seers:?}"
        );
    }

    // An attack of the fighter and an unarmed hero of its player: the fighter takes it, so the
    // unarmed hero's drop leaves the order taken.
    let unarmed = Spawn::of(strong, (0, 0, 2))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_with(&[(
        PlayerSlot::new(0),
        &order_to(
            &[fighter, unarmed],
            OrdersDirective::Attack { target: enemy },
        ),
    )]);
    assert_eq!(
        game.part::<ActionProgress>(fighter)
            .attack_target()
            .and_then(AttackAim::unit),
        Some(enemy)
    );
    let drops: Vec<_> = game
        .resource::<DroppedOrders<OrderDropCause>>()
        .iter()
        .copied()
        .collect();
    assert_eq!(
        drops,
        [DroppedOrder {
            player_slot: PlayerSlot::new(0),
            number: 0,
            unit: Some(unarmed),
            cause: OrderDropCause::NoWeapon,
            untaken: false,
        }]
    );
    assert_eq!(
        game.resource::<DroppedOrders<OrderDropCause>>()
            .untaken()
            .count(),
        0
    );

    // A move of both: the fighter walks, and the unarmed hero, of a type with no step, drops it
    // as no walker, which leaves the order taken; its own move no one takes.
    let to = GroundPoint {
        x: Num::int(-5),
        z: Num::ZERO,
    };
    let walk = order_to(&[fighter, unarmed], OrdersDirective::Move { to });
    game.step_with(&[(PlayerSlot::new(0), &walk)]);
    let destination = game.part::<Destination>(fighter).get();
    assert_eq!(destination, Some(Vec3::from((-5, 0, 0))));
    let dropped_orders = game.resource::<DroppedOrders<OrderDropCause>>();
    let drops: Vec<_> = dropped_orders.iter().copied().collect();
    assert_eq!(
        drops,
        [DroppedOrder {
            player_slot: PlayerSlot::new(0),
            number: 0,
            unit: Some(unarmed),
            cause: OrderDropCause::NoWalker,
            untaken: false,
        }]
    );
    game.step_with(&[(PlayerSlot::new(0), &move_to(unarmed, 5, 5))]);
    assert_eq!(dropped(&game), [(Some(unarmed), OrderDropCause::NoWalker)]);

    // A dead hero takes no order, and no one can order an attack on it. The fighter, 1 m away,
    // starts in tick 0 and kills it in tick 2.
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let weak = armed(
        &mut game,
        combatant(10, 0, 0, 1, 0).on_death(OnDeath::Stay),
        Some(meter()),
    );
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let doomed = Spawn::of(weak, (1, 0, 0))
        .team(Team::new(1))
        .owner(PlayerSlot::new(1))
        .place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, doomed))]);
    game.run_until(3);
    assert!(game.try_part::<Dead>(doomed).is_some());
    game.step_with(&[
        (PlayerSlot::new(1), &move_to(doomed, 5, 5)),
        (PlayerSlot::new(0), &attack(fighter, doomed)),
    ]);
    assert_eq!(game.part::<Position>(doomed).get(), Vec3::from((1, 0, 0)));
    assert_eq!(
        game.part::<ActionProgress>(fighter)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    // The dead hero's move has no unit to carry it; the attack on it, no weapon to.
    assert_eq!(
        dropped(&game),
        [
            (None, OrderDropCause::NoUnit),
            (Some(fighter), OrderDropCause::NoWeapon)
        ]
    );
    let orders: Vec<_> = game
        .resource::<DroppedOrders<OrderDropCause>>()
        .untaken()
        .map(|drop| (drop.player_slot, drop.number))
        .collect();
    assert_eq!(orders, [(PlayerSlot::new(1), 0), (PlayerSlot::new(0), 0)]);
}

#[test]
fn a_forced_attack_takes_any_unit_but_its_own_and_the_ground() {
    let mut game = orders_match();
    let hero = armed(&mut game, fighter_stats(), Some(meter()));
    let dummy = armed(&mut game, still_target(100), None);
    let air_gunner = armed(
        &mut game,
        fighter_stats().targeting(&["enemies:air_target"]),
        Some(meter()),
    );
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let ally = Spawn::of(hero, (1, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(1))
        .place(&mut game);
    let force = |target| order_to(&[fighter, ally], OrdersDirective::ForceAttack { target });
    let aim = |game: &Match, id| game.part::<ActionProgress>(id).attack_target();

    // Ticks 0 and 1: an attack on the ally is refused, as it is no enemy, and a forced one on
    // itself; the ally, ordered to force the attack on itself too, is refused alike.
    game.step_with(&[(PlayerSlot::new(0), &attack(fighter, ally))]);
    assert_eq!(dropped(&game), [(Some(fighter), OrderDropCause::NoWeapon)]);
    game.step_with(&[(
        PlayerSlot::new(0),
        &order_to(&[fighter], OrdersDirective::ForceAttack { target: fighter }),
    )]);
    assert_eq!(dropped(&game), [(Some(fighter), OrderDropCause::Itself)]);
    assert_eq!(aim(&game, fighter), None);

    // Tick 2: the forced attack takes the ally, 1 m away within the weapon's 2 m, its own player's
    // ally refusing it as itself; it strikes in ticks 4, 9, 14 and 19, 30 each, and the fourth
    // kills it.
    game.step_with(&[(PlayerSlot::new(0), &force(ally))]);
    assert_eq!(aim(&game, fighter), Some(AttackAim::Forced(ally)));
    game.run_until(5);
    assert_eq!(Stats::health(&game, ally), 70);
    game.run_until(19);
    assert_eq!(Stats::health(&game, ally), 10);
    game.run_until(20);
    assert!(game.try_part::<Dead>(ally).is_some());

    // An attack at the ground 6 m east, where an enemy stands: the fighter walks 4 m in ticks 20
    // to 23, to 2 m from the point, starts in tick 24 and goes off in tick 26, its weapon of no
    // projectile striking no unit; it is ready 5 ticks from its start, and the aim holds.
    let enemy = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let ground = OrdersDirective::AttackGround {
        at: GroundPoint {
            x: Num::int(6),
            z: Num::ZERO,
        },
    };
    game.step_with(&[(PlayerSlot::new(0), &order_to(&[fighter], ground))]);
    let point = AttackAim::Ground(Vec3::from((6, 0, 0)));
    assert_eq!(aim(&game, fighter), Some(point));
    game.run_until(24);
    assert_eq!(game.part::<Position>(fighter).get(), Vec3::from((4, 0, 0)));
    game.run_until(27);
    assert_eq!(Orders::ready_at(&game, fighter), Tick::new(29));
    assert_eq!(Stats::health(&game, enemy), 100);
    assert_eq!(aim(&game, fighter), Some(point));

    // A weapon of air targets alone takes no ground.
    let gunner = Spawn::of(air_gunner, (0, 0, 4))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &order_to(&[gunner], ground))]);
    assert_eq!(dropped(&game), [(Some(gunner), OrderDropCause::NoWeapon)]);
}

/// The orders the last tick dropped, each a single unit's whole order: each one's unit and its
/// cause.
#[test]
fn every_orders_type_is_state_and_restores() {
    let load = |game: &mut Match| {
        let hero = armed(game, fighter_stats(), Some(meter()));
        let still = armed(game, fighter_stats(), None);
        (hero, still)
    };
    let mut game = orders_match();
    let (hero, still) = load(&mut game);
    let fighter = Spawn::of(hero, (0, 0, 0))
        .team(Team::new(0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let still = Spawn::of(still, (9, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step_with(&[(PlayerSlot::new(0), &move_to(fighter, 0, 3))]);
    let waypoint = OrdersDirective::Waypoint {
        to: GroundPoint {
            x: Num::int(2),
            z: Num::int(3),
        },
    };
    game.step_with(&[(
        PlayerSlot::new(0),
        &Order::payload(&[Order::one(fighter, waypoint)]),
    )]);
    game.insert_parts(still, Resetting);

    // A restore loads the match's books first: the same types and weapons, in the same order.
    let mut restored = orders_match();
    load(&mut restored);
    Release::restore_into(&game, &mut restored);
    assert_eq!(
        restored.part::<Destination>(fighter).get(),
        Some(Vec3::from((0, 0, 3)))
    );
    assert_eq!(
        restored.part::<Waypoints>(fighter).path(),
        Some([Vec3::from((2, 0, 3))].as_slice())
    );
    assert!(restored.try_part::<Resetting>(still).is_some());
}

#[test]
fn a_stop_ends_what_is_under_way_and_stands_the_unit_off_its_path() {
    // A walker on its path, with an attack target and an attack in its windup, stops: it drops
    // the target, the attack and the destination, and leaves the path; the stop of another
    // player's unit does nothing.
    let waypoints = [Vec3::from((0, 0, 0)), Vec3::from((8, 0, 0))];
    let mut game = orders_match_with_paths(Paths::new([("mid", &waypoints[..])]));
    let walker_type = armed(&mut game, fighter_stats(), Some(meter()));
    let target = armed(&mut game, still_target(1000), None);
    let parts = (
        OnPath::new(PathId::new(0)),
        PathWalker::start(PathEnd::Start, lone()),
        Owner::new(PlayerSlot::new(0)),
    );
    let walker = Spawn::of(walker_type, (0, 0, 0))
        .parts(parts)
        .place(&mut game);
    let target = Spawn::of(target, (1, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    ProgressDues::change_unit(&mut game, walker, |progress, dues| {
        progress.set_attack_target(Some(AttackTarget::ordered(AttackAim::Enemy(target))), dues);
    });
    game.step_with(&[]);
    assert!(Orders::strikes_at(&game, walker).is_some());
    let stop = order_to(&[walker], OrdersDirective::Stop);
    game.step_with(&[(PlayerSlot::new(1), &stop)]);
    assert!(Orders::strikes_at(&game, walker).is_some());
    game.step_with(&[(PlayerSlot::new(0), &stop)]);
    assert_eq!(
        game.part::<ActionProgress>(walker)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    assert_eq!(game.part::<ActionProgress>(walker).in_progress(), None);
    assert_eq!(game.part::<Destination>(walker).get(), None);
    assert!(game.try_part::<PathWalker>(walker).unwrap().is_left());
    let place = game.part::<Position>(walker).get();
    game.step_with(&[]);
    assert_eq!(game.part::<Position>(walker).get(), place);
    assert_eq!(
        game.part::<ActionProgress>(walker)
            .attack_target()
            .and_then(AttackAim::unit),
        None
    );
    // A second stop finds no destination to drop, and leaves it untouched, as a write would
    // replicate an avatar's.
    let entity = game.unit_entity(walker);
    let changed = |game: &Match| {
        let unit = game.entity(entity);
        unit.get_ref::<Destination>().unwrap().last_changed()
    };
    let before = changed(&game);
    game.step_with(&[(PlayerSlot::new(0), &stop)]);
    assert_eq!(changed(&game), before);
}

#[test]
fn an_order_at_a_point_over_a_deck_aims_on_the_deck() {
    // A deck from (5, 0) to (9, 0), 2 m wide, rising from 1 to 3 m: at (6, 0) 1 + 2 × ¼ = 1.5 m
    // high. An attack on the ground and a slot's point there aim at its surface, and at (6, 3),
    // beside it, at the ground, from a hero at any height and whatever height the order names
    // (04-capabilities/combat.md, A shot meets the deck over its point).
    let mut game = orders_match();
    let TwoHeroes { first: hero, .. } = trainer(&mut game);
    let [from, to] = [5, 9].map(|x| [Num::int(x), Num::ZERO]);
    let deck = Deck::new(from, to, Num::int(2), [Num::ONE, Num::int(3)]).unwrap();
    game.insert_resource(MatchDecks::of_map(&[deck]));
    let entity = game.unit_entity(hero);
    for (unit_y, z, y) in [
        (0, 0, Num::int(3) / 2),
        (4, 0, Num::int(3) / 2),
        (0, 3, Num::ZERO),
        (4, 3, Num::ZERO),
    ] {
        game.entity_mut(entity)
            .insert(Position::from(Vec3::from((0, unit_y, 0))));
        let [x, z] = [6, z].map(Num::int);
        let ground = OrdersDirective::AttackGround {
            at: GroundPoint { x, z },
        };
        game.step_with(&[(PlayerSlot::new(0), &order_to(&[hero], ground))]);
        let point = Vec3::new(x, y, z);
        let aim = game.part::<ActionProgress>(hero).attack_target();
        assert_eq!(aim, Some(AttackAim::Ground(point)));
        let slot = OrdersDirective::Slot {
            slot: 1,
            target: ActionTarget::Point(Vec3::new(x, Num::int(9), z)),
        };
        game.step_with(&[(PlayerSlot::new(0), &order_to(&[hero], slot))]);
        let ordered = InProgress::Order {
            aim: SlotAim {
                slot: 1,
                target: ActionTarget::Point(point),
            },
            phase: OrderPhase::Ordered,
        };
        let progress = game.part::<ActionProgress>(hero).in_progress();
        assert_eq!(progress, Some(ordered));
    }
}
