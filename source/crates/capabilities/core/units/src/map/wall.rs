use campfire_geometry::Polygon;

use crate::map::layer::Layer;
use crate::map::surface::Surface;

/// A wall of the map: on its layer, every cell whose center its area holds, edge included, lies
/// on its surface, blocked to every walker that moves on no such surface, as water is to a tank;
/// of no surface, blocked to every walker, as a cliff or the jungle's trees are
/// (04-capabilities/navigation.md, A walker moves on its surfaces).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wall {
    pub layer: Layer,
    pub surface: Option<Surface>,
    pub area: Polygon,
}
