//! A type's responses (04-capabilities/combat.md, A type answers the damage it takes).

use super::*;

/// Queues `amount` of the kind of `kind` from `source` to `target`, for the source's allegiance,
/// which the pass deals in the tick the match runs next.
fn burn(game: &mut Match, source: StableId, target: StableId, amount: i64, kind: u8) {
    let damage = Damage {
        source: Some(source),
        target,
        amount: Num::int(amount),
        kind: DamageKind::new(kind),
        cause: DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: game.allegiance_of(source),
        },
        action: None,
        depth: 0,
        hit: None,
    };
    DamagePass::queue(game, PassEntry::Damage(damage));
}

#[test]
fn a_response_applies_its_modifiers_once_its_kinds_take_its_limit() {
    // `aflame` of 300 ms, 9 ticks at 30 a second, which a response of kind 1 applies once its
    // damage takes 20 of life; the limit is whole again past 2 s, 60 ticks, of no such damage.
    let mut game = fight_match();
    let data = ModifierData {
        duration_ms: Some(Number::Value(Scalar::Int(300))),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "aflame", &data, None);
    let aflame = Stats::modifier(&game, PackageIndex::MODE, "aflame").unwrap();
    let burned = ModifierData::default();
    Stats::load_modifier(&mut game, PackageIndex::MODE, "burned", &burned, None);
    let burned = Stats::modifier(&game, PackageIndex::MODE, "burned").unwrap();
    let response = |limit| Response {
        kinds: Box::new([DamageKind::new(1)]),
        limit: Num::int(limit),
        window: Ticks::new(60),
        modifiers: Box::new([aflame]),
        spent_by: Box::new([burned]),
    };
    let [flammable, kindling, dummy] = load_types(&mut game, [dummy(), dummy(), dummy()]);
    Units::give_type(&mut game, flammable, Responses::from([response(20)]));
    Units::give_type(&mut game, kindling, Responses::from([response(0)]));
    let target = Spawn::of(flammable, (0, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let tinder = Spawn::of(kindling, (2, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let ember = Spawn::of(kindling, (3, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    let [first, second] = [4, 5].map(|x| {
        Spawn::of(dummy, (x, 0, 0))
            .team(Team::new(3))
            .place(&mut game)
    });
    let arsonist = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(2))
        .place(&mut game);
    let sources = |game: &Match, unit| {
        let modifiers = game.try_part::<Modifiers>(unit);
        let held = modifiers.into_iter().flat_map(Modifiers::iter);
        let held = held.filter(|carried| carried.instance.id == aflame);
        held.map(|carried| carried.instance.source)
            .collect::<Vec<_>>()
    };
    let sides = |game: &Match, unit| {
        let modifiers = game.try_part::<Modifiers>(unit);
        let held = modifiers.into_iter().flat_map(Modifiers::iter);
        let held = held.filter(|carried| carried.instance.id == aflame);
        held.map(|carried| carried.instance.side)
            .collect::<Vec<_>>()
    };
    // In tick 0, 10 of kind 1 leaves 10 of the limit, and 4 of kind 0 takes none; a limit of 0
    // answers its first damage.
    burn(&mut game, first, target, 10, 1);
    burn(&mut game, first, target, 4, 0);
    burn(&mut game, first, tinder, 1, 1);
    game.run_until(1);
    assert_eq!(sources(&game, target), []);
    assert_eq!(sources(&game, tinder), [Some(first)]);
    let team_3 = game.allegiance_of(first).unwrap();
    assert_eq!(team_3.team, Team::new(3));
    assert_eq!(sides(&game, tinder), [Some(team_3)]);
    // In tick 1, 10 more takes it to 0: `aflame` from the first source; the second's 10 in the
    // same tick finds it held, and applies no second instance.
    burn(&mut game, first, target, 10, 1);
    burn(&mut game, second, target, 10, 1);
    game.run_until(2);
    assert_eq!(sources(&game, target), [Some(first)]);
    // Held, in tick 5, a damage takes nothing from the limit and renews its window; `aflame`,
    // applied in tick 1, holds 9 ticks after it and ends in tick 11.
    game.run_until(5);
    burn(&mut game, first, target, 10, 1);
    game.run_until(11);
    assert_eq!(sources(&game, target), [Some(first)]);
    game.run_until(12);
    assert_eq!(sources(&game, target), []);
    // In tick 12, 7 ticks past the last, within the window, the limit is still spent: 1 more
    // applies it again, as Zero Hour ignites at once an object whose limit is spent.
    burn(&mut game, second, target, 1, 1);
    game.run_until(13);
    assert_eq!(sources(&game, target), [Some(second)]);
    // In tick 72, 60 ticks past the last, no more than the window, the limit is still spent: 10
    // applies it again. In tick 133, 61 past, it is whole again: 10 leaves 10, and 10 more in
    // tick 134 applies it.
    game.run_until(72);
    burn(&mut game, first, target, 10, 1);
    game.run_until(73);
    assert_eq!(sources(&game, target), [Some(first)]);
    game.run_until(133);
    burn(&mut game, first, target, 10, 1);
    game.run_until(134);
    assert_eq!(sources(&game, target), []);
    burn(&mut game, first, target, 10, 1);
    game.run_until(135);
    assert_eq!(sources(&game, target), [Some(first)]);
    assert_eq!(
        Stats::health(&game, target),
        100 - 10 - 4 - 10 - 10 - 10 - 1 - 10 - 10 - 10
    );
    // Burned, the kindling of a limit of 0 answers no damage again: in tick 135, past its
    // burning's end in tick 10, a damage of kind 1 applies nothing (04-capabilities/combat.md, A
    // response may be spent for good).
    assert_eq!(sources(&game, tinder), []);
    Stats::apply(&mut game, tinder, burned, None);
    burn(&mut game, first, tinder, 1, 1);
    game.run_until(136);
    assert_eq!(sources(&game, tinder), []);
    // A damage of team 2's arsonist, gone by tick 136 as it lands, applies `aflame` to the ember
    // from the arsonist, for team 2, which its carrier casts for (04-capabilities/stats.md, A
    // gone source's side acts through the carrier).
    let team_2 = game.allegiance_of(arsonist).unwrap();
    assert_eq!(team_2.team, Team::new(2));
    burn(&mut game, arsonist, ember, 1, 1);
    let entity = game.unit_entity(arsonist);
    game.despawn(entity);
    game.run_until(137);
    assert_eq!(sources(&game, ember), [Some(arsonist)]);
    assert_eq!(sides(&game, ember), [Some(team_2)]);
}
