use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagList, IniLine};
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `StealthDetectorUpdate`, as its lines write it: how far it detects, its vision
/// range for 0, `DetectionRange`, and the kinds it detects alone, `ExtraRequiredKindOf`; and the
/// fields the import does not convert: kinds it does not detect, `ExtraForbiddenKindOf`, whether
/// it starts off, `InitiallyDisabled`, and whether it detects from a container that is no
/// garrison, `CanDetectWhileContained`, each off or none by default, as
/// `StealthDetectorUpdateModuleData` starts it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniDetector {
    pub(crate) range: f32,
    pub(crate) required: KindMask,
    pub(crate) forbids_kinds: bool,
    pub(crate) starts_off: bool,
    pub(crate) while_contained: bool,
}

impl IniDetector {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "detectionrange" => self.range = at.real()?,
            "extrarequiredkindof" => self.required.set_by(at)?,
            "extraforbiddenkindof" => {
                self.forbids_kinds |= !matches!(at.flags()?, FlagList::Clear);
            }
            "initiallydisabled" => self.starts_off = at.yes()?,
            "candetectwhilecontained" => self.while_contained = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
