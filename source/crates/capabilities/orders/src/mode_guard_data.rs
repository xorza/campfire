use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[guard]` (04-capabilities/control.md, The mode's `[guard]` gives its numbers): the
/// inner and outer ranges of a guard as ratios of its unit's sight, how long, in milliseconds, it
/// chases a target out of the inner range, and how often it scans at its point and on its way back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeGuardData {
    pub inner: Num,
    pub outer: Num,
    pub chase_ms: u64,
    pub scan_ms: u64,
    pub return_scan_ms: u64,
}

/// The mode's `[guard]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeGuardPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<Num>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outer: Option<Num>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chase_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scan_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_scan_ms: Option<u64>,
}

impl Patched for ModeGuardData {
    type Patch = ModeGuardPatch;

    fn from_patch(patch: ModeGuardPatch) -> Result<Self, PatchError> {
        Ok(Self {
            inner: patch.inner.ok_or(PatchError::Missing("inner"))?,
            outer: patch.outer.ok_or(PatchError::Missing("outer"))?,
            chase_ms: patch.chase_ms.ok_or(PatchError::Missing("chase_ms"))?,
            scan_ms: patch.scan_ms.ok_or(PatchError::Missing("scan_ms"))?,
            return_scan_ms: patch
                .return_scan_ms
                .ok_or(PatchError::Missing("return_scan_ms"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeGuardData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeGuardData {
    const TABLE: DataTable = DataTable::new("The mode's `[guard]`");
}

impl Section for ModeGuardData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "guard";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
