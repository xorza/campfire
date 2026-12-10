use bevy_ecs::query::Without;
use bevy_ecs::system::{Local, Query, Res};
use campfire_actions::{
    ActionBook, ActionProgress, ActionSlots, InProgress, ProgressIndexes, RangeBonus, RangeFit,
    SlotTimes, Stretch, Targets,
};
use campfire_declarations::ById;
use campfire_geometry::Placed;
use campfire_sim::{DueUnit, EntityIndex, Position, SimTick};
use campfire_stats::UnitStats;
use campfire_units::{Acting, Body, Dead};
use campfire_values::{ActionId, TagSet, Team, UnitTags, UnitType};

use crate::armed::Armed;
use crate::armor_book::ArmorBook;
use crate::turret::Turret;
use crate::weapon::Weapon;

/// The choice of each attacker's weapon against the unit its attacks aim at, in Act before the
/// chase.
#[derive(Debug)]
pub(crate) struct Choosing;

impl Choosing {
    /// Chooses, in Act before the chase, the weapon of each living unit the index of the attack
    /// targets holds against the unit its attacks aim at, a living enemy, by its slots' times in
    /// the tick, its weapons' reach of the target and the armor the target's type gives its tags;
    /// the weapon of an attack in its windup stays its choice (04-capabilities/combat.md, Combat
    /// chooses the weapon; 04-capabilities/combat.md, The chosen weapon is the attack's). A turret
    /// target with no attack in its windup goes once it is no living enemy, once no weapon reaches
    /// it, or once the weapon chosen against it is one the unit's turret does not carry
    /// (04-capabilities/combat.md, A turret has its own target). Its owner's client chooses for its
    /// own units as the server does.
    pub(crate) fn choose_weapons(
        (tick, book, weapons, armors): (
            Res<'_, SimTick>,
            Res<'_, ActionBook>,
            Res<'_, ById<ActionId, Weapon>>,
            Res<'_, ArmorBook>,
        ),
        (targets, types, turrets, bonuses): (
            Targets<'_, '_>,
            Query<'_, '_, &UnitType>,
            Res<'_, ById<UnitType, Turret>>,
            Option<Res<'_, ById<ActionId, RangeBonus>>>,
        ),
        mut units: Query<
            '_,
            '_,
            (
                (&Team, &Position, Option<&Body>, &UnitType),
                (&ActionSlots, &mut ActionProgress),
                Option<&SlotTimes>,
                Option<&UnitTags>,
                Option<&UnitStats>,
            ),
            (Without<Dead>, Acting),
        >,
        (index, mut indexes, mut visits): (
            Res<'_, EntityIndex>,
            ProgressIndexes<'_>,
            Local<'_, Vec<DueUnit>>,
        ),
    ) {
        visits.clear();
        indexes.attackers(&mut visits);
        for &DueUnit { id, entity } in &*visits {
            let Ok((
                (&team, position, body, &unit_type),
                (slots, mut progress),
                times,
                tags,
                stats,
            )) = units.get_mut(entity)
            else {
                continue;
            };
            let from = Placed::new(position.get(), Body::shape_of(body));
            let stretch = Stretch {
                bonuses: bonuses.as_deref(),
                stats: stats.map_or(&[][..], UnitStats::values),
            };
            let reaches = |slot, to| {
                let values = stretch
                    .values_in(slots, &book, slot)
                    .expect("a weapon's values");
                targets.reach(from, values.range, values.min_range, to) == RangeFit::Within
            };
            let aimed = progress
                .aimed_at()
                .and_then(|target| targets.enemy(team, target));
            let chosen = match progress.in_progress() {
                Some(InProgress::Attack { slot, .. }) => Some(slot),
                _ => aimed.and_then(|target| {
                    let armor = index
                        .get(target.id)
                        .and_then(|at| types.get(at).ok())
                        .and_then(|&unit_type| armors.of(unit_type, target.tags));
                    let armed = Armed {
                        slots,
                        times,
                        book: &book,
                        weapons: &weapons,
                        holder: tags.map_or(TagSet::NONE, |tags| tags.tags),
                        stats: stats.map_or(&[][..], UnitStats::values),
                        now: tick.start(),
                    };
                    let relation = targets.relation(team, target.team);
                    let to = Placed::new(target.position, target.shape);
                    armed.choose((relation, target.tags), armor, |slot| reaches(slot, to))
                }),
            };
            // An attack in its windup strikes out of reach, as its range counts at its start.
            let turret = turrets.get(unit_type);
            let kept = progress.attack_target().is_some()
                || progress.attacking().is_some()
                || chosen.zip(aimed).is_some_and(|(slot, target)| {
                    let to = Placed::new(target.position, target.shape);
                    turret.is_some_and(|turret| turret.carries(slots, slot)) && reaches(slot, to)
                });
            if !kept && progress.turret_target().is_some() {
                progress.set_turret_target(None, &mut indexes.of(id, entity));
            } else if progress.weapon() != chosen {
                progress.choose_weapon(chosen);
            }
        }
    }
}
