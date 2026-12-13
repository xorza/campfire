use campfire_common::DeclaredName;
use campfire_values::Stat;
use serde::{Deserialize, Serialize};

/// The mode's `[combat] damage_scale`: the stat that scales the damage its unit takes past its
/// armor, by one plus its value, and the damage kinds it spares (04-capabilities/combat.md, A stat
/// scales the damage a unit takes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageScaleData {
    pub stat: Stat,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spares: Vec<DeclaredName>,
}
