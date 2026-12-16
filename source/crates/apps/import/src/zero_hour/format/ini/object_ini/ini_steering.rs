use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `AnimationSteeringUpdate`, as its lines write it: the least milliseconds it holds
/// each stage of its steer, `MinTransitionTime`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniSteering {
    pub(crate) transition_ms: f32,
}

impl IniSteering {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "mintransitiontime" => self.transition_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `AnimationSteeringUpdateModuleData`'s: no hold, a steer that moves on each frame.
impl Default for IniSteering {
    fn default() -> Self {
        Self { transition_ms: 0.0 }
    }
}
