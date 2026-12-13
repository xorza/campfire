use crate::zero_hour::format::game_frames;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `RepairDockUpdate`, as its lines write it: the milliseconds over which it heals
/// a docker the health it missed as it docked, `TimeForFullHeal`, a frame's when absent, as
/// `RepairDockUpdateModuleData` starts its frames at 1.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniRepairDock {
    pub(crate) full_heal_ms: f32,
}

impl Default for IniRepairDock {
    fn default() -> Self {
        Self {
            full_heal_ms: game_frames::SECONDS * 1000.0,
        }
    }
}

impl IniRepairDock {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "timeforfullheal" => self.full_heal_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
