use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `PointDefenseLaserUpdate`, as its lines write it: the weapon it fires whenever the
/// weapon is ready at the target it tracks, `WeaponTemplate`; the kinds a scan takes first,
/// `PrimaryTargetTypes`, and those it takes when none of them stands within range,
/// `SecondaryTargetTypes`; the milliseconds between its scans, `ScanRate`; and how far a scan
/// looks, `ScanRange` (`PointDefenseLaserUpdate::scanClosestTarget`). Its
/// `PredictTargetVelocityFactor` moves a target's place that the scan's distance does not read,
/// so it is read as nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniPointDefense {
    pub(crate) weapon: Option<String>,
    pub(crate) primary: KindMask,
    pub(crate) secondary: KindMask,
    pub(crate) scan_ms: f32,
    pub(crate) scan_range: f32,
}

impl IniPointDefense {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "weapontemplate" => self.weapon = Some(at.value()?.to_owned()),
            "primarytargettypes" => self.primary.set_by(at)?,
            "secondarytargettypes" => self.secondary.set_by(at)?,
            "scanrate" => self.scan_ms = at.real()?,
            "scanrange" => self.scan_range = at.real()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
