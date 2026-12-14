use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// An object's `CleanupHazardUpdate`, as its lines write it: the slot whose weapon it fires at a
/// hazard, `WeaponSlot`, `PRIMARY` by default, how often it scans, `ScanRate`, in milliseconds,
/// and how far, `ScanRange`, each 0 by default (`CleanupHazardUpdate::update`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct IniCleanup {
    pub(crate) slot: WeaponSlot,
    pub(crate) scan_ms: f32,
    pub(crate) range: f32,
}

impl Default for IniCleanup {
    fn default() -> Self {
        Self {
            slot: WeaponSlot::Primary,
            scan_ms: 0.0,
            range: 0.0,
        }
    }
}

impl IniCleanup {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "weaponslot" => {
                let slot = WeaponSlot::of(at.value()?);
                self.slot = slot.ok_or(IniError::WeaponSlot { line: at.number })?;
            }
            "scanrate" => self.scan_ms = at.real()?,
            "scanrange" => self.range = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
