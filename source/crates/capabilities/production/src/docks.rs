use std::num::NonZeroI64;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Added, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_common::Tick;
use campfire_geometry::Placed;
use campfire_math::{Num, Rounding};
use campfire_sim::{DueIndex, DueUnit, MatchRate, Position, StableId, UnitDues};
use campfire_units::{Body, Dead, Life, MapBook, Walk};

use crate::docker::{DockOrder, Docker};
use crate::docking::Docking;

/// The systems of the docks that mend: each docker's walk to its dock, its wait beside it and
/// its dock there, and its heal (04-capabilities/production.md, A dock mends one unit at a time).
#[derive(Debug)]
pub(crate) struct Docks;

/// A dock its docker holds this tick: the dock, and the docker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DockHold {
    dock: StableId,
    docker: StableId,
}

/// The living dockers, with where they stand, their bodies, their life, their orders and their
/// walks.
type Walkers<'w, 's> = Query<
    'w,
    's,
    (
        &'static Position,
        Option<&'static Body>,
        &'static Life,
        &'static mut Docker,
        Option<Walk>,
    ),
    Without<Dead>,
>;

impl Docks {
    /// Ends the dock order of each docker that died since the last run: a dead unit takes no
    /// order.
    pub(crate) fn forget_dead(
        mut dockers: Query<'_, '_, (Entity, &StableId, &mut Docker), Added<Dead>>,
        mut index: ResMut<'_, DueIndex<Docker>>,
    ) {
        for (entity, &id, mut docker) in &mut dockers {
            if docker.order().is_some() {
                docker.set(None, &mut UnitDues::new(&mut index, id, entity));
            }
        }
    }

    /// Runs each docker's order, in Act, by stable id: one whose dock no more takes it, as it
    /// came whole, died, or the dock died or sold, stands and ends it, as Zero Hour's docker
    /// leaves whole; one whose dock another holds walks to the dock's body, out of its reach, and
    /// waits within it; one whose dock is free walks to the dock's point, or its body for none,
    /// out of its reach of it, and within it stands and holds the dock, docked at the life a second that heals the life it misses then over the dock's time, as
    /// `RepairDockUpdate::action` takes the rate of its docker as it first acts. A walk short of
    /// where it goes ends the order. The holds of the tick before stand as the run starts, so the
    /// docker that came first keeps its dock, and of two that come in one tick the lower stable
    /// id takes it. A docker whose order ended, or that died, leaves the index, which then holds
    /// only the dockers of an order, for `heal`.
    pub(crate) fn run(
        (docking, map): (Docking<'_, '_>, Res<'_, MapBook>),
        mut dockers: Walkers<'_, '_>,
        mut index: ResMut<'_, DueIndex<Docker>>,
        (mut due, mut held): (Local<'_, Vec<DueUnit>>, Local<'_, Vec<DockHold>>),
    ) {
        due.clear();
        index.peek_due(Tick::ZERO, &mut due);
        // A docker whose order ended, or that died or went, leaves the index.
        due.retain(|unit| {
            let ordered =
                (dockers.get(unit.entity)).is_ok_and(|(.., docker, _)| docker.order().is_some());
            if !ordered {
                index.forget(unit.entity);
            }
            ordered
        });
        held.clear();
        held.extend(due.iter().filter_map(|unit| {
            let (.., docker, _) = dockers.get(unit.entity).ok()?;
            let order = docker.order().filter(|order| order.docked.is_some())?;
            Some(DockHold {
                dock: order.dock,
                docker: unit.id,
            })
        }));
        for &DueUnit { id, entity } in &*due {
            let (&from, body, &life, mut docker, mut walk) =
                dockers.get_mut(entity).expect("a docker read this tick");
            let order = docker.order().expect("a docker of an order");
            let dues = &mut UnitDues::new(&mut index, id, entity);
            let Some(aim) = docking.aim(entity, order.dock) else {
                held.retain(|hold| hold.docker != id);
                if let Some(walk) = &mut walk {
                    walk.to(None);
                }
                docker.set(None, dues);
                continue;
            };
            let at = Placed::new(from.get(), Body::shape_of(body));
            let holder = held.iter().find(|hold| hold.dock == order.dock);
            let free = holder.is_none_or(|hold| hold.docker == id);
            let to = if free { aim.place } else { aim.body };
            if !map.metric().reaches(at, aim.spec.reach, to) {
                held.retain(|hold| hold.docker != id);
                let point = to.shape.nearest_point(to.position, from.get());
                match &mut walk {
                    Some(walk) if !walk.gives_up(point) => {
                        walk.to(Some(point));
                        if order.docked.is_some() {
                            docker.set(
                                Some(DockOrder {
                                    docked: None,
                                    ..order
                                }),
                                dues,
                            );
                        }
                    }
                    _ => docker.set(None, dues),
                }
                continue;
            }
            if let Some(walk) = &mut walk {
                walk.to(None);
            }
            if free && order.docked.is_none() {
                held.push(DockHold {
                    dock: order.dock,
                    docker: id,
                });
                let missing = life.max() - life.current();
                // Rounded up, so the dock's time heals the whole of it, as the remainder of the
                // heal carries.
                let rate = missing.checked_mul_div_int(
                    1000,
                    NonZeroI64::from(aim.spec.ms).get(),
                    Rounding::Ceiling,
                );
                let docked = Some(rate.unwrap_or(Num::MAX));
                docker.set(Some(DockOrder { docked, ..order }), dues);
            }
        }
    }

    /// Heals each docked unit its order's life a second, the tick rate's share a tick, the
    /// remainder carried as regen carries it, as `RepairDockUpdate::action` adds its rate each
    /// frame (04-capabilities/production.md, A dock mends one unit at a time): the server's, as a
    /// unit's life is.
    pub(crate) fn heal(
        rate: Res<'_, MatchRate>,
        mut dockers: Query<'_, '_, (&Docker, &mut Life), Without<Dead>>,
        index: Res<'_, DueIndex<Docker>>,
        mut due: Local<'_, Vec<DueUnit>>,
    ) {
        due.clear();
        index.peek_due(Tick::ZERO, &mut due);
        let hz = rate.hz().get();
        for unit in &*due {
            let (docker, mut life) = dockers
                .get_mut(unit.entity)
                .expect("the index holds the living dockers of an order once `run` ran");
            if let Some(per_second) = docker.order().and_then(|order| order.docked) {
                life.meter_mut().regen(per_second, hz);
            }
        }
    }
}
