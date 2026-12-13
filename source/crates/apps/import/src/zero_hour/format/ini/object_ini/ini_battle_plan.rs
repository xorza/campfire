use crate::zero_hour::format::ini::battle_plan::BattlePlan;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_upgrade_module::HealthChange;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An object's `BattlePlanUpdate`, as its lines write it, of `BattlePlanUpdateModuleData`'s
/// defaults: the power its buttons name, `SpecialPowerTemplate`; each plan's animation, which its
/// unpack and its pack take, `*PlanAnimationTime`, and the wait between a pack and the next
/// unpack, `TransitionIdleTime`, each in milliseconds, 0 by default; its members, units of any of
/// `ValidMemberKindOf` and none of `InvalidMemberKindOf`, and how long a change paralyzes them,
/// `BattlePlanChangeParalyzeTime`; Hold the Line's scalar of the damage a member takes and Search
/// and Destroy's of its sight, and its own, Search and Destroy's scalar of its sight and whether
/// it then detects, `StrategyCenterSearchAndDestroyDetectsStealth`, on by default, and Hold the
/// Line's scalar of its most life and how its life follows, `PRESERVE_RATIO` by default.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniBattlePlan {
    pub(crate) power: Option<String>,
    pub(crate) animation_ms: [i32; BattlePlan::ALL.len()],
    pub(crate) idle_ms: i32,
    pub(crate) members: KindMask,
    pub(crate) not_members: KindMask,
    pub(crate) paralyze_ms: i32,
    pub(crate) armor_scalar: f32,
    pub(crate) sight_scalar: f32,
    pub(crate) center_sight_scalar: f32,
    pub(crate) center_detects: bool,
    pub(crate) center_life_scalar: f32,
    pub(crate) center_life_change: HealthChange,
}

impl Default for IniBattlePlan {
    fn default() -> Self {
        Self {
            power: None,
            animation_ms: [0; BattlePlan::ALL.len()],
            idle_ms: 0,
            members: KindMask::NONE,
            not_members: KindMask::NONE,
            paralyze_ms: 0,
            armor_scalar: 1.0,
            sight_scalar: 1.0,
            center_sight_scalar: 1.0,
            center_detects: true,
            center_life_scalar: 1.0,
            center_life_change: HealthChange::PreserveRatio,
        }
    }
}

impl IniBattlePlan {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "specialpowertemplate" => self.power = Some(at.value()?.to_owned()),
            "bombardmentplananimationtime" => {
                self.animation_ms[BattlePlan::Bombardment.index()] = at.int()?;
            }
            "holdthelineplananimationtime" => {
                self.animation_ms[BattlePlan::HoldTheLine.index()] = at.int()?;
            }
            "searchanddestroyplananimationtime" => {
                self.animation_ms[BattlePlan::SearchAndDestroy.index()] = at.int()?;
            }
            "transitionidletime" => self.idle_ms = at.int()?,
            "validmemberkindof" => self.members.set_by(at)?,
            "invalidmemberkindof" => self.not_members.set_by(at)?,
            "battleplanchangeparalyzetime" => self.paralyze_ms = at.int()?,
            "holdthelineplanarmordamagescalar" => {
                self.armor_scalar = at.real()?;
            }
            "searchanddestroyplansightrangescalar" => self.sight_scalar = at.real()?,
            "strategycentersearchanddestroysightrangescalar" => {
                self.center_sight_scalar = at.real()?;
            }
            "strategycentersearchanddestroydetectsstealth" => self.center_detects = at.yes()?,
            "strategycenterholdthelinemaxhealthscalar" => self.center_life_scalar = at.real()?,
            "strategycenterholdthelinemaxhealthchangetype" => {
                self.center_life_change = at.listed(&HealthChange::NAMED)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
