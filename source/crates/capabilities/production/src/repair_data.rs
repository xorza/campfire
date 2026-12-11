use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::{FilterData, Share};
use serde::{Deserialize, Serialize};

/// A unit type's `repair` section, which makes its units repair (04-capabilities/production.md,
/// Repair is a builder's own): the share of its target's most life it heals a second, the units it
/// repairs, those any of its filters selects by how its team regards theirs and their tags, how
/// near it comes to its target's body, from its own, and its search as it stands idle, none when
/// absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairData {
    pub share: Share,
    pub targets: Vec<FilterData>,
    pub reach: Distance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<RepairIdleData>,
}

/// A repairer's search as it stands idle (04-capabilities/production.md, An idle builder repairs):
/// after `ms` milliseconds idle, the nearest hurt unit of its own player its repair takes within
/// `range` meters of it, between centers on the ground, and again each `ms` it finds none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairIdleData {
    pub ms: u32,
    pub range: Distance,
}

impl DataSection for RepairData {
    const TABLE: DataTable = DataTable::new("A unit type's `repair`");
}

impl Section for RepairData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "repair";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
