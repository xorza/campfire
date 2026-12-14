use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `GrantStealthBehavior`, as its lines write it: each frame from its first its radius
/// grows from `StartRadius` by `RadiusGrowRate` up to `FinalRadius`, and its player's living
/// units whose centers lie within it on the ground, of any kind of `KindOf`, take a stealth's
/// grant of no end; at the final radius its object goes, as `GrantStealthBehavior::update` runs.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniGrantStealth {
    pub(crate) start_radius: f32,
    pub(crate) final_radius: f32,
    pub(crate) grow_rate: f32,
    pub(crate) kinds: KindMask,
}

impl IniGrantStealth {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "startradius" => self.start_radius = at.real()?,
            "finalradius" => self.final_radius = at.real()?,
            "radiusgrowrate" => self.grow_rate = at.real()?,
            "kindof" => self.kinds.set_by(at)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
