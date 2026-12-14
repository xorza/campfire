use bevy_ecs::system::{Local, Res, ResMut};
use campfire_actions::Reached;
use campfire_declarations::ById;
use campfire_deliveries::{AttackShot, Delivered, DeliveredPayload, DeliveryQueue};
use campfire_geometry::Shape;
use campfire_sim::SimTick;
use campfire_units::Due;
use campfire_values::ActionId;

use crate::held_hits::{HeldHits, HeldStrike};
use crate::pass_queue::PassQueue;
use crate::shot_end::ShotEnd;
use crate::splash_scan::SplashScan;
use crate::splash_shot::SplashShot;
use crate::swell::SwellShare;
use crate::weapon::Weapon;

/// The damage of the tick's hits: of each slow weapon's hit that lands, and of each delivery.
#[derive(Debug)]
pub(crate) struct Hits;

impl Hits {
    /// Queues the damage of each slow weapon's hit that lands this tick, in the order shot, on
    /// its target when it still lives, whatever its tags let it be as a target by then, or of its
    /// splash about the place it struck, and its shot's end there, in a match that runs scripts
    /// (04-capabilities/combat.md, A slow weapon delays its damage).
    pub(crate) fn land_held(
        (tick, mut scan): (Res<'_, SimTick>, SplashScan<'_, '_>),
        (mut held, mut queue, mut ends): (
            ResMut<'_, HeldHits>,
            ResMut<'_, PassQueue>,
            Option<ResMut<'_, Due<ShotEnd>>>,
        ),
        mut due: Local<'_, Vec<HeldStrike>>,
    ) {
        let now = tick.start();
        if !held.lands_by(now) {
            return;
        }
        due.clear();
        held.land(now, &mut due);
        for &strike in &*due {
            match strike {
                HeldStrike::Unit(damage) => {
                    if scan.lives(damage.target) {
                        queue.push_damage(damage, now);
                    }
                }
                HeldStrike::Splash(shot) => scan.go_off(shot, None, &mut queue, now),
                HeldStrike::End(end) => {
                    if let Some(ends) = &mut ends {
                        ends.push(end);
                    }
                }
            }
        }
    }

    /// Queues the damage of the splash of each hit of no projectile that struck this tick at
    /// once, in the order struck (04-capabilities/combat.md, An attack may splash).
    pub(crate) fn splash_struck(
        (tick, mut scan): (Res<'_, SimTick>, SplashScan<'_, '_>),
        (mut struck, mut queue): (ResMut<'_, Due<SplashShot>>, ResMut<'_, PassQueue>),
    ) {
        let now = tick.start();
        let shots = struck.take();
        for &shot in &shots {
            scan.go_off(shot, None, &mut queue, now);
        }
        struck.give_back(shots);
    }

    /// Queues the damage of each hit and each end of an attack's projectile this tick, of the
    /// tick's deliveries, in the order they came, its weapon's damage with the roll it drew: to the
    /// unit a hit struck, for a weapon of no splash; and where a projectile of a weapon of a splash
    /// ends, its splash's (04-capabilities/combat.md, An attack may splash).
    pub(crate) fn take_hits(
        (tick, weapons): (Res<'_, SimTick>, Res<'_, ById<ActionId, Weapon>>),
        (deliveries, mut queue): (Res<'_, DeliveryQueue>, ResMut<'_, PassQueue>),
        mut scan: SplashScan<'_, '_>,
    ) {
        let now = tick.start();
        for &delivered in deliveries.delivered() {
            let Delivered {
                payload:
                    DeliveredPayload::Attack(AttackShot {
                        source,
                        allegiance,
                        damage,
                    }),
                reach,
                hit,
            } = delivered
            else {
                continue;
            };
            let shot = SplashShot {
                source,
                allegiance,
                damage,
                position: hit.position,
                shape: Shape::POINT,
                kin: None,
                swell: SwellShare::WHOLE,
            };
            let weapon = weapons.get(damage.action);
            match (reach, weapon.and_then(Weapon::splash)) {
                (Reached::Hit(target), None) => {
                    queue.push_damage(shot.damage(target, damage.amount, Some(hit)), now);
                }
                (Reached::End, Some(_)) => scan.go_off(shot, Some(hit), &mut queue, now),
                (Reached::Hit(_), Some(_)) | (Reached::End, None) => {}
            }
        }
    }
}
