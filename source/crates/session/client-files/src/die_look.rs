use campfire_common::DeclaredName;
use campfire_values::TagFilterData;
use serde::{Deserialize, Serialize};

use crate::wreck::WreckList;

/// What a death of some kinds plays as it starts, beside its way's look: the death kinds it
/// plays for, `deaths`, every kind when empty; the test its unit's tags pass as it died, `when`;
/// and one of its effect lists and one of its wreck lists, each drawn at random, as Zero Hour's
/// `FXListDie`, `InstantDeathBehavior` and `CreateObjectDie` play theirs as their `DieMuxData`
/// admits the death (02-engine-core.md, A death plays by its kind).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DieLook {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deaths: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<TagFilterData>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<DeclaredName>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wrecks: Vec<WreckList>,
}
