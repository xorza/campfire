use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `LeafletDropBehavior`, as its lines write it: as its object dies, the enemies of
/// its object within `AffectRadius` of it, infantry or vehicles, are disabled for
/// `DisabledDuration`, as `LeafletDropBehavior::onDie` runs. Its `Delay` acts on nothing, as its
/// update sleeps for good on its first frame, which comes before its delay ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniLeafletDrop {
    pub(crate) disabled_ms: f32,
    pub(crate) radius: f32,
}

impl IniLeafletDrop {
    /// The name of the object the import makes of the area of the leaflets of `object`.
    pub(crate) fn area(object: &str) -> String {
        format!("{object}Leaflets")
    }

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "disabledduration" => self.disabled_ms = at.real()?,
            "affectradius" => self.radius = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

impl Default for IniLeafletDrop {
    /// No disable within 60, as the game makes its module.
    fn default() -> Self {
        Self {
            disabled_ms: 0.0,
            radius: 60.0,
        }
    }
}
