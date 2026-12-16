use campfire_geometry::Grid;
use campfire_math::{Distance, Num, Rounding, Vec3};
use campfire_units::{Body, MatchGround};

use crate::error::DeckProblem;

/// A deck: a rectangle of the ground plane from the middle of one end, `from`, along its axis for
/// its length to the middle of the other, of a half width, whose surface rises along its length
/// from the height of its first end to that of its last, as the map's ground measures heights
/// (04-capabilities/navigation.md, Two kinds of deck). Its axis is its length's unit vector,
/// rounded once, and a point's place on it, along the axis and across it, is measured by it alone,
/// so every part of a deck agrees on what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deck {
    from: Vec3,
    axis: Vec3,
    length: Num,
    half_width: Num,
    heights: [Num; 2],
}

impl Deck {
    /// The deck from `from` to `to`, `[x, z]` each, `width` wide and of the heights `heights` at
    /// its ends; an error for an end past the world's bound, a width not above 0, or ends that
    /// meet.
    pub fn new(
        from: [Num; 2],
        to: [Num; 2],
        width: Num,
        heights: [Num; 2],
    ) -> Result<Self, DeckProblem> {
        let [from, to] = [from, to].map(|[x, z]| Vec3::new(x, Num::ZERO, z));
        if !(from.within_bound() && to.within_bound()) {
            return Err(DeckProblem::PastBound);
        }
        if width <= Num::ZERO {
            return Err(DeckProblem::Width);
        }
        let offset = to - from;
        let axis = offset.normalized().ok_or(DeckProblem::EndsMeet)?;
        Ok(Self {
            from,
            axis,
            length: offset.length(),
            half_width: width / 2,
            heights,
        })
    }

    /// The deck of a unit of a deck at `position` with `body`, a box, along its longer edge, flat
    /// at the height the unit stands at over the match's `ground` there, as `Bridge::Bridge(Object*)`
    /// lays a landmark bridge's corners at its object's height (04-capabilities/navigation.md, Two
    /// kinds of deck).
    pub fn of_unit(ground: &MatchGround, position: Vec3, body: &Body) -> Self {
        let half_edges = body.half_edges().expect("a deck's body is a box");
        let under = ground.point(Vec3::new(position.x, Num::ZERO, position.z)).y;
        let height = under + position.y;
        let [long, short] = half_edges.map(|[x, z]| Vec3::new(x, Num::ZERO, z));
        let [long, short] = if long.length() >= short.length() {
            [long, short]
        } else {
            [short, long]
        };
        let center = Vec3::new(position.x, Num::ZERO, position.z);
        let [from, to] = [center - long, center + long].map(|end| [end.x, end.z]);
        Self::new(from, to, short.length() * 2, [height; 2])
            .expect("a box within the world's bound is a deck")
    }

    /// How far a corridor for a walker of `radius` reaches past each of its ends, on `grid`.
    pub(crate) fn lengthen(grid: &Grid, radius: Distance) -> Num {
        radius.get() + grid.cell() * 2
    }

    /// Calls `mark` with each cell of its corridor on `grid` for a walker of `radius`, as
    /// `DeckLayer::corridor_cells` gives them.
    pub(crate) fn corridor(&self, grid: &Grid, radius: Distance, mark: impl FnMut(usize)) {
        self.cells(grid, Self::lengthen(grid, radius), radius.get(), mark);
    }

    /// Calls `mark` with each cell of its corridor on `grid` for a walker of `radius` past its
    /// ends, as `DeckLayer::entry_cells` gives them.
    pub(crate) fn entries(&self, grid: &Grid, radius: Distance, mut mark: impl FnMut(usize)) {
        self.corridor(grid, radius, |cell| {
            let center = grid.center(cell, Num::ZERO);
            if !self.spans([center.x, center.z]) {
                mark(cell);
            }
        });
    }

    /// Whether its corridor for a walker of `radius` on `grid` holds `point`, `[x, z]`.
    pub(crate) fn corridor_holds(&self, grid: &Grid, radius: Distance, point: [Num; 2]) -> bool {
        self.holds(point, Self::lengthen(grid, radius), radius.get())
    }

    /// Where `point`, `[x, z]`, lies on the deck: how far along its axis from its first end,
    /// below 0 before it and past its length beyond its last, and how far across it from its
    /// axis, to its left above 0.
    pub(crate) fn place(&self, [x, z]: [Num; 2]) -> [Num; 2] {
        let offset = Vec3::new(x, Num::ZERO, z) - self.from;
        [offset.dot(self.axis), offset.dot(self.across())]
    }

    /// Whether `point`, `[x, z]`, lies on the deck lengthened by `lengthen` at each end and drawn
    /// in by `inset` at each side, its edges in.
    pub(crate) fn holds(&self, point: [Num; 2], lengthen: Num, inset: Num) -> bool {
        let [along, across] = self.place(point);
        let within = -lengthen <= along && along <= self.length + lengthen;
        within && across.abs() <= self.half_width - inset
    }

    /// Whether `point`, `[x, z]`, lies between the deck's ends, its ends in, wherever it lies
    /// across it.
    pub(crate) fn spans(&self, point: [Num; 2]) -> bool {
        let [along, _] = self.place(point);
        Num::ZERO <= along && along <= self.length
    }

    /// Calls `mark` with each cell of `grid` whose center the deck holds, lengthened by
    /// `lengthen` and drawn in by `inset` as `holds` takes them, in order. A deck may reach past
    /// the grid, and holds no cell there.
    pub(crate) fn cells(
        &self,
        grid: &Grid,
        lengthen: Num,
        inset: Num,
        mut mark: impl FnMut(usize),
    ) {
        if inset > self.half_width {
            return;
        }
        let corners = self.corners(lengthen, self.half_width - inset);
        let fold = |pick: fn(Num, Num) -> Num| {
            let pick = |held: [Num; 2], [x, z]: [Num; 2]| [pick(held[0], x), pick(held[1], z)];
            corners.into_iter().fold(corners[0], pick)
        };
        let cell = |[x, z]: [Num; 2]| grid.nearest_cell(Vec3::new(x, Num::ZERO, z));
        let (low, high, columns) = (cell(fold(Num::min)), cell(fold(Num::max)), grid.columns());
        for row in low / columns..=high / columns {
            for cell in row * columns + low % columns..=row * columns + high % columns {
                let center = grid.center(cell, Num::ZERO);
                if self.holds([center.x, center.z], lengthen, inset) {
                    mark(cell);
                }
            }
        }
    }

    /// The deck's surface's height over `point`, `[x, z]`: its first end's before it, its last
    /// end's past it, and between them the line from one to the other, as the plane through its
    /// corners gives it (`Bridge::getBridgeHeight`).
    pub(crate) fn height_at(&self, point: [Num; 2]) -> Num {
        let [along, _] = self.place(point);
        let along = along.clamp(Num::ZERO, self.length);
        let [first, last] = self.heights;
        let rise = (last - first)
            .checked_mul_div(along, self.length, Rounding::NearestEven)
            .expect("a rise along a deck within the world's bound fits");
        first + rise
    }

    /// The corners of its surface, each at its end's height, in turn about it from its first
    /// end's left: a parallelogram, as a deck rises along its length alone.
    pub fn surface(&self) -> [Vec3; 4] {
        let [first, last] = self.heights;
        let [start_left, end_left, end_right, start_right] =
            self.corners(Num::ZERO, self.half_width);
        let at = |[x, z]: [Num; 2], height| Vec3::new(x, height, z);
        [
            at(start_left, first),
            at(end_left, last),
            at(end_right, last),
            at(start_right, first),
        ]
    }

    /// Whether the two decks share more than an edge, by the axes of their sides.
    pub fn overlaps(&self, other: &Self) -> bool {
        let ours = self.corners(Num::ZERO, self.half_width);
        let theirs = other.corners(Num::ZERO, other.half_width);
        let axes = [self, other].map(|deck| [deck.axis, deck.across()]);
        let span = |corners: &[[Num; 2]; 4], axis: Vec3| {
            let along = corners.map(|[x, z]| Vec3::new(x, Num::ZERO, z).dot(axis));
            let low = along.into_iter().min().expect("four corners");
            let high = along.into_iter().max().expect("four corners");
            [low, high]
        };
        axes.into_iter().flatten().all(|axis| {
            let [ours, theirs] = [span(&ours, axis), span(&theirs, axis)];
            ours[0] < theirs[1] && theirs[0] < ours[1]
        })
    }

    /// The unit vector across the deck, to the left of its axis.
    fn across(&self) -> Vec3 {
        Vec3::new(-self.axis.z, Num::ZERO, self.axis.x)
    }

    /// The corners of the deck lengthened by `lengthen` at each end, `half` wide each side of its
    /// axis, in turn about it.
    fn corners(&self, lengthen: Num, half: Num) -> [[Num; 2]; 4] {
        let start = self.from - self.axis * lengthen;
        let end = self.from + self.axis * (self.length + lengthen);
        let side = self.across() * half;
        [start + side, end + side, end - side, start - side].map(|corner| [corner.x, corner.z])
    }
}

#[cfg(test)]
mod tests;
