use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `StickyBombUpdate`, as its lines write it: the weapon its detonation deals past
/// its target's bounding circle, `GeometryBasedDamageWeapon`, a booby trap's, none for a charge,
/// whose death weapon detonates it (`StickyBombUpdate::detonate`). Its offset and its effects
/// are read as nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniStickyBomb {
    pub(crate) geometry_weapon: Option<String>,
}

impl IniStickyBomb {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "geometrybaseddamageweapon" => {
                self.geometry_weapon = at.named()?.map(str::to_owned);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
