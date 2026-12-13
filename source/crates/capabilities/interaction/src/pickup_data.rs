use campfire_common::DeclaredName;
use campfire_declarations::{Section, SectionTable};
use campfire_math::Distance;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use campfire_values::FilterData;
use serde::{Deserialize, Serialize};

/// A unit type's `pickup` section, which makes its units pickups: the first unit of a player
/// whose body comes within `radius` of one, on its layer, and that `takers` selects, by how the
/// pickup's team regards the unit's and its tags, all of them when absent, takes it, running an
/// action of its package of the `pickup` kind at it (04-capabilities/interaction.md, A pickup goes
/// to the first unit that touches it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PickupData {
    pub action: DeclaredName,
    #[serde(default = "FilterData::all")]
    pub takers: FilterData,
    pub radius: Distance,
}

impl DataSection for PickupData {
    const TABLE: DataTable = DataTable::new("A unit type's `pickup`");
}

impl Section for PickupData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "pickup";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
