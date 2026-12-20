use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[group_offset]` (04-capabilities/navigation.md, A group's offset reaches a few of
/// its unit's radii): how many of its body's radii the offset from its group's center that a unit
/// of a group's move or waypoint keeps at the goal reaches at most.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ModeGroupOffsetData {
    pub radii: u8,
}

/// The mode's `[group_offset]` as a tool writes it in part, over the rules package's it lies on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModeGroupOffsetPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radii: Option<u8>,
}

impl Patched for ModeGroupOffsetData {
    type Patch = ModeGroupOffsetPatch;

    fn from_patch(patch: ModeGroupOffsetPatch) -> Result<Self, PatchError> {
        Ok(Self {
            radii: patch.radii.ok_or(PatchError::Missing("radii"))?,
        })
    }
}

impl<'de> Deserialize<'de> for ModeGroupOffsetData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModeGroupOffsetData {
    const TABLE: DataTable = DataTable::new("The mode's `[group_offset]`");
}

impl Section for ModeGroupOffsetData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "group_offset";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}
