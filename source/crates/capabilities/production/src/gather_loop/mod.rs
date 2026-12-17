use std::num::NonZeroU32;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Changed, Or, QueryState, Without};
use bevy_ecs::system::{Commands, In, Local, ParamSet, Query, Res, ResMut, SystemState};
use bevy_ecs::world::{Mut, World};
use campfire_actions::ActionSlots;
use campfire_declarations::{ById, RoleForm};
use campfire_players::{GainKind, PlayersWorld};
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, Keyed, Ordered, Position, Removals, SimTick, StableId,
    UnitDues, Unpredicted,
};
use campfire_stats::UnitStats;
use campfire_units::{Body, Dead, Leaving, Owner, StatusTags, UnitsWorld, Walk, WalkReadOnly};
use campfire_values::{ActionId, Team, UnitTags, UnitType};

use crate::Production;
use crate::gather_loop::checked_gather::CheckedGather;
use crate::gather_loop::gather_view::{GatherView, HeldNode};
use crate::gather_loop::hurt_nodes::{CrippleChange, HurtNodes};
use crate::gather_loop::step::{LoadJoin, Onward, Step};
use crate::gather_spec::GatherSpec;
use crate::gatherer::{ExitTo, GatherOrder, GatherStep, Gatherer, Load};
use crate::node::Node;
use crate::node_book::NodeBook;
use crate::order_dues;

pub(crate) mod checked_gather;
pub(crate) mod gather;
pub(crate) mod gather_view;
pub(crate) mod hurt_nodes;
pub(crate) mod location;
pub(crate) mod step;

/// The systems of the gather loop: an order checked as it applies, the loop's steps, the nodes
/// that ran out, and the `gathering` tag.
#[derive(Debug)]
pub struct GatherLoop;

/// The parts of a worker the loop reads.
pub(super) type WorkerParts = (
    Entity,
    &'static StableId,
    &'static Position,
    Option<&'static Body>,
    &'static Team,
    Option<&'static Owner>,
    &'static ActionSlots,
    &'static Gatherer,
    Option<WalkReadOnly>,
    Option<&'static UnitTags>,
    Option<&'static UnitStats>,
);

/// What tells the loop that a worker may have left the node it held since its last run: the
/// workers whose loop another system changed, and those that went.
pub(super) type LeftWorkers<'w, 's> = (
    Query<'w, 's, (), Changed<Gatherer>>,
    Removals<'w, 's, Gatherer>,
);

/// The living units that gather, which the loop visits and a freed node's waiting workers are
/// found among.
pub(super) type Gatherers =
    QueryState<(Entity, &'static StableId, &'static Gatherer), Without<Dead>>;

/// A loop a worker left: the worker's entity, and its order in the loop.
#[derive(Debug, Clone, Copy)]
struct LeftLoop {
    worker: Entity,
    order: GatherOrder,
}

impl GatherLoop {
    /// The most steps a worker's loop takes in a tick: a gather that ends, a drop-off chosen, a
    /// load delivered and a node chosen, before it walks.
    const STEPS: usize = 5;

    /// Checks each gather order that applied since the last run, in Inputs, after the orders
    /// apply, and each a rally gave a trained unit: one aimed at a node its gather gathers goes
    /// to it, first to a drop-off with a load, of its resource or another
    /// (04-capabilities/production.md, A worker delivers what it carries before it gathers another
    /// resource); one aimed at a drop-off of its player that takes its load returns the load,
    /// then goes back to the node it gathered last; any other ends. Its load stays either way.
    pub(crate) fn check_gathers(
        mut parts: ParamSet<
            '_,
            '_,
            (
                GatherView<'_, '_>,
                Query<'_, '_, (&StableId, &mut Gatherer)>,
            ),
        >,
        mut checked: Local<'_, Vec<CheckedGather>>,
        mut index: ResMut<'_, DueIndex<Gatherer>>,
    ) {
        checked.clear();
        {
            let view = parts.p0();
            if view.changed.is_empty() {
                return;
            }
            let relations = view.relations.get();
            for entity in &view.changed {
                if let Some(next) = view.resolve(entity, &relations) {
                    checked.push(next);
                }
            }
        }
        let mut gatherers = parts.p1();
        for &CheckedGather { entity, order } in &*checked {
            let (&id, mut gatherer) = gatherers
                .get_mut(entity)
                .expect("a gatherer read this tick");
            gatherer.set(order, &mut UnitDues::new(&mut index, id, entity));
        }
    }

    /// Ends the gather order of each worker that died since the last run, as each capability ends
    /// its order of a unit at its death: a dead unit takes no order, and holds no node after its
    /// respawn.
    pub(crate) fn forget_dead_gathers(
        mut workers: Query<'_, '_, (Entity, &StableId, &mut Gatherer), Added<Dead>>,
        mut index: ResMut<'_, DueIndex<Gatherer>>,
    ) {
        for (entity, &id, mut worker) in &mut workers {
            if worker.order().is_some() {
                worker.set(None, &mut UnitDues::new(&mut index, id, entity));
            }
        }
    }

    /// Cripples each node whose life fell to its type's share since the last run, and heals each
    /// that rose past it, before the loop runs (04-capabilities/production.md, A node may be
    /// crippled): a crippled node lets no worker take from it, and as it is crippled its holder
    /// dies when its filter selects it, while one it spares keeps its take; a node that heals with
    /// no holder frees to its first waiting worker. A server's alone: a client holds each node's
    /// crippling as the server sent it.
    pub(crate) fn cripple_nodes(
        world: &mut World,
        workers: &mut Gatherers,
        hurt: &mut SystemState<HurtNodes<'_, '_>>,
        mut changes: Local<'_, Vec<CrippleChange>>,
    ) {
        hurt.get(world)
            .expect("the hurt nodes are always valid")
            .read_into(&mut changes);
        for &CrippleChange {
            entity,
            id,
            crippled,
            kills,
        } in &*changes
        {
            let Some(mut node) = Self::node_mut(world, entity) else {
                continue;
            };
            node.cripple(crippled);
            let free = !crippled && node.holder().is_none();
            if let Some(holder) = kills {
                world.drain_life(holder);
            }
            if free {
                Self::free(world, workers, entity, id);
            }
        }
    }

    /// Runs each worker's loop, in Act, after the trains and the builds start, by stable id, as
    /// `GatherView::step` says: a step that chooses, gathers a load or delivers one is followed
    /// in the same tick by the next, until the worker walks, stands, waits, gathers or stops.
    /// First, when another system changed a worker's loop or a worker went since the last run,
    /// each node whose holder no longer gathers it, as its loop ended or it died, frees; a
    /// worker whose own step leaves the node it gathers frees it as it leaves. A node frees to
    /// its first waiting worker, by the tick it began to wait, then by stable id, whose gather's
    /// time runs from this tick.
    pub(crate) fn run<F: RoleForm>(
        world: &mut World,
        (workers, nodes): (&mut Gatherers, &mut QueryState<(Entity, &StableId, &Node)>),
        (view, left): (
            &mut SystemState<GatherView<'_, '_>>,
            &mut SystemState<LeftWorkers<'_, '_>>,
        ),
        (mut order, mut held_nodes, mut looping): (
            Local<'_, Ordered>,
            Local<'_, Vec<HeldNode>>,
            Local<'_, Vec<DueUnit>>,
        ),
    ) {
        let (changed, mut gone) = left
            .get_mut(world)
            .expect("the left workers are always valid");
        let went = gone.read().count() != 0;
        if went || !changed.is_empty() {
            Self::free_left_nodes(world, workers, nodes, &mut held_nodes);
        }
        order_dues::held::<Gatherer>(world, &mut looping);
        let living = looping
            .iter()
            .filter(|unit| workers.get(world, unit.entity).is_ok());
        let mut due = order
            .sort(living.map(|&DueUnit { id, entity }| Keyed { id, entity }))
            .iter();
        if due.len() == 0 {
            return;
        }
        // A hold changes nothing, so one read of the view serves every worker that holds, up
        // to the next that changes the world.
        loop {
            let next = {
                let read = view.get(world).expect("a gather view is always valid");
                let relations = read.relations.get();
                due.by_ref()
                    .map(|&Keyed { entity, .. }| (entity, read.step(entity, &relations)))
                    .find(|&(_, step)| !matches!(step, Step::Hold))
            };
            let Some((entity, mut step)) = next else {
                break;
            };
            for taken in 1..=Self::STEPS {
                Self::apply::<F>(world, workers, entity, step);
                if !step.goes_on() || taken == Self::STEPS {
                    break;
                }
                let read = view.get(world).expect("a gather view is always valid");
                step = read.step(entity, &read.relations.get());
            }
        }
        // The loop's own steps changed the workers' loops after its change filter's last run, and
        // freed what they left: the filter's next run starts past them, so it finds only another
        // system's changes.
        let _ = left
            .get_mut(world)
            .expect("the left workers are always valid");
    }

    /// Frees each node whose holder no longer gathers it: dead, gone, or of a loop that ended or
    /// went elsewhere. A client frees none, as it holds every node as the server sent it, whose
    /// holder is the server's word.
    fn free_left_nodes(
        world: &mut World,
        workers: &mut Gatherers,
        nodes: &mut QueryState<(Entity, &StableId, &Node)>,
        held_nodes: &mut Vec<HeldNode>,
    ) {
        held_nodes.clear();
        held_nodes.extend(nodes.iter(world).filter_map(|(entity, &id, node)| {
            Some(HeldNode {
                entity,
                id,
                holder: node.holder()?,
            })
        }));
        held_nodes.sort_unstable_by_key(|node| node.id);
        for &HeldNode {
            entity: node,
            id,
            holder,
        } in &*held_nodes
        {
            let index = world.resource::<EntityIndex>();
            let gathers = index.get(holder).is_some_and(|unit| {
                let unit = world.entity(unit);
                !unit.contains::<Dead>()
                    && unit
                        .get::<Gatherer>()
                        .and_then(|gatherer| gatherer.order())
                        .is_some_and(|order| order.node.node == id && order.step.holds())
            });
            if !gathers {
                Self::free(world, workers, node, id);
            }
        }
    }

    /// Frees the node of `entity`, of id `id`, to its first waiting worker, by the tick it began to
    /// wait, then by stable id: it holds the node, and its gather's time runs from this tick, or,
    /// at a node of waiting places, it goes to take it from its place
    /// (04-capabilities/production.md, A node's workers wait at its places). A crippled node frees
    /// to none, and its workers wait on.
    fn free(world: &mut World, workers: &mut Gatherers, entity: Entity, id: StableId) {
        if world
            .get::<Node>(entity)
            .is_some_and(|node| node.crippled())
        {
            if let Some(mut node) = Self::node_mut(world, entity) {
                node.hold(None);
            }
            return;
        }
        let now = world.resource::<SimTick>().start();
        let looping = world.resource::<DueIndex<Gatherer>>().units();
        let first = looping
            .filter_map(|unit| {
                let (worker, &worker_id, gatherer) = workers.get(world, unit.entity).ok()?;
                let order = gatherer.order()?;
                let GatherStep::Waiting { since } = order.step else {
                    return None;
                };
                (order.node.node == id).then_some((since, worker_id, worker))
            })
            .min_by_key(|&(since, worker_id, _)| (since, worker_id));
        if let Some(mut node) = Self::node_mut(world, entity) {
            node.hold(first.map(|(_, worker_id, _)| worker_id));
        }
        if let Some((_, _, worker)) = first {
            let gatherer = world.get::<Gatherer>(worker).expect("a waiting worker");
            let order = gatherer.order().expect("a waiting worker's loop");
            let unit_type = *world.get::<UnitType>(entity).expect("a node has a type");
            // A node of waiting places, or of a drive, is taken from where its worker comes to it
            // (04-capabilities/production.md, A dock may drive its gatherer through).
            let places = world.resource::<NodeBook>().waiting(unit_type);
            let step = if places.is_empty() && !Self::drives(world, entity) {
                GatherStep::Gathering { since: now }
            } else {
                GatherStep::ToNode
            };
            Gatherer::set_in(world, worker, Some(GatherOrder { step, ..order }));
        }
    }

    /// Frees the node its worker held in the loop it `left`, when it gathered there or went to
    /// take it, and the node stands and holds it.
    fn leave(world: &mut World, workers: &mut Gatherers, left: LeftLoop) {
        let LeftLoop {
            worker: entity,
            order,
        } = left;
        if !order.step.holds() {
            return;
        }
        let id = order.node.node;
        let Some(node) = world.resource::<EntityIndex>().get(id) else {
            return;
        };
        let worker = world.get::<StableId>(entity).copied();
        let holder = world.get::<Node>(node).and_then(|node| node.holder());
        if holder.is_some() && holder == worker {
            Self::free(world, workers, node, id);
        }
    }

    /// Does `step` for the worker of `entity`.
    fn apply<F: RoleForm>(world: &mut World, workers: &mut Gatherers, entity: Entity, step: Step) {
        let now = world.resource::<SimTick>().start();
        let Some(order) = world
            .get::<Gatherer>(entity)
            .and_then(|gatherer| gatherer.order())
        else {
            return;
        };
        let set = |world: &mut World, next| Gatherer::set_in(world, entity, next);
        let with = |step| Some(GatherOrder { step, ..order });
        match step {
            Step::Hold => {}
            Step::Walk(goal) => Walk::go(world, entity, Some(goal)),
            Step::Stand => Walk::go_to(world, entity, None),
            Step::Stop => {
                Walk::go_to(world, entity, None);
                set(world, None);
                let left = LeftLoop {
                    worker: entity,
                    order,
                };
                Self::leave(world, workers, left);
            }
            Step::Interrupt(node) => {
                set(world, with(GatherStep::ToNode));
                let id = *world.get::<StableId>(node).expect("a node has an id");
                Self::free(world, workers, node, id);
            }
            Step::Retarget(next) => {
                set(
                    world,
                    Some(GatherOrder {
                        node: next,
                        step: GatherStep::ToNode,
                        ..order
                    }),
                );
                let left = LeftLoop {
                    worker: entity,
                    order,
                };
                Self::leave(world, workers, left);
            }
            Step::Wait => {
                Walk::go_to(world, entity, None);
                set(world, with(GatherStep::Waiting { since: now }));
            }
            Step::Enter { dock, node } => {
                let id = *world.get::<StableId>(entity).expect("a worker has an id");
                if let Some(mut node) = node.and_then(|node| Self::node_mut(world, node)) {
                    node.hold(Some(id));
                }
                set(world, with(GatherStep::Entering { dock }));
            }
            Step::Exited => Self::exited(world, workers, entity, order),
            Step::Take(node) => {
                Walk::go_to(world, entity, None);
                let id = *world.get::<StableId>(entity).expect("a worker has an id");
                if let Some(mut held) = Self::node_mut(world, node) {
                    held.hold(Some(id));
                }
                Self::inside(world, entity, node);
                set(world, with(GatherStep::Gathering { since: now }));
            }
            Step::Collect(node) => Self::collect(world, workers, entity, order, node),
            Step::Choose(drop_off) => set(
                world,
                with(GatherStep::ToDropOff {
                    drop_off: Some(drop_off),
                }),
            ),
            Step::Unload(drop_off) => {
                Walk::go_to(world, entity, None);
                if let Some(dock) = world.resource::<EntityIndex>().get(drop_off) {
                    Self::inside(world, entity, dock);
                }
                set(
                    world,
                    with(GatherStep::Delivering {
                        drop_off,
                        since: now,
                    }),
                );
            }
            Step::Deliver(join) => Self::deliver::<F>(world, entity, order, join),
            Step::Regroup(at) => set(world, with(GatherStep::Regrouping { at })),
        }
    }

    /// Ends the windup of the worker of `entity`, in its loop `order`, at the node of `node`: it
    /// adds its gather's unit to its load, up to what a trip carries, or what the node has left.
    /// With room left and a node with something left, it holds the node and its next windup runs
    /// from this tick; else it sets out for a drop-off, and frees the node. A client takes nothing
    /// from a node it holds as the server sent it: its worker carries what the take would take,
    /// and reads what the node would have left.
    fn collect(
        world: &mut World,
        workers: &mut Gatherers,
        entity: Entity,
        order: GatherOrder,
        node: Entity,
    ) {
        let now = world.resource::<SimTick>().start();
        let slots = world.get::<ActionSlots>(entity).expect("a worker's slots");
        let action = slots.slot(order.slot).and_then(|slot| slot.action);
        let gathers = world.resource::<ById<ActionId, GatherSpec>>();
        let spec = action
            .and_then(|action| gathers.get(action))
            .expect("a worker's loop is of its gather");
        let (resource, take, unit) = (spec.resource, spec.take, spec.unit);
        let carried = world
            .get::<Gatherer>(entity)
            .and_then(|gatherer| gatherer.load())
            .map_or(0, |load| {
                debug_assert_eq!(
                    load.resource, resource,
                    "a load of another resource is delivered before a take"
                );
                load.amount
            });
        let room = NonZeroU32::new(take.get().saturating_sub(carried));
        let held = *world.get::<Node>(node).expect("a node gathered");
        let unit = room.map(|room| room.min(unit));
        let taken = unit.map_or(0, |unit| held.taken(unit));
        if let (Some(unit), Some(mut node)) = (unit, Self::node_mut(world, node)) {
            node.take(unit);
        }
        let amount = carried + taken;
        let mut gatherer = world.get_mut::<Gatherer>(entity).expect("a worker");
        gatherer.carry(Some(Load { resource, amount }));
        if amount < take.get() && held.amount() > taken {
            let gathering = GatherOrder {
                step: GatherStep::Gathering { since: now },
                ..order
            };
            Gatherer::set_in(world, entity, Some(gathering));
            return;
        }
        let id = *world.get::<StableId>(node).expect("a node has an id");
        // A node of a drive stays its worker's until it leaves by its end
        // (04-capabilities/production.md, A dock may drive its gatherer through).
        let step = if Self::drives(world, node) {
            GatherStep::Exiting {
                dock: id,
                then: ExitTo::DropOff,
            }
        } else {
            GatherStep::ToDropOff { drop_off: None }
        };
        Gatherer::set_in(world, entity, Some(GatherOrder { step, ..order }));
        if !matches!(step, GatherStep::Exiting { .. }) {
            Self::free(world, workers, node, id);
        }
    }

    /// Whether the unit of `entity` is a dock of a drive.
    fn drives(world: &World, entity: Entity) -> bool {
        let unit_type = *world.get::<UnitType>(entity).expect("a dock has a type");
        let dock = world.resource::<NodeBook>().dock(unit_type);
        dock.is_some_and(|dock| dock.drive.is_some())
    }

    /// Sets the worker of `entity` inside the dock of `dock`, when it is a dock of a drive, which
    /// navigation passes it through until their bodies part (04-capabilities/navigation.md, A
    /// worker inside its dock passes through it).
    fn inside(world: &mut World, entity: Entity, dock: Entity) {
        if !Self::drives(world, dock) {
            return;
        }
        let id = *world.get::<StableId>(dock).expect("a dock has an id");
        if let Some(mut leaving) = world.get_mut::<Leaving>(entity) {
            Leaving::enter(&mut leaving, id);
        }
    }

    /// Takes the worker of `entity`, in its loop `order`, out of the dock it left by its drive's
    /// end, on as its exit says; a node it held frees to the next.
    fn exited(world: &mut World, workers: &mut Gatherers, entity: Entity, order: GatherOrder) {
        let GatherStep::Exiting { dock, then } = order.step else {
            panic!("a worker exits from its exit");
        };
        let step = match then {
            ExitTo::DropOff => Some(GatherStep::ToDropOff { drop_off: None }),
            ExitTo::Node => Some(GatherStep::ToNode),
            ExitTo::Regroup => Some(GatherStep::Regrouping { at: None }),
            ExitTo::End => None,
        };
        let next = step.map(|step| GatherOrder { step, ..order });
        Gatherer::set_in(world, entity, next);
        if dock == order.node.node {
            let left = LeftLoop {
                worker: entity,
                order,
            };
            Self::leave(world, workers, left);
        }
    }

    /// The node of `entity` to write; none on a client for a node it holds as the server sent
    /// it, whose amount and holder are the server's word, as a client writes nothing of one
    /// (10-replication-audiences.md, A client derives what it can for every unit it holds).
    fn node_mut(world: &mut World, entity: Entity) -> Option<Mut<'_, Node>> {
        if world.entity(entity).contains::<Unpredicted>() {
            return None;
        }
        Some(world.get_mut::<Node>(entity).expect("a node"))
    }

    /// Joins the delivery of the load of the worker of `entity`, which its player's resources take,
    /// to them, and sends it on as `join` says: back to a node, to regroup, or nowhere, as its
    /// loop ends, first out by the drop-off's end for one of a drive (04-capabilities/production.md,
    /// A dock may drive its gatherer through). A predicting client's form `F` joins nothing to the
    /// resources, which are the server's, and drops the load as the server does.
    fn deliver<F: RoleForm>(world: &mut World, entity: Entity, order: GatherOrder, join: LoadJoin) {
        let LoadJoin { onward, at } = join;
        Walk::go_to(world, entity, None);
        let gatherer = *world.get::<Gatherer>(entity).expect("a worker");
        if let Some(load) = gatherer.load().filter(|_| !F::PREDICTS) {
            let owner = *world
                .get::<Owner>(entity)
                .expect("a load joins its owner's");
            let slots = world.get::<ActionSlots>(entity).expect("a worker's slots");
            let action = slots.slot(order.slot).and_then(|slot| slot.action);
            let gathers = world.resource::<ById<ActionId, GatherSpec>>();
            let spec = action
                .and_then(|action| gathers.get(action))
                .expect("a worker's loop is of its gather");
            let delivery = spec.delivery(load, world.get::<UnitStats>(entity));
            world
                .player_resources_mut(owner.player_slot())
                .expect("a player of the session holds its resources")
                .try_gain(delivery.resource, delivery.amount, GainKind::Delivery)
                .expect("the step checked the player's resources take the delivery");
        }
        let mut gatherer = world.get_mut::<Gatherer>(entity).expect("a worker");
        gatherer.carry(None);
        let dock = at.and_then(|at| world.resource::<EntityIndex>().get(at));
        if let (Some(at), Some(dock)) = (at, dock.filter(|&dock| Self::drives(world, dock))) {
            Self::inside(world, entity, dock);
            let (node, then) = match onward {
                Onward::To(node) => (node, ExitTo::Node),
                Onward::Regroup => (order.node, ExitTo::Regroup),
                Onward::End => (order.node, ExitTo::End),
            };
            let step = GatherStep::Exiting { dock: at, then };
            Gatherer::set_in(
                world,
                entity,
                Some(GatherOrder {
                    node,
                    step,
                    ..order
                }),
            );
            return;
        }
        let next = match onward {
            Onward::To(node) => Some(GatherOrder {
                node,
                step: GatherStep::ToNode,
                ..order
            }),
            Onward::Regroup => Some(GatherOrder {
                step: GatherStep::Regrouping { at: None },
                ..order
            }),
            Onward::End => None,
        };
        Gatherer::set_in(world, entity, next);
    }

    /// Removes each node that ran out, as the tick ends, of those that changed since the last
    /// run, but one whose type stays empty; its waiting workers look for another as the loop next
    /// runs.
    pub(crate) fn despawn_empty_nodes(
        book: Res<'_, NodeBook>,
        nodes: Query<'_, '_, (Entity, &Node, &UnitType), (Changed<Node>, Without<Dead>)>,
        mut commands: Commands<'_, '_>,
    ) {
        for (entity, node, &unit_type) in &nodes {
            if node.amount() == 0 && !book.stays(unit_type) {
                commands.queue(move |world: &mut World| world.remove_units(&[entity]));
            }
        }
    }

    /// The gather loop of the worker `entity`, a gatherer that left a producer that starts its
    /// gatherers, as `GatherView::seek` gives it: a one-shot system, which the producer's exit
    /// runs.
    pub(crate) fn seek(In(entity): In<Entity>, view: GatherView<'_, '_>) -> Option<GatherOrder> {
        view.seek(entity, &view.relations.get())
    }

    /// Gives each worker in its loop the engine tag `gathering`, and takes it from one whose loop
    /// ended. The tag follows from the worker's loop alone, so a run visits only the workers whose
    /// loop or status tags changed since its last.
    pub(crate) fn tag_gatherers(
        mut workers: Query<
            '_,
            '_,
            (&Gatherer, &mut StatusTags),
            Or<(Changed<Gatherer>, Changed<StatusTags>)>,
        >,
    ) {
        for (gatherer, mut status) in &mut workers {
            let looping = gatherer
                .order()
                .is_some_and(|order| order.step != GatherStep::Ordered);
            let wanted = status.turned(Production::GATHERING, looping);
            status.set_if_neq(wanted);
        }
    }
}
