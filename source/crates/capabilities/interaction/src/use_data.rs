use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{FilterData, TagFilterData};
use serde::{Deserialize, Serialize};

/// A unit type's `use` section, which makes its units objects others use: an action of its
/// package of the `use` kind, which a user's use slot runs at it, the units that may use it, by
/// their relation to it and their tags, all of them when absent, and the tags its unit holds
/// while it may be used, always when absent (04-capabilities/interaction.md, A use may need its
/// object's tags).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UseData {
    pub action: DeclaredName,
    #[serde(default = "FilterData::all")]
    pub users: FilterData,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<TagFilterData>,
}

impl DataSection for UseData {
    const TABLE: DataTable = DataTable::new("A unit type's `use`");
}

impl Section for UseData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "use";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
