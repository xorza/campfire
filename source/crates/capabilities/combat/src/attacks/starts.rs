use std::cell::LazyCell;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, QueryEntityError, Without};
use bevy_ecs::system::{Local, Query, Res, ResMut};
use campfire_actions::{
    ActionBook, ActionCheck, ActionProgress, ActionSlots, ActionTarget, Caster, CheckRank,
    InProgress, ProgressIndexes, Purse, RangeBonus, RangeFit, SlotAim, SlotTimes, StartFrom,
    Stretch, Targets,
};
use campfire_declarations::ById;
use campfire_players::{PlayerResources, PlayerRows};
use campfire_sim::{DueIndex, DueUnit, Position, SimTick, StableId};
use campfire_stats::{PoolBook, UnitPoolsReadOnly, UnitStats};
use campfire_units::{
    Acting, Body, Dead, Destination, FaceGoals, Facing, ForcedMove, OnWings, Owner, StatusTags,
    TurnPivot, UnitSight,
};
use campfire_values::{ActionId, Block, Motion, Team, UnitTags, UnitType};

use crate::attack_data::PreAttackEach;
use crate::clip_shots::ClipShots;
use crate::deploy::Deploy;
use crate::deployment::Deployment;
use crate::turret::Turret;
use crate::turret::turret_aim::TurretAim;
use crate::weapon::Weapon;

/// The start of each attack on the unit its attacker aims at, in Act.
#[derive(Debug)]
pub(crate) struct Starts;

impl Starts {
    /// Starts the attack of each unit the index of the attack targets holds on the unit its attacks
    /// aim at, its attack target or its turret target, in Act, when it has nothing under way, and
    /// forgets each gone or with no target: with the weapon combat chose against the target, once
    /// that weapon passes its checks, the target is within its reach, and, for a weapon of its
    /// turret's slot kind, the turret lies within its tolerance of the target's bearing and pitch
    /// (04-capabilities/combat.md, A unit type may have a turret; 04-capabilities/combat.md, A
    /// turret may pitch), and the weapon's pre-attack, if it has one, is done
    /// (04-capabilities/combat.md, A pre-attack). A unit that deploys starts none until it stands
    /// deployed, and unpacks once its weapon reaches the target and it walks nowhere
    /// (04-capabilities/combat.md, A type may deploy to attack). An attack in its windup stops when
    /// the unit's tags keep it from attacking, or it lives no more, and such a unit starts none. A
    /// target that is no living enemy any more is dropped, with the attack on it.
    pub(crate) fn start_attacks<S: UnitSight>(
        (tick, (book, weapons), (turrets, deploys, pivots), bonuses): (
            Res<'_, SimTick>,
            (Res<'_, ActionBook>, Res<'_, ById<ActionId, Weapon>>),
            (
                Res<'_, ById<UnitType, Turret>>,
                Res<'_, ById<UnitType, Deploy>>,
                Option<Res<'_, ById<UnitType, TurnPivot>>>,
            ),
            Option<Res<'_, ById<ActionId, RangeBonus>>>,
        ),
        (resources, life): (PlayerRows<'_, '_, PlayerResources>, Res<'_, PoolBook>),
        targets: Targets<'_, '_, S>,
        mut units: Query<
            '_,
            '_,
            (
                (Entity, &StableId, &Position),
                &Team,
                (&ActionSlots, &mut ActionProgress),
                &SlotTimes,
                UnitPoolsReadOnly,
                Option<&Owner>,
                Option<&Body>,
                Option<&UnitTags>,
                Has<ForcedMove>,
                (
                    &UnitType,
                    Option<&Facing>,
                    Option<&TurretAim>,
                    &ClipShots,
                    Option<&StatusTags>,
                    Option<&UnitStats>,
                ),
                (Option<&mut Deployment>, Option<&Destination>),
            ),
            (Without<Dead>, Acting),
        >,
        (mut indexes, mut deploying, mut held, mut faces): (
            ProgressIndexes<'_>,
            ResMut<'_, DueIndex<Deployment>>,
            Local<'_, Vec<DueUnit>>,
            ResMut<'_, FaceGoals>,
        ),
    ) {
        let now = tick.start();
        let life = life.life();
        held.clear();
        indexes.attackers(&mut held);
        for &DueUnit { id, entity } in &*held {
            let Ok((
                (_, _, &position),
                &team,
                (slots, mut progress),
                times,
                pools,
                owner,
                body,
                tags,
                forced,
                (&unit_type, facing, turret_aim, clips, status, stats),
                (deployment, destination),
            )) = units.get_mut(entity).map_err(|error| {
                if matches!(error, QueryEntityError::NotSpawned(_)) {
                    indexes.forget_attacker(entity);
                }
            })
            else {
                continue;
            };
            if progress.aimed_at().is_none() {
                indexes.forget_attacker(entity);
                continue;
            }
            let blocked =
                Caster::of(tags, Motion::of(forced), None).blocks(Block::Attack) || !pools.lives();
            let stretch = Stretch {
                bonuses: bonuses.as_deref(),
                stats: stats.map_or(&[][..], UnitStats::values),
            };
            match progress.in_progress() {
                Some(
                    InProgress::Order { .. }
                    | InProgress::Charge { .. }
                    | InProgress::Channel { .. }
                    | InProgress::WindDown { .. },
                ) => {}
                Some(InProgress::Attack { .. }) => {
                    if blocked {
                        progress.interrupt(&mut indexes.of(id, entity));
                    } else if progress
                        .aimed_at()
                        .is_none_or(|aim| targets.aimed(team, aim).is_none())
                    {
                        progress.drop_aimed(&mut indexes.of(id, entity));
                    }
                }
                None => {
                    let Some(aim) = progress.aimed_at() else {
                        continue;
                    };
                    let Some(unit) = targets.aimed(team, aim) else {
                        progress.drop_aimed(&mut indexes.of(id, entity));
                        continue;
                    };
                    let (Some(slot), false) = (progress.weapon(), blocked) else {
                        progress.end_pre_attack();
                        continue;
                    };
                    let held_slot = slots.slot(slot).expect("a weapon's slot");
                    // The held weapon's reach of the unit, its range stretched by its bonus.
                    let held_fit = LazyCell::new(|| {
                        let values = stretch
                            .values_of(held_slot, &book)
                            .expect("a held weapon's values");
                        let from = Body::volume(body, position.get(), targets.ground());
                        targets
                            .aimed_volume(unit)
                            .map_or(RangeFit::Far, |to| targets.reach(from, &values, to))
                    });
                    let turret = turrets
                        .get(unit_type)
                        .filter(|turret| turret.carries(slots, slot));
                    let weapon = held_slot.action.and_then(|action| weapons.get(action));
                    let body_aim = weapon.and_then(|weapon| weapon.aim);
                    // A clip that refills at home starts nothing once empty, until its home
                    // refills it (04-capabilities/combat.md, A clip may reload at home).
                    let shots = weapon
                        .zip(held_slot.rank)
                        .and_then(|(weapon, rank)| weapon.clip_shots(rank));
                    let empty = held_slot
                        .action
                        .zip(shots)
                        .is_some_and(|(action, shots)| clips.is_empty(action, shots));
                    if empty {
                        progress.end_pre_attack();
                        continue;
                    }
                    let pitch = weapon.and_then(|weapon| weapon.pitch);
                    // A weapon's bound of pitch is a bound of its reach, which its start tests
                    // past the range (04-capabilities/combat.md, An attack may bound its pitch).
                    let pitched = LazyCell::new(|| {
                        pitch.is_none_or(|pitch| {
                            let center = Body::center(body, position.get(), targets.ground());
                            let aimed = targets.aimed_volume(unit);
                            aimed.is_some_and(|aimed| pitch.reaches(center, &aimed))
                        })
                    });
                    // A unit that deploys starts no attack until it stands deployed: one whose
                    // weapon reaches the target and that walks nowhere unpacks, at once for an
                    // unpack of no time (04-capabilities/combat.md, A type may deploy to attack).
                    if let Some(mut deployment) = deployment.filter(|held| !held.deployed()) {
                        let walks = destination.is_some_and(|walk| walk.get().is_some());
                        if !walks && *held_fit == RangeFit::Within && *pitched {
                            let deploy = deploys
                                .get(unit_type)
                                .expect("a unit that deploys is of a type of a deploy");
                            let moved = deployment.unpacked(now, deploy);
                            Deployment::moved(&mut deployment, moved, &mut deploying, id, entity);
                        }
                        if !deployment.deployed() {
                            progress.end_pre_attack();
                            continue;
                        }
                    }
                    if let (Some(turret), Some(&facing), Some(&aim)) = (turret, facing, turret_aim)
                    {
                        let ground = targets.ground();
                        let top = Body::volume(body, position.get(), ground).top();
                        let toward =
                            TurretAim::toward(turret, facing, top, ground.point(unit.position));
                        // A weapon its turret sweeps starts anywhere within its sweep
                        // (04-capabilities/combat.md, A turret may sweep as it fires).
                        let aimed = toward.is_some_and(|toward| match turret.sweep(slots, slot) {
                            Some(sweep) => aim.within_sweep(toward, sweep, turret),
                            None => aim.within(toward, turret.tolerance),
                        });
                        if !aimed {
                            progress.end_pre_attack();
                            continue;
                        }
                    } else if let (Some(aim), Some(&facing)) = (body_aim, facing) {
                        // A weapon no turret carries asks its attacker to face its target in its
                        // reach, and starts once it faces it, as the units turn it after the acts,
                        // its bearing taken from its pivot, which the turn keeps in place
                        // (04-capabilities/combat.md, An attacker aims its body;
                        // 04-capabilities/combat.md, An attacker turns to aim about its pivot).
                        let fit = *held_fit;
                        let at = position.get();
                        let pivot = pivots.as_ref().and_then(|pivots| pivots.get(unit_type));
                        let from = pivot.map_or(at, |pivot| pivot.at(at, facing));
                        let way =
                            Facing::along([unit.position.x - from.x, unit.position.z - from.z]);
                        if let Some(way) = way.filter(|_| fit == RangeFit::Within) {
                            // A unit on wings turns by its flight alone, at its target
                            // (04-capabilities/combat.md, A jet aims by flying).
                            if !OnWings::holds(status) {
                                faces.ask(entity, way);
                            }
                            if facing.apart(way) > aim {
                                progress.end_pre_attack();
                                continue;
                            }
                        }
                    }
                    let regard = unit.relation;
                    let aim = SlotAim {
                        slot,
                        target: unit
                            .unit
                            .map_or(ActionTarget::Point(unit.position), ActionTarget::Unit),
                    };
                    let purse = Purse::of(pools.of(life), resources.of(owner));
                    // Its target is the one unit it regards so, a forced one as hostile.
                    let relation = |_| regard;
                    let from = StartFrom {
                        position: position.get(),
                        body,
                        targets: &targets,
                    };
                    let check = ActionCheck {
                        player: None,
                        book: &book,
                        now,
                        caster: Caster::of(tags, Motion::of(forced), None),
                        slots,
                        purse,
                        aim,
                        rank: CheckRank::Slots,
                        relation,
                        living: |id| targets.target(id),
                    };
                    let pre_attack = weapon.and_then(|weapon| weapon.pre_attack.as_ref());
                    if let (Some(rule), Some(action), Some(rank)) =
                        (pre_attack, held_slot.action, held_slot.rank)
                    {
                        // The pre-attack runs while the weapon reaches the target, ready or not, as
                        // Zero Hour's aim and fire states run through a reload, a clip's loaded as
                        // its reload starts.
                        let fit = *held_fit;
                        if fit != RangeFit::Within || !*pitched {
                            progress.end_pre_attack();
                            continue;
                        }
                        let current = progress.pre_attack().filter(|held| held.slot == slot);
                        let ready = times.slot(slot).is_some_and(|time| time.ready_at <= now);
                        let owed = match rule.each {
                            PreAttackEach::Shot => true,
                            PreAttackEach::Target => !current.is_some_and(|held| held.spent),
                            PreAttackEach::Clip => clips.is_full(action),
                        };
                        if owed {
                            match current.filter(|held| !held.spent) {
                                Some(held) if now < held.done_at => continue,
                                // One that ends before its weapon is ready starts again in the
                                // next tick, as Zero Hour's fire state falls back to its aim,
                                // which pre-fires again (`AIAttackFireWeaponState::update`).
                                Some(_) if !ready => {
                                    progress.end_pre_attack();
                                    continue;
                                }
                                Some(_) => {}
                                None => {
                                    let done_at = now.after(*rule.ticks.at(rank));
                                    progress.begin_pre_attack(slot, done_at);
                                    if now < done_at {
                                        continue;
                                    }
                                }
                            }
                        }
                    }
                    // Its reach is the weapon's range stretched by its bonus, which the check of
                    // the action alone does not know.
                    let reached = *held_fit;
                    let started = times
                        .start_from(check, from)
                        .filter(|_| reached == RangeFit::Within && *pitched)
                        .map(|started| now..=now.after(started.checked.values.windup));
                    if let Some(windup) = started {
                        if pre_attack.is_some() {
                            progress.spend_pre_attack();
                        }
                        progress.schedule_attack(slot, windup, &mut indexes.of(id, entity));
                    }
                }
            }
        }
    }
}
