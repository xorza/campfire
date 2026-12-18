use std::sync::Arc;

use bevy_ecs::resource::Resource;
use campfire_declarations::Book;
use campfire_geometry::{Bounds, Placed, Polygon};
use campfire_math::Num;

use crate::map::layer::Layer;
use crate::map::surface::Surfaces;
use crate::map::wall::Wall;

/// The map's walls, as a placement tests a body against them and the pathing grid blocks its
/// cells, and the least rectangle of each, which spares a body far from a wall the test of its
/// edges: map data, not state, which the capability that reads the map's walls builds.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
#[component(immutable)]
pub struct WallBook {
    walls: Arc<[Wall]>,
    bounds: Arc<[Bounds]>,
}

impl WallBook {
    pub fn new(walls: &[Wall]) -> Self {
        Self {
            walls: walls.into(),
            bounds: walls
                .iter()
                .map(|wall| Self::rectangle(&wall.area))
                .collect(),
        }
    }

    /// The least rectangle that holds `area` on the ground plane.
    fn rectangle(area: &Polygon) -> Bounds {
        let points = area.points();
        let fold = |pick: fn(Num, Num) -> Num| {
            points.iter().fold(points[0], |far, point| {
                [0, 1].map(|axis| pick(far[axis], point[axis]))
            })
        };
        Bounds::new(fold(Num::min), fold(Num::max))
            .expect("a polygon whose edges meet only where they follow spans both axes")
    }

    pub fn walls(&self) -> &[Wall] {
        &self.walls
    }

    /// Whether `other` shares these walls, by their one allocation: a copy of a match's walls is
    /// them, with no compare of their points.
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.walls, &other.walls)
    }

    /// Whether the inside of `body`, on `layer`, shares a point with a wall of its layer that is
    /// of none of `surfaces`, those it moves on: any for a body that stands, of none. A wall whose
    /// rectangle the body's meets at most at an edge shares no point with its inside.
    pub fn overlaps(&self, body: Placed, layer: Layer, surfaces: Surfaces) -> bool {
        let extent = body.shape.extent();
        let ground = [body.position.x, body.position.z];
        let near = |bounds: &Bounds| {
            (0..2).all(|axis| {
                let low = ground[axis].checked_sub(extent[axis]).unwrap_or(Num::MIN);
                let high = ground[axis].checked_add(extent[axis]).unwrap_or(Num::MAX);
                low < bounds.max()[axis] && high > bounds.min()[axis]
            })
        };
        self.walls
            .iter()
            .zip(self.bounds.iter())
            .any(|(wall, bounds)| {
                wall.layer == layer
                    && wall.surface.is_none_or(|surface| !surfaces.holds(surface))
                    && near(bounds)
                    && body.overlaps_polygon(&wall.area)
            })
    }
}

impl Book for WallBook {
    const SCRIPTS_ONLY: bool = false;
}

#[cfg(test)]
mod tests;
