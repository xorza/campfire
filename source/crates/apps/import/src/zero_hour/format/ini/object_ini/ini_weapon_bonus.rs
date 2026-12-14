use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;
use crate::zero_hour::format::ini::weapon_bonus::BonusCondition;

/// An object's `WeaponBonusUpdate`, as its lines write it: every `BonusDelay` milliseconds, the
/// allies whose centers lie within `BonusRange` on the ground, of a kind of
/// `RequiredAffectKindOf` and none of `ForbiddenAffectKindOf`, and the riders of each, take the
/// bonus of `BonusConditionType` for `BonusDuration` milliseconds, as
/// `WeaponBonusUpdate::update` gives it; of no condition by default.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniWeaponBonus {
    pub(crate) kinds: KindMask,
    pub(crate) forbidden: KindMask,
    pub(crate) duration_ms: f32,
    pub(crate) delay_ms: f32,
    pub(crate) range: f32,
    pub(crate) condition: Option<BonusCondition>,
}

impl IniWeaponBonus {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "requiredaffectkindof" => self.kinds.set_by(at)?,
            "forbiddenaffectkindof" => self.forbidden.set_by(at)?,
            "bonusduration" => self.duration_ms = at.real()?,
            "bonusdelay" => self.delay_ms = at.real()?,
            "bonusrange" => self.range = at.real()?,
            "bonusconditiontype" => self.condition = Some(at.listed(&BonusCondition::NAMED)?),
            _ => return Ok(false),
        }
        Ok(true)
    }
}
