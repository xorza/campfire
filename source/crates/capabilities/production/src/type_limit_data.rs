use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use serde::{Deserialize, Serialize};

/// A unit type's `limit`: the key of the mode's `[limits]` that counts its units, of which its
/// player holds at most the key's count (04-capabilities/production.md, A type may be limited).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TypeLimitData(pub DeclaredName);

impl DataSection for TypeLimitData {
    const TABLE: DataTable = DataTable::new("A unit type's `limit`");
}

impl Section for TypeLimitData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "limit";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
