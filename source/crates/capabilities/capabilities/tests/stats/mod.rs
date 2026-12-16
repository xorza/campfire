use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::slice;

use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::world::World;
use campfire_capabilities::internals::StatsFixtures;
use campfire_capabilities::{Match, Release};
use campfire_codec::Binary;
use campfire_combat::{Combat, DamageCause, InSecondLife, SecondLife, Undying};
use campfire_common::{DeclaredName, PlayerSlot, Tick, Ticks};
use campfire_declarations::Role;
use campfire_declarations::Scratch;
use campfire_declarations::internals::BookLoad;
use campfire_math::{Num, Vec3};
use campfire_players::{Players, PlayersWorld};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{
    Capability, IdAllocator, Position, SimComponent, SimWorld, StableId, Unpredicted,
};
use campfire_stats::*;
use campfire_units::internals::Spawn;
use campfire_units::{
    Body, BodyUnit, Dead, DeliveryEntity, Life, MoveStep, Owner, PoolId, TagBook, TagData,
    TurnStep, UnitTypeCore, Units,
};
use campfire_values::{
    Block, DamageKind, DeathKind, ModifierId, NameId, PackageIndex, Share, Tag, TagProperties,
    TagSet, Team, TypeScope, UnitTags, UnitType,
};
use campfire_values::{
    EngineStat, FilterData, Number, Param, ParamRef, Rank, Ranked, Scalar, Scaling, Stat,
};

use crate::param;

/// `value` sixteenths.
const fn sixteenths(value: i64) -> Num {
    Num::from_bits(value << (Num::FRAC_BITS - 4))
}

fn stat(name: &str) -> Stat {
    Stat::named(name).unwrap()
}

fn armor_stat() -> Stat {
    stat("armor")
}

/// The pools of `StatsFixtures::pools`, by pool id: `health`, then `mana`.
const HEALTH: PoolId = PoolId::FIRST;
const MANA: PoolId = PoolId::new(1).unwrap();

/// A unit type's stats, each a base and a gain a level.
fn stats(values: &[(Stat, Num, Num)]) -> StatsData {
    values
        .iter()
        .map(|(stat, base, per_level)| {
            let value = StatValue {
                base: *base,
                per_level: *per_level,
            };
            (stat.clone(), value)
        })
        .collect()
}

/// A match with the stats capability, and combat, whose life a pool may be, a unit type for each
/// of `types`, the mode's, and a book of their stats, with a move speed cap of 6.
fn stat_match(types: &[StatsData]) -> Match {
    let mut game = Match::builder(&[Capability::Stats, Capability::Combat])
        .role(Role::Rules)
        .build();
    Stats::load_typed_book(&mut game, types);
    game
}

/// A unit of `unit_type` at level 1 that walks and has a pool of health and of mana, its values
/// before the stats derive them, which its type gives: health its life when the match's life
/// pool is health.
fn unit(game: &mut Match, unit_type: u16) -> Entity {
    let unit_type = UnitType::new(unit_type);
    if game.resource::<PoolBook>().life() == Some(HEALTH) {
        Units::give_type(game, unit_type, Life::full(Num::ONE));
        Units::give_type(game, unit_type, Pools::new([(MANA, Num::ONE)]).unwrap());
    } else {
        let pools = Pools::new([(HEALTH, Num::ONE), (MANA, Num::ONE)]).unwrap();
        Units::give_type(game, unit_type, pools);
    }
    Units::give_type(game, unit_type, MoveStep::new(Num::ZERO).unwrap());
    Units::give_type(game, unit_type, TurnStep::new(Num::ZERO).unwrap());
    let id = Spawn::of(unit_type, Vec3::ZERO).place(game);
    game.unit_entity(id)
}

/// The current amount and the maximum of `pool` of `entity`: its life's when the match's life pool
/// is `pool`.
fn amounts(world: &World, entity: Entity, pool: PoolId) -> (Num, Num) {
    if world.resource::<PoolBook>().life() == Some(pool) {
        let life = world.get::<Life>(entity).unwrap();
        return (life.current(), life.max());
    }
    let pools = world.get::<Pools>(entity).unwrap();
    (pools.current(pool).unwrap(), pools.max(pool).unwrap())
}

#[test]
fn a_pool_regains_its_share_of_its_maximum_a_second() {
    // Mana of 250 regains an eighth of it a second, as its share stat says, 31.25: spent to
    // nothing, it gains 31.25 ÷ 30 a tick, its remainder carried, so 30 ticks gain exactly 31.25
    // (04-capabilities/stats.md, A pool regains a share of its maximum).
    let hero = stats(&[
        (stat("health"), Num::int(380), Num::ZERO),
        (stat("mana"), Num::int(250), Num::ZERO),
        (stat("mana_share"), sixteenths(2), Num::ZERO),
    ]);
    let mut game = stat_match(slice::from_ref(&hero));
    let unit = unit(&mut game, 0);
    game.step();
    game.get_mut::<Pools>(unit)
        .unwrap()
        .take(MANA, Num::int(250));
    game.steps(30);
    let quarter = Num::QUARTER;
    assert_eq!(
        amounts(&game, unit, MANA),
        (Num::int(31) + quarter, Num::int(250))
    );
}

#[test]
fn a_units_stats_follow_its_type_and_level_within_their_limits() {
    // A hero of health 380 + 76 a level, regen 1.5, mana 250 + 45, attack damage 51 + 3, attack
    // speed 0.625 + 0.0625, move speed 4 + 0.25 and turn rate 90° + 6°. Its health is a pool as its
    // mana is in a match with no life pool, and its life where health is the life pool: the amounts
    // are the same.
    let hero = stats(&[
        (stat("health"), Num::int(380), Num::int(76)),
        (stat("health_regen"), sixteenths(24), Num::ZERO),
        (stat("mana"), Num::int(250), Num::int(45)),
        (stat("attack_damage"), Num::int(51), Num::int(3)),
        (stat("attack_speed"), sixteenths(10), sixteenths(1)),
        (
            Stat::Engine(EngineStat::MoveSpeed),
            Num::int(4),
            sixteenths(4),
        ),
        (
            Stat::Engine(EngineStat::TurnRate),
            Num::int(90),
            Num::int(6),
        ),
    ]);
    for bound in [false, true] {
        let mut game = stat_match(slice::from_ref(&hero));
        if bound {
            PoolBook::amend(&mut game, |_, book| book.set_life(Some(HEALTH)));
        }
        let unit = unit(&mut game, 0);
        game.step();
        let get = |game: &Match| {
            let book = game.resource::<StatBook>();
            let values = game.get::<UnitStats>(unit).unwrap().values();
            let value = |name| values[book.named(&stat(name)).unwrap().index()];
            (
                game.get::<MoveStep>(unit).unwrap().get(),
                game.get::<TurnStep>(unit).unwrap().get(),
                value("attack_speed"),
                value("attack_damage"),
            )
        };
        let pools = |game: &Match| [HEALTH, MANA].map(|pool| amounts(game, unit, pool));
        // At level 1: 4 m/s, 4 × 2²⁴ ÷ 30 = 2 236 962.13 bits a tick, to 2 236 962; 0.625
        // attacks a second; damage 51; full health of 380 and mana of 250.
        // It turns 90° ÷ 30 = 3° a tick.
        let (step, turn, rate, damage) = get(&game);
        assert_eq!(step, Num::from_bits(2_236_962));
        assert_eq!(turn, Num::int(3));
        assert_eq!((rate, damage), (sixteenths(10), Num::int(51)));
        let full = |amount| (Num::int(amount), Num::int(amount));
        assert_eq!(pools(&game), [full(380), full(250)], "{bound}");

        // Down 80 to 300 of 380, then at level 18: health 380 + 76 × 17 = 1672, the pool up by
        // the 1292 the maximum rose, to 1592, plus the regen of the tick that runs, 1.5 ÷ 30 =
        // 0.05, 838 860.8 bits, to 838 860 and its fifth carried; attack speed 0.625 + 17 ×
        // 0.0625 = 1.6875, 27 sixteenths; damage 51 + 51 = 102; move speed 4 + 4.25 = 8.25, past
        // the limit of 5, 5 × 2²⁴ ÷ 30 = 2 796 202.67, to 2 796 203. Mana, full and with no
        // regen, rises with its maximum, to 250 + 45 × 17 = 1015.
        if bound {
            game.get_mut::<Life>(unit).unwrap().take(Num::int(80));
        } else {
            let mut held = game.get_mut::<Pools>(unit).unwrap();
            held.take(HEALTH, Num::int(80));
        }
        *game.get_mut::<Level>(unit).unwrap() = Level::new(18).unwrap();
        game.step();
        // It turns 90° + 6° × 17 = 192° a second, 6.4° a tick, 107 374 182.4 bits, to
        // 107 374 182.
        let (step, turn, rate, damage) = get(&game);
        assert_eq!(step, Num::from_bits(2_796_203));
        assert_eq!(turn, Num::from_bits(107_374_182));
        assert_eq!((rate, damage), (sixteenths(27), Num::int(102)));
        let regen = Num::from_bits(838_860);
        let health = (Num::int(1592) + regen, Num::int(1672));
        assert_eq!(pools(&game), [health, full(1015)], "{bound}");

        // Over the next 29 ticks the regen adds the rest of the second, out of the world as a
        // rider is (04-capabilities/stats.md, A rider regenerates): 30 ticks gain exactly 1.5.
        game.entity_mut(unit).insert(Disabled);
        game.steps(29);
        game.entity_mut(unit).remove::<Disabled>();
        let health = (Num::int(1592) + sixteenths(24), Num::int(1672));
        assert_eq!(pools(&game)[0], health, "{bound}");

        // Back to level 1: the maximum falls to 380, and the current amount to it.
        *game.get_mut::<Level>(unit).unwrap() = Level::default();
        game.step();
        assert_eq!(pools(&game)[0], full(380), "{bound}");

        if bound {
            // Its life spent, as a kill leaves it until its death: neither the rise of its maximum
            // at level 18 nor a second of regen lifts it from 0, where its mana, spent too and no
            // life, rises as its maximum does, by 45 × 17 = 765.
            game.get_mut::<Life>(unit).unwrap().take(Num::int(380));
            game.get_mut::<Pools>(unit)
                .unwrap()
                .take(MANA, Num::int(250));
            *game.get_mut::<Level>(unit).unwrap() = Level::new(18).unwrap();
            game.steps(30);
            let spent = [(Num::ZERO, Num::int(1672)), (Num::int(765), Num::int(1015))];
            assert_eq!(pools(&game), spent);
        }
    }
}

/// An application from `source` of modifier `id`, changing `stat` by `value` a stack with `op`,
/// refreshed or stacked as `reapply` says.
fn share(id: u16, source: Option<StableId>, value: Num, reapply: Reapply) -> Application {
    Application {
        instance: NewInstance {
            stats: vec![StatShare { value, live: None }],
            ..NewInstance::bare(ModifierId::new(id), source)
        },
        reapply,
        max_stacks: None,
        starts: false,
    }
}

#[test]
fn a_restore_reaches_a_living_unit_with_no_life_and_no_dead_one() {
    // A mode that names no life pool gives a unit health and mana as plain pools, and no life: it
    // lives until it dies. Of its 250 mana, 100 spent leaves 150; a restore of 30 brings it to
    // 180, unscaled. Once dead, a restore of 30 leaves it at 180.
    let caster = stats(&[(stat("mana"), Num::int(250), Num::ZERO)]);
    let mut game = stat_match(&[caster]);
    let entity = unit(&mut game, 0);
    game.step();
    assert!(game.get::<Life>(entity).is_none());
    let id = *game.get::<StableId>(entity).unwrap();
    game.get_mut::<Pools>(entity)
        .unwrap()
        .take(MANA, Num::int(100));
    Stats::restore(&mut game, id, MANA, Num::int(30));
    assert_eq!(amounts(&game, entity, MANA), (Num::int(180), Num::int(250)));
    game.entity_mut(entity).insert(Dead);
    Stats::restore(&mut game, id, MANA, Num::int(30));
    assert_eq!(amounts(&game, entity, MANA), (Num::int(180), Num::int(250)));
}

#[test]
fn a_stat_is_its_base_plus_adds_times_pcts_times_the_largest_cut() {
    // Armor 10 + 2 a level, at level 3: 10 + 2 × 2 = 14.
    let armored = StatsData::from([(
        armor_stat(),
        StatValue {
            base: Num::from_int(10).unwrap(),
            per_level: Num::from_int(2).unwrap(),
        },
    )]);
    let tenths = |tenths: i64| Num::int(tenths) / 10;
    let value = |changes: &[(StatOp, Num, u32)]| {
        let mut game = stat_match(slice::from_ref(&armored));
        let armor = game.resource::<StatBook>().named(&armor_stat()).unwrap();
        let mut applications = Vec::new();
        for (at, &(op, value, stacks)) in changes.iter().enumerate() {
            Stats::push_modifier_changes(&mut game, &[(armor, op)], TagSet::NONE);
            let id = u16::try_from(at).unwrap();
            for _ in 0..stacks {
                applications.push(share(id, None, value, Reapply::Stack));
            }
        }
        let armored_unit = unit(&mut game, 0);
        let mut entity = game.entity_mut(armored_unit);
        entity.insert((Level::new(3).unwrap(), Modifiers::bundle(applications)));
        game.step();
        let stats = game.get::<UnitStats>(armored_unit).unwrap();
        stats.values()[armor.index()]
    };
    assert_eq!(value(&[]), Num::int(14));
    // Adds of 6 and of −1 three times: 17. Pcts of 0.3, 5 033 164.8 bits to 5 033 165, and of
    // −0.1, 1 677 721.6 to 1 677 722: 2²⁴ + 3 355 443 = 20 132 659 bits. Cuts of 0.1 and 0.25,
    // only the larger counting: 0.75. 17 × 20 132 659 × 0.75 = 256 691 402.25 bits, rounded once
    // to 256 691 402.
    let mixed = [
        (StatOp::Add, Num::int(6), 1),
        (StatOp::Add, Num::int(-1), 3),
        (StatOp::Pct, tenths(3), 1),
        (StatOp::Pct, tenths(-1), 1),
        (StatOp::Cut, tenths(1), 1),
        (StatOp::Cut, sixteenths(4), 1),
    ];
    assert_eq!(value(&mixed), Num::from_bits(256_691_402));
    // A cut past 1 counts as 1, and the value is 0.
    let cut = [mixed.as_slice(), &[(StatOp::Cut, sixteenths(24), 1)]].concat();
    assert_eq!(value(&cut), Num::ZERO);
    // A negative value keeps its sign: (14 − 20) × 1.5 × 0.75 = −6.75. Past the limit, (14 − 40)
    // × 1.5 = −39 stops at −30.
    let negative = [
        (StatOp::Add, Num::int(-20), 1),
        (StatOp::Pct, sixteenths(8), 1),
        (StatOp::Cut, sixteenths(4), 1),
    ];
    assert_eq!(value(&negative), -Num::int(6) - sixteenths(12));
    let floored = [
        (StatOp::Add, Num::int(-40), 1),
        (StatOp::Pct, sixteenths(8), 1),
    ];
    assert_eq!(value(&floored), Num::int(-30));
}

#[test]
fn modifiers_change_a_units_stats_and_tags_hold_them_without_effect() {
    // Move speed 4. The tags: 0 detects, and is the type's own; 1, `slowed`, has no effect; 2,
    // `slow_immune`, makes immune to 1.
    let walker = stats(&[(Stat::Engine(EngineStat::MoveSpeed), Num::int(4), Num::ZERO)]);
    let mut game = stat_match(&[walker]);
    let [sight, slowed, slow_immune] = [0, 1, 2].map(Tag::new);
    let effects = [
        (TagProperties::default().with_detects(), TagSet::NONE),
        (TagProperties::default(), TagSet::NONE),
        (TagProperties::default(), TagSet::from([slowed])),
    ];
    let own = TagSet::from([sight]);
    TagBook::new(0, effects, [(UnitType::new(0), own)]).load_into(&mut game);
    let unit = unit(&mut game, 0);
    let book = game.resource::<StatBook>();
    let speed = book.named(&Stat::Engine(EngineStat::MoveSpeed)).unwrap();
    let mut ids = IdAllocator::default();
    let (first, second) = (Some(ids.allocate()), Some(ids.allocate()));
    // The modifiers, by id: a slowing cut, an add, a pct, an untagged cut, an immunity, and a
    // cut that grants both `slowed` and the immunity to it.
    let modifiers = [
        (StatOp::Cut, TagSet::from([slowed])),
        (StatOp::Add, TagSet::NONE),
        (StatOp::Pct, TagSet::NONE),
        (StatOp::Cut, TagSet::NONE),
        (StatOp::Add, TagSet::from([slow_immune])),
        (StatOp::Cut, TagSet::from([slowed, slow_immune])),
    ];
    for (op, tags) in modifiers {
        Stats::push_modifier_changes(&mut game, &[(speed, op)], tags);
    }
    let slowing = |source, value| share(0, source, value, Reapply::Refresh);
    // Cuts of 0.25 and 0.5 from two sources, each `slowed`: only the larger counts. An add of
    // 0.5 that stacks, twice: +1.
    CarriedMut::with(&mut game, unit, |carried| {
        carried.apply(slowing(first, sixteenths(4)));
        carried.apply(slowing(second, sixteenths(8)));
        for _ in 0..2 {
            let add = share(1, first, sixteenths(8), Reapply::Stack);
            carried.apply(add);
        }
    })
    .unwrap();
    game.step();
    // (4 + 1) × (1 − 0.5) = 2.5 m/s, 2.5 × 2²⁴ ÷ 30 = 1 398 101.33 bits a tick, to 1 398 101.
    let step = |game: &Match| game.get::<MoveStep>(unit).unwrap().get();
    assert_eq!(step(&game), Num::from_bits(1_398_101));
    let tags = |game: &Match| *game.get::<UnitTags>(unit).unwrap();
    assert_eq!(tags(&game).tags, TagSet::from([sight, slowed]));
    assert!(tags(&game).properties.detects());

    // A pct of 0.25: 5 × 1.25 × 0.5 = 3.125 m/s, 3.125 × 2²⁴ ÷ 30 = 1 747 626.67 bits, to
    // 1 747 627. An untagged cut of 1.5 counts as 1: no step at all.
    let refreshed = share(2, first, sixteenths(4), Reapply::Refresh);
    CarriedMut::with(&mut game, unit, |carried| carried.apply(refreshed)).unwrap();
    game.step();
    assert_eq!(step(&game), Num::from_bits(1_747_627));
    let refreshed = share(3, first, sixteenths(24), Reapply::Refresh);
    CarriedMut::with(&mut game, unit, |carried| carried.apply(refreshed)).unwrap();
    game.step();
    assert_eq!(step(&game), Num::ZERO);

    // The cut of 1.5 removed, slow immunity from a modifier of 2 stacks and no stat value holds
    // every `slowed` modifier without effect, so no cut counts: 5 × 1.25 = 6.25, past the limit
    // of 5: 5 × 2²⁴ ÷ 30 = 2 796 202.67 bits, to 2 796 203. `slowed` leaves the unit's tags, and
    // the immunity joins them.
    let immune = share(4, first, Num::ZERO, Reapply::Stack);
    CarriedMut::with(&mut game, unit, |carried| {
        carried.remove(ModifierId::new(3), first);
        carried.apply(immune.clone());
        carried.apply(immune);
    })
    .unwrap();
    game.step();
    assert_eq!(step(&game), Num::from_bits(2_796_203));
    assert_eq!(tags(&game).tags, TagSet::from([sight, slow_immune]));
    assert_eq!(tags(&game).immune, TagSet::from([slowed]));

    // A modifier that grants both an immunity and the tag it is immune to holds itself: its
    // cut of 0.25 counts, whatever order the modifiers are in. 6.25 × 0.75 = 4.6875 m/s, 4.6875
    // × 2²⁴ ÷ 30 = 2 621 440 bits exactly.
    let both = share(5, second, sixteenths(4), Reapply::Refresh);
    CarriedMut::with(&mut game, unit, |carried| carried.apply(both)).unwrap();
    game.step();
    assert_eq!(step(&game), Num::from_bits(2_621_440));
    assert_eq!(tags(&game).tags, TagSet::from([sight, slowed, slow_immune]));

    // The immunity ends: the held cuts act again, the larger 0.5: 3.125 m/s.
    CarriedMut::with(&mut game, unit, |carried| {
        carried.remove(ModifierId::new(4), first);
        carried.remove(ModifierId::new(5), second);
    })
    .unwrap();
    game.step();
    assert_eq!(step(&game), Num::from_bits(1_747_627));
    assert_eq!(tags(&game).immune, TagSet::NONE);

    // Removing every modifier: back to 4 m/s, and to the type's tag alone.
    *game.get_mut::<Modifiers>(unit).unwrap() = Modifiers::default();
    game.step();
    assert_eq!(step(&game), Num::from_bits(2_236_962));
    assert_eq!(tags(&game).tags, own);
}

#[test]
fn an_upgrade_of_below_holds_its_modifier_at_its_share_of_life_and_below_and_drops_it_above() {
    // Health 100, its life, move speed 4, and an upgrade of no trigger and `below` 0.5 whose
    // modifier adds −2: 4 m/s is
    // 4 × 2²⁴ ÷ 30 = 2 236 962.13 bits a tick, to 2 236 962; 2 m/s 1 118 481.07, to 1 118 481. A
    // change of life holds or drops it at the next Resolve, and the refresh after it moves the
    // step that tick.
    let walker = stats(&[
        (stat("health"), Num::int(100), Num::ZERO),
        (Stat::Engine(EngineStat::MoveSpeed), Num::int(4), Num::ZERO),
    ]);
    let mut game = stat_match(&[walker]);
    PoolBook::amend(&mut game, |_, book| book.set_life(Some(HEALTH)));
    let slower = StatChange {
        op: StatOp::Add,
        value: Number::from(Num::int(-2)),
    };
    let data = ModifierData {
        stats: BTreeMap::from([(Stat::Engine(EngineStat::MoveSpeed), slower)]),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "hurt", &data, None);
    let hurt = Stats::modifier(&game, PackageIndex::MODE, "hurt").unwrap();
    let upgrade = TypeUpgrade {
        test: UpgradeTest::Any {
            triggers: Box::new([]),
            sources: NonZeroU32::MIN,
        },
        below: Some(Share::billionths(500_000_000).unwrap()),
        conflicts: Box::new([]),
        when: None,
        modifier: hurt,
        lasts: UpgradeLasts::WhileMet,
    };
    // An upgrade of `below` reads its unit's life, so a change of life revisits its units; an
    // upgrade of triggers alone does not.
    let triggered = TypeUpgrade {
        below: None,
        ..upgrade.clone()
    };
    assert!(TypeUpgrades(Box::new([upgrade.clone()])).reads_life());
    assert!(!TypeUpgrades(Box::new([triggered])).reads_life());
    Units::give_type(
        &mut game,
        UnitType::new(0),
        TypeUpgrades(Box::new([upgrade])),
    );
    let unit = unit(&mut game, 0);
    let step = |game: &Match| game.get::<MoveStep>(unit).unwrap().get();
    let held = |game: &Match| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        modifiers.iter().any(|carried| carried.instance.id == hurt)
    };
    let life = |game: &mut Match, change: fn(&mut Life, Num)| {
        let mut life = game.get_mut::<Life>(unit).unwrap();
        let half = life.max() / 2;
        change(&mut life, half);
    };
    game.step();
    assert_eq!(
        (held(&game), step(&game)),
        (false, Num::from_bits(2_236_962))
    );
    // At half its life, the share itself: held.
    life(&mut game, |life, half| {
        life.take(half);
    });
    game.step();
    assert_eq!(
        (held(&game), step(&game)),
        (true, Num::from_bits(1_118_481))
    );
    // Healed the least step past it: dropped, and its step back, that tick.
    life(&mut game, |life, _| life.add(Num::EPSILON));
    game.step();
    assert_eq!(
        (held(&game), step(&game)),
        (false, Num::from_bits(2_236_962))
    );
    // Hurt below it: held again.
    life(&mut game, |life, half| {
        life.take(half);
    });
    game.step();
    assert_eq!(
        (held(&game), step(&game)),
        (true, Num::from_bits(1_118_481))
    );
}

#[test]
fn an_upgrade_that_stays_holds_once_met_until_a_purge_of_its_trigger_and_one_of_a_while_does_not() {
    // Player 0 owns a unit of two upgrades of `armor`, each of a trigger the player holds,
    // `drill`, or the unit itself, `walls`, the first staying and of `armored`, the second
    // holding while met and of `plated`; and a third that stays, of `walls`, giving `walled`.
    let mut game = stat_match(&[stats(&[])]);
    Players::spawn(&mut game, 1, 0);
    let player = PlayerSlot::new(0);
    let entity = game.player_entity(player).unwrap();
    game.entity_mut(entity).insert(PlayerModifiers::default());
    let names = ["armored", "drill", "plated", "walled", "walls"];
    for name in names {
        Stats::load_modifier(
            &mut game,
            PackageIndex::MODE,
            name,
            &Stats::modifier_data(None),
            None,
        );
    }
    let [armored, drill, plated, walled, walls] =
        names.map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    let entry = |trigger, modifier, lasts| TypeUpgrade {
        test: UpgradeTest::Any {
            triggers: Box::new([trigger]),
            sources: NonZeroU32::MIN,
        },
        below: None,
        conflicts: Box::new([]),
        when: None,
        modifier,
        lasts,
    };
    let upgrades = TypeUpgrades(Box::new([
        entry(drill, armored, UpgradeLasts::ForGood),
        entry(drill, plated, UpgradeLasts::WhileMet),
        entry(walls, walled, UpgradeLasts::ForGood),
    ]));
    Units::give_type(&mut game, UnitType::new(0), upgrades);
    let unit = unit(&mut game, 0);
    game.entity_mut(unit).insert(Owner::new(player));
    let id = *game.get::<StableId>(unit).unwrap();
    let held = |game: &Match| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        [armored, plated, walled].map(|upgrade| {
            modifiers
                .get(upgrade, None)
                .map(|carried| carried.instance.lifetime)
        })
    };
    let kept = Some(Lifetime::held(Hold::Kept));
    let while_met = Some(Lifetime::held(Hold::Upgrade));
    game.step();
    assert_eq!(held(&game), [None; 3]);
    // The player's `drill`: `armored` for good, `plated` while met.
    game.player_modifiers_mut(player).unwrap().add(drill);
    game.step();
    assert_eq!(held(&game), [kept, while_met, None]);
    // Its loss, as a capture by a player of no `drill`: `armored` stays, `plated` goes.
    game.player_modifiers_mut(player).unwrap().remove(drill);
    game.step();
    assert_eq!(held(&game), [kept, None, None]);
    // The unit's own `walls`: `walled` for good; a purge of `drill`, which the unit holds of no
    // application of its own, resets nothing.
    Stats::apply(&mut game, id, walls, None);
    game.step();
    assert_eq!(held(&game), [kept, None, kept]);
    Stats::purge_modifier(&mut game, id, drill);
    game.step();
    assert_eq!(held(&game), [kept, None, kept]);
    // A purge of `walls` resets its upgrade, which `walls` again gives again.
    Stats::purge_modifier(&mut game, id, walls);
    assert_eq!(held(&game), [kept, None, None]);
    game.step();
    assert_eq!(held(&game), [kept, None, None]);
    Stats::apply(&mut game, id, walls, None);
    game.step();
    assert_eq!(held(&game), [kept, None, kept]);
    // A death ends it, as every upgrade's hold.
    game.entity_mut(unit).insert(Dead);
    game.step();
    assert_eq!(held(&game), [None; 3]);
}

#[test]
fn a_horde_counts_the_sources_of_its_members_presence_and_lends_itself_by_a_true_members_reach() {
    // A horde of 5 within 4 m as Zero Hour's import writes one (09-zero-hour.md, A horde is
    // auras): each member's aura of its presence on its allies, sparing itself; a true member by
    // the presence of 4 others; its aura of its reach on its allies, itself among them; and the
    // horde by a reach.
    let mut game = stat_match(&[StatsData::default()]);
    let aura = |radius: i64, spares_source, modifier: &str| AuraData {
        radius: Number::Value(Scalar::Int(radius)),
        affects: FilterData::parse("allies").unwrap(),
        spares_source,
        modifier: DeclaredName::new(modifier).unwrap(),
    };
    let one = ModifierData {
        held_sources: HeldSources::One,
        ..ModifierData::default()
    };
    // Modifiers load in the order of their names, an aura after the modifier it holds: a member's
    // presence by `presence_aura`, a true member's reach by `reach_aura`.
    for (name, data) in [
        ("horde", ModifierData::default()),
        ("presence", ModifierData::default()),
        (
            "presence_aura",
            Stats::modifier_data(Some(aura(4, true, "presence"))),
        ),
        ("reach", one),
        (
            "reach_aura",
            Stats::modifier_data(Some(aura(4, false, "reach"))),
        ),
    ] {
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    let [horde, presence, member, reach, true_member] =
        ["horde", "presence", "presence_aura", "reach", "reach_aura"]
            .map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    let entry = |triggers: &[ModifierId], sources: u32, modifier| TypeUpgrade {
        test: UpgradeTest::Any {
            triggers: triggers.into(),
            sources: NonZeroU32::new(sources).unwrap(),
        },
        below: None,
        conflicts: Box::new([]),
        when: None,
        modifier,
        lasts: UpgradeLasts::WhileMet,
    };
    let upgrades = TypeUpgrades(Box::new([
        entry(&[], 1, member),
        entry(&[presence], 4, true_member),
        entry(&[reach], 1, horde),
    ]));
    let member_type = UnitType::new(0);
    Units::give_type(&mut game, member_type, upgrades);
    let at = |x: i64| Vec3::new(Num::int(x), Num::ZERO, Num::ZERO);
    let spawn = |game: &mut Match, x: i64, team: u8| {
        let id = Spawn::of(member_type, at(x))
            .team(Team::new(team))
            .place(game);
        game.unit_entity(id)
    };
    let move_to = |game: &mut Match, unit: Entity, x: i64| {
        *game.get_mut::<Position>(unit).unwrap() = Position::from(at(x));
    };
    let held = |game: &Match, unit: Entity, modifier: ModifierId| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        modifiers
            .iter()
            .any(|carried| carried.instance.id == modifier)
    };
    // The aura of a presence, the true membership its count holds, the aura of a reach and the
    // horde its reach holds: each a Resolve after the one before.
    let settle = |game: &mut Match| {
        for _ in 0..4 {
            game.step();
        }
    };
    // Five at 0 to 4 m: each within 4 m of the other four, its edge's included, holds the horde.
    let five = [0, 1, 2, 3, 4].map(|x| spawn(&mut game, x, 0));
    settle(&mut game);
    assert_eq!(five.map(|unit| held(&game, unit, true_member)), [true; 5]);
    assert_eq!(five.map(|unit| held(&game, unit, horde)), [true; 5]);
    // The fifth walks off, and an enemy stands among the four: three allies each, none a true
    // member, and no horde, the fifth's alone neither.
    move_to(&mut game, five[4], 100);
    let enemy = spawn(&mut game, 1, 1);
    settle(&mut game);
    assert_eq!(five.map(|unit| held(&game, unit, horde)), [false; 5]);
    assert!(!held(&game, enemy, horde));
    // The fifth back, and a sixth at 7 m, of two allies within 4 m, a true member among them, 3 m
    // off: it holds the horde by the true member's reach, not its own count; a seventh at 12 m,
    // 5 m off the sixth, holds nothing.
    move_to(&mut game, five[4], 4);
    let sixth = spawn(&mut game, 7, 0);
    let seventh = spawn(&mut game, 12, 0);
    settle(&mut game);
    assert_eq!(five.map(|unit| held(&game, unit, horde)), [true; 5]);
    assert_eq!(
        [sixth, seventh].map(|unit| (held(&game, unit, true_member), held(&game, unit, horde))),
        [(false, true), (false, false)]
    );
}

/// A match of two types of health 100, its life, of a second life whose modifier adds 50 to it,
/// the second's killed through it by the damage kind the tests deal; and a unit of each.
fn second_life_match() -> (Match, [Entity; 2]) {
    let lives = stats(&[(stat("health"), Num::int(100), Num::ZERO)]);
    let mut game = stat_match(&[lives.clone(), lives]);
    PoolBook::amend(&mut game, |_, book| book.set_life(Some(HEALTH)));
    let raise = StatChange {
        op: StatOp::Add,
        value: Number::from(Num::int(50)),
    };
    let data = ModifierData {
        stats: BTreeMap::from([(stat("health"), raise)]),
        ..ModifierData::default()
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "second", &data, None);
    let modifier = Stats::modifier(&game, PackageIndex::MODE, "second").unwrap();
    for (unit_type, lethal) in [(0, vec![]), (1, vec![DamageKind::new(0)])] {
        let life = SecondLife {
            modifier,
            lethal: lethal.into(),
        };
        Units::give_type(&mut game, UnitType::new(unit_type), life);
    }
    let units = [0, 1].map(|unit_type| unit(&mut game, unit_type));
    (game, units)
}

#[test]
fn a_type_of_a_second_life_lives_twice_but_against_its_lethal_kinds() {
    let (mut game, [twice, once]) = second_life_match();
    game.step();
    let id = |game: &Match, entity| *game.get::<StableId>(entity).unwrap();
    let life = |game: &Match, entity| {
        let life = game.get::<Life>(entity).unwrap();
        (life.current(), life.max())
    };
    let hundred = (Num::int(100), Num::int(100));
    assert_eq!([life(&game, twice), life(&game, once)], [hundred; 2]);
    // 150, past its 100: the first takes 100 less the least a number holds, then its life fills
    // to 100 and the second life's 50 raises it and its maximum to 150, as the tick's stats
    // refresh; the second, whose kind kills through, dies.
    for unit in [twice, once] {
        let target = id(&game, unit);
        Combat::damage(
            &mut game,
            None,
            target,
            150,
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
    }
    game.step();
    assert_eq!(life(&game, twice), (Num::int(150), Num::int(150)));
    assert!(game.get::<InSecondLife>(twice).is_some());
    assert!(game.get::<Dead>(twice).is_none());
    assert!(game.get::<Dead>(once).is_some());
    assert!(game.get::<InSecondLife>(once).is_none());
    // Its second life survives a save and a restore.
    let (mut restored, _) = second_life_match();
    Release::restore_into(&game, &mut restored);
    // Its second life ends as any life does: 150 kills it.
    let target = id(&game, twice);
    Combat::damage(
        &mut game,
        None,
        target,
        150,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    game.step();
    assert!(game.get::<Dead>(twice).is_some());
    // A unit already at no life dies, and no damage starts its second life.
    let (mut game, [twice, _]) = second_life_match();
    game.step();
    game.get_mut::<Life>(twice).unwrap().take(Num::int(100));
    let target = id(&game, twice);
    Combat::damage(
        &mut game,
        None,
        target,
        10,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    game.step();
    assert!(game.get::<Dead>(twice).is_some());
    assert!(game.get::<InSecondLife>(twice).is_none());
    // A second damage in the tick its second life starts takes the first life's 100, whose raise
    // waits for the tick's stats: 150 and then 100 kill it.
    let (mut game, [twice, _]) = second_life_match();
    game.step();
    let target = id(&game, twice);
    Combat::damage(
        &mut game,
        None,
        target,
        150,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    Combat::damage(
        &mut game,
        None,
        target,
        100,
        DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        },
    );
    game.step();
    assert!(game.get::<Dead>(twice).is_some());
}

#[test]
fn an_undying_type_keeps_its_floor_but_against_its_lethal_kinds() {
    // Two types of health 100, its life, each of a floor of 1, the second's killed through it by
    // the damage kind the tests deal.
    let lives = stats(&[(stat("health"), Num::int(100), Num::ZERO)]);
    let mut game = stat_match(&[lives.clone(), lives]);
    PoolBook::amend(&mut game, |_, book| book.set_life(Some(HEALTH)));
    for (unit_type, lethal) in [(0, vec![]), (1, vec![DamageKind::new(0)])] {
        let undying = Undying {
            floor: Num::ONE,
            lethal: lethal.into(),
        };
        Units::give_type(&mut game, UnitType::new(unit_type), undying);
    }
    let [kept, killed] = [0, 1].map(|unit_type| unit(&mut game, unit_type));
    game.step();
    let deal = |game: &mut Match, unit, amount| {
        let target = *game.get::<StableId>(unit).unwrap();
        let cause = DamageCause::Effect {
            death: DeathKind::FIRST,
            allegiance: None,
        };
        Combat::damage(game, None, target, amount, cause);
        game.step();
        game.get::<Life>(unit).unwrap().current()
    };
    // 30 of 100 leaves 70; 150 then takes the first to its floor, 1, and kills the second; 10
    // more takes nothing of the first.
    assert_eq!(deal(&mut game, kept, 30), Num::int(70));
    assert_eq!(deal(&mut game, kept, 150), Num::ONE);
    deal(&mut game, killed, 150);
    assert!(game.get::<Dead>(killed).is_some());
    assert_eq!(deal(&mut game, kept, 10), Num::ONE);
    assert!(game.get::<Dead>(kept).is_none());
}

#[test]
fn a_modifier_that_reads_a_param_applies_in_a_match_with_no_scripts() {
    // Move speed 4, and a modifier whose cut reads its own param of 0.5: it applies, as the
    // stats read the params from the param book. 4 × 0.5 = 2 m/s, 2 × 2²⁴ ÷ 30 = 1 118 481.07
    // bits, to 1 118 481.
    let walker = stats(&[(Stat::Engine(EngineStat::MoveSpeed), Num::int(4), Num::ZERO)]);
    let mut game = stat_match(&[walker]);
    let unit = unit(&mut game, 0);
    let half = Param::Ranked(Ranked::One(Scalar::Decimal(sixteenths(8))));
    let cut = StatChange {
        op: StatOp::Cut,
        value: Number::Param(ParamRef {
            param: DeclaredName::new("slow").unwrap(),
        }),
    };
    let data = ModifierData {
        stats: BTreeMap::from([(Stat::Engine(EngineStat::MoveSpeed), cut)]),
        params: BTreeMap::from([(DeclaredName::new("slow").unwrap(), half)]),
        ..Stats::modifier_data(None)
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "slow", &data, None);
    let slow = Stats::modifier(&game, PackageIndex::MODE, "slow").unwrap();
    let target = *game.get::<StableId>(unit).unwrap();
    Stats::give_modifier(&mut game, target, slow, Applier::MODE);
    game.step();
    let step = game.get::<MoveStep>(unit).unwrap().get();
    assert_eq!(step, Num::from_bits(1_118_481));
}

/// A match of a unit type of armor 10, and the modifier `warding`, whose aura's radius and
/// shield read the own params `reach` and `ward`: 0 and −1 per point of its source's armor, and
/// 0 and −2 per point; and which runs an interval each second.
fn warding_match() -> (Match, ModifierId) {
    let armored = stats(&[(armor_stat(), Num::int(10), Num::ZERO)]);
    let mut game = stat_match(&[armored]);
    Units::load_type(
        &mut game,
        TypeScope::Mode,
        "armored",
        &UnitTypeCore::default(),
    );
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "heartened",
        &Stats::modifier_data(None),
        None,
    );
    let against_armor = |per_point: i64| {
        Param::Scaling(Scaling {
            base: Ranked::One(Num::ZERO),
            per_level: Num::ZERO,
            bonus: BTreeMap::new(),
            ratios: BTreeMap::from([(armor_stat(), Num::int(per_point))]),
        })
    };
    let data = ModifierData {
        shield: Some(param("ward")),
        interval_ms: Some(Number::Value(Scalar::Int(1000))),
        params: BTreeMap::from([
            (DeclaredName::new("reach").unwrap(), against_armor(-1)),
            (DeclaredName::new("ward").unwrap(), against_armor(-2)),
        ]),
        ..Stats::modifier_data(Some(AuraData {
            radius: param("reach"),
            affects: FilterData::parse("allies").unwrap(),
            spares_source: false,
            modifier: DeclaredName::new("heartened").unwrap(),
        }))
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "warding", &data, None);
    let warding = Stats::modifier(&game, PackageIndex::MODE, "warding").unwrap();
    (game, warding)
}

#[test]
fn a_scaling_aura_radius_and_shield_below_zero_hold_zero_and_restore() {
    // The load refuses a negative value and rank, but a scaling param still gives one as it
    // applies: −1 × 10 armor is −10 m of reach, and −2 × 10 is −20 of shield. Each holds 0, as
    // the decode of an instance refuses one below zero, so the snapshot restores.
    let (mut game, warding) = warding_match();
    let unit = unit(&mut game, 0);
    game.step();
    let id = *game.get::<StableId>(unit).unwrap();
    Stats::give_modifier(&mut game, id, warding, Applier::from_unit(id));
    let modifiers = game.get::<Modifiers>(unit).unwrap();
    let carried = modifiers.get(warding, Some(id)).unwrap();
    let clocks = game.get::<ModifierClocks>(unit).unwrap();
    let shield = clocks.shield_of(modifiers, warding, Some(id));
    assert_eq!(
        (carried.instance.aura_radius, shield),
        (Some(Num::ZERO), Some(Num::ZERO))
    );
    let (mut fresh, _) = warding_match();
    Release::restore_into(&game, &mut fresh);
}

#[test]
fn a_restored_clock_has_the_interval_and_the_shield_its_modifier_has_within_the_limit() {
    // The warding unit's clock, as the application made it, has an interval and a shield, as
    // its modifier does. Without either, the clock would not do what its modifier does; an
    // interval past the limit, whose next tick would overflow, fails to decode.
    let (mut game, warding) = warding_match();
    let unit = unit(&mut game, 0);
    game.step();
    let id = *game.get::<StableId>(unit).unwrap();
    Stats::give_modifier(&mut game, id, warding, Applier::from_unit(id));
    let made = game.get::<ModifierClocks>(unit).unwrap().clone();
    let check = |change: fn(&mut ModifierClock)| {
        let mut clocks = made.clone();
        change(clocks.clock_mut(0));
        Binary::decodes_again(&clocks) && clocks.check(&game, unit)
    };
    let limit = |clock: &mut ModifierClock| {
        let interval = clock.interval.as_mut().unwrap();
        (interval.every, interval.next) = (Ticks::LIMIT, Tick::LIMIT);
    };
    assert!(check(|_| ()));
    assert!(check(limit));
    assert!(!check(|clock| clock.interval = None));
    assert!(!check(|clock| clock.shield = None));
    let past_every = |clock: &mut ModifierClock| {
        clock.interval.as_mut().unwrap().every = Ticks::new(Ticks::LIMIT.get() + 1);
    };
    let past_next = |clock: &mut ModifierClock| {
        clock.interval.as_mut().unwrap().next = Tick::new(Tick::LIMIT.get() + 1);
    };
    assert!(!check(past_every));
    assert!(!check(past_next));
}

#[test]
fn an_aura_holds_its_modifier_on_the_units_it_selects_within_its_radius() {
    let mut game = Match::builder(&[Capability::Stats]).build();
    // Before any system builds its queries, as a predicting client registers it, so that a unit
    // it holds can be marked below.
    Unpredicted::register(&mut game);
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    // A presence of 2 m on allies, holding `inspired`, which grants its carrier the engine's tag
    // 0, `avatar`.
    let presence = AuraData {
        radius: Number::Value(Scalar::Int(2)),
        affects: FilterData::parse("allies").unwrap(),
        spares_source: false,
        modifier: DeclaredName::new("inspired").unwrap(),
    };
    let inspired = ModifierData {
        reapply: Reapply::Stack,
        ..Stats::modifier_data(None)
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "inspired", &inspired, None);
    let presence = ModifierData {
        tags: vec![DeclaredName::new("avatar").unwrap()],
        ..Stats::modifier_data(Some(presence))
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "presence", &presence, None);
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    // `warded`, whose modifier `ward` grants it, makes immune to the engine's tag 0, `avatar`.
    let warded = DeclaredName::new("warded").unwrap();
    Units::declare_tags(&mut game, [warded.as_str()]);
    let immune = TagData {
        immune: vec![DeclaredName::new("avatar").unwrap()],
        ..TagData::default()
    };
    Units::seal_tags(&mut game, &BTreeMap::from([(warded.clone(), immune)]));
    let ward = ModifierData {
        tags: vec![warded],
        ..Stats::modifier_data(None)
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "ward", &ward, None);
    let at = |x: i64| Vec3::new(Num::int(x), Num::ZERO, Num::ZERO);
    let spawn = |game: &mut Match, x: i64, team: u8| {
        Spawn::of(plain, at(x)).team(Team::new(team)).place(game)
    };
    // The carrier at 0; an ally at 2, on the edge, and one at 3; an enemy at 1.
    let carrier = spawn(&mut game, 0, 0);
    let near = spawn(&mut game, 2, 0);
    let far = spawn(&mut game, 3, 0);
    let enemy = spawn(&mut game, 1, 1);
    let entity = |game: &Match, id: StableId| game.entity_of(id).unwrap();
    let [inspired, presence] = ["inspired", "presence"].map(|name| {
        game.resource::<ModifierBook>()
            .names()
            .named((PackageIndex::MODE, name))
            .unwrap()
    });
    let holder = entity(&game, carrier);
    let presence_aura = Stats::aura(presence, carrier, Num::int(2));
    CarriedMut::with(&mut game, holder, |carried| carried.apply(presence_aura)).unwrap();
    let holds = |game: &Match, id: StableId| {
        let modifiers = game.get::<Modifiers>(entity(game, id)).unwrap();
        modifiers
            .get(inspired, Some(carrier))
            .is_some_and(|instance| {
                instance.lifetime.held_by(Hold::Held) && instance.lifetime.until().is_none()
            })
    };
    game.step();
    // The carrier is its own ally, within 0 m of itself.
    assert_eq!(
        [carrier, near, far, enemy].map(|id| holds(&game, id)),
        [true, true, false, false]
    );
    // An ally the aura's carrier gave `inspired`, which stacks, walks into the radius and out
    // of it, twice: the aura's hold joins the instance it carries and leaves it, and applies it
    // no more, so it holds one stack throughout (04-capabilities/stats.md, The holds of an
    // instance agree on its rank).
    let walker = spawn(&mut game, 8, 0);
    Stats::give_modifier(&mut game, walker, inspired, Applier::from_unit(carrier));
    let walker_entity = entity(&game, walker);
    for (x, held) in [(8, false), (1, true), (8, false), (1, true), (8, false)] {
        *game.get_mut::<Position>(walker_entity).unwrap() = Position::from(at(x));
        game.step();
        let modifiers = game.get::<Modifiers>(walker_entity).unwrap();
        let carried = modifiers.get(inspired, Some(carrier)).unwrap();
        assert_eq!(
            (carried.stacks, carried.lifetime.held_by(Hold::Held)),
            (1, held),
            "at {x}"
        );
    }
    // The near ally leaves, and the far one comes to 3 m with a body of 1 m: its edge is within
    // 2 m, as an area's radius reaches it.
    let near_entity = entity(&game, near);
    *game.get_mut::<Position>(near_entity).unwrap() = Position::from(at(5));
    let moved = (Position::from(at(-3)), Body::new(Num::int(1)).unwrap());
    let far_entity = entity(&game, far);
    game.entity_mut(far_entity).insert(moved);
    game.step();
    assert_eq!([near, far].map(|id| holds(&game, id)), [false, true]);
    // An aura written no stack ends, and projects nothing, nor does one its carrier's immunity
    // suppresses: the aura grants tag 0, to which the carrier, warded, is immune.
    let holder = entity(&game, carrier);
    CarriedMut::with(&mut game, holder, |carried| {
        carried.set_stacks(presence, Some(carrier), 0, Tick::new(0));
    })
    .unwrap();
    game.step();
    assert!(!holds(&game, far));
    assert!(
        game.get::<Modifiers>(holder)
            .unwrap()
            .get(presence, Some(carrier))
            .is_none()
    );
    let presence_aura = Stats::aura(presence, carrier, Num::int(2));
    CarriedMut::with(&mut game, holder, |carried| carried.apply(presence_aura)).unwrap();
    game.step();
    assert!(holds(&game, far));
    let ward = Stats::modifier(&game, PackageIndex::MODE, "ward").unwrap();
    Stats::give_modifier(&mut game, carrier, ward, Applier::MODE);
    game.step();
    assert!(!holds(&game, far));
    let carrier_entity = entity(&game, carrier);
    CarriedMut::with(&mut game, carrier_entity, |carried| {
        carried.remove(ward, None);
    })
    .unwrap();
    // As on a predicting client, whose sim runs only on the units it predicts: a carrier it only
    // holds, as the server sent it, carries its aura still to the ally it predicts, and the pass
    // writes none of the held carrier's own modifiers.
    let held = entity(&game, carrier);
    game.entity_mut(held).insert(Unpredicted);
    let as_sent = game.get::<Modifiers>(held).unwrap().clone();
    game.step();
    assert!(holds(&game, far));
    assert_eq!(game.get::<Modifiers>(held), Some(&as_sent));
    game.entity_mut(held).remove::<Unpredicted>();
    // The carrier's aura ends, and the far ally holds it no more; applied again, it holds it.
    CarriedMut::with(&mut game, held, |carried| {
        carried.remove(presence, Some(carrier));
    })
    .unwrap();
    game.step();
    assert!(!holds(&game, far));
    let presence_aura = Stats::aura(presence, carrier, Num::int(2));
    CarriedMut::with(&mut game, held, |carried| carried.apply(presence_aura)).unwrap();
    game.step();
    assert!(holds(&game, far));
    // The carrier dies: its aura goes, with its own modifiers.
    let dead = entity(&game, carrier);
    game.entity_mut(dead).insert(Dead);
    game.step();
    assert_eq!([carrier, far].map(|id| holds(&game, id)), [false, false]);
}

#[test]
fn a_modifier_another_capability_holds_lasts_only_its_tick() {
    let mut game = Match::builder(&[Capability::Stats]).build();
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "inspired",
        &Stats::modifier_data(None),
        None,
    );
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    let id = Spawn::of(plain, Vec3::ZERO).place(&mut game);
    let unit = game.unit_entity(id);
    let inspired = game
        .resource::<ModifierBook>()
        .names()
        .named((PackageIndex::MODE, "inspired"))
        .unwrap();
    // A capability lists the hold for one tick, as an area does: the tick holds it, and takes
    // the list, so the next tick, with nothing listed, lets go of it.
    let held = Held {
        target: id,
        modifier: inspired,
        source: None,
        action: None,
        rank: Rank::FIRST,
    };
    game.resource_mut::<HeldModifiers>().hold(held);
    game.step();
    let holds = |game: &Match| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        modifiers.get(inspired, None).is_some()
    };
    assert!(holds(&game));
    assert!(game.resource::<HeldModifiers>().is_clear());
    game.step();
    assert!(!holds(&game));
}

#[test]
fn a_modifier_gives_its_living_carriers_player_its_player_modifier_from_each_carrier() {
    // `rally` gives its carrier's player `inspired`, which holds on every unit of the player from
    // each carrier, as two hospitals heal a unit twice; `standard` gives `pact`, of `held_sources =
    // "one"`, from its lowest carrier alone, as a player counts a plan once
    // (04-capabilities/stats.md, A player's given modifier comes from each carrier). Player 0 holds
    // two units that may carry them and a member, player 1 a foe.
    let mut game = Match::builder(&[Capability::Stats]).build();
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    Players::spawn(&mut game, 2, 0);
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "inspired",
        &Stats::modifier_data(None),
        None,
    );
    let pact = ModifierData {
        held_sources: HeldSources::One,
        ..Stats::modifier_data(None)
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "pact", &pact, None);
    for (giver, given) in [("rally", "inspired"), ("standard", "pact")] {
        let data = ModifierData {
            player: Some(DeclaredName::new(given).unwrap()),
            ..Stats::modifier_data(None)
        };
        Stats::load_modifier(&mut game, PackageIndex::MODE, giver, &data, None);
    }
    let [inspired, pact, rally, standard] = ["inspired", "pact", "rally", "standard"]
        .map(|name| Stats::modifier(&game, PackageIndex::MODE, name).unwrap());
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    let [first, second, member, foe] = [0, 0, 0, 1].map(|player| {
        Spawn::of(plain, Vec3::ZERO)
            .owner(PlayerSlot::new(player))
            .place(&mut game)
    });
    assert!(first < second);
    let given_of = |game: &Match, given| {
        [first, second, member, foe].map(|unit| {
            let carried = Stats::carried_modifiers(game, unit);
            let mut sources: Vec<_> = carried
                .iter()
                .filter(|&&(id, _)| id == given)
                .map(|&(_, source)| source.unwrap())
                .collect();
            sources.sort_unstable();
            sources
        })
    };
    // A rally on the first gives player 0 `inspired` from the first on each of its units, the
    // first's own among them, in the rally's tick: the carriers are read again right before the
    // player's grants.
    Stats::apply(&mut game, first, rally, None);
    game.step();
    assert_eq!(
        given_of(&game, inspired),
        [vec![first], vec![first], vec![first], vec![]]
    );
    // A second rally gives it again, from the second.
    Stats::apply(&mut game, second, rally, None);
    game.step();
    let both = vec![first, second];
    assert_eq!(
        given_of(&game, inspired),
        [both.clone(), both.clone(), both, vec![]]
    );
    // A standard on each gives `pact` from the first alone, the lowest; with the first's taken,
    // from the second.
    Stats::apply(&mut game, second, standard, None);
    Stats::apply(&mut game, first, standard, None);
    game.step();
    assert_eq!(
        given_of(&game, pact),
        [vec![first], vec![first], vec![first], vec![]]
    );
    Stats::take_modifier(&mut game, first, standard, None);
    game.step();
    assert_eq!(
        given_of(&game, pact),
        [vec![second], vec![second], vec![second], vec![]]
    );
    // `inspired` holds from each living carrier of a rally: the first's taken, from the second;
    // the second dead, it is gone in the death's tick, a dead unit's own as each player modifier.
    Stats::take_modifier(&mut game, first, rally, None);
    game.step();
    assert_eq!(
        given_of(&game, inspired),
        [vec![second], vec![second], vec![second], vec![]]
    );
    let second_entity = game.unit_entity(second);
    game.entity_mut(second_entity).insert(Dead);
    game.step();
    assert_eq!(given_of(&game, inspired), [vec![], vec![], vec![], vec![]]);
    assert_eq!(given_of(&game, pact), [vec![], vec![], vec![], vec![]]);
    // Its death took the second's rally; back to life under player 1, a rally again gives
    // player 1 `inspired` from it in its tick.
    game.entity_mut(second_entity).remove::<Dead>();
    game.entity_mut(second_entity)
        .insert(Owner::new(PlayerSlot::new(1)));
    Stats::apply(&mut game, second, rally, None);
    game.step();
    assert_eq!(
        given_of(&game, inspired),
        [vec![], vec![second], vec![], vec![second]]
    );
}

#[test]
fn a_grant_holds_its_modifier_at_its_rank_until_granted_no_more() {
    let mut game = Match::builder(&[Capability::Stats]).build();
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "inspired",
        &Stats::modifier_data(None),
        None,
    );
    let data = ModifierData {
        reapply: Reapply::Stack,
        ..Stats::modifier_data(None)
    };
    Stats::load_modifier(&mut game, PackageIndex::MODE, "stacking", &data, None);
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    let id = Spawn::of(plain, Vec3::ZERO).place(&mut game);
    let gone = Spawn::of(plain, Vec3::ZERO).place(&mut game);
    let unit = game.unit_entity(id);
    let inspired = game
        .resource::<ModifierBook>()
        .names()
        .named((PackageIndex::MODE, "inspired"))
        .unwrap();
    let second = Rank::new(2).unwrap();
    let grant = |rank| Grant {
        modifier: inspired,
        from: GrantFrom::Itself,
        hold: Hold::Passive,
        action: None,
        rank,
    };
    let item = |rank| Grant {
        hold: Hold::Item,
        ..grant(rank)
    };
    let push_grant = |game: &mut Match, id: StableId, grant| {
        let entity = game.unit_entity(id);
        let mut grants = game.resource_mut::<Grants>();
        grants.of(entity, id).push(grant);
    };
    let push = |game: &mut Match, id: StableId, rank| push_grant(game, id, grant(rank));
    let held = |game: &Match| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        modifiers
            .get(inspired, Some(id))
            .map(|instance| instance.rank)
    };
    let change_of =
        |game: &Match, grant: Grant| grant.change(game.get::<Modifiers>(unit).unwrap(), id);
    let change = |game: &Match, rank| change_of(game, grant(rank));
    // Held at no rank: a rank applies, and none changes nothing.
    assert_eq!(
        change(&game, Some(Rank::FIRST)),
        Some(GrantChange::Apply(Rank::FIRST))
    );
    assert_eq!(change(&game, None), None);
    // The pass of the tick's start applies the grant, and empties the list. A unit despawned
    // after its source pushed is passed over.
    push(&mut game, id, Some(Rank::FIRST));
    push(&mut game, gone, Some(Rank::FIRST));
    let gone = game.unit_entity(gone);
    game.despawn(gone);
    game.step();
    assert_eq!(held(&game), Some(Rank::FIRST));
    assert_eq!(game.resource::<Grants>().iter().len(), 0);
    // Held at rank 1: the same rank changes nothing, another takes its rank, and none releases.
    assert_eq!(change(&game, Some(Rank::FIRST)), None);
    assert_eq!(change(&game, Some(second)), Some(GrantChange::Rank(second)));
    assert_eq!(change(&game, None), Some(GrantChange::Release));
    push(&mut game, id, Some(second));
    game.step();
    assert_eq!(held(&game), Some(second));
    // An item holds it too, asking the first rank: it joins at the passive's 2, the highest any
    // hold asks, and its grant then changes nothing, so no stage renews it at another rank. The
    // passive gone, the item's hold keeps it, at the first rank, the one its holds now ask; the
    // item gone too, it ends (04-capabilities/stats.md, The holds of an instance agree on its
    // rank).
    assert_eq!(
        change_of(&game, item(Some(Rank::FIRST))),
        Some(GrantChange::Join)
    );
    push_grant(&mut game, id, item(Some(Rank::FIRST)));
    game.step();
    assert_eq!(held(&game), Some(second));
    assert_eq!(change_of(&game, item(Some(Rank::FIRST))), None);
    assert_eq!(change(&game, Some(second)), None);
    push(&mut game, id, None);
    game.step();
    assert_eq!(held(&game), Some(Rank::FIRST));
    push_grant(&mut game, id, item(None));
    game.step();
    assert_eq!(held(&game), None);

    // A modifier that stacks as it applies again takes no stack from a hold: a passive's rank-up
    // renews it at rank 2 with its one stack, and an item that joins and goes leaves it so.
    let stacking = game
        .resource::<ModifierBook>()
        .names()
        .named((PackageIndex::MODE, "stacking"))
        .unwrap();
    let stacked = |game: &Match| {
        let modifiers = game.get::<Modifiers>(unit).unwrap();
        modifiers
            .get(stacking, Some(id))
            .map(|held| (held.instance.rank, held.instance.stacks))
    };
    let on = |grant: Grant| Grant {
        modifier: stacking,
        ..grant
    };
    for (pushed, after) in [
        (on(grant(Some(Rank::FIRST))), (Rank::FIRST, 1)),
        (on(grant(Some(second))), (second, 1)),
        (on(item(Some(Rank::FIRST))), (second, 1)),
        (on(item(None)), (second, 1)),
    ] {
        push_grant(&mut game, id, pushed);
        game.step();
        assert_eq!(stacked(&game), Some(after), "{pushed:?}");
    }
}

#[test]
fn a_restored_unit_derives_its_stats_and_tags_again() {
    // A walker of move speed 4, stunned by a modifier that grants tag 0, which blocks moving, and
    // slowed by another's cut of 0.5: move speed 4 × (1 − 0.5) = 2.
    let walker = stats(&[(Stat::Engine(EngineStat::MoveSpeed), Num::int(4), Num::ZERO)]);
    let stunned = Tag::new(0);
    let start = || {
        let mut game = stat_match(slice::from_ref(&walker));
        let effects = [(
            TagProperties::default().with_block(Block::Move),
            TagSet::NONE,
        )];
        let own = [
            (UnitType::new(0), TagSet::NONE),
            (UnitType::new(1), TagSet::from([stunned])),
        ];
        TagBook::new(0, effects, own).load_into(&mut game);
        // The modifiers the shares below are instances of, 0 and 1.
        let speed = game.resource::<StatBook>();
        let speed = speed.named(&Stat::Engine(EngineStat::MoveSpeed)).unwrap();
        let stunning = TagSet::from([stunned]);
        Stats::push_modifier_changes(&mut game, &[(speed, StatOp::Add)], stunning);
        Stats::push_modifier_changes(&mut game, &[(speed, StatOp::Cut)], TagSet::NONE);
        game
    };
    let mut game = start();
    let walker = unit(&mut game, 0);
    let speed = game.resource::<StatBook>();
    let speed = speed.named(&Stat::Engine(EngineStat::MoveSpeed)).unwrap();
    let modifiers = Modifiers::bundle([
        share(0, None, Num::ZERO, Reapply::Refresh),
        share(1, None, sixteenths(8), Reapply::Refresh),
    ]);
    game.entity_mut(walker).insert(modifiers);
    game.step();

    // Restored into a fresh match, the unit comes back with its state, and with the parts it
    // derives at once: its type's tags, and stats, empty until the next refresh; after a tick on
    // both, they are derived again as the original's are, and the hashes agree.
    let mut snapshot = Vec::new();
    game.snapshot(&mut snapshot);
    let mut restored = start();
    Release::clear(&mut restored);
    restored.restore(&snapshot).unwrap();
    let id = *game.get::<StableId>(walker).unwrap();
    let copy = restored.entity_of(id).unwrap();
    assert_eq!(restored.get::<UnitStats>(copy), Some(&UnitStats::default()));
    assert_eq!(restored.get::<UnitTags>(copy), Some(&UnitTags::default()));
    game.step();
    restored.step();
    for (world, entity) in [(&game, walker), (&restored, copy)] {
        let stats = world.get::<UnitStats>(entity).unwrap();
        assert_eq!(stats.values()[speed.index()], Num::int(2));
        let tags = world.get::<UnitTags>(entity);
        assert!(tags.is_some_and(|tags| tags.properties.blocks(Block::Move)));
    }
    assert_eq!(game.state_hash(), restored.state_hash());

    // A delivery of type 1, whose own tag is the stun's, inserted with its state alone, as a
    // restore or a client's replication gives it, holds its type's tags at once, and keeps them,
    // as it has no level to derive stats or tags from.
    let id = game.resource_mut::<IdAllocator>().allocate();
    let position = Position::from(Vec3::ZERO);
    let delivery = (id, UnitType::new(1), position, Team::new(0), DeliveryEntity);
    let bolt = game.spawn(delivery).id();
    let tags = |game: &Match| game.get::<UnitTags>(bolt).map(|tags| tags.tags);
    assert_eq!(tags(&game), Some(TagSet::from([stunned])));
    game.step();
    assert_eq!(tags(&game), Some(TagSet::from([stunned])));
    assert!(game.get::<UnitStats>(bolt).is_none());

    // A walker received with its level before its type, as a client may receive them: its stats
    // stay empty while it has no type, and derive as its type arrives, move speed 4.
    let id = game.resource_mut::<IdAllocator>().allocate();
    let late = (id, BodyUnit, Level::default(), position, Team::new(0));
    let late = game.spawn(late).id();
    game.step();
    assert_eq!(game.get::<UnitStats>(late), Some(&UnitStats::default()));
    game.entity_mut(late).insert(UnitType::new(0));
    game.step();
    let speed_of = |game: &Match| game.get::<UnitStats>(late).unwrap().values()[speed.index()];
    assert_eq!(speed_of(&game), Num::int(4));
}

mod modifier_book;
mod modifier_spec;
mod stats_call;

#[test]
fn a_held_modifier_of_one_source_holds_from_the_lowest_source_alone() {
    // Two carriers, at 0 and 2, of an aura of 2 m on allies that holds `rallied`, which an ally at
    // 1 takes from both, and `heartened` of one source, which it takes from the first alone, the
    // lower id; the first gone, it takes `heartened` from the second
    // (04-capabilities/stats.md, A held modifier may hold from one source). The aura of `rallied`
    // spares its source, so each carrier takes it from the other alone, 2 m away, on the edge
    // (04-capabilities/stats.md, An aura may spare its source).
    let mut game = Match::builder(&[Capability::Stats]).build();
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    let heartened = ModifierData {
        held_sources: HeldSources::One,
        ..Stats::modifier_data(None)
    };
    let aura = |modifier: &str| {
        Stats::modifier_data(Some(AuraData {
            radius: Number::Value(Scalar::Int(2)),
            affects: FilterData::parse("allies").unwrap(),
            spares_source: modifier == "rallied",
            modifier: DeclaredName::new(modifier).unwrap(),
        }))
    };
    // Modifiers load in the order of their names.
    for (name, data) in [
        ("heartened", heartened),
        ("rallied", Stats::modifier_data(None)),
        ("rally", aura("rallied")),
        ("uplift", aura("heartened")),
    ] {
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    let named = |game: &Match, name| Stats::modifier(game, PackageIndex::MODE, name).unwrap();
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    let spawn = |game: &mut Match, x: i64| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::ZERO);
        Spawn::of(plain, at).team(Team::new(0)).place(game)
    };
    let [first, second, ally] = [0, 2, 1].map(|x| spawn(&mut game, x));
    for carrier in [first, second] {
        let entity = game.entity_of(carrier).unwrap();
        for name in ["rally", "uplift"] {
            let aura = Stats::aura(named(&game, name), carrier, Num::int(2));
            CarriedMut::with(&mut game, entity, |carried| carried.apply(aura)).unwrap();
        }
    }
    let sources_on = |game: &Match, unit, name| {
        let modifier = named(game, name);
        let modifiers = game
            .get::<Modifiers>(game.entity_of(unit).unwrap())
            .unwrap();
        [first, second].map(|source| modifiers.get(modifier, Some(source)).is_some())
    };
    let sources = |game: &Match, name| sources_on(game, ally, name);
    game.step();
    assert_eq!(sources(&game, "rallied"), [true, true]);
    assert_eq!(sources_on(&game, first, "rallied"), [false, true]);
    assert_eq!(sources_on(&game, second, "rallied"), [true, false]);
    assert_eq!(sources(&game, "heartened"), [true, false]);
    let entity = game.entity_of(first).unwrap();
    game.entity_mut(entity).insert(Dead);
    game.step();
    assert_eq!(sources(&game, "heartened"), [false, true]);
}

#[test]
fn a_client_holds_a_modifier_of_one_source_from_an_unseen_source_alone() {
    // On a predicting client, the ally holds `heartened` from the first carrier, the lower id, as
    // the server sent it, while the client holds none of that carrier's modifiers, so it cannot
    // see its aura: the second carrier's aura, which it sees, adds none beside it, as the server
    // holds the lowest source's alone (04-capabilities/stats.md, A held modifier may hold from one
    // source).
    let mut game = Match::builder(&[Capability::Stats])
        .role(Role::Client)
        .build();
    let book = StatBook::new(&Stats::rules(), Num::int(6));
    book.load_into(&mut game);
    let heartened = ModifierData {
        held_sources: HeldSources::One,
        ..Stats::modifier_data(None)
    };
    let uplift = Stats::modifier_data(Some(AuraData {
        radius: Number::Value(Scalar::Int(2)),
        affects: FilterData::parse("allies").unwrap(),
        spares_source: false,
        modifier: DeclaredName::new("heartened").unwrap(),
    }));
    for (name, data) in [("heartened", heartened), ("uplift", uplift)] {
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
    }
    let named = |game: &Match, name| Stats::modifier(game, PackageIndex::MODE, name).unwrap();
    let plain = Units::load_next_type(&mut game, &UnitTypeCore::default());
    let spawn = |game: &mut Match, x: i64| {
        let at = Vec3::new(Num::int(x), Num::ZERO, Num::ZERO);
        Spawn::of(plain, at).team(Team::new(0)).place(game)
    };
    let [first, second, ally] = [0, 2, 1].map(|x| spawn(&mut game, x));
    let entity = game.entity_of(second).unwrap();
    let aura = Stats::aura(named(&game, "uplift"), second, Num::int(2));
    CarriedMut::with(&mut game, entity, |carried| carried.apply(aura)).unwrap();
    let unseen = game.entity_of(first).unwrap();
    game.entity_mut(unseen).remove::<Modifiers>();
    let heartened = named(&game, "heartened");
    Stats::give_modifier(&mut game, ally, heartened, Applier::from_unit(first).held());
    game.step();
    let modifiers = game
        .get::<Modifiers>(game.entity_of(ally).unwrap())
        .unwrap();
    assert_eq!(
        [first, second].map(|source| modifiers.get(heartened, Some(source)).is_some()),
        [true, false]
    );
}
