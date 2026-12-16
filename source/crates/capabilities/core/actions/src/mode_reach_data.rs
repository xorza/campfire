use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

use crate::reach_from::ReachFrom;

/// The mode's `[reach]`: what each body's reach is measured from
/// (04-capabilities/combat.md, A range may run between bounding circles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeReachData {
    pub from: ReachFrom,
}

/// The mode's `[reach]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeReachPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<ReachFrom>,
}

impl Patched for ModeReachData {
    type Patch = ModeReachPatch;

    fn from_patch(patch: ModeReachPatch) -> Result<Self, PatchError> {
        Ok(Self {
            from: patch.from.ok_or(PatchError::Missing("from"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeReachData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeReachData {
    const TABLE: DataTable = DataTable::new("The mode's `[reach]`");
}

impl Section for ModeReachData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "reach";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
