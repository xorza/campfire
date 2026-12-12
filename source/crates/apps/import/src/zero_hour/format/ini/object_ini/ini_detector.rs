use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::{FlagList, IniLine};

/// An object's `StealthDetectorUpdate`, as its lines write it: how far it detects, its vision
/// range for 0, `DetectionRange`; and the fields the import does not convert: kinds it detects
/// alone or not at all, `ExtraRequiredKindOf` or `ExtraForbiddenKindOf`, whether it starts off,
/// `InitiallyDisabled`, and whether it detects from a container that is no garrison,
/// `CanDetectWhileContained`, each off by default, as `StealthDetectorUpdateModuleData` starts it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniDetector {
    pub(crate) range: f32,
    pub(crate) limits_kinds: bool,
    pub(crate) starts_off: bool,
    pub(crate) while_contained: bool,
}

impl IniDetector {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "detectionrange" => self.range = at.real()?,
            "extrarequiredkindof" | "extraforbiddenkindof" => {
                self.limits_kinds |= !matches!(at.flags()?, FlagList::Clear);
            }
            "initiallydisabled" => self.starts_off = at.yes()?,
            "candetectwhilecontained" => self.while_contained = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
