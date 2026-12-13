use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// A power module of an object the import reads no other field of, of a class that derives
/// `SpecialPowerModule`, as its lines write it: its power, `SpecialPowerTemplate`, and whether
/// its countdown starts paused, `StartsPaused`, no by default, so it waits for an unpause
/// (`SpecialPowerModule::onObjectCreated`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniPowerModule {
    pub(crate) power: Option<String>,
    pub(crate) paused: bool,
}

impl IniPowerModule {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "specialpowertemplate" => self.power = at.named()?.map(str::to_owned),
            "startspaused" => self.paused = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
