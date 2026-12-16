use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use serde::{Deserialize, Serialize};

/// A unit type's `rebuild`: `delay_ms` after its unit spawns, its `builder`, a unit type of its
/// package, spawns for its player at its place, places a site of `unit_type` there, at its facing,
/// for nothing and with no check of the place, and builds it by its own build of that type; a
/// builder that dies comes back `delay_ms` later to the site, a site that dies takes its builder
/// and starts the wait again, and a site that completes takes the unit and its builder out of the
/// match, as Zero Hour's `RebuildHoleBehavior` rebuilds a GLA building from its hole
/// (04-capabilities/production.md, A hole rebuilds its building).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RebuildData {
    pub unit_type: DeclaredName,
    pub builder: DeclaredName,
    pub delay_ms: u32,
}

impl DataSection for RebuildData {
    const TABLE: DataTable = DataTable::new("A unit type's `rebuild`");
}

impl Section for RebuildData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "rebuild";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
