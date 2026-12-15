use bevy_ecs::entity::Entity;
use bevy_ecs::world::World;
use campfire_actions::ActionSlots;
use campfire_declarations::ById;
use campfire_math::{Num, Vec3};
use campfire_sim::{EntityIndex, IdAllocator, Position, SimTick, SimWorld, StableId};
use campfire_units::{
    Body, Dead, Facing, ForcedMove, ForcedStep, GroundPoint, Leader, Leaving, LivingSpawns,
    MapBook, MoveStep, OpenCellAsk, OpenCellRun, OpenCellStand, Owner, SpawnAt, Spawner, Walk,
};
use campfire_values::{ActionId, Allegiance, Team, UnitType};

use crate::doors::Doors;
use crate::frame_point::FramePoint;
use crate::gather_loop::GatherLoop;
use crate::gather_spec::GatherSpec;
use crate::gatherer::{GatherOrder, GatherStep, Gatherer, NodeAt};
use crate::held_places::HeldPlaces;
use crate::made_at::MadeAt;
use crate::node_book::NodeBook;
use crate::producer_spec::ProducerSpec;
use crate::rally::Rally;
use crate::rally_target::RallyTarget;

/// Where a producer's trained units come out and where they go, on the ground plane: its exit
/// point, the rally point its player set, else its default one, and its default one; none of a
/// producer that names neither.
#[derive(Debug, Clone, Copy)]
struct TrainPoints {
    exit: Option<Vec3>,
    rally: Option<Vec3>,
    natural: Option<Vec3>,
}

/// Where a unit leaves its producer, as the spawner takes it, the point it drives out to first,
/// for one made inside its producer, and the point it then rallies to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ExitSpawn {
    pub(crate) at: SpawnAt,
    out_to: Option<Vec3>,
    rally: Option<Vec3>,
}

/// A unit's way out of its producer: the spawn of a unit trained, freed or kept, where it leaves,
/// and where it is sent on.
#[derive(Debug)]
pub(crate) struct TrainExit;

impl TrainExit {
    /// Spawns each unit type the producer of `entity` frees, in its list's order, out of its exit
    /// as `leave` sends it: the server's, as it stands whole (04-capabilities/production.md, A
    /// building may come with its units).
    pub(crate) fn free_units(world: &mut World, entity: Entity) {
        let unit_type = *world
            .get::<UnitType>(entity)
            .expect("a producer has a type");
        let producers = world.resource::<ById<UnitType, ProducerSpec>>().clone();
        let free = producers.get(unit_type).map(|spec| &*spec.free);
        for &freed in free.into_iter().flatten() {
            Self::leave(world, entity, freed);
        }
    }

    /// Spawns a unit of `unit_type` out of the exit of the producer of `entity`, of its team and
    /// player, through the mode's spawner, at its spawn point, and sends it on as `send_on` does.
    /// Its id.
    pub(crate) fn leave(world: &mut World, entity: Entity, unit_type: UnitType) -> StableId {
        let exit = Self::exit_spawn(world, entity, unit_type);
        let unit = Spawner::spawn(world, exit.at, ());
        Self::send_on(world, entity, unit, exit);
        exit.at.id
    }

    /// Spawns a unit of `unit_type` for the free place `place` of the producer of `entity`, at the
    /// place's exit or, of none, at the place, facing as the place turns with the producer, of its
    /// team and player, through the mode's spawner, and holds the place for it; no rally sends it
    /// on. Its id.
    pub(crate) fn leave_at(
        world: &mut World,
        entity: Entity,
        unit_type: UnitType,
        place: u8,
    ) -> StableId {
        let producer = world.entity(entity);
        let position = producer.get::<Position>().expect("a producer stands").get();
        let angle = producer
            .get::<Facing>()
            .map_or(Num::ZERO, |facing| facing.degrees());
        let id = *producer.get::<StableId>().expect("a producer has an id");
        let data = ProducerSpec::of_unit(world, entity)
            .expect("a producer of places has its production")
            .places[usize::from(place)];
        let point = data.exit.unwrap_or(data.at);
        let mut at = Self::spawn_at(world, entity, unit_type, point.placed(position, angle));
        at.angle = angle + data.angle;
        let made = at.id;
        Spawner::spawn(
            world,
            at,
            MadeAt {
                producer: id,
                place,
            },
        );
        let mut places = world
            .get_mut::<HeldPlaces>(entity)
            .expect("a producer of places");
        places.hold(place, made);
        let now = world.resource::<SimTick>().end();
        if let Some(times) = ProducerSpec::of_unit(world, entity).and_then(|spec| spec.doors)
            && let Some(mut doors) = world.get_mut::<Doors>(entity)
        {
            doors.hold(place, now, times);
        }
        made
    }

    /// Where a unit of `unit_type` leaves the producer of `entity`: of its team and player, at
    /// its spawn point, with a new id, and the point it rallies to.
    pub(crate) fn exit_spawn(world: &mut World, entity: Entity, unit_type: UnitType) -> ExitSpawn {
        let points = TrainPoints::of(world, entity);
        let out_to = points.drives_out(world, entity);
        let position = match (out_to, points.exit) {
            (Some(_), Some(exit)) => exit,
            _ => points.spawn_point(world, entity, unit_type),
        };
        ExitSpawn {
            at: Self::spawn_at(world, entity, unit_type, position),
            out_to,
            rally: points.rally,
        }
    }

    /// Where a unit of `unit_type` buds for the spawner of `entity`, near `near`: of its team and
    /// player, at the centre of the cell nearest `near` that its walker may stand in, as a
    /// teleport finds its cell, or at `near` with no such cell, with a new id, rallying nowhere
    /// (04-capabilities/production.md, A later spawn buds from the nearest spawn).
    pub(crate) fn bud_spawn(
        world: &mut World,
        entity: Entity,
        unit_type: UnitType,
        near: Vec3,
    ) -> ExitSpawn {
        let position = TrainPoints::open_cell(world, unit_type, near).unwrap_or(near);
        ExitSpawn {
            at: Self::spawn_at(world, entity, unit_type, position),
            out_to: None,
            rally: None,
        }
    }

    /// A unit of `unit_type` of the team and the player of the unit of `entity`, at `position`,
    /// with a new id.
    fn spawn_at(world: &mut World, entity: Entity, unit_type: UnitType, position: Vec3) -> SpawnAt {
        let producer = world.entity(entity);
        let team = *producer.get::<Team>().expect("a producer has a team");
        let owner = producer.get::<Owner>().map(|owner| owner.player_slot());
        SpawnAt {
            id: world.resource_mut::<IdAllocator>().allocate(),
            unit_type,
            side: Allegiance { team, owner },
            position,
            angle: Num::ZERO,
            variation: None,
        }
    }

    /// Sends `unit`, which left the producer of `entity` by `exit`, on: a gatherer to the node the
    /// producer rallies to, by its first gather of the node's resource, else, of a producer that
    /// starts its gatherers, to the free node its first gather finds, either to be checked as the
    /// next tick's orders are; any other to the producer's rally point. A unit that walks leaves,
    /// passing through its team's units until it clears them (04-capabilities/navigation.md, A new
    /// unit leaves its exit).
    pub(crate) fn send_on(world: &mut World, entity: Entity, unit: Entity, exit: ExitSpawn) {
        if let Some(mut leaving) = world.get_mut::<Leaving>(unit) {
            Leaving::leave(&mut leaving, None);
        }
        // A unit made inside its producer drives out through it at its step, and then walks
        // its route (04-capabilities/production.md, A trained unit drives out of its producer).
        let step = world
            .get::<MoveStep>(unit)
            .and_then(|step| ForcedStep::new(step.get()));
        if let Some((to, step)) = exit.out_to.zip(step) {
            let through = *world.get::<StableId>(entity).expect("a producer has an id");
            world
                .entity_mut(unit)
                .insert(ForcedMove::Exit { to, step, through });
        }
        let gathers = ProducerSpec::of_unit(world, entity).is_some_and(|spec| spec.gathers);
        let gatherer = world.entity(unit).contains::<Gatherer>();
        let mut order = Self::gather_at_rally(world, entity, unit).filter(|_| gatherer);
        if order.is_none() && gatherer && gathers {
            order = world
                .run_system_cached_with(GatherLoop::seek, unit)
                .expect("the gather loop's search runs on a match that gathers");
        }
        if let Some(order) = order {
            Gatherer::set_in(world, unit, Some(order));
        } else if let Some(to) = exit.rally {
            let to = Vec3::new(to.x, exit.at.position.y, to.z);
            // A leader walks by its spawns (04-capabilities/production.md, A unit may lead its
            // spawns).
            let led = world.entity(unit).contains::<Leader>();
            let Some(spawns) = world.get::<LivingSpawns>(unit).filter(|_| led) else {
                Walk::go_to(world, unit, Some(to));
                return;
            };
            let spawns: Vec<StableId> = spawns.iter().copied().collect();
            for spawn in spawns {
                if let Some(entity) = world.resource::<EntityIndex>().get(spawn) {
                    Walk::go_to(world, entity, Some(to));
                }
            }
        }
    }

    /// The gather loop of `trained`, a unit the producer of `entity` trained, when the producer
    /// rallies to a node whose resource one of its gathers takes: by the first such gather in its
    /// slots, to be checked as the next tick's orders are.
    fn gather_at_rally(world: &World, entity: Entity, trained: Entity) -> Option<GatherOrder> {
        let RallyTarget::Unit(node) = world.get::<Rally>(entity)?.get()? else {
            return None;
        };
        let target = world.entity_ref_of(node)?;
        let resource = world
            .resource::<NodeBook>()
            .resource(*target.get::<UnitType>()?)?;
        let position = *target.get::<Position>()?;
        let slots = world.get::<ActionSlots>(trained)?;
        let gathers = world.resource::<ById<ActionId, GatherSpec>>();
        let slot = slots.indexed().find_map(|(slot, action_slot)| {
            let spec = gathers.get(action_slot.action?)?;
            (spec.resource == resource).then_some(slot)
        })?;
        Some(GatherOrder {
            slot,
            node: NodeAt {
                node,
                position: position.get(),
            },
            step: GatherStep::Ordered,
        })
    }

    /// Where the units the producer of `entity` trains go: its rally point, or where the unit it
    /// rallies to stands; `None` with none, or a unit gone or dead.
    fn rally_point(world: &World, entity: Entity) -> Option<Vec3> {
        let producer = world.entity(entity);
        let position = producer.get::<Position>().expect("a producer stands").get();
        match producer.get::<Rally>()?.get()? {
            RallyTarget::Point(GroundPoint { x, z }) => Some(
                world
                    .resource::<MapBook>()
                    .bounds
                    .ground_point([x, z], position),
            ),
            RallyTarget::Unit(id) => {
                let unit = world.entity_ref_of(id)?;
                let unit_pos = *unit.get::<Position>()?;
                (!unit.contains::<Dead>()).then_some(unit_pos.get())
            }
        }
    }
}

impl TrainPoints {
    /// The points of the producer of `entity`: its exit point and its default rally point, of
    /// its type's `production`, each turned with it and taken into the bounds; and its rally
    /// point, where one is set to a point or a living unit, in place of the default.
    fn of(world: &World, entity: Entity) -> Self {
        let producer = world.entity(entity);
        let position = producer.get::<Position>().expect("a producer stands").get();
        let angle = producer
            .get::<Facing>()
            .map_or(Num::ZERO, |facing| facing.degrees());
        let data = ProducerSpec::of_unit(world, entity);
        let bounds = &world.resource::<MapBook>().bounds;
        let point_of = |point: Option<FramePoint>| {
            let at = point?.placed(position, angle);
            Some(bounds.ground_point([at.x, at.z], at))
        };
        let natural = point_of(data.and_then(|data| data.rally));
        Self {
            exit: point_of(data.and_then(|data| data.exit)),
            rally: TrainExit::rally_point(world, entity).or(natural),
            natural,
        }
    }

    /// The default rally point a unit made at the exit point drives out to, when the exit point
    /// lies within the body of the producer of `entity`, as Zero Hour makes a unit inside its
    /// factory and sends it along its exit path to its `NaturalRallyPoint`
    /// (04-capabilities/production.md, A trained unit drives out of its producer); none for an exit
    /// point outside it, or a producer of no default rally point.
    fn drives_out(self, world: &World, entity: Entity) -> Option<Vec3> {
        let (exit, natural) = (self.exit?, self.natural?);
        let producer = world.entity(entity);
        let body = producer.get::<Body>()?;
        let position = producer.get::<Position>().expect("a producer stands").get();
        let inside =
            body.shape().nearest_point(position, exit) == Vec3::new(exit.x, position.y, exit.z);
        inside.then_some(natural)
    }

    /// Where a unit of `unit_type` the producer of `entity` trains spawns: at the center of the
    /// cell nearest the exit point, or with none the point of the producer's body nearest the
    /// rally point, or with neither the producer's position, among the cells its walker may stand
    /// in, as a teleport finds its cell, so it stands outside the producer's body and every other
    /// (04-capabilities/navigation.md, A spawn stands where it can walk); with no such cell, or a
    /// unit that does not walk, at the exit point, or the producer's position. A producer with
    /// neither point and no body spawns at its position. A box's nearest point rounds to the
    /// nearest bit; a circle's is a step of its radius toward the rally point, as a walker steps.
    fn spawn_point(self, world: &mut World, entity: Entity, unit_type: UnitType) -> Vec3 {
        let producer = world.entity(entity);
        let position = producer.get::<Position>().expect("a producer stands").get();
        let near = match (self.exit, self.rally) {
            (Some(exit), _) => exit,
            (None, Some(to)) => Body::shape_of(producer.get::<Body>()).nearest_point(position, to),
            (None, None) if producer.contains::<Body>() => position,
            (None, None) => return position,
        };
        let fallback = self.exit.unwrap_or(position);
        Self::open_cell(world, unit_type, near).unwrap_or(fallback)
    }

    /// The centre of the cell nearest `near` that a walker of `unit_type` may stand in; none in a
    /// match of no such search, or with no such cell.
    fn open_cell(world: &mut World, unit_type: UnitType, near: Vec3) -> Option<Vec3> {
        let &OpenCellRun(run) = world.get_resource::<OpenCellRun>()?;
        world
            .run_system_with(
                run,
                OpenCellAsk {
                    unit_type,
                    near,
                    stand: OpenCellStand::Center,
                },
            )
            .expect("the open cell's search runs on any world")
    }
}
