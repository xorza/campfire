use campfire_common::PlayerSlot;
use campfire_values::UnitType;
use serde::{Deserialize, Serialize};

/// Who dealt the last damage a unit took: the player of the side it was dealt for, none for a side
/// of no player or no side, and the type of the unit it was from, none for one of no unit or of one
/// gone as it struck; neither before any damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastDamage {
    pub player: Option<PlayerSlot>,
    pub unit_type: Option<UnitType>,
}
