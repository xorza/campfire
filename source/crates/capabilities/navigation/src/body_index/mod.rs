use std::cmp::Ordering;
use std::ops::{ControlFlow, Range};

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::{BodyGrid, Grid, Indexed, Placed, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::{Body, Layer};

use crate::segment::Segment;
use crate::walker::Walker;

#[cfg(feature = "internals")]
pub(crate) mod bench;

/// Bodies that stand, in geometry's grid of bodies by the size of each, every layer's in one,
/// each with its layer as its key, so a query sees only the bodies of its layer
/// (04-capabilities/navigation.md, The static index is geometry's body grid). As a resource it
/// holds the static bodies, those of the living units that cannot walk: collision finds a
/// walker's static contacts in it, and the pathing grid the static bodies near one that changed.
/// Steering keeps another for the units that stand this tick. Derived from the bodies, not
/// state: it keeps what each change of them took away and put in, and builds its grid again.
#[derive(Resource, Debug, Default)]
pub(crate) struct BodyIndex {
    grid: BodyGrid<Layer, StableId>,
    /// The bodies, by stable id.
    bodies: Vec<IndexedBody>,
    /// The bodies the last update took away, and those it put in, by stable id: a body that
    /// changed is in both.
    removed: Vec<IndexedBody>,
    added: Vec<IndexedBody>,
    /// Whether an update filled it: a new index's first is no change of the bodies, which stood
    /// there before it, as after a restore.
    filled: bool,
}

/// A unit's body as an index of bodies that stand sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedBody {
    pub id: StableId,
    pub position: Vec3,
    pub shape: Shape,
    pub layer: Layer,
}

/// What a test of a line found, and what it cost: the rows of the index it searched and the
/// bodies it tested, which a planner counts as its work.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineTest {
    pub(crate) blocked: bool,
    pub(crate) work: u32,
}

impl IndexedBody {
    /// The body as the grid of bodies holds it.
    const fn in_grid(&self) -> Indexed<Layer, StableId> {
        Indexed {
            id: self.id,
            key: self.layer,
            body: Placed::new(self.position, self.shape),
        }
    }

    /// The body the grid of bodies holds as `entry`.
    const fn of_grid(entry: &Indexed<Layer, StableId>) -> Self {
        Self {
            id: entry.id,
            position: entry.body.position,
            shape: entry.body.shape,
            layer: entry.key,
        }
    }

    /// The body `body` of unit `id`, standing at `position`.
    pub const fn of(id: StableId, position: Vec3, body: &Body) -> Self {
        Self {
            id,
            position,
            shape: body.shape(),
            layer: body.layer(),
        }
    }

    /// Whether `segment` comes closer than `reach` to the body: a walker of that radius along
    /// it would overlap it. Touching is not closer.
    pub(crate) fn comes_closer(&self, segment: Segment, reach: Distance) -> bool {
        Placed::new(self.position, self.shape).comes_closer(segment.start(), segment.end(), reach)
    }

    /// Whether the insides of the body and of `other` share a point: touching is not overlap.
    pub(crate) fn overlaps(&self, other: Placed) -> bool {
        Placed::new(self.position, self.shape).overlaps(other)
    }

    /// Calls `mark` with each row's run of the cells of `grid` whose centers come closer than
    /// `reach` to the body, as a walker of that radius may not stand in them. Rows in order.
    pub(crate) fn spans_closer(&self, grid: &Grid, reach: Num, mark: impl FnMut(Range<usize>)) {
        match &self.shape {
            Shape::Circle(radius) => grid.spans_closer(self.position, reach + radius.get(), mark),
            Shape::Box(body) => grid.box_spans_closer(self.position, body, reach, mark),
        }
    }
}

impl BodyIndex {
    /// Makes `bodies`, sorted by stable id, the index's bodies; whether they changed. The
    /// bodies the change took away and put in stay for `removed` and `added`.
    pub(crate) fn update(&mut self, bodies: &[IndexedBody]) -> bool {
        debug_assert!(bodies.is_sorted_by_key(|body| body.id));
        self.filled = true;
        self.removed.clear();
        self.added.clear();
        if self.bodies == bodies {
            return false;
        }
        let (mut old, mut new) = (0, 0);
        loop {
            match (self.bodies.get(old), bodies.get(new)) {
                (Some(&was), Some(&is)) => match was.id.cmp(&is.id) {
                    Ordering::Less => {
                        self.removed.push(was);
                        old += 1;
                    }
                    Ordering::Greater => {
                        self.added.push(is);
                        new += 1;
                    }
                    Ordering::Equal => {
                        if was != is {
                            self.removed.push(was);
                            self.added.push(is);
                        }
                        old += 1;
                        new += 1;
                    }
                },
                (Some(&was), None) => {
                    self.removed.push(was);
                    old += 1;
                }
                (None, Some(&is)) => {
                    self.added.push(is);
                    new += 1;
                }
                (None, None) => break,
            }
        }
        self.bodies.clear();
        self.bodies.extend_from_slice(bodies);
        self.grid.rebuild(bodies.iter().map(IndexedBody::in_grid));
        true
    }

    /// Whether an update filled it.
    pub(crate) const fn is_filled(&self) -> bool {
        self.filled
    }

    pub(crate) const fn removed(&self) -> &[IndexedBody] {
        self.removed.as_slice()
    }

    pub(crate) const fn added(&self) -> &[IndexedBody] {
        self.added.as_slice()
    }

    /// How many static bodies the index holds.
    pub(crate) const fn len(&self) -> usize {
        self.bodies.len()
    }

    /// Calls `visit` once with each body of `layer` whose bound's disc may come within `reach`
    /// of `point` on the ground plane: every body of the layer that comes within `reach` of
    /// `point`, and some that do not, in no order a caller may rely on.
    pub(crate) fn near(
        &self,
        layer: Layer,
        point: Vec3,
        reach: Num,
        mut visit: impl FnMut(&IndexedBody),
    ) {
        self.grid.visit_near(point, reach, |entry| {
            if entry.key == layer {
                visit(&IndexedBody::of_grid(entry));
            }
            ControlFlow::Continue(())
        });
    }

    /// Whether `hit` holds of a body of `layer` whose bound's disc may come within `reach` of
    /// `point`, as `near` visits them, stopping at the first.
    pub(crate) fn any_near(
        &self,
        layer: Layer,
        point: Vec3,
        reach: Num,
        mut hit: impl FnMut(&IndexedBody) -> bool,
    ) -> bool {
        let mut any = false;
        self.grid.visit_near(point, reach, |entry| {
            any = entry.key == layer && hit(&IndexedBody::of_grid(entry));
            if any {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        any
    }

    /// Whether a body of `walker`'s layer comes closer to `segment` than the walker's radius,
    /// exactly: whether the walker along it would overlap one.
    pub(crate) fn blocks(&self, segment: Segment, walker: Walker) -> bool {
        self.blocks_where(segment, walker, |_| true).blocked
    }

    /// Whether a body that `counts` blocks `walker` along `segment`, as `blocks` says of every
    /// body, and what the test cost: it searches the rows of the index the segment crosses, each
    /// over the columns its part there spans, so a line across the map costs by its length.
    pub(crate) fn blocks_where(
        &self,
        segment: Segment,
        walker: Walker,
        counts: impl Fn(&IndexedBody) -> bool,
    ) -> LineTest {
        // A walker of a negative radius comes closer to nothing.
        let Some(reach) = Distance::new(walker.radius) else {
            return LineTest {
                blocked: false,
                work: 0,
            };
        };
        let (from, to) = (segment.start(), segment.end());
        let cost = self.grid.visit_along(from, to, walker.radius, |entry| {
            let body = IndexedBody::of_grid(entry);
            if body.layer == walker.layer && counts(&body) && body.comes_closer(segment, reach) {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        LineTest {
            blocked: cost.broke,
            work: cost.rows.saturating_add(cost.bodies),
        }
    }

    /// Whether a body the last update put in blocks `walker` along `segment`, as `blocks` says:
    /// a test of those bodies alone, which are few.
    pub(crate) fn added_blocks(&self, segment: Segment, walker: Walker) -> bool {
        Distance::new(walker.radius).is_some_and(|reach| {
            (self.added.iter())
                .any(|body| body.layer == walker.layer && body.comes_closer(segment, reach))
        })
    }
}

impl Cache for BodyIndex {
    fn installed(_: &World) -> Option<Self> {
        Some(Self::default())
    }

    /// As the install put it in, its buffers kept.
    fn clear(&mut self) {
        self.grid.rebuild([]);
        self.bodies.clear();
        self.removed.clear();
        self.added.clear();
        self.filled = false;
    }
}

#[cfg(test)]
mod tests;
