use campfire_geometry::{Bounds, Grid};
use campfire_math::{Num, Vec3};

use crate::route_planner::Window;
use crate::segment::Segment;

/// The play area a person's walker is held to: its rectangle, and the cells of the grid from the
/// one of its min corner to the one of its max, both in, as Zero Hour's `m_logicalExtent` takes the
/// cells of the active boundary's corners (04-capabilities/navigation.md, A person's routes stay
/// in the play area).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HeldArea {
    bounds: Bounds,
    window: Window,
}

impl HeldArea {
    /// The area `bounds` of `grid`.
    pub(crate) fn of(grid: &Grid, bounds: Bounds) -> Self {
        let cell = |[x, z]: [Num; 2]| {
            let cell = grid.nearest_cell(Vec3::new(x, Num::ZERO, z));
            [cell % grid.columns(), cell / grid.columns()]
        };
        Self {
            bounds,
            window: Window {
                low: cell(bounds.min()),
                high: cell(bounds.max()),
            },
        }
    }

    /// The point of the area nearest `position` on the ground plane, at its height.
    pub(crate) fn clamp(&self, position: Vec3) -> Vec3 {
        self.bounds.clamp(position)
    }

    /// Whether `segment` leaves the area: it starts in it and ends past it, which, the area
    /// being a rectangle, a segment between two of its points never does.
    pub(crate) const fn leaves(&self, segment: Segment) -> bool {
        self.bounds.contains(segment.start()) && !self.bounds.contains(segment.end())
    }

    /// Whether the cell at `column` and `row` is one of the area's.
    pub(crate) const fn holds(&self, column: usize, row: usize) -> bool {
        self.window.contains(column, row)
    }
}
