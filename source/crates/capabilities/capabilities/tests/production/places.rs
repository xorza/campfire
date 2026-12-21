use std::num::NonZeroI64;
use std::num::NonZeroU16;

use campfire_actions::ActionRange;
use campfire_airfields::{
    AimAlong, AirfieldData, AirfieldPlace, AirfieldSpec, ApproachData, FieldDock, HomeAt,
    RunwayData, Runways, Sortie, SortieSpec, StrandedLoss,
};
use campfire_codec::Toml;
use campfire_combat::internals::{Armed, TestWeapon};
use campfire_combat::{
    ClipRefill, ClipRule, ClipShots, Combat, DamageCause, OnDeath, Rate, WeaponDamage,
};
use campfire_names::{Filter, MatchNames};
use campfire_navigation::{FlightData, FlightRise, Navigation, WingsData};
use campfire_orders::OrdersDirective;
use campfire_projectiles::{Decoys, DecoysData, Projectiles};
use campfire_sim::MatchRate;
use campfire_sim::Position;
use campfire_sim::SnapshotError;
use campfire_units::{
    AimOffset, DriveSet, FlightGoal, ForcedMove, ForcedStep, GroundPoint, Life, Lifespan,
    Unfinished, UnitsWorld,
};
use campfire_values::{DamageKind, DeathKind, Relation, RelationSet};

use super::*;

/// A point of a producer's frame.
fn frame(x: i64, z: i64) -> FramePoint {
    FramePoint::new([Num::int(x), Num::int(z)]).unwrap()
}

/// The shop's barracks as a producer of two places, at (0, 4) and (0, −4) of its frame; its grunt
/// a winged flier at 8 m that climbs a meter a tick, airborne past 3 m, of a sortie that taxis
/// half a meter a tick and waits 2 ticks at a runway's start.
fn places(game: &mut Match, shop: Shop, idle: Option<Ticks>) {
    let at = [4, -4].map(|z| PlaceData {
        at: frame(0, z),
        angle: Num::ZERO,
        exit: None,
    });
    let production = ProducerSpec {
        queue: NonZeroU8::new(3).unwrap(),
        exit: None,
        rally: None,
        gathers: false,
        free: Box::new([]),
        places: Box::new(at),
        doors: None,
    };
    Shop::regive(game, shop.barracks, production);
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let wings = WingsData::new(Num::int(hz), Num::int(4)).unwrap();
    let flight =
        FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
    Navigation::load_flight(game, shop.grunt, flight.winged(wings));
    let sortie = SortieSpec {
        pause: Ticks::new(2),
        acceleration: ForcedStep::new(Num::ONE).unwrap(),
        taxi_step: ForcedStep::new(Num::HALF).unwrap(),
        idle,
        stranded: None,
        attack_drive: None,
        home_drive: false,
        aim_offset: None,
    };
    Shop::give(game, shop.grunt, sortie);
}

/// An airfield's section for the places of `places`: each waits at (2, 4) and (2, −4) for its one
/// runway from (4, 0) to (14, 0), whose approach is its end, 4 m up.
fn airfield_data() -> AirfieldData {
    AirfieldData {
        places: [4, -4]
            .map(|z| AirfieldPlace {
                prep: frame(2, z),
                runway: 0,
            })
            .into(),
        runways: vec![RunwayData {
            start: frame(4, 0),
            end: frame(14, 0),
        }],
        approach: ApproachData {
            height: Num::int(4),
            past: Num::ZERO,
        },
        heal: None,
        docks: None,
    }
}

/// The airfield `data` gives the shop's barracks, of two places.
fn airfield_of(data: &AirfieldData) -> AirfieldSpec {
    AirfieldSpec::of(data, 2, None).unwrap()
}

/// The places of `places` an airfield's, as `airfield_data` gives it.
fn airfield(game: &mut Match, shop: Shop, idle: Option<Ticks>) {
    places(game, shop, idle);
    Shop::give(game, shop.barracks, airfield_of(&airfield_data()));
}

/// A match of production, navigation and airfields.
fn sortie_match() -> (Match, Shop) {
    let mut game = shop_match_of(&[
        Capability::Stats,
        Capability::Production,
        Capability::Navigation,
        Capability::Airfields,
    ]);
    let shop = Shop::place(&mut game);
    (game, shop)
}

/// A match of production, navigation and airfields, with the shop's barracks an airfield whose
/// grunt goes home after `idle` ticks idle in the air.
fn idle_airfield_match(idle: Option<Ticks>) -> (Match, Shop) {
    let (mut game, shop) = sortie_match();
    airfield(&mut game, shop, idle);
    (game, shop)
}

/// A match of production, navigation and airfields, with the shop's barracks an airfield.
fn airfield_match() -> (Match, Shop) {
    idle_airfield_match(None)
}

#[test]
fn a_producer_of_places_makes_each_unit_at_a_free_one_and_its_next_waits_for_one() {
    // Three trains of no time at the barracks of two places, at x = 10: the first two are made in
    // tick 0 at the places, (10, 0, 4) and (10, 0, −4), and the third waits until the first dies
    // after tick 2, then is made at its place in tick 3 (04-capabilities/production.md, A jet holds
    // a place).
    let (mut game, shop) = airfield_match();
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0, 0, 0]),
    );
    let places = |game: &mut Match| {
        let spawned = Shop::spawned(game, shop.grunt);
        spawned
            .iter()
            .map(|spawn| (spawn.id, spawn.position))
            .collect::<Vec<_>>()
    };
    let at = |z: i32| Vec3::from((10, 0, z));
    for _ in 0..3 {
        game.step();
    }
    let made = places(&mut game);
    let [(first, _), (second, _)] = made[..] else {
        panic!("two units made: {made:?}");
    };
    assert_eq!(made, [(first, at(4)), (second, at(-4))]);
    let held = |game: &Match| game.part::<HeldPlaces>(barracks).clone();
    assert_eq!(
        (held(&game).holder(0), held(&game).holder(1)),
        (Some(first), Some(second))
    );
    assert_eq!(game.part::<MadeAt>(first), &MadeAt::of(barracks, 0));
    // A restored unit's place is one of its producer's two, which each read of it indexes; of a
    // unit that holds no places it is none, and of a producer that is gone any, as nothing reads
    // it.
    let gone = Production::allocate_id(&mut game);
    let entity = game.unit_entity(first);
    let restores = |producer, place| MadeAt::of(producer, place).check(&game, entity);
    assert_eq!(
        [(barracks, 1), (barracks, 2), (second, 0), (gone, 9)]
            .map(|(producer, place)| restores(producer, place)),
        [true, false, false, true]
    );
    game.insert_parts(first, Dead);
    game.step();
    let made = places(&mut game);
    assert_eq!(made.len(), 3);
    assert_eq!(made[2].1, at(4));
    assert_eq!(held(&game).holder(0), Some(made[2].0));
}

#[test]
fn a_unit_that_goes_with_no_death_frees_its_place() {
    // The barracks of two places, with three trains of no time: the first two are made in tick 0
    // and the third waits. The first's timed life ends with tick 1, so it goes with no death:
    // its place is free as tick 1 ends, and the third is made there in tick 2
    // (04-capabilities/production.md, A jet holds a place).
    let mut game = scripted_shop_match_of(&[
        Capability::Stats,
        Capability::Production,
        Capability::Navigation,
        Capability::Airfields,
    ]);
    let shop = Shop::place(&mut game);
    airfield(&mut game, shop, None);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    let waiting = queue(train, &[0, 0, 0]);
    shop.producer(&mut game, barracks, 10, Team::new(0), None, train, waiting);
    game.step();
    let made: Vec<StableId> = Shop::spawned(&mut game, shop.grunt)
        .iter()
        .map(|spawn| spawn.id)
        .collect();
    let [first, second] = made[..] else {
        panic!("two units made: {made:?}");
    };
    let holders = |game: &Match| {
        let held = game.part::<HeldPlaces>(barracks);
        [held.holder(0), held.holder(1)]
    };
    assert_eq!(holders(&game), [Some(first), Some(second)]);
    game.insert_parts(first, Lifespan::until(Tick::new(2)));
    game.step();
    assert_eq!(game.entity_of(first), None);
    assert_eq!(holders(&game), [None, Some(second)]);
    game.step();
    let made = Shop::spawned(&mut game, shop.grunt);
    let [_, third] = made[..] else {
        panic!("the third takes the first's place: {made:?}");
    };
    assert_eq!(third.position, Vec3::from((10, 0, 4)));
    assert_eq!(holders(&game), [Some(third.id), Some(second)]);
}

#[test]
fn a_captured_airfield_keeps_its_grounded_jets_and_lets_its_flying_ones_go() {
    // The barracks of two places, each of its own door, of no player, makes two jets by tick 2,
    // each as its door opened, parked; the second is then in the air. Player 1's team 1 takes the barracks: the parked jet takes its side and
    // keeps its place; the flying one keeps its side, of no player, and lets its place go, so a
    // step finds it no airfield of its team, and it holds none (04-capabilities/airfields.md, A
    // captured airfield keeps its grounded jets).
    let (mut game, shop) = airfield_match();
    let mut spec = (game
        .resource::<ById<UnitType, ProducerSpec>>()
        .get(shop.barracks))
    .unwrap()
    .clone();
    spec.doors = Some(DoorTimes {
        count: 2,
        ..ONE_DOOR
    });
    Shop::regive(&mut game, shop.barracks, spec);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    let waiting = queue(train, &[0, 0]);
    shop.producer(&mut game, barracks, 10, Team::new(0), None, train, waiting);
    for _ in 0..3 {
        game.step();
    }
    let made: Vec<StableId> = Shop::spawned(&mut game, shop.grunt)
        .iter()
        .map(|spawn| spawn.id)
        .collect();
    let [parked, flying] = made[..] else {
        panic!("two units made: {made:?}");
    };
    assert_eq!(game.part::<Sortie>(parked), &Sortie::Parked);
    game.insert_parts(flying, Sortie::Flying { idle_since: None });
    let field = game.entity_of(barracks).unwrap();
    let taker = PlayerSlot::new(1);
    game.change_side(field, Some(Owner::new(taker)), Team::new(1));
    let side = |game: &Match, id| {
        let owner = game.try_part::<Owner>(id).map(|owner| owner.player_slot());
        (*game.part::<Team>(id), owner)
    };
    let holders = |game: &Match| {
        let held = game.part::<HeldPlaces>(barracks);
        [held.holder(0), held.holder(1)]
    };
    assert_eq!(side(&game, parked), (Team::new(1), Some(taker)));
    assert_eq!(side(&game, flying), (Team::new(0), None));
    assert_eq!(holders(&game), [Some(parked), None]);
    // The flying jet's door, the second of the two, closes as its place frees; the parked one's
    // stays held.
    let doors =
        |game: &Match| [0, 1].map(|door| game.part::<Doors>(barracks).get(door).unwrap().held);
    assert_eq!(doors(&game), [true, false]);
    game.step();
    assert_eq!(holders(&game), [Some(parked), None]);
    assert_eq!(side(&game, flying), (Team::new(0), None));
}

#[test]
fn a_train_at_a_place_joins_its_queue_only_while_a_place_is_free_of_units_and_queued_trains() {
    // The barracks of two places trains at a place in 5 ticks: ordered in ticks 1 and 2, two
    // trains queue, one for each place; the third, ordered in tick 3, finds none free and is
    // refused, as Zero Hour reserves a place as the train queues (04-capabilities/production.md, A
    // train at a place reserves it as it queues).
    let (mut game, shop) = airfield_match();
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::new(5));
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        TrainQueue::default(),
    );
    let queued = |game: &Match| game.part::<TrainQueue>(barracks).entries().len();
    for count in [1, 2, 2] {
        Production::order_train(&mut game, barracks);
        game.step();
        assert_eq!(queued(&game), count);
    }
    // Both made, each holding its place: a fourth is refused while they live.
    while Shop::spawned(&mut game, shop.grunt).len() < 2 {
        game.step();
    }
    Production::order_train(&mut game, barracks);
    game.step();
    assert_eq!(queued(&game), 0);
    // One dies, and frees its place for the next.
    let first = game.part::<HeldPlaces>(barracks).holder(0).unwrap();
    game.insert_parts(first, Dead);
    game.step();
    Production::order_train(&mut game, barracks);
    game.step();
    assert_eq!(queued(&game), 1);
}

#[test]
fn a_jet_of_a_producer_of_no_runways_flies_from_its_place() {
    // The barracks of two places but no airfield makes a jet at (10, 0, 4) in tick 0; with no
    // runway to take off down, it is not parked but climbs its meter a tick from there, and keeps
    // its place, as its producer lives (04-capabilities/production.md, A jet holds a place).
    let (mut game, shop) = sortie_match();
    places(&mut game, shop, None);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0]),
    );
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    for _ in 0..3 {
        game.step();
    }
    // Idle in the air since it was made, as no order holds it.
    assert_eq!(
        game.part::<Sortie>(jet),
        &Sortie::Flying {
            idle_since: Some(Tick::new(1))
        }
    );
    assert_eq!(game.part::<FlightGoal>(jet), &FlightGoal::Height);
    assert_eq!(game.part::<Position>(jet).get().y, Num::int(3));
    assert_eq!(game.part::<HeldPlaces>(barracks).holder(0), Some(jet));
    assert_eq!(game.part::<MadeAt>(jet), &MadeAt::of(barracks, 0));
}

#[test]
fn jets_take_off_down_their_runway_one_at_a_time() {
    // Two jets made in tick 0 at the places (10, 0, 4) and (10, 0, −4), both ordered away in
    // tick 1. The first takes the runway: it taxis half a meter a tick to its prep point, 2 m
    // off, in 4 ticks, then to the runway's start at (14, 0, 0), √20 ≈ 4.47 m off, in 9; waits 2
    // ticks; rolls a meter a tick to the end at (24, 0, 0) in 10; and climbs from tick 27. The
    // second waits at its place until the first lets the runway go in tick 27, then goes as it
    // did, 26 ticks later (04-capabilities/airfields.md, A jet takes off and lands on its runway).
    let (mut game, shop) = airfield_match();
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0, 0]),
    );
    game.step();
    let jets: Vec<StableId> = Shop::spawned(&mut game, shop.grunt)
        .iter()
        .map(|spawn| spawn.id)
        .collect();
    for &jet in &jets {
        assert_eq!(game.part::<Sortie>(jet), &Sortie::Parked);
        assert_eq!(game.part::<FlightGoal>(jet), &FlightGoal::Ground);
        *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((80, 0, 0))));
    }
    let mut phases = vec![Vec::new(); jets.len()];
    let mut places = vec![Vec::new(); jets.len()];
    for tick in 1..60 {
        game.step();
        for (at, &jet) in jets.iter().enumerate() {
            let phase = mem::discriminant(game.part::<Sortie>(jet));
            if phases[at].last().is_none_or(|&(_, last)| last != phase) {
                phases[at].push((tick, phase));
            }
            places[at].push(game.part::<Position>(jet).get());
        }
    }
    let ticks = |at: usize| phases[at].iter().map(|&(tick, _)| tick).collect::<Vec<_>>();
    // Waiting, to the prep point, to the start, the pause, the roll, and the air.
    assert_eq!(ticks(0), [1, 2, 6, 15, 17, 27]);
    assert_eq!(ticks(1), [1, 27, 31, 40, 42, 52]);
    // The first stands at the runway's start in tick 14, and rolls a meter a tick from tick 17,
    // lifting by its climb of a meter a tick times (1 − d / 10)², d its distance to the end as the
    // tick starts, none at the start: at the end in tick 26, (1² + 2² + … + 9²) / 100 = 2.85 m up;
    // and a meter higher in tick 27, in the air; the second stands at its place until then
    // (04-capabilities/airfields.md, A jet takes off as a jet).
    let place = |at: usize, tick: usize| places[at][tick - 1];
    assert_eq!(place(0, 14), Vec3::from((14, 0, 0)));
    let lifted = |cm: i64| {
        Num::int(cm)
            .checked_div_int(100, Rounding::NearestEven)
            .unwrap()
    };
    assert_eq!(
        place(0, 26),
        Vec3::new(Num::int(24), lifted(285), Num::ZERO)
    );
    assert_eq!(
        place(0, 27),
        Vec3::new(Num::int(25), lifted(385), Num::ZERO)
    );
    assert_eq!(place(1, 26), Vec3::from((10, 0, -4)));
    assert_eq!(game.part::<Runways>(barracks).holder(0), None);
}

#[test]
fn a_jet_leaves_by_the_door_of_its_place_and_taxis_from_its_exit_to_its_place() {
    // The airfield's places made 2 m behind each, at (8, 0, 4) and (8, 0, −4), by two doors that
    // open in a tick, of no open or closing time, and two trains of no time. Done at time 1, the
    // first finds door 0 closed and leaves as it opened at time 2; the second, done then, opens
    // door 1 and leaves at time 3, each door held open while its place holds its jet. Each jet
    // taxis half a meter a tick to its place, then parks (04-capabilities/production.md, A
    // producer's door opens before its unit leaves; 04-capabilities/production.md, A hangar is a
    // jet's start).
    let (mut game, shop) = airfield_match();
    let mut spec = game
        .resource::<ById<UnitType, ProducerSpec>>()
        .get(shop.barracks)
        .unwrap()
        .clone();
    for (place, z) in spec.places.iter_mut().zip([4, -4]) {
        place.exit = Some(frame(-2, z));
    }
    spec.doors = Some(DoorTimes {
        count: 2,
        opening: Ticks::ONE,
        open: Ticks::ZERO,
        closing: Ticks::ZERO,
    });
    Shop::regive(&mut game, shop.barracks, spec);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0, 0]),
    );
    let made = |game: &mut Match| Shop::spawned(game, shop.grunt);
    game.step();
    assert!(made(&mut game).is_empty());
    game.step();
    let first = made(&mut game)[0].id;
    assert_eq!(made(&mut game)[0].position, Vec3::from((8, 0, 4)));
    assert_eq!(game.part::<Sortie>(first), &Sortie::BackToPlace);
    game.step();
    let second = made(&mut game)[1];
    assert_eq!(second.position, Vec3::from((8, 0, -4)));
    let door = |at, held| {
        Some(OpenedDoor {
            open_at: Tick::new(at),
            left: Tick::new(at),
            held,
        })
    };
    let doors = game.part::<Doors>(barracks);
    assert_eq!([doors.get(0), doors.get(1)], [door(2, true), door(3, true)]);
    let (phases, places) = phases(&mut game, second.id, 6);
    assert_eq!(phases, [(1, Sortie::BackToPlace), (5, Sortie::Parked)]);
    assert_eq!(places[3], Vec3::from((10, 0, -4)));
    assert_eq!(game.part::<Sortie>(first), &Sortie::Parked);
    assert_eq!(game.part::<Position>(first).get(), Vec3::from((10, 0, 4)));
    // Its door stays open while the first lives, and closes as it dies, in tick 9, which ends at
    // time 10.
    assert_eq!(game.part::<Doors>(barracks).get(0), door(2, true));
    game.insert_parts(first, Dead);
    game.step();
    let closed = OpenedDoor {
        left: Tick::new(10),
        ..door(2, false).unwrap()
    };
    assert_eq!(game.part::<Doors>(barracks).get(0), Some(closed));
}

#[test]
fn a_door_of_two_places_stays_open_while_either_holds_a_unit_and_a_train_off_places_uses_none() {
    // The airfield's two places share its one door, which opens in a tick, of no open or closing
    // time. A train of no place, as a helicopter of Zero Hour's helipad, leaves at once by no door;
    // the two jets each hold the door open, which closes only once both died
    // (04-capabilities/production.md, A producer's door opens before its unit leaves).
    let (mut game, shop) = airfield_match();
    let mut spec = game
        .resource::<ById<UnitType, ProducerSpec>>()
        .get(shop.barracks)
        .unwrap()
        .clone();
    spec.doors = Some(DoorTimes {
        count: 1,
        opening: Ticks::ONE,
        open: Ticks::ZERO,
        closing: Ticks::ZERO,
    });
    Shop::regive(&mut game, shop.barracks, spec);
    let plain = Production::add_train(&mut game, shop.grunt, Ticks::ZERO, None);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(plain, &[0]),
    );
    game.step();
    assert_eq!(Shop::spawned(&mut game, shop.grunt).len(), 1);
    assert_eq!(game.part::<Doors>(barracks).get(0), None);
    for _ in 0..2 {
        Production::order_train(&mut game, barracks);
        game.step();
    }
    while Shop::spawned(&mut game, shop.grunt).len() < 3 {
        game.step();
    }
    let held = |game: &Match| game.part::<Doors>(barracks).get(0).unwrap().held;
    assert!(held(&game));
    let jets = game.part::<HeldPlaces>(barracks).clone();
    let [first, second] = [0, 1].map(|place| jets.holder(place).unwrap());
    game.insert_parts(first, Dead);
    game.step();
    assert!(held(&game));
    game.insert_parts(second, Dead);
    game.step();
    assert!(!held(&game));
}

#[test]
fn a_jet_rolls_from_a_stop_lifts_by_the_runway_left_and_climbs_out_to_its_approach() {
    // The airfield's approach 4 m up and half the runway's 10 m past its end, at (29, 0, 0); the
    // jet's roll gains a quarter meter a tick to its meter. Paused from tick 15, it rolls from
    // tick 17, 0.25, 0.5, 0.75 m, then a meter a tick: past the end at (24, 0, 0) in tick 28, at
    // 24.5, so it lets the runway go in tick 29; at the approach in tick 33, and in the air in
    // tick 34 (04-capabilities/airfields.md, A jet takes off as a jet).
    let (mut game, shop) = idle_airfield_match(Some(Ticks::new(10)));
    let mut sortie = *game
        .resource::<ById<UnitType, SortieSpec>>()
        .get(shop.grunt)
        .unwrap();
    let quarter = ForcedStep::new(Num::QUARTER).unwrap();
    sortie.acceleration = quarter;
    Shop::regive(&mut game, shop.grunt, sortie);
    let mut airfield = airfield_data();
    airfield.approach.past = Num::HALF;
    Shop::regive(&mut game, shop.barracks, airfield_of(&airfield));
    let jet = parked_jet(&mut game, shop);
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((80, 0, 0))));
    let barracks = game.part::<MadeAt>(jet).producer();
    let mut held = Vec::new();
    let (phases, places) = {
        let mut phases: Vec<(u64, Sortie)> = Vec::new();
        let mut places = Vec::new();
        for tick in 1..=34 {
            game.step();
            let sortie = *game.part::<Sortie>(jet);
            if phases
                .last()
                .is_none_or(|&(_, last)| mem::discriminant(&last) != mem::discriminant(&sortie))
            {
                phases.push((tick, sortie));
            }
            places.push(game.part::<Position>(jet).get());
            held.push(game.part::<Runways>(barracks).holder(0).is_some());
        }
        (phases, places)
    };
    let ticks: Vec<u64> = phases.iter().map(|&(tick, _)| tick).collect();
    assert_eq!(ticks, [1, 2, 6, 15, 17, 34]);
    assert_eq!(phases[4].1, Sortie::Roll { step: quarter });
    let place = |tick: usize| places[tick - 1];
    let x = |tick: usize| place(tick).x;
    assert_eq!(
        [17, 18, 19, 20, 28, 33].map(x),
        [
            Num::int(14) + Num::QUARTER,
            Num::int(14) + Num::HALF + Num::QUARTER,
            Num::int(15) + Num::HALF,
            Num::int(16) + Num::HALF,
            Num::int(24) + Num::HALF,
            Num::int(29),
        ]
    );
    assert_eq!((held[27], held[28]), (true, false));
    // Each tick it lifts by its climb of a meter times (1 − d / 10)², d its distance to the end as
    // the tick starts: none at the start in tick 17, and 0.025² in tick 18; by tick 28 the sum of
    // (0.025, 0.075, 0.15, 0.25, …, 0.95)², 3.32875 m, each share rounded to 2⁻²⁴, so within 11
    // of those; its 0.95² in tick 29 reaches the approach's 4 m, which it holds to the approach.
    assert_eq!(place(17).y, Num::ZERO);
    assert_eq!(
        place(18).y,
        Num::int(1)
            .checked_div_int(1600, Rounding::NearestEven)
            .unwrap()
    );
    let sum = Num::int(332_875)
        .checked_div_int(100_000, Rounding::NearestEven)
        .unwrap();
    assert!((place(28).y - sum).to_bits().abs() <= 11, "{}", place(28).y);
    assert_eq!([29, 33].map(|tick| place(tick).y), [Num::int(4); 2]);
    assert_eq!(game.part::<FlightGoal>(jet), &FlightGoal::Height);
    // Idle at its goal, it flies home to the same approach, from which it lands.
    while game.part::<Sortie>(jet) != &Sortie::Home {
        game.step();
    }
    assert_eq!(
        game.part::<Destination>(jet).get(),
        Some(Vec3::from((29, 0, 0)))
    );
}

/// How a unit ends: by its death, or out of the match with none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Dies,
    Leaves,
}

#[test]
fn a_jet_that_dies_or_leaves_on_its_runway_lets_it_go() {
    // The two jets of `jets_take_off_down_their_runway_one_at_a_time`; the first rolls, holding
    // the runway, through tick 19, and then dies as tick 20 starts, or leaves the match with no
    // death, as a unit whose timed life ended does. Either way the second takes the runway in
    // tick 20, 18 ticks after the first took it in tick 2, and goes as the first did, 18 ticks
    // later, where it took the runway in tick 27 as the first lived (04-capabilities/airfields.md,
    // A jet takes off and lands on its runway).
    for end in [End::Dies, End::Leaves] {
        let (mut game, shop) = airfield_match();
        let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
        let barracks = Production::allocate_id(&mut game);
        shop.producer(
            &mut game,
            barracks,
            10,
            Team::new(0),
            None,
            train,
            queue(train, &[0, 0]),
        );
        game.step();
        let jets: Vec<StableId> = Shop::spawned(&mut game, shop.grunt)
            .iter()
            .map(|spawn| spawn.id)
            .collect();
        let [first, second] = jets[..] else {
            panic!("two jets made: {jets:?}");
        };
        for jet in [first, second] {
            *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((80, 0, 0))));
        }
        for _ in 1..20 {
            game.step();
        }
        assert!(matches!(game.part::<Sortie>(first), Sortie::Roll { .. }));
        assert_eq!(game.part::<Runways>(barracks).holder(0), Some(first));
        match end {
            End::Dies => game.insert_parts(first, Dead),
            End::Leaves => {
                let entity = game.unit_entity(first);
                game.remove_units(&[entity]);
                assert_eq!(game.part::<Runways>(barracks).holder(0), None);
            }
        }
        let (phases, _) = phases(&mut game, second, 40);
        let ticks: Vec<u64> = phases.iter().map(|&(tick, _)| tick + 19).collect();
        // To the prep point, to the start, the pause, the roll, and the air.
        assert_eq!(ticks, [20, 24, 33, 35, 45], "{end:?}");
        assert_eq!(phases[0].1, Sortie::ToPrep, "{end:?}");
    }
}

#[test]
fn a_restore_refuses_a_runway_held_by_a_unit_that_is_gone() {
    // An airfield whose first runway its jet holds as it rolls restores; one whose runway names
    // a unit the match does not hold, or the airfield itself, which flies no sortie, does not.
    let (mut game, shop) = airfield_match();
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    let waiting = queue(train, &[0]);
    shop.producer(&mut game, barracks, 10, Team::new(0), None, train, waiting);
    game.step();
    let [jet] = Shop::spawned(&mut game, shop.grunt)[..] else {
        panic!("one jet made");
    };
    *game.part_mut::<Destination>(jet.id) = Destination::to(Some(Vec3::from((80, 0, 0))));
    for _ in 1..20 {
        game.step();
    }
    let held = game.part::<Runways>(barracks).clone();
    assert_eq!(held, Runways::of([Some(jet.id)]));
    let fresh = || {
        let (mut fresh, shop) = airfield_match();
        Production::add_train_at_place(&mut fresh, shop.grunt, Ticks::ZERO);
        fresh
    };
    Release::restore_into(&game, &mut fresh());
    let gone = Production::allocate_id(&mut game);
    let entity = game.unit_entity(barracks);
    for holder in [gone, barracks] {
        game.entity_mut(entity).insert(Runways::of([Some(holder)]));
        let refused = SnapshotError::Invalid {
            ty: Runways::NAME,
            id: Some(barracks),
        };
        assert_eq!(
            Release::refusal_into(&game, &mut fresh()),
            Some(refused),
            "{holder:?}"
        );
    }
}

/// The first tick of each of the phases `jet` of `game` steps through in `ticks` ticks from the
/// next, with the phase, and its place at each tick, the first at index 0.
fn phases(game: &mut Match, jet: StableId, ticks: u64) -> (Vec<(u64, Sortie)>, Vec<Vec3>) {
    let mut phases: Vec<(u64, Sortie)> = Vec::new();
    let mut places = Vec::new();
    for tick in 1..=ticks {
        game.step();
        let sortie = *game.part::<Sortie>(jet);
        let new = phases
            .last()
            .is_none_or(|&(_, last)| mem::discriminant(&last) != mem::discriminant(&sortie));
        if new {
            phases.push((tick, sortie));
        }
        places.push(game.part::<Position>(jet).get());
    }
    (phases, places)
}

#[test]
fn an_idle_jet_flies_home_lands_and_taxis_back_to_its_place() {
    // A jet sent to (40, 0, 0) takes off as the first of `jets_take_off_down_their_runway_one_at_a_
    // time` does, arrives within its 4 m of its goal in tick 39, stands idle in the air its 10
    // ticks and goes home in tick 49: to its approach, at the runway's end, (24, 0, 0), as the
    // test's airfield places it. It arrives within its 4 m in tick 64, 16 m back, and sinks toward
    // the approach's 4 m from tick 65, 7 m up, a meter a tick, there after tick 68; it takes the
    // runway in tick 69 and glides to the end at its least speed of a meter a tick, sinking its
    // 4 m, on the ground at the end in tick 72; it rolls to the start in tick 82, lets it go and
    // taxis back to its place, parked in tick 96 (04-capabilities/airfields.md, A jet goes home;
    // 04-capabilities/airfields.md, A jet takes off as a jet; 04-capabilities/airfields.md, A jet
    // glides in from its approach's height).
    let (mut game, shop) = idle_airfield_match(Some(Ticks::new(10)));
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0]),
    );
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((40, 0, 0))));
    let (phases, places) = phases(&mut game, jet, 100);
    let ticks: Vec<u64> = phases.iter().map(|&(tick, _)| tick).collect();
    assert_eq!(ticks, [1, 2, 6, 15, 17, 27, 49, 65, 69, 73, 83, 92, 96]);
    assert_eq!(phases[6].1, Sortie::Home);
    assert_eq!(phases[12].1, Sortie::Parked);
    let place = |tick: usize| places[tick - 1];
    assert_eq!(place(68).y, Num::int(4));
    assert_eq!(place(72), Vec3::from((24, 0, 0)));
    assert_eq!(place(82), Vec3::from((14, 0, 0)));
    assert_eq!(place(96), Vec3::from((10, 0, 4)));
    assert_eq!(game.part::<Destination>(jet).get(), None);
    assert_eq!(game.part::<Runways>(barracks).holder(0), None);
    assert_eq!(game.part::<FlightGoal>(jet), &FlightGoal::Ground);
}

#[test]
fn an_empty_jet_flies_home_and_reloads_its_clip_at_its_place() {
    // A jet of a clip of 2 that refills at home in 20 ticks, ordered to attack a dummy at (50, 0,
    // 0): it takes off as an idle one does, fires its 2 shots, for 5 each, in ticks 47 and 50, and
    // goes home empty in tick 52, its order dropped. It lands and taxis back to its place by tick
    // 103, and reloads both shots in 20 ticks, its first back after 10, half the time, its second
    // at the end, then stands parked, as no order takes it away. Its decoys, spent as it takes off,
    // come back as its reload starts, in tick 103 (04-capabilities/airfields.md, A jet goes home;
    // 04-capabilities/combat.md, A clip may reload at home; 04-capabilities/actions.md, A type may
    // throw decoys). It drives by its attack's locomotor from the tick after it takes to the air,
    // the first it aims there, in tick 28, through its last aim, in tick 52, and the 2 ticks after,
    // its persist of 3 with its last, the attack's winning over the way home's, and then by its way
    // home's until it glides in, in tick 76 (04-capabilities/navigation.md, A mover may drive by
    // its sortie's locomotor). Shots at it aim 20 m behind it as long as it aims and the 4 ticks
    // after, its persist of 5 with its last, through tick 56 (04-capabilities/combat.md, A shot at
    // an attacking jet aims behind it).
    let mut game = shop_match_of(&[
        Capability::Stats,
        Capability::Combat,
        Capability::Orders,
        Capability::Production,
        Capability::Navigation,
        Capability::Airfields,
        Capability::Projectiles,
    ]);
    Combat::load_weapon_stats(&mut game);
    let shop = Shop::place(&mut game);
    airfield(&mut game, shop, None);
    let sorties = game.resource::<ById<UnitType, SortieSpec>>();
    let spec = SortieSpec {
        attack_drive: Some(Ticks::new(3)),
        home_drive: true,
        aim_offset: Some(AimAlong {
            along: Num::int(-20),
            persist: Ticks::new(5),
        }),
        ..*sorties.get(shop.grunt).unwrap()
    };
    Shop::regive(&mut game, shop.grunt, spec);
    let aim = game
        .resource::<MatchNames>()
        .resolve_filter(&FilterData::parse("enemies").unwrap())
        .unwrap();
    let weapon = TestWeapon {
        rate: Rate::period([Ticks::new(3)]),
        damage: WeaponDamage::amount([Num::int(5)]),
        aim_deg: Some(Num::int(30)),
        clip: Some(ClipRule {
            shots: NonZeroU16::new(2).unwrap(),
            reload: Ticks::new(20),
            refill: ClipRefill::Home,
        }),
        ..TestWeapon::new(aim, ActionRange::meters(Num::int(6)), Ticks::new(1))
    };
    let action = Combat::add_weapon(&mut game, weapon);
    let slots = ActionSlots::new([(action, SlotKind::new(0), Rank::new(1))]);
    Shop::give(&mut game, shop.grunt, slots);
    let decoy = Units::load_type(
        &mut game,
        TypeScope::Mode,
        "decoy",
        &UnitTypeCore::default(),
    );
    let decoys = Toml::parse::<DecoysData>(
        "unit = \"decoy\"\nlife_ms = 400\nvolley = 2\nvolleys = 2\nevery_ms = 300\nchance = \
         \"1\"\ndelay_ms = 100\nfools = \"all\"",
    )
    .unwrap();
    Projectiles::give_decoys(&mut game, shop.grunt, decoy, &decoys);
    let dummy = Armed {
        life: Num::int(100),
        on_death: OnDeath::Despawn,
        arms: None,
    }
    .load(&mut game);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(&mut game);
    shop.producer(
        &mut game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0]),
    );
    let target = Spawn::of(dummy, (50, 0, 0))
        .team(Team::new(1))
        .place(&mut game);
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    Combat::attack(&mut game, jet, target);
    Projectiles::spend_decoys(&mut game, jet);
    let mut fired = Vec::new();
    let mut phases: Vec<(u64, Sortie)> = Vec::new();
    let mut drives: Vec<(u64, DriveSet)> = Vec::new();
    let mut offsets: Vec<(u64, AimOffset)> = Vec::new();
    let mut refilled = None;
    for tick in 1..140 {
        game.step();
        let drive = DriveSet::of(Some(game.part::<StatusTags>(jet)));
        if drives.last().is_none_or(|&(_, last)| last != drive) {
            drives.push((tick, drive));
        }
        let offset = *game.part::<AimOffset>(jet);
        if offsets.last().is_none_or(|&(_, last)| last != offset) {
            offsets.push((tick, offset));
        }
        let spent = game.part::<Decoys>(jet).spent();
        if refilled.is_none() && !spent {
            refilled = Some(tick);
        }
        let sortie = *game.part::<Sortie>(jet);
        let new = phases
            .last()
            .is_none_or(|&(_, last)| mem::discriminant(&last) != mem::discriminant(&sortie));
        if new {
            phases.push((tick, sortie));
        }
        fired.push(game.part::<ClipShots>(jet).fired(action));
    }
    let ticks: Vec<u64> = phases.iter().map(|&(tick, _)| tick).collect();
    assert_eq!(
        ticks,
        [1, 2, 6, 15, 17, 27, 52, 72, 76, 80, 90, 99, 103, 123]
    );
    assert_eq!(
        phases[12].1,
        Sortie::Reload {
            from: Tick::new(103),
            until: Tick::new(123)
        }
    );
    let fired_at = |tick: usize| fired[tick - 1];
    assert_eq!(
        [47, 48, 51, 112, 113, 122, 123].map(fired_at),
        [0, 1, 2, 2, 1, 1, 0]
    );
    assert_eq!(Stats::health(&game, target), 90);
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Parked);
    assert_eq!(refilled, Some(103));
    assert_eq!(
        drives,
        [
            (1, DriveSet::Normal),
            (28, DriveSet::Attack),
            (55, DriveSet::Home),
            (76, DriveSet::Normal),
        ]
    );
    assert_eq!(
        offsets,
        [
            (1, AimOffset::NONE),
            (28, AimOffset::along(Num::int(-20))),
            (57, AimOffset::NONE),
        ]
    );
}

#[test]
fn a_jet_whose_airfield_is_gone_goes_home_to_another_of_a_team_it_regards_as_friendly() {
    // A jet of team 0's airfield at x = 10 takes off as an idle one does; its airfield dies in tick
    // 30, so it takes the free place 0 of the built airfield of team 1, which team 0 regards as
    // friendly, at x = −30, and, as it goes home after its idle time, lands and parks there
    // (04-capabilities/airfields.md, A jet goes home). Its team's airfields at x = 20 and 25,
    // nearer, stand unfinished and sold, which no jet takes as its home, as Zero Hour's
    // `findSuitableAirfield` refuses them, and team 2's at x = −15, nearer still, regards team 0 as
    // friendly but is not regarded so, as the filter of `ALLOW_ALLIES` asks how the jet regards it.
    let (mut game, shop) = idle_airfield_match(Some(Ticks::new(10)));
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let [first, second, site, sold, foe] = [(); 5].map(|()| Production::allocate_id(&mut game));
    let [ours, ally, other] = [0, 1, 2].map(Team::new);
    for (id, x, team, places) in [
        (first, 10, ours, &[0][..]),
        (second, -30, ally, &[]),
        (site, 20, ours, &[]),
        (sold, 25, ours, &[]),
        (foe, -15, other, &[]),
    ] {
        shop.producer(&mut game, id, x, team, None, train, queue(train, places));
    }
    game.relations_mut().regard(ours, ally, Relation::Friendly);
    game.relations_mut().regard(other, ours, Relation::Friendly);
    game.insert_parts(site, Unfinished);
    game.insert_parts(sold, Sold::new(Tick::new(0), Ticks::new(1000)));
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((40, 0, 0))));
    for _ in 1..30 {
        game.step();
    }
    game.insert_parts(first, Dead);
    let (phases, _) = phases(&mut game, jet, 370);
    let tick = |phase: Sortie| {
        let found = phases
            .iter()
            .find(|&&(_, found)| mem::discriminant(&found) == mem::discriminant(&phase));
        found.map(|&(tick, _)| tick + 29)
    };
    // It goes home in tick 49 as the idle jet does, and from the runway's end to its place takes
    // the idle jet's 23 ticks, from tick 70 to 93, as both airfields' frames are alike.
    assert_eq!(tick(Sortie::Home), Some(49));
    let landed = tick(Sortie::Landing).expect("the jet lands");
    assert_eq!(tick(Sortie::Parked), Some(landed + 23));
    assert_eq!(game.part::<MadeAt>(jet), &MadeAt::of(second, 0));
    assert_eq!(game.part::<HeldPlaces>(second).holder(0), Some(jet));
    assert_eq!(game.part::<Position>(jet).get(), Vec3::from((-30, 0, 4)));
}

/// A match of stats, combat, orders, production, navigation and airfields, with the shop's
/// barracks an airfield that heals `heal` life a tick, and its grunt a jet of twice a second's
/// ticks of life, 60 at 30 ticks a second, that goes home after `idle` ticks idle and stranded
/// loses half its life a second, 1 a tick; and that life.
fn kept_airfield_match(heal: Option<i64>, idle: Option<Ticks>) -> (Match, Shop, i64) {
    let mut game = shop_match_of(&[
        Capability::Stats,
        Capability::Combat,
        Capability::Orders,
        Capability::Production,
        Capability::Navigation,
        Capability::Airfields,
    ]);
    Combat::load_weapon_stats(&mut game);
    let shop = Shop::place(&mut game);
    airfield(&mut game, shop, idle);
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let mut airfield = airfield_data();
    airfield.heal = heal.map(|heal| Num::int(heal * hz));
    // One that heals docks its allies (04-capabilities/airfields.md, A hurt aircraft lands at its
    // airfield to heal).
    let docks = heal.map(|_| Filter::of_match_relations(&game, RelationSet::Allies));
    let spec = AirfieldSpec::of(&airfield, 2, docks).unwrap();
    Shop::regive(&mut game, shop.barracks, spec);
    let mut sortie = *game
        .resource::<ById<UnitType, SortieSpec>>()
        .get(shop.grunt)
        .unwrap();
    sortie.stranded = Some(StrandedLoss {
        share: Num::HALF,
        kind: DamageKind::new(0),
    });
    Shop::regive(&mut game, shop.grunt, sortie);
    Armed {
        life: Num::int(2 * hz),
        on_death: OnDeath::Despawn,
        arms: None,
    }
    .give(&mut game, shop.grunt);
    (game, shop, 2 * hz)
}

/// How an airfield ends: by its death, by its sale's start, or out of the match with neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FieldEnd {
    Dies,
    Sold,
    Leaves,
}

#[test]
fn an_airfield_heals_the_jets_that_rest_at_it_and_kills_them_as_it_ends() {
    // Two jets parked at an airfield that heals 2 life a tick. The first, dealt 9 of its 60 in tick
    // 1, heals from tick 2, as the airfield sees its loss the tick after, to 53, 55, 57, 59 and its
    // whole 60 in tick 6, then no more. The second, ordered away in tick 1, is in the air by tick
    // 27. After tick 30 the airfield dies, or its sale starts, as `BuildAssistant::sellObject`
    // kills what is parked, and it kills the first, parked, in tick 31; or it leaves the match
    // with no death, and kills the first as it goes. The deaths find the first in the tick after
    // its life went, but not the second, which flies (04-capabilities/airfields.md, A jet goes
    // home).
    for end in [FieldEnd::Dies, FieldEnd::Sold, FieldEnd::Leaves] {
        let (mut game, shop, life) = kept_airfield_match(Some(2), None);
        let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
        let barracks = Production::allocate_id(&mut game);
        shop.producer(
            &mut game,
            barracks,
            10,
            Team::new(0),
            None,
            train,
            queue(train, &[0, 0]),
        );
        game.step();
        let jets: Vec<StableId> = Shop::spawned(&mut game, shop.grunt)
            .iter()
            .map(|spawn| spawn.id)
            .collect();
        let [first, second] = jets[..] else {
            panic!("two jets made: {jets:?}");
        };
        assert_eq!(Stats::health(&game, first), life);
        Combat::damage(
            &mut game,
            None,
            first,
            9,
            DamageCause::Effect {
                death: DeathKind::FIRST,
                allegiance: None,
            },
        );
        *game.part_mut::<Destination>(second) = Destination::to(Some(Vec3::from((80, 0, 0))));
        let mut healths = Vec::new();
        for _ in 1..=7 {
            game.step();
            healths.push(Stats::health(&game, first));
        }
        assert_eq!(healths, [51, 53, 55, 57, 59, 60, 60]);
        for _ in 8..=30 {
            game.step();
        }
        assert_eq!(game.part::<Sortie>(first), &Sortie::Parked);
        assert!(game.part::<Sortie>(second).flies());
        match end {
            FieldEnd::Dies => {
                game.insert_parts(barracks, Dead);
                game.step();
            }
            FieldEnd::Sold => {
                game.insert_parts(barracks, Sold::new(Tick::new(31), Ticks::new(100)));
                game.step();
            }
            FieldEnd::Leaves => {
                let entity = game.unit_entity(barracks);
                game.remove_units(&[entity]);
                assert_eq!(game.entity_of(barracks), None);
            }
        }
        assert_eq!(Stats::health(&game, first), 0, "{end:?}");
        game.step();
        assert!(game.try_part::<Dead>(first).is_some(), "{end:?}");
        assert!(game.try_part::<Dead>(second).is_none(), "{end:?}");
        assert_eq!(Stats::health(&game, second), life, "{end:?}");
    }
}

#[test]
fn a_hurt_flier_ordered_to_its_airfield_flies_there_lands_heals_and_lifts_off_whole() {
    // The kept airfield at (10, 0, 0) heals 1 life a tick and docks its allies. A flier of no
    // sortie, of 60 life, 20 of them gone, that flies a meter a tick at 8 m and climbs a meter a
    // tick, ordered at it from (40, 8, 0) in tick 1 flies to it, over it in tick 30, and sinks its
    // 8 m from then to the ground under it in tick 37, where no search finds it room in a match of
    // no map; it heals a life a tick from tick 38, as Zero Hour's aircraft lands at its airfield
    // and heals there, whole after tick 57, and in tick 58 ends its dock and climbs back to its
    // height. A whole flier, and one of another team, the airfield refuses
    // (04-capabilities/airfields.md, A hurt aircraft lands at its airfield to heal).
    let (mut game, shop, _) = kept_airfield_match(Some(1), None);
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let flier = Armed {
        life: Num::int(60),
        on_death: OnDeath::Despawn,
        arms: None,
    }
    .load(&mut game);
    let flight = FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3));
    Navigation::load_flight(&mut game, flier, flight.unwrap());
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let [barracks, second] = [(); 2].map(|()| Production::allocate_id(&mut game));
    for (field, x) in [(barracks, 10), (second, -30)] {
        shop.producer(
            &mut game,
            field,
            x,
            Team::new(0),
            None,
            train,
            queue(train, &[]),
        );
    }
    let body = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::new(1));
    let spawn = |game: &mut Match, team: u8| {
        Spawn::of(flier, (40, 8, 0))
            .team(Team::new(team))
            .owner(PlayerSlot::new(0))
            .parts((
                body.at(Num::ZERO),
                Navigation::walker(MoveStep::new(Num::ONE).unwrap()),
            ))
            .place(game)
    };
    let [hurt, whole] = [(); 2].map(|()| spawn(&mut game, 0));
    let enemy = spawn(&mut game, 1);
    for unit in [hurt, enemy] {
        game.part_mut::<Life>(unit).take(Num::int(20));
    }
    let dock = OrdersDirective::Dock { target: barracks };
    Production::give_orders(&mut game, 0, &[(hurt, dock), (whole, dock), (enemy, dock)]);
    let docked = |game: &Match, unit| game.part::<FieldDock>(unit).get();
    assert_eq!(
        [hurt, whole, enemy].map(|unit| docked(&game, unit)),
        [Some(barracks), None, None]
    );
    let mut landed = None;
    let mut lifted = None;
    for tick in 2..=200 {
        game.step();
        let at = game.part::<Position>(hurt).get();
        if landed.is_none() && at.y == Num::ZERO {
            landed = Some((tick, at, game.part::<Life>(hurt).current()));
        }
        if lifted.is_none() && landed.is_some() && docked(&game, hurt).is_none() {
            lifted = Some((tick, game.part::<Life>(hurt).current()));
        }
    }
    assert_eq!(landed, Some((37, Vec3::from((10, 0, 0)), Num::int(40))));
    assert_eq!(lifted, Some((58, Num::int(60))));
    assert_eq!(game.part::<FlightGoal>(hurt), &FlightGoal::Height);
    assert_eq!(game.part::<Position>(hurt).get().y, Num::int(8));
    // A hurt flier docked there, landing as its order's tick ends, docks at the airfield at
    // x = −30 as it is ordered there and flies to it, and ends its dock as a move takes it away,
    // climbing back to its height.
    let other = spawn(&mut game, 0);
    game.part_mut::<Life>(other).take(Num::int(20));
    Production::give_orders(&mut game, 0, &[(other, dock)]);
    assert_eq!(docked(&game, other), Some(barracks));
    assert_eq!(game.part::<FlightGoal>(other), &FlightGoal::Land);
    assert_eq!(
        game.part::<Destination>(other).get(),
        Some(Vec3::from((10, 0, 0)))
    );
    let to_second = OrdersDirective::Dock { target: second };
    Production::give_orders(&mut game, 0, &[(other, to_second)]);
    assert_eq!(docked(&game, other), Some(second));
    assert_eq!(game.part::<FlightGoal>(other), &FlightGoal::Land);
    assert_eq!(
        game.part::<Destination>(other).get(),
        Some(Vec3::from((-30, 0, 0)))
    );
    let away = GroundPoint {
        x: Num::int(50),
        z: Num::ZERO,
    };
    Production::give_orders(&mut game, 0, &[(other, OrdersDirective::Move { to: away })]);
    assert_eq!(docked(&game, other), None);
    assert_eq!(game.part::<FlightGoal>(other), &FlightGoal::Height);
}

/// The door times of an airfield whose places share one door, which opens in a tick, of no open
/// or closing time, so a door a place lets go is left at once.
const ONE_DOOR: DoorTimes = DoorTimes {
    count: 1,
    opening: Ticks::ONE,
    open: Ticks::ZERO,
    closing: Ticks::ZERO,
};

/// The kept airfield's match, its airfields of one door, with its jet made at `first`, at x = 10 of
/// team 0, and in the air at tick 29, hurt, and `second`, an airfield at x = −30 of team 1, an ally
/// of its team.
fn ally_airfields() -> (Match, StableId, [StableId; 2]) {
    let (mut game, shop, _) = kept_airfield_match(Some(1), None);
    let mut spec = (game
        .resource::<ById<UnitType, ProducerSpec>>()
        .get(shop.barracks))
    .unwrap()
    .clone();
    spec.doors = Some(ONE_DOOR);
    Shop::regive(&mut game, shop.barracks, spec);
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let [first, second] = [(); 2].map(|()| Production::allocate_id(&mut game));
    let ours = Some(PlayerSlot::new(0));
    let [team, ally] = [0, 1].map(Team::new);
    shop.producer(&mut game, first, 10, team, ours, train, queue(train, &[0]));
    shop.producer(&mut game, second, -30, ally, ours, train, queue(train, &[]));
    game.relations_mut().regard(team, ally, Relation::Friendly);
    game.relations_mut().regard(ally, team, Relation::Friendly);
    // Its door opens in tick 0, and it leaves in tick 1.
    game.step();
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((40, 0, 0))));
    for _ in 2..30 {
        game.step();
    }
    assert!(matches!(game.part::<Sortie>(jet), Sortie::Flying { .. }));
    game.part_mut::<Life>(jet).take(Num::int(9));
    (game, jet, [first, second])
}

/// The door of the airfield `field`'s places: whether a place holds it open, and when it was left.
fn door(game: &Match, field: StableId) -> (bool, Tick) {
    let door = game.part::<Doors>(field).get(0).unwrap();
    (door.held, door.left)
}

#[test]
fn a_hurt_jet_ordered_to_an_allied_airfield_takes_a_place_there_and_goes_home() {
    // The jet ordered in tick 30 to dock at the ally's airfield takes that one's free place 0 and
    // lets its own go, its door with it, left as the tick starts, and goes home there, as Zero
    // Hour's `doLandingCommand` reserves a place at an airfield `canGetRepairedAt` takes of an
    // ally, and releases the old one (04-capabilities/airfields.md, A hurt aircraft lands at its
    // airfield to heal).
    let (mut game, jet, [first, second]) = ally_airfields();
    assert!(door(&game, first).0);
    let dock = OrdersDirective::Dock { target: second };
    Production::give_orders(&mut game, 0, &[(jet, dock)]);
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Home);
    assert_eq!(game.part::<MadeAt>(jet), &MadeAt::of(second, 0));
    assert_eq!(game.part::<HeldPlaces>(first).holder(0), None);
    assert_eq!(game.part::<HeldPlaces>(second).holder(0), Some(jet));
    assert_eq!(door(&game, first), (false, Tick::new(30)));
    assert!(door(&game, second).0);
    assert_eq!(game.part::<FieldDock>(jet).get(), None);
    let approach = |field: i32| Some(Vec3::from((field + 14, 0, 0)));
    assert_eq!(game.part::<Destination>(jet).get(), approach(-30));
    // On its way home ten ticks on, at (16, 8, 0), ordered back to its first airfield in tick 41,
    // it takes its place there again and flies on to that one's approach, though the order ended
    // its walk.
    for _ in 0..10 {
        game.step();
    }
    let back = OrdersDirective::Dock { target: first };
    Production::give_orders(&mut game, 0, &[(jet, back)]);
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Home);
    assert_eq!(game.part::<MadeAt>(jet).producer(), first);
    assert_eq!(game.part::<HeldPlaces>(second).holder(0), None);
    assert_eq!(door(&game, second), (false, Tick::new(41)));
    assert_eq!(game.part::<Destination>(jet).get(), approach(10));
}

#[test]
fn a_jet_whose_living_airfield_turns_unfriendly_frees_its_place_there() {
    // Docked at the ally's airfield in tick 30, the jet's team turns hostile to the ally in tick
    // 31: the airfield stands, but is no home, so the jet takes the free place of its first
    // airfield and frees the ally's, its door left as tick 31 starts.
    let (mut game, jet, [first, second]) = ally_airfields();
    let dock = OrdersDirective::Dock { target: second };
    Production::give_orders(&mut game, 0, &[(jet, dock)]);
    assert_eq!(game.part::<HeldPlaces>(second).holder(0), Some(jet));
    game.relations_mut()
        .regard(Team::new(0), Team::new(1), Relation::Hostile);
    game.step();
    assert_eq!(game.part::<MadeAt>(jet), &MadeAt::of(first, 0));
    assert_eq!(game.part::<HeldPlaces>(first).holder(0), Some(jet));
    assert_eq!(game.part::<HeldPlaces>(second).holder(0), None);
    assert_eq!(door(&game, second), (false, Tick::new(31)));
}

#[test]
fn a_stranded_jet_circles_where_its_airfield_stood_and_loses_its_life_until_an_airfield_takes_it() {
    // A jet of an airfield at (10, 0, 0) that dies in tick 30, idle in the air from tick 39, goes
    // home in tick 49 to no airfield: stranded, it flies to where its airfield stood and circles
    // there, losing 1 of its 60 a tick, 59 at the end of tick 49 and 48 at the end of tick 60. Its
    // team's airfield at x = −30, spawned then, takes it in tick 61, and it goes home there, losing
    // no more (04-capabilities/airfields.md, A jet goes home; 04-capabilities/airfields.md, A
    // stranded jet circles where its airfield stood).
    let (mut game, shop, _) = kept_airfield_match(None, Some(Ticks::new(10)));
    let train = Production::add_train_at_place(&mut game, shop.grunt, Ticks::ZERO);
    let [first, second] = [(); 2].map(|()| Production::allocate_id(&mut game));
    shop.producer(
        &mut game,
        first,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0]),
    );
    game.step();
    let jet = Shop::spawned(&mut game, shop.grunt)[0].id;
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((40, 0, 0))));
    for _ in 1..30 {
        game.step();
    }
    game.insert_parts(first, Dead);
    for _ in 30..49 {
        game.step();
    }
    assert!(matches!(game.part::<Sortie>(jet), Sortie::Flying { .. }));
    game.step();
    let stood = Vec3::from((10, 0, 0));
    assert_eq!(game.part::<HomeAt>(jet).get(), Some(stood));
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Stranded { at: stood });
    assert_eq!(game.part::<Destination>(jet).get(), Some(stood));
    assert_eq!(Stats::health(&game, jet), 59);
    for _ in 50..=60 {
        game.step();
    }
    assert!(matches!(game.part::<Sortie>(jet), Sortie::Stranded { .. }));
    assert_eq!(Stats::health(&game, jet), 48);
    shop.producer(
        &mut game,
        second,
        -30,
        Team::new(0),
        None,
        train,
        queue(train, &[]),
    );
    game.step();
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Home);
    assert_eq!(game.part::<MadeAt>(jet), &MadeAt::of(second, 0));
    for _ in 0..5 {
        game.step();
    }
    assert_eq!(Stats::health(&game, jet), 48);
}

#[test]
fn a_jet_of_no_step_waits_at_its_runways_start_and_a_steep_landing_sinks_at_the_most() {
    // The first jet of `jets_take_off_down_their_runway_one_at_a_time` waits at its runway's
    // start from tick 15 to roll in tick 17. Slowed to no step in tick 16, it has none to roll
    // by, and a dash of none would never leave the runway: it waits on, and rolls in the tick
    // after it has its meter a tick again.
    let (mut game, shop) = airfield_match();
    let jet = parked_jet(&mut game, shop);
    *game.part_mut::<Destination>(jet) = Destination::to(Some(Vec3::from((80, 0, 0))));
    for _ in 1..=15 {
        game.step();
    }
    assert!(matches!(game.part::<Sortie>(jet), Sortie::Pause { .. }));
    let own = mem::replace(
        &mut *game.part_mut::<MoveStep>(jet),
        MoveStep::new(Num::ZERO).unwrap(),
    );
    for _ in 16..=20 {
        game.step();
        assert!(matches!(game.part::<Sortie>(jet), Sortie::Pause { .. }));
        assert!(game.try_part::<ForcedMove>(jet).is_none());
    }
    *game.part_mut::<MoveStep>(jet) = own;
    game.step();
    let meter = ForcedStep::new(Num::ONE).unwrap();
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Roll { step: meter });
    // A jet at its approach 2²⁰ m up, the approach's height of an airfield of that height, and a
    // bit short of its runway's end, at (24, 0, 0), lands at its least speed of a meter a tick:
    // 2²⁰ m of height over a way of 2⁻²⁴ m is 2⁴⁴ m a tick, past a number, so it sinks at the
    // most a climb may be, the world's bound.
    let (mut game, shop) = sortie_match();
    places(&mut game, shop, None);
    let high = AirfieldData {
        approach: ApproachData {
            height: Vec3::BOUND,
            past: Num::ZERO,
        },
        ..airfield_data()
    };
    Shop::give(&mut game, shop.barracks, airfield_of(&high));
    let jet = parked_jet(&mut game, shop);
    let short = Vec3::new(Num::int(24) - Num::EPSILON, Vec3::BOUND, Num::ZERO);
    *game.part_mut::<Position>(jet) = Position::from(short);
    *game.part_mut::<Sortie>(jet) = Sortie::Approach;
    game.step();
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Descent);
    assert_eq!(
        game.part::<FlightGoal>(jet),
        &FlightGoal::Toward {
            height: Num::ZERO,
            climb: Vec3::BOUND,
        }
    );
}

/// The jet `shop`'s barracks at x = 10 of `game` makes at its first place, after tick 0.
fn parked_jet(game: &mut Match, shop: Shop) -> StableId {
    let train = Production::add_train_at_place(game, shop.grunt, Ticks::ZERO);
    let barracks = Production::allocate_id(game);
    shop.producer(
        game,
        barracks,
        10,
        Team::new(0),
        None,
        train,
        queue(train, &[0]),
    );
    game.step();
    Shop::spawned(game, shop.grunt)[0].id
}

#[test]
fn an_order_takes_a_jet_off_its_way_home_and_waits_while_it_lands() {
    // The idle jet of `an_idle_jet_flies_home_lands_and_taxis_back_to_its_place` goes home in tick
    // 49; ordered to (80, 0, 0) in tick 50, it takes the order and flies again, as it still holds
    // its shots.
    let (mut game, shop) = idle_airfield_match(Some(Ticks::new(10)));
    let jet = parked_jet(&mut game, shop);
    let to = |x: i32| Destination::to(Some(Vec3::from((x, 0, 0))));
    *game.part_mut::<Destination>(jet) = to(40);
    for _ in 1..=49 {
        game.step();
    }
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Home);
    *game.part_mut::<Destination>(jet) = to(80);
    game.step();
    assert_eq!(game.part::<Sortie>(jet), &Sortie::FLYING);
    assert_eq!(
        game.part::<Destination>(jet).get(),
        Some(Vec3::from((80, 0, 0)))
    );
    // A second jet, home at the same ticks and ordered to (80, 0, 0) in tick 70 as it glides to
    // the runway, holds the order as it lands, taxis back and parks in tick 96, as the idle one
    // does, then goes for its runway in tick 97 and takes off with it as the first of
    // `jets_take_off_down_their_runway_one_at_a_time` does, 96 ticks later.
    let (mut game, shop) = idle_airfield_match(Some(Ticks::new(10)));
    let jet = parked_jet(&mut game, shop);
    *game.part_mut::<Destination>(jet) = to(40);
    for _ in 1..70 {
        game.step();
    }
    assert_eq!(game.part::<Sortie>(jet), &Sortie::Descent);
    *game.part_mut::<Destination>(jet) = to(80);
    let (phases, _) = phases(&mut game, jet, 50);
    let ticks: Vec<u64> = phases.iter().map(|&(tick, _)| tick + 69).collect();
    assert_eq!(ticks, [70, 73, 83, 92, 96, 97, 98, 102, 111, 113]);
    assert_eq!(phases[4].1, Sortie::Parked);
    assert_eq!(phases[5].1, Sortie::Waiting);
    assert_eq!(
        game.part::<Destination>(jet).get(),
        Some(Vec3::from((80, 0, 0)))
    );
}
