use campfire_values::{FilterData, TagFilterData};
use serde::{Deserialize, Serialize};

/// One of a unit type's `vision.spies`: while its unit lives and its tags pass `requires`, all of
/// them when absent, its team sees what each living unit of another team that `on` selects sees,
/// by how its team regards that unit's (04-capabilities/vision.md, A type may spy).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpyData {
    pub on: FilterData,
    #[serde(default)]
    pub requires: TagFilterData,
}
