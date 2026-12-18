use super::*;

/// The types of a gunner of 30 damage within 8 m, 2 ticks after an attack's start every 5 ticks,
/// its hit flying at `speed` m/s, and of a target.
fn slow_types(game: &mut Match, speed: i64) -> [UnitType; 2] {
    let gunner = combatant(100, 8, 2, 5, 30).slow(Num::int(speed));
    load_types(game, [gunner, dummy()])
}

/// The gunner at the origin attacking the target 6 m along `x`.
fn slow_fight(game: &mut Match, speed: i64) -> [StableId; 2] {
    let [gunner, target] = slow_types(game, speed);
    let gunner = Spawn::of(gunner, (0, 0, 0)).place(game);
    let target = Spawn::of(target, (6, 0, 0)).team(Team::new(1)).place(game);
    Combat::attack(game, gunner, target);
    [gunner, target]
}

#[test]
fn a_slow_weapons_hit_lands_its_distance_over_its_speed_after_its_shot_wherever_it_stands() {
    // 60 m/s at 30 Hz, 2 m a tick: the shot in tick 2 lands ⌈6 ÷ 2⌉ = 3 ticks later, in tick 5,
    // on the target where it then stands, though it moved 4 m away.
    let mut game = fight_match();
    let [_, target] = slow_fight(&mut game, 60);
    game.run_until(5);
    assert_eq!(Stats::health(&game, target), 100);
    let entity = game.unit_entity(target);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((6, 0, 4)));
    game.step();
    assert_eq!(Stats::health(&game, target), 70);
    // Its next attack, from tick 5, shoots in tick 7, √(6² + 4²) ≈ 7.2 m away, 4 ticks: tick 11.
    game.run_until(11);
    assert_eq!(Stats::health(&game, target), 70);
    game.step();
    assert_eq!(Stats::health(&game, target), 40);

    // A target that a tag keeps from being a target after the shot still takes the hit on its way.
    let mut game = fight_match();
    let [_, target] = slow_fight(&mut game, 60);
    game.run_until(3);
    Units::set_blocks(&mut game, target, &[Block::Target]);
    game.run_until(6);
    assert_eq!(Stats::health(&game, target), 70);

    // 300 m/s, 10 m a tick: 6 m is less than a tick, and the hit lands in its shot's tick.
    let mut game = fight_match();
    let [_, target] = slow_fight(&mut game, 300);
    game.run_until(3);
    assert_eq!(Stats::health(&game, target), 70);
}

#[test]
fn a_held_hit_is_state_and_one_on_a_target_gone_by_then_lands_nothing() {
    // The shot in tick 2 is held until tick 5: a snapshot holds it, and the hit lands in the
    // restored match as in the first. A target gone by then takes nothing, and the hit goes.
    let mut game = fight_match();
    let [_, target] = slow_fight(&mut game, 60);
    game.run_until(3);
    let mut snapshot = Vec::new();
    game.snapshot(&mut snapshot);
    assert_eq!(Combat::held_hits(&game), 1);
    // A fresh match of the same types, emptied of the entities it starts with.
    let mut restored = fight_match();
    slow_types(&mut restored, 60);
    let held: Vec<_> = restored
        .resource::<EntityIndex>()
        .iter()
        .map(|(_, entity)| entity)
        .collect();
    for entity in held {
        restored.despawn(entity);
    }
    restored.restore(&snapshot).unwrap();
    restored.run_until(6);
    assert_eq!(Stats::health(&restored, target), 70);
    let entity = game.unit_entity(target);
    game.despawn(entity);
    game.run_until(6);
    assert_eq!(Combat::held_hits(&game), 0);

    // A target that dies before its hit lands loses the hit as it dies, in tick 3, so a respawn
    // gets none from before.
    let mut game = fight_match();
    let [_, target] = slow_fight(&mut game, 60);
    game.run_until(3);
    assert_eq!(Combat::held_hits(&game), 1);
    let entity = game.unit_entity(target);
    let mut life = game.get_mut::<Life>(entity).unwrap();
    let all = life.current();
    life.take(all);
    game.step();
    assert_eq!(Combat::held_hits(&game), 0);
}

#[test]
fn a_splash_of_no_projectile_goes_off_about_its_target_as_its_hit_lands() {
    // A gunner of 30 within 8 m, its splash 2 m wide at the enemies, at a target 6 m along `x`;
    // an enemy 1 m beside the target, an enemy 5 m beside it, and an ally 1 m beside it.
    let splashing = |speed: Option<i64>| {
        let splash = Splash::new(
            Num::int(2),
            Filter::of_release_relations(RelationSet::Enemies),
            true,
        )
        .unwrap();
        let gunner = combatant(100, 8, 2, 5, 30).splashing(splash);
        let gunner = match speed {
            Some(speed) => gunner.slow(Num::int(speed)),
            None => gunner,
        };
        let mut game = fight_match();
        let [gunner, target] = load_types(&mut game, [gunner, dummy()]);
        let gunner = Spawn::of(gunner, (0, 0, 0)).place(&mut game);
        let place = |game: &mut Match, (x, z), team| {
            Spawn::of(target, (x, 0, z))
                .team(Team::new(team))
                .place(game)
        };
        let units = [
            place(&mut game, (6, 0), 1),
            place(&mut game, (6, 1), 1),
            place(&mut game, (6, 5), 1),
            place(&mut game, (6, -1), 0),
        ];
        (game, gunner, units)
    };
    let healths = |game: &Match, units: [StableId; 4]| units.map(|id| Stats::health(game, id));
    // At once: the strike in tick 2 deals the target and the enemy beside it 30 each, the target
    // once, its hit dealing nothing of its own.
    let (mut game, gunner, units) = splashing(None);
    Combat::attack(&mut game, gunner, units[0]);
    game.run_until(2);
    assert_eq!(healths(&game, units), [100; 4]);
    game.step();
    assert_eq!(healths(&game, units), [70, 70, 100, 100]);
    // At the ground at the target's place, the same.
    let (mut game, gunner, units) = splashing(None);
    Combat::aim(&mut game, gunner, AttackAim::Ground(Vec3::from((6, 0, 0))));
    game.run_until(3);
    assert_eq!(healths(&game, units), [70, 70, 100, 100]);
    // At 60 m/s, the hit of tick 2 lands 3 ticks later, in tick 5, about where the target stood
    // as it struck, which has moved 10 m away by then, so it spares the target.
    let (mut game, gunner, units) = splashing(Some(60));
    Combat::attack(&mut game, gunner, units[0]);
    game.run_until(3);
    assert_eq!(Combat::held_hits(&game), 1);
    let entity = game.unit_entity(units[0]);
    *game.get_mut::<Position>(entity).unwrap() = Position::from(Vec3::from((6, 0, 10)));
    game.run_until(5);
    assert_eq!(healths(&game, units), [100; 4]);
    game.step();
    assert_eq!(healths(&game, units), [100, 70, 100, 100]);
    // Scattered, the strike in tick 2 draws on its own stream a miss of its radius times the
    // first draw (04-capabilities/combat.md, An attack may scatter): within the splash's 2 m, at
    // a radius of 2, it strikes the target as unscattered; at a radius of 40, a miss past 4 m,
    // beyond the splash and the target's body, it strikes the ground where it fell and spares the
    // target. A target alone, 6 m along `x`.
    // Where the target stands on a deck 5 m up, a strike that misses it by 2½ m falls on the
    // deck too, its edge 1½ m away, and with no deck on the ground under the target.
    let scattered = |radius: Num, stands: i32, decked: bool| {
        let splash = Splash::new(
            Num::int(2),
            Filter::of_release_relations(RelationSet::Enemies),
            true,
        )
        .unwrap();
        let gunner = combatant(100, 8, 2, 5, 30)
            .splashing(splash)
            .scattering(radius);
        let mut game = fight_match();
        let [gunner, target] = load_types(&mut game, [gunner, dummy()]);
        let round = BodyForm::new(BodyShape::circle(Num::ONE).unwrap(), Layer::FIRST);
        Units::give_type(&mut game, target, round);
        let gunner = Spawn::of(gunner, (0, 0, 0)).place(&mut game);
        let target = Spawn::of(target, (6, stands, 0))
            .team(Team::new(1))
            .place(&mut game);
        if decked {
            let [from, to] = [-10, 10].map(|x| [Num::int(x), Num::ZERO]);
            let deck = Deck::new(from, to, Num::int(20), [Num::int(5); 2]).unwrap();
            game.insert_resource(MatchDecks::of_map(&[deck]));
        }
        Combat::attack(&mut game, gunner, target);
        game.run_until(3);
        let mut draws = Rng::new(
            &SegmentSeed::ZERO,
            SCATTER_STREAM,
            gunner.get(),
            Tick::new(2),
        );
        (Stats::health(&game, target), radius * draws.fraction())
    };
    let (near, near_miss) = scattered(Num::int(2), 0, false);
    let (far, far_miss) = scattered(Num::int(40), 0, false);
    assert!(near_miss <= Num::int(2));
    assert!(
        far_miss > Num::int(4),
        "the seed's draw misses past the target"
    );
    assert_eq!([near, far], [70, 100]);
    let radius = Num::int(40).checked_mul_div(Num::int(5) / 2, far_miss, Rounding::NearestEven);
    let healths = [true, false].map(|decked| scattered(radius.unwrap(), 5, decked).0);
    assert_eq!(healths, [70, 100]);
}
