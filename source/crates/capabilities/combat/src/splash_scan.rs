use std::ops::ControlFlow;

use bevy_ecs::system::{Local, Res, SystemParam};
use campfire_actions::Targets;
use campfire_common::Tick;
use campfire_declarations::ById;
use campfire_geometry::{Metric, Placed, Shape, Volume};
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::UnitsNear;
use campfire_values::{ActionId, Hit, Relation};

use crate::pass_queue::PassQueue;
use crate::splash_shot::SplashShot;
use crate::weapon::{RingAmounts, Weapon};

/// Which ring of a splash a unit lies in: within its radius, or beyond it and within its outer
/// ring's, which takes its damage after the inner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SplashRing {
    Inner,
    Outer,
}

/// Where a splash goes off: about a point in space, or the edge of a shape there on the ground,
/// in the map's metric.
#[derive(Debug, Clone, Copy)]
struct SplashAbout {
    point: Vec3,
    shape: Shape,
    metric: Metric,
}

impl SplashAbout {
    /// The ring `volume` lies in of a splash of radius `inner` and an outer ring of `outer`: the
    /// volume within the radius of the point, or the base within it of the shape's edge, as every
    /// range counts, for a shape other than a point; none beyond both.
    fn ring(self, volume: Volume, inner: Distance, outer: Option<Distance>) -> Option<SplashRing> {
        let reaches = |reach| match self.shape {
            Shape::POINT => volume.reaches(self.point, reach),
            shape => (self.metric).reaches(Placed::new(self.point, shape), reach, volume.base()),
        };
        if reaches(inner) {
            Some(SplashRing::Inner)
        } else {
            reaches(outer?).then_some(SplashRing::Outer)
        }
    }
}

/// What a splash reads as it goes off: the units, the grid of their bodies, the weapons, and the
/// scratch of the units it reaches.
#[derive(SystemParam)]
pub(crate) struct SplashScan<'w, 's> {
    targets: Targets<'w, 's>,
    near: UnitsNear<'w>,
    weapons: Res<'w, ById<ActionId, Weapon>>,
    splashed: Local<'s, Vec<(SplashRing, StableId, Num)>>,
}

impl SplashScan<'_, '_> {
    /// Whether `unit` is a living unit with the life pool, whatever its tags let it be.
    pub(crate) fn lives(&self, unit: StableId) -> bool {
        self.targets.living(unit).is_some()
    }

    /// Queues for the pass of `now` the damage of `shot`'s splash, reached by `hit`: to each
    /// living unit of the relations it affects, but its source's allies of its type that it
    /// spares as its kin, to its source when it spares none, whose volume lies within its radius
    /// of its position's point in space, or whose body lies within it of its shape's edge on the
    /// ground, as every range counts, for a shape other than a point, by stable id, then its
    /// outer ring's amount to each such unit beyond its radius and within the ring's, or more of
    /// a ring that falls by its center's distance on the ground, by stable id, each ring the share
    /// of it the shot's swell reaches (04-capabilities/combat.md, An attack may splash;
    /// 04-capabilities/combat.md, A splash may have an outer ring; 04-capabilities/combat.md, A
    /// ring may fall off; 04-capabilities/actions.md, A booby trap goes off as its building is
    /// used; 04-capabilities/combat.md, A pulse may swell).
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
        let point = self.targets.ground().point(shot.position);
        let inner = shot.swell.of_radius(splash.radius);
        let outer = (splash.outer.as_ref().zip(shot.damage.outer))
            .map(|(ring, _)| shot.swell.of_radius(ring.radius));
        let splashed = &mut *self.splashed;
        splashed.clear();
        let targets = &self.targets;
        let about = SplashAbout {
            point,
            shape: shot.shape,
            metric: targets.metric(),
        };
        let reach = shot.swell.of_radius(splash.reach()).get() + shot.shape.bound();
        self.near.current().visit_near(point, reach, |body| {
            let Some(unit) = targets.living_at(body.key) else {
                return ControlFlow::Continue(());
            };
            let affects = if unit.id == shot.source {
                !splash.spares_source
            } else {
                let relation = targets.relation(shot.allegiance.team, unit.team);
                let kin = shot.kin.is_some_and(|kin| {
                    relation == Relation::Friendly && targets.unit_type_at(body.key) == Some(kin)
                });
                !kin && splash.affects.selects(relation, unit.tags)
            };
            let Some(volume) = targets.volume_at(body.key).filter(|_| affects) else {
                return ControlFlow::Continue(());
            };
            let Some(ring) = about.ring(volume, inner, outer) else {
                return ControlFlow::Continue(());
            };
            let amount = match ring {
                SplashRing::Inner => shot.damage.amount,
                SplashRing::Outer => {
                    let outer = splash.outer.as_ref();
                    let outer = outer.expect("a unit in an outer ring is of a splash of one");
                    let amounts = RingAmounts {
                        full: shot.damage.amount,
                        ring: shot.damage.outer.expect("a ring's shot carries its amount"),
                    };
                    // A swelling ring falls over its share of the way, as its distance over the
                    // whole way.
                    let distance = || {
                        let offset = point.ground_offset(volume.base().position);
                        let distance = offset.checked_length().unwrap_or(Num::MAX);
                        shot.swell.unscale(distance)
                    };
                    outer.amount_at(distance, splash.radius, amounts)
                }
            };
            splashed.push((ring, unit.id, amount));
            ControlFlow::Continue(())
        });
        splashed.sort_unstable();
        for &(_, target, amount) in &*splashed {
            queue.push_damage(shot.damage(target, amount, hit), now);
        }
    }
}

#[cfg(test)]
mod tests {
    use campfire_geometry::BodyBox;

    use super::*;

    /// A splash of 5 m and an outer ring of 15 m about the origin: about a point, a unit 9 m off
    /// along `x` lies in the outer ring, 14 m off too, 21 m off in neither; about a box of 10 m by
    /// 10 m, whose edge lies 5 m off, the first lies 4 m from the edge, in the inner ring, the
    /// second 9 m, in the outer, and the third 16 m, in neither.
    #[test]
    fn a_splash_about_a_shape_counts_its_rings_from_its_edge() {
        let meters = |meters| Distance::new(Num::int(meters)).unwrap();
        let rings = |shape| {
            let about = SplashAbout {
                point: Vec3::ZERO,
                shape,
                metric: Metric::Planar,
            };
            [9, 14, 21].map(|x| {
                let volume = Volume::new(Placed::point(Vec3::from((x, 0, 0))), meters(2));
                about.ring(volume, meters(5), Some(meters(15)))
            })
        };
        let host = BodyBox::new([Num::int(10), Num::int(10)], Num::ZERO).unwrap();
        assert_eq!(
            rings(Shape::POINT),
            [Some(SplashRing::Outer), Some(SplashRing::Outer), None]
        );
        assert_eq!(
            rings(Shape::Box(host)),
            [Some(SplashRing::Inner), Some(SplashRing::Outer), None]
        );
    }
}
