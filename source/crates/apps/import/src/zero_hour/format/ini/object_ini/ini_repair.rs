use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// The repair of an object's `DozerAIUpdate` or `WorkerAIUpdate`, as its lines write it: the
/// share of its target's most health it heals a second, `RepairHealthPercentPerSecond`, as
/// `INI::parsePercentToReal` reads it, the milliseconds it stands idle before it searches,
/// `BoredTime`, and the range of its search in feet, `BoredRange`, each 0 when absent, as
/// `DozerAIUpdateModuleData` starts them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniRepair {
    pub(crate) share: f32,
    pub(crate) bored_ms: f32,
    pub(crate) bored_range: f32,
}

impl IniRepair {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "repairhealthpercentpersecond" => self.share = at.real()? / 100.0,
            "boredtime" => self.bored_ms = at.real()?,
            "boredrange" => self.bored_range = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
