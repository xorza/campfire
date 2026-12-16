use campfire_math::Vec3;
use campfire_units::Layer;

/// A planned route's waypoints, each with the layer of the leg that ends at it: a route across a
/// deck changes layer at the entries it keeps as waypoints (04-capabilities/navigation.md, A route
/// crosses at an entry). Kept by its planner's caller between routes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PlannedLegs {
    points: Vec<Vec3>,
    layers: Vec<Layer>,
}

impl PlannedLegs {
    pub(crate) fn clear(&mut self) {
        self.points.clear();
        self.layers.clear();
    }

    /// Adds `point`, the end of a leg on `layer`.
    pub(crate) fn push(&mut self, point: Vec3, layer: Layer) {
        self.points.push(point);
        self.layers.push(layer);
    }

    /// Moves its last waypoint to `point`, on its leg's layer.
    pub(crate) fn set_last(&mut self, point: Vec3) {
        *self.points.last_mut().expect("a waypoint to move") = point;
    }

    pub(crate) fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// Each waypoint's leg's layer.
    pub(crate) fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Whether its legs change layer.
    pub(crate) fn crosses(&self) -> bool {
        self.layers.windows(2).any(|pair| pair[0] != pair[1])
    }
}
