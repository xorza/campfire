use core::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::query::{Added, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, AttackAim, AttackTarget, ProgressIndexes, Targets,
};
use campfire_declarations::{ById, ServerForm};
use campfire_math::{Num, Vec3};
use campfire_sim::{DueIndex, DueUnit, Position, SimTick, StableId};
use campfire_units::{Dead, MapRegion, RegionBook, UnitsNear};
use campfire_values::{TagSet, Team, UnitTags, UnitType};
use campfire_vision::SeenTargets;

use crate::acquire::Acquire;
use crate::hunt::Hunt;
use crate::hunt_book::HuntBook;
use crate::priority_book::PriorityBook;
use crate::priority_sets::PrioritySets;
use crate::ranking::{RankedTypes, RankedUnit, Ranking, TargetRank};
use crate::target_priorities::TargetPriorities;

/// The hunts of the units that keep one (04-capabilities/control.md, A hunt seeks the nearest
/// enemy anywhere).
#[derive(Debug)]
pub struct Hunting;

impl Hunting {
    /// Runs each hunt due this tick: a hunter with no action under way but its attack takes as its
    /// attack target the unit anywhere on the map that a filter of its type's scan selects and a
    /// weapon of it selects, seen or not but a hidden one its team does not see, the best as its
    /// set of priorities ranks them by their distance to it on the ground plane, the nearest for a
    /// unit of none, the lower stable id at one distance, or none when none is, so it turns to a
    /// better victim and leaves one that hid, as Zero Hour's `AIHuntState` sets its goal to
    /// `findClosestEnemy` of no range and no line of sight each scan (04-capabilities/control.md, A
    /// unit may rank its targets by a set of priorities); then it seeks again the
    /// mode's period later. A hunt of a region takes only what stands within it, and ends at a seek
    /// that finds none, as `AIAttackAreaState` does. A unit that died since the last run drops its hunt.
    pub(super) fn seek(
        (tick, (book, regions), actions, scans): (
            Res<'_, SimTick>,
            (Res<'_, HuntBook>, Res<'_, RegionBook>),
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
                (&Position, &Team, &UnitType, &mut Hunt),
                (&ActionSlots, &mut ActionProgress),
                (Option<&UnitTags>, Option<&TargetPriorities>),
            ),
            Without<Dead>,
        >,
        tags: Query<'_, '_, &'static UnitTags, Without<Dead>>,
        mut dead: Query<'_, '_, &mut Hunt, Added<Dead>>,
        (mut index, mut taken, mut indexes): (
            ResMut<'_, DueIndex<Hunt>>,
            Local<'_, Vec<DueUnit>>,
            ProgressIndexes<'_>,
        ),
    ) {
        for mut hunt in &mut dead {
            hunt.set_if_neq(Hunt::NONE);
        }
        let Some(period) = book.0 else {
            return;
        };
        let now = tick.start();
        let world = Hunted {
            actions: &actions,
            targets: &targets,
            seen: &seen,
            near: &near,
            tags: &tags,
            types: &types,
        };
        taken.clear();
        index.take_due(now, &mut taken);
        for &DueUnit { id, entity } in &*taken {
            let Ok((
                (position, &team, &unit_type, mut hunt),
                (slots, mut progress),
                (holder, held),
            )) = units.get_mut(entity)
            else {
                continue;
            };
            let Some(seeking) = hunt.seeking() else {
                continue;
            };
            let busy = progress.attack_target().is_none() && progress.in_progress().is_some();
            let next = now.after(period);
            hunt.set_if_neq(Hunt::at(next, seeking.region));
            index.push(next, id, entity);
            if busy {
                continue;
            }
            let within = (seeking.region)
                .map(|region| regions.get(region).expect("an order's region is the map's"));
            let found = scans.get(unit_type).and_then(|scan| {
                let seek = Seek {
                    id,
                    team,
                    at: position.get(),
                    within,
                    scan,
                    slots,
                    holder: holder.map_or(TagSet::NONE, |tags| tags.tags),
                    ranking: Ranking::of(held, &sets, &priorities),
                };
                world.best(seek)
            });
            if found.is_none() && within.is_some() {
                hunt.set_if_neq(Hunt::NONE);
            }
            let aim = found.map(AttackAim::Enemy);
            if progress.attack_target() != aim {
                progress
                    .set_attack_target(aim.map(AttackTarget::ordered), &mut indexes.of(id, entity));
            }
        }
    }
}

/// A hunter's look over the map for a target.
#[derive(Debug, Clone, Copy)]
struct Seek<'a> {
    id: StableId,
    team: Team,
    at: Vec3,
    /// The region it keeps to, none for the whole map.
    within: Option<&'a MapRegion>,
    scan: &'a Acquire,
    slots: &'a ActionSlots,
    holder: TagSet,
    ranking: Ranking<'a>,
}

/// What a hunter looks over: the units, where they stand, which its team sees, which hide, and
/// their types.
#[derive(Debug, Clone, Copy)]
struct Hunted<'a, 'w, 's> {
    actions: &'a ActionBook,
    targets: &'a Targets<'w, 's>,
    seen: &'a SeenTargets<'w, 's, ServerForm>,
    near: &'a UnitsNear<'w>,
    tags: &'a Query<'w, 's, &'static UnitTags, Without<Dead>>,
    types: &'a RankedTypes<'w, 's>,
}

impl Hunted<'_, '_, '_> {
    /// The unit the hunter of `seek` takes, the best as its ranking ranks them by their distance to
    /// it on the ground plane, the lower stable id at one distance.
    fn best(self, seek: Seek<'_>) -> Option<StableId> {
        let Self {
            actions,
            targets,
            seen,
            near,
            tags,
            types,
        } = self;
        let mut best: Option<TargetRank> = None;
        let (from, reach) = (seek.within).map_or((seek.at, Num::MAX), |region| {
            (region.center(), region.radius())
        });
        near.current().visit_near(from, reach, |entry| {
            let other = entry.id;
            if other == seek.id {
                return ControlFlow::Continue(());
            }
            let Some(unit) = targets.enemy(seek.team, other) else {
                return ControlFlow::Continue(());
            };
            let relation = targets.relation(seek.team, unit.team);
            let within = (seek.within).is_none_or(|region| region.contains(unit.position));
            if !within || !seek.scan.targets.selects(relation, unit.tags) {
                return ControlFlow::Continue(());
            }
            let ranked = RankedUnit {
                id: other,
                entity: entry.key,
                distance: Vec3::ground_offset(seek.at, unit.position).length_squared_bits(),
            };
            let Some(candidate) = seek.ranking.rank(ranked, types) else {
                return ControlFlow::Continue(());
            };
            if best.is_some_and(|best| candidate >= best) {
                return ControlFlow::Continue(());
            }
            let hidden = (tags.get(entry.key)).is_ok_and(|tags| tags.properties.is_hidden());
            if hidden && !seen.sees(seek.team, other) {
                return ControlFlow::Continue(());
            }
            let selects = seek
                .slots
                .weapons_in(actions, seek.holder, Some((relation, unit.tags)))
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
