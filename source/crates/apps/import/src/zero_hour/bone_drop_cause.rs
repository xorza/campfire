use campfire_common::EnumAll;
use serde::{Deserialize, Serialize};

/// Why the import drops what a unit type reads of its model's bones, its turret's pivots, its
/// barrels, its track's width and production's points, or the models it carries (09-zero-hour.md,
/// A fault of one object drops its part).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, EnumAll, Serialize, Deserialize)]
pub enum BoneDropCause {
    /// A pivot or a barrel, times its object's scale, lies past the bound of the engine's frame
    /// of a unit, or a barrel's way is no number the engine holds.
    Bound,
}
