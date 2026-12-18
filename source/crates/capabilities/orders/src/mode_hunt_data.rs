use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[hunt]` (04-capabilities/control.md, A hunt seeks the nearest enemy anywhere): how
/// often, in milliseconds, a hunting unit with no target seeks one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeHuntData {
    pub scan_ms: u64,
}

/// The mode's `[hunt]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeHuntPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_ms: Option<u64>,
}

impl Patched for ModeHuntData {
    type Patch = ModeHuntPatch;

    fn from_patch(patch: ModeHuntPatch) -> Result<Self, PatchError> {
        Ok(Self {
            scan_ms: patch.scan_ms.ok_or(PatchError::Missing("scan_ms"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeHuntData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeHuntData {
    const TABLE: DataTable = DataTable::new("The mode's `[hunt]`");
}

impl Section for ModeHuntData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "hunt";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
