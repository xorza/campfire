use campfire_declarations::{PatchError, Patched, Section, SectionTable};
use campfire_math::Num;
use campfire_script::{ApiVersion, DataSection, DataTable, Status};
use serde::{Deserialize, Deserializer, Serialize};

/// The mode's `[target_priority]` (04-capabilities/control.md, A unit may rank its targets by a set
/// of priorities): the distance that takes a point off a target's priority, above 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ModePriorityData {
    pub step: Num,
}

/// The mode's `[target_priority]` as a tool writes it in part, over the rules package's it lies
/// on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModePriorityPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<Num>,
}

impl Patched for ModePriorityData {
    type Patch = ModePriorityPatch;

    fn from_patch(patch: ModePriorityPatch) -> Result<Self, PatchError> {
        let step = patch.step.ok_or(PatchError::Missing("step"))?;
        if step <= Num::ZERO {
            return Err(PatchError::Refused("a priority's step is above 0"));
        }
        Ok(Self { step })
    }
}

impl<'de> Deserialize<'de> for ModePriorityData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::read_patch(deserializer)
    }
}

impl DataSection for ModePriorityData {
    const TABLE: DataTable = DataTable::new("The mode's `[target_priority]`");
}

impl Section for ModePriorityData {
    const TABLE: SectionTable = SectionTable::Mode;
    const KEY: &'static str = "target_priority";
    const STATUS: Status = Status::Runs(ApiVersion::FIRST);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_above_0() {
        let of = |step| ModePriorityData::from_patch(ModePriorityPatch { step });
        assert_eq!(
            of(Some(Num::int(100))),
            Ok(ModePriorityData {
                step: Num::int(100)
            })
        );
        assert_eq!(
            [of(Some(Num::ZERO)), of(Some(-Num::ONE))],
            [const { Err(PatchError::Refused("a priority's step is above 0")) }; 2]
        );
        assert_eq!(of(None), Err(PatchError::Missing("step")));
    }
}
