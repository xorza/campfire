//! A weapon's rate bonus, its shot streak and its target's gains (04-capabilities/combat.md, A
//! weapon's own period may speed up by a stat; 04-capabilities/combat.md, A shot streak gives a
//! stage's modifier; 04-capabilities/combat.md, An attacker may gain by its target's tags).

use campfire_stats::{StatChange, StatOp};

use super::*;

/// The ticks a stage's coast lasts past its weapon's ready tick.
const COAST: u64 = 60;

/// The stat the gun's period divides by, the third of the match's stats by name.
const RATE_OF_FIRE: StatId = StatId::new(2);

/// The capabilities of a gun's match.
const GUN: [Capability; 2] = [Capability::Stats, Capability::Combat];

/// A gun's match of `builder`: the weapon stats and `rate_of_fire`, and the modifiers `mean` and
/// `fast`, which add 1 and 2 to it.
fn streak_match(builder: MatchBuilder) -> Match {
    let mut game = builder.build();
    let rules = ["attack_rate", "damage", "rate_of_fire"]
        .map(|name| (Stat::named(name).unwrap(), StatRule::default()));
    Stats::load_rules(&mut game, &BTreeMap::from(rules));
    for (name, add) in [("fast", 2), ("mean", 1)] {
        let change = StatChange {
            op: StatOp::Add,
            value: Number::Value(Scalar::Int(add)),
        };
        let data = ModifierData {
            stats: BTreeMap::from([(Stat::named("rate_of_fire").unwrap(), change)]),
            ..ModifierData::default()
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    game
}

/// The modifier `name` of the match.
fn modifier(game: &Match, name: &str) -> ModifierId {
    Stats::modifier(game, PackageIndex::MODE, name).unwrap()
}

/// A gun of 1 damage within 2 m, no windup and its own period of 8 ticks, sped by
/// `rate_of_fire`, with a streak of stages above 1 and 5 shots, `mean` and `fast`, as Zero Hour's
/// Gattling Cannon's; it fires from x = 4 at a dummy of 100 life 2 m off, which holds `held`. The
/// gunner holds the three stats at 0.
fn gun_fight(game: &mut Match, held: impl Bundle<Effect: NoBundleEffect>) -> [StableId; 2] {
    let [dummy] = load_types(game, [dummy()]);
    let streak = Streak::new(
        Ticks::new(COAST),
        &[(1, modifier(game, "mean")), (5, modifier(game, "fast"))],
    );
    let weapon = TestWeapon {
        rate: Rate::Period {
            ticks: PerRank::of([Ticks::new(8)]),
            most: None,
            bonus: Some(BonusStats::from([RATE_OF_FIRE])),
        },
        damage: WeaponDamage::amount([Num::ONE]),
        streak: Some(streak),
        ..TestWeapon::new(
            Filter::of_match_relations(game, RelationSet::Enemies),
            ActionRange::meters(Num::int(2)),
            Ticks::ZERO,
        )
    };
    let gun = Combat::add_weapon(game, weapon);
    let slots = ActionSlots::new([(gun, SlotKind::new(0), Rank::new(1))]);
    let gunner = wielder(game, slots, &[Num::ZERO; 3]);
    let gunner = Spawn::of(gunner, (4, 0, 0)).place(game);
    let dummy = Spawn::of(dummy, (6, 0, 0))
        .team(Team::new(1))
        .parts(held)
        .place(game);
    Combat::attack(game, gunner, dummy);
    [gunner, dummy]
}

/// The modifiers `id` holds from itself.
fn held(game: &Match, id: StableId) -> Vec<ModifierId> {
    let held = Stats::carried_modifiers(game, id).into_iter();
    held.filter(|&(_, source)| source == Some(id))
        .map(|(modifier, _)| modifier)
        .collect()
}

#[test]
fn a_streak_speeds_its_weapon_a_stage_at_a_time_and_its_coast_ends_it() {
    // The second shot passes 1, so the gun holds `mean` from tick 8: 8 ÷ (1 + 1) = 4 ticks. The
    // sixth, in tick 28, passes 5, so it holds `fast` in its place: ⌊8 ÷ (1 + 2)⌋ = 2. Each
    // period is read as the shot goes off, before it counts, so the hits come in ticks 0, 8, 16,
    // 20, 24, 28, 32 and 34.
    let mut game = streak_match(Match::builder(&GUN));
    let [gunner, dummy] = gun_fight(&mut game, ());
    let [mean, fast] = [modifier(&game, "mean"), modifier(&game, "fast")];
    let mut health = Stats::health(&game, dummy);
    let (mut hits, mut stages) = (Vec::new(), Vec::new());
    for tick in 0..36 {
        game.run_until(tick + 1);
        let now = Stats::health(&game, dummy);
        if now != health {
            hits.push(tick);
            health = now;
        }
        let holds = held(&game, gunner);
        if stages.last().map(|(_, last)| last) != Some(&holds) {
            stages.push((tick, holds));
        }
    }
    assert_eq!(hits, [0, 8, 16, 20, 24, 28, 32, 34]);
    assert_eq!(stages, [(0, vec![]), (8, vec![mean]), (28, vec![fast])]);
    // The last shot, in tick 34, is ready again in 36, so the coast ends in 36 + 60 = 96: with the
    // dummy gone, `fast` holds through tick 96 and goes in tick 97.
    let entity = game.unit_entity(dummy);
    game.despawn(entity);
    // Its stage's modifier removed, the next grant pass gives it back; so does a revival, of a
    // gunner that died while its streak held the stage, which held it no more while it lay dead
    // (04-capabilities/stats.md, Passives by one pass).
    let gun = game.unit_entity(gunner);
    let mut unit = game.entity_mut(gun);
    let (mut modifiers, mut clocks) = unit
        .get_components_mut::<(&mut Modifiers, &mut ModifierClocks)>()
        .unwrap();
    modifiers.remove(&mut clocks, fast, Some(gunner));
    assert_eq!(held(&game, gunner), []);
    game.step();
    assert_eq!(held(&game, gunner), [fast]);
    game.insert_parts(gunner, Dead);
    game.step();
    assert_eq!(held(&game, gunner), []);
    game.entity_mut(gun).remove::<Dead>();
    game.step();
    assert_eq!(held(&game, gunner), [fast]);
    game.run_until(97);
    assert_eq!(held(&game, gunner), [fast]);
    game.run_until(98);
    assert_eq!(held(&game, gunner), []);
}

#[test]
fn a_target_of_a_tag_gives_its_attacker_a_modifier_until_it_fires_at_another() {
    // The mode's one target modifier gives `mean`, +1 rate of fire, to an attacker of a target
    // `designated`, which the first dummy holds from `tagged`, a modifier of that tag, loaded after
    // the match's others by its name; the gun, of no
    // streak, fires at it, then at the second dummy, 2 m off on its other side.
    let mut game = streak_match(Match::builder(&GUN));
    let data = ModifierData {
        tags: vec![DeclaredName::new("designated").unwrap()],
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "tagged", &data, None);
    let [tagged, mean] = ["tagged", "mean"].map(|name| modifier(&game, name));
    let target = TargetModifier {
        when: Filter::of_match(&game, "all:designated"),
        modifier: mean,
    };
    TargetModifierBook::from_iter([target]).load_into(&mut game);
    let [dummy] = load_types(&mut game, [dummy()]);
    let weapon = TestWeapon {
        rate: Rate::Period {
            ticks: PerRank::of([Ticks::new(8)]),
            most: None,
            bonus: Some(BonusStats::from([RATE_OF_FIRE])),
        },
        damage: WeaponDamage::amount([Num::ONE]),
        ..TestWeapon::new(
            Filter::of_match_relations(&game, RelationSet::Enemies),
            ActionRange::meters(Num::int(2)),
            Ticks::ZERO,
        )
    };
    let gun = Combat::add_weapon(&mut game, weapon);
    let slots = ActionSlots::new([(gun, SlotKind::new(0), Rank::new(1))]);
    let gunner = wielder(&mut game, slots, &[Num::ZERO; 3]);
    let gunner = Spawn::of(gunner, (4, 0, 0)).place(&mut game);
    let [marked, other] = [6, 2].map(|x| {
        Spawn::of(dummy, (x, 0, 0))
            .team(Team::new(1))
            .place(&mut game)
    });
    Stats::apply(&mut game, marked, tagged, None);
    Combat::attack(&mut game, gunner, marked);
    assert_eq!(game.part::<TargetGains>(other), &TargetGains::default());

    // The shot of tick 0 reads the gun's own 8 ticks, and gives `mean` as it strikes the marked
    // dummy: the shots from tick 8 on read 8 ÷ (1 + 1) = 4, so the hits come in 0, 8, 12 and 16.
    // At the other dummy, the shot of tick 20 still reads 4, and its target, of no tag, takes
    // `mean` away: the next comes 4 ticks on, in 24, and the one after it 8 on, in 32.
    let mut hits = Vec::new();
    let mut gains = Vec::new();
    let mut health = [marked, other].map(|dummy| Stats::health(&game, dummy));
    for tick in 0..34 {
        if tick == 17 {
            Combat::attack(&mut game, gunner, other);
        }
        game.run_until(tick + 1);
        let now = [marked, other].map(|dummy| Stats::health(&game, dummy));
        for (at, (now, before)) in now.iter().zip(&mut health).enumerate() {
            if now != before {
                hits.push((tick, at));
                *before = *now;
            }
        }
        let holds = held(&game, gunner);
        if gains.last().map(|(_, last)| last) != Some(&holds) {
            gains.push((tick, holds));
        }
    }
    assert_eq!(
        hits,
        [(0, 0), (8, 0), (12, 0), (16, 0), (20, 1), (24, 1), (32, 1)]
    );
    assert_eq!(gains, [(0, vec![mean]), (20, vec![])]);
}

#[test]
fn a_server_counts_each_units_streak_and_a_client_none() {
    // On a server, every unit with slots holds its streak from its spawn, the dummy's empty; a
    // predicting client holds none, and its gun's period reads only the modifiers the server
    // sends, so with none it fires each 8 ticks.
    let mut game = streak_match(Match::builder(&GUN));
    let [gunner, dummy] = gun_fight(&mut game, ());
    assert_eq!(
        game.try_part::<ShotStreak>(dummy),
        Some(&ShotStreak::default())
    );
    game.run_until(1);
    assert_ne!(
        game.try_part::<ShotStreak>(gunner),
        Some(&ShotStreak::default())
    );

    let mut client = streak_match(Match::builder(&GUN).role(Role::Client));
    let [gunner, _] = gun_fight(&mut client, Unpredicted);
    assert_eq!(client.try_part::<ShotStreak>(gunner), None);
    let mut readies = Vec::new();
    for tick in 0..20 {
        client.run_until(tick + 1);
        let ready = Attack::of(&client, gunner).ready_at().get();
        if readies.last() != Some(&ready) {
            readies.push(ready);
        }
    }
    assert_eq!(readies, [8, 16, 24]);
}
