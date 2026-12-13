use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;
use crate::zero_hour::format::ini::weapon_slot::WeaponSlot;

/// An object's `DemoTrapUpdate`, as its lines write it, its defaults
/// `DemoTrapUpdateModuleData`'s: the slot whose weapon is its mode as it is made, its proximity
/// mode's when `DefaultProximityMode`, else its manual mode's; the slot of each mode,
/// `ProximityModeWeaponSlot` and `ManualModeWeaponSlot`, and the slot a switch to detonates it,
/// `DetonationWeaponSlot`; how far from its center an enemy on the ground sets it off,
/// `TriggerDetonationRange`; the kinds that never do, `IgnoreTargetTypes`; the milliseconds
/// between its scans, `ScanRate`; whether a unit not its enemy in range lets an enemy set it off,
/// `AutoDetonationWithFriendsInvolved`; and the weapon it fires at its place as it detonates,
/// `DetonationWeapon`, none in every object of the game, which detonates by its death weapons
/// alone (`DemoTrapUpdate::update`). Its `DetonateWhenKilled` only kills it again as it dies, so
/// it is read as nothing.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniDemoTrap {
    pub(crate) proximity_first: bool,
    pub(crate) proximity: WeaponSlot,
    pub(crate) manual: WeaponSlot,
    pub(crate) detonation: WeaponSlot,
    pub(crate) range: f32,
    pub(crate) ignored: KindMask,
    pub(crate) scan_ms: f32,
    pub(crate) friendly: bool,
    pub(crate) weapon: Option<String>,
}

impl Default for IniDemoTrap {
    fn default() -> Self {
        Self {
            proximity_first: false,
            proximity: WeaponSlot::Primary,
            manual: WeaponSlot::Primary,
            detonation: WeaponSlot::Primary,
            range: 0.0,
            ignored: KindMask::NONE,
            scan_ms: 0.0,
            friendly: false,
            weapon: None,
        }
    }
}

impl IniDemoTrap {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let slot = || WeaponSlot::of(at.value()?).ok_or(IniError::WeaponSlot { line: at.number });
        match word {
            "defaultproximitymode" => self.proximity_first = at.yes()?,
            "proximitymodeweaponslot" => self.proximity = slot()?,
            "manualmodeweaponslot" => self.manual = slot()?,
            "detonationweaponslot" => self.detonation = slot()?,
            "triggerdetonationrange" => self.range = at.real()?,
            "ignoretargettypes" => self.ignored.set_by(at)?,
            "scanrate" => self.scan_ms = at.real()?,
            "autodetonationwithfriendsinvolved" => self.friendly = at.yes()?,
            "detonationweapon" => self.weapon = at.named()?.map(str::to_owned),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The slot of the mode it is made in.
    pub(crate) const fn first_mode(&self) -> WeaponSlot {
        if self.proximity_first {
            self.proximity
        } else {
            self.manual
        }
    }
}
