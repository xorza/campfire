use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Serialize};

/// A unit type's `driven` section, which makes each of its units tied to a maker of a `drive` go
/// where its maker is moved, from `delay_ms` after its spawn on, as the Particle Cannon's beam
/// stands while it travels from orbit (04-capabilities/production.md, A tied unit may be driven).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrivenData {
    #[serde(default)]
    pub delay_ms: u64,
}

impl DataSection for DrivenData {
    const TABLE: DataTable = DataTable::new("A unit type's `driven`");
}

impl Section for DrivenData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "driven";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
