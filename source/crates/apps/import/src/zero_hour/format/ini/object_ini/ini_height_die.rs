use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `HeightDieUpdate`, as `HeightDieUpdateModuleData` reads it: the height above the
/// ground below which it dies, `TargetHeight`, 0 by default, and whether a structure under it
/// counts as the ground, `TargetHeightIncludesStructures`, no by default.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct IniHeightDie {
    pub(crate) target_height: f32,
    pub(crate) counts_structures: bool,
}

impl IniHeightDie {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "targetheight" => self.target_height = at.real()?,
            "targetheightincludesstructures" => self.counts_structures = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
