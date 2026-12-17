use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `ToppleUpdate`, as its lines write it, each a percent: its fall's speed and
/// acceleration a frame, of its feller's speed a frame, `InitialVelocityPercent` and
/// `InitialAccelPercent`, and the share of its speed it bounces back at,
/// `BounceVelocityPercent`; and whether it falls only to its sides, `ToppleLeftOrRightOnly`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniTopple {
    pub(crate) velocity: f32,
    pub(crate) acceleration: f32,
    pub(crate) bounce: f32,
    pub(crate) sideways: bool,
}

impl IniTopple {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "initialvelocitypercent" => self.velocity = at.real()?,
            "initialaccelpercent" => self.acceleration = at.real()?,
            "bouncevelocitypercent" => self.bounce = at.real()?,
            "toppleleftorrightonly" => self.sideways = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `ToppleUpdateModuleData`'s: 20 %, 1 % and 30 %, and any way.
impl Default for IniTopple {
    fn default() -> Self {
        Self {
            velocity: 20.0,
            acceleration: 1.0,
            bounce: 30.0,
            sideways: false,
        }
    }
}
