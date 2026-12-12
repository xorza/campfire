use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `crush` section, which makes its units crushers: while one walks, it drives
/// through each unit `crushes` selects, by how its team regards the unit's and the unit's tags, and
/// runs an action of its package of the `crush` kind at each it drives over
/// (04-capabilities/navigation.md, A type may crush; 04-capabilities/navigation.md, A crush is the
/// crusher's action).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrushData {
    pub crushes: FilterData,
    pub action: DeclaredName,
}

impl DataSection for CrushData {
    const TABLE: DataTable = DataTable::new("A unit type's `crush`");
}

impl Section for CrushData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "crush";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
