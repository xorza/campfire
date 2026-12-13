use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `HordeUpdate`, as its lines write it: the objects it counts toward its horde,
/// those of every kind of `KindOf`, of its own template alone under `ExactMatch`, and its allies
/// alone under `AlliesOnly`, within `Radius`; the `Count` it needs, itself among them; and
/// whether its player's Nationalism reaches it, `AllowedNationalism`. Its `Action` is `HORDE`,
/// the one the release game knows; and a member is in the horde beside a true member within
/// `RubOffRadius` among those it counts (`HordeUpdate::update`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniHorde {
    pub(crate) radius: f32,
    pub(crate) rub_off: f32,
    pub(crate) kinds: KindMask,
    pub(crate) allies_only: bool,
    pub(crate) exact: bool,
    pub(crate) count: i32,
    pub(crate) nationalism: bool,
}

impl IniHorde {
    /// Reads a line of the module: whether it is one of its fields; `NotListed` for an `Action`
    /// other than `HORDE`.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "radius" => self.radius = at.real()?,
            "ruboffradius" => self.rub_off = at.real()?,
            "kindof" => self.kinds.set_by(at)?,
            "alliesonly" => self.allies_only = at.yes()?,
            "exactmatch" => self.exact = at.yes()?,
            "count" => self.count = at.int()?,
            "allowednationalism" => self.nationalism = at.yes()?,
            "action" => at.listed(&[("horde", ())])?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// `HordeUpdateModuleData`'s: a radius and a count of 0, a rub-off of 20, every kind's ally,
/// and Nationalism.
impl Default for IniHorde {
    fn default() -> Self {
        Self {
            radius: 0.0,
            rub_off: 20.0,
            kinds: KindMask::default(),
            allies_only: true,
            exact: false,
            count: 0,
            nationalism: true,
        }
    }
}
