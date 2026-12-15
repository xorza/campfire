use std::ops::ControlFlow;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Changed, Or, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::ActionProgress;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_sim::{
    DueIndex, DueUnit, EntityIndex, MatchRate, Position, SimTick, StableId, UnitDues,
};
use campfire_units::{AtWork, Body, Dead, Destination, Life, MapBook, Owner, UnitsNear, Walk};
use campfire_values::UnitType;

use crate::activity::{Activity, ActivityParts};
use crate::builder::Builder;
use crate::docker::Docker;
use crate::gatherer::Gatherer;
use crate::repair_spec::{RepairIdle, RepairSpec};
use crate::repair_wait::RepairWait;
use crate::repairer::{RepairOrder, Repairer};
use crate::repairing::Repairing;

/// The systems of repair: each repairer's walk to its target and its hold of it, its heal, and
/// the idle repairers' search (04-capabilities/production.md, Repair is a builder's own).
#[derive(Debug)]
pub(crate) struct Repairs;

/// A target its repairer holds this tick: the target, and the repairer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RepairHold {
    target: StableId,
    repairer: StableId,
}

/// The living repairers, with where they stand, their bodies, their orders and their walks.
type Walkers<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static Body>,
        &'static mut Repairer,
        Option<Walk>,
    ),
    Without<Dead>,
>;

/// The parts a repairer's activity reads, each none for a repairer that holds none.
type ActivityReads = (
    Option<&'static ActionProgress>,
    Option<&'static Destination>,
    Option<&'static AtWork>,
    Option<&'static Gatherer>,
    Option<&'static Builder>,
    Option<&'static Docker>,
);

/// The parts of `ActivityReads` of one unit.
type ActivityReadsItem<'a> = (
    Option<&'a ActionProgress>,
    Option<&'a Destination>,
    Option<&'a AtWork>,
    Option<&'a Gatherer>,
    Option<&'a Builder>,
    Option<&'a Docker>,
);

/// The living repairers of an idle search whose activity may have changed since the last run.
type Watched<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static StableId,
        &'static UnitType,
        ActivityReads,
        &'static Repairer,
        &'static mut RepairWait,
    ),
    (
        Or<(
            Changed<ActionProgress>,
            Changed<Destination>,
            Changed<Builder>,
            Changed<Gatherer>,
            Changed<Repairer>,
            Changed<Docker>,
            Added<RepairWait>,
        )>,
        Without<Dead>,
    ),
>;

/// The living repairers of an idle search, with where they stand, their players and activities.
type Searchers<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static Owner>,
        ActivityReads,
        &'static mut Repairer,
        &'static mut RepairWait,
    ),
    Without<Dead>,
>;

impl Repairs {
    /// Ends the repair order of each repairer that died since the last run: a dead unit takes no
    /// order.
    pub(crate) fn forget_dead(
        mut repairers: Query<'_, '_, (Entity, &StableId, &mut Repairer), Added<Dead>>,
        mut index: ResMut<'_, DueIndex<Repairer>>,
    ) {
        for (entity, &id, mut repairer) in &mut repairers {
            if repairer.order().is_some() {
                repairer.set(None, &mut UnitDues::new(&mut index, id, entity));
            }
        }
    }

    /// Runs each repairer's order, in Act, by stable id: one whose target its repair no more takes,
    /// as it came whole, died, or sold, stands and ends it; out of its reach of the target's body,
    /// it walks into the target, as a cast walks into its unit, so a side of the body its walker
    /// cannot reach takes it to the reached cell nearest the target's place, unless it arrived
    /// short of that place, which ends it; within its reach, it stands and holds the target,
    /// unless another repairer holds it, which ends it, as Zero Hour's
    /// `attemptHealingFromSoleBenefactor` refuses a second dozer (04-capabilities/production.md,
    /// One repairer at a time; 04-capabilities/production.md, Repair is a builder's own). The
    /// holds of the tick before stand as the run starts, so the repairer that came first keeps its
    /// target, and of two that come in one tick the lower stable id takes it. A repairer whose
    /// order ended, or that died, leaves the index, which then holds only the repairers of an
    /// order, for `heal`.
    pub(crate) fn run(
        (repairing, map): (Repairing<'_, '_>, Res<'_, MapBook>),
        mut repairers: Walkers<'_, '_>,
        mut index: ResMut<'_, DueIndex<Repairer>>,
        (mut due, mut held): (Local<'_, Vec<DueUnit>>, Local<'_, Vec<RepairHold>>),
    ) {
        due.clear();
        index.peek_due(Tick::ZERO, &mut due);
        // A repairer whose order ended, or that died or went, leaves the index.
        due.retain(|unit| {
            let ordered = (repairers.get(unit.entity))
                .is_ok_and(|(.., repairer, _)| repairer.order().is_some());
            if !ordered {
                index.forget(unit.entity);
            }
            ordered
        });
        held.clear();
        held.extend(due.iter().filter_map(|unit| {
            let (.., repairer, _) = repairers.get(unit.entity).ok()?;
            let order = repairer.order().filter(|order| order.holds)?;
            Some(RepairHold {
                target: order.target,
                repairer: unit.id,
            })
        }));
        for &DueUnit { id, entity } in &*due {
            let (&from, body, mut repairer, mut walk) = repairers
                .get_mut(entity)
                .expect("a repairer read this tick");
            let order = repairer.order().expect("a repairer of an order");
            let release = |held: &mut Vec<RepairHold>| held.retain(|hold| hold.repairer != id);
            let Some(aim) = repairing.aim(entity, order.target) else {
                release(&mut held);
                if let Some(walk) = &mut walk {
                    walk.to(None);
                }
                repairer.set(None, &mut UnitDues::new(&mut index, id, entity));
                continue;
            };
            let builder = Placed::new(from.get(), Body::shape_of(body));
            if !map.metric().reaches(builder, aim.spec.reach, aim.placed) {
                release(&mut held);
                let to = aim.placed.position;
                match &mut walk {
                    Some(walk) if !walk.gives_up(to) => {
                        walk.to_unit(order.target, to);
                        if order.holds {
                            repairer.set(
                                Some(RepairOrder {
                                    holds: false,
                                    ..order
                                }),
                                &mut UnitDues::new(&mut index, id, entity),
                            );
                        }
                    }
                    _ => repairer.set(None, &mut UnitDues::new(&mut index, id, entity)),
                }
                continue;
            }
            if let Some(walk) = &mut walk {
                walk.to(None);
            }
            let holder = held.iter().find(|hold| hold.target == order.target);
            match holder.map(|hold| hold.repairer) {
                Some(holder) if holder != id => {
                    repairer.set(None, &mut UnitDues::new(&mut index, id, entity));
                }
                Some(_) => {}
                None => {
                    held.push(RepairHold {
                        target: order.target,
                        repairer: id,
                    });
                    repairer.set(
                        Some(RepairOrder {
                            holds: true,
                            ..order
                        }),
                        &mut UnitDues::new(&mut index, id, entity),
                    );
                }
            }
        }
    }

    /// Heals the target each repairer holds its repair's rate a second, its share of the target's
    /// most life or its amount, the tick rate's share a tick, the remainder carried as regen
    /// carries it, as Zero Hour's dozer adds its share of the most health each frame and its drone
    /// its rate (04-capabilities/production.md, Repair is a builder's own;
    /// 04-capabilities/production.md, A repair's rate is a share or an amount): the server's, as a
    /// target's life is.
    pub(crate) fn heal(
        (rate, units, specs): (
            Res<'_, MatchRate>,
            Res<'_, EntityIndex>,
            Res<'_, ById<UnitType, RepairSpec>>,
        ),
        repairers: Query<'_, '_, (&Repairer, &UnitType), Without<Dead>>,
        mut lives: Query<'_, '_, &mut Life, Without<Dead>>,
        index: Res<'_, DueIndex<Repairer>>,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        due.clear();
        index.peek_due(Tick::ZERO, &mut due);
        let hz = rate.hz().get();
        for unit in &*due {
            let (repairer, &unit_type) = repairers
                .get(unit.entity)
                .expect("the index holds the living repairers of an order once `run` ran");
            let Some(order) = repairer.order().filter(|order| order.holds) else {
                continue;
            };
            let spec = specs
                .get(unit_type)
                .expect("a repairer's type has its repair");
            let target = units.get(order.target);
            let Some(mut life) = target.and_then(|target| lives.get_mut(target).ok()) else {
                continue;
            };
            let per_second = spec.rate.of(life.max());
            life.meter_mut().regen(per_second, hz);
        }
    }

    /// Notes each repairer of an idle search that stood idle since the last run, as its activity
    /// reads it, to search its type's time on, and each that does something to search no more
    /// (04-capabilities/production.md, An idle builder repairs).
    pub(crate) fn watch_idle(
        (tick, specs): (Res<'_, SimTick>, Res<'_, ById<UnitType, RepairSpec>>),
        mut watched: Watched<'_, '_>,
        mut index: ResMut<'_, DueIndex<RepairWait>>,
    ) {
        let now = tick.start();
        for (entity, &id, &unit_type, reads, repairer, mut wait) in &mut watched {
            let Some(idle) = specs.get(unit_type).and_then(|spec| spec.idle) else {
                continue;
            };
            let idles = Self::activity(reads, repairer) == Activity::Idle;
            match (idles, wait.get()) {
                (true, None) => {
                    let until = now.after(idle.wait);
                    wait.set(Some(until));
                    UnitDues::new(&mut index, id, entity).push(Some(until));
                }
                (false, Some(_)) => wait.set(None),
                (true, Some(_)) | (false, None) => {}
            }
        }
    }

    /// Searches for each idle repairer whose wait ended: the nearest unit of its own player that
    /// its repair takes within its search's range of it, between centers on the ground, the lower
    /// stable id at one distance, which it then repairs, as Zero Hour's `findObjectToRepair`; of
    /// none, it waits its time again. A repairer that does something searches no more until it
    /// stands idle again (04-capabilities/production.md, An idle builder repairs).
    pub(crate) fn search(
        (tick, repairing, near): (Res<'_, SimTick>, Repairing<'_, '_>, UnitsNear<'_>),
        mut searchers: Searchers<'_, '_>,
        (mut waits, mut repairs): (
            ResMut<'_, DueIndex<RepairWait>>,
            ResMut<'_, DueIndex<Repairer>>,
        ),
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        let now = tick.start();
        due.clear();
        waits.take_due(now, &mut due);
        for &DueUnit { id, entity } in &*due {
            let Ok((&at, owner, reads, mut repairer, mut wait)) = searchers.get_mut(entity) else {
                continue;
            };
            // A wait a change ended or moved leaves its entry, which comes to nothing, or to the
            // wait as it stands.
            match wait.get() {
                Some(until) if until <= now => {}
                Some(until) => {
                    UnitDues::new(&mut waits, id, entity).push(Some(until));
                    continue;
                }
                None => continue,
            }
            if Self::activity(reads, &repairer) != Activity::Idle {
                wait.set(None);
                continue;
            }
            let (Some(owner), Some(idle)) = (owner, Self::idle_of(&repairing, entity)) else {
                wait.set(None);
                continue;
            };
            let from = at.get();
            let range = idle.range.get();
            let mut nearest: Option<(u128, StableId)> = None;
            near.current().visit_near(from, range, |entry| {
                let other = entry.id;
                let Some(aim) = repairing.aim(entity, other) else {
                    return ControlFlow::Continue(());
                };
                let distance = from
                    .ground_offset(aim.placed.position)
                    .length_squared_bits();
                let candidate = (distance, other);
                let within = from.within_ground(aim.placed.position, range);
                let own = aim.owner == Some(*owner);
                if within && own && nearest.is_none_or(|best| candidate < best) {
                    nearest = Some(candidate);
                }
                ControlFlow::Continue(())
            });
            if let Some((_, target)) = nearest {
                wait.set(None);
                let order = RepairOrder {
                    target,
                    holds: false,
                };
                repairer.set(Some(order), &mut UnitDues::new(&mut repairs, id, entity));
            } else {
                let until = now.after(idle.wait);
                wait.set(Some(until));
                UnitDues::new(&mut waits, id, entity).push(Some(until));
            }
        }
    }

    /// The idle search of the repairer of `entity`.
    fn idle_of(repairing: &Repairing<'_, '_>, entity: Entity) -> Option<RepairIdle> {
        repairing.spec(entity)?.idle
    }

    /// What a repairer of `reads` and `repairer` does.
    fn activity(
        (progress, destination, at_work, gatherer, builder, docker): ActivityReadsItem<'_>,
        repairer: &Repairer,
    ) -> Activity {
        ActivityParts {
            progress,
            destination,
            at_work,
            gatherer,
            builder,
            repairer: Some(repairer),
            docker,
        }
        .activity()
    }
}
