use std::num::NonZeroU8;

use campfire_common::DeclaredName;
use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[beacons]` (04-capabilities/control.md, Beacons): the unit type a player's beacon
/// is, and the most beacons a player holds at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeBeaconData {
    pub unit: DeclaredName,
    pub most: NonZeroU8,
}

/// The mode's `[beacons]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeBeaconPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<DeclaredName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub most: Option<NonZeroU8>,
}

impl Patched for ModeBeaconData {
    type Patch = ModeBeaconPatch;

    fn from_patch(patch: ModeBeaconPatch) -> Result<Self, PatchError> {
        Ok(Self {
            unit: patch.unit.ok_or(PatchError::Missing("unit"))?,
            most: patch.most.ok_or(PatchError::Missing("most"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeBeaconData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeBeaconData {
    const TABLE: DataTable = DataTable::new("The mode's `[beacons]`");
}

impl Section for ModeBeaconData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "beacons";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
