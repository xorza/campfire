use std::num::NonZeroI64;
use std::ops::ControlFlow;

use bevy_ecs::change_detection::DetectChangesMut;
use bevy_ecs::entity::Entity;
use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::query::{Has, Without};
use bevy_ecs::system::{Query, Res, ResMut};
use bevy_ecs::world::DeferredWorld;
use campfire_declarations::ById;
use campfire_geometry::{Bounds, Placed, Radius, RingSearch, Rings, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::{MatchRate, Position, Restoring};
use campfire_units::{
    Body, Dead, Destination, FlightGoal, Layer, MatchGround, StatusTags, UnitsNear, Walk,
};
use campfire_values::UnitType;

use crate::altitude::Altitude;
use crate::arrived_at::ArrivedAt;
use crate::body_index::BodyIndex;
use crate::flight_data::{FlightData, FlightRise};
use crate::footing::Footing;
use crate::landing_book::LandingBook;
use crate::pathing_grid::PathingGrid;
use crate::route_budget::RouteBudget;
use crate::route_planner::{RoutePlanner, Walkable};
use crate::segment::Segment;
use crate::trampler::Trampler;
use crate::walker::Walker;

/// Navigation's fliers: units of a type of `flight`, whose height it alone writes.
#[derive(Debug)]
pub(crate) struct Fliers;

impl Fliers {
    /// Flies each living flier, after every move of the tick: its height in the world moves toward
    /// the ground under it plus its type's height, or toward the ground for one its `FlightGoal`
    /// holds there or lands while it walks nowhere, by its climb a tick or by its lift, landing
    /// precisely, or toward the height its goal names by the goal's climb, never below the ground,
    /// and its position takes the height above the ground that gives; it holds the engine tag
    /// `air_target` while that height passes its type's airborne height, and a winged flier
    /// `on_wings` too (04-capabilities/navigation.md, A flier holds a height;
    /// 04-capabilities/navigation.md, A flier may climb by lift; 04-capabilities/stats.md, Airborne
    /// is a tag of height; 04-capabilities/navigation.md, A jet flies on wings).
    pub(crate) fn fly(
        (ground, rate, book): (
            Res<'_, MatchGround>,
            Res<'_, MatchRate>,
            Res<'_, ById<UnitType, FlightData>>,
        ),
        mut fliers: Query<
            '_,
            '_,
            (
                &UnitType,
                &mut Position,
                &mut Altitude,
                &mut StatusTags,
                &FlightGoal,
                Option<&Destination>,
            ),
            Without<Dead>,
        >,
    ) {
        let hz = NonZeroI64::from(rate.hz());
        for (&unit_type, mut position, mut altitude, mut status, &goal, destination) in &mut fliers
        {
            let walks = destination.is_some_and(|destination| destination.get().is_some());
            let flight = *book.get(unit_type).expect("a flier's type has its flight");
            let at = position.get();
            let under = ground.point(Vec3::new(at.x, Num::ZERO, at.z)).y;
            let precise = match goal {
                FlightGoal::Height | FlightGoal::Toward { .. } => false,
                FlightGoal::Land | FlightGoal::LandAt(_) => !walks,
                FlightGoal::Ground => true,
            };
            let goal_height = match goal {
                FlightGoal::Toward { height, .. } => under + height,
                _ if precise => under,
                _ => under + flight.height,
            };
            let now = altitude.get();
            let toward = |climb: Num| {
                if now < goal_height {
                    (now + climb).min(goal_height)
                } else {
                    (now - climb).max(goal_height)
                }
            };
            let next = match (goal, flight.rise) {
                (FlightGoal::Toward { climb, .. }, _) => toward(climb),
                (_, FlightRise::Climb(climb)) => toward(climb / hz.get()),
                // A landing ends on the ground, where the original's lands within 3 of its point
                // and takes its taxi locomotor (04-capabilities/navigation.md, A flier may climb by
                // lift).
                (_, FlightRise::Lift(_)) if precise && now <= under => under,
                (_, FlightRise::Lift(lift)) => {
                    now + lift.rate(hz, now, altitude.rate(), goal_height, precise)
                }
            };
            // Below the ground it stands on it, its rate what it moved and no climb, as
            // `PhysicsBehavior` stands it.
            let (next, rate) = if next < under {
                (under, (under - now).min(Num::ZERO))
            } else {
                (next, next - now)
            };
            altitude.set_if_neq(Altitude::new(next, rate));
            let height = next - under;
            position.set_if_neq(Position::from(Vec3::new(at.x, height, at.z)));
            status.set_if_neq(flight.height_tags(*status, height));
        }
    }

    /// The hook that gives a flier, as it spawns, the tags of the height above the under it
    /// spawns at, as the flight pass gives them each tick after, so a reader of the tick it
    /// spawns in finds it an air target and a winged one on wings before the pass; a restore keeps
    /// the tags it puts in.
    pub(crate) fn tag_height(mut world: DeferredWorld<'_>, context: HookContext) {
        if world.contains_resource::<Restoring>() {
            return;
        }
        let entity = context.entity;
        let book = world.get_resource::<ById<UnitType, FlightData>>();
        let flight =
            (world.get::<UnitType>(entity)).and_then(|&unit_type| book?.get(unit_type).copied());
        let (Some(flight), Some(&position)) = (flight, world.get::<Position>(entity)) else {
            return;
        };
        let Some(mut status) = world.get_mut::<StatusTags>(entity) else {
            return;
        };
        let target = flight.height_tags(*status, position.get().y);
        status.set_if_neq(target);
    }

    /// Finds, before the tick's flight, the point each living flier lands at that lands, walks
    /// nowhere and is still in the air, and holds it in its goal, so it lands there whatever walks
    /// under it after, as Zero Hour's transport takes its point once, as its landing begins
    /// (04-capabilities/navigation.md, A flier lands where Zero Hour's transport lands). It finds a
    /// point again only once it hovers away from it, at no arrival there. A flier lands where it
    /// hovers when its body has room on the ground there; else at the first point of rings about
    /// it, outward by the mode's ring, at which a circle of the mode's probe clears the walls, the
    /// static bodies and the first layer's units, as `findPositionAround` takes it, moved to the
    /// first cell of the mode's spiral about that point a walker of its radius on the first layer
    /// may stand in, clear of the bodies of the first layer's units, as
    /// `adjustToLandingDestination` walks it, or kept when no such cell is in the spiral; it walks
    /// there first. One whose rings find no point, or of a radius no kind of walker has, lands
    /// where it hovers.
    pub(crate) fn find_ground(
        (grid, planner, statics, landing): (
            Option<Res<'_, PathingGrid>>,
            Option<(Res<'_, RoutePlanner>, ResMut<'_, RouteBudget>)>,
            Res<'_, BodyIndex>,
            Res<'_, LandingBook>,
        ),
        units: UnitsNear<'_>,
        mut fliers: Query<
            '_,
            '_,
            (
                Entity,
                &Position,
                Option<&Body>,
                &mut FlightGoal,
                Option<&ArrivedAt>,
                Walk,
                (Has<Trampler>, Option<&Footing>),
            ),
            Without<Dead>,
        >,
        bodies: Query<'_, '_, &Body, Without<Dead>>,
    ) {
        let (Some(grid), Some((planner, mut budget))) = (grid, planner) else {
            return;
        };
        let LandingBook(landing) = *landing;
        for (entity, position, body, mut goal, arrived, mut walk, (tramples, footing)) in
            &mut fliers
        {
            let at = position.get();
            let found = match *goal {
                FlightGoal::Land => None,
                FlightGoal::LandAt(point) => Some(point),
                FlightGoal::Height | FlightGoal::Ground | FlightGoal::Toward { .. } => continue,
            };
            if walk.goal().is_some() || at.y <= Num::ZERO {
                continue;
            }
            let ground = Vec3::new(at.x, Num::ZERO, at.z);
            let arrived = arrived.and_then(|arrived| arrived.get());
            if found.is_some_and(|point| point == ground || arrived == Some(point)) {
                continue;
            }
            let point = 'found: {
                let radius = body.map_or(Some(Num::ZERO), |body| body.radius());
                let surfaces = Footing::surfaces(footing);
                let walker = radius.map(|radius| Walker {
                    layer: Layer::FIRST,
                    radius: Distance::new(radius).expect("a body's radius is from 0"),
                    tramples,
                    surfaces,
                });
                let Some((radius, clearance)) =
                    radius.zip(walker.and_then(|walker| grid.serving(walker)))
                else {
                    break 'found ground;
                };
                let clear_of_units = |at: Vec3, shape: Shape| {
                    let landed = Placed::new(at, shape);
                    let mut clear = true;
                    units.current().visit_near(at, shape.bound(), |unit| {
                        let under = unit.key != entity
                            && bodies.get(unit.key).is_ok_and(|other| {
                                other.layer() == Layer::FIRST && landed.overlaps(unit.body)
                            });
                        if under {
                            clear = false;
                            return ControlFlow::Break(());
                        }
                        ControlFlow::Continue(())
                    });
                    clear
                };
                let shape = Body::shape_of(body);
                let walkable = Walkable::of(clearance, &statics);
                if !walkable.blocks(Segment::new(ground, ground)) && clear_of_units(ground, shape) {
                    break 'found ground;
                }
                let cells = clearance.grid();
                let probe = landing.probe.map_or(radius, Radius::get);
                let probed = Walker {
                    layer: Layer::FIRST,
                    radius: Distance::new(probe).expect("a probe's radius or a body's is from 0"),
                    tramples,
                    surfaces,
                };
                let circle = Radius::new(probe).map_or(Shape::POINT, Shape::Circle);
                let probe_clears = |point: Vec3| {
                    cells.cell_of(point).is_some()
                        && !clearance.walled_at(point)
                        && !statics.blocks(Segment::new(point, point), probed)
                        && clear_of_units(point, circle)
                };
                let ring = landing.ring.map_or_else(|| cells.cell(), Radius::get);
                let mut work = 0u32;
                let first = Self::rings(ground, ring, cells.bounds()).and_then(|rings| {
                    let search = RingSearch {
                        center: ground,
                        rings,
                        start: Num::ZERO,
                    };
                    search.first(|point| {
                        work = work.saturating_add(1);
                        probe_clears(point)
                    })
                });
                let Some(first) = first else {
                    budget.count(work);
                    break 'found ground;
                };
                let spiral = landing.cells.map_or_else(
                    || cells.cells(),
                    |cells| usize::try_from(cells.get()).expect("a spiral's cells fit a usize"),
                );
                let cell =
                    planner.spiral_open_where(walkable, first, (spiral, &mut work), |cell| {
                        clear_of_units(cells.center(cell, Num::ZERO), shape)
                    });
                budget.count(work);
                cell.map_or(first, |cell| cells.center(cell, Num::ZERO))
            };
            if point != ground {
                walk.to(Some(point));
            }
            goal.set_if_neq(FlightGoal::LandAt(point));
        }
    }

    /// The rings `ring` apart from `center` through the one that passes the corner of `bounds`
    /// farthest from it, past which no point lies in them; none for more than a search takes.
    fn rings(center: Vec3, ring: Num, bounds: &Bounds) -> Option<Rings> {
        let ([low_x, low_z], [high_x, high_z]) = (bounds.min(), bounds.max());
        let reach = |low: Num, high: Num, at: Num| (at - low).max(high - at);
        let [x, z] = [
            reach(low_x, high_x, center.x),
            reach(low_z, high_z, center.z),
        ];
        let farthest = (x * x + z * z).sqrt();
        Rings::new(Num::ZERO, farthest, ring).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landings_rings_reach_the_farthest_corner_of_the_bounds() {
        // Rings 1 m apart about the origin in bounds of 4 m a side, whose corners lie √8 m off:
        // the center and rings of 1 and 2 m, as 3 m passes them, 1 + 11 + 17 points; from
        // (1, 1), whose farthest corner lies √18 m off, rings through 4 m.
        let bounds = Bounds::new([-Num::int(2); 2], [Num::int(2); 2]).unwrap();
        let tried = |center: Vec3| {
            let rings = Fliers::rings(center, Num::ONE, &bounds).unwrap();
            let search = RingSearch {
                center,
                rings,
                start: Num::ZERO,
            };
            let mut tried = 0;
            search.first(|_| {
                tried += 1;
                false
            });
            tried
        };
        assert_eq!(tried(Vec3::ZERO), 29);
        let corner = Vec3::new(Num::ONE, Num::ZERO, Num::ONE);
        let rings = Rings::new(Num::ZERO, Num::int(18).sqrt(), Num::ONE).unwrap();
        assert_eq!(Fliers::rings(corner, Num::ONE, &bounds), Some(rings));
        // Rings past the most samples a search takes are none.
        assert_eq!(Fliers::rings(Vec3::ZERO, Num::from_bits(1), &bounds), None);
    }
}
