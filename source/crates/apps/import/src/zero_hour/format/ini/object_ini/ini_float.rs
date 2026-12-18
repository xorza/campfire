use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `FloatUpdate`, as its lines write it: whether it lifts its object onto the water
/// each frame, `Enabled`, besides rocking its drawing, which it does either way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct IniFloat {
    pub(crate) lifts: bool,
}

impl IniFloat {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "enabled" => self.lifts = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
