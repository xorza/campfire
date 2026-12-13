use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// What a crate collide that converts the vehicle its object walks into does to it, by its class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConvertKind {
    /// `ConvertToHijackedVehicleCrateCollide`: its object takes the vehicle.
    Hijack,
    /// `ConvertToCarBombCrateCollide`: the vehicle takes its `CARBOMB` set and its object's side.
    CarBomb,
}

/// An object's `ConvertToHijackedVehicleCrateCollide` or `ConvertToCarBombCrateCollide`, as its
/// lines write it: its kind, and the kinds an object it converts must be of, `RequiredKindOf`, and
/// must not, `ForbiddenKindOf`, each none by default (`CrateCollide::isValidToExecute`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniConvert {
    pub(crate) kind: ConvertKind,
    pub(crate) required: KindMask,
    pub(crate) forbidden: KindMask,
}

impl IniConvert {
    pub(crate) fn new(kind: ConvertKind) -> Self {
        Self {
            kind,
            required: KindMask::default(),
            forbidden: KindMask::default(),
        }
    }

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "requiredkindof" => self.required.set_by(at)?,
            "forbiddenkindof" => self.forbidden.set_by(at)?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
