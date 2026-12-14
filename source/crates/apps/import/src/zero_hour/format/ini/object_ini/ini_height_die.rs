use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `HeightDieUpdate`, as `HeightDieUpdateModuleData` reads it, each its default when
/// absent: the height above the ground below which it dies, `TargetHeight`, 0, whether a
/// structure under it counts as the ground, `TargetHeightIncludesStructures`, whether it dies only
/// as it falls, `OnlyWhenMovingDown`, each no, and the milliseconds from its first update before
/// which it does not, `InitialDelay`, 0.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct IniHeightDie {
    pub(crate) target_height: f32,
    pub(crate) counts_structures: bool,
    pub(crate) falling_only: bool,
    pub(crate) delay_ms: f32,
}

impl IniHeightDie {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "targetheight" => self.target_height = at.real()?,
            "targetheightincludesstructures" => self.counts_structures = at.yes()?,
            "onlywhenmovingdown" => self.falling_only = at.yes()?,
            "initialdelay" => self.delay_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
