use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `FireSpreadUpdate`, as its lines write it: the range within which its burning
/// sets the closest flammable object aflame, `SpreadTryRange`, 0 for none, each wait drawn from
/// `MinSpreadDelay` to `MaxSpreadDelay`, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct IniFireSpread {
    pub(crate) range: f32,
    pub(crate) min_ms: f32,
    pub(crate) max_ms: f32,
}

impl IniFireSpread {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "spreadtryrange" => self.range = at.real()?,
            "minspreaddelay" => self.min_ms = at.real()?,
            "maxspreaddelay" => self.max_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
