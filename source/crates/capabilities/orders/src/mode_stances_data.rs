use std::collections::BTreeMap;

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use serde::Deserialize;

use crate::stance_data::StanceData;

/// The mode's `[stances]`, by name (04-capabilities/control.md, A unit may hold a stance).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct ModeStancesData(pub BTreeMap<DeclaredName, StanceData>);

impl Section for ModeStancesData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "stances";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
