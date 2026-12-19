use campfire_common::DeclaredName;
use campfire_script::{DataSection, DataTable};
use campfire_values::Relation;
use serde::{Deserialize, Serialize};

/// A pair of the mode's teams as its `[[relations]]` declare them: how the first regards the
/// second and, unless `back` says otherwise, the second the first, and, friends, whether they share
/// vision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RelationData {
    pub teams: [DeclaredName; 2],
    pub relation: Relation,
    /// How the second regards the first. Absent: as the first the second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back: Option<Relation>,
    /// Absent: on.
    #[serde(default = "RelationData::is_vision_on")]
    pub vision: bool,
}

impl RelationData {
    const fn is_vision_on() -> bool {
        true
    }
}

impl DataSection for RelationData {
    const TABLE: DataTable = DataTable::new("A pair of teams, `[[relations]]`");
}
