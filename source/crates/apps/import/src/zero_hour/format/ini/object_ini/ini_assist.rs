use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// An object's `AssistedTargetingUpdate`, as its lines write it: the shots it fires at a unit an
/// ally calls it to, `AssistingClipSize`, and the slot it locks for them, `AssistingWeaponSlot`
/// (`AssistedTargetingUpdate::assistAttack`). Its `LaserFromAssisted` and `LaserToTarget` draw
/// beams between the units, which the import does not convert, so they are read as nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniAssist {
    pub(crate) shots: i32,
    pub(crate) slot: WeaponSlot,
}

impl Default for IniAssist {
    /// The module's defaults: one shot, and `PRIMARY`.
    fn default() -> Self {
        Self {
            shots: 1,
            slot: WeaponSlot::Primary,
        }
    }
}

impl IniAssist {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "assistingclipsize" => self.shots = at.int()?,
            "assistingweaponslot" => {
                let slot = WeaponSlot::of(at.value()?);
                self.slot = slot.ok_or(IniError::WeaponSlot { line: at.number })?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
