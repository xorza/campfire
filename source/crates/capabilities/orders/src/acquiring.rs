use core::ops::ControlFlow;

use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Commands, Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionKind, ActionProgress, ActionRange, ActionSlots, AttackTarget,
    ProgressIndexes, RangeBonus, RangeFit, Stretch, Targets, TurretMount,
};
use campfire_declarations::{ById, ServerForm};
use campfire_math::Num;
use campfire_sim::{DueIndex, DueUnit, Position, SimTick};
use campfire_stats::UnitStats;
use campfire_units::{Acting, AtWork, Body, Dead, Owner, UnitsNear, Walk};
use campfire_values::{ActionId, TagSet, Team, UnitTags, UnitType};
use campfire_vision::SeenTargets;

use crate::acquire::{Acquire, NextScan};
use crate::attack_move::AttackMove;
use crate::guard::Guard;
use crate::priority_book::PriorityBook;
use crate::priority_sets::PrioritySets;
use crate::ranking::{RankedTypes, RankedUnit, Ranking, TargetRank};
use crate::stance_book::StanceBook;
use crate::target_priorities::TargetPriorities;
use crate::unit_stance::UnitStance;
use crate::wander_about::WanderAbout;

/// The idle scans of the units of types that declare one (04-capabilities/control.md, An idle
/// unit scans for a target, as its type declares).
#[derive(Debug)]
pub struct Acquiring;

impl Acquiring {
    /// Whether a unit has nothing under way, no attack target, no guard's post, whose scan takes
    /// the place of the idle scan, and no ordered work: idle, once it also walks nowhere.
    pub(crate) fn unbusy(
        progress: Option<&ActionProgress>,
        guard: Option<&Guard>,
        at_work: Option<&AtWork>,
    ) -> bool {
        let acts = progress.is_some_and(|progress| {
            progress.in_progress().is_some() || progress.attack_target().is_some()
        });
        let guards = guard.is_some_and(|guard| guard.post().is_some());
        let works = at_work.is_some_and(|at_work| at_work.ordered());
        !acts && !guards && !works
    }

    /// Scans for each unit due this tick that stands idle, with no destination, nothing under way,
    /// no attack target and no work, its tags passing its type's requirement and its stance
    /// letting it scan, or that attack-moves with nothing under way and no attack target, its
    /// stance letting it attack: it takes
    /// as its attack target, from its scan, the unit its team sees that a filter of its type's
    /// targets selects and that a weapon of it that selects it reaches, the best as its set of
    /// priorities ranks them by their distance center to center, the nearest for a unit of none,
    /// the lower stable id at one distance, and one that attack-moves stops its walk to attack it;
    /// one of a turret that walks with nothing under way and no target takes it as its turret
    /// target, as Zero Hour's turret takes its unit's mood target
    /// (`TurretAI::friend_checkForIdleMoodTarget`), and walks on; then it is due a period later,
    /// idle or not (04-capabilities/control.md, The scan is the server's;
    /// 04-capabilities/control.md, An army attack-moves; 04-capabilities/control.md, The scan
    /// reaches by any weapon; 04-capabilities/control.md, A unit at work does not scan;
    /// 04-capabilities/combat.md, A turret has its own target; 04-capabilities/control.md, A unit may
    /// rank its targets by a set of priorities; 04-capabilities/control.md, A unit may hold a
    /// stance).
    pub(super) fn scan(
        (tick, actions, book, mounts, bonuses): (
            Res<'_, SimTick>,
            Res<'_, ActionBook>,
            Res<'_, ById<UnitType, Acquire>>,
            Option<Res<'_, ById<UnitType, TurretMount>>>,
            Option<Res<'_, ById<ActionId, RangeBonus>>>,
        ),
        (targets, seen, near): (
            Targets<'_, '_>,
            SeenTargets<'_, '_, ServerForm>,
            UnitsNear<'_>,
        ),
        (sets, priorities, types, stances): (
            Res<'_, PrioritySets>,
            Res<'_, PriorityBook>,
            RankedTypes<'_, '_>,
            Res<'_, StanceBook>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (
                    (&Position, &Team, &UnitType, &NextScan),
                    Option<&TargetPriorities>,
                ),
                (&ActionSlots, &mut ActionProgress),
                (Option<Walk>, Option<&mut AttackMove>, Option<&Guard>),
                (Option<&AtWork>, Has<WanderAbout>),
                (Option<&Body>, Option<&UnitTags>, Option<&UnitStats>),
                (Option<&UnitStance>, Option<&Owner>),
            ),
            (Without<Dead>, Acting),
        >,
        (mut index, mut taken, mut indexes): (
            ResMut<'_, DueIndex<NextScan>>,
            Local<'_, Vec<DueUnit>>,
            ProgressIndexes<'_>,
        ),
        mut commands: Commands<'_, '_>,
    ) {
        let now = tick.start();
        taken.clear();
        index.take_due(now, &mut taken);
        for &DueUnit { id, entity } in &*taken {
            let Ok((
                ((&position, &team, &unit_type, &next), held),
                (slots, mut progress),
                (walk, attack_move, guard),
                (at_work, wanders),
                (body, tags, stats),
                (stance, owner),
            )) = units.get_mut(entity)
            else {
                continue;
            };
            let Some(acquire) = book.get(unit_type) else {
                continue;
            };
            let due = next.due_at(id, acquire.period, now);
            if due > now {
                commands.entity(entity).insert(NextScan::new(due));
                continue;
            }
            commands
                .entity(entity)
                .insert(NextScan::new(now.after(acquire.period)));
            let moves = attack_move
                .as_ref()
                .is_some_and(|attack_move| attack_move.goal().is_some());
            let walks = walk.as_ref().is_some_and(|walk| walk.goal().is_some());
            // An ordered wanderer that stands between two walks is at its order, as the
            // original's state of it looks for no target.
            let idle =
                !wanders && Self::unbusy(Some(&*progress), guard, at_work) && (moves || !walks);
            let mounted = mounts
                .as_ref()
                .is_some_and(|mounts| mounts.get(unit_type).is_some());
            let turret = mounted
                && walks
                && !moves
                && progress.in_progress().is_none()
                && progress.aimed_at().is_none();
            if !idle && !turret {
                continue;
            }
            let holder = tags.map_or(TagSet::NONE, |tags| tags.tags);
            // An attack-move scans whatever its unit's tags and its stance's idle scan, as Zero
            // Hour's `AIAttackMoveToState` takes a target with no veto of a stealthed unit and with
            // a passive unit's mood (`MM_Action_AttackMove`); a unit that attacks nothing scans
            // for nothing, as a sleeping unit's mood ignores every range.
            let stance = stances.of_unit(stance, owner);
            let scans = acquire.requires.selects_tags(holder) && stance.scan;
            if !stance.attacks || !moves && !scans {
                continue;
            }
            let from = Body::volume(body, position.get(), targets.ground());
            let stretch = Stretch {
                bonuses: bonuses.as_deref(),
                stats: stats.map_or(&[][..], UnitStats::values),
            };
            let Some(reach) = Self::reach(slots, &actions, holder, stretch) else {
                continue;
            };
            let metric = targets.metric();
            let ranking = Ranking::of(held, &sets, &priorities);
            let mut best: Option<TargetRank> = None;
            let bound = reach
                .checked_add(from.base().shape.bound())
                .unwrap_or(Num::MAX);
            near.current().visit_near(position.get(), bound, |entry| {
                let other = entry.id;
                if other == id {
                    return ControlFlow::Continue(());
                }
                let Some(unit) = targets.enemy(team, other) else {
                    return ControlFlow::Continue(());
                };
                // The tests go in order of their cost, the weapons' reach last, each only for a
                // unit ranked above the best so far, which gives the best all of them pass.
                let relation = targets.relation(team, unit.team);
                if !acquire.targets.selects(relation, unit.tags) {
                    return ControlFlow::Continue(());
                }
                let distance = metric
                    .offset(position.get(), unit.position)
                    .length_squared_bits();
                let ranked = RankedUnit {
                    id: other,
                    entity: entry.key,
                    distance,
                };
                let Some(candidate) = ranking.rank(ranked, &types) else {
                    return ControlFlow::Continue(());
                };
                if best.is_some_and(|best| candidate >= best) || !seen.sees(team, other) {
                    return ControlFlow::Continue(());
                }
                let mut weapons = slots.weapons_in(&actions, holder, Some((relation, unit.tags)));
                let Some(to) = targets.volume_of(other) else {
                    return ControlFlow::Continue(());
                };
                let reached = weapons.any(|slot| {
                    let values = stretch
                        .values_in(slots, &actions, slot)
                        .expect("a weapon's slot is learned");
                    targets.reach(from, &values, to) == RangeFit::Within
                });
                if reached {
                    best = Some(candidate);
                }
                ControlFlow::Continue(())
            });
            let target = best.map(|best| best.id);
            if let Some(target) = target.filter(|_| turret) {
                progress.set_turret_target(Some(target), &mut indexes.of(id, entity));
            } else if let Some(target) = target {
                let target = Some(AttackTarget::scanned(target));
                progress.set_attack_target(target, &mut indexes.of(id, entity));
                if let (Some(mut walk), Some(mut attack_move)) = (walk, attack_move)
                    && walks
                    && moves
                {
                    walk.to(None);
                    attack_move.stop();
                }
            }
        }
    }

    /// The widest range of the learned weapons of `slots`, of `actions`, whose `when` the unit's
    /// tags, `holder`, pass, each stretched by its bonus as `stretch` gives it: how far a scan
    /// looks past the unit's edge, every distance for a weapon of the whole map; none for a unit
    /// with no such weapon.
    fn reach(
        slots: &ActionSlots,
        actions: &ActionBook,
        holder: TagSet,
        stretch: Stretch<'_>,
    ) -> Option<Num> {
        let weapons = slots.indexed().filter(|&(at, slot)| {
            let usable = slot.action.and_then(|action| actions.get(action));
            slots.kind_in(actions, at) == Some(ActionKind::Attack)
                && usable.is_some_and(|action| action.usable_by(holder))
        });
        let ranges =
            weapons.filter_map(|(_, slot)| match stretch.values_of(slot, actions)?.range {
                ActionRange::Meters(range) => Some(range.get()),
                ActionRange::Global => Some(Num::MAX),
            });
        ranges.max()
    }
}
