use campfire_common::DeclaredName;
use campfire_values::TagFilterData;
use serde::{Deserialize, Serialize};

/// An entry of the mode's `[combat] target_modifiers`: an attacker whose attack's target holds the
/// tags of `when` as it fires holds the modifier `modifier` until it fires at a target that does
/// not (projectiles-that-can-be-shot.md, An attacker may gain by its target's tags).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetModifierData {
    pub when: TagFilterData,
    pub modifier: DeclaredName,
}
