use std::collections::BTreeMap;
use std::num::NonZeroU32;

use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use serde::{Deserialize, Serialize};

/// The mode's `[limits]`: each key a unit type's `limit` names, with the most units of its types
/// a player holds (04-capabilities/production.md, A type may be limited).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ModeLimitsData(pub BTreeMap<DeclaredName, LimitData>);

/// The most units of a key a player holds: a `count`, or the value the session picks of the
/// mode's `option`, of which 0 holds none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum LimitData {
    Count(NonZeroU32),
    Option(DeclaredName),
}

impl DataSection for ModeLimitsData {
    const TABLE: DataTable = DataTable::new("The mode's `[limits]`");
}

impl Section for ModeLimitsData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "limits";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests;
