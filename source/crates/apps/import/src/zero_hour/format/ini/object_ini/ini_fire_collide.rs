use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_status_test::ObjectStatus;

/// An object's `FireWeaponCollide`, as its lines write it: the weapon it fires at each object
/// that touches it, `CollideWeapon`, while it holds every status of `RequiredStatus` and none of
/// `ForbiddenStatus`, only once ever under `FireOnce` (`FireWeaponCollide::shouldFireWeapon`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniFireCollide {
    pub(crate) weapon: Option<String>,
    pub(crate) required: Vec<ObjectStatus>,
    pub(crate) forbidden: Vec<ObjectStatus>,
    pub(crate) once: bool,
}

impl IniFireCollide {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let statuses = || {
            (at.tokens[1..].iter())
                .filter_map(|name| ObjectStatus::named(name))
                .collect()
        };
        match word {
            "collideweapon" => self.weapon = Some(at.value()?.to_owned()),
            "requiredstatus" => self.required = statuses(),
            "forbiddenstatus" => self.forbidden = statuses(),
            "fireonce" => self.once = at.yes()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
