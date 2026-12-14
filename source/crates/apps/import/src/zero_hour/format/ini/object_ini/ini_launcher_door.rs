use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `MissileLauncherBuildingUpdate`, as its lines write it: the power whose ready frame
/// drives its door, `SpecialPowerTemplate`, and its door's times in whole milliseconds, as
/// `parseDurationUnsignedInt` reads them, each 0 when absent: `DoorOpenTime`, the opening that
/// ends as the power is ready, `DoorWaitOpenTime`, open from the power's use, and `DoorCloseTime`,
/// the closing after that (`MissileLauncherBuildingUpdate::switchToState`). Its effect lists and
/// its sound while open are lost (02-engine-core.md, A door may follow its action's cooldown).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniLauncherDoor {
    pub(crate) power: Option<String>,
    pub(crate) opening_ms: u32,
    pub(crate) open_ms: u32,
    pub(crate) closing_ms: u32,
}

impl IniLauncherDoor {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let ms = || u32::try_from(at.int()?).map_err(|_| IniError::Range { line: at.number });
        match word {
            "specialpowertemplate" => self.power = at.named()?.map(str::to_owned),
            "dooropentime" => self.opening_ms = ms()?,
            "doorwaitopentime" => self.open_ms = ms()?,
            "doorclosetime" => self.closing_ms = ms()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
