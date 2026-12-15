use campfire_common::DeclaredName;
use campfire_math::{Distance, Num};
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

/// A run's `open`: before its aircraft are laid, the point it flies to moves to where a unit of
/// `unit_type`, of the action's package, may stand, when that lies within `within` meters of it on
/// the ground, as `OCLAdjustPositionToPassable` moves a power's aim before its transports set out
/// (04-capabilities/airfields.md, A run's aim may move to open ground).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunOpenData {
    pub within: Num,
    pub unit_type: DeclaredName,
}

/// A listed run's open ground: the type whose walker stands there, and the farthest its aim moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunOpen {
    pub(crate) unit_type: UnitType,
    pub(crate) within: Distance,
}
