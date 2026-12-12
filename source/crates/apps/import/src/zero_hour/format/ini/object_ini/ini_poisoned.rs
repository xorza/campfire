use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `PoisonedBehavior`, as its lines write it: how often its poison hurts it,
/// `PoisonDamageInterval`, and how long its poison lasts, `PoisonDuration`, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniPoisoned {
    pub(crate) interval_ms: f32,
    pub(crate) duration_ms: f32,
}

impl IniPoisoned {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "poisondamageinterval" => self.interval_ms = at.real()?,
            "poisonduration" => self.duration_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `PoisonedBehaviorModuleData`'s: none of either, a poison that never hurts and ends at once.
impl Default for IniPoisoned {
    fn default() -> Self {
        Self {
            interval_ms: 0.0,
            duration_ms: 0.0,
        }
    }
}
