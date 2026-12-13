use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `FireWeaponUpdate`, as its lines write it: the weapon it fires at its object's
/// place whenever the weapon is ready, `Weapon`; the milliseconds from its object's creation to
/// its first shot, `InitialDelay`; and those after its object's own last shot it holds its fire
/// for, `ExclusiveWeaponDelay` (`FireWeaponUpdate::update`, `isOkayToFire`).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniFireWeapon {
    pub(crate) weapon: Option<String>,
    pub(crate) delay_ms: f32,
    pub(crate) exclusive_ms: f32,
}

impl IniFireWeapon {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "weapon" => self.weapon = Some(at.value()?.to_owned()),
            "initialdelay" => self.delay_ms = at.real()?,
            "exclusiveweapondelay" => self.exclusive_ms = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
