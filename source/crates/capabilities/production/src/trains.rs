use bevy_ecs::change_detection::Mut;
use bevy_ecs::entity::Entity;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::{Added, Allow, QueryState, Without};
use bevy_ecs::system::{Local, ParamSet, Query, Res, ResMut};
use bevy_ecs::world::World;
use campfire_actions::{
    ActionBook, ActionCheck, ActionKind, ActionProgress, ActionSlots, Caster, CheckRank, Cooldowns,
    Payer, Price, ProgressIndexes, Purse, SlotCommit, SlotTimes, StartChecked,
};
use campfire_common::Tick;
use campfire_declarations::{ById, RoleForm};
use campfire_players::{PlayerResources, PlayerRows, PlayerRowsMut, PlayersWorld, ResourceAmount};
use campfire_sim::{DueIndex, DueUnit, EntityIndex, Keyed, Ordered, SimTick, StableId, UnitDues};
use campfire_stats::{PlayerModifiers, PoolBook, Stats, StatsWorld, UnitPools};
use campfire_units::{Dead, Owner};
use campfire_values::{ActionId, Motion, Relation, UnitTags, UnitType};

use crate::doors::Doors;
use crate::held_places::{HeldPlaces, ProducerPlaces};
use crate::holdings::{Holdings, OwnedUnits};
use crate::made_at::MadeAt;
use crate::made_units::MadeUnits;
use crate::player_power::PlayerPower;
use crate::power_book::PowerBook;
use crate::prices::Prices;
use crate::producer_spec::ProducerSpec;
use crate::production_books::{ProductionBooks, TrainAdmission, TrainAsk};
use crate::queue_pace::{QueuePace, QueuePaces};
use crate::queued_spec::QueuedSpec;
use crate::research_check::{Queues, ResearchCheck};
use crate::research_data::ResearchHolder;
use crate::research_spec::ResearchSpec;
use crate::train_exit::TrainExit;
use crate::train_queue::{QueueIndex, Queued, TrainQueue};
use crate::train_spec::TrainSpec;
use crate::trained_units::{Trained, TrainedUnits};

/// The kinds a producer's queue makes: a unit by a train, a modifier by a research.
const QUEUED: [ActionKind; 2] = [ActionKind::Train, ActionKind::Research];

/// The parts of a living unit a train it was ordered reads and changes.
type Training = (
    Entity,
    &'static StableId,
    &'static UnitType,
    (&'static ActionSlots, &'static mut ActionProgress),
    &'static mut SlotTimes,
    &'static mut TrainQueue,
    UnitPools,
    Option<&'static Owner>,
    Option<&'static UnitTags>,
    Option<&'static HeldPlaces>,
);

/// The trains and researches units were ordered: their start in Act, and their finish, which
/// spawns the unit trained or gives the modifier researched.
#[derive(Debug)]
pub struct Trains;

impl Trains {
    /// Starts each ordered train or research of the units the index of the orders holds, in Act, by
    /// its unit's stable id: one whose unit's tags do not block production that passes the core's
    /// checks, finds a place in its unit's queue, meets its `requires`, as a train with supply
    /// finds room under its player's cap and as a research finds neither its modifier nor one its
    /// upgrades' conflicts hold back held or queued, pays its whole cost, in pools and player
    /// resources, a train's resources at its player's price of its type, goes on cooldown, and
    /// joins the queue, where a train holds its supply (04-capabilities/production.md, Tags block
    /// production). The order ends either way, and the unit stays free. The holdings follow the units as each run starts, so the supply and the
    /// units a requirement finds are those of the match as it stands, and each train that joins
    /// holds its supply at once. A predicting client's form `F` pays nothing, as the unit's pools
    /// and its player's resources are the server's.
    #[expect(
        clippy::too_many_arguments,
        reason = "a system takes each resource and query it reads"
    )]
    pub(super) fn start_trains<F: RoleForm>(
        tick: Res<'_, SimTick>,
        books: ProductionBooks<'_, '_>,
        held_modifiers: PlayerRows<'_, '_, PlayerModifiers>,
        life: Option<Res<'_, PoolBook>>,
        mut resources: PlayerRowsMut<'_, '_, PlayerResources>,
        mut units: ParamSet<
            '_,
            '_,
            (
                OwnedUnits<'_, '_>,
                Query<'_, '_, Training, Without<Dead>>,
                Query<'_, '_, Queues, Allow<Disabled>>,
            ),
        >,
        mut held: Local<'_, Vec<DueUnit>>,
        mut holdings: ResMut<'_, Holdings>,
        (mut indexes, mut queues, paces, prices): (
            ProgressIndexes<'_>,
            QueueIndex<'_>,
            QueuePaces<'_, '_>,
            Prices<'_, '_>,
        ),
        mut paid: Local<'_, Vec<ResourceAmount>>,
    ) {
        let book = &books.actions;
        let now = tick.start();
        holdings.follow(&units.p0());
        held.clear();
        indexes.orders(&mut held);
        let training = units.p1();
        held.retain(|unit| {
            training
                .get(unit.entity)
                .is_ok_and(|(_, _, _, (slots, progress), ..)| {
                    QUEUED
                        .iter()
                        .any(|&kind| progress.ordered(slots, book, kind).is_some())
                })
        });
        if held.is_empty() {
            return;
        }
        for &DueUnit { id, entity } in &*held {
            let (ordered, made) = {
                let training = units.p1();
                let (_, _, _, (slots, progress), ..) =
                    training.get(entity).expect("a unit in the order");
                let mut kinds = QUEUED.iter();
                let ordered = kinds
                    .find_map(|&kind| progress.ordered(slots, book, kind))
                    .expect("a unit held for its ordered train or research");
                let held = slots.slot(ordered.slot).and_then(|held| held.action);
                let action = held.expect("an ordered slot holds its action");
                let made = books.queued.get(action);
                (ordered, *made.expect("a train or a research has its spec"))
            };
            let researched = made.research().is_some_and(|spec| {
                let queues = units.p2();
                let check = ResearchCheck {
                    players: &held_modifiers,
                    queued: &books.queued,
                    upgrades: books.upgrades.as_deref(),
                    queues: &queues,
                };
                check.refuses(spec, id, entity)
            });
            let mut training = units.p1();
            let (
                _,
                _,
                &unit_type,
                (slots, mut progress),
                mut times,
                mut queue,
                pools,
                held_by,
                tags,
                places,
            ) = training.get_mut(entity).expect("a unit in the order");
            let pools = pools.of(life.as_deref().and_then(PoolBook::life));
            progress.end(&mut indexes.of(id, entity));
            let price = made
                .train()
                .map_or(Price::FULL, |train| prices.of(held_by, train.unit_type));
            let purse = Purse::of(pools.read(), resources.of(held_by)).priced(price);
            let owner = held_by.map(|owner| owner.player_slot());
            let no_target = |_| Relation::Friendly;
            let started = times.start(
                ActionCheck {
                    player: None,
                    book,
                    now,
                    caster: Caster::of(tags, Motion::Own, None),
                    slots,
                    purse,
                    aim: ordered,
                    rank: CheckRank::Slots,
                    relation: no_target,
                    living: |_| None,
                },
                None,
            );
            let Some(StartChecked { checked, .. }) = started else {
                continue;
            };
            let ask = TrainAsk {
                unit_type,
                queue: &queue,
                owner,
                modifiers: held_modifiers.of(held_by),
                action: checked.id,
                places,
            };
            let admission = books.admits(&holdings, ask);
            if researched || admission == TrainAdmission::Refused {
                continue;
            }
            let values = checked.values;
            price.of_all(checked.action.resource_cost(checked.rank), &mut paid);
            let paid = &*paid;
            if !F::PREDICTS {
                let mut paying = resources.of_mut(held_by);
                let payer = Payer::of(pools, paying.as_deref_mut());
                payer.pay(&values.cost, paid);
            }
            let queued = Queued {
                action: checked.id,
                rank: checked.rank,
                time: values.windup,
                paid: u8::try_from(paid.len()).expect("a cost names at most a mode's resources"),
            };
            Cooldowns::of(&mut times, None).commit(SlotCommit {
                slot: ordered.slot,
                now,
                ready_at: now.after(values.cooldown),
                charges: values.charges,
                toggle: false,
                player: None,
            });
            let pace = paces.of(owner);
            queue.push(queued, paid, now, pace, &mut queues.of(id, entity));
            if let TrainAdmission::Holds(reserved) = admission {
                holdings.reserve(entity, reserved);
            }
        }
    }

    /// Spawns each train whose time ended this tick, of the units the index of the queues holds
    /// due, by its unit's stable id, then its queue's order, out of its unit's exit as `leave`
    /// sends it; the next in a queue starts in the same tick. Each unit trained joins the trained
    /// units, whose `on_unit_trained` the mode runs. A dead unit's queue waits.
    pub(super) fn finish_trains(
        world: &mut World,
        producers: &mut QueryState<&TrainQueue, Without<Dead>>,
        (mut order, mut taken): (Local<'_, Ordered>, Local<'_, Vec<DueUnit>>),
    ) {
        let now = world.resource::<SimTick>().end();
        taken.clear();
        world
            .resource_mut::<DueIndex<TrainQueue>>()
            .take_due(now, &mut taken);
        if taken.is_empty() {
            return;
        }
        let done = taken.iter().filter(|unit| {
            let queue = producers.get(world, unit.entity);
            queue.is_ok_and(|queue| queue.done(now).is_some())
        });
        let due = order.sort(done.map(|&DueUnit { id, entity }| Keyed { id, entity }));
        world.resource_scope(|world, mut index: Mut<'_, DueIndex<TrainQueue>>| {
            for unit in &*taken {
                if let Ok(queue) = producers.get(world, unit.entity)
                    && queue.done(now).is_none()
                {
                    UnitDues::new(&mut index, unit.id, unit.entity).push(queue.head_done());
                }
            }
        });
        for &Keyed {
            id: trainer,
            entity,
        } in due
        {
            while let Some(head) = world
                .get::<TrainQueue>(entity)
                .and_then(|queue| queue.done(now))
            {
                let queued = world.resource::<ById<ActionId, QueuedSpec>>();
                let made = queued.get(head.action);
                let waits = match *made.expect("a queue holds trains and researches") {
                    QueuedSpec::Train(spec) => Self::make(world, trainer, entity, spec),
                    QueuedSpec::Research(spec) => {
                        Self::give(world, entity, trainer, spec);
                        None
                    }
                };
                if let Some(until) = waits {
                    Self::due_again(world, trainer, entity, until);
                    break;
                }
                world.resource_scope(|world, mut index: Mut<'_, DueIndex<TrainQueue>>| {
                    world.resource_scope(|world, actions: Mut<'_, ActionBook>| {
                        let pace = Self::pace(world, &actions, entity);
                        let mut queue = world.get_mut::<TrainQueue>(entity).expect("a producer");
                        let dues = &mut UnitDues::new(&mut index, trainer, entity);
                        queue.remove(0, now, pace, dues);
                    });
                });
            }
        }
    }

    /// Makes the unit of the train `spec`, the done head of the queue of the producer `trainer` of
    /// `entity`, and adds it to the trained units; none once made, else the tick its queue is due
    /// again, as it waits for a free place or for its door.
    fn make(world: &mut World, trainer: StableId, entity: Entity, spec: TrainSpec) -> Option<Tick> {
        let now = world.resource::<SimTick>().end();
        // A train at a place makes its unit at a free one of its producer, and waits while each
        // holds a unit (04-capabilities/production.md, A jet holds a place).
        let places = world.get::<HeldPlaces>(entity).filter(|_| spec.at_place);
        let place = match places.map(HeldPlaces::free) {
            None => None,
            Some(Some(place)) => Some(place),
            Some(None) => {
                // Due again at once, it is looked at each tick until a place frees.
                let queue = world.get::<TrainQueue>(entity).expect("a producer");
                return Some(queue.head_done().expect("a queue of a done head"));
            }
        };
        // A train at a place leaves by its place's door; another leaves a producer of places by
        // none, as Zero Hour's helipad needs no door, and any other producer by its first
        // (04-capabilities/production.md, A producer's door opens before its unit leaves).
        let door = match place {
            Some(place) => Some(place),
            None => (!world.entity(entity).contains::<HeldPlaces>()).then_some(0),
        };
        if let Some(open_at) = door.and_then(|door| Self::through_door(world, entity, door, now)) {
            return Some(open_at);
        }
        let unit = match place {
            None => TrainExit::leave(world, entity, spec.unit_type),
            Some(place) => TrainExit::leave_at(world, entity, spec.unit_type, place),
        };
        let trained = Trained {
            unit,
            producer: trainer,
        };
        world.resource_mut::<TrainedUnits>().0.extend([trained]);
        let now = world.resource::<SimTick>().start();
        world.resource_mut::<MadeUnits>().push(now, unit);
        None
    }

    /// The pace of the queue of the producer `entity` in `world`, of its owner's power, with the
    /// match's `actions`, which a caller takes out of the world to change the queue.
    fn pace<'a>(world: &World, actions: &'a ActionBook, entity: Entity) -> QueuePace<'a> {
        let power = world
            .get::<Owner>(entity)
            .and_then(|owner| world.player_entity(owner.player_slot()))
            .and_then(|player| world.get::<PlayerPower>(player));
        QueuePace::of(*world.resource::<PowerBook>(), actions, power.copied())
    }

    /// Pushes the queue of the producer `trainer` of `entity` due again at `at`.
    fn due_again(world: &mut World, trainer: StableId, entity: Entity, at: Tick) {
        world.resource_scope(|_, mut index: Mut<'_, DueIndex<TrainQueue>>| {
            UnitDues::new(&mut index, trainer, entity).push(Some(at));
        });
    }

    /// Lets a unit of the producer of `entity` through the door of its place `place` at `now`, as
    /// `Doors::pass` does; none for a producer of no doors or once it left, else the tick it may
    /// leave.
    fn through_door(world: &mut World, entity: Entity, place: u8, now: Tick) -> Option<Tick> {
        let times = ProducerSpec::of_unit(world, entity)?.doors?;
        world.get_mut::<Doors>(entity)?.pass(place, now, times)
    }

    /// Gives what the research `spec` of the producer `producer` of `entity` gives: its modifier,
    /// to the producer's player, or to the producer from itself, with no end
    /// (04-capabilities/production.md, Research is an action kind of production). A player research
    /// of a producer that lost its player since it started gives nothing, as no player holds it.
    fn give(world: &mut World, entity: Entity, producer: StableId, spec: ResearchSpec) {
        match spec.holder {
            ResearchHolder::Player => {
                let Some(owner) = world.get::<Owner>(entity).map(|owner| owner.player_slot())
                else {
                    return;
                };
                world
                    .player_modifiers_mut(owner)
                    .expect("a player of the session holds its modifiers")
                    .add(spec.modifier);
            }
            ResearchHolder::Producer => {
                Stats::apply(world, producer, spec.modifier, Some(producer));
            }
        }
    }

    /// Frees the place each unit made at one held, as it dies, for its producer's next train
    /// (04-capabilities/production.md, A jet holds a place).
    pub(super) fn free_places(
        (tick, index): (Res<'_, SimTick>, Res<'_, EntityIndex>),
        dead: Query<'_, '_, (&StableId, &MadeAt), Added<Dead>>,
        mut producers: Query<'_, '_, (&mut HeldPlaces, Option<&mut Doors>)>,
    ) {
        for (&unit, &MadeAt { producer, place }) in &dead {
            let held = index
                .get(producer)
                .and_then(|producer| producers.get_mut(producer).ok());
            if let Some((mut held, mut doors)) = held {
                let mut places = ProducerPlaces {
                    held: &mut held,
                    doors: doors.as_deref_mut(),
                };
                places.release(place, unit, tick.end());
            }
        }
    }
}
