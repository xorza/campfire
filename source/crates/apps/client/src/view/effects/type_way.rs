use campfire_combat::DeathWayId;
use campfire_values::UnitType;

/// A way of a type's death: the type, and the way's place among its ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TypeWay {
    pub(crate) unit_type: UnitType,
    pub(crate) way: DeathWayId,
}
