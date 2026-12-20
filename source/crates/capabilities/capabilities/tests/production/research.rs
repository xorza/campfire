use std::num::NonZeroU32;

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::system::SystemState;
use campfire_actions::{ActionData, Actions, Targeting};
use campfire_names::Filter;
use campfire_stats::{StatsWorld, TypeUpgrade, TypeUpgrades, UpgradeLasts, UpgradeTest};
use campfire_values::{ModifierId, RelationSet};

use super::*;

#[test]
fn a_research_pays_as_it_joins_gives_its_modifier_as_it_ends_and_never_runs_twice() {
    // A player research of `drill` takes 3 ticks and 40 gold, a producer research of it 2 ticks
    // and nothing. Player 0 holds two barracks of the player research and one of the producer
    // research, player 1 one of the player research; each player holds 100 gold. A research
    // ordered in tick t joins at time t and gives at time t + its ticks, the end of the tick
    // before.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "drill",
        &ModifierData::default(),
        None,
    );
    let drill = Stats::modifier(&game, PackageIndex::MODE, "drill").unwrap();
    let gold = shop.gold;
    let [player, other] = [0, 1].map(PlayerSlot::new);
    Players::spawn(&mut game, 2, 1);
    for slot in [player, other] {
        game.player_resources_mut(slot)
            .unwrap()
            .try_gain(gold, 100, GainKind::Script)
            .unwrap();
        let entity = game.player_entity(slot).unwrap();
        game.entity_mut(entity).insert(PlayerModifiers::default());
    }
    let cost = ResourceAmount {
        resource: gold,
        amount: 40,
    };
    let by_player = Production::add_research(
        &mut game,
        drill,
        ResearchHolder::Player,
        Ticks::new(3),
        Some(cost),
    );
    let by_producer = Production::add_research(
        &mut game,
        drill,
        ResearchHolder::Producer,
        Ticks::new(2),
        None,
    );
    let [first, second, own, theirs, unlearned] =
        [(); 5].map(|()| Production::allocate_id(&mut game));
    for (id, x, owner, research) in [
        (first, 10, player, by_player),
        (second, 20, player, by_player),
        (own, 30, player, by_producer),
        (theirs, 40, other, by_player),
    ] {
        let team = Team::new(u8::try_from(owner.index()).unwrap());
        shop.producer(
            &mut game,
            id,
            x,
            team,
            Some(owner),
            research,
            TrainQueue::default(),
        );
    }
    // A barracks of player 0 whose slot holds the producer research it has not learned.
    let slots = ActionSlots::new([(by_producer, SlotKind::new(0), None)]);
    let at = SpawnAt {
        id: unlearned,
        unit_type: shop.barracks,
        side: Allegiance {
            team: Team::new(0),
            owner: Some(player),
        },
        position: Vec3::new(Num::int(50), Num::ZERO, Num::ZERO),
        angle: Num::ZERO,
        variation: None,
    };
    Spawner::place_any(
        &mut game,
        at,
        (TimedSlots::new(slots), TrainQueue::default()),
    );
    let queued = |game: &Match, id| game.part::<TrainQueue>(id).entries().len();
    let gold_of = |game: &Match, slot| game.player_resources(slot).unwrap().amount(gold);
    let holds = |game: &mut Match, slot| game.player_modifiers_mut(slot).unwrap().holds(drill);

    // Tick 0: the first pays 40 and joins its queue, and the order of a research not learned
    // starts nothing. Tick 1: the first's cancel gives the 40 back, and its modifier is queued no
    // more. Tick 2: it joins again.
    Production::order_train(&mut game, first);
    Production::order_train(&mut game, unlearned);
    game.step();
    assert_eq!((queued(&game, first), gold_of(&game, player)), (1, 60));
    assert_eq!(queued(&game, unlearned), 0);
    let cancel = ProductionDirective::CancelTrain { place: 0 };
    Production::tick_ordering(&mut game, 0, first, cancel);
    assert_eq!((queued(&game, first), gold_of(&game, player)), (0, 100));
    Production::order_train(&mut game, first);
    game.step();
    assert_eq!((queued(&game, first), gold_of(&game, player)), (1, 60));
    // Tick 3: the second's research of the same modifier, queued at the first, is refused and
    // pays nothing, though the first rides through the tick, out of the world as a query reads it
    // by default; player 1's joins, as its player neither holds nor queues it.
    game.insert_parts(first, Disabled);
    let now = game.resource::<SimTick>().start();
    let mut checks = SystemState::<StartChecks<'_, '_>>::new(&mut game);
    let may_start = [second, theirs].map(|id| checks.get(&game).unwrap().may_start(id, 0, now));
    assert_eq!(may_start, [None, Some(StartCost::Afforded)]);
    Production::order_train(&mut game, second);
    Production::order_train(&mut game, theirs);
    game.step();
    let rider = game.unit_entity(first);
    game.entity_mut(rider).remove::<Disabled>();
    assert_eq!((queued(&game, second), gold_of(&game, player)), (0, 60));
    assert_eq!((queued(&game, theirs), gold_of(&game, other)), (1, 60));
    assert!(!holds(&mut game, player));
    // Tick 4: the first's ends, at time 5: player 0 holds `drill`, player 1 not yet.
    game.step();
    assert_eq!(queued(&game, first), 0);
    assert!(holds(&mut game, player));
    assert!(!holds(&mut game, other));
    // Tick 5: player 0 holds it, so the second's is refused again; player 1's ends.
    Production::order_train(&mut game, second);
    game.step();
    assert_eq!((queued(&game, second), gold_of(&game, player)), (0, 60));
    assert!(holds(&mut game, other));

    // Tick 6: the producer research joins, though the producer carries `drill` from no source,
    // as its player's modifier holds on each of its units: the research's is its own, from
    // itself. It gives at time 8, the end of tick 7, and a second order of it is then refused.
    Production::order_train(&mut game, own);
    game.step();
    assert_eq!(queued(&game, own), 1);
    assert_eq!(Stats::carried_modifiers(&game, own), [(drill, None)]);
    game.step();
    assert_eq!(queued(&game, own), 0);
    let both = [(drill, None), (drill, Some(own))];
    assert_eq!(Stats::carried_modifiers(&game, own), both);
    Production::order_train(&mut game, own);
    game.step();
    assert_eq!(queued(&game, own), 0);
    assert_eq!(Stats::carried_modifiers(&game, own), both);
}

#[test]
fn a_types_upgrades_hold_while_its_players_and_its_own_modifiers_meet_them() {
    // The barracks type takes `tough` by `drill` or `walls`, `armored` by both, `fast` by
    // `drill` unless `walls`, and `twice` by `drill` from two sources, its player's as one. Player 0's first barracks researches `drill` for its player, its
    // second `walls` for itself, each in 1 tick; a research gives as its tick ends, and its
    // grants hold from the next tick's Resolve.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let modifier = |game: &mut Match, name| {
        Stats::load_modifier(
            game,
            PackageIndex::MODE,
            name,
            &ModifierData::default(),
            None,
        );
        Stats::modifier(game, PackageIndex::MODE, name).unwrap()
    };
    // Modifiers load in the order of their names.
    let [armored, drill, fast, tough, twice, walls] =
        ["armored", "drill", "fast", "tough", "twice", "walls"]
            .map(|name| modifier(&mut game, name));
    let upgrade = |triggers: &[ModifierId], all, conflicts: &[ModifierId], modifier| TypeUpgrade {
        test: if all {
            UpgradeTest::All {
                triggers: triggers.into(),
                sources: NonZeroU32::MIN,
            }
        } else {
            UpgradeTest::Any {
                triggers: triggers.into(),
                sources: NonZeroU32::MIN,
            }
        },
        below: None,
        conflicts: conflicts.into(),
        when: None,
        modifier,
        lasts: UpgradeLasts::WhileMet,
    };
    let upgrades = TypeUpgrades(Box::new([
        upgrade(&[drill, walls], false, &[], tough),
        upgrade(&[drill, walls], true, &[], armored),
        upgrade(&[drill], false, &[walls], fast),
        TypeUpgrade {
            test: UpgradeTest::Any {
                triggers: Box::new([drill]),
                sources: NonZeroU32::new(2).unwrap(),
            },
            ..upgrade(&[], false, &[], twice)
        },
    ]));
    Shop::give(&mut game, shop.barracks, upgrades);
    let player = PlayerSlot::new(0);
    Players::spawn(&mut game, 1, 1);
    let entity = game.player_entity(player).unwrap();
    game.entity_mut(entity).insert(PlayerModifiers::default());
    let by_player = Production::add_research(
        &mut game,
        drill,
        ResearchHolder::Player,
        Ticks::new(1),
        None,
    );
    let by_producer = Production::add_research(
        &mut game,
        walls,
        ResearchHolder::Producer,
        Ticks::new(1),
        None,
    );
    let [first, own, later] = [(); 3].map(|()| Production::allocate_id(&mut game));
    for (id, x, research) in [(first, 10, by_player), (own, 20, by_producer)] {
        shop.producer(
            &mut game,
            id,
            x,
            Team::new(0),
            Some(player),
            research,
            TrainQueue::default(),
        );
    }
    let upgraded = |game: &Match, id| {
        let carried = Stats::carried_modifiers(game, id).into_iter();
        let held =
            carried.filter(|&(modifier, _)| [tough, armored, fast, twice].contains(&modifier));
        held.map(|(modifier, _)| modifier).collect::<Vec<_>>()
    };

    // No trigger held: no upgrade.
    game.step();
    assert_eq!(upgraded(&game, first), []);
    // `drill`: `tough` and `fast` on both, not `armored`, from the tick after the research's.
    Production::order_train(&mut game, first);
    game.step();
    assert_eq!(upgraded(&game, first), []);
    game.step();
    assert_eq!(upgraded(&game, first), [fast, tough]);
    assert_eq!(upgraded(&game, own), [fast, tough]);
    // A barracks placed after the research takes them at the next Resolve.
    shop.producer(
        &mut game,
        later,
        30,
        Team::new(0),
        Some(player),
        by_player,
        TrainQueue::default(),
    );
    game.step();
    assert_eq!(upgraded(&game, later), [fast, tough]);
    // The second's own `walls`: it takes `armored` and gives up `fast`, its conflict; the
    // others, which hold no `walls`, keep what they held.
    Production::order_train(&mut game, own);
    game.step();
    game.step();
    assert_eq!(upgraded(&game, own), [armored, tough]);
    assert_eq!(upgraded(&game, first), [fast, tough]);
    // The player's `drill` taken away: the first and the later hold nothing, the second `tough`
    // by its `walls` alone.
    game.player_modifiers_mut(player).unwrap().remove(drill);
    game.step();
    assert_eq!(upgraded(&game, first), []);
    assert_eq!(upgraded(&game, later), []);
    assert_eq!(upgraded(&game, own), [tough]);
    // `drill` on the later barracks from the first: one source, not `twice`; from the second
    // too, two.
    Stats::apply(&mut game, later, drill, Some(first));
    game.step();
    assert_eq!(upgraded(&game, later), [fast, tough]);
    Stats::apply(&mut game, later, drill, Some(own));
    game.step();
    assert_eq!(upgraded(&game, later), [fast, tough, twice]);
    // The player's `drill` again, one source more: the first, of its own `drill` from the later,
    // holds `twice` by two; the second, of its player's alone, does not.
    game.player_modifiers_mut(player).unwrap().add(drill);
    Stats::apply(&mut game, first, drill, Some(later));
    game.step();
    assert_eq!(upgraded(&game, first), [fast, tough, twice]);
    assert_eq!(upgraded(&game, own), [armored, tough]);
}

#[test]
fn a_research_is_refused_while_its_player_holds_or_queues_one_its_upgrade_conflicts_with() {
    // The barracks type takes `gunned` by `gun` unless `tower`, as Zero Hour's Overlord takes one
    // of its upgrades. Player 0's first barracks researches `gun`, its second `tower`, each for
    // the player in 2 ticks and 40 gold of its 100.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let [gun, gunned, tower] = ["gun", "gunned", "tower"].map(|name| {
        let data = ModifierData::default();
        Stats::load_modifier(&mut game, PackageIndex::MODE, name, &data, None);
        Stats::modifier(&game, PackageIndex::MODE, name).unwrap()
    });
    let upgrade = TypeUpgrade {
        test: UpgradeTest::Any {
            triggers: Box::new([gun]),
            sources: NonZeroU32::MIN,
        },
        below: None,
        conflicts: Box::new([tower]),
        when: None,
        modifier: gunned,
        lasts: UpgradeLasts::WhileMet,
    };
    let upgrades = TypeUpgrades(Box::new([upgrade]));
    Shop::give(&mut game, shop.barracks, upgrades.clone());
    let player = PlayerSlot::new(0);
    Players::spawn(&mut game, 1, 1);
    game.player_resources_mut(player)
        .unwrap()
        .try_gain(shop.gold, 100, GainKind::Script)
        .unwrap();
    let entity = game.player_entity(player).unwrap();
    game.entity_mut(entity).insert(PlayerModifiers::default());
    let cost = ResourceAmount {
        resource: shop.gold,
        amount: 40,
    };
    let [by_gun, by_tower] = [gun, tower].map(|modifier| {
        let holder = ResearchHolder::Player;
        Production::add_research(&mut game, modifier, holder, Ticks::new(2), Some(cost))
    });
    let own_gun = Production::add_research(
        &mut game,
        gun,
        ResearchHolder::Producer,
        Ticks::new(2),
        Some(cost),
    );
    let [gunner, builder] = [(); 2].map(|()| Production::allocate_id(&mut game));
    for (id, x, research) in [(gunner, 10, by_gun), (builder, 20, by_tower)] {
        let queue = TrainQueue::default();
        shop.producer(
            &mut game,
            id,
            x,
            Team::new(0),
            Some(player),
            research,
            queue,
        );
    }
    let queued = |game: &Match, id| game.part::<TrainQueue>(id).entries().len();
    let gold = |game: &Match| game.player_resources(player).unwrap().amount(shop.gold);
    // Tick 0: `gun` joins and pays 40. Tick 1: `tower`, whose conflict is queued, is refused and
    // pays nothing. Ticks 2 and 3: `gun` held, `tower` is refused again; the gold stays at 60.
    Production::order_train(&mut game, gunner);
    game.step();
    assert_eq!((queued(&game, gunner), gold(&game)), (1, 60));
    Production::order_train(&mut game, builder);
    game.step();
    assert_eq!((queued(&game, builder), gold(&game)), (0, 60));
    game.step();
    assert!(game.player_modifiers_mut(player).unwrap().holds(gun));
    Production::order_train(&mut game, builder);
    game.step();
    assert_eq!((queued(&game, builder), gold(&game)), (0, 60));
    // A research of `gun` for the producer itself is refused while its player holds `tower`, as
    // the upgrade reads the player's modifiers and the unit's alike, so `gunned` would be withheld.
    game.player_modifiers_mut(player).unwrap().add(tower);
    let own_gunner = Production::allocate_id(&mut game);
    let queue = TrainQueue::default();
    shop.producer(
        &mut game,
        own_gunner,
        30,
        Team::new(0),
        Some(player),
        own_gun,
        queue,
    );
    Production::order_train(&mut game, own_gunner);
    game.step();
    assert_eq!((queued(&game, own_gunner), gold(&game)), (0, 60));
    // `gun` triggers the upgrade `tower` withholds, and `tower` withholds the one `gun` triggers;
    // `gunned` takes part in none.
    assert_eq!(upgrades.withholding(gun).collect::<Vec<_>>(), [tower]);
    assert_eq!(upgrades.withheld(gun).count(), 0);
    assert_eq!(upgrades.withheld(tower).collect::<Vec<_>>(), [gun]);
    assert_eq!(upgrades.withholding(tower).count(), 0);
    assert_eq!(
        upgrades
            .withholding(gunned)
            .chain(upgrades.withheld(gunned))
            .count(),
        0
    );
}

#[test]
fn a_fixture_loads_what_a_queue_holds_as_the_load_resolves_it() {
    // Loaded as a test loads an action, a research of `drill` held by its producer and a train of
    // the shop's grunt hold what the load's one book gives each: the research its modifier and
    // its holder, the train its unit type; a gather, which no queue holds, has no entry
    // (04-capabilities/production.md, What a queue holds is one book of a sum type).
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    Stats::load_modifier(
        &mut game,
        PackageIndex::MODE,
        "drill",
        &ModifierData::default(),
        None,
    );
    let drill = Stats::modifier(&game, PackageIndex::MODE, "drill").unwrap();
    let research = ResearchData {
        modifier: DeclaredName::new("drill").unwrap(),
        holder: ResearchHolder::Producer,
        requires: None,
    };
    let data = ActionData::of(Targeting::None, research);
    let action = Actions::load(&mut game, PackageIndex::MODE, "study", &data, None, 1).unwrap();
    let train = TrainData {
        unit_type: DeclaredName::new("grunt").unwrap(),
        requires: None,
        at_place: false,
    };
    let data = ActionData::of(Targeting::None, train);
    let drafted = Actions::load(&mut game, PackageIndex::MODE, "draft", &data, None, 1).unwrap();
    let spec = GatherSpec {
        resource: shop.gold,
        take: NonZeroU32::new(5).unwrap(),
        unit: NonZeroU32::new(5).unwrap(),
        bounce: Distance::new(Num::int(4)).unwrap(),
        deliver: Ticks::ZERO,
        bonus: None,
        regroup: Box::default(),
    };
    let all = Filter::of_release_relations(RelationSet::All);
    let gather = Production::add_gather(&mut game, spec, all, Num::ONE, Ticks::new(3));
    let researched = QueuedSpec::Research(ResearchSpec {
        modifier: drill,
        holder: ResearchHolder::Producer,
    });
    let trained = QueuedSpec::Train(TrainSpec {
        unit_type: shop.grunt,
        at_place: false,
    });
    let queued = game.resource::<ById<ActionId, QueuedSpec>>();
    assert_eq!(
        [action, drafted, gather].map(|action| queued.get(action).copied()),
        [Some(researched), Some(trained), None]
    );
    assert_eq!(
        (researched.research().is_some(), researched.train()),
        (true, None)
    );
    assert_eq!(
        (trained.train().is_some(), trained.research()),
        (true, None)
    );
    // A restored queue holds only what the book holds: one of the gather fails its check.
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        drafted,
        TrainQueue::default(),
    );
    let entity = game.unit_entity(barracks);
    let holds = |action| queue(action, &[3]).check(&game, entity);
    assert_eq!([action, drafted, gather].map(holds), [true, true, false]);
}
