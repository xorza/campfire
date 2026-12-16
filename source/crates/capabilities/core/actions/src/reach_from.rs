use campfire_geometry::{Placed, Radius, Shape};
use serde::{Deserialize, Serialize};

/// What a reach is measured from on each body, as the mode's `[reach]` names it
/// (04-capabilities/combat.md, A range may run between bounding circles): its edge, a box's from
/// its box, or its bounding circle, the least circle round its position that holds it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReachFrom {
    #[default]
    Edge,
    BoundingCircle,
}

impl ReachFrom {
    /// `body` as a reach is measured from it: itself from its edge, or its bounding circle.
    pub const fn measured(self, body: Placed) -> Placed {
        match (self, body.shape) {
            (Self::Edge, _) | (Self::BoundingCircle, Shape::Circle(_)) => body,
            (Self::BoundingCircle, Shape::Box(shape)) => {
                let radius = Radius::new(shape.bound()).expect("a box's bound is a radius");
                Placed::new(body.position, Shape::Circle(radius))
            }
        }
    }
}
