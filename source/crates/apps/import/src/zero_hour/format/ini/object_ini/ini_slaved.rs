use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `SlavedUpdate`, as its lines write it: its `GuardMaxRange`, `AttackRange` and
/// `ScoutRange` and the wander of each, `GuardWanderRange`, `AttackWanderRange` and
/// `ScoutWanderRange`, whole world units, 0 for none; the health its master's repair heals a
/// second, `RepairRatePerSecond`, 0 for no repair; and the whole percentage of its master's
/// health at or below which it repairs first, `RepairWhenBelowHealth%` (`SlavedUpdate::update`).
/// The import reads none of its repair's turns, altitudes, sparks or layer.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniSlaved {
    pub(crate) guard: i32,
    pub(crate) guard_wander: i32,
    pub(crate) attack: i32,
    pub(crate) attack_wander: i32,
    pub(crate) scout: i32,
    pub(crate) scout_wander: i32,
    pub(crate) repair_rate: f32,
    pub(crate) repair_below: i32,
}

impl IniSlaved {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "guardmaxrange" => self.guard = at.int()?,
            "guardwanderrange" => self.guard_wander = at.int()?,
            "attackrange" => self.attack = at.int()?,
            "attackwanderrange" => self.attack_wander = at.int()?,
            "scoutrange" => self.scout = at.int()?,
            "scoutwanderrange" => self.scout_wander = at.int()?,
            "repairratepersecond" => self.repair_rate = at.real()?,
            "repairwhenbelowhealth%" => self.repair_below = at.int()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
