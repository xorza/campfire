use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `OverchargeBehavior`, as its lines write it: the share of its most health it
/// loses a second while on, `HealthPercentToDrainPerSecond`, and the share of it below which it
/// turns off, `NotAllowedWhenHealthBelowPercent`, each a share as `INI::parsePercentToReal`
/// reads it, and 0 when absent, as `OverchargeBehaviorModuleData` starts them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniOvercharge {
    pub(crate) drain: f32,
    pub(crate) floor: f32,
}

impl IniOvercharge {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "healthpercenttodrainpersecond" => self.drain = at.real()? / 100.0,
            "notallowedwhenhealthbelowpercent" => self.floor = at.real()? / 100.0,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
