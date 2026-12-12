use std::ops::ControlFlow;

use bevy_ecs::system::{Local, Res, SystemParam};
use campfire_actions::Targets;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_sim::StableId;
use campfire_units::UnitsNear;
use campfire_values::{ActionId, Hit, Relation};

use crate::pass_queue::PassQueue;
use crate::splash_shot::SplashShot;
use crate::weapon::Weapon;

/// Which ring of a splash a unit lies in: within its radius, or beyond it and within its outer
/// ring's, which takes its damage after the inner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SplashRing {
    Inner,
    Outer,
}

/// What a splash reads as it goes off: the units, the grid of their bodies, the weapons, and the
/// scratch of the units it reaches.
#[derive(SystemParam)]
pub(crate) struct SplashScan<'w, 's> {
    targets: Targets<'w, 's>,
    near: UnitsNear<'w>,
    weapons: Res<'w, ById<ActionId, Weapon>>,
    splashed: Local<'s, Vec<(SplashRing, StableId)>>,
}

impl SplashScan<'_, '_> {
    /// Whether `unit` is a living unit with the life pool, whatever its tags let it be.
    pub(crate) fn lives(&self, unit: StableId) -> bool {
        self.targets.living(unit).is_some()
    }

    /// Queues for the pass of `now` the damage of `shot`'s splash, reached by `hit`: to each
    /// living unit of the relations it affects, but its source's allies of its type that it
    /// spares as its kin, to its source when it spares none, whose volume
    /// lies within its radius of its position's point in space, by stable id, then its outer
    /// ring's amount to each such unit beyond its radius and within the ring's, by stable id
    /// (04-capabilities/combat.md, An attack may splash; 04-capabilities/combat.md, A splash may
    /// have an outer ring).
    pub(crate) fn go_off(
        &mut self,
        shot: SplashShot,
        hit: Option<Hit>,
        queue: &mut PassQueue,
        now: Tick,
    ) {
        let weapon = self.weapons.get(shot.damage.action);
        let splash = weapon
            .and_then(Weapon::splash)
            .expect("a splash's shot is of a weapon of a splash");
        let point = self.targets.map().point(shot.position);
        let inner = splash.radius;
        let outer = (splash.outer.as_ref().zip(shot.damage.outer)).map(|(ring, _)| ring.radius);
        let splashed = &mut *self.splashed;
        splashed.clear();
        let targets = &self.targets;
        self.near
            .current()
            .visit_near(point, splash.reach().get(), |body| {
                let Some(unit) = targets.living_at(body.key) else {
                    return ControlFlow::Continue(());
                };
                let affects = if unit.id == shot.source {
                    !splash.spares_source
                } else {
                    let relation = targets.relation(shot.allegiance.team, unit.team);
                    let kin = shot.kin.is_some_and(|kin| {
                        relation == Relation::Friendly
                            && targets.unit_type_at(body.key) == Some(kin)
                    });
                    !kin && splash.affects.selects(relation, unit.tags)
                };
                let ring = targets.volume_at(body.key).and_then(|volume| {
                    if volume.reaches(point, inner) {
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
                SplashRing::Inner => shot.damage.amount,
                SplashRing::Outer => shot
                    .damage
                    .outer
                    .expect("a unit in an outer ring is of a shot that carries one"),
            };
            queue.push_damage(shot.damage(target, amount, hit), now);
        }
    }
}
