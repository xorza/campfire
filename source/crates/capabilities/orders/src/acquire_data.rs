use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, Status};
use campfire_script::{DataSection, DataTable};
use campfire_values::{FilterData, TagFilterData};
use serde::{Deserialize, Deserializer, Serialize};

/// A unit type's idle scan as its `acquire` section declares it: how often, in milliseconds, a
/// unit of it that stands idle looks for a target, the units it may take, which any one of the
/// filters selects, and the tags an idle unit's own pass to scan, all of them when absent
/// (04-capabilities/control.md, An idle unit scans for a target, as its type declares;
/// 04-capabilities/control.md, A hiding unit scans as its type allows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AcquireData {
    pub scan_ms: u64,
    pub targets: Vec<FilterData>,
    pub requires: TagFilterData,
}

/// A unit type's `acquire` as a tool writes it in part, over the defaults it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcquirePatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub targets: Option<Vec<FilterData>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires: Option<TagFilterData>,
}

impl Patched for AcquireData {
    type Patch = AcquirePatch;

    fn from_patch(patch: AcquirePatch) -> Result<Self, PatchError> {
        Ok(Self {
            scan_ms: patch.scan_ms.ok_or(PatchError::Missing("scan_ms"))?,
            targets: patch.targets.ok_or(PatchError::Missing("targets"))?,
            requires: patch.requires.unwrap_or_default(),
        })
    }
}

impl<'de> Deserialize<'de> for AcquireData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for AcquireData {
    const TABLE: DataTable = DataTable::new("A unit type's `acquire`");
}

impl Section for AcquireData {
    const TABLE: SectionTable = SectionTable::UnitType;
    const KEY: &'static str = "acquire";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
