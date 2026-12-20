use std::num::{NonZero, NonZeroI64, NonZeroU8};
use std::sync::Arc;

use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::system::RunSystemOnce;
use campfire_abilities::{Abilities, CastData};
use campfire_actions::{
    ActionData, ActionKeys, ActionProgress, ActionRange, ActionSlots, ActionTarget, Actions,
    AttackAim, ChannelData, EffectData, EffectTo, InProgress, OrderPhase, RangeBonus, RangeField,
    SlotKind, SlotTimes, SpawnEffectData, SpawnInsideData, TargetSource, Targeting, TimedSlots,
};
use campfire_capabilities::internals::*;
use campfire_capabilities::{Match, Order, Release};
use campfire_codec::Toml;
use campfire_combat::internals::TestWeapon;
use campfire_combat::{BonusStats, Combat, PerRank, Rate, WeaponDamage};
use campfire_common::{DeclaredName, PlayerSlot, Tick, Ticks};
use campfire_declarations::ById;
use campfire_declarations::ByIdBuilder;
use campfire_declarations::internals::BookLoad;
use campfire_geometry::{Bounds, Grid};
use campfire_interaction::{
    Boarding, CaptureEffectData, ClearEffectData, EnterActionData, EnterSpec, ExitPathSpec,
    FirePoint, FireSpec, HeldFrom, Interaction, InteractionRefusal, Rider, RiderChange, RiderCount,
    RiderPayload, RiderSize, RiderWork, Riders, Riding, UseSlot, Using,
};
use campfire_math::{Distance, Num, Vec3};
use campfire_names::{Filter, Filters, MatchNames, Teams};
use campfire_navigation::{
    FlightData, FlightRise, Gait, Navigation, Progress, RoutePlanner, UnitNavigationData, Walker,
};
use campfire_orders::Orders;
use campfire_orders::{OrderDropCause, OrdersDirective, PrioritySetId, TargetPriorities};
use campfire_players::{DroppedOrders, GainKind, Players, PlayersWorld, ResourceAmount};
use campfire_production::{
    ProducerSpec, Production, ProductionDirective, QueuePace, Queued, TrainQueue,
};
use campfire_script::internals::FailedCall;
use campfire_script::{CapabilityRefusal, FailureKind, ScriptFailures};
use campfire_sim::internals::SimWorldInternals;
use campfire_sim::{
    Capability, MatchRate, Position, SimComponent, SimTick, SimWorld, SnapshotError, StableId,
    UnitDues,
};
use campfire_stats::ModifierData;
use campfire_stats::Stats;
use campfire_units::internals::Spawn;
use campfire_units::{
    BodyForm, BodyShape, BreakTicks, Dead, Destination, Facing, FiringRider, FiringRiders,
    GroundPoint, Layer, Leaving, Life, Lifespan, MapBook, MoveStep, Owner, RiderTypes,
    RidersCalledOut, SeeingRider, SeenBy, StatId, StatusTags, StealthRider, Surfaces, TimedDeath,
    UnitTypeCore, Units, UnitsWorld, WorkingRider,
};
use campfire_values::{
    ActionId, FilterData, FilterTag, ModifierId, Names, Number, PackageIndex, PackagePath, Rank,
    Ranked, ResourceId, Scalar, Share, TagFilterData, TagSet, Team, TeamSet, TypeScope, UnitTags,
    UnitType,
};

use crate::halves;
use crate::interaction::{USES, order, users_match_with};

/// The containers of a match of riders, each of 500 life that stays as it dies: a `humvee`, which
/// drives a meter a tick, takes 3 of its allies' riders by their sizes, lets them out 2 ticks
/// apart, and deals each half its life as it falls; a `bunker`, which stands, takes 2 riders of
/// anyone, one each, lets them out at once, takes its first rider's side, deals each all its life
/// as it falls, lets them out at 35 % of its own, and lets them see from it; a `crawler`, which
/// comes with 2 walking casters; and a `hospital`, which stands, takes 2 of its allies' hurt
/// riders, one each, and lets each out at once once its life is whole; and a `tunnel`, which
/// stands and takes its allies' riders, one each, 3 of its player's network of tunnels together;
/// and a `bike`, which takes one of its allies' walking casters, in place of the one it holds,
/// holds the modifier `bike_ridden` while one rides, and dies 3 ticks after its rider got off. Each is
/// entered by `board`,
/// which reaches 1 m and winds up 100 ms, 3 ticks at 30 a second. The riders are the types `walking
/// caster`, of size 1, which walks a meter a tick, and `caster`, of size 2, which stands;
/// `combatant`, with a use slot and no size, rides nothing.
#[derive(Debug, Clone, Copy)]
struct Rides {
    humvee: UnitType,
    bunker: UnitType,
    crawler: UnitType,
    hospital: UnitType,
    tunnel: UnitType,
    bike: UnitType,
    ridden: ModifierId,
    office: UnitType,
    work: ActionId,
}

impl Rides {
    /// A match of `stats`, `combat`, `navigation`, `abilities`, `orders` and `interaction`,
    /// with its containers and riders loaded, its two players, and no unit.
    fn load() -> (Match, Self) {
        Self::load_with(&[])
    }

    /// The match `load` gives, of the capabilities `more` besides.
    fn load_with(more: &[Capability]) -> (Match, Self) {
        let (mut game, rides) = Self::books_with(more);
        Players::spawn(&mut game, 2, 1);
        (game, rides)
    }

    /// The match `load` gives, with no player: one a snapshot restores into.
    fn books() -> (Match, Self) {
        Self::books_with(&[])
    }

    /// The match `books` gives, of the capabilities `more` besides.
    fn books_with(more: &[Capability]) -> (Match, Self) {
        let mut game = users_match_with(more);
        for (rider, size) in [("walking caster", 1), ("caster", 2)] {
            let rider = Units::type_named(&game, rider).unwrap();
            Units::give_type(&mut game, rider, UseSlot::new(USES));
            Units::give_type(&mut game, rider, RiderSize::new(size.try_into().unwrap()));
        }
        let combatant = Units::type_named(&game, "combatant").unwrap();
        Units::give_type(&mut game, combatant, UseSlot::new(USES));
        let data = board_data();
        let board = Actions::load(&mut game, PackageIndex::MODE, "board", &data, None, 1).unwrap();
        Actions::load_effect_lists(&mut game, board, PackageIndex::MODE, &data);
        let walking = Units::type_named(&game, "walking caster").unwrap();
        let share = |billionths| Share::billionths(billionths).unwrap();
        let (allies, all) = (
            Filters::from([Filter::of_match(&game, "allies")]),
            Filters::from([Filter::of_match(&game, "all")]),
        );
        let container = |game: &mut Match, name: &str, spec: EnterSpec| {
            let core = UnitTypeCore::default();
            let container = Units::load_type(game, TypeScope::Mode, name, &core);
            Abilities::give_combatant(game, container);
            Units::give_type(game, container, spec);
            container
        };
        let humvee = container(
            &mut game,
            "humvee",
            EnterSpec::builder(board, 3)
                .riders(allies.clone())
                .exit(Ticks::new(2))
                .damage(share(500_000_000))
                .assault(Some(share(500_000_000)))
                .build(),
        );
        Units::give_type(&mut game, humvee, MoveStep::new(Num::ONE).unwrap());
        let bunker = container(
            &mut game,
            "bunker",
            EnterSpec::builder(board, 2)
                .counts(RiderCount::One)
                .riders(all)
                .damage(Share::ALL)
                .full(share(350_000_000))
                .capture(true)
                .sight(true)
                .build(),
        );
        let crawler = container(
            &mut game,
            "crawler",
            EnterSpec::builder(board, 4)
                .riders(allies.clone())
                .exit(Ticks::new(1))
                .damage(share(100_000_000))
                .payload(Box::new([RiderPayload {
                    unit_type: walking,
                    count: 2,
                }]))
                .build(),
        );
        let hospital = container(
            &mut game,
            "hospital",
            EnterSpec::builder(board, 2)
                .counts(RiderCount::One)
                .riders(allies.clone())
                .heals(true)
                .build(),
        );
        let tunnel = container(
            &mut game,
            "tunnel",
            EnterSpec::builder(board, 3)
                .counts(RiderCount::One)
                .riders(allies.clone())
                .network(true)
                .build(),
        );
        let data = Toml::parse::<ModifierData>("stats = { attack_damage = { add = \"0.5\" } }");
        Stats::load_modifier(
            &mut game,
            PackageIndex::MODE,
            "bike_ridden",
            &data.unwrap(),
            None,
        );
        let ridden = Stats::modifier(&game, PackageIndex::MODE, "bike_ridden").unwrap();
        let bike = container(
            &mut game,
            "bike",
            EnterSpec::builder(board, 1)
                .counts(RiderCount::One)
                .riders(allies.clone())
                .changes(Box::new([RiderChange {
                    unit_type: walking,
                    modifier: ridden,
                }]))
                .scuttle(Some(Ticks::new(3)))
                .build(),
        );
        let work = Actions::load(&mut game, PackageIndex::MODE, "work", &work_data(), None, 1);
        let work = work.unwrap();
        let office = container(
            &mut game,
            "office",
            EnterSpec::builder(board, 2)
                .counts(RiderCount::One)
                .riders(allies)
                .work(Box::new([RiderWork {
                    unit_type: walking,
                    action: work,
                }]))
                .build(),
        );
        let rides = Self {
            humvee,
            bunker,
            crawler,
            hospital,
            tunnel,
            bike,
            ridden,
            office,
            work,
        };
        (game, rides)
    }
}

/// A work of no target that winds up 100 ms, 3 ticks, then channels with no end, a tick each
/// 100 ms, and winds down 200 ms as an order cuts it.
fn work_data() -> ActionData {
    let cast = ActionData::of(Targeting::None, CastData::default());
    let ms = |ms: i64| Ranked::One(Number::from(ms));
    let channel = ChannelData {
        duration_ms: None,
        tick_ms: ms(100),
        damage_interrupts: false,
        windup_spread: None,
        wind_down_ms: Some(ms(200)),
        pays: None,
    };
    ActionData {
        keys: ActionKeys {
            windup_ms: Some(ms(100)),
            channel: Some(channel),
            ..cast.keys
        },
        ..cast
    }
}

/// An entry that reaches 1 m and winds up 100 ms; it aims at any unit.
fn board_data() -> ActionData {
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::ONE,
            )))),
            windup_ms: Some(Ranked::One(Number::Value(Scalar::Int(100)))),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        section: Box::new(EnterActionData::default()),
        ..ActionData::of(unit(), CastData::default())
    }
}

/// Player `player`'s rider of the type `name` at `x` on team `team`, with its use slot empty.
fn rider(game: &mut Match, name: &str, x: i16, player: u32, team: u8) -> StableId {
    let slots = TimedSlots::new(ActionSlots::new([]).with_empty(USES, 1));
    let parts = (Owner::new(PlayerSlot::new(player)), slots);
    Spawn::named(game, name, (x, 0, 0))
        .team(Team::new(team))
        .parts(parts)
        .place(game)
}

/// A container of `container` at `x` of team `team`, of player `player`'s or of none.
fn container(
    game: &mut Match,
    container: UnitType,
    x: i16,
    team: u8,
    player: Option<u32>,
) -> StableId {
    let spawn = Spawn::of(container, (x, 0, 0)).team(Team::new(team));
    match player {
        Some(player) => spawn.parts(Owner::new(PlayerSlot::new(player))).place(game),
        None => spawn.place(game),
    }
}

/// The riders `container` holds, in their order.
fn riders(game: &Match, container: StableId) -> Vec<StableId> {
    let riders = game.part::<Riders>(container);
    riders.iter().map(|rider| rider.id).collect()
}

/// Where `unit` stands on the ground, in halves of a meter.
fn ground(game: &Match, unit: StableId) -> (i64, i64) {
    let at = game.part::<Position>(unit).get();
    let half = |value: Num| (value * Num::int(2)).floor();
    (half(at.x), half(at.z))
}

fn failed(game: &mut Match) -> Vec<FailedCall> {
    game.resource_mut::<ScriptFailures>().take_calls()
}

/// Whether `container` holds the `holding` tag.
fn holding(game: &Match, container: StableId) -> bool {
    game.part::<StatusTags>(container)
        .get()
        .contains(Interaction::HOLDING.tag())
}

/// Whether `unit` is out of the world: no query that does not name `Disabled` finds it.
fn is_out(game: &mut Match, unit: StableId) -> bool {
    let entity = game.unit_entity(unit);
    let mut found = game.query::<Entity>();
    found.get(game, entity).is_err() && game.entity(entity).contains::<Disabled>()
}

/// Enters `rider`, of player `player`, the container `container`, standing in reach: ordered in
/// the tick the match runs next, its entry winds up 3 ticks and resolves in the third after.
fn enter(game: &mut Match, player: u32, rider: StableId, container: StableId) {
    let now = game.now().get();
    order(
        game,
        player,
        rider,
        OrdersDirective::Enter { target: container },
    );
    game.run_until(now + 4);
}

#[test]
fn a_rider_in_reach_enters_out_of_the_world_and_keeps_its_parts() {
    let (mut game, rides) = Rides::load();
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let rider = rider(&mut game, "walking caster", 3, 0, 0);
    // Ordered in tick 0 from 3 m, it walks a meter a tick, in reach of 1 m by the end of tick 1,
    // and its entry winds up from tick 2 for 3 ticks, to resolve in tick 5. It stands once it
    // boards (04-capabilities/interaction.md, A rider walks on into its container).
    order(
        &mut game,
        0,
        rider,
        OrdersDirective::Enter { target: humvee },
    );
    game.run_until(5);
    assert_eq!(riders(&game, humvee), []);
    assert!(!holding(&game, humvee));
    game.step();
    assert_eq!(riders(&game, humvee), [rider]);
    assert_eq!(game.part::<Destination>(rider).goal(), None);
    assert_eq!(game.part::<Riding>(rider).container(), humvee);
    assert!(holding(&game, humvee));
    // Out of the world, its team alone sees it, and it keeps its id, its life and its slots.
    assert!(is_out(&mut game, rider));
    let team = TeamSet::NONE.with(Team::new(0));
    assert_eq!(*game.part::<SeenBy>(rider), SeenBy::new(team));
    assert_eq!(Stats::health(&game, rider), 500);
    assert_eq!(game.part::<ActionSlots>(rider).iter().count(), 1);
    // An order to it is dropped, as no unit takes it: it walks nowhere.
    let to = GroundPoint::new(Num::int(9), Num::ZERO);
    order(&mut game, 0, rider, OrdersDirective::Move { to });
    assert_eq!(game.part::<Destination>(rider).get(), None);
    // It stands where its humvee does, which drives 3 m in 3 ticks.
    let to = GroundPoint::new(Num::int(3), Num::ZERO);
    order(&mut game, 0, humvee, OrdersDirective::Move { to });
    game.steps(3);
    assert_eq!(ground(&game, humvee), (6, 0));
    assert_eq!(ground(&game, rider), (6, 0));
    // A save and a restore keep it inside.
    let (mut fresh, _) = Rides::books();
    Release::restore_into(&game, &mut fresh);
    assert_eq!(riders(&fresh, humvee), [rider]);
    assert!(is_out(&mut fresh, rider));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_takes_no_rider_past_its_room_its_filter_its_size_its_side_or_its_parts() {
    let (mut game, rides) = Rides::load();
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    // A walking caster of size 1 and a caster of size 2 fill its room of 3; one more is refused,
    // as is an enemy its filter of allies refuses, a combatant of no size, and an ally of another
    // player, whose side it is not.
    let first = rider(&mut game, "walking caster", 1, 0, 0);
    let second = rider(&mut game, "caster", -1, 0, 0);
    let third = rider(&mut game, "walking caster", 0, 0, 0);
    enter(&mut game, 0, first, humvee);
    enter(&mut game, 0, second, humvee);
    enter(&mut game, 0, third, humvee);
    assert_eq!(riders(&game, humvee), [first, second]);
    assert_eq!(game.part::<Destination>(third).goal(), None);
    let other = container(&mut game, rides.humvee, 20, 0, Some(0));
    let enemy = rider(&mut game, "walking caster", 21, 0, 1);
    let sizeless = rider(&mut game, "combatant", 19, 0, 0);
    let ally = rider(&mut game, "walking caster", 20, 1, 0);
    for (player, unit) in [(0, enemy), (0, sizeless), (1, ally)] {
        enter(&mut game, player, unit, other);
    }
    assert_eq!(riders(&game, other), []);
    // A unit that holds its slots but not their times, as a client holds one whose times have
    // not come, finds no entry, so its order is dropped.
    let untimed = rider(&mut game, "walking caster", 21, 0, 0);
    let entity = game.unit_entity(untimed);
    game.entity_mut(entity).remove::<SlotTimes>();
    enter(&mut game, 0, untimed, other);
    assert_eq!(riders(&game, other), []);
    let own = rider(&mut game, "walking caster", 21, 0, 0);
    enter(&mut game, 0, own, other);
    assert_eq!(riders(&game, other), [own]);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_restore_refuses_riders_that_break_a_rule_of_their_container() {
    // Two walking casters, of room 1 each, ride a humvee of room 3 and of no fire point; a
    // second humvee is empty; and two ride a garrison of two points, the first at point 0 and
    // the second at point 1. The match restores.
    let fresh = || {
        let (mut fresh, rides) = Rides::books();
        garrison(&mut fresh, rides);
        fresh
    };
    let (mut game, rides) = Rides::load();
    let garrison = garrison(&mut game, rides);
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let empty = container(&mut game, rides.humvee, 20, 0, Some(0));
    let bunker = container(&mut game, garrison, 40, 0, Some(0));
    let [first, second] = [1, -1].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    let [third, fourth] = [41, 39].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    for (rider, container) in [(first, humvee), (second, humvee)] {
        enter(&mut game, 0, rider, container);
    }
    for (rider, container) in [(third, bunker), (fourth, bunker)] {
        enter(&mut game, 0, rider, container);
    }
    let own = |id, room, point: Option<u8>| Rider {
        id,
        room,
        leaves: false,
        point: point.map(FirePoint::at),
    };
    let held = |game: &Match, container| game.part::<Riders>(container).clone();
    assert_eq!(
        held(&game, humvee),
        Riders::unchecked([own(first, 1, None), own(second, 1, None)], None)
    );
    assert_eq!(
        held(&game, bunker).iter().copied().collect::<Vec<_>>(),
        [own(third, 1, Some(0)), own(fourth, 1, Some(1))]
    );
    Release::restore_into(&game, &mut fresh());
    // Each flaw is of one container's riders alone, which its restore refuses by name: rooms
    // that sum past the humvee's 3, and past a `u32`; one rider twice; a rider that rides
    // another container; a side held with no rider; a point in a container of none; a point
    // past the garrison's two; and one point held by two riders.
    let from = HeldFrom {
        owner: None,
        team: Team::new(0),
    };
    let most = u32::MAX;
    let flaws = [
        (
            humvee,
            vec![own(first, 2, None), own(second, 2, None)],
            None,
        ),
        (
            humvee,
            vec![own(first, most, None), own(second, most, None)],
            None,
        ),
        (
            humvee,
            vec![
                own(first, 1, None),
                own(second, 1, None),
                own(first, 1, None),
            ],
            None,
        ),
        (empty, vec![own(first, 1, None)], None),
        (empty, vec![], Some(from)),
        (
            humvee,
            vec![own(first, 1, Some(0)), own(second, 1, None)],
            None,
        ),
        (
            bunker,
            vec![own(third, 1, Some(0)), own(fourth, 1, Some(2))],
            None,
        ),
        (
            bunker,
            vec![own(third, 1, Some(1)), own(fourth, 1, Some(1))],
            None,
        ),
    ];
    for (container, riders, held_from) in flaws {
        let entity = game.unit_entity(container);
        let kept = held(&game, container);
        let flawed = Riders::unchecked(riders, held_from);
        game.entity_mut(entity).insert(flawed.clone());
        let refused = SnapshotError::Invalid {
            ty: Riders::NAME,
            id: Some(container),
        };
        assert_eq!(
            Release::refusal_into(&game, &mut fresh()),
            Some(refused),
            "{flawed:?}"
        );
        game.entity_mut(entity).insert(kept);
    }
    // Rooms of 2 and 1 fill the humvee's 3, and restore.
    let full = Riders::unchecked([own(first, 2, None), own(second, 1, None)], None);
    let entity = game.unit_entity(humvee);
    game.entity_mut(entity).insert(full);
    Release::restore_into(&game, &mut fresh());
}

#[test]
fn an_entry_opens_only_while_its_container_holds_the_tags_it_names() {
    // A humvee open while it holds no rider, as its tag `holding` says: of two riders ordered in
    // one tick, the first enters, and the second, which reaches it in the same tick, finds it
    // closed, though the tags derive again only later in the tick (04-capabilities/interaction.md,
    // A bunker is an entry a tag opens).
    let (mut game, rides) = Rides::books();
    let mut spec = game
        .resource::<ById<UnitType, EnterSpec>>()
        .get(rides.humvee)
        .unwrap()
        .clone();
    spec.open = Some(Filter::of_match(&game, "all:!holding"));
    let core = UnitTypeCore::default();
    let gated = Units::load_type(&mut game, TypeScope::Mode, "gated humvee", &core);
    Abilities::give_combatant(&mut game, gated);
    Units::give_type(&mut game, gated, spec);
    Players::spawn(&mut game, 2, 1);
    let humvee = container(&mut game, gated, 0, 0, Some(0));
    let [first, second] = [1, -1].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    let into = OrdersDirective::Enter { target: humvee };
    let now = game.now().get();
    let orders = [first, second].map(|rider| Order::one(rider, into));
    game.step_orders(PlayerSlot::new(0), &orders);
    game.run_until(now + 4);
    assert_eq!(riders(&game, humvee), [first]);
    assert!(!is_out(&mut game, second));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_building_takes_its_first_riders_side_until_it_empties_and_none_at_its_full_share() {
    for (owner, team) in [(None, 2), (Some(1), 1)] {
        // A bunker of no player, on team 2, or one of player 1's that stands empty, takes player 0's
        // rider and its side, then a second of player 0, and refuses player 1's.
        let (mut game, rides) = Rides::load();
        let bunker = container(&mut game, rides.bunker, 0, team, owner);
        let first = rider(&mut game, "walking caster", 1, 0, 0);
        let second = rider(&mut game, "walking caster", -1, 0, 0);
        let foe = rider(&mut game, "walking caster", 0, 1, 1);
        // An order checks the side as the entry does: the empty bunker takes either player's rider,
        // and once player 0's first rider holds it, player 0's alone.
        let entry = |game: &mut Match, rider: StableId| {
            let entity = game.unit_entity(rider);
            let read = move |using: Using<'_, '_>| using.entry(entity, bunker).is_some();
            game.run_system_once(read).unwrap()
        };
        assert!(entry(&mut game, first));
        assert!(entry(&mut game, foe));
        enter(&mut game, 0, first, bunker);
        assert!(entry(&mut game, second));
        assert!(!entry(&mut game, foe));
        let side = |game: &Match| {
            let owner = game
                .try_part::<Owner>(bunker)
                .map(|owner| owner.player_slot().get());
            (owner, game.part::<Team>(bunker).get())
        };
        assert_eq!(side(&game), (Some(0), 0));
        // Its rider sees from it, as a bunker's sight says.
        assert!(game.try_part::<SeeingRider>(first).is_some());
        enter(&mut game, 1, foe, bunker);
        enter(&mut game, 0, second, bunker);
        assert_eq!(riders(&game, bunker), [first, second]);
        // Its riders leave at once, of its exit of no time, and it goes back to the side it had.
        order(&mut game, 0, bunker, OrdersDirective::Evacuate);
        assert_eq!(riders(&game, bunker), []);
        assert_eq!(side(&game), (owner, team));
        assert!(!holding(&game, bunker));
        assert!(game.try_part::<SeeingRider>(first).is_none());
        // At its `full` share, 35 % of 500, it takes none.
        Combat::queue_damage(&mut game, None, bunker, Num::int(325), "true");
        game.step();
        assert_eq!(Stats::health(&game, bunker), 175);
        enter(&mut game, 1, foe, bunker);
        assert_eq!(riders(&game, bunker), []);
        assert_eq!(failed(&mut game), []);
    }
}

#[test]
fn a_free_building_s_queue_refunds_the_player_it_leaves() {
    // A bunker of no player that trains, held by player 0's rider: its queue holds a train that
    // paid 30 of player 0's 100, which holds 70. Its rider leaves, so it goes back to no player:
    // player 0 holds 100 again and the queue is empty. Player 1's rider then takes it, and its
    // cancel of place 0 finds no entry, so player 1 gains nothing of what player 0 paid
    // (04-capabilities/production.md, A queue's money follows its producer out).
    let (mut game, rides) = Rides::load_with(&[Capability::Production]);
    let production = ProducerSpec {
        queue: NonZeroU8::new(3).unwrap(),
        exit: None,
        rally: None,
        gathers: false,
        free: Box::new([]),
        places: Box::new([]),
        doors: None,
    };
    Units::give_type(&mut game, rides.bunker, production);
    let walking = Units::type_named(&game, "walking caster").unwrap();
    let train = Production::add_train(&mut game, walking, Ticks::new(1000), None);
    let gold = ResourceId::new(0);
    let bunker = container(&mut game, rides.bunker, 0, 2, None);
    let first = rider(&mut game, "walking caster", 1, 0, 0);
    let foe = rider(&mut game, "walking caster", -1, 1, 1);
    let held = |game: &Match, player| {
        let resources = game.player_resources(PlayerSlot::new(player)).unwrap();
        resources.amount(gold)
    };
    let owner = |game: &Match| {
        game.try_part::<Owner>(bunker)
            .map(|owner| owner.player_slot().get())
    };
    let entries = |game: &Match| game.part::<TrainQueue>(bunker).entries().len();
    enter(&mut game, 0, first, bunker);
    assert_eq!(owner(&game), Some(0));
    let mut queue = TrainQueue::default();
    let queued = Queued {
        action: train,
        rank: Rank::FIRST,
        time: Ticks::new(1000),
        paid: 1,
    };
    let paid = ResourceAmount {
        resource: gold,
        amount: 30,
    };
    let now = game.now();
    queue.push(queued, &[paid], now, QueuePace::Own, &mut UnitDues::loose());
    game.insert_parts(bunker, queue);
    let mut resources = game.player_resources_mut(PlayerSlot::new(0)).unwrap();
    resources.gain(gold, 70, GainKind::Script);
    order(&mut game, 0, bunker, OrdersDirective::Evacuate);
    assert_eq!(owner(&game), None);
    assert_eq!((held(&game, 0), entries(&game)), (100, 0));
    enter(&mut game, 1, foe, bunker);
    assert_eq!(owner(&game), Some(1));
    Production::tick_ordering(
        &mut game,
        1,
        bunker,
        ProductionDirective::CancelTrain { place: 0 },
    );
    assert_eq!([held(&game, 0), held(&game, 1)], [100, 0]);
    assert_eq!(failed(&mut game), []);
}

/// Gives `game` a pathing grid of 1 m cells from (−12, −12) to (12, 12), for riders and humvees
/// of circles of a half meter, and the bunker, which stands, a box 2 m wide.
fn grid(game: &mut Match, rides: Rides) {
    let bounds = Bounds::new([Num::int(-12); 2], [Num::int(12); 2]).unwrap();
    let walker = Walker {
        layer: Layer::FIRST,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    };
    MapBook::amend(game, |_, map| map.bounds = bounds);
    Navigation::load_pathing(game, Grid::new(Num::ONE, bounds).unwrap(), [walker]);
    let mut walkers = ByIdBuilder::default();
    for name in ["walking caster", "caster", "humvee"] {
        walkers.set(Units::type_named(game, name).unwrap(), walker);
    }
    walkers.build().load_into(game);
    let box_body = BodyForm::new(
        BodyShape::box_sized([Num::int(2), Num::int(2)]).unwrap(),
        Layer::FIRST,
    );
    Units::give_type(game, rides.bunker, box_body);
}

/// Where each of `units` stands out of its container, in halves of a meter; none inside.
fn outside(game: &Match, units: &[StableId]) -> Vec<Option<(i64, i64)>> {
    let rides = |unit| game.try_part::<Riding>(unit).is_some();
    let out = |&unit: &StableId| (!rides(unit)).then(|| ground(game, unit));
    units.iter().map(out).collect()
}

#[test]
fn a_riders_walk_follows_a_container_that_drives_and_ends_short_of_one_walled_off() {
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    let circle = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    for unit_type in [
        Units::type_named(&game, "walking caster").unwrap(),
        rides.humvee,
    ] {
        Units::give_type(&mut game, unit_type, circle);
    }
    // Walking circles of a half meter: a humvee at 2 m drives to 10 m, a meter a tick, from the
    // tick its rider at −6 m is ordered in: the rider follows it, a meter a tick, and comes within
    // its reach of 1 m, at 8 m, in tick 13, 6 ticks after the humvee stops; the entry winds up 3
    // ticks and resolves in tick 17. As it keeps pace with the humvee for 8 ticks, it comes no
    // nearer it, and it is never stuck, as its progress grows by each move of its goal
    // (04-capabilities/navigation.md, A walk into a unit follows it).
    let humvee = container(&mut game, rides.humvee, 2, 0, Some(0));
    let follower = rider(&mut game, "walking caster", -6, 0, 0);
    let to = GroundPoint::new(Num::int(10), Num::ZERO);
    game.step_orders(
        PlayerSlot::new(0),
        &[
            Order::one(humvee, OrdersDirective::Move { to }),
            Order::one(follower, OrdersDirective::Enter { target: humvee }),
        ],
    );
    let stuck_after = Progress::stuck_after(*game.resource::<MatchRate>());
    for tick in 1..=16 {
        game.step();
        assert!(game.try_part::<Riding>(follower).is_none(), "tick {tick}");
        let stuck = game.part::<Progress>(follower).stuck_ticks();
        assert!(stuck < stuck_after, "tick {tick}: {stuck}");
    }
    game.step();
    assert_eq!(ground(&game, humvee), (20, 0));
    assert_eq!(riders(&game, humvee), [follower]);
    // A humvee at (−8, 0) ringed by eight bunkers of 2 m, whose inner faces stand a meter from
    // it: no cell outside the ring lies within reach of it, so the rider's route ends short, at
    // the cell nearest it, and its entry ends as it arrives; the rider takes the next order.
    let walled = container(&mut game, rides.humvee, -8, 0, Some(0));
    for (x, z) in [
        (-10, -2),
        (-10, 0),
        (-10, 2),
        (-8, -2),
        (-8, 2),
        (-6, -2),
        (-6, 0),
        (-6, 2),
    ] {
        Spawn::of(rides.bunker, (x, 0, z))
            .team(Team::new(0))
            .place(&mut game);
    }
    let walker = rider(&mut game, "walking caster", 0, 0, 0);
    order(
        &mut game,
        0,
        walker,
        OrdersDirective::Enter { target: walled },
    );
    game.steps(12);
    assert_eq!(game.part::<ActionProgress>(walker).in_progress(), None);
    assert_eq!(riders(&game, walled), []);
    let to = GroundPoint::new(Num::ZERO, Num::int(4));
    order(&mut game, 0, walker, OrdersDirective::Move { to });
    assert_eq!(
        game.part::<Destination>(walker).get().map(|at| at.z),
        Some(Num::int(4))
    );
    assert_eq!(failed(&mut game), []);
}

/// Gives `game` the grid `grid` gives, riders and humvees of circles of a half meter, and
/// humvees that drive, of weight 4, as a vehicle does (04-capabilities/navigation.md, A unit moves
/// by its kind of motion).
fn driving(game: &mut Match, rides: Rides) {
    grid(game, rides);
    let circle = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
    let walking = Units::type_named(game, "walking caster").unwrap();
    for unit_type in [walking, rides.humvee] {
        Units::give_type(game, unit_type, circle);
    }
    let navigation = UnitNavigationData::new(Gait::Drive, Num::int(4)).unwrap();
    Navigation::load_unit_navigation(game, rides.humvee, navigation);
}

#[test]
fn riders_walk_into_an_idle_container_that_drives_which_stands_where_it_stood() {
    // A humvee that drives stands idle at (2, 0), and three riders on the x axis at −2, −6 and
    // −8 are ordered into it at once; then the same with four idle friends ringing it 1.5 m off.
    // Each rider's walk goes into the humvee, which so never steps aside for it and blocks none
    // of its routes (04-capabilities/navigation.md, A walker passes through the unit it walks
    // into). The first walks 2 m, a meter a tick from the tick of its order, to stand 2 m from the
    // humvee's center, its reach of 1 m from the humvee's body, at the end of tick 1; its entry
    // winds up 3 ticks from tick 2, as it walks on to touch the humvee, at x = 1, in tick 2 and
    // stands there, and resolves in tick 5 (04-capabilities/interaction.md, A rider walks on into
    // its container). The second, 6 m from there, goes round the first as it winds up, and
    // enters in tick 10; the third goes round the second as it winds up, and enters in tick 12.
    for ringed in [false, true] {
        let (mut game, rides) = Rides::load();
        driving(&mut game, rides);
        let humvee = container(&mut game, rides.humvee, 2, 0, Some(0));
        let ring = [halves(1, 0), halves(7, 0), halves(4, 3), halves(4, -3)];
        let friends: Vec<StableId> = ring
            .into_iter()
            .filter(|_| ringed)
            .map(|at| {
                Spawn::named(&game, "walking caster", at)
                    .team(Team::new(0))
                    .place(&mut game)
            })
            .collect();
        let units: Vec<StableId> = [-2, -6, -8]
            .into_iter()
            .map(|x| rider(&mut game, "walking caster", x, 0, 0))
            .collect();
        let orders: Vec<Order> = units
            .iter()
            .map(|&unit| Order::one(unit, OrdersDirective::Enter { target: humvee }))
            .collect();
        game.step_orders(PlayerSlot::new(0), &orders);
        let mut entered = [None; 3];
        // The humvee, on the ground, notes no rider that comes to it, so its riders change only
        // in the ticks one enters, and are sent and hashed again only then.
        let change = |game: &Match| {
            let entity = game.unit_entity(humvee);
            game.entity(entity)
                .get_change_ticks::<Riders>()
                .unwrap()
                .changed
        };
        let mut changed = Vec::new();
        let mut last = change(&game);
        for tick in 1..60 {
            game.step();
            if !ringed && (2..5).contains(&tick) {
                let first = units[0];
                let stands = (ground(&game, first), game.part::<Destination>(first).goal());
                assert_eq!(stands, ((2, 0), None), "tick {tick}");
            }
            assert_eq!(ground(&game, humvee), (4, 0), "tick {tick}");
            for (at, &unit) in entered.iter_mut().zip(&units) {
                if at.is_none() && game.try_part::<Riding>(unit).is_some() {
                    *at = Some(tick);
                }
            }
            if change(&game) != last {
                last = change(&game);
                changed.push(Some(tick));
            }
        }
        let mut entries: Vec<Option<u64>> = entered.to_vec();
        entries.sort_unstable();
        assert_eq!((ringed, changed), (ringed, entries));
        // Ringed, the first rider goes round the friend at (0.5, 0) on its way, and enters two
        // ticks later; the friend at (2, 1.5), on a later rider's way, steps aside, to (3.5, 1.5),
        // and the third, which goes round the second, enters before it.
        let expected = if ringed {
            [Some(7), Some(15), Some(12)]
        } else {
            [Some(5), Some(10), Some(12)]
        };
        assert_eq!((ringed, entered), (ringed, expected));
        assert_eq!(riders(&game, humvee).len(), 3);
        let stood: Vec<Vec3> = friends
            .iter()
            .map(|&friend| game.part::<Position>(friend).get())
            .collect();
        let moved = [ring[0], ring[1], halves(7, 3), ring[3]];
        assert_eq!(stood, moved[..friends.len()]);
        assert_eq!(failed(&mut game), []);
    }
}

#[test]
fn a_rider_meets_a_container_that_drives_at_it_and_follows_one_that_drives_round_a_wall() {
    // A humvee that drives from (6, 0) to (−8, 0), a meter a tick, and a rider at (−2, 0) ordered
    // into it in the same tick: they close 2 m a tick, 8 m apart, to the rider's reach, 2 m
    // between their centers, at the end of tick 2; the rider winds up from tick 3, the humvee
    // steering round it as it stands, and enters in tick 6, and the humvee drives on to its goal.
    let (mut game, rides) = Rides::load();
    driving(&mut game, rides);
    let humvee = container(&mut game, rides.humvee, 6, 0, Some(0));
    let follower = rider(&mut game, "walking caster", -2, 0, 0);
    let to = GroundPoint::new(Num::int(-8), Num::ZERO);
    game.step_orders(
        PlayerSlot::new(0),
        &[
            Order::one(humvee, OrdersDirective::Move { to }),
            Order::one(follower, OrdersDirective::Enter { target: humvee }),
        ],
    );
    let mut entered = None;
    for tick in 1..20 {
        game.step();
        if entered.is_none() && riders(&game, humvee) == [follower] {
            entered = Some(tick);
        }
    }
    assert_eq!(entered, Some(6));
    assert_eq!(ground(&game, humvee), (-16, 0));

    // A humvee at (4, 0) drives round the north end of a wall of bunkers along x = 0 from z = −3
    // to 9, to (−6, 11), and a rider at (−10, 0) is ordered into it: it walks round the wall's
    // south end after it, then to its north end and on to it as the humvee comes round. Its
    // walk keeps its goal each tick until it stands in reach to wind up, and it is never stuck;
    // over the 16 ticks the humvee moves, its route's last waypoint moves with it while the line
    // to it from the waypoint before is clear, and one tick plans a route, as the humvee leaves
    // that line round the wall's north end, more than a tenth of the rider's distance from the
    // route's goal (04-capabilities/navigation.md, A walk into a unit follows it).
    let (mut game, rides) = Rides::load();
    driving(&mut game, rides);
    for z in [-2, 0, 2, 4, 6, 8] {
        Spawn::of(rides.bunker, (0, 0, z))
            .team(Team::new(0))
            .place(&mut game);
    }
    let humvee = container(&mut game, rides.humvee, 4, 0, Some(0));
    let follower = rider(&mut game, "walking caster", -10, 0, 0);
    let to = GroundPoint::new(Num::int(-6), Num::int(11));
    game.step_orders(
        PlayerSlot::new(0),
        &[
            Order::one(humvee, OrdersDirective::Move { to }),
            Order::one(follower, OrdersDirective::Enter { target: humvee }),
        ],
    );
    let stuck_after = Progress::stuck_after(*game.resource::<MatchRate>());
    let (mut asks, mut moving, mut entered) = (0, 0, None);
    let mut searches = game.resource::<RoutePlanner>().searches();
    for tick in 1..60 {
        game.step();
        if riders(&game, humvee) == [follower] {
            entered = Some(tick);
            break;
        }
        let progress = game.part::<ActionProgress>(follower);
        assert!(progress.in_progress().is_some(), "tick {tick}");
        if progress.is_approaching() {
            assert!(
                game.part::<Destination>(follower).get().is_some(),
                "tick {tick}"
            );
            assert!(
                game.part::<Progress>(follower).stuck_ticks() < stuck_after,
                "tick {tick}"
            );
        }
        let searched = game.resource::<RoutePlanner>().searches();
        asks += u32::from(searched > searches);
        searches = searched;
        moving += u32::from(game.part::<Destination>(humvee).get().is_some());
    }
    assert_eq!((asks, moving, entered), (1, 16, Some(34)));
    assert_eq!(ground(&game, humvee), (-12, 22));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn riders_leave_each_exit_time_apart_at_the_free_cell_nearest_their_container() {
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let units: Vec<StableId> = [1, -1, 0]
        .into_iter()
        .map(|x| rider(&mut game, "walking caster", x, 0, 0))
        .collect();
    for &unit in &units {
        enter(&mut game, 0, unit, humvee);
    }
    assert_eq!(riders(&game, humvee), units);
    // The second leaves in the tick of its exit, 12, at the center of the free cell nearest the
    // humvee, (−0.5, −0.5), of the four as near the lower first; the evacuation of tick 13 lets
    // the first out in tick 14, the exit time of 2 ticks after the second, and the third in 16.
    // The third's life is drained as it rides: no death reads a rider, so it lives inside, and
    // dies as it comes out (04-capabilities/interaction.md, A rider dies as it comes out).
    assert_eq!(game.now().get(), 12);
    game.drain_life(units[2]);
    order(
        &mut game,
        0,
        humvee,
        OrdersDirective::Exit { rider: units[1] },
    );
    let cell = Some((-1, -1));
    assert_eq!(outside(&game, &units), [None, cell, None]);
    // A humvee of no body holds no rider in it, so the second stands where it came out.
    assert_eq!(game.part::<Destination>(units[1]).get(), None);
    order(&mut game, 0, humvee, OrdersDirective::Evacuate);
    assert_eq!(outside(&game, &units), [None, cell, None]);
    game.step();
    assert_eq!(outside(&game, &units), [cell, cell, None]);
    game.step();
    assert_eq!(outside(&game, &units), [cell, cell, None]);
    assert!(game.try_part::<Dead>(units[2]).is_none());
    game.step();
    assert_eq!(outside(&game, &units), [cell, cell, cell]);
    assert!(!holding(&game, humvee));

    // Out, each is in the world again, and the last, out this tick, leaves through its team's
    // units.
    for &unit in &units {
        assert!(!is_out(&mut game, unit));
    }
    assert!(game.part::<Leaving>(units[2]).walks_out());
    // An exit of a unit that does not ride in it does nothing; the drained third dies as the
    // deaths of that tick find it, the tick after it came out.
    assert!(game.try_part::<Dead>(units[2]).is_none());
    order(
        &mut game,
        0,
        humvee,
        OrdersDirective::Exit { rider: units[0] },
    );
    assert!(game.try_part::<Dead>(units[2]).is_some());
    assert_eq!(failed(&mut game), []);
}

#[test]
fn riders_that_come_out_in_their_containers_body_walk_each_to_its_place_behind_it() {
    // A humvee of a body of 2 m, facing +x, of a capacity of 3, so a block 2 columns wide, and
    // riders of half a meter. Each comes out at the free cell nearest the humvee, (−0.5, −0.5), in
    // its body, and walks to its place behind it, its first row 2 + 0.5 m behind: the first out,
    // with one still inside, to the row's second place, a rider's width, 1 m, to its side,
    // (−2.5, 1); the last, with none inside, to its middle, (−2.5, 0).
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    let circle = |radius| BodyForm::new(BodyShape::circle(radius).unwrap(), Layer::FIRST);
    Units::give_type(&mut game, rides.humvee, circle(Num::int(2)));
    let walking = Units::type_named(&game, "walking caster").unwrap();
    Units::give_type(&mut game, walking, circle(Num::HALF));
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let units = [3, -3].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    for unit in units {
        enter(&mut game, 0, unit, humvee);
    }
    assert_eq!(riders(&game, humvee), units);
    order(&mut game, 0, humvee, OrdersDirective::Evacuate);
    game.step();
    assert_eq!(riders(&game, humvee), [units[1]]);
    let place = |z| Some(Vec3::new(-Num::int(5) / 2, Num::ZERO, z));
    assert_eq!(game.part::<Destination>(units[0]).get(), place(Num::ONE));
    assert_eq!(game.part::<Leaving>(units[0]).container(), Some(humvee));
    game.step();
    game.step();
    assert_eq!(game.part::<Destination>(units[1]).get(), place(Num::ZERO));
    // Each walks through the humvee, which stands where it stood, and stands out of it: the last
    // at its place, and the first by its own, which it steps aside from as the last passes it
    // (04-capabilities/navigation.md, A container stands still for the riders it lets out); no
    // two bodies overlap.
    let now = game.now().get();
    game.run_until(now + 30);
    let at = |unit| game.part::<Position>(unit).get();
    assert_eq!(at(humvee), Vec3::ZERO);
    assert_eq!(Some(at(units[1])), place(Num::ZERO));
    assert!(!at(units[0]).within(Vec3::ZERO, Num::int(5) / 2));
    assert!(!at(units[0]).within(at(units[1]), Num::ONE - Num::from_bits(1)));
    for unit in units {
        assert_eq!(*game.part::<Leaving>(unit), Leaving::default());
    }
    assert_eq!(failed(&mut game), []);
}

/// A humvee at the origin facing 90°, of two exit paths of its frame, from (3, 0) to (6, 0) and
/// from (0, 3) to (0, 6): turned from x towards −z, the first runs from (0, −3) to (0, −6) and the
/// second from (3, 0) to (6, 0), of a circle of `radius`, if given; and its three riders, circles
/// of half a meter, a walker of the grid, each placed beside it on the x axis and entered in turn.
#[derive(Debug)]
struct PathsOut {
    humvee: StableId,
    facing: Facing,
    units: [StableId; 3],
}

impl PathsOut {
    fn load(game: &mut Match, rides: Rides, radius: Option<i16>) -> Self {
        Self::load_when(game, rides, radius, &[None; 2])
    }

    /// The same, each path open while the humvee holds the tags `when` gives it.
    fn load_when(
        game: &mut Match,
        rides: Rides,
        radius: Option<i16>,
        when: &[Option<Filter>; 2],
    ) -> Self {
        grid(game, rides);
        if let Some(radius) = radius {
            let body = BodyShape::circle(Num::from(radius)).unwrap();
            Units::give_type(game, rides.humvee, BodyForm::new(body, Layer::FIRST));
        }
        let point = |x: i64, z: i64| [Num::int(x), Num::int(z)];
        let paths = [
            ExitPathSpec {
                start: point(3, 0),
                end: point(6, 0),
                when: when[0],
            },
            ExitPathSpec {
                start: point(0, 3),
                end: point(0, 6),
                when: when[1],
            },
        ];
        let mut specs = ByIdBuilder::default();
        for (unit_type, spec) in game.resource::<ById<UnitType, EnterSpec>>() {
            let paths = if unit_type == rides.humvee {
                Box::new(paths)
            } else {
                spec.exit_paths.clone()
            };
            let spec = EnterSpec {
                exit_paths: paths,
                ..spec.clone()
            };
            specs.set(unit_type, spec);
        }
        specs.build().load_into(game);
        let walking = Units::type_named(game, "walking caster").unwrap();
        let circle = BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), Layer::FIRST);
        Units::give_type(game, walking, circle);
        let humvee = container(game, rides.humvee, 0, 0, Some(0));
        let facing = Facing::of(Num::int(90));
        game.insert_parts(humvee, facing);
        let x = radius.unwrap_or(0) + 1;
        let units = [x, -x, x].map(|x| {
            let unit = rider(game, "walking caster", x, 0, 0);
            enter(game, 0, unit, humvee);
            unit
        });
        assert_eq!(riders(game, humvee), units);
        Self {
            humvee,
            facing,
            units,
        }
    }
}

#[test]
fn riders_leave_by_their_containers_exit_paths_in_turn() {
    /// A rider as it came out: where it stands, where it walks to and whether it faces as its
    /// container.
    #[derive(Debug, PartialEq)]
    struct Out {
        unit: StableId,
        cell: Option<(i64, i64)>,
        to: Option<Vec3>,
        faces: bool,
    }
    // Three riders leave a humvee by its first exit path, its second and its first again, each at
    // the free cell nearest its path's start, the lower of those as near first, faced as the
    // humvee, and walks to its end (04-capabilities/interaction.md, A rider leaves by its
    // container's exit path).
    let (mut game, rides) = Rides::load();
    let PathsOut {
        humvee,
        facing,
        units,
    } = PathsOut::load(&mut game, rides, None);
    // Each as it comes out, the humvee's 2 ticks apart: where it stands, where it walks to and
    // whether it faces as the humvee.
    let mut left: Vec<Out> = Vec::new();
    order(&mut game, 0, humvee, OrdersDirective::Evacuate);
    for _ in 0..5 {
        for unit in units {
            let out = outside(&game, &[unit])[0];
            if out.is_some() && left.iter().all(|was| was.unit != unit) {
                left.push(Out {
                    unit,
                    cell: out,
                    to: game.part::<Destination>(unit).get(),
                    faces: *game.part::<Facing>(unit) == facing,
                });
            }
        }
        game.step();
    }
    let first = |unit| Out {
        unit,
        cell: Some((-1, -7)),
        to: Some(Vec3::new(Num::ZERO, Num::ZERO, Num::int(-6))),
        faces: true,
    };
    let second = Out {
        unit: units[1],
        cell: Some((5, -1)),
        to: Some(Vec3::new(Num::int(6), Num::ZERO, Num::ZERO)),
        faces: true,
    };
    assert_eq!(left, [first(units[0]), second, first(units[2])]);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_lets_its_riders_out_by_the_paths_its_tags_open() {
    // The humvee of two exit paths, the first open while it holds `left` and the second while it
    // holds `right`: with `right` alone each rider takes the second, with `left` the first, and
    // with neither the way out of a container of no path, at the cell nearest it (a container's
    // frame turned as the humvee's is; 04-capabilities/interaction.md, An exit path may wait for
    // its container's tags).
    let out = |held: Option<&str>| {
        let (mut game, rides) = Rides::books();
        Units::declare_tags(&mut game, ["left", "right"]);
        Players::spawn(&mut game, 2, 1);
        let when =
            ["left", "right"].map(|tag| Some(Filter::of_match(&game, &format!("all:{tag}"))));
        let PathsOut { humvee, units, .. } = PathsOut::load_when(&mut game, rides, None, &when);
        let tags = game.resource::<MatchNames>().tags();
        let tags = held.map(|held| TagSet::from([tags.named(held).unwrap()]));
        game.insert_parts(
            humvee,
            UnitTags {
                tags: tags.unwrap_or(TagSet::NONE),
                ..UnitTags::default()
            },
        );
        order(&mut game, 0, humvee, OrdersDirective::Evacuate);
        let first = outside(&game, &units[..1])[0];
        assert_eq!(failed(&mut game), []);
        (first, game.part::<Destination>(units[0]).get())
    };
    let end = |x: i64, z: i64| Some(Vec3::new(Num::int(x), Num::ZERO, Num::int(z)));
    assert_eq!(out(Some("left")), (Some((-1, -7)), end(0, -6)));
    assert_eq!(out(Some("right")), (Some((5, -1)), end(6, 0)));
    assert_eq!(out(None).1, None);
}

#[test]
fn a_container_stands_still_for_the_riders_it_lets_out_which_stand_in_its_body_until_it_leaves() {
    // The humvee of the exit paths, of a body of 7 m, so each path's end, 6 m off, lies in it. Its
    // riders come out in it and walk to their ends through it, the third to the end the first
    // stands at, and stand there in its body, which neither moves aside for them nor parts from
    // them: the first at (0, −6), the second at (6, 0), and the third short of the first, by
    // (−1, −4.5), at the crowd of its goal. The first, walked on to (0, −10), passes through it
    // out of its body, and parts from it from then on; the other two stand where they stood, still
    // in its body (04-capabilities/navigation.md, A container stands still for the riders it lets
    // out).
    let (mut game, rides) = Rides::load();
    let PathsOut { humvee, units, .. } = PathsOut::load(&mut game, rides, Some(7));
    order(&mut game, 0, humvee, OrdersDirective::Evacuate);
    let now = game.now().get();
    game.run_until(now + 40);
    let at = |game: &Match, unit| game.part::<Position>(unit).get();
    assert_eq!(at(&game, humvee), Vec3::ZERO);
    let stood = units.map(|unit| at(&game, unit));
    assert_eq!(
        units.map(|unit| ground(&game, unit)),
        [(0, -12), (12, 0), (-2, -9)]
    );
    for unit in units {
        assert_eq!(game.part::<Destination>(unit).get(), None);
        assert_eq!(game.part::<Leaving>(unit).container(), Some(humvee));
    }
    let to = GroundPoint::new(Num::ZERO, Num::int(-10));
    order(&mut game, 0, units[0], OrdersDirective::Move { to });
    let now = game.now().get();
    game.run_until(now + 30);
    assert_eq!(at(&game, humvee), Vec3::ZERO);
    assert_eq!(
        at(&game, units[0]),
        Vec3::new(Num::ZERO, Num::ZERO, Num::int(-10))
    );
    assert_eq!(*game.part::<Leaving>(units[0]), Leaving::default());
    for at_of in [1, 2] {
        assert_eq!(at(&game, units[at_of]), stood[at_of]);
        assert_eq!(game.part::<Leaving>(units[at_of]).container(), Some(humvee));
    }
    assert_eq!(failed(&mut game), []);
}

#[test]
fn an_assault_transports_attack_lets_out_each_rider_above_its_share_of_life() {
    // A humvee, an assault transport of half a life, holds 2 riders; the first hurt to half its
    // life, 250 of 500, stays, and the second, whole, leaves as the humvee is ordered to
    // attack-move (04-capabilities/interaction.md, A transport may assault).
    let (mut game, rides) = Rides::load();
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let [hurt, whole] = [1, -1].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    enter(&mut game, 0, hurt, humvee);
    enter(&mut game, 0, whole, humvee);
    assert_eq!(riders(&game, humvee), [hurt, whole]);
    let entity = game.unit_entity(hurt);
    game.get_mut::<Life>(entity).unwrap().take(Num::int(250));
    let to = GroundPoint::new(Num::int(9), Num::ZERO);
    order(&mut game, 0, humvee, OrdersDirective::AttackMove { to });
    game.step();
    assert_eq!(riders(&game, humvee), [hurt]);
    assert!(!is_out(&mut game, whole));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_that_heals_takes_a_hurt_rider_alone_and_lets_it_out_once_whole() {
    // A hospital refuses a whole walking caster, at its order and at its entry, and takes one hurt
    // to 499 of 500, which stays while hurt and leaves in the tick its life comes whole
    // (04-capabilities/interaction.md, A container may heal its riders whole).
    let (mut game, rides) = Rides::load();
    let hospital = container(&mut game, rides.hospital, 0, 0, Some(0));
    let [hurt, whole, late] = [1, -1, 2].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    let life = |game: &mut Match, unit: StableId, change: fn(&mut Life)| {
        let entity = game.unit_entity(unit);
        change(&mut game.get_mut::<Life>(entity).unwrap());
    };
    let entry = |game: &mut Match, rider: StableId| {
        let entity = game.unit_entity(rider);
        let read = move |using: Using<'_, '_>| using.entry(entity, hospital).is_some();
        game.run_system_once(read).unwrap()
    };
    assert!(!entry(&mut game, whole));
    enter(&mut game, 0, whole, hospital);
    assert_eq!(riders(&game, hospital), []);
    for unit in [hurt, late] {
        life(&mut game, unit, |life| {
            assert_eq!(life.take(Num::ONE), Num::ONE);
        });
    }
    assert!(entry(&mut game, hurt));
    // A rider ordered in hurt and whole by its entry's resolve is refused there.
    let now = game.now().get();
    order(
        &mut game,
        0,
        late,
        OrdersDirective::Enter { target: hospital },
    );
    life(&mut game, late, Life::fill);
    game.run_until(now + 4);
    assert_eq!(riders(&game, hospital), []);
    enter(&mut game, 0, hurt, hospital);
    assert_eq!(riders(&game, hospital), [hurt]);
    game.steps(3);
    assert_eq!(riders(&game, hospital), [hurt]);
    life(&mut game, hurt, Life::fill);
    game.step();
    assert_eq!(riders(&game, hospital), []);
    assert!(!is_out(&mut game, hurt));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn riders_called_out_leave_at_their_exit_times_and_those_inside_go_with_their_container() {
    // A crawler's 2 riders, which it came with, called out as a sale starts: they leave a tick
    // apart, by its exit time (04-capabilities/interaction.md, A sold container lets its riders
    // out).
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    let crawler = container(&mut game, rides.crawler, 0, 0, Some(0));
    let carried = riders(&game, crawler);
    let entity = game.unit_entity(crawler);
    game.trigger(RidersCalledOut { entity });
    game.step();
    assert_eq!(riders(&game, crawler), [carried[1]]);
    game.step();
    assert_eq!(riders(&game, crawler), []);
    // The riders of a container that leaves the match go with it, however it leaves: taken out,
    // as a sale's end takes it, or as its timed life ends, with the next tick.
    let in_match = |game: &Match, units: &[StableId]| -> Vec<bool> {
        let held = units.iter().map(|&unit| game.entity_of(unit).is_some());
        held.collect()
    };
    for timed in [false, true] {
        let other = container(&mut game, rides.crawler, 6, 0, Some(0));
        let inside = riders(&game, other);
        assert_eq!(in_match(&game, &inside), [true, true]);
        if timed {
            let ends = game.now().get() + 1;
            game.insert_parts(other, Lifespan::until(Tick::new(ends)));
            game.step();
            assert_eq!(game.entity_of(other), None, "its life ended");
        } else {
            let entity = game.unit_entity(other);
            game.remove_units(&[entity]);
        }
        assert_eq!(in_match(&game, &inside), [false, false], "timed: {timed}");
    }
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_rider_that_leaves_the_match_leaves_its_container() {
    // Two walking casters ride a humvee. The first leaves the match alone: the humvee holds it no
    // more, and still holds the second, so its tag stays, and the match restores, as no container
    // names a rider that is gone. The second leaves: the humvee is empty, its tag off.
    let (mut game, rides) = Rides::load();
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let [first, second] = [1, -1].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    for rider in [first, second] {
        enter(&mut game, 0, rider, humvee);
    }
    assert_eq!(riders(&game, humvee), [first, second]);
    for (leaves, held, holds) in [(first, vec![second], true), (second, vec![], false)] {
        let entity = game.unit_entity(leaves);
        game.remove_units(&[entity]);
        assert_eq!(game.entity_of(leaves), None);
        assert_eq!(riders(&game, humvee), held);
        assert_eq!(holding(&game, humvee), holds);
        Release::restore_into(&game, &mut Rides::books().0);
    }
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_that_leaves_takes_its_riders_riders() {
    // A crawler, which here rides too, with its 2 riders inside, enters a humvee: the humvee
    // holds it, and it its own. The humvee leaves the match: the crawler goes with it, and the
    // crawler's riders with the crawler.
    let (mut game, rides) = Rides::books();
    Units::give_type(&mut game, rides.crawler, UseSlot::new(USES));
    let size = RiderSize::new(NonZero::new(1).unwrap());
    Units::give_type(&mut game, rides.crawler, size);
    Players::spawn(&mut game, 2, 1);
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let slots = TimedSlots::new(ActionSlots::new([]).with_empty(USES, 1));
    let crawler = Spawn::of(rides.crawler, (1, 0, 0))
        .team(Team::new(0))
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    let inside = riders(&game, crawler);
    assert_eq!(inside.len(), 2);
    enter(&mut game, 0, crawler, humvee);
    assert_eq!(riders(&game, humvee), [crawler]);
    assert_eq!(riders(&game, crawler), inside);
    let entity = game.unit_entity(humvee);
    game.remove_units(&[entity]);
    let left: Vec<StableId> = [vec![humvee, crawler], inside].concat();
    let held: Vec<bool> = (left.iter())
        .map(|&unit| game.entity_of(unit).is_some())
        .collect();
    assert_eq!(held, [false; 4]);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_fall_lets_every_rider_out_dealt_its_containers_share_and_its_full_share_starts_their_exits() {
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    // A humvee that dies deals each rider half its life, 250; a bunker all of it, which kills
    // them; a crawler's 2 riders, which it came with, a tenth, 50.
    let humvee = container(&mut game, rides.humvee, -6, 0, Some(0));
    let bunker = container(&mut game, rides.bunker, 6, 0, Some(0));
    let crawler = container(&mut game, rides.crawler, 0, 0, Some(0));
    let carried = riders(&game, crawler);
    assert_eq!(carried.len(), 2);
    let in_humvee = rider(&mut game, "walking caster", -5, 0, 0);
    let in_bunker = rider(&mut game, "walking caster", 4, 0, 0);
    enter(&mut game, 0, in_humvee, humvee);
    enter(&mut game, 0, in_bunker, bunker);
    for container in [humvee, bunker, crawler] {
        Combat::queue_damage(&mut game, None, container, Num::int(500), "true");
    }
    game.step();
    let fallen = [in_humvee, in_bunker, carried[0], carried[1]];
    assert_eq!(
        outside(&game, &fallen),
        [
            Some((-13, -1)),
            Some((11, -3)),
            Some((-1, -1)),
            Some((-1, -1))
        ]
    );
    let lives = fallen.map(|unit| Stats::health(&game, unit));
    assert_eq!(lives, [250, 0, 450, 450]);
    game.step();
    assert!(game.try_part::<Dead>(in_bunker).is_some());
    // A living bunker whose life falls to its `full` share, 175, lets its riders out, at once,
    // its exit of no time.
    let standing = container(&mut game, rides.bunker, -10, 0, Some(0));
    let held = rider(&mut game, "walking caster", -8, 0, 0);
    enter(&mut game, 0, held, standing);
    assert_eq!(riders(&game, standing), [held]);
    Combat::queue_damage(&mut game, None, standing, Num::int(324), "true");
    game.step();
    assert_eq!(riders(&game, standing), [held]);
    Combat::queue_damage(&mut game, None, standing, Num::int(1), "true");
    game.step();
    assert_eq!(Stats::health(&game, standing), 175);
    assert_eq!(riders(&game, standing), []);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_network_shares_its_riders_room_and_exits_and_passes_them_on_as_its_containers_go() {
    // Player 0's three tunnels, of a network of 3 riders, and player 1's one
    // (04-capabilities/interaction.md, A container may share its riders with its player's others).
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    let [first, second, third] =
        [-8, 0, 8].map(|x| container(&mut game, rides.tunnel, x, 0, Some(0)));
    let other = container(&mut game, rides.tunnel, 4, 0, Some(1));
    let [a, b, c, d] = [-7, -9, 1, 9].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    let foreign = rider(&mut game, "walking caster", 5, 1, 0);
    // Two enter the first, one the second: the network is full, so the third takes none, while
    // player 1's tunnel, of a network of its own, takes its rider.
    enter(&mut game, 0, a, first);
    enter(&mut game, 0, b, first);
    enter(&mut game, 0, c, second);
    enter(&mut game, 0, d, third);
    enter(&mut game, 1, foreign, other);
    assert_eq!(riders(&game, first), [a, b]);
    assert_eq!(riders(&game, second), [c]);
    assert_eq!(riders(&game, third), []);
    assert_eq!(outside(&game, &[d]), [Some((18, 0))]);
    assert_eq!(riders(&game, other), [foreign]);
    // An exit the third is ordered of the second's rider lets it out at the third; an evacuation
    // of the second, empty, lets out every rider of the network at the second.
    order(&mut game, 0, third, OrdersDirective::Exit { rider: c });
    assert_eq!(riders(&game, second), []);
    assert_eq!(outside(&game, &[c]), [Some((15, -1))]);
    order(&mut game, 0, second, OrdersDirective::Evacuate);
    assert_eq!(riders(&game, first), []);
    assert_eq!(outside(&game, &[a, b]), [Some((-1, -1)); 2]);
    assert!(!holding(&game, first));
    // The second takes them in again, the third the fourth caster. The second falls: its riders
    // pass to the first tunnel left, by stable id, their lives whole, 500, and still ride.
    enter(&mut game, 0, a, second);
    enter(&mut game, 0, b, second);
    enter(&mut game, 0, d, third);
    Combat::queue_damage(&mut game, None, second, Num::int(500), "true");
    game.step();
    assert_eq!(riders(&game, first), [a, b]);
    assert!(holding(&game, first));
    assert_eq!(game.part::<Riding>(a).container(), first);
    assert!(is_out(&mut game, a));
    assert_eq!([a, b].map(|rider| Stats::health(&game, rider)), [500, 500]);
    // The first leaves the match, as a sale's end takes it: its riders pass to the third, and the
    // match restores.
    let entity = game.unit_entity(first);
    game.remove_units(&[entity]);
    assert_eq!(riders(&game, third), [d, a, b]);
    Release::restore_into(&game, &mut Rides::books().0);
    // A sale starts of the third while a fourth stands: its riders stay; once the fourth is gone,
    // a sale of the third, the last, lets them out.
    let fourth = container(&mut game, rides.tunnel, -4, 0, Some(0));
    let called = |game: &mut Match, tunnel: StableId| {
        let entity = game.unit_entity(tunnel);
        game.trigger(RidersCalledOut { entity });
        game.step();
    };
    called(&mut game, third);
    assert_eq!(riders(&game, third), [d, a, b]);
    let entity = game.unit_entity(fourth);
    game.remove_units(&[entity]);
    called(&mut game, third);
    assert_eq!(riders(&game, third), []);
    // The last tunnel falls with a rider inside: the rider leaves the match with no death.
    enter(&mut game, 0, d, third);
    Combat::queue_damage(&mut game, None, third, Num::int(500), "true");
    game.step();
    assert_eq!(game.entity_of(d), None);
    // Player 1's tunnel, its last, changes to player 0: its rider leaves the match with it.
    let entity = game.unit_entity(other);
    let owner = Some(Owner::new(PlayerSlot::new(0)));
    game.change_side(entity, owner, Team::new(0));
    assert_eq!(game.entity_of(foreign), None);
    assert_eq!(riders(&game, other), []);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_rider_changes_its_container_by_its_type_takes_its_place_and_dooms_it_as_it_gets_off() {
    // A walking caster rides the bike: the bike holds `bike_ridden`, from it, as the tick's stats
    // resolve (04-capabilities/interaction.md, A rider may change its container), and leads its
    // stealth, as the tick's exits leave it (04-capabilities/vision.md, A container may hide as its
    // rider does).
    let (mut game, rides) = Rides::load();
    let bike = container(&mut game, rides.bike, 0, 0, Some(0));
    game.insert_parts(bike, StealthRider::default());
    let lead = |game: &Match| game.part::<StealthRider>(bike).get();
    let [first, second] = [1, -1].map(|x| rider(&mut game, "walking caster", x, 0, 0));
    let caster = rider(&mut game, "caster", -1, 0, 0);
    assert_eq!(lead(&game), None);
    enter(&mut game, 0, first, bike);
    assert_eq!(riders(&game, bike), [first]);
    game.step();
    assert_eq!(
        Stats::carried_modifiers(&game, bike),
        [(rides.ridden, Some(first))]
    );
    assert_eq!(lead(&game), Some(first));
    // A caster, of no change, takes no seat; the second walking caster takes the first's, who
    // comes out, and the bike holds `bike_ridden` from the second.
    enter(&mut game, 0, caster, bike);
    assert_eq!(riders(&game, bike), [first]);
    enter(&mut game, 0, second, bike);
    assert_eq!(riders(&game, bike), [second]);
    assert!(!is_out(&mut game, first));
    assert!(game.try_part::<TimedDeath>(bike).is_none());
    game.step();
    assert_eq!(
        Stats::carried_modifiers(&game, bike),
        [(rides.ridden, Some(second))]
    );
    assert_eq!(lead(&game), Some(second));
    // The second gets off: the bike holds `bike_ridden` no more, takes no rider, and dies 3 ticks
    // after (04-capabilities/interaction.md, An empty container may fall).
    order(&mut game, 0, bike, OrdersDirective::Exit { rider: second });
    let off = game.now().get();
    assert_eq!(riders(&game, bike), []);
    assert_eq!(game.part::<TimedDeath>(bike).tick(), Tick::new(off + 2));
    game.step();
    assert_eq!(Stats::carried_modifiers(&game, bike), []);
    assert_eq!(lead(&game), None);
    enter(&mut game, 0, first, bike);
    assert_eq!(riders(&game, bike), []);
    assert!(game.try_part::<Dead>(bike).is_some());
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_rider_works_inside_from_its_entry_and_ends_its_work_at_once_as_it_leaves() {
    // A walking caster of the work enters the office, its entry resolving in tick 3, where the
    // work pass orders its work; out of the world, it winds up from tick 4, 3 ticks, resolves in
    // 7 and channels from 8, a tick each 3, the first in 11 (04-capabilities/interaction.md, A
    // rider may work inside).
    let (mut game, rides) = Rides::load();
    let office = container(&mut game, rides.office, 0, 0, Some(0));
    let work = (rides.work, SlotKind::new(1), Some(Rank::FIRST));
    let slots = ActionSlots::new([work]).with_empty(USES, 1);
    let parts = (Owner::new(PlayerSlot::new(0)), TimedSlots::new(slots));
    let worker = Spawn::named(&game, "walking caster", (1, 0, 0))
        .parts(parts)
        .place(&mut game);
    enter(&mut game, 0, worker, office);
    assert_eq!(riders(&game, office), [worker]);
    assert!(is_out(&mut game, worker));
    assert_eq!(game.part::<WorkingRider>(worker).action(), rides.work);
    let underway = |game: &Match| game.part::<ActionProgress>(worker).in_progress();
    let next = |game: &Match| match underway(game) {
        Some(InProgress::Channel { next, .. }) => Some(next),
        _ => None,
    };
    assert!(matches!(
        underway(&game),
        Some(InProgress::Order {
            phase: OrderPhase::Ordered,
            ..
        })
    ));
    game.run_until(8);
    assert_eq!(next(&game), Some(Tick::new(11)));
    game.run_until(12);
    assert_eq!(next(&game), Some(Tick::new(14)));
    // Let out, it ends its work at once, with no wind-down, and works no more.
    order(
        &mut game,
        0,
        office,
        OrdersDirective::Exit { rider: worker },
    );
    assert_eq!(riders(&game, office), []);
    assert!(game.try_part::<WorkingRider>(worker).is_none());
    assert_eq!(underway(&game), None);
    game.step();
    assert_eq!(underway(&game), None);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_clear_kills_up_to_its_count_of_the_riders_it_selects_in_their_order() {
    // A humvee holds, in order, a crawler, which holds its own 2 riders, so `holding`, and 2
    // walking casters. Each cast of `purge` clears 1 rider not `holding`: the first the first
    // walking caster, which comes out with no life and dies in the tick of the cast; the second the
    // second; the third none, as the crawler is the one rider left. A cast of `empty`, a clear of
    // no count and no filter, clears every rider: the crawler.
    let (mut game, rides) = Rides::books();
    let not_holding = FilterTag {
        name: DeclaredName::new("holding").unwrap(),
        negated: true,
    };
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let clearing = |clear: ClearEffectData| ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(10),
            )))),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        on_resolve: vec![EffectData {
            does: Box::new(clear),
            to: EffectTo::Reached,
        }],
        ..ActionData::of(unit(), CastData::default())
    };
    let purge = clearing(ClearEffectData {
        count: Some(Number::Value(Scalar::Int(1))),
        riders: TagFilterData::new([not_holding]),
    });
    let purge = Abilities::load_weapon(&mut game, "purge", &purge);
    let empty = clearing(ClearEffectData {
        count: None,
        riders: TagFilterData::default(),
    });
    let empty = Abilities::load_weapon(&mut game, "empty", &empty);
    Units::give_type(&mut game, rides.crawler, UseSlot::new(USES));
    let size = RiderSize::new(NonZero::new(1).unwrap());
    Units::give_type(&mut game, rides.crawler, size);
    Players::spawn(&mut game, 2, 1);
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let slots = TimedSlots::new(ActionSlots::new([]).with_empty(USES, 1));
    let crawler = Spawn::of(rides.crawler, (1, 0, 0))
        .team(Team::new(0))
        .parts((Owner::new(PlayerSlot::new(0)), slots))
        .place(&mut game);
    enter(&mut game, 0, crawler, humvee);
    let first = rider(&mut game, "walking caster", 1, 0, 0);
    enter(&mut game, 0, first, humvee);
    let second = rider(&mut game, "walking caster", 1, 0, 0);
    enter(&mut game, 0, second, humvee);
    assert_eq!(riders(&game, humvee), [crawler, first, second]);
    let caster = Spawn::named(&game, "caster", (-3, 0, 0))
        .parts(Abilities::caster_parts(purge, 1))
        .place(&mut game);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(humvee));
    assert_eq!(riders(&game, humvee), [crawler, second]);
    assert!(game.try_part::<Riding>(first).is_none());
    assert_eq!(Stats::health(&game, first), 0);
    assert!(game.try_part::<Dead>(first).is_some());
    Abilities::cast(&mut game, caster, ActionTarget::Unit(humvee));
    assert_eq!(riders(&game, humvee), [crawler]);
    assert_eq!(Stats::health(&game, second), 0);
    Abilities::cast(&mut game, caster, ActionTarget::Unit(humvee));
    assert_eq!(riders(&game, humvee), [crawler]);
    assert!(holding(&game, humvee));
    assert_eq!(Stats::health(&game, crawler), 500);
    let emptier = Spawn::named(&game, "caster", (-3, 0, 0))
        .parts(Abilities::caster_parts(empty, 1))
        .place(&mut game);
    Abilities::cast(&mut game, emptier, ActionTarget::Unit(humvee));
    assert_eq!(riders(&game, humvee), []);
    assert_eq!(Stats::health(&game, crawler), 0);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_capture_gives_its_target_its_casters_side_but_never_a_free_building() {
    // Player 0's caster, on team 0, casts `capture` at player 1's humvee on team 1: the humvee
    // takes player 0 and team 0, and a second cast changes nothing. A cast at a bunker of no
    // player on team 2 leaves it so, as a free building takes its riders' side alone. A script's
    // `ctx.capture(target, caster)` at player 1's second humvee does as the list does.
    let (mut game, rides) = Rides::load();
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let keys = ActionKeys {
        range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
            Num::int(10),
        )))),
        ..ActionData::of(unit(), CastData::default()).keys
    };
    let listed = ActionData {
        keys: keys.clone(),
        on_resolve: vec![EffectData {
            does: Box::new(CaptureEffectData::default()),
            to: EffectTo::Reached,
        }],
        ..ActionData::of(unit(), CastData::default())
    };
    let captures = Abilities::load_weapon(&mut game, "capture", &listed);
    let scripted = ActionData {
        keys: ActionKeys {
            script: Some(PackagePath::parse("seize.rhai").unwrap()),
            ..keys
        },
        ..ActionData::of(unit(), CastData::default())
    };
    let seize = "fn on_resolve(ctx, caster, target) { ctx.capture(target, caster); }";
    let pressed = "fn on_resolve(ctx, caster, target) {
        let team = if target.owner == caster.owner { \"free\" } else { \"one\" };
        ctx.capture(target.id, caster.owner, team);
    }";
    let pressed = Abilities::load(&mut game, "press", &scripted, pressed);
    let scripted = Abilities::load(&mut game, "seize", &scripted, seize);
    let mut names = Names::default();
    for name in ["zero", "one", "free"] {
        names.add(name);
    }
    let teams = Teams::new(Arc::new(names), [1, 1, 0], vec![Team::new(0), Team::new(1)]);
    MatchNames::amend(&mut game, |_, names| names.set_teams(Arc::new(teams)));
    let release = ActionData {
        on_resolve: vec![EffectData {
            does: Box::new(CaptureEffectData {
                team: Some(DeclaredName::new("free").unwrap()),
            }),
            to: EffectTo::Reached,
        }],
        ..listed
    };
    let release = Abilities::load_weapon(&mut game, "release", &release);
    let side = |game: &Match, unit: StableId| {
        let owner = game.try_part::<Owner>(unit);
        let owner = owner.map(|owner| owner.player_slot().get());
        (owner, game.part::<Team>(unit).get())
    };
    let caster = |game: &mut Match, action: ActionId| {
        Spawn::named(game, "caster", (-3, 0, 0))
            .team(Team::new(0))
            .parts(Abilities::caster_parts(action, 1))
            .place(game)
    };
    let (capturer, seizer) = (caster(&mut game, captures), caster(&mut game, scripted));
    let humvee = container(&mut game, rides.humvee, 0, 1, Some(1));
    let bunker = container(&mut game, rides.bunker, 2, 2, None);
    let second = container(&mut game, rides.humvee, 4, 1, Some(1));
    Abilities::cast(&mut game, capturer, ActionTarget::Unit(humvee));
    assert_eq!(side(&game, humvee), (Some(0), 0));
    Abilities::cast(&mut game, capturer, ActionTarget::Unit(humvee));
    assert_eq!(side(&game, humvee), (Some(0), 0));
    Abilities::cast(&mut game, capturer, ActionTarget::Unit(bunker));
    assert_eq!(side(&game, bunker), (None, 2));
    assert_eq!(side(&game, second), (Some(1), 1));
    Abilities::cast(&mut game, seizer, ActionTarget::Unit(second));
    assert_eq!(side(&game, second), (Some(0), 0));
    // A capture that names the team `free` gives the humvee that team and no player, whatever
    // its caster's side (04-capabilities/interaction.md, A capture is an
    // effect).
    let releaser = caster(&mut game, release);
    Abilities::cast(&mut game, releaser, ActionTarget::Unit(humvee));
    assert_eq!(side(&game, humvee), (None, 2));
    assert_eq!(failed(&mut game), []);
    // A script's `ctx.capture(id, player, team)` keeps player 0's humvee its on `free`, which holds
    // no player, and fails on `one`, player 1's.
    let presser = caster(&mut game, pressed);
    Abilities::cast(&mut game, presser, ActionTarget::Unit(second));
    assert_eq!(side(&game, second), (Some(0), 2));
    assert_eq!(failed(&mut game), []);
    Abilities::cast(&mut game, presser, ActionTarget::Unit(humvee));
    assert_eq!(side(&game, humvee), (None, 2));
    let refused = FailureKind::Api(InteractionRefusal::PlayerOffTeam.refused());
    let failures = failed(&mut game);
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].kind, refused);
}

#[test]
fn a_script_reads_a_containers_riders_and_the_room_it_has_left() {
    // A cast's script reads its target's passengers, its room left, the room its caster, of size
    // 2, would take and whether it is a garrison, and the container each rider rides, and fails
    // when they are not as expected. Player 0's humvee of 3 by sizes holds a walking caster, of
    // size 1: 3 - 1 = 2 left, of which the caster takes 2. Player 0's two tunnels of 3, one each,
    // share the room their network has left, 3 - 1 = 2, the second holding no rider itself, and
    // the caster takes 1. A caster is no container: none inside, and no room. The bunker of 2,
    // which captures, is the one garrison, and takes the caster as one rider. The walking caster
    // rides the humvee, the other the tunnel, and the bare caster nothing. A second probe expects
    // of the second tunnel what the humvee reads, and fails, as the script's check does.
    let (mut game, rides) = Rides::load();
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let tunnel = container(&mut game, rides.tunnel, 2, 0, Some(0));
    let other = container(&mut game, rides.tunnel, 4, 0, Some(0));
    let bunker = container(&mut game, rides.bunker, 8, 0, Some(0));
    let walker = rider(&mut game, "walking caster", 1, 0, 0);
    let tunneler = rider(&mut game, "walking caster", 3, 0, 0);
    let bare = Spawn::named(&game, "caster", (6, 0, 0))
        .team(Team::new(0))
        .place(&mut game);
    let id = |unit: StableId| u64::from(unit);
    let rides_in = format!("{} {} none", id(humvee), id(tunnel));
    let expected = [
        (humvee, format!("[{}] 2 2 false {rides_in}", id(walker))),
        (tunnel, format!("[{}] 2 1 false {rides_in}", id(tunneler))),
        (other, format!("[] 2 1 false {rides_in}")),
        (bunker, format!("[] 2 1 true {rides_in}")),
        (bare, format!("[]   false {rides_in}")),
    ];
    let entry = |unit: StableId, read: &str| format!("\"{}\": \"{read}\"", id(unit));
    let table: Vec<String> = (expected.iter())
        .map(|(unit, read)| entry(*unit, read))
        .collect();
    let script = format!(
        "fn on_resolve(ctx, caster, target) {{ let expected = #{{ {} }}; \
         let rides = []; for id in [{}, {}, {}] {{ let c = ctx.container_of(id); \
         rides.push(if c == () {{ \"none\" }} else {{ `${{c.id}}` }}); }} \
         let read = `${{target.passengers}} ${{target.room}} ${{target.room_of(caster)}} \
         ${{target.is_garrison}} ${{rides[0]}} ${{rides[1]}} ${{rides[2]}}`; \
         if read != expected[`${{target.id}}`] {{ throw read; }} }}",
        table.join(", "),
        id(walker),
        id(tunneler),
        id(bare),
    );
    let wrong = script.replace(&entry(other, &expected[2].1), &entry(other, &expected[0].1));
    let unit = || Targeting::Unit(vec![FilterData::parse("all").unwrap()]);
    let data = ActionData {
        keys: ActionKeys {
            range: Some(Ranked::One(RangeField::Range(ActionRange::meters(
                Num::int(20),
            )))),
            script: Some(PackagePath::parse("probe.rhai").unwrap()),
            ..ActionData::of(unit(), CastData::default()).keys
        },
        ..ActionData::of(unit(), CastData::default())
    };
    let [probe, checker] = [("probe", &script), ("wrong", &wrong)].map(|(name, text)| {
        let action = Abilities::load(&mut game, name, &data, text);
        Spawn::named(&game, "caster", (-3, 0, 0))
            .team(Team::new(0))
            .parts(Abilities::caster_parts(action, 1))
            .place(&mut game)
    });
    enter(&mut game, 0, walker, humvee);
    enter(&mut game, 0, tunneler, tunnel);
    for (target, _) in &expected {
        Abilities::cast(&mut game, probe, ActionTarget::Unit(*target));
    }
    assert_eq!(failed(&mut game), []);
    Abilities::cast(&mut game, checker, ActionTarget::Unit(other));
    assert_eq!(failed(&mut game).len(), 1);
}

#[test]
fn a_riders_timers_wait_inside_and_act_on_its_first_tick_out() {
    let (mut game, rides) = Rides::load();
    // A rider whose life ends with tick 10 enters in tick 3: its end comes inside, where nothing
    // visits it, and acts on its first tick out, tick 14, which its exit's Resolve starts.
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let rider = rider(&mut game, "walking caster", 1, 0, 0);
    game.insert_parts(rider, Lifespan::until(Tick::new(10)));
    enter(&mut game, 0, rider, humvee);
    game.run_until(14);
    assert_eq!(riders(&game, humvee), [rider]);
    order(&mut game, 0, humvee, OrdersDirective::Exit { rider });
    assert_eq!(game.entity_of(rider), None);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_rider_takes_a_modifier_added_while_it_rides() {
    // The one route that adds a modifier reaches a unit out of the world, as an object research
    // gives one to each unit of its player, a rider among them: the rider holds it at once,
    // from its source, and still as it comes out.
    let (mut game, rides) = Rides::load();
    let (_, garrisoned) = arm(&mut game);
    let humvee = container(&mut game, rides.humvee, 0, 0, Some(0));
    let rider = rider(&mut game, "walking caster", 1, 0, 0);
    enter(&mut game, 0, rider, humvee);
    assert!(is_out(&mut game, rider));
    assert_eq!(Stats::carried_modifiers(&game, rider), []);
    Stats::apply(&mut game, rider, garrisoned, Some(humvee));
    let held = [(garrisoned, Some(humvee))];
    assert_eq!(Stats::carried_modifiers(&game, rider), held);
    order(&mut game, 0, humvee, OrdersDirective::Exit { rider });
    game.steps(2);
    assert!(!is_out(&mut game, rider));
    assert_eq!(Stats::carried_modifiers(&game, rider), held);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_of_a_payload_comes_with_its_riders_inside() {
    let (mut game, rides) = Rides::load();
    let crawler = container(&mut game, rides.crawler, 0, 0, Some(0));
    let carried = riders(&game, crawler);
    assert_eq!(carried.len(), 2);
    for &rider in &carried {
        assert!(is_out(&mut game, rider));
        assert_eq!(game.part::<Riding>(rider).container(), crawler);
        assert_eq!(game.part::<Owner>(rider).player_slot().get(), 0);
        assert!(game.try_part::<SeeingRider>(rider).is_none());
    }
    assert!(holding(&game, crawler));
    // Its first tick runs with them inside.
    game.step();
    assert_eq!(riders(&game, crawler), carried);
    assert_eq!(failed(&mut game), []);
}

/// The units of `unit_type`, living or dead, by stable id.
fn of_type(game: &mut Match, unit_type: UnitType) -> Vec<StableId> {
    let mut units = game.query::<(&StableId, &UnitType)>();
    let mut found: Vec<StableId> = units
        .iter(game)
        .filter(|&(_, &of)| of == unit_type)
        .map(|(&id, _)| id)
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn a_spawn_inside_a_parachute_sinks_to_its_point_and_lets_its_rider_out_as_it_lands() {
    // A plane at 8 m drops a walking caster inside a chute, which sinks a meter a tick from where
    // the plane is, walks a meter a tick, toward the point the drop reached when it says so, lets
    // its rider out as it stands on the ground, and dies as its rider left.
    let drop = |to_reached: bool| {
        let (mut game, rides) = Rides::load();
        let core = UnitTypeCore::default();
        let hz = Num::int(NonZeroI64::from(game.resource::<MatchRate>().hz()).get());
        let chute = Units::load_type(&mut game, TypeScope::Mode, "chute", &core);
        Abilities::give_combatant(&mut game, chute);
        let spec = EnterSpec {
            exit: Ticks::ZERO,
            lands: true,
            scuttle: Some(Ticks::ZERO),
            ..game
                .resource::<ById<UnitType, EnterSpec>>()
                .get(rides.humvee)
                .unwrap()
                .clone()
        };
        Units::give_type(&mut game, chute, spec);
        Units::give_type(&mut game, chute, MoveStep::new(Num::ONE).unwrap());
        let sinks = FlightData::new(Num::ZERO, FlightRise::Climb(hz), Num::ZERO).unwrap();
        Navigation::load_flight(&mut game, chute, sinks);
        let plane = Units::load_type(&mut game, TypeScope::Mode, "plane", &core);
        Abilities::give_combatant(&mut game, plane);
        let flies = FlightData::new(Num::int(8), FlightRise::Climb(hz), Num::ZERO).unwrap();
        Navigation::load_flight(&mut game, plane, flies);
        let trooper = Units::load_type(&mut game, TypeScope::Mode, "trooper", &core);
        Abilities::give_combatant(&mut game, trooper);
        let rider = SpawnEffectData {
            count: None,
            scatter: None,
            unit_type: DeclaredName::new("trooper").unwrap(),
            team: None,
            duration_ms: None,
            duration_ms_max: None,
            dies: false,
            stick: None,
            tethered: None,
            border: None,
            clear: None,
            inherits: None,
            inside: Some(SpawnInsideData {
                unit_type: DeclaredName::new("chute").unwrap(),
                to_reached,
            }),
            open_within: None,
            turned: false,
        };
        let data = ActionData {
            on_resolve: vec![EffectData {
                does: Box::new(rider),
                to: EffectTo::Source,
            }],
            ..ActionData::of(Targeting::Point, CastData::default())
        };
        let weapon = Abilities::load_weapon(&mut game, "drop", &data);
        let plane = Spawn::of(plane, (0, 8, 0))
            .parts(Abilities::caster_parts(weapon, 1))
            .place(&mut game);
        game.step();
        Abilities::cast(&mut game, plane, ActionTarget::Point(Vec3::from((3, 0, 0))));
        (game, chute, trooper)
    };
    // From the tick after the cast's, 3, the chute sinks from 7 m to the ground at tick 10, where
    // its rider, inside it until then, comes out where it stands, and it dies the tick after, as
    // its scuttle is none. Under the point it walks to x = 3 in 3 ticks as it sinks.
    for (to_reached, xs) in [(false, [0; 8]), (true, [1, 2, 3, 3, 3, 3, 3, 3])] {
        let (mut game, chute, trooper) = drop(to_reached);
        game.step();
        let [chute] = of_type(&mut game, chute)[..] else {
            panic!("one chute");
        };
        let [rider] = riders(&game, chute)[..] else {
            panic!("one rider");
        };
        assert_eq!(game.part::<UnitType>(rider), &trooper);
        assert_eq!(game.now().get(), 3);
        assert_eq!(game.part::<Riding>(rider).container(), chute);
        assert_eq!(game.part::<Owner>(rider).player_slot().get(), 0);
        for (tick, x) in (3..=10).zip(xs) {
            if tick > 3 {
                game.step();
            }
            let height = 10 - tick;
            let at = Vec3::from((x, height, 0));
            assert_eq!(game.part::<Position>(chute).get(), at, "tick {tick}");
            let inside = tick < 10;
            assert_eq!(is_out(&mut game, rider), inside, "tick {tick}");
            assert_eq!(
                riders(&game, chute),
                if inside { vec![rider] } else { vec![] }
            );
            if !inside {
                assert_eq!(game.part::<Position>(rider).get(), at);
            }
            assert!(game.try_part::<Dead>(chute).is_none());
        }
        game.step();
        assert!(game.try_part::<Dead>(chute).is_some());
        assert!(game.try_part::<Dead>(rider).is_none());
        assert_eq!(failed(&mut game), []);
    }
}

/// Arms the walking caster as a rider that fires: a weapon of 10 damage, an attack each 3 ticks,
/// that reaches 2 m and winds up none, its damage and its range each stretched by the stat
/// `attack_damage`, the third of the match's, and a scan each 100 ms of its enemies; and loads the
/// modifier `garrisoned`, which adds 0.5 of that stat. The weapon's slot, beside its use slot.
fn arm(game: &mut Match) -> (ActionSlots, ModifierId) {
    let bonus = StatId::new(2);
    let weapon = TestWeapon {
        rate: Rate::period([Ticks::new(3)]),
        damage: WeaponDamage::Amount {
            amounts: PerRank::of([Num::int(10)]),
            bonus: Some(BonusStats::from([bonus])),
        },
        range_bonus: Some(RangeBonus::from([bonus])),
        ..TestWeapon::new(
            Filter::of_match(game, "enemies"),
            ActionRange::meters(Num::int(2)),
            Ticks::ZERO,
        )
    };
    let weapon = Combat::add_weapon(game, weapon);
    let walking = Units::type_named(game, "walking caster").unwrap();
    Stats::give_type_stats(game, walking, &[Num::ZERO; 4]);
    Orders::load_acquire(game, walking, 100, &["enemies"]);
    let data = Toml::parse::<ModifierData>("stats = { attack_damage = { add = \"0.5\" } }");
    Stats::load_modifier(game, PackageIndex::MODE, "garrisoned", &data.unwrap(), None);
    let garrisoned = Stats::modifier(game, PackageIndex::MODE, "garrisoned").unwrap();
    let slots = ActionSlots::new([(weapon, SlotKind::new(1), Some(Rank::FIRST))]);
    (slots.with_empty(USES, 1), garrisoned)
}

/// Player 0's armed walking caster at `x` on team 0.
fn gunner(game: &mut Match, slots: &ActionSlots, x: i16) -> StableId {
    let parts = (
        Owner::new(PlayerSlot::new(0)),
        TimedSlots::new(slots.clone()),
    );
    Spawn::named(game, "walking caster", (x, 0, 0))
        .parts(parts)
        .place(game)
}

/// A combatant of team 1, of 500 life, at the point `(x, z)` in halves of a meter.
fn foe(game: &mut Match, x: i64, z: i64) -> StableId {
    Spawn::named(game, "combatant", halves(x, z))
        .team(Team::new(1))
        .place(game)
}

#[test]
fn a_rider_fires_from_its_container_as_its_fire_lets_it_with_the_containers_modifier() {
    let (mut game, rides) = Rides::load();
    let (slots, garrisoned) = arm(&mut game);
    // Humvees that let their riders fire from their place, the second with `garrisoned`; and a
    // third that lets none fire.
    let fires = |modifier| EnterSpec {
        fire: FireSpec::Center(Filter::of_match(&game, "all")),
        modifier,
        ..game
            .resource::<ById<UnitType, EnterSpec>>()
            .get(rides.humvee)
            .unwrap()
            .clone()
    };
    let [plain, held, closed] = [
        fires(None),
        fires(Some(garrisoned)),
        EnterSpec {
            fire: FireSpec::None,
            ..fires(None)
        },
    ];
    let types: Vec<UnitType> = [
        ("open humvee", plain),
        ("garrison humvee", held),
        ("closed humvee", closed),
    ]
    .into_iter()
    .map(|(name, spec)| {
        let core = UnitTypeCore::default();
        let humvee = Units::load_type(&mut game, TypeScope::Mode, name, &core);
        Abilities::give_combatant(&mut game, humvee);
        Units::give_type(&mut game, humvee, spec);
        Units::give_type(&mut game, humvee, MoveStep::new(Num::ONE).unwrap());
        humvee
    })
    .collect();
    // Each 20 m apart on x, each rider beside its humvee, and a foe 2.5 m from the open and the
    // garrison humvee on z, past the weapon's 2 m and within its 3 m stretched by `garrisoned`, and
    // 1.5 m from the closed one, within its reach.
    let mut placed: Vec<(StableId, StableId, StableId)> = Vec::new();
    for (at, (&humvee_type, z)) in types.iter().zip([5, 5, 3]).enumerate() {
        let x = i16::try_from(at).unwrap() * 20;
        let humvee = container(&mut game, humvee_type, x, 0, Some(0));
        // Each holds an breaks, as a container of a stealth does, which vision would give it.
        game.insert_parts(humvee, BreakTicks::default());
        let rider = gunner(&mut game, &slots, x + 1);
        enter(&mut game, 0, rider, humvee);
        let target = foe(&mut game, i64::from(x) * 2, z);
        placed.push((humvee, rider, target));
    }
    let lives = |game: &Match| -> Vec<i64> {
        placed
            .iter()
            .map(|&(.., target)| Stats::health(game, target))
            .collect()
    };
    // The garrison humvee's rider struck 5 times by now, each 10 × 1.5 = 15, from 2.5 m; the
    // open one's foe stands past its reach, and the closed one's rider fires at nothing.
    let first = game.resource::<SimTick>().start();
    game.steps(12);
    assert_eq!(lives(&game), [500, 425, 500]);
    assert!(game.try_part::<FiringRider>(placed[2].1).is_none());
    // The garrison humvee's rider attacks from it in the last of the 12 ticks, which its
    // breaks records (04-capabilities/vision.md, A break comes by a contract); the closed one's,
    // which does not fire from it, none.
    let attacking =
        |game: &Match, at: usize| game.part::<BreakTicks>(placed[at].0).riders_attacking();
    assert_eq!(attacking(&game, 1), Some(first.after(Ticks::new(11))));
    assert_eq!(attacking(&game, 2), None);
    // The open humvee drives a meter toward its foe, to 1.5 m off, its rider with it: the rider
    // strikes twice for 10 as it comes.
    let to = GroundPoint::new(Num::ZERO, Num::ONE);
    order(&mut game, 0, placed[0].0, OrdersDirective::Move { to });
    game.steps(6);
    assert_eq!(ground(&game, placed[0].1), (0, 2));
    assert_eq!(lives(&game), [480, 395, 500]);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_container_lists_its_riders_types_and_a_scan_ranks_it_by_its_best() {
    // Three humvees of player 1, each 1 m past an armed walking caster of player 0 that scans for
    // enemies within 2 m, and a foe 0.5 m past each caster; the second and the third humvee hold
    // a walking caster of player 1. Of the set 0, in which each foe takes 5, each walking caster 9
    // and each humvee 1, the first caster takes its foe over its empty humvee, and the second its
    // humvee, which takes 9 of its rider; of the set 1, the same but each humvee 0, the third
    // caster takes its foe, as a container of 0 is never taken, whatever it holds
    // (04-capabilities/control.md, A unit may rank its targets by a set of priorities).
    let (mut game, rides) = Rides::load();
    let (slots, _) = arm(&mut game);
    let [walking, combatant] =
        ["walking caster", "combatant"].map(|name| Units::type_named(&game, name).unwrap());
    let [lifted, flat] = [0, 1].map(|set| PrioritySetId::from_int(set).unwrap());
    let types = [(combatant, 5), (walking, 9)];
    Orders::load_priorities(&mut game, lifted, 1, &types);
    Orders::load_priorities(&mut game, flat, 1, &[types[0], types[1], (rides.humvee, 0)]);
    let humvees = [0, 20, 40].map(|x| container(&mut game, rides.humvee, x + 1, 1, Some(1)));
    let listed = |game: &Match, humvee| game.part::<RiderTypes>(humvee).iter().collect::<Vec<_>>();
    assert_eq!(listed(&game, humvees[0]), []);
    let mut inside = Vec::new();
    for (&humvee, x) in humvees[1..].iter().zip([21, 41]) {
        let unit = rider(&mut game, "walking caster", x, 1, 1);
        enter(&mut game, 1, unit, humvee);
        inside.push(unit);
    }
    assert_eq!(riders(&game, humvees[1]), [inside[0]]);
    assert_eq!(listed(&game, humvees[1]), [walking]);
    let mut scans = Vec::new();
    for (set, x) in [(lifted, 0), (lifted, 20), (flat, 40)] {
        let caster = gunner(&mut game, &slots, x);
        game.insert_parts(caster, TargetPriorities(set));
        let target = foe(&mut game, i64::from(x) * 2 + 1, 0);
        scans.push((caster, target));
    }
    game.steps(4);
    let taken = |game: &Match, caster| {
        let aim = game.part::<ActionProgress>(caster).attack_target();
        aim.and_then(AttackAim::unit)
    };
    assert_eq!(
        scans
            .iter()
            .map(|&(caster, _)| taken(&game, caster))
            .collect::<Vec<_>>(),
        [Some(scans[0].1), Some(humvees[1]), Some(scans[2].1)]
    );
    // An emptied humvee lists no rider.
    order(&mut game, 1, humvees[1], OrdersDirective::Evacuate);
    game.steps(3);
    assert_eq!(riders(&game, humvees[1]), []);
    assert_eq!(listed(&game, humvees[1]), []);
    assert_eq!(failed(&mut game), []);
}

/// The type `garrison`, loaded into `game`: a bunker of two fire points, 1 m each side of it on
/// x, which lets every rider fire.
fn garrison(game: &mut Match, rides: Rides) -> UnitType {
    let spec = EnterSpec {
        fire: FireSpec::Points(Box::new([[Num::int(-1), Num::ZERO], [Num::ONE, Num::ZERO]])),
        ..game
            .resource::<ById<UnitType, EnterSpec>>()
            .get(rides.bunker)
            .unwrap()
            .clone()
    };
    let core = UnitTypeCore::default();
    let garrison = Units::load_type(game, TypeScope::Mode, "garrison", &core);
    Abilities::give_combatant(game, garrison);
    Units::give_type(game, garrison, spec);
    garrison
}

#[test]
fn a_garrisons_rider_fires_from_the_free_point_nearest_its_target() {
    let (mut game, rides) = Rides::load();
    let (slots, _) = arm(&mut game);
    let garrison = garrison(&mut game, rides);
    let bunker = container(&mut game, garrison, 0, 0, Some(0));
    let rider = gunner(&mut game, &slots, 1);
    enter(&mut game, 0, rider, bunker);
    // It takes the first point, at (−1, 0).
    assert_eq!(ground(&game, rider), (-2, 0));
    // A foe at (0.5, 0), 1.5 m from it, in reach: its scan takes it, and it moves to the free
    // point nearest it, at (1, 0), from which it strikes.
    let target = foe(&mut game, 1, 0);
    game.steps(6);
    assert_eq!(ground(&game, rider), (2, 0));
    assert!(Stats::health(&game, target) < 500);
    // As it fires on from the point it holds, its progress changes each shot, and the bunker's
    // riders, whose points stand, are not marked changed, so not sent and hashed again.
    let changed = |game: &Match| {
        let entity = game.unit_entity(bunker);
        game.entity(entity)
            .get_change_ticks::<Riders>()
            .unwrap()
            .changed
    };
    let aimed = changed(&game);
    let health = Stats::health(&game, target);
    game.steps(20);
    assert!(Stats::health(&game, target) < health);
    assert_eq!(changed(&game), aimed);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_garrisons_attack_goes_to_each_rider_that_fires_and_whose_weapon_takes_its_target() {
    // A garrison of no weapon, and a foe 10 m off, past its riders' reach and their scan's.
    let (mut game, rides) = Rides::load();
    let (slots, _) = arm(&mut game);
    let garrison = garrison(&mut game, rides);
    let bunker = container(&mut game, garrison, 0, 0, Some(0));
    let target = foe(&mut game, 20, 0);
    let attack = OrdersDirective::Attack { target };
    let aimed = |game: &Match, unit: StableId| game.part::<ActionProgress>(unit).attack_target();
    let dropped = |game: &Match| -> Vec<(Option<StableId>, OrderDropCause)> {
        let dropped = game.resource::<DroppedOrders<OrderDropCause>>();
        dropped.iter().map(|drop| (drop.unit, drop.cause)).collect()
    };
    // Empty, it has no weapon to attack with.
    order(&mut game, 0, bunker, attack);
    assert_eq!(dropped(&game), [(Some(bunker), OrderDropCause::NoWeapon)]);
    // A rider of no weapon and an armed one fire from it, in that order.
    let [plain, armed] = [
        rider(&mut game, "walking caster", 1, 0, 0),
        gunner(&mut game, &slots, -1),
    ];
    enter(&mut game, 0, plain, bunker);
    enter(&mut game, 0, armed, bunker);
    assert_eq!(
        game.part::<FiringRiders>(bunker).iter().collect::<Vec<_>>(),
        [plain, armed]
    );
    // The attack now goes to the armed rider alone, as the garrison's own: neither the bunker nor
    // the plain rider aims at the foe.
    order(&mut game, 0, bunker, attack);
    assert_eq!(dropped(&game), []);
    assert_eq!(aimed(&game, armed), Some(AttackAim::Enemy(target)));
    assert_eq!(aimed(&game, plain), None);
    assert_eq!(aimed(&game, bunker), None);
    assert_eq!(
        game.part::<ActionProgress>(armed).target_source(),
        Some(TargetSource::Order)
    );
    // The armed rider leaves at once: the list follows in its tick, and the attack drops again.
    order(&mut game, 0, bunker, OrdersDirective::Exit { rider: armed });
    assert_eq!(
        game.part::<FiringRiders>(bunker).iter().collect::<Vec<_>>(),
        [plain]
    );
    order(&mut game, 0, bunker, attack);
    assert_eq!(dropped(&game), [(Some(bunker), OrderDropCause::NoWeapon)]);
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_flier_lands_for_its_riders_and_climbs_once_none_waits() {
    // A chinook of the humvee's room, which flies at 8 m, climbing a meter a tick, and lets its
    // riders out a tick apart.
    let start = || {
        let (mut game, rides) = Rides::load();
        let spec = EnterSpec {
            exit: Ticks::new(1),
            ..game
                .resource::<ById<UnitType, EnterSpec>>()
                .get(rides.humvee)
                .unwrap()
                .clone()
        };
        let core = UnitTypeCore::default();
        let chinook = Units::load_type(&mut game, TypeScope::Mode, "chinook", &core);
        Abilities::give_combatant(&mut game, chinook);
        Units::give_type(&mut game, chinook, spec);
        let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
        let flight =
            FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
        Navigation::load_flight(&mut game, chinook, flight);
        (game, chinook)
    };
    let (mut game, chinook) = start();
    let flier = container(&mut game, chinook, 0, 0, Some(0));
    // Its height and how many ride in it after each of `ticks` ticks from the next.
    let trace = |game: &mut Match, ticks: usize| -> Vec<(i64, usize)> {
        (0..ticks)
            .map(|_| {
                game.step();
                let height = game.part::<Position>(flier).get().y.to_int().unwrap();
                (height, riders(game, flier).len())
            })
            .collect()
    };
    game.steps(10);
    assert_eq!(game.part::<Position>(flier).get().y, Num::int(8));
    // A rider a meter off is ordered in: the chinook lands for it, a meter a tick, on the ground
    // after the order's tick and 7 more. The rider's entry, which winds up 3 ticks, found it in
    // the air, so it waits; once the chinook stands on the ground it enters again, from the next
    // tick's Act, and in 3 ticks. Then the chinook climbs back to 8 m, as none waits.
    let rider = rider(&mut game, "walking caster", 1, 0, 0);
    // Who comes to the chinook is no part of its riders: from before the order to the tick its
    // rider enters, 8 ticks down and 4 on the ground, its riders' part is not marked changed,
    // sent or hashed again, while its boarders' part holds the rider.
    let changed = |game: &Match| {
        let entity = game.unit_entity(flier);
        game.entity(entity)
            .get_change_ticks::<Riders>()
            .unwrap()
            .changed
    };
    let before = changed(&game);
    assert_eq!(*game.part::<Boarding>(flier), Boarding::unchecked([]));
    let payload = Order::payload(&[Order::one(rider, OrdersDirective::Enter { target: flier })]);
    game.push_input(PlayerSlot::new(0), &payload);
    let down = [
        (7, 0),
        (6, 0),
        (5, 0),
        (4, 0),
        (3, 0),
        (2, 0),
        (1, 0),
        (0, 0),
    ];
    let board = [(0, 0), (0, 0), (0, 0), (0, 0), (0, 1)];
    let up = [
        (1, 1),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (6, 1),
        (7, 1),
        (8, 1),
        (8, 1),
    ];
    let mut traced = trace(&mut game, 4);
    // A restore keeps who comes to the chinook, and refuses a unit that comes to it twice.
    let coming = game.part::<Boarding>(flier).clone();
    assert_ne!(coming, Boarding::unchecked([]));
    let (mut restored, _) = start();
    assert_eq!(Release::refusal_into(&game, &mut restored), None);
    assert_eq!(*restored.part::<Boarding>(flier), coming);
    let entity = game.unit_entity(flier);
    game.entity_mut(entity)
        .insert(Boarding::unchecked([rider, rider]));
    let refused = SnapshotError::Invalid {
        ty: Boarding::NAME,
        id: Some(flier),
    };
    assert_eq!(Release::refusal_into(&game, &mut start().0), Some(refused));
    game.entity_mut(entity).insert(coming);
    traced.extend(trace(&mut game, 8));
    assert_eq!(changed(&game), before);
    traced.extend(trace(&mut game, 10));
    assert_ne!(changed(&game), before);
    assert_eq!(*game.part::<Boarding>(flier), Boarding::unchecked([]));
    assert_eq!(traced, [&down[..], &board, &up].concat());
    // Its rider's exit, ordered in the air, lands it, and the rider leaves on the ground; then
    // it climbs again.
    let payload = Order::payload(&[Order::one(flier, OrdersDirective::Exit { rider })]);
    game.push_input(PlayerSlot::new(0), &payload);
    let down = [
        (7, 1),
        (6, 1),
        (5, 1),
        (4, 1),
        (3, 1),
        (2, 1),
        (1, 1),
        (0, 0),
    ];
    let up = [
        (1, 0),
        (2, 0),
        (3, 0),
        (4, 0),
        (5, 0),
        (6, 0),
        (7, 0),
        (8, 0),
        (8, 0),
    ];
    assert_eq!(trace(&mut game, 17), [&down[..], &up].concat());
    assert!(!is_out(&mut game, rider));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_flier_over_a_static_body_lands_where_zero_hours_transport_lands() {
    let (mut game, rides) = Rides::load();
    grid(&mut game, rides);
    // A chinook of the humvee's room, a circle of a half meter on the second layer that flies a
    // meter a tick at 8 m, climbing a meter a tick, over a bunker of 2 m at the origin; the mode
    // sets no landing, so its probe is the chinook's radius, its ring the grid's cell of 1 m and
    // its spiral the grid's cells.
    let spec = game
        .resource::<ById<UnitType, EnterSpec>>()
        .get(rides.humvee)
        .unwrap()
        .clone();
    let core = UnitTypeCore::default();
    let chinook = Units::load_type(&mut game, TypeScope::Mode, "chinook", &core);
    Abilities::give_combatant(&mut game, chinook);
    Units::give_type(&mut game, chinook, spec);
    let air = Layer::new(1);
    let circle = |layer| BodyForm::new(BodyShape::circle(Num::HALF).unwrap(), layer);
    Units::give_type(&mut game, chinook, circle(air));
    Units::give_type(&mut game, chinook, MoveStep::new(Num::ONE).unwrap());
    let walking = Units::type_named(&game, "walking caster").unwrap();
    Units::give_type(&mut game, walking, circle(Layer::FIRST));
    let hz = NonZeroI64::from(game.resource::<MatchRate>().hz()).get();
    let flight =
        FlightData::new(Num::int(8), FlightRise::Climb(Num::int(hz)), Num::int(3)).unwrap();
    Navigation::load_flight(&mut game, chinook, flight);
    let mut walkers = ByIdBuilder::default();
    for (unit_type, layer) in [(walking, Layer::FIRST), (chinook, air)] {
        walkers.set(
            unit_type,
            Walker {
                layer,
                radius: Distance::new(Num::HALF).unwrap(),
                tramples: false,
                surfaces: Surfaces::FIRST,
            },
        );
    }
    walkers.build().load_into(&mut game);
    let bounds = Bounds::new([Num::int(-12); 2], [Num::int(12); 2]).unwrap();
    let kinds = [Layer::FIRST, air].map(|layer| Walker {
        layer,
        radius: Distance::new(Num::HALF).unwrap(),
        tramples: false,
        surfaces: Surfaces::FIRST,
    });
    Navigation::load_pathing(&mut game, Grid::new(Num::ONE, bounds).unwrap(), kinds);
    Spawn::of(rides.bunker, (0, 0, 0))
        .team(Team::new(0))
        .place(&mut game);
    let flier = container(&mut game, chinook, 0, 0, Some(0));
    game.steps(10);
    assert_eq!(game.part::<Position>(flier).get().y, Num::int(8));
    // A rider 4 m off is ordered in: the chinook, which would land on the bunker, takes the first
    // point of its rings where its probe clears (04-capabilities/navigation.md, A flier lands where
    // Zero Hour's transport lands). Each point of the ring of 1 m lies within the bunker or on its
    // edge; the first of the ring of 2 m, at 0°, (2, 0), lies 1 m past the edge, more than the
    // probe's half meter, and 2 m from the rider, more than the 1 m of their radii. The spiral's
    // first cell is that point's, [2, 3] × [0, 1], whose center (2.5, 0.5) a walker of its radius
    // stands in, 1.5 m past the bunker's edge and √2.5 m from the rider. The chinook flies there
    // and lands, though its rider walks under it first, and the rider enters.
    let rider = rider(&mut game, "walking caster", 4, 0, 0);
    order(
        &mut game,
        0,
        rider,
        OrdersDirective::Enter { target: flier },
    );
    game.steps(40);
    assert_eq!(riders(&game, flier), [rider]);
    assert_eq!(ground(&game, flier), (5, 1));
    assert_eq!(failed(&mut game), []);
}

#[test]
fn a_riders_fire_follows_its_containers_tags() {
    let (mut game, rides) = Rides::load();
    let (slots, _) = arm(&mut game);
    // Humvees whose riders fire while they hold `holding`, and while they do not: each takes the
    // tag as its first rider is in, after the rider's fire is tested, so the first humvee's rider
    // takes its fire as the tags change, and the second's never does
    // (04-capabilities/interaction.md, A rider's fire follows its container's tags).
    let gated = |game: &mut Match, name, when| {
        let spec = EnterSpec {
            fire: FireSpec::Center(Filter::of_match(game, "all")),
            fire_when: Some(Filter::of_match(game, when)),
            ..game
                .resource::<ById<UnitType, EnterSpec>>()
                .get(rides.humvee)
                .unwrap()
                .clone()
        };
        let core = UnitTypeCore::default();
        let humvee = Units::load_type(game, TypeScope::Mode, name, &core);
        Abilities::give_combatant(game, humvee);
        Units::give_type(game, humvee, spec);
        humvee
    };
    let [held, unheld] = [
        ("held humvee", "all:holding"),
        ("unheld humvee", "all:!holding"),
    ]
    .map(|(name, when)| gated(&mut game, name, when));
    // Each 20 m apart, its rider beside it, and a foe 1.5 m off it on z, within the weapon's 2 m.
    let placed = [(0, held), (20, unheld)].map(|(x, humvee_type)| {
        let humvee = container(&mut game, humvee_type, x, 0, Some(0));
        let rider = gunner(&mut game, &slots, x + 1);
        enter(&mut game, 0, rider, humvee);
        (rider, foe(&mut game, i64::from(x) * 2, 3))
    });
    game.steps(12);
    let fires = placed.map(|(rider, _)| game.try_part::<FiringRider>(rider).is_some());
    assert_eq!(fires, [true, false]);
    // The held humvee's rider struck 5 times by now, each 10, as the fire test's riders strike;
    // the unheld one's foe stands whole.
    let lives = placed.map(|(_, target)| Stats::health(&game, target));
    assert_eq!(lives, [450, 500]);
    assert_eq!(failed(&mut game), []);
}
