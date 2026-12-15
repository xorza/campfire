use bevy_ecs::resource::Resource;
use bevy_ecs::system::{In, SystemId};
use bevy_ecs::world::World;
use campfire_declarations::OneShot;
use campfire_math::{Distance, Vec3};
use campfire_values::UnitType;

/// Where a unit of a type that walks may stand nearest a point, as the capability that plans the
/// walks answers it: the system it registers, which a spawn runs out of the schedule, so a
/// spawn names no capability of walks. A match with none holds no such run.
#[derive(Resource, Debug, Clone, Copy)]
pub struct OpenCellRun(pub SystemId<In<OpenCellAsk>, Option<Vec3>>);

/// What `OpenCellRun` is asked: the type of the unit, the point it stands nearest, and where in
/// the cell it finds the unit stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenCellAsk {
    pub unit_type: UnitType,
    pub near: Vec3,
    pub stand: OpenCellStand,
}

/// Where the answer of an `OpenCellAsk` stands in the cell it finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenCellStand {
    /// At the center of the nearest open cell, the asked point's own among them.
    Center,
    /// At the asked point when its own cell is open, else at the center of the nearest open
    /// cell, as Zero Hour's `findPositionAround` keeps a point it may stand at.
    Kept,
}

impl OpenCellRun {
    /// Where a unit of `unit_type` stands for `near`: there when a walker of its type may stand in
    /// its cell, else the center of the nearest cell it may stand in, as the walks answer it, when
    /// that lies within `within` of it on the ground; `near` for a type that does not walk, in a
    /// match of no walks, or with no such cell, as `OCLAdjustPositionToPassable` keeps its aim when
    /// it finds none (04-capabilities/actions.md, A spawn may stand on open ground).
    pub fn kept_within(
        world: &mut World,
        unit_type: UnitType,
        near: Vec3,
        within: Distance,
    ) -> Vec3 {
        let Some(&Self(run)) = world.get_resource::<Self>() else {
            return near;
        };
        let ask = OpenCellAsk {
            unit_type,
            near,
            stand: OpenCellStand::Kept,
        };
        let cell = world
            .run_system_with(run, ask)
            .expect("the open cell's search runs on any world");
        cell.filter(|&cell| cell.within_ground(near, within.get()))
            .unwrap_or(near)
    }
}

impl OneShot for OpenCellRun {
    type In = In<OpenCellAsk>;
    type Out = Option<Vec3>;

    fn new(id: SystemId<In<OpenCellAsk>, Option<Vec3>>) -> Self {
        Self(id)
    }
}
