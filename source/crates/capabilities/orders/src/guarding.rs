use core::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::{Added, With, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, AttackAim, AttackTarget, ProgressIndexes, Targets,
};
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_math::{Distance, Num, Vec3};
use campfire_navigation::Navigation;
use campfire_sim::{DueIndex, DueUnit, SimTick, StableId};
use campfire_units::{Dead, MapRegion, RegionBook, UnitsNear, Walk};
use campfire_values::{TagSet, Team, UnitTags, UnitType};
use campfire_vision::{ByVision, SeenTargets, Sight};

use crate::acquire::Acquire;
use crate::guard::{Guard, GuardPhase, GuardPost, GuardSpan, GuardTargets};
use crate::guard_book::GuardBook;

/// The guards of the units that keep one (04-capabilities/control.md, A guard is a standing order
/// at a point).
#[derive(Debug)]
pub struct Guarding;

/// A unit a guard's scan may take: how far its center lies from the post on the ground plane,
/// squared, in bits, and its stable id, which orders two at one distance.
type Candidate = (u128, StableId);

impl Guarding {
    /// Runs each guard due this tick (04-capabilities/control.md, The guard's scan replaces the
    /// idle scan). One that watches, with no target and nothing under way, takes as its attack
    /// target the nearest unit to its post on the ground plane, within its inner range, that its
    /// team sees, that a filter of its type's scan selects, of the air targets alone for a guard of
    /// them, and that a weapon of it selects, reached or not, the lower stable id at one distance,
    /// and chases it; else it scans again a period later, the return's while it walks, but a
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
            SeenTargets<'_, '_, ByVision>,
            UnitsNear<'_>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (&Team, &UnitType, &mut Guard),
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
                (&team, &unit_type, mut guard),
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
                        };
                        look.nearest(&actions, &targets, &seen, &near)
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
}

impl Look<'_> {
    /// The nearest unit to the post that the guard takes, the lower stable id at one distance.
    fn nearest(
        self,
        actions: &ActionBook,
        targets: &Targets<'_, '_>,
        seen: &SeenTargets<'_, '_, ByVision>,
        near: &UnitsNear<'_>,
    ) -> Option<StableId> {
        let air = Navigation::AIR_TARGET.tag();
        let reach = (self.within).map_or_else(|| self.inner.get(), MapRegion::radius);
        let mut nearest: Option<Candidate> = None;
        near.current().visit_near(self.post.at, reach, |entry| {
            let other = entry.id;
            if other == self.id {
                return ControlFlow::Continue(());
            }
            let Some(unit) = targets.enemy(self.team, other) else {
                return ControlFlow::Continue(());
            };
            let relation = targets.relation(self.team, unit.team);
            let flying = unit.tags.contains(air);
            let inside = match self.within {
                Some(region) => region.contains(unit.position),
                None => self.post.at.within_ground(unit.position, reach),
            };
            if !self.scan.targets.selects(relation, unit.tags)
                || (self.post.targets == GuardTargets::Air && !flying)
                || !inside
            {
                return ControlFlow::Continue(());
            }
            let distance = Vec3::ground_offset(self.post.at, unit.position).length_squared_bits();
            let candidate = (distance, other);
            if nearest.is_some_and(|best| candidate >= best) || !seen.sees(self.team, other) {
                return ControlFlow::Continue(());
            }
            let selects = self
                .slots
                .weapons_in(actions, self.holder, Some((relation, unit.tags)))
                .next()
                .is_some();
            if selects {
                nearest = Some(candidate);
            }
            ControlFlow::Continue(())
        });
        nearest.map(|(_, target)| target)
    }
}
