//! A call for help and its answer (04-capabilities/combat.md, An attack may ask for help).

use std::num::NonZeroU8;

use campfire_abilities::{Abilities, CastData};
use campfire_actions::{
    ActionBook, ActionData, ActionKeys, ActionTarget, EffectData, EffectTo, RangeField,
    TargetSource, Targeting,
};
use campfire_math::Distance;
use campfire_values::Ranked;

use super::*;

/// What an assistant's attack target came of, and the modifiers it holds from itself.
type Answer = (Option<TargetSource>, Vec<ModifierId>);

/// The modifiers `id` holds from itself.
fn held(game: &Match, id: StableId) -> Vec<ModifierId> {
    let held = Stats::carried_modifiers(game, id).into_iter();
    held.filter(|&(_, source)| source == Some(id))
        .map(|(modifier, _)| modifier)
        .collect()
}

#[test]
fn a_shot_calls_its_free_allies_of_its_type_within_range_each_for_its_shots_under_its_lock() {
    // A battery's gun, 1 damage each 10 ticks within 20 m, calls for help within 6 m and fires
    // while its unit is not `locked`; its assist weapon, 1 damage each 4 ticks within 20 m, fires
    // while it is. Its type answers for 2 shots under `assisting`, of the tag `locked`.
    let mut game = fight_match();
    let data = ModifierData {
        tags: vec![DeclaredName::new("locked").unwrap()],
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "assisting", &data, None);
    let assisting = Stats::modifier(&game, PackageIndex::MODE, "assisting").unwrap();
    let [dummy] = load_types(&mut game, [dummy()]);
    let enemies = Filter::of_match_relations(&game, RelationSet::Enemies);
    let weapon = |game: &mut Match, period, assist: Option<i64>, when: &str| {
        let when = Filter::of_match(game, when);
        let weapon = TestWeapon {
            rate: Rate::Period {
                ticks: PerRank::of([Ticks::new(period)]),
                most: None,
                bonus: None,
            },
            damage: WeaponDamage::amount([Num::ONE]),
            assist: assist.map(|meters| Distance::new(Num::int(meters)).unwrap()),
            ..TestWeapon::new(enemies, ActionRange::meters(Num::int(20)), Ticks::ZERO)
        };
        let id = Combat::add_weapon(game, weapon);
        ActionBook::amend(game, |_, book| book.set_when(id, Some(when)));
        id
    };
    let gun = weapon(&mut game, 10, Some(6), "all:!locked");
    let answer = weapon(&mut game, 4, None, "all:locked");
    let slots = || {
        ActionSlots::new([
            (gun, SlotKind::new(0), Rank::new(1)),
            (answer, SlotKind::new(0), Rank::new(1)),
        ])
    };
    let assists = Assists {
        shots: NonZeroU8::new(2).unwrap(),
        modifier: Some(assisting),
    };
    let [battery, other] = [(); 2].map(|()| {
        let unit_type = wielder(&mut game, slots(), &[Num::ZERO; 2]);
        Units::give_type(&mut game, unit_type, assists);
        unit_type
    });
    // The caller stands at x = 0. Of its player and type, one stands 4 m off and one 7 m off;
    // one of its type but another player's stands 2 m off, and one of its player but another type
    // 3 m off. The dummy is 10 m ahead.
    let [one, two] = [1, 2].map(PlayerSlot::new);
    let [caller, near, far, foreign, unlike] = [
        (battery, 0, one),
        (battery, 4, one),
        (battery, 7, one),
        (battery, 2, two),
        (other, 3, one),
    ]
    .map(|(unit_type, x, owner)| {
        Spawn::of(unit_type, (x, 0, 0))
            .owner(owner)
            .place(&mut game)
    });
    let dummy = Spawn::of(dummy, (0, 0, 10))
        .team(Team::new(1))
        .place(&mut game);
    Combat::attack(&mut game, caller, dummy);

    // The caller's shots of ticks 0 and 10 call the near battery, free each time, which answers
    // the tick after each, then 4 ticks on, holding `assisting` from the call to its second shot.
    // Ordered in tick 12, it lets go of its lock and fires its gun at once, and again in 22, so the
    // caller's shot of tick 20 finds its gun cooling and calls it no more; each of its own shots
    // calls the far battery, 3 m from it, which answers in 13 and 17, then in 23. The caller's gun
    // cools from 10 to 20 and from 20 to 30, so the near one's calls find it busy.
    let answer_of = |game: &Match, id| -> Answer {
        let source = game.part::<ActionProgress>(id).target_source();
        (source, held(game, id))
    };
    let assist = |shots| {
        Some(TargetSource::Assist {
            shots: NonZeroU8::new(shots).unwrap(),
        })
    };
    let mut answers = [near, far].map(|id| vec![(None, answer_of(&game, id))]);
    let mut hits = Vec::new();
    let mut health = Stats::health(&game, dummy);
    for tick in 0..26 {
        if tick == 12 {
            Combat::attack(&mut game, near, dummy);
        }
        game.run_until(tick + 1);
        let now = Stats::health(&game, dummy);
        if now != health {
            hits.push(tick);
            health = now;
        }
        for (id, answers) in [near, far].into_iter().zip(&mut answers) {
            let answered = answer_of(&game, id);
            if answers.last().map(|(_, last)| last) != Some(&answered) {
                answers.push((Some(tick), answered));
            }
        }
        for id in [foreign, unlike] {
            assert_eq!(answer_of(&game, id), (None, Vec::new()), "{tick}");
        }
    }
    assert_eq!(hits, [0, 1, 5, 10, 11, 12, 13, 17, 20, 22, 23]);
    let [near, far] = answers;
    assert_eq!(
        near,
        [
            (None, (None, vec![])),
            (Some(0), (assist(2), vec![assisting])),
            (Some(1), (assist(1), vec![assisting])),
            (Some(5), (None, vec![])),
            (Some(10), (assist(2), vec![assisting])),
            (Some(11), (assist(1), vec![assisting])),
            (Some(12), (Some(TargetSource::Order), vec![])),
        ]
    );
    assert_eq!(
        far,
        [
            (None, (None, vec![])),
            (Some(12), (assist(2), vec![assisting])),
            (Some(13), (assist(1), vec![assisting])),
            (Some(17), (None, vec![])),
            (Some(22), (assist(2), vec![assisting])),
            (Some(23), (assist(1), vec![assisting])),
        ]
    );
}

#[test]
fn an_abilitys_attack_gives_its_caster_its_target_under_its_modifier_until_an_order_or_its_shots() {
    // A defender's gun, 3 damage each 10 ticks within 20 m, fires while its unit is not `locked`;
    // its laser weapon, 1 damage each 4 ticks, while it is. Its laser cast, of no windup, gives
    // it the dummy 10 m ahead as its target under `lock`, of the tag `locked`: from the tick
    // after its cast it holds `lock` and fires its laser weapon, in 1 and 5, until an order to
    // attack the dummy in tick 9 ends the lock, and its gun fires in 9 and 19
    // (04-capabilities/combat.md, An ability may give its unit a target). Its volley at a point,
    // of 2 shots, gives it the ground there under `lock` for two shots of its laser weapon.
    let declared = [Capability::Stats, Capability::Combat, Capability::Abilities];
    let mut game = Match::builder(&declared).build();
    Combat::load_weapon_stats(&mut game);
    let data = ModifierData {
        tags: vec![DeclaredName::new("locked").unwrap()],
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "lock", &data, None);
    let lock = Stats::modifier(&game, PackageIndex::MODE, "lock").unwrap();
    AbilityTargetBook::from_iter([lock]).load_into(&mut game);
    // The cast loads first, as the params' runs go by the actions' order.
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let laser = ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(20),
            )))),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        on_resolve: vec![EffectData {
            does: Box::new(AttackEffectData {
                modifier: DeclaredName::new("lock").unwrap(),
                shots: None,
            }),
            to: EffectTo::Reached,
        }],
        ..ActionData::of(unit(), CastData::default())
    };
    let shots = NonZeroU8::new(2);
    let volley = ActionData {
        keys: ActionKeys {
            range: laser.keys.range.clone(),
            ..ActionData::of(Targeting::Point, CastData::default()).keys
        },
        on_resolve: vec![EffectData {
            does: Box::new(AttackEffectData {
                modifier: DeclaredName::new("lock").unwrap(),
                shots,
            }),
            to: EffectTo::Reached,
        }],
        ..ActionData::of(Targeting::Point, CastData::default())
    };
    let laser = Abilities::load_weapon(&mut game, "laser", &laser);
    let volley = Abilities::load_weapon(&mut game, "volley", &volley);
    let [dummy] = load_types(&mut game, [dummy()]);
    let enemies = Filter::of_match_relations(&game, RelationSet::Enemies);
    let weapon = |game: &mut Match, period, damage: i64, when: &str| {
        let when = Filter::of_match(game, when);
        let weapon = TestWeapon {
            rate: Rate::Period {
                ticks: PerRank::of([Ticks::new(period)]),
                most: None,
                bonus: None,
            },
            damage: WeaponDamage::amount([Num::int(damage)]),
            ..TestWeapon::new(enemies, ActionRange::meters(Num::int(20)), Ticks::ZERO)
        };
        let id = Combat::add_weapon(game, weapon);
        ActionBook::amend(game, |_, book| book.set_when(id, Some(when)));
        id
    };
    let gun = weapon(&mut game, 10, 3, "all:!locked");
    let laser_weapon = weapon(&mut game, 4, 1, "all:locked");
    let slots = ActionSlots::new([
        (laser, SlotKind::new(0), Rank::new(1)),
        (volley, SlotKind::new(0), Rank::new(1)),
        (gun, SlotKind::new(0), Rank::new(1)),
        (laser_weapon, SlotKind::new(0), Rank::new(1)),
    ]);
    let defender = wielder(&mut game, slots, &[Num::ZERO; 2]);
    let defender = Spawn::of(defender, (0, 0, 0))
        .owner(PlayerSlot::new(0))
        .place(&mut game);
    let dummy = Spawn::of(dummy, (0, 0, 10))
        .team(Team::new(1))
        .place(&mut game);
    let answer_of = |game: &Match| -> Answer {
        let source = game.part::<ActionProgress>(defender).target_source();
        (source, held(game, defender))
    };
    assert_eq!(answer_of(&game), (None, vec![]));
    Abilities::cast(&mut game, defender, ActionTarget::Unit(dummy));
    let locked = |shots| {
        let source = TargetSource::Ability {
            modifier: lock,
            shots,
        };
        (Some(source), vec![lock])
    };
    let mut answers = vec![(game.now().get(), answer_of(&game))];
    let mut hits = Vec::new();
    let mut health = Stats::health(&game, dummy);
    while game.now().get() < 20 {
        let tick = game.now().get();
        if tick == 9 {
            Combat::attack(&mut game, defender, dummy);
        }
        game.step();
        let now = Stats::health(&game, dummy);
        if now != health {
            hits.push((tick, health - now));
            health = now;
        }
        let answered = answer_of(&game);
        if answers.last().map(|(_, last)| last) != Some(&answered) {
            answers.push((tick, answered));
        }
    }
    assert_eq!(
        answers,
        [(1, locked(None)), (9, (Some(TargetSource::Order), vec![]))]
    );
    assert_eq!(hits, [(1, 1), (5, 1), (9, 3), (19, 3)]);
    // Cast again, it holds the lock until its target dies.
    Abilities::cast(&mut game, defender, ActionTarget::Unit(dummy));
    assert_eq!(answer_of(&game), locked(None));
    game.drain_life(dummy);
    game.step();
    assert_eq!(answer_of(&game), (None, vec![]));
    // The volley at 10 m ahead: as the laser's, from the tick after its cast its laser weapon
    // fires at the ground, in 1 and 5, and the target and its lock go with the second shot.
    let start = game.now().get();
    let point = ActionTarget::Point(Vec3::new(Num::ZERO, Num::ZERO, Num::int(10)));
    let entity = game.unit_entity(defender);
    ProgressDues::change(&mut game, defender, entity, |progress, dues| {
        progress.order(1, point, dues);
    })
    .unwrap();
    game.step();
    let mut answers = vec![(0, answer_of(&game))];
    while game.now().get() < start + 10 {
        let tick = game.now().get() - start;
        game.step();
        let answered = answer_of(&game);
        if answers.last().map(|(_, last)| last) != Some(&answered) {
            answers.push((tick, answered));
        }
    }
    let one = NonZeroU8::new(1);
    assert_eq!(
        answers,
        [(0, locked(shots)), (1, locked(one)), (5, (None, vec![]))]
    );
}
