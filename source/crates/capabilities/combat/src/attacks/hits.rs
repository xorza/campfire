use std::ops::ControlFlow;

use bevy_ecs::system::{Local, Res, ResMut};
use campfire_actions::{Reached, Targets};
use campfire_declarations::ById;
use campfire_deliveries::{AttackShot, Delivered, DeliveredPayload, DeliveryQueue};
use campfire_math::Distance;
use campfire_sim::{SimTick, StableId};
use campfire_units::UnitsNear;
use campfire_values::ActionId;

use crate::damage::{Damage, DamageCause};
use crate::held_hits::HeldHits;
use crate::pass_queue::PassQueue;
use crate::weapon::Weapon;

/// Which ring of a splash a unit lies in: within its radius, or beyond it and within its outer
/// ring's, which takes its damage after the inner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SplashRing {
    Inner,
    Outer,
}

/// The damage of the tick's hits: of each slow weapon's hit that lands, and of each delivery.
#[derive(Debug)]
pub(crate) struct Hits;

impl Hits {
    /// Queues the damage of each slow weapon's hit that lands this tick, in the order shot, on
    /// its target when it still lives, whatever its tags let it be as a target by then
    /// (04-capabilities/combat.md, A slow weapon delays its damage).
    pub(crate) fn land_held(
        (tick, targets): (Res<'_, SimTick>, Targets<'_, '_>),
        (mut held, mut queue): (ResMut<'_, HeldHits>, ResMut<'_, PassQueue>),
        mut due: Local<'_, Vec<Damage>>,
    ) {
        let now = tick.start();
        if !held.lands_by(now) {
            return;
        }
        due.clear();
        held.land(now, &mut due);
        for &damage in &*due {
            if targets.living(damage.target).is_some() {
                queue.push_damage(damage, now);
            }
        }
    }

    /// Queues the damage of each hit and each end of an attack's projectile this tick, of the
    /// tick's deliveries, in the order they came, its weapon's damage with the roll it drew: to the
    /// unit a hit struck, for a weapon of no splash; and where a projectile of a weapon of a splash
    /// ends, to each living unit of the relations its splash affects, to its source when it spares
    /// none, whose volume lies within its radius of the end's point in space, by stable id, then
    /// its outer ring's amount to each such unit beyond its radius and within the ring's, by stable
    /// id (04-capabilities/combat.md, An attack may splash; 04-capabilities/combat.md, A splash may
    /// have an outer ring).
    pub(crate) fn take_hits(
        (tick, weapons): (Res<'_, SimTick>, Res<'_, ById<ActionId, Weapon>>),
        (deliveries, mut queue): (Res<'_, DeliveryQueue>, ResMut<'_, PassQueue>),
        targets: Targets<'_, '_>,
        near: UnitsNear<'_>,
        mut splashed: Local<'_, Vec<(SplashRing, StableId)>>,
    ) {
        let now = tick.start();
        for &delivered in deliveries.delivered() {
            let Delivered {
                payload:
                    DeliveredPayload::Attack(AttackShot {
                        source,
                        allegiance,
                        damage: shot,
                    }),
                reach,
                hit,
            } = delivered
            else {
                continue;
            };
            let damage = |target| Damage {
                source: Some(source),
                target,
                amount: shot.amount,
                kind: shot.kind,
                cause: DamageCause::Attack {
                    roll: shot.roll,
                    rank: shot.rank,
                    allegiance,
                },
                action: Some(shot.action),
                depth: 0,
                hit: Some(hit),
            };
            let weapon = weapons.get(shot.action);
            match (reach, weapon.and_then(Weapon::splash)) {
                (Reached::Hit(target), None) => queue.push_damage(damage(target), now),
                (Reached::End, Some(splash)) => {
                    let point = targets.map().point(hit.position);
                    splashed.clear();
                    let inner = Distance::new(splash.radius);
                    let outer = (splash.outer.as_ref().zip(shot.outer))
                        .and_then(|(ring, _)| Distance::new(ring.radius));
                    near.current().visit_near(point, splash.reach(), |body| {
                        let Some(unit) = targets.living_at(body.key) else {
                            return ControlFlow::Continue(());
                        };
                        let affects = if unit.id == source {
                            !splash.spares_source
                        } else {
                            splash
                                .affects
                                .selects(targets.relation(allegiance.team, unit.team))
                        };
                        let ring = targets.volume_at(body.key).and_then(|volume| {
                            if inner.is_some_and(|inner| volume.reaches(point, inner)) {
                                Some(SplashRing::Inner)
                            } else {
                                volume.reaches(point, outer?).then_some(SplashRing::Outer)
                            }
                        });
                        if let Some(ring) = ring.filter(|_| affects) {
                            splashed.push((ring, unit.id));
                        }
                        ControlFlow::Continue(())
                    });
                    splashed.sort_unstable();
                    for &(ring, target) in &*splashed {
                        let amount = match ring {
                            SplashRing::Inner => shot.amount,
                            SplashRing::Outer => shot
                                .outer
                                .expect("a unit in an outer ring is of a shot that carries one"),
                        };
                        queue.push_damage(
                            Damage {
                                amount,
                                ..damage(target)
                            },
                            now,
                        );
                    }
                }
                (Reached::Hit(_), Some(_)) | (Reached::End, None) => {}
            }
        }
    }
}
