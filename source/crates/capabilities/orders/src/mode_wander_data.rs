use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

use crate::wander_range::WanderRange;

/// The mode's `[wander]` (04-capabilities/control.md, A wander may be ordered about a place): the
/// ranges an ordered wanderer draws each walk's offset from the place it wanders about from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeWanderData {
    pub x: WanderRange,
    pub z: WanderRange,
}

/// The mode's `[wander]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeWanderPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<WanderRange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<WanderRange>,
}

impl Patched for ModeWanderData {
    type Patch = ModeWanderPatch;

    fn from_patch(patch: ModeWanderPatch) -> Result<Self, PatchError> {
        Ok(Self {
            x: patch.x.ok_or(PatchError::Missing("x"))?,
            z: patch.z.ok_or(PatchError::Missing("z"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeWanderData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeWanderData {
    const TABLE: DataTable = DataTable::new("The mode's `[wander]`");
}

impl Section for ModeWanderData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "wander";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
