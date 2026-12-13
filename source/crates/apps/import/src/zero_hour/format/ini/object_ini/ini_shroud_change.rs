use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `DynamicShroudClearingRangeUpdate`, as its lines write it: the milliseconds its
/// clearing range waits, `GrowDelay`, then takes, `GrowTime`, to grow from 0 to the object's own,
/// the milliseconds from its start it holds before it shrinks, `ShrinkDelay`, the milliseconds it
/// shrinks over, `ShrinkTime`, and the range it shrinks to, `FinalVision`, each 0 by default, as
/// `DynamicShroudClearingRangeUpdateModuleData` starts them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniShroudChange {
    pub(crate) grow_delay_ms: f32,
    pub(crate) grow_ms: f32,
    pub(crate) shrink_delay_ms: f32,
    pub(crate) shrink_ms: f32,
    pub(crate) final_range: f32,
}

impl IniShroudChange {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let field = match word {
            "growdelay" => &mut self.grow_delay_ms,
            "growtime" => &mut self.grow_ms,
            "shrinkdelay" => &mut self.shrink_delay_ms,
            "shrinktime" => &mut self.shrink_ms,
            "finalvision" => &mut self.final_range,
            _ => return Ok(false),
        };
        *field = at.real()?;
        Ok(true)
    }
}
