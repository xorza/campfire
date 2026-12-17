use std::slice;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Allow, Changed, Without};
use bevy_ecs::system::{Query, Res, SystemParam};
use campfire_actions::{ActionBook, ActionSlots, Aim, Caster};
use campfire_common::{PlayerSlot, Tick, Ticks};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_math::{Num, Vec3};
use campfire_names::Filters;
use campfire_players::{OnMatch, PlayerResources, PlayerRows, ResourceAmount};
use campfire_sim::{EntityIndex, Position, SimTick, StableId, Unpredicted};
use campfire_stats::UnitStats;
use campfire_units::{Body, Dead, Facing, MapBook, Owner, WalkReadOnlyItem};
use campfire_values::{ActionId, Motion, Relations, ResourceId, Team, UnitTags, UnitType};

use crate::gather_loop::WorkerParts;
use crate::gather_loop::checked_gather::CheckedGather;
use crate::gather_loop::gather::Gather;
use crate::gather_loop::location::LoopTarget;
use crate::gather_loop::step::{LoadJoin, Onward, Step};
use crate::gather_spec::GatherSpec;
use crate::gatherer::{GatherOrder, GatherStep, Gatherer, Load, NodeAt};
use crate::node::Node;
use crate::node_book::NodeBook;
use crate::site::Site;

/// What the gather loop reads of the match: the books, the workers, the nodes, the drop-offs and
/// the units a worker may regroup at.
/// A client reads the nodes it holds as the server sent them, as it predicts none.
#[derive(SystemParam, Debug)]
pub struct GatherView<'w, 's> {
    pub(super) tick: Res<'w, SimTick>,
    pub(super) index: Res<'w, EntityIndex>,
    pub(super) book: Res<'w, ActionBook>,
    pub(super) gathers: Res<'w, ById<ActionId, GatherSpec>>,
    pub(super) nodes_book: Res<'w, NodeBook>,
    pub(super) map: Res<'w, MapBook>,
    pub(super) relations: OnMatch<'w, 's, Relations>,
    pub(super) resources: PlayerRows<'w, 's, PlayerResources>,
    pub(super) workers: Query<'w, 's, WorkerParts, Without<Dead>>,
    pub(super) nodes: Query<
        'w,
        's,
        (
            Entity,
            &'static StableId,
            &'static Position,
            Option<&'static Body>,
            &'static UnitType,
            &'static Node,
            &'static Team,
            Option<&'static UnitTags>,
        ),
        (Without<Dead>, Allow<Unpredicted>),
    >,
    pub(super) drop_offs: Query<
        'w,
        's,
        (
            &'static StableId,
            &'static Position,
            Option<&'static Body>,
            &'static UnitType,
            &'static Owner,
        ),
        (Without<Dead>, Without<Site>),
    >,
    pub(super) regroups: Query<
        'w,
        's,
        (
            &'static StableId,
            &'static Position,
            Option<&'static Body>,
            &'static Owner,
            &'static Team,
            Option<&'static UnitTags>,
        ),
        Without<Dead>,
    >,
    pub(super) changed: Query<'w, 's, Entity, (Changed<Gatherer>, Without<Dead>)>,
    pub(super) facings: Query<'w, 's, &'static Facing, Allow<Unpredicted>>,
}

/// A worker's parts as the loop reads them.
type WorkerRow<'a> = (
    Entity,
    &'a StableId,
    &'a Position,
    Option<&'a Body>,
    &'a Team,
    Option<&'a Owner>,
    &'a ActionSlots,
    &'a Gatherer,
    Option<WalkReadOnlyItem<'a, 'a>>,
    Option<&'a UnitTags>,
    Option<&'a UnitStats>,
);

/// A node's parts as the loop reads them.
type NodeRow<'a> = (
    Entity,
    &'a StableId,
    &'a Position,
    Option<&'a Body>,
    &'a UnitType,
    &'a Node,
    &'a Team,
    Option<&'a UnitTags>,
);

/// A worker as the loop looks at nodes for it: its gather, its team, and the match's relations,
/// read once for each step.
#[derive(Debug, Clone, Copy)]
struct Seeker<'a> {
    gather: Gather<'a>,
    team: Team,
    relations: &'a Relations,
}

/// What a worker's gather takes of a node: its resource and its filter, by how the worker's team
/// regards the node's.
#[derive(Debug, Clone, Copy)]
struct NodeRule<'a> {
    resource: ResourceId,
    filter: &'a Filters,
    team: Team,
    relations: &'a Relations,
}

impl<'a> Seeker<'a> {
    /// The rule of the nodes its gather takes.
    const fn rule(self) -> NodeRule<'a> {
        NodeRule {
            resource: self.gather.spec.resource,
            filter: self.gather.filter,
            team: self.team,
            relations: self.relations,
        }
    }
}

/// A worker as it takes its load to a drop-off or regroups: its id, where it stands, its owner,
/// its loop, its load, its node while it stands, how it looks at nodes, its walk, and its stats,
/// which its delivery reads.
#[derive(Debug, Clone, Copy)]
struct Hauler<'a> {
    id: StableId,
    worker: LoopTarget,
    owner: Option<Owner>,
    order: GatherOrder,
    load: Option<Load>,
    node: Option<FoundNode>,
    seeker: Seeker<'a>,
    walk: Option<&'a WalkReadOnlyItem<'a, 'a>>,
    stats: Option<&'a UnitStats>,
}

/// A load a worker of `owner` brings: its resource, which a drop-off of the player takes or not.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Haul {
    pub(crate) owner: PlayerSlot,
    pub(crate) resource: ResourceId,
}

/// A node the loop found: its entity, and where it stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct FoundNode {
    pub(super) entity: Entity,
    pub(super) location: LoopTarget,
}

impl GatherView<'_, '_> {
    /// The gather in `slot` of `slots`; `None` for a slot that holds none, or holds one not yet
    /// learned.
    pub(crate) fn gather(&self, slots: &ActionSlots, slot: u8) -> Option<Gather<'_>> {
        let action_slot = slots.slot(slot)?;
        let action = self.book.get(action_slot.action?)?;
        let spec = self.gathers.get(action_slot.action?)?;
        let Aim::Unit {
            filters: filter, ..
        } = &action.aim
        else {
            return None;
        };
        let rank = action_slot.rank?;
        let range = slots.meters_in(&self.book, slot)?;
        let ticks = action.values(rank).windup.get().max(1);
        Some(Gather {
            spec,
            filter,
            range,
            time: ticks,
        })
    }

    /// Whether the living worker `worker` gathers the living node `node` with the gather in
    /// `slot`, learned or not, as its loop takes a node: of the gather's resource, with something
    /// left, and one the gather's filter selects; whether it may gather then is its order's and its
    /// loop's own test (04-capabilities/control.md, A bot's search runs its order's own test).
    pub fn gathers(&self, worker: StableId, slot: u8, node: StableId) -> bool {
        let found = self
            .index
            .get(worker)
            .and_then(|at| self.workers.get(at).ok());
        let Some((.., &team, _, slots, _, _, _, _)) = found else {
            return false;
        };
        let Some(action) = slots.slot(slot).and_then(|held| held.action) else {
            return false;
        };
        let (
            Some(spec),
            Some(Aim::Unit {
                filters: filter, ..
            }),
        ) = (
            self.gathers.get(action),
            self.book.get(action).map(|action| &action.aim),
        )
        else {
            return false;
        };
        let relations = self.relations.get();
        let rule = NodeRule {
            resource: spec.resource,
            filter,
            team,
            relations: &relations,
        };
        let row = self.index.get(node).and_then(|at| self.nodes.get(at).ok());
        row.is_some_and(|row| self.takes_node(&row, rule))
    }

    /// The living node of id `node` that `seeker`'s gather gathers for it, with something left:
    /// one that ran out is gone to the loop, though it stands until the tick ends.
    fn node(&self, node: StableId, seeker: Seeker<'_>) -> Option<FoundNode> {
        self.found(self.nodes.get(self.index.get(node)?).ok()?, seeker)
    }

    /// Whether `rule`'s gather takes the node of `row`: one of its resource, with something left,
    /// that its filter selects.
    fn takes_node(&self, row: &NodeRow<'_>, rule: NodeRule<'_>) -> bool {
        let (_, _, _, _, &unit_type, node, &node_team, tags) = *row;
        let relation = rule.relations.between(rule.team, node_team);
        let tags = tags.map_or_default(|tags| tags.tags);
        node.amount() > 0
            && self.nodes_book.resource(unit_type) == Some(rule.resource)
            && rule.filter.selects(relation, tags)
    }

    /// The node of `row`, when `seeker`'s gather gathers it for it, as `node` finds one.
    fn found(&self, row: NodeRow<'_>, seeker: Seeker<'_>) -> Option<FoundNode> {
        let ours = self.takes_node(&row, seeker.rule());
        let (entity, &id, &at, body, &unit_type, ..) = row;
        let unit = DockUnit {
            entity,
            id,
            unit_type,
            at: at.get(),
            body: body.copied(),
        };
        ours.then(|| FoundNode {
            entity,
            location: self.location(unit),
        })
    }

    /// Where a worker goes to at `unit`: its dock's point, turned with it, for a type of one, into
    /// the unit for a dock of a drive, else its body (04-capabilities/production.md, A dock has
    /// its point; 04-capabilities/production.md, A dock may drive its gatherer through).
    fn location(&self, unit: DockUnit) -> LoopTarget {
        match self.nodes_book.dock(unit.unit_type) {
            Some(dock) => LoopTarget {
                position: dock.at.placed(unit.at, self.angle(unit.entity)),
                body: None,
                into: dock.drive.map(|_| unit.id),
            },
            None => LoopTarget::place(unit.at, unit.body),
        }
    }

    /// The angle the unit of `entity` faces at, in degrees, 0 for one that faces no way.
    fn angle(&self, entity: Entity) -> Num {
        let facing = self.facings.get(entity).ok();
        facing.map_or(Num::ZERO, |facing| facing.degrees())
    }

    /// The `end` of the drive of the living dock `dock`, a node or a drop-off, which a worker walks
    /// into it to; none for one gone or of no drive (04-capabilities/production.md, A dock may
    /// drive its gatherer through).
    fn drive(&self, dock: StableId, end: DriveEnd) -> Option<LoopTarget> {
        let entity = self.index.get(dock)?;
        let (at, unit_type) = if let Ok((_, _, &at, _, &unit_type, ..)) = self.nodes.get(entity) {
            (at, unit_type)
        } else {
            let (_, &at, _, &unit_type, _) = self.drop_offs.get(entity).ok()?;
            (at, unit_type)
        };
        let drive = self.nodes_book.dock(unit_type)?.drive?;
        let point = match end {
            DriveEnd::Start => drive.start,
            DriveEnd::End => drive.end,
        };
        Some(LoopTarget {
            position: point.placed(at.get(), self.angle(entity)),
            body: None,
            into: Some(dock),
        })
    }

    /// The nearest living node to a worker at `from` that `seeker`'s gather gathers, whose body
    /// comes within its bounce of `near`'s, and that no worker holds: by the distance to its
    /// body, the lower stable id on a tie.
    fn free_node_near(&self, from: Vec3, seeker: Seeker<'_>, near: LoopTarget) -> Option<NodeAt> {
        let near_shape = Body::shape_of(near.body.as_ref());
        self.nodes
            .iter()
            .filter(|(.., node, _, _)| node.holder().is_none())
            .filter_map(|row| {
                let id = *row.1;
                let location = self.found(row, seeker)?.location;
                let shape = Body::shape_of(location.body.as_ref());
                let within = self.map.metric().reaches(
                    Placed::new(near.position, near_shape),
                    seeker.gather.spec.bounce,
                    Placed::new(location.position, shape),
                );
                within.then_some((location.distance_from(from), id, location.position))
            })
            .min_by_key(|&(distance, id, _)| (distance, id))
            .map(|(_, node, at)| NodeAt { node, position: at })
    }

    /// Whether a drop-off of `unit_type` that `drop_owner` owns takes `delivery`: one of the
    /// worker's player that takes its resource.
    pub(crate) fn takes(&self, drop_owner: Owner, unit_type: UnitType, delivery: Haul) -> bool {
        drop_owner.player_slot() == delivery.owner
            && self.nodes_book.takes(unit_type, delivery.resource)
    }

    /// Where the living, complete drop-off `id` stands, when it takes `delivery`.
    fn drop_off_location(&self, id: StableId, delivery: Haul) -> Option<LoopTarget> {
        let entity = self.index.get(id)?;
        let (_, &at, body, &unit_type, drop_owner) = self.drop_offs.get(entity).ok()?;
        let unit = DockUnit {
            entity,
            id,
            unit_type,
            at: at.get(),
            body: body.copied(),
        };
        self.takes(*drop_owner, unit_type, delivery)
            .then(|| self.location(unit))
    }

    /// The nearest living, complete drop-off that takes `delivery`, to a worker at `from`: by
    /// the distance to its body, the lower stable id on a tie.
    pub(super) fn drop_off(&self, from: Vec3, delivery: Haul) -> Option<StableId> {
        self.drop_offs
            .iter()
            .filter(|&(.., &unit_type, drop_owner)| self.takes(*drop_owner, unit_type, delivery))
            .map(|(&id, &at, body, ..)| {
                let location = LoopTarget::place(at.get(), body.copied());
                (location.distance_from(from), id)
            })
            .min()
            .map(|(_, id)| id)
    }

    /// Whether player `owner`'s resources take `delivery`: a match that keeps them, and an amount
    /// the delivery does not carry past the largest an amount holds.
    fn joins(&self, owner: PlayerSlot, delivery: ResourceAmount) -> bool {
        self.resources
            .of_player_slot(owner)
            .is_some_and(|resources| resources.takes(slice::from_ref(&delivery)))
    }

    /// Whether `worker`, with a gather of `gather`, reaches `at`.
    pub(super) fn reaches(&self, worker: LoopTarget, gather: Gather<'_>, at: LoopTarget) -> bool {
        let shape = Body::shape_of(worker.body.as_ref());
        let to = Body::shape_of(at.body.as_ref());
        self.map.metric().reaches(
            Placed::new(worker.position, shape),
            gather.range,
            Placed::new(at.position, to),
        )
    }

    /// What the worker of `entity` does in its loop this tick, with the match's `relations`, which
    /// the caller reads once for each read of the view.
    pub(crate) fn step(&self, entity: Entity, relations: &Relations) -> Step {
        let Ok((_, &id, &from, body, &team, owner, slots, gatherer, walk, tags, stats)) =
            self.workers.get(entity)
        else {
            return Step::Hold;
        };
        let Some(order) = gatherer.order() else {
            return Step::Hold;
        };
        let Some(gather) = self.gather(slots, order.slot) else {
            return Step::Stop;
        };
        let seeker = Seeker {
            gather,
            team,
            relations,
        };
        let worker = LoopTarget::place(from.get(), body.copied());
        let node = self.node(order.node.node, seeker);
        if Caster::of(tags, Motion::Own, None).blocked(slots.slot(order.slot), &self.book) {
            return match (order.step, node) {
                (GatherStep::Gathering { .. }, Some(node)) => Step::Interrupt(node.entity),
                _ => Step::Hold,
            };
        }
        let gone = LoopTarget::place(order.node.position, None);
        let search = || match self.free_node_near(from.get(), seeker, gone) {
            Some(next) => Step::Retarget(next),
            None => Self::nowhere(gather),
        };
        // A load of another resource than its gather's, as a restore or a slot that changed its
        // gather leaves one, goes to a drop-off of its own before the gather takes any, so no
        // take counts it as the gather's (04-capabilities/production.md, A worker delivers what
        // it carries before it gathers another resource).
        let load = gatherer.load();
        let foreign = load.is_some_and(|load| load.resource != gather.spec.resource);
        let hauler = Hauler {
            id,
            worker,
            owner: owner.copied(),
            order,
            load,
            node,
            seeker,
            walk: walk.as_ref(),
            stats,
        };
        match order.step {
            GatherStep::Ordered => Step::Hold,
            GatherStep::ToNode | GatherStep::Waiting { .. } if foreign => {
                self.haul(&hauler, None, Docked::Out)
            }
            GatherStep::ToNode => {
                let Some(FoundNode { entity, location }) = node else {
                    return search();
                };
                let (.., &unit_type, node, _, _) =
                    self.nodes.get(entity).expect("a node found this tick");
                // A node of a drive is entered at its start (04-capabilities/production.md, A dock
                // may drive its gatherer through).
                let start = self.drive(order.node.node, DriveEnd::Start);
                let approach = start.unwrap_or(location);
                // A node of waiting places queues its workers there from afar, as the original's
                // trucks reserve their approach before they come; any other, at it
                // (04-capabilities/production.md, A node's workers wait at its places).
                let reaches = self.reaches(worker, gather, approach);
                if !reaches && self.nodes_book.waiting(unit_type).is_empty() {
                    return approach.walk_from(from.get(), walk.as_ref());
                }
                // A crippled node lets none in: its workers wait at it, as the original's trucks
                // wait at its approach (04-capabilities/production.md, A node may be crippled).
                if node.crippled() {
                    return Step::Wait;
                }
                // A node that freed to this worker as it waited is its own to take.
                if node.holder().is_none_or(|holder| holder == id) {
                    return match (reaches, start) {
                        (true, Some(_)) => Step::Enter {
                            dock: order.node.node,
                            node: Some(entity),
                        },
                        (true, None) => Step::Take(entity),
                        (false, _) => approach.walk_from(from.get(), walk.as_ref()),
                    };
                }
                match self.free_node_near(from.get(), seeker, location) {
                    Some(next) => Step::Retarget(next),
                    None => Step::Wait,
                }
            }
            GatherStep::Waiting { since } => match node {
                Some(found) => self.wait(&hauler, found, since),
                None => search(),
            },
            GatherStep::Gathering { since } => {
                let Some(FoundNode { entity, .. }) = node else {
                    return search();
                };
                // No two workers gather one node at once: one another worker holds is not this
                // one's. A predicting client holds the node's holder as the server sent it.
                let (.., node, _, _) = self.nodes.get(entity).expect("a node found this tick");
                if node.holder().is_some_and(|holder| holder != id) {
                    return search();
                }
                if foreign {
                    return Step::Interrupt(entity);
                }
                if self.tick.start() >= since.after(Ticks::new(gather.time)) {
                    Step::Collect(entity)
                } else {
                    Step::Hold
                }
            }
            GatherStep::Entering { dock } if dock == order.node.node => {
                let Some(FoundNode { entity, location }) = node else {
                    return search();
                };
                if self.reaches(worker, gather, location) {
                    Step::Take(entity)
                } else {
                    location.walk_from(from.get(), walk.as_ref())
                }
            }
            GatherStep::Entering { dock } => self.haul(&hauler, Some(dock), Docked::In),
            GatherStep::Exiting { dock, .. } => match self.drive(dock, DriveEnd::End) {
                Some(end) if !self.reaches(worker, gather, end) => {
                    match end.walk_from(from.get(), walk.as_ref()) {
                        Step::Stop => Step::Exited,
                        walk => walk,
                    }
                }
                _ => Step::Exited,
            },
            GatherStep::ToDropOff { drop_off } => self.haul(&hauler, drop_off, Docked::Out),
            GatherStep::Delivering { drop_off, since } => {
                self.haul(&hauler, Some(drop_off), Docked::Since(since))
            }
            GatherStep::Regrouping { at } => self.regroup(&hauler, at),
        }
    }

    /// What a worker `at` its loop does as it waits for its node `found` from the tick `since`:
    /// once the node frees to it, it goes to take it; at a node of waiting places, it walks to the
    /// place of its rank among the node's waiting workers, by the tick they began to wait, then by
    /// stable id, as `advanceApproachPosition` moves a truck up the queue, and stands there; past
    /// the last place, or at a node of none, it stands where it waits
    /// (04-capabilities/production.md, A node's workers wait at its places).
    fn wait(&self, at: &Hauler<'_>, found: FoundNode, since: Tick) -> Step {
        let (_, &node_id, &place, _, &unit_type, node, ..) = self
            .nodes
            .get(found.entity)
            .expect("a node found this tick");
        if node.holder() == Some(at.id) && !node.crippled() {
            return Step::Retarget(at.order.node);
        }
        let places = self.nodes_book.waiting(unit_type);
        if places.is_empty() {
            return Step::Hold;
        }
        let ahead = |row: &WorkerRow<'_>| {
            let (id, gatherer) = (*row.1, row.7);
            gatherer.order().is_some_and(|order| {
                let GatherStep::Waiting { since: theirs } = order.step else {
                    return false;
                };
                order.node.node == node_id && (theirs, id) < (since, at.id)
            })
        };
        let rank = self.workers.iter().filter(ahead).count();
        let Some(&point) = places.get(rank) else {
            return Step::Hold;
        };
        let facing = self.facings.get(found.entity).ok();
        let angle = facing.map_or(Num::ZERO, |facing| facing.degrees());
        let stand = LoopTarget::place(point.placed(place.get(), angle), None);
        if self.reaches(at.worker, at.seeker.gather, stand) {
            return Step::Hold;
        }
        match stand.walk_from(at.worker.position, at.walk) {
            Step::Stop => Step::Hold,
            walk => walk,
        }
    }

    /// What a worker of `gather` does with nowhere to go: it regroups, or, of a gather that names
    /// no unit to regroup at, its loop ends.
    fn nowhere(gather: Gather<'_>) -> Step {
        if gather.spec.regroup.is_empty() {
            Step::Stop
        } else {
            Step::Regroup(None)
        }
    }

    /// Where a worker of `gather` goes once its load joins its player's, to `next` or, with none,
    /// as it goes with nowhere to go.
    fn onward(gather: Gather<'_>, next: Option<NodeAt>) -> Onward {
        match next {
            Some(node) => Onward::To(node),
            None if gather.spec.regroup.is_empty() => Onward::End,
            None => Onward::Regroup,
        }
    }

    /// What a worker `at` its loop does as it regroups at the unit `unit`, none until it chooses
    /// one: with a load, it takes it to the nearest drop-off that takes it, and with none, to the
    /// nearest free node it gathers whose body comes within its bounce of the worker's, as
    /// `findBestSupplyWarehouse` looks from the truck; else it walks to the unit, which it chooses
    /// as `regroup_unit` does once it has none or its unit is gone or no longer its player's, and
    /// stands within its gather's range of it, or where it stands with no unit to go to or none
    /// its walk reaches (04-capabilities/production.md, A gatherer with nowhere to go regroups).
    fn regroup(&self, at: &Hauler<'_>, unit: Option<StableId>) -> Step {
        let Some(owner) = at.owner.map(Owner::player_slot) else {
            return Step::Stand;
        };
        let from = at.worker.position;
        match at.load {
            Some(load) => {
                let delivery = Haul {
                    owner,
                    resource: load.resource,
                };
                if let Some(drop_off) = self.drop_off(from, delivery) {
                    return Step::Choose(drop_off);
                }
            }
            None => {
                if let Some(next) = self.free_node_near(from, at.seeker, at.worker) {
                    return Step::Retarget(next);
                }
            }
        }
        let location = unit.and_then(|id| self.regroup_location(id, owner));
        let Some(location) = location else {
            return match self.regroup_unit(at, owner) {
                Some(chosen) if unit != Some(chosen) => Step::Regroup(Some(chosen)),
                _ => Step::Stand,
            };
        };
        if self.reaches(at.worker, at.seeker.gather, location) {
            return Step::Stand;
        }
        match location.walk_from(from, at.walk) {
            Step::Stop => Step::Stand,
            walk => walk,
        }
    }

    /// The nearest living unit of player `owner` but the worker `at` that the first of its
    /// gather's regroup filters that selects any of them selects, by how the worker's team
    /// regards the unit's: by the distance to its body, the lower stable id on a tie, as
    /// `RegroupingState` walks a truck to its player's closest cash generator, else its command
    /// center, else its structure.
    fn regroup_unit(&self, at: &Hauler<'_>, owner: PlayerSlot) -> Option<StableId> {
        let seeker = at.seeker;
        seeker.gather.spec.regroup.iter().find_map(|filter| {
            self.regroups
                .iter()
                .filter(|&(&id, _, _, unit_owner, &team, tags)| {
                    let relation = seeker.relations.between(seeker.team, team);
                    let tags = tags.map_or_default(|tags| tags.tags);
                    id != at.id
                        && unit_owner.player_slot() == owner
                        && filter.selects(relation, tags)
                })
                .map(|(&id, &place, body, ..)| {
                    let location = LoopTarget::place(place.get(), body.copied());
                    (location.distance_from(at.worker.position), id)
                })
                .min()
                .map(|(_, id)| id)
        })
    }

    /// Where the living unit `id` stands, when player `owner` owns it.
    fn regroup_location(&self, id: StableId, owner: PlayerSlot) -> Option<LoopTarget> {
        let (_, &at, body, unit_owner, ..) = self.regroups.get(self.index.get(id)?).ok()?;
        (unit_owner.player_slot() == owner).then(|| LoopTarget::place(at.get(), body.copied()))
    }

    /// What a worker `at` its drop-off does with its load, its loop at `drop_off`, `docked` there
    /// as it says: it walks to the drop-off, through its drive's start first for a drop-off of one,
    /// else stands there for its gather's time, then its load joins its player's, and it goes back
    /// to its node, or the free node nearest it within its bounce of the node's place once it is
    /// gone.
    fn haul(&self, at: &Hauler<'_>, drop_off: Option<StableId>, docked: Docked) -> Step {
        let order = at.order;
        let gather = at.seeker.gather;
        let Some(load) = at.load else {
            return Step::Deliver(LoadJoin {
                onward: Self::onward(gather, at.node.map(|_| order.node)),
                at: None,
            });
        };
        // A worker no player owns has no drop-off.
        let Some(owner) = at.owner.map(Owner::player_slot) else {
            return Step::Stand;
        };
        let delivery = Haul {
            owner,
            resource: load.resource,
        };
        let from = at.worker.position;
        let chosen = drop_off.and_then(|id| Some((id, self.drop_off_location(id, delivery)?)));
        let Some((drop_off, location)) = chosen else {
            return match self.drop_off(from, delivery) {
                Some(next) => Step::Choose(next),
                None if gather.spec.regroup.is_empty() => Step::Stand,
                None => Step::Regroup(None),
            };
        };
        // A drop-off of a drive is entered at its start (04-capabilities/production.md, A dock may
        // drive its gatherer through).
        if docked == Docked::Out
            && let Some(start) = self.drive(drop_off, DriveEnd::Start)
        {
            return if self.reaches(at.worker, gather, start) {
                Step::Enter {
                    dock: drop_off,
                    node: None,
                }
            } else {
                start.walk_from(from, at.walk)
            };
        }
        if !self.reaches(at.worker, gather, location) {
            // One pushed off as it stood there walks back, and stands its whole time again.
            return match docked {
                Docked::Since(_) => Step::Choose(drop_off),
                Docked::Out | Docked::In => location.walk_from(from, at.walk),
            };
        }
        let deliver = gather.spec.deliver;
        match docked {
            Docked::Out | Docked::In if deliver != Ticks::ZERO => return Step::Unload(drop_off),
            Docked::Since(since) if self.tick.start() < since.after(deliver) => return Step::Hold,
            _ => {}
        }
        if !self.joins(owner, gather.spec.delivery(load, at.stats)) {
            return Step::Stand;
        }
        let gone = LoopTarget::place(order.node.position, None);
        let back = match at.node {
            Some(_) => Some(order.node),
            None => self.free_node_near(from, at.seeker, gone),
        };
        Step::Deliver(LoadJoin {
            onward: Self::onward(gather, back),
            at: Some(drop_off),
        })
    }

    /// The gather loop of the worker of `entity` as it leaves a producer that starts its
    /// gatherers, with the match's `relations`: by the first gather in its slots, to the nearest
    /// free node it gathers whose body comes within the gather's bounce of the worker's, to be
    /// checked as the next tick's orders are; none with no such node.
    pub(crate) fn seek(&self, entity: Entity, relations: &Relations) -> Option<GatherOrder> {
        let (_, _, &from, body, &team, _, slots, ..) = self.workers.get(entity).ok()?;
        let (slot, gather) = slots
            .indexed()
            .find_map(|(slot, _)| Some((slot, self.gather(slots, slot)?)))?;
        let seeker = Seeker {
            gather,
            team,
            relations,
        };
        let here = LoopTarget::place(from.get(), body.copied());
        let node = self.free_node_near(from.get(), seeker, here)?;
        Some(GatherOrder {
            slot,
            node,
            step: GatherStep::Ordered,
        })
    }

    /// The check of the gather order of the worker of `entity`, when it applied this tick, with
    /// the match's `relations`.
    pub(super) fn resolve(&self, entity: Entity, relations: &Relations) -> Option<CheckedGather> {
        let (_, _, _, _, &team, owner, slots, gatherer, ..) = self.workers.get(entity).ok()?;
        let order = gatherer.order()?;
        if order.step != GatherStep::Ordered {
            return None;
        }
        let checked = |order| Some(CheckedGather { entity, order });
        let Some(gather) = self.gather(slots, order.slot) else {
            return checked(None);
        };
        let target = order.node.node;
        let seeker = Seeker {
            gather,
            team,
            relations,
        };
        if let Some(found) = self.node(target, seeker) {
            let node = NodeAt {
                node: target,
                position: found.location.position,
            };
            // A load of any resource goes to a drop-off of its own first
            // (04-capabilities/production.md, A worker delivers what it carries before it gathers
            // another resource).
            let step = match gatherer.load() {
                Some(_) => GatherStep::ToDropOff { drop_off: None },
                None => GatherStep::ToNode,
            };
            return checked(Some(GatherOrder {
                node,
                step,
                ..order
            }));
        }
        let returns = gatherer.load().zip(owner).is_some_and(|(load, owner)| {
            let delivery = Haul {
                owner: owner.player_slot(),
                resource: load.resource,
            };
            let location = self.drop_off_location(target, delivery);
            location.is_some()
        });
        if !returns {
            return checked(None);
        }
        let node = gatherer
            .last()
            .expect("a load comes of a gather, which keeps its node");
        let step = GatherStep::ToDropOff {
            drop_off: Some(target),
        };
        checked(Some(GatherOrder {
            node,
            step,
            ..order
        }))
    }
}

/// A node a worker holds, as the loop starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct HeldNode {
    pub(super) entity: Entity,
    pub id: StableId,
    pub(super) holder: StableId,
}

/// A unit a worker docks at: its entity, its id, its type, where it stands, and its body.
#[derive(Debug, Clone, Copy)]
struct DockUnit {
    entity: Entity,
    id: StableId,
    unit_type: UnitType,
    at: Vec3,
    body: Option<Body>,
}

/// An end of a dock's drive.
#[derive(Debug, Clone, Copy)]
enum DriveEnd {
    Start,
    End,
}

/// Where a worker stands to its drop-off: outside it, entered by its drive, or standing at its
/// point from the tick it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Docked {
    Out,
    In,
    Since(Tick),
}
