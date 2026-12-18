use bevy_ecs::entity::Entity;
use bevy_ecs::query::{Has, QueryState, With, Without};
use bevy_ecs::resource::Resource;
use bevy_ecs::system::{InRef, Local, SystemId};
use bevy_ecs::world::World;
use campfire_declarations::OneShot;
use campfire_geometry::{Placed, Shape};
use campfire_math::Vec3;
use campfire_sim::{Keyed, Position, SimTick, StableId};
use campfire_units::{Body, Dead, MoveStep};

use crate::body_index::BodyIndex;
use crate::footing::Footing;
use crate::navigation_effect::NavigationEffect;
use crate::pathing_grid::PathingGrid;
use crate::route_budget::RouteBudget;
use crate::route_planner::{RoutePlanner, Walkable};
use crate::static_tracking::StaticTrackingRun;
use crate::trampler::Trampler;
use crate::walker::Walker;

/// The room the static bodies of a batch make for themselves as they spawn, as
/// `Navigation::make_room` says.
#[derive(Debug)]
pub(crate) struct RoomMaking;

/// The room making as a system of its own, which a spawn runs out of the schedule, so its query
/// of the walkers and its lists of the bodies and of the walkers they overlap persist between
/// its runs.
#[derive(Resource, Debug, Clone, Copy)]
pub struct RoomMakingRun(pub(super) SystemId<InRef<'static, [Entity]>>);

impl OneShot for RoomMakingRun {
    type In = InRef<'static, [Entity]>;
    type Out = ();

    fn new(id: SystemId<InRef<'static, [Entity]>>) -> Self {
        Self(id)
    }
}

/// What the room making keeps between its runs: the batch's bodies that stand, by stable id, and
/// the walkers they overlap.
#[derive(Debug, Default)]
pub(super) struct RoomScratch {
    standing: Vec<StableId>,
    inside: Vec<Keyed>,
}

impl RoomMaking {
    /// Makes room for the bodies of `entities` that stand, as `Navigation::make_room` says, with
    /// `walkers`, the query of every living walker, and `scratch`, the buffers it keeps.
    pub(super) fn make_room(
        InRef(entities): InRef<'_, [Entity]>,
        world: &mut World,
        walkers: &mut QueryState<
            (
                Entity,
                &StableId,
                &Position,
                &Body,
                (Has<Trampler>, Option<&Footing>),
            ),
            (With<MoveStep>, Without<Dead>),
        >,
        mut scratch: Local<'_, RoomScratch>,
    ) {
        let RoomScratch { standing, inside } = &mut *scratch;
        standing.clear();
        standing.extend(entities.iter().filter_map(|&entity| {
            let unit = world.entity(entity);
            let body = unit.get::<Body>()?;
            let stands = !unit.contains::<MoveStep>() && body.shape() != Shape::POINT;
            stands.then(|| *unit.get::<StableId>().expect("a unit has a stable id"))
        }));
        if standing.is_empty() {
            return;
        }
        standing.sort_unstable();
        let now = world.resource::<SimTick>().start();
        // The grid takes the bodies as they spawn, once for the batch, before a walker one
        // overlaps finds its cell, and before a spawn its producer sends at once finds its own
        // (04-capabilities/navigation.md, A spawn stands where it can walk).
        let run = world.resource::<StaticTrackingRun>().0;
        world
            .run_system(run)
            .expect("the static bodies' tracking runs on any world");
        // The body of the batch that `walker`, of `body`, meets and that overlaps it, if one does:
        // the index gives the bodies near the walker, so a batch costs each walker a search, not
        // a test of each of its bodies.
        let overlapping =
            |index: &BodyIndex, standing: &[StableId], at: Vec3, walker: Walker, body: &Body| {
                let placed = Placed::new(at, body.shape());
                let mut found = None;
                index.any_near(walker, at, body.shape().bound(), |body| {
                    let overlaps =
                        standing.binary_search(&body.id).is_ok() && body.overlaps(placed);
                    if overlaps {
                        found = Some(*body);
                    }
                    overlaps
                });
                found
            };
        let index = world.resource::<BodyIndex>();
        inside.clear();
        inside.extend(
            walkers
                .iter(world)
                .filter(|&(_, _, at, body, (tramples, footing))| {
                    let walker = Walker::walking(Some(body), tramples, footing);
                    overlapping(index, standing, at.get(), walker, body).is_some()
                })
                .map(|(entity, &id, ..)| Keyed { id, entity }),
        );
        if inside.is_empty() {
            return;
        }
        inside.sort_unstable_by_key(|keyed| keyed.id);
        for &Keyed { entity: walker, .. } in &*inside {
            let unit = world.entity(walker);
            let walker_pos = *unit.get::<Position>().expect("a walker has a place");
            let body = unit.get::<Body>();
            let kind = Walker::walking(body, unit.contains::<Trampler>(), unit.get::<Footing>());
            let grid = world.get_resource::<PathingGrid>();
            let planner = world.get_resource::<RoutePlanner>();
            let index = world.resource::<BodyIndex>();
            let place = if let (Some(grid), Some(planner)) = (grid, planner) {
                let walkable = Walkable::of(grid.clearance(kind), index);
                let scan = planner.stand_at(walkable, walker_pos.get());
                let open = world.resource_mut::<RouteBudget>().take(scan);
                open.unwrap_or_else(|| walker_pos.get())
            } else {
                let body = body.expect("a walker a body overlaps has one");
                let over = overlapping(index, standing, walker_pos.get(), kind, body)
                    .expect("a body of the batch overlaps the walker");
                over.shape
                    .push_out(over.position, walker_pos.get(), kind.radius.get())
                    .expect("the body overlaps the walker, so it pushes the walker out")
            };
            NavigationEffect::put(world, walker, place, now);
        }
    }
}
