use campfire_geometry::{Bounds, Metric, Polygon};
use campfire_units::MapPoint;
use serde::{Deserialize, Serialize};

/// A region of the map: the simple polygon on the ground plane through its points, in order, as
/// a map editor draws a trigger area (`PolygonTrigger`) (04-capabilities/00-overview.md, A
/// marker's region is a polygon).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RegionData(pub Vec<MapPoint>);

impl RegionData {
    /// The polygon it gives, when its points fit `metric`, lie within `bounds` and make a simple
    /// polygon.
    pub fn region(&self, metric: Metric, bounds: Bounds) -> Option<Polygon> {
        let mut plane = Vec::with_capacity(self.0.len());
        for point in &self.0 {
            let at = point.place(metric, bounds).ok()?;
            plane.push([at.x, at.z]);
        }
        Polygon::new(plane).ok()
    }
}

#[cfg(test)]
mod tests;
