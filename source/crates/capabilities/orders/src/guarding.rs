use core::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::{Added, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, AttackAim, AttackTarget, ProgressIndexes, Targets,
};
use campfire_common::Tick;
use campfire_declarations::{ById, ServerForm};
use campfire_math::{Distance, Num, Vec3};
use campfire_navigation::Navigation;
use campfire_sim::{DueIndex, DueUnit, SimTick, StableId};
use campfire_units::{Dead, MapRegion, RegionBook, UnitsNear, Walk};
use campfire_values::{TagSet, Team, UnitTags, UnitType};
use campfire_vision::{SeenTargets, Sight};

use crate::acquire::Acquire;
use crate::guard::{Guard, GuardPhase, GuardPost, GuardSpan, GuardTargets};
use crate::guard_book::GuardBook;
use crate::priority_book::PriorityBook;
use crate::priority_sets::PrioritySets;
use crate::ranking::{RankedTypes, RankedUnit, Ranking, TargetRank};
use crate::target_priorities::TargetPriorities;

/// The guards of the units that keep one (04-capabilities/control.md, A guard is a standing order
/// at a point).
#[derive(Debug)]
pub struct Guarding;

impl Guarding {
    /// Runs each guard due this tick (04-capabilities/control.md, The guard's scan replaces the
    /// idle scan). One that watches, with no target and nothing under way, takes as its attack
    /// target the unit within its inner range that its team sees, that a filter of its type's scan
    /// selects, of the air targets alone for a guard of them, and that a weapon of it selects,
    /// reached or not, the best as its set of priorities ranks them by their distance to its post
    /// on the ground plane, the nearest for a unit of none, the lower stable id at one distance
    /// (04-capabilities/control.md, A unit may rank its targets by a set of priorities), and chases
    /// it; else it scans again a period later, the return's while it walks, but a
    /// sweep's unit that stands with nothing under way drops its guard. One that chases puts its
    /// end off by the chase's time while its target lies within the inner range, and drops it
    /// once it lies past the outer one, its time ends or it is gone, then walks back to its post
    /// and scans again a return's period later. A guard runs by the mode's `[guard]` and its
    /// unit's sight, a sweep by its own (04-capabilities/control.md, A guard may sweep an area),
    /// and one of a region takes what lies within it and holds a target as far from its middle as
    /// the region reaches, or its outer range when it is farther, as `AIGuardOuterState` does. A
    /// unit that died since the last run drops its guard, and the index forgets each unit that
    /// keeps none.
    pub(super) fn watch(
        (tick, (book, regions), actions, scans): (
            Res<'_, SimTick>,
            (Res<'_, GuardBook>, Res<'_, RegionBook>),
            Res<'_, ActionBook>,
            Res<'_, ById<UnitType, Acquire>>,
        ),
        (targets, seen, near): (
            Targets<'_, '_>,
            SeenTargets<'_, '_, ServerForm>,
            UnitsNear<'_>,
        ),
        (sets, priorities, types): (
            Res<'_, PrioritySets>,
            Res<'_, PriorityBook>,
            RankedTypes<'_, '_>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                ((&Team, &UnitType, &mut Guard), Option<&TargetPriorities>),
                (&ActionSlots, &mut ActionProgress, Walk),
                (Option<&Sight>, Option<&UnitTags>),
            ),
            Without<Dead>,
        >,
        mut dead: Query<'_, '_, &mut Guard, (Added<Dead>, With<Guard>)>,
        (mut index, mut taken, mut indexes): (
            ResMut<'_, DueIndex<Guard>>,
            Local<'_, Vec<DueUnit>>,
            ProgressIndexes<'_>,
        ),
    ) {
        for mut guard in &mut dead {
            guard.set_if_neq(Guard::NONE);
        }
        let now = tick.start();
        taken.clear();
        index.take_due(now, &mut taken);
        for &DueUnit { id, entity } in &*taken {
            let Ok((
                ((&team, &unit_type, mut guard), held),
                (slots, mut progress, mut walk),
                (sight, tags),
            )) = units.get_mut(entity)
            else {
                continue;
            };
            let Some(post) = guard.post() else {
                continue;
            };
            let mut run = match (post.span, book.0) {
                (GuardSpan::Sweep(sweep), _) => sweep.run(),
                (_, Some(rule)) => rule.run(sight.map_or(Num::ZERO, |sight| sight.range())),
                (_, None) => unreachable!("a mode of no guard keeps no guard but a sweep"),
            };
            let within = match post.span {
                GuardSpan::Region(region) => {
                    Some(regions.get(region).expect("an order's region is the map's"))
                }
                GuardSpan::Ranges | GuardSpan::Sweep(_) => None,
            };
            if let Some(region) = within {
                let reach = Distance::new(region.radius()).expect("a radius is at least 0");
                run.outer = run.outer.max(reach);
            }
            let phase = match post.phase {
                GuardPhase::Chasing { until } => {
                    let target = progress
                        .attack_target()
                        .and_then(|aim| targets.aimed(team, aim));
                    let until = match target {
                        Some(target) if post.at.within_ground(target.position, run.inner.get()) => {
                            now.after(run.chase)
                        }
                        _ => until,
                    };
                    let holds = target.is_some_and(|target| {
                        now < until && post.at.within_ground(target.position, run.outer.get())
                    });
                    if holds {
                        GuardPhase::Chasing { until }
                    } else {
                        progress.set_attack_target(None, &mut indexes.of(id, entity));
                        walk.to(Some(post.at));
                        GuardPhase::Watching {
                            next_scan: now.after(run.return_scan),
                        }
                    }
                }
                GuardPhase::Watching { .. } => {
                    let busy =
                        progress.attack_target().is_some() || progress.in_progress().is_some();
                    let holder = tags.map_or(TagSet::NONE, |tags| tags.tags);
                    let found = scans.get(unit_type).filter(|_| !busy).and_then(|scan| {
                        let look = Look {
                            id,
                            team,
                            post,
                            inner: run.inner,
                            within,
                            scan,
                            slots,
                            holder,
                            ranking: Ranking::of(held, &sets, &priorities),
                        };
                        let watched = Watched {
                            actions: &actions,
                            targets: &targets,
                            seen: &seen,
                            near: &near,
                            types: &types,
                        };
                        watched.best(look)
                    });
                    if let Some(target) = found {
                        let aim = AttackAim::Enemy(target);
                        progress.set_attack_target(
                            Some(AttackTarget::ordered(aim)),
                            &mut indexes.of(id, entity),
                        );
                        GuardPhase::Chasing {
                            until: now.after(run.chase),
                        }
                    } else {
                        let period = match walk.goal() {
                            Some(_) => run.return_scan,
                            None if matches!(post.span, GuardSpan::Sweep(_)) && !busy => {
                                guard.set_if_neq(Guard::NONE);
                                continue;
                            }
                            None => run.scan,
                        };
                        GuardPhase::Watching {
                            next_scan: now.after(period),
                        }
                    }
                }
            };
            if phase != post.phase {
                guard.set_phase(phase);
            }
            let due = match phase {
                GuardPhase::Watching { next_scan } => next_scan,
                GuardPhase::Chasing { .. } => Tick::ZERO,
            };
            index.push(due, id, entity);
        }
    }
}

/// A guard's look round its post for a target.
#[derive(Debug, Clone, Copy)]
struct Look<'a> {
    id: StableId,
    team: Team,
    post: GuardPost,
    inner: Distance,
    /// The region it guards, in place of the inner range.
    within: Option<&'a MapRegion>,
    scan: &'a Acquire,
    slots: &'a ActionSlots,
    holder: TagSet,
    ranking: Ranking<'a>,
}

/// What a guard looks over: the units, where they stand, which its team sees, and their types.
#[derive(Debug, Clone, Copy)]
struct Watched<'a, 'w, 's> {
    actions: &'a ActionBook,
    targets: &'a Targets<'w, 's>,
    seen: &'a SeenTargets<'w, 's, ServerForm>,
    near: &'a UnitsNear<'w>,
    types: &'a RankedTypes<'w, 's>,
}

impl Watched<'_, '_, '_> {
    /// The unit the guard of `look` takes, the best as its ranking ranks them by their distance to
    /// the post on the ground plane, the lower stable id at one distance.
    fn best(self, look: Look<'_>) -> Option<StableId> {
        let Self {
            actions,
            targets,
            seen,
            near,
            types,
        } = self;
        let air = Navigation::AIR_TARGET.tag();
        let reach = (look.within).map_or_else(|| look.inner.get(), MapRegion::radius);
        let mut best: Option<TargetRank> = None;
        near.current().visit_near(look.post.at, reach, |entry| {
            let other = entry.id;
            if other == look.id {
                return ControlFlow::Continue(());
            }
            let Some(unit) = targets.enemy(look.team, other) else {
                return ControlFlow::Continue(());
            };
            let relation = targets.relation(look.team, unit.team);
            let flying = unit.tags.contains(air);
            let inside = match look.within {
                Some(region) => region.contains(unit.position),
                None => look.post.at.within_ground(unit.position, reach),
            };
            if !look.scan.targets.selects(relation, unit.tags)
                || (look.post.targets == GuardTargets::Air && !flying)
                || !inside
            {
                return ControlFlow::Continue(());
            }
            let ranked = RankedUnit {
                id: other,
                entity: entry.key,
                distance: Vec3::ground_offset(look.post.at, unit.position).length_squared_bits(),
            };
            let Some(candidate) = look.ranking.rank(ranked, types) else {
                return ControlFlow::Continue(());
            };
            if best.is_some_and(|best| candidate >= best) || !seen.sees(look.team, other) {
                return ControlFlow::Continue(());
            }
            let selects = look
                .slots
                .weapons_in(actions, look.holder, Some((relation, unit.tags)))
                .next()
                .is_some();
            if selects {
                best = Some(candidate);
            }
            ControlFlow::Continue(())
        });
        best.map(|best| best.id)
    }
}
