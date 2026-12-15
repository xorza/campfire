use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Serialize};

/// A unit type's `undying`: the least life a damage leaves its unit, above 0, and the damage kinds
/// that take it through that floor, as Zero Hour's `HighlanderBody` keeps 1 health against all
/// but `UNRESISTABLE` damage (04-capabilities/combat.md, A type may be undying).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UndyingData {
    pub floor: Num,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lethal: Vec<DeclaredName>,
}

impl DataSection for UndyingData {
    const TABLE: DataTable = DataTable::new("A unit type's `undying`");
}

impl Section for UndyingData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "undying";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
