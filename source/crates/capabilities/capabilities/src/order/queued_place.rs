use campfire_geometry::GridReach;
use campfire_units::GroundPoint;

/// The place of a mode's build as its call queues it: a point, or the search of the nearest point
/// round one where the build passes its placement, which each builder runs as it takes the order
/// (04-capabilities/control.md, A mode orders units as their owner does).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QueuedPlace {
    At(GroundPoint),
    Near { near: GroundPoint, reach: GridReach },
}
