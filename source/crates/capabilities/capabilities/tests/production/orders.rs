use bevy_ecs::observer::On;
use bevy_ecs::resource::Resource;
use bevy_ecs::system::ResMut;
use campfire_capabilities::Order;
use campfire_combat::Decay;
use campfire_declarations::ByIdBuilder;
use campfire_geometry::{Bounds, Grid};
use campfire_navigation::{Gait, Navigation, UnitNavigationData, UnpartedPairs, Walker};
use campfire_players::OrderUnits;
use campfire_sim::{EntityIndex, Position};
use campfire_units::{
    Deaths, ForcedMove, GroundPoint, Leaving, LivingSpawns, MapBook, RidersCalledOut, SeenBy,
    Surfaces,
};
use campfire_values::TeamSet;
use campfire_vision::Vision;

use super::*;
use crate::halves;

#[test]
fn a_cancel_refunds_what_its_entry_paid_and_a_cancelled_head_starts_the_next() {
    // Player 0 holds 0 gold; its barracks queues three trains of 4 ticks, pushed at tick 0, that
    // paid 10, 20 and 30 gold: the head is done at time 4.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let gold = ResourceId::new(0);
    Players::spawn(&mut game, 1, 1);
    let train = Production::add_train(&mut game, shop.grunt, Ticks::new(4), None);
    let queue = paid_queue(train, 4, &[10, 20, 30]);
    let player = PlayerSlot::new(0);
    let producer = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        producer,
        10,
        Team::new(1),
        Some(player),
        train,
        queue,
    );
    let held = |game: &mut Match| {
        let amount = game.player_resources(player).unwrap().amount(gold);
        (
            amount,
            game.part::<TrainQueue>(producer).entries().len(),
            shop.spawns(game).len(),
        )
    };
    let cancel = |place| ProductionDirective::CancelTrain { place };
    // Tick 0: the entry behind the head gives back its 20; the head keeps its time. Another
    // player's cancel, and one past the queue's end, do nothing, and each is dropped, the first
    // for no unit its player controls, the second by the producer for no entry there.
    Production::tick_ordering(&mut game, 0, producer, cancel(1));
    assert_eq!(held(&mut game), (20, 2, 0));
    assert_eq!(production_drops(&game), []);
    Production::tick_ordering(&mut game, 1, producer, cancel(0));
    let no_unit = [(None, ProductionDropCause::NoUnit, true)];
    assert_eq!(production_drops(&game), no_unit);
    Production::tick_ordering(&mut game, 0, producer, cancel(2));
    assert_eq!(held(&mut game), (20, 2, 0));
    let no_entry = [(Some(producer), ProductionDropCause::NoEntry, true)];
    assert_eq!(production_drops(&game), no_entry);
    // Tick 3: the head gives back its 10, and the last starts at time 3, to be done at time 7,
    // the end of tick 6, not at time 4.
    Production::tick_ordering(&mut game, 0, producer, cancel(0));
    assert_eq!(held(&mut game), (30, 1, 0));
    for tick in 4..=6 {
        assert_eq!(held(&mut game).2, 0, "tick {tick}");
        game.step();
    }
    assert_eq!(held(&mut game), (30, 0, 1));

    // A refund that would carry the amount past an `i64` refuses the cancel: the entry stays.
    let mut queue = TrainQueue::default();
    let queued = Queued {
        action: train,
        rank: Rank::FIRST,
        time: Ticks::new(4),
        paid: 1,
    };
    let ten = ResourceAmount {
        resource: gold,
        amount: 10,
    };
    queue.push(
        queued,
        &[ten],
        Tick::new(7),
        QueuePace::Own,
        &mut UnitDues::loose(),
    );
    game.insert_parts(producer, queue);
    let mut resources = game.player_resources_mut(player).unwrap();
    resources
        .try_gain(gold, i64::MAX - 35, GainKind::Script)
        .unwrap();
    Production::tick_ordering(&mut game, 0, producer, cancel(0));
    assert_eq!(held(&mut game), (i64::MAX - 5, 1, 1));
    let no_room = [(Some(producer), ProductionDropCause::NoRoom, true)];
    assert_eq!(production_drops(&game), no_room);
    // A cancel of a build finds no site in a barracks, and a rally of a grunt no rally to set.
    Production::tick_ordering(&mut game, 0, producer, ProductionDirective::CancelBuild);
    let no_site = [(Some(producer), ProductionDropCause::NoSite, true)];
    assert_eq!(production_drops(&game), no_site);
    let grunt = Shop::spawned(&mut game, shop.grunt)[0].id;
    let clear = ProductionDirective::Rally { target: None };
    Production::tick_ordering(&mut game, 0, grunt, clear);
    let no_rally = [(Some(grunt), ProductionDropCause::NoRally, true)];
    assert_eq!(production_drops(&game), no_rally);
    // An order to both, the producer made first: its rally clears, so the grunt's drop leaves
    // the order taken.
    let both = Order {
        units: OrderUnits::new(&[producer, grunt]).unwrap(),
        directive: clear.into(),
    };
    game.step_orders(player, &[both]);
    let taken = [(Some(grunt), ProductionDropCause::NoRally, false)];
    assert_eq!(production_drops(&game), taken);
}

#[test]
fn a_trained_unit_spawns_on_its_rally_points_side_of_its_producer_and_goes_there() {
    // Over 1 m cells from (−10, −10) to (10, 10), a barracks of a box 4 by 2 m at the origin
    // trains grunts of a half meter at once. A grunt spawns at the center of the open cell
    // nearest the point of the box nearest the rally point; a cell is open to it when its center
    // is at least 0.5 m from the box. A tie goes to the lower cell, row by row from (−10, −10).
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let bounds = Bounds::new([Num::int(-10); 2], [Num::int(10); 2]).unwrap();
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    MapBook::amend(&mut game, |_, map| map.bounds = bounds);
    Navigation::load_pathing(&mut game, Grid::new(Num::ONE, bounds).unwrap(), [walker]);
    let mut walkers = ByIdBuilder::default();
    walkers.set(shop.grunt, walker);
    walkers.build().load_into(&mut game);
    let train = Production::add_train(&mut game, shop.grunt, Ticks::ZERO, None);
    // A mob that leads two grunts, for the last case.
    let mob = Units::load_type(&mut game, TypeScope::Mode, "mob", &UnitTypeCore::default());
    let spawns = SpawnSpec {
        unit_types: [shop.grunt].into(),
        count: NonZeroU8::new(2).unwrap(),
        replace: Ticks::new(5),
        led: true,
    };
    Shop::give(&mut game, mob, spawns);
    let recruit = Production::add_train(&mut game, mob, Ticks::ZERO, None);
    let player = PlayerSlot::new(0);
    let producer = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        producer,
        0,
        Team::new(1),
        Some(player),
        train,
        TrainQueue::default(),
    );
    let body = BodyForm::new(
        BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap(),
        Layer::FIRST,
    )
    .at(Num::ZERO);
    game.insert_parts(producer, body);
    let half = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    let flag = Navigation::walker_at(&mut game, halves(0, 12))
        .team(Team::new(1))
        .body(half)
        .place(&mut game);
    let rally = |target| ProductionDirective::Rally {
        target: Some(target),
    };
    let point = |x: i64, z: i64| {
        RallyTarget::Point(GroundPoint {
            x: Num::int(x),
            z: Num::int(z),
        })
    };
    // Each case's rally order applies in Inputs, and the train ordered in Act spawns as the tick
    // ends: the spawn place, and where the grunt walks.
    // - East, (8, 0): the box's nearest point is (2, 0); the cells (2.5, ±0.5) are as near, the
    //   lower first. It walks to (8, 0).
    // - West, (−8, 0): (−2, 0), and (−2.5, −0.5). Past the bounds at x = −40, the point is taken
    //   to x = −10 first, which changes nothing here.
    // - A unit at (0, 6): (0, 1), and (−0.5, 1.5), of the two cells as near in the row. It walks
    //   to where the unit stands.
    // - None: at the open cell nearest the producer, outside its box, (−0.5, −1.5), of the cells as
    //   near the lower first, and it stands (04-capabilities/navigation.md, A spawn stands where it
    //   can walk).
    let cases = [
        (Some(point(8, 0)), halves(5, -1), Some(halves(16, 0))),
        (Some(point(-40, 0)), halves(-5, -1), Some(halves(-20, 0))),
        (
            Some(RallyTarget::Unit(flag)),
            halves(-1, 3),
            Some(halves(0, 12)),
        ),
        (None, halves(-1, -3), None),
    ];
    for (at, (target, place, walks)) in cases.into_iter().enumerate() {
        Production::tick_ordering(
            &mut game,
            0,
            producer,
            ProductionDirective::Rally { target },
        );
        Production::order_train(&mut game, producer);
        game.step();
        let spawned = Shop::spawned(&mut game, shop.grunt)[at];
        assert_eq!(spawned.position, place, "{target:?}");
        let entity = game.entity_of(spawned.id).unwrap();
        let destination = game.get::<Destination>(entity).unwrap().get();
        assert_eq!(destination, walks, "{target:?}");
    }

    // The clear keeps the producer's part, with no target, as each rally writes it in place.
    assert_eq!(*game.part::<Rally>(producer), Rally::new(None));
    // A unit that died rallies nothing: the grunt spawns at the open cell nearest its producer,
    // and stands.
    game.insert_parts(flag, Dead);
    Production::tick_ordering(&mut game, 0, producer, rally(RallyTarget::Unit(flag)));
    Production::order_train(&mut game, producer);
    game.step();
    let spawned = Shop::spawned(&mut game, shop.grunt)[4];
    assert_eq!(spawned.position, halves(-1, -3));

    // With a vision grid, a rally to a unit of team 0 at (0, 6) that the producer's team 1 does
    // not see is ignored: the dead flag stays its rally, and the grunt spawns at the open cell
    // nearest its producer.
    // Once team 1 sees it, the rally takes it, as the living flag's did.
    Vision::fog_grid(&mut game, 2);
    let watch = Navigation::walker_at(&mut game, halves(0, 12))
        .body(half)
        .place(&mut game);
    let team0 = TeamSet::of(Team::new(0));
    for (at, (seers, place)) in [
        (team0, halves(-1, -3)),
        (team0.with(Team::new(1)), halves(-1, 3)),
    ]
    .into_iter()
    .enumerate()
    {
        game.insert_parts(watch, SeenBy::new(seers));
        Production::tick_ordering(&mut game, 0, producer, rally(RallyTarget::Unit(watch)));
        let hidden = [(Some(producer), ProductionDropCause::Hidden, true)];
        let drops = production_drops(&game);
        assert_eq!(drops, if at == 0 { &hidden[..] } else { &[] }, "{seers:?}");
        Production::order_train(&mut game, producer);
        game.step();
        let spawned = Shop::spawned(&mut game, shop.grunt)[5 + at];
        assert_eq!(spawned.position, place, "{seers:?}");
    }

    // A gate at (0, −6), turned a quarter: its box spans x −1 to 1 and z −8 to −4, and its
    // frame's x lies along −z, so its exit is (0, −9) and its default rally point (0, −3). The
    // cells (±0.5, −9.5) and (±0.5, −8.5) are as near the exit, and the lowest, (−0.5, −9.5),
    // is 1.5 m from the box, so open. With no rally point set the grunt walks to the default
    // one; with one set, there.
    let gate = Production::allocate_id(&mut game);
    let at = SpawnAt {
        id: gate,
        unit_type: shop.gate,
        side: Allegiance {
            team: Team::new(1),
            owner: Some(player),
        },
        position: halves(0, -12),
        angle: Num::int(90),
        variation: None,
    };
    let slots = TimedSlots::new(ActionSlots::new([(train, SlotKind::new(0), Rank::new(1))]));
    Spawner::place_any(&mut game, at, (slots, TrainQueue::default()));
    let cases = [
        (None, Some(halves(0, -6))),
        (Some(point(8, 0)), Some(halves(16, 0))),
    ];
    for (at, (target, walks)) in cases.into_iter().enumerate() {
        Production::tick_ordering(&mut game, 0, gate, ProductionDirective::Rally { target });
        Production::order_train(&mut game, gate);
        game.step();
        let spawned = Shop::spawned(&mut game, shop.grunt)[7 + at];
        assert_eq!(spawned.position, halves(-1, -19), "{target:?}");
        let entity = game.entity_of(spawned.id).unwrap();
        let destination = game.get::<Destination>(entity).unwrap().get();
        assert_eq!(destination, walks, "{target:?}");
    }

    // A barracks of no body at (−6, 0) trains the mob and rallies to (−6, 8): each grunt walks
    // there, and the mob, which walks by them, has no walk of its own
    // (04-capabilities/production.md, A unit may lead its spawns).
    let yard = Production::allocate_id(&mut game);
    let queue = TrainQueue::default();
    shop.producer(
        &mut game,
        yard,
        -6,
        Team::new(1),
        Some(player),
        recruit,
        queue,
    );
    Production::tick_ordering(&mut game, 0, yard, rally(point(-6, 8)));
    Production::order_train(&mut game, yard);
    game.step();
    let leader = Shop::spawned(&mut game, mob)[0].id;
    let members: Vec<StableId> = game.part::<LivingSpawns>(leader).iter().copied().collect();
    assert_eq!(members.len(), 2);
    for member in members {
        let destination = game.part::<Destination>(member).get();
        assert_eq!(destination, Some(halves(-12, 16)), "{member:?}");
    }
    assert!(game.try_part::<Destination>(leader).is_none());
}

#[test]
fn a_trained_unit_leaves_through_its_team_at_once_and_reaches_its_crowded_rally_point() {
    // Over 1 m cells from (−12, −12) to (12, 12), a barracks of a box 4 by 2 m at the origin trains
    // grunts of a half meter, a meter a tick, one a tick from tick 1, rallying to (7, 0). Each
    // spawns at (2.5, −0.5), the open cell nearest the box's point nearest the rally point, where
    // an idle friend stands, and another beside it at (2.5, 0.5); six more stand round the rally
    // point. Each grunt leaves through its team's units, no push between them, until it overlaps
    // none or stands (04-capabilities/navigation.md, A new unit leaves its exit): the third and the
    // fourth, which spawn into the grunts before them, leave a tick longer. The friends at the exit
    // stay where they stood, and the grunts, which never stall, arrive in ticks 10, 9, 9 and 8, the
    // crowd at the rally point making room by its steps aside, each grunt braking behind a friend
    // until it clears its way (04-capabilities/navigation.md, A walker brakes behind a unit that
    // blocks it), and the later grunts stopping against the earlier ones
    // (04-capabilities/navigation.md, A crowded goal ends the walk), and the steps aside 2 deep at
    // most (04-capabilities/navigation.md, An idle friend steps aside).
    let run = |gait: Gait, weight: i64| {
        let mut game = ordering_match();
        let shop = Shop::place(&mut game);
        let bounds = Bounds::new([Num::int(-12); 2], [Num::int(12); 2]).unwrap();
        let walker = Walker {
            layer: Layer::FIRST,
            radius: Distance::new(Num::HALF).unwrap(),
            tramples: false,
            surfaces: Surfaces::FIRST,
        };
        MapBook::amend(&mut game, |_, map| map.bounds = bounds);
        Navigation::load_pathing(&mut game, Grid::new(Num::ONE, bounds).unwrap(), [walker]);
        let mut walkers = ByIdBuilder::default();
        walkers.set(shop.grunt, walker);
        walkers.build().load_into(&mut game);
        let navigation = UnitNavigationData::new(gait, Num::int(weight)).unwrap();
        Navigation::load_unit_navigation(&mut game, shop.grunt, navigation);
        let train = Production::add_train(&mut game, shop.grunt, Ticks::ZERO, None);
        let producer = Production::allocate_id(&mut game);
        let team = Team::new(1);
        let queue = TrainQueue::default();
        shop.producer(
            &mut game,
            producer,
            0,
            team,
            Some(PlayerSlot::new(0)),
            train,
            queue,
        );
        let body = BodyForm::new(
            BodyShape::box_sized([Num::int(4), Num::int(2)]).unwrap(),
            Layer::FIRST,
        )
        .at(Num::ZERO);
        game.insert_parts(producer, body);
        let half = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
        let crowd = [
            (5, -1),
            (5, 1),
            (13, -1),
            (13, 1),
            (15, -1),
            (15, 1),
            (17, -1),
            (17, 1),
        ];
        let crowd = crowd.map(|(x, z)| {
            Navigation::walker_at(&mut game, halves(x, z))
                .team(team)
                .body(half)
                .walks(Num::ONE, None)
                .place(&mut game)
        });
        let rally = RallyTarget::Point(GroundPoint {
            x: Num::int(7),
            z: Num::ZERO,
        });
        let target = Some(rally);
        Production::tick_ordering(
            &mut game,
            0,
            producer,
            ProductionDirective::Rally { target },
        );
        let mut leaving = Vec::new();
        let mut arrived = [None; 4];
        let mut unparted = Vec::new();
        for tick in 1..=40 {
            if tick <= 4 {
                Production::order_train(&mut game, producer);
            }
            game.step();
            unparted.push(game.resource::<UnpartedPairs>().get());
            let grunts = Shop::spawned(&mut game, shop.grunt);
            if tick <= 4 {
                let leaves = grunts
                    .iter()
                    .map(|grunt| game.part::<Leaving>(grunt.id).walks_out());
                leaving.push(leaves.collect::<Vec<_>>());
            }
            for (at, grunt) in grunts.iter().enumerate() {
                if arrived[at].is_none() && game.part::<Destination>(grunt.id).get().is_none() {
                    arrived[at] = Some(tick);
                }
            }
        }
        let leaves: Vec<bool> = (Shop::spawned(&mut game, shop.grunt).iter())
            .map(|grunt| game.part::<Leaving>(grunt.id).walks_out())
            .collect();
        let exit = [crowd[0], crowd[1]].map(|id| game.part::<Position>(id).get());
        (leaving, arrived, leaves, exit, unparted)
    };
    // Units that drive, of weight 4, as a war factory's, leave the same way and arrive in the same
    // ticks; no tick leaves a pair overlapping past the slack, as a walker brakes behind each
    // friend it moves aside (04-capabilities/navigation.md, A walker walks through the friends it
    // moves aside).
    let cases = [
        (
            Gait::Step,
            1,
            [vec![false, false, true], vec![false, false, false, true]],
            [10, 9, 9, 8],
            vec![],
        ),
        (
            Gait::Drive,
            4,
            [vec![false, false, true], vec![false, false, false, true]],
            [10, 9, 9, 8],
            vec![],
        ),
    ];
    for (gait, weight, later, ticks, deep) in cases {
        let (leaving, arrived, leaves, exit, unparted) = run(gait, weight);
        let unparted: Vec<(usize, usize)> = (1..)
            .zip(unparted)
            .filter(|&(_, count)| count > 0)
            .collect();
        assert_eq!(unparted, deep, "{gait:?}");
        let [third, fourth] = later;
        let firsts = [vec![true], vec![false, true]];
        let all_leaving = [firsts[0].clone(), firsts[1].clone(), third, fourth];
        assert_eq!(leaving, all_leaving, "{gait:?}");
        assert_eq!(arrived, ticks.map(Some), "{gait:?}");
        assert_eq!(leaves, [false; 4], "{gait:?}");
        assert_eq!(exit, [halves(5, -1), halves(5, 1)], "{gait:?}");
    }
}

#[test]
fn a_predicting_clients_train_reads_only_what_it_holds() {
    // The client predicts player 0's barracks, which rallies to a unit of team 1 it holds as the
    // server sent it, and trains grunts at once.
    Release::sync_held(&ORDERING, 6, |game| {
        let shop = Shop::place(game);
        let train = Production::add_train(game, shop.grunt, Ticks::ZERO, None);
        let producer = Production::allocate_id(game);
        let player = PlayerSlot::new(0);
        let queue = TrainQueue::default();
        shop.producer(game, producer, 0, Team::new(0), Some(player), train, queue);
        let form = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
        let flag = Navigation::walker_at(game, halves(0, 12))
            .team(Team::new(1))
            .body(form)
            .place(game);
        game.insert_parts(flag, Unpredicted);
        let rally = ProductionDirective::Rally {
            target: Some(RallyTarget::Unit(flag)),
        };
        Production::tick_ordering(game, 0, producer, rally);
        Production::order_train(game, producer);
    });
}

#[test]
fn a_sale_refunds_its_queue_at_once_then_its_refund_at_its_end_and_removes_it_with_no_death() {
    // The calls of a container's riders out, which interaction answers.
    #[derive(Resource, Default)]
    struct Called(usize);
    // Player 0 holds 0 gold; its barracks, which sells for 40 gold over 3 ticks, queues two
    // trains of 4 ticks that paid 10 and 20 gold.
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let gold = ResourceId::new(0);
    Players::spawn(&mut game, 1, 1);
    let sale = SellSpec {
        refund: Box::new([ResourceAmount {
            resource: gold,
            amount: 40,
        }]),
        time: Ticks::new(3),
    };
    Shop::give(&mut game, shop.barracks, sale);
    let train = Production::add_train(&mut game, shop.grunt, Ticks::new(4), None);
    let queue = paid_queue(train, 4, &[10, 20]);
    let player = PlayerSlot::new(0);
    let producer = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        producer,
        10,
        Team::new(1),
        Some(player),
        train,
        queue,
    );
    let held = |game: &Match| game.player_resources(player).unwrap().amount(gold);
    game.init_resource::<Called>();
    game.add_observer(
        |_: On<'_, '_, RidersCalledOut>, mut seen: ResMut<'_, Called>| {
            seen.0 += 1;
        },
    );
    let called = |game: &Match| game.resource::<Called>().0;
    // Tick 0: another player's sale does nothing. Tick 1: player 0's gives back the queue's 10
    // and 20 at once, and marks the barracks sold from tick 1 to tick 4, its tag `constructing`
    // on. Tick 2: a sale of a sold building does nothing.
    Production::tick_ordering(&mut game, 1, producer, ProductionDirective::Sell);
    assert_eq!(game.try_part::<Sold>(producer), None);
    let no_unit = [(None, ProductionDropCause::NoUnit, true)];
    assert_eq!(production_drops(&game), no_unit);
    Production::tick_ordering(&mut game, 0, producer, ProductionDirective::Sell);
    assert_eq!(production_drops(&game), []);
    let sold = Sold::new(Tick::new(1), Ticks::new(3));
    assert_eq!((sold.since(), sold.until()), (Tick::new(1), Tick::new(4)));
    assert_eq!(held(&game), 30);
    assert_eq!(game.try_part::<Sold>(producer), Some(&sold));
    assert!(game.part::<TrainQueue>(producer).entries().is_empty());
    let tags = StatusTags::from([Production::CONSTRUCTING]);
    assert_eq!(game.part::<StatusTags>(producer), &tags);
    // Its riders are called out to leave (04-capabilities/interaction.md, A sold container lets its
    // riders out).
    assert_eq!(called(&game), 1);
    Production::tick_ordering(&mut game, 0, producer, ProductionDirective::Sell);
    assert_eq!(game.try_part::<Sold>(producer), Some(&sold));
    let no_sale = |unit| [(Some(unit), ProductionDropCause::NoSale, true)];
    assert_eq!(production_drops(&game), no_sale(producer));
    // Tick 3 runs before the sale's end: the barracks stands. Tick 4 ends it: player 0 gets its
    // 40, and the barracks goes with no death.
    game.step();
    assert_eq!(
        (held(&game), game.try_part::<Sold>(producer)),
        (30, Some(&sold))
    );
    game.step();
    assert_eq!(held(&game), 70);
    assert_eq!(game.resource::<EntityIndex>().get(producer), None);
    assert!(game.resource::<Deaths>().is_empty());
    // Those still inside go by interaction's leave callback, with no second call.
    assert_eq!(called(&game), 1);

    // A dead building, and one of a type of no sale, sell nothing.
    let dead = Production::allocate_id(&mut game);
    let queue = TrainQueue::default();
    shop.producer(
        &mut game,
        dead,
        20,
        Team::new(1),
        Some(player),
        train,
        queue,
    );
    game.insert_parts(dead, Dead);
    Production::tick_ordering(&mut game, 0, dead, ProductionDirective::Sell);
    assert_eq!(game.try_part::<Sold>(dead), None);
    assert_eq!(production_drops(&game), no_sale(dead));
    let gate = Production::allocate_id(&mut game);
    let at = SpawnAt {
        id: gate,
        unit_type: shop.gate,
        side: Allegiance {
            team: Team::new(1),
            owner: Some(player),
        },
        position: Vec3::new(Num::int(-10), Num::ZERO, Num::ZERO),
        angle: Num::ZERO,
        variation: None,
    };
    Spawner::place_any(&mut game, at, ());
    Production::tick_ordering(&mut game, 0, gate, ProductionDirective::Sell);
    assert_eq!(game.try_part::<Sold>(gate), None);
    assert_eq!(production_drops(&game), no_sale(gate));

    // Two orders of one tick apply as they were sent (04-capabilities/control.md, One system
    // applies a capability's orders). Player 0 holds 70 gold. A sale, then a cancel of the head,
    // of a producer whose one entry paid 30: the sale gives the 30 back, and the cancel finds no
    // entry. A cancel, then a sale, of another: the cancel gives the 30 back, the sale sells an
    // empty queue, and nothing is dropped.
    let cancel = ProductionDirective::CancelTrain { place: 0 };
    let sell = ProductionDirective::Sell;
    for (x, orders, gold_after, dropped) in [
        (40, [sell, cancel], 100, true),
        (50, [cancel, sell], 130, false),
    ] {
        let twice = Production::allocate_id(&mut game);
        let queue = paid_queue(train, 4, &[30]);
        shop.producer(
            &mut game,
            twice,
            x,
            Team::new(1),
            Some(player),
            train,
            queue,
        );
        Production::give_orders(&mut game, 0, &orders.map(|order| (twice, order)));
        assert_eq!(held(&game), gold_after, "{orders:?}");
        assert!(game.try_part::<Sold>(twice).is_some(), "{orders:?}");
        assert!(game.part::<TrainQueue>(twice).entries().is_empty());
        let no_entry = [(Some(twice), ProductionDropCause::NoEntry, true)];
        let drops = production_drops(&game);
        assert_eq!(
            drops,
            if dropped { &no_entry[..] } else { &[] },
            "{orders:?}"
        );
    }

    // A queue's refund is a gain, which stops at the most an amount holds and leaves no entry
    // behind: at `i64::MAX` − 10 with an entry that paid 30, the sale's start empties the queue
    // and its player holds `i64::MAX` (04-capabilities/games.md, A gain stops at the most an
    // amount holds).
    let rich = Production::allocate_id(&mut game);
    let queue = paid_queue(train, 4, &[30]);
    shop.producer(
        &mut game,
        rich,
        30,
        Team::new(1),
        Some(player),
        train,
        queue,
    );
    let mut resources = game.player_resources_mut(player).unwrap();
    resources.gain(gold, i64::MAX - 10 - 130, GainKind::Script);
    assert_eq!(held(&game), i64::MAX - 10);
    Production::tick_ordering(&mut game, 0, rich, ProductionDirective::Sell);
    assert!(game.try_part::<Sold>(rich).is_some());
    assert!(game.part::<TrainQueue>(rich).entries().is_empty());
    assert_eq!(held(&game), i64::MAX);
}

#[test]
fn a_queue_s_money_follows_its_producer_out_of_the_match() {
    // Player 0 holds 40 gold, and four barracks of its own that died, their trains of 100 ticks
    // paid for: one of two entries of 30 whose corpse decays in tick 2, two of an entry of 30 and
    // of 20 that decay in tick 4, and one of an entry of 5 that stays as it died
    // (04-capabilities/production.md, A queue's money follows its producer out).
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    Players::spawn(&mut game, 1, 1);
    let player = PlayerSlot::new(0);
    let train = Production::add_train(&mut game, shop.grunt, Ticks::new(100), None);
    let mut resources = game.player_resources_mut(player).unwrap();
    resources.gain(shop.gold, 40, GainKind::Script);
    let corpse = |game: &mut Match, x: i64, paid: &[i64], decays: Option<u64>| {
        let id = Production::allocate_id(game);
        let queue = paid_queue(train, 100, paid);
        shop.producer(game, id, x, Team::new(1), Some(player), train, queue);
        match decays {
            Some(at) => game.insert_parts(id, (Dead, Decay { at: Tick::new(at) })),
            None => game.insert_parts(id, Dead),
        }
        id
    };
    let first = corpse(&mut game, 10, &[30, 30], Some(2));
    let pair = [(20, 30), (30, 20)].map(|(x, paid)| corpse(&mut game, x, &[paid], Some(4)));
    let stays = corpse(&mut game, 40, &[5], None);
    let entries = |game: &Match, id| {
        game.try_part::<TrainQueue>(id)
            .map(|queue| queue.entries().len())
    };
    // Ticks 0 and 1: the corpse stays, and its queue waits with what it paid.
    game.steps(2);
    assert_eq!((shop.gold(&game), entries(&game, first)), (40, Some(2)));
    // Tick 2: its decay removes it, and its player gains both entries' 30.
    game.step();
    assert_eq!((shop.gold(&game), entries(&game, first)), (100, None));
    game.step();
    assert_eq!(shop.gold(&game), 100);
    // Tick 4: two go in one batch, 30 + 20 = 50 back.
    game.step();
    assert_eq!(shop.gold(&game), 150);
    assert_eq!(pair.map(|id| entries(&game, id)), [None, None]);
    // The one that stays keeps its entry for the life it may live again.
    assert_eq!(entries(&game, stays), Some(1));
    // A gain stops at the most an amount holds: `i64::MAX` − 10 and an entry of 30 make
    // `i64::MAX`.
    let mut resources = game.player_resources_mut(player).unwrap();
    resources.gain(shop.gold, i64::MAX - 10 - 150, GainKind::Script);
    let last = corpse(&mut game, 50, &[30], Some(5));
    game.step();
    assert_eq!((shop.gold(&game), entries(&game, last)), (i64::MAX, None));
}

#[test]
fn a_unit_made_inside_its_producer_dashes_out_to_its_default_rally_point_then_walks_on() {
    // A gate of a box 4 by 2 m at the origin, its exit at its centre and its default rally point
    // 3 m along x: the grunt is made at the centre, dashes out through the box at its meter a
    // tick to (3, 0), there in tick 3, then walks to the rally point set, (6, 0)
    // (04-capabilities/production.md, A trained unit drives out of its producer).
    let mut game = ordering_match();
    let shop = Shop::place(&mut game);
    let frame = |x: i64| FramePoint::new([Num::int(x), Num::ZERO]);
    let mut spec = game
        .resource::<ById<UnitType, ProducerSpec>>()
        .get(shop.gate)
        .unwrap()
        .clone();
    spec.exit = frame(0);
    spec.rally = frame(3);
    Shop::regive(&mut game, shop.gate, spec);
    let train = Production::add_train(&mut game, shop.grunt, Ticks::ZERO, None);
    let gate = Production::allocate_id(&mut game);
    let at = SpawnAt {
        id: gate,
        unit_type: shop.gate,
        side: Allegiance {
            team: Team::new(1),
            owner: Some(PlayerSlot::new(0)),
        },
        position: Vec3::ZERO,
        angle: Num::ZERO,
        variation: None,
    };
    let slots = TimedSlots::new(ActionSlots::new([(train, SlotKind::new(0), Rank::new(1))]));
    Spawner::place_any(&mut game, at, (slots, TrainQueue::default()));
    let target = Some(RallyTarget::Point(GroundPoint::new(Num::int(6), Num::ZERO)));
    Production::tick_ordering(&mut game, 0, gate, ProductionDirective::Rally { target });
    Production::order_train(&mut game, gate);
    game.step();
    let made = Shop::spawned(&mut game, shop.grunt)[0].id;
    assert_eq!(game.part::<Position>(made).get(), Vec3::ZERO);
    assert_eq!(
        game.part::<Destination>(made).get(),
        Some(Vec3::from((6, 0, 0)))
    );
    for _ in 0..3 {
        game.step();
    }
    assert_eq!(game.part::<Position>(made).get(), Vec3::from((3, 0, 0)));
    assert!(game.try_part::<ForcedMove>(made).is_none());
    for _ in 0..3 {
        game.step();
    }
    assert_eq!(game.part::<Position>(made).get(), Vec3::from((6, 0, 0)));
}
