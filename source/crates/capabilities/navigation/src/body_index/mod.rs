use std::cmp::Ordering;
use std::ops::{ControlFlow, Range};

use bevy_ecs::resource::Resource;
use bevy_ecs::world::World;
use campfire_declarations::Cache;
use campfire_geometry::{BodyGrid, Grid, Indexed, Placed, Shape};
use campfire_math::{Distance, Num, Vec3};
use campfire_sim::StableId;
use campfire_units::{Body, Layer};

use crate::body_index::opening::{BodyOpening, Passer};
use crate::body_layers::BodyLayers;
use crate::segment::Segment;
use crate::walker::Walker;

#[cfg(feature = "internals")]
pub(crate) mod bench;
pub(crate) mod opening;

/// Bodies that stand, in geometry's grid of bodies by the size of each, every layer's in one,
/// each with its layer and its opening as its key, so a query sees only the bodies its walker meets
/// (04-capabilities/navigation.md, The static index is geometry's body grid). As a resource it
/// holds the static bodies, those of the units that cannot walk: collision finds a
/// walker's static contacts in it, and the pathing grid the static bodies near one that changed.
/// Steering keeps another for the units that stand this tick. Derived from the bodies, not
/// state: it keeps what each change of them took away and put in, and builds its grid again.
#[derive(Resource, Debug, Default)]
pub(crate) struct BodyIndex {
    grid: BodyGrid<StaticKey, StableId>,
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

/// A unit's body as an index of bodies that stand sees it: its unit, place, shape and layers, and
/// which walkers pass through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedBody {
    pub id: StableId,
    pub position: Vec3,
    pub shape: Shape,
    pub layers: BodyLayers,
    pub opening: BodyOpening,
}

/// A body's key in the grid of bodies: what a walker reads of it to tell whether it meets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StaticKey {
    layers: BodyLayers,
    opening: BodyOpening,
}

/// The bodies a query of the index meets: those of `layer`, but the ones whose opening admits
/// `passer`. A layer alone meets each body on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Meets {
    layer: Layer,
    passer: Passer,
}

impl Meets {
    /// Whether it meets the body of `key`.
    fn key(self, key: StaticKey) -> bool {
        key.layers.holds(self.layer) && !key.opening.admits(self.passer)
    }
}

impl From<Layer> for Meets {
    fn from(layer: Layer) -> Self {
        Self {
            layer,
            passer: Passer::NONE,
        }
    }
}

impl From<Walker> for Meets {
    fn from(walker: Walker) -> Self {
        Self {
            layer: walker.layer,
            passer: walker.into(),
        }
    }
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
    const fn in_grid(&self) -> Indexed<StaticKey, StableId> {
        Indexed {
            id: self.id,
            key: self.key(),
            body: Placed::new(self.position, self.shape),
        }
    }

    /// The body the grid of bodies holds as `entry`.
    const fn of_grid(entry: &Indexed<StaticKey, StableId>) -> Self {
        Self {
            id: entry.id,
            position: entry.body.position,
            shape: entry.body.shape,
            layers: entry.key.layers,
            opening: entry.key.opening,
        }
    }

    /// The body `body` of unit `id`, standing at `position`, on its layer alone, which blocks every
    /// walker.
    pub fn of(id: StableId, position: Vec3, body: &Body) -> Self {
        Self {
            id,
            position,
            shape: body.shape(),
            layers: body.layer().into(),
            opening: BodyOpening::NONE,
        }
    }

    /// Whether `walker` meets it: the walker's layer is among its own, and its opening does not
    /// admit the walker.
    pub(crate) fn meets(&self, walker: Walker) -> bool {
        Meets::from(walker).key(self.key())
    }

    /// Its key in the grid of bodies.
    const fn key(&self) -> StaticKey {
        StaticKey {
            layers: self.layers,
            opening: self.opening,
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
        grid.body_spans_closer(self.placed(), reach, mark);
    }

    /// Its shape where it stands.
    pub(crate) const fn placed(&self) -> Placed {
        Placed::new(self.position, self.shape)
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

    /// Calls `visit` once with each body it `meets` whose bound's disc may come within `reach` of
    /// `point` on the ground plane: every such body that comes within `reach` of `point`, and some
    /// that do not, in no order a caller may rely on.
    pub(crate) fn near(
        &self,
        meets: impl Into<Meets>,
        point: Vec3,
        reach: Num,
        mut visit: impl FnMut(&IndexedBody),
    ) {
        let meets = meets.into();
        self.grid.visit_near(point, reach, |entry| {
            if meets.key(entry.key) {
                visit(&IndexedBody::of_grid(entry));
            }
            ControlFlow::Continue(())
        });
    }

    /// Whether `hit` holds of a body it `meets` whose bound's disc may come within `reach` of
    /// `point`, as `near` visits them, stopping at the first.
    pub(crate) fn any_near(
        &self,
        meets: impl Into<Meets>,
        point: Vec3,
        reach: Num,
        mut hit: impl FnMut(&IndexedBody) -> bool,
    ) -> bool {
        let meets = meets.into();
        let mut any = false;
        self.grid.visit_near(point, reach, |entry| {
            any = meets.key(entry.key) && hit(&IndexedBody::of_grid(entry));
            if any {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        any
    }

    /// Whether a body `walker` meets comes closer to `segment` than the walker's radius, exactly:
    /// whether the walker along it would overlap one.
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
        let reach = walker.radius;
        let (from, to) = (segment.start(), segment.end());
        let cost = self.grid.visit_along(from, to, reach.get(), |entry| {
            let body = IndexedBody::of_grid(entry);
            if body.meets(walker) && counts(&body) && body.comes_closer(segment, reach) {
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
        (self.added.iter())
            .any(|body| body.meets(walker) && body.comes_closer(segment, walker.radius))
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
