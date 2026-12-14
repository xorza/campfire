use core::num::NonZeroU8;
use core::ops::ControlFlow;

use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Local, Query, Res};
use campfire_actions::{
    ActionProgress, AttackAim, AttackTarget, ProgressIndexes, SlotTimes, TargetSource,
};
use campfire_common::Tick;
use campfire_declarations::{BookCx, BookError, ById, ByIdBuilder, PerId};
use campfire_geometry::Placed;
use campfire_sim::{Position, SimTick, StableId};
use campfire_stats::{Hold, ModifierAppliers, ModifierBook, Way};
use campfire_units::{Acting, Dead, ForcedMove, MapBook, Owner, UnitsNear};
use campfire_values::{ActionId, Block, ModifierId, Motion, UnitTags, UnitType};

use crate::combat_data::CombatData;
use crate::fired_units::{FiredUnit, FiredUnits};
use crate::part_hold::PartHold;
use crate::weapon::Weapon;

/// How a unit type answers its allies' calls for help: the shots it fires at the unit called, and
/// the modifier it holds while it does, if one (04-capabilities/combat.md, An attack may ask
/// for help).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assists {
    pub shots: NonZeroU8,
    pub modifier: Option<ModifierId>,
}

/// A unit that answers a call: its id and its entity.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Called {
    id: StableId,
    entity: Entity,
}

impl PerId<UnitType> for Assists {
    const SCRIPTS_ONLY: bool = false;
}

impl Assists {
    /// The assists of each unit type that stands with a `combat.assists`, its modifier of its
    /// type's package; an error for a modifier the package does not have.
    pub fn book(cx: &BookCx<'_>) -> Result<ById<UnitType, Self>, BookError> {
        let modifiers = cx.book::<ModifierBook>()?;
        let mut book = ByIdBuilder::default();
        for unit in cx.standing() {
            let Some(data) = unit.data.section::<CombatData>() else {
                continue;
            };
            let Some(assists) = &data.assists else {
                continue;
            };
            let modifier = assists.modifier.as_ref().map(|modifier| {
                modifiers
                    .names()
                    .try_named((unit.package, modifier.as_str()))
                    .map_err(|name| unit.at().unknown(name))
            });
            book.set(
                unit.unit_type,
                Self {
                    shots: assists.shots,
                    modifier: modifier.transpose()?,
                },
            );
        }
        Ok(book.build())
    }

    /// Adds that each type's assist applies its modifier with no action, as its hold applies it;
    /// an error for a modifier its package does not have comes with the assists' book.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "a book's builder and an extension take the build's signature"
    )]
    pub(crate) fn applied_ways(
        cx: &BookCx<'_>,
        appliers: &mut ModifierAppliers,
    ) -> Result<(), BookError> {
        for unit in cx.standing() {
            let data = unit.data.section::<CombatData>();
            let assists = data.and_then(|combat| combat.assists.as_ref());
            if let Some(modifier) = assists.and_then(|assists| assists.modifier.as_ref()) {
                appliers.apply(unit.package, modifier.as_str(), Way::NoAction);
            }
        }
        Ok(())
    }

    /// Takes, on the server, after the strikes and before the calls read them, each unit that
    /// fired in their order: one whose attack target counts its shots, a call's or an ability's,
    /// counts its shot at it, and drops it with its last (04-capabilities/combat.md, An attack
    /// may ask for help; 04-capabilities/combat.md, An ability may give its unit a target).
    pub(crate) fn count_shots(
        fired: Res<'_, FiredUnits>,
        mut units: Query<'_, '_, (&StableId, &mut ActionProgress), (Without<Dead>, Acting)>,
        mut indexes: ProgressIndexes<'_>,
    ) {
        for &FiredUnit { unit, target, .. } in fired.iter() {
            let Ok((&id, mut progress)) = units.get_mut(unit) else {
                continue;
            };
            if let Some(held) = progress.held_target()
                && held.aim() == target
            {
                let next = held.fired();
                if next != Some(held) {
                    progress.set_attack_target(next, &mut indexes.of(id, unit));
                }
            }
        }
    }

    /// Takes, on the server, after the strikes and before their record takes them, each unit that
    /// fired in their order: a shot at an enemy of a weapon that asks for help calls each
    /// living unit of its attacker's player and type, of assists, whose center lies within the
    /// weapon's range of its attacker's on the ground plane, and that is free: its tags and its
    /// motion let it attack, it has no attack in its windup, and its weapon chosen, if one, is
    /// ready. Each called unit takes the enemy as its attack target for its type's shots, as Zero
    /// Hour's `Weapon::processRequestAssistance` calls each `AssistedTargetingUpdate` that is
    /// `isFreeToAssist` (04-capabilities/combat.md, An attack may ask for help).
    pub(crate) fn call(
        (tick, map, weapons, assists, fired): (
            Res<'_, SimTick>,
            Res<'_, MapBook>,
            Res<'_, ById<ActionId, Weapon>>,
            Res<'_, ById<UnitType, Self>>,
            Res<'_, FiredUnits>,
        ),
        near: UnitsNear<'_>,
        mut units: Query<
            '_,
            '_,
            (
                (&StableId, &Position, Option<&Owner>, &UnitType),
                &mut ActionProgress,
                (Option<&SlotTimes>, Option<&UnitTags>, Has<ForcedMove>),
            ),
            (Without<Dead>, Acting),
        >,
        (mut indexes, mut called): (ProgressIndexes<'_>, Local<'_, Vec<Called>>),
    ) {
        let now = tick.start();
        let metric = map.metric();
        for &FiredUnit {
            unit,
            target,
            action,
        } in fired.iter()
        {
            let Ok(((_, position, owner, &unit_type), ..)) = units.get(unit) else {
                continue;
            };
            let range = weapons.get(action).and_then(|weapon| weapon.assist);
            let (Some(range), AttackAim::Enemy(victim), Some(&owner)) = (range, target, owner)
            else {
                continue;
            };
            let from = Placed::point(position.get());
            called.clear();
            near.current()
                .visit_near(from.position, range.get(), |entry| {
                    if entry.key == unit {
                        return ControlFlow::Continue(());
                    }
                    let Ok(((_, at, ally, &ally_type), progress, (times, tags, forced))) =
                        units.get(entry.key)
                    else {
                        return ControlFlow::Continue(());
                    };
                    let free = Self::free(progress, times, tags, forced, now);
                    if ally == Some(&owner)
                        && ally_type == unit_type
                        && assists.get(unit_type).is_some()
                        && metric.reaches(from, range, Placed::point(at.get()))
                        && free
                    {
                        called.push(Called {
                            id: entry.id,
                            entity: entry.key,
                        });
                    }
                    ControlFlow::Continue(())
                });
            let Some(answer) = assists.get(unit_type) else {
                continue;
            };
            for &Called { id, entity } in &*called {
                let Ok((_, mut progress, _)) = units.get_mut(entity) else {
                    continue;
                };
                let assist = AttackTarget::assisted(victim, answer.shots);
                progress.set_attack_target(Some(assist), &mut indexes.of(id, entity));
            }
        }
    }

    /// Whether a unit of `progress`, `times` and `tags`, under a forced move when `forced`, is free
    /// to answer a call in the tick that starts at `now`.
    fn free(
        progress: &ActionProgress,
        times: Option<&SlotTimes>,
        tags: Option<&UnitTags>,
        forced: bool,
        now: Tick,
    ) -> bool {
        let tags = tags.copied().unwrap_or_default();
        let blocked = tags.blocks(Motion::of(forced), Block::Attack);
        let ready = progress.weapon().is_none_or(|slot| {
            let time = times.and_then(|times| times.slot(slot));
            time.is_none_or(|time| time.ready_at <= now)
        });
        !blocked && progress.attacking().is_none() && ready
    }
}

/// A unit holds its type's assist modifier while its attack target is one a call gave it, and the
/// modifier an ability's target names while its target is that one, and none else, as Zero
/// Hour's `AssistedTargetingUpdate::assistAttack` locks its `AssistingWeaponSlot` until the
/// attack ends and its Missile Defender's laser its secondary weapon (04-capabilities/combat.md,
/// An attack may ask for help; 04-capabilities/combat.md, An ability may give its unit a
/// target).
impl PartHold for ActionProgress {
    const HOLD: Hold = Hold::Assist;
    type Book = ById<UnitType, Assists>;

    fn wanted(&self, book: &Self::Book, unit_type: UnitType, wanted: &mut Vec<ModifierId>) {
        match self.target_source() {
            Some(TargetSource::Assist { .. }) => {
                let modifier = book.get(unit_type).and_then(|assists| assists.modifier);
                wanted.extend(modifier);
            }
            Some(TargetSource::Ability { modifier, .. }) => wanted.push(modifier),
            Some(TargetSource::Order | TargetSource::Scan | TargetSource::Retaliation { .. })
            | None => {}
        }
    }
}
