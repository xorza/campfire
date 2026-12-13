use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[scatter]` (04-capabilities/control.md, Scatter steps each unit away from the
/// group's center): how many of its body's radii each unit of a scatter steps away from its group's
/// center.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeScatterData {
    pub radii: u8,
}

/// The mode's `[scatter]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeScatterPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radii: Option<u8>,
}

impl Patched for ModeScatterData {
    type Patch = ModeScatterPatch;

    fn from_patch(patch: ModeScatterPatch) -> Result<Self, PatchError> {
        Ok(Self {
            radii: patch.radii.ok_or(PatchError::Missing("radii"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeScatterData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeScatterData {
    const TABLE: DataTable = DataTable::new("The mode's `[scatter]`");
}

impl Section for ModeScatterData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "scatter";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
