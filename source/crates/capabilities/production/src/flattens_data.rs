use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Serialize};

/// A unit type's `flattens`, which makes each site of it, as it is placed, flatten the ground
/// under its body (04-capabilities/00-overview.md, A building flattens the ground under it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct FlattensData(pub bool);

impl DataSection for FlattensData {
    const TABLE: DataTable = DataTable::new("A unit type's `flattens`");
}

impl Section for FlattensData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "flattens";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
