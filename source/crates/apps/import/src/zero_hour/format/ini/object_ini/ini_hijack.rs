use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `ConvertToHijackedVehicleCrateCollide`, as its lines write it: the kinds an object
/// it takes must be of, `RequiredKindOf`, and must not, `ForbiddenKindOf`, each none by default
/// (`CrateCollide::isValidToExecute`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IniHijack {
    pub(crate) required: KindMask,
    pub(crate) forbidden: KindMask,
}

impl IniHijack {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "requiredkindof" => self.required.set_by(at)?,
            "forbiddenkindof" => self.forbidden.set_by(at)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
