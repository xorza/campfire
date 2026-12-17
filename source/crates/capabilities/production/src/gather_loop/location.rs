use campfire_math::Vec3;
use campfire_sim::StableId;
use campfire_units::{Body, WalkGoal, WalkReadOnlyItem};

use crate::gather_loop::step::Step;

/// A unit the loop goes to: where it stands, its body, and the dock it lies in, which a worker
/// walks into, none for a place it walks to (04-capabilities/production.md, A dock may drive its
/// gatherer through).
#[derive(Debug, Clone, Copy)]
pub(super) struct LoopTarget {
    pub position: Vec3,
    pub(super) body: Option<Body>,
    pub(super) into: Option<StableId>,
}

impl LoopTarget {
    /// A place a worker walks to: `position`, of `body`.
    pub(super) const fn place(position: Vec3, body: Option<Body>) -> Self {
        Self {
            position,
            body,
            into: None,
        }
    }

    /// The squared distance on the ground plane from `from` to the point of the location's body
    /// nearest it, as `Shape::nearest_point` rounds it, in squared bits.
    pub(super) fn distance_from(self, from: Vec3) -> u128 {
        let near = Body::shape_of(self.body.as_ref()).nearest_point(self.position, from);
        from.ground_offset(near).length_squared_bits()
    }

    /// Walks a worker at `from`, whose walk is given, to its point nearest it, into its dock for
    /// one in a dock, or stops it when it arrived short of that point.
    pub(super) fn walk_from(self, from: Vec3, walk: Option<&WalkReadOnlyItem<'_, '_>>) -> Step {
        let to = Body::shape_of(self.body.as_ref()).nearest_point(self.position, from);
        if walk.is_none_or(|walk| walk.gives_up(to)) {
            return Step::Stop;
        }
        Step::Walk(match self.into {
            Some(unit) => WalkGoal::Into { unit, at: to },
            None => WalkGoal::Point(to),
        })
    }
}
