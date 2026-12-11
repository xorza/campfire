use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// An `AutoHealBehavior`, an upgrade module: `HealingAmount` every `HealingDelay` milliseconds,
/// to itself, or of a `Radius` above 0 to the allies within it of a kind of `KindOf` and none of
/// `ForbiddenKindOf`, itself among them unless `SkipSelfForHealing`, or to every unit of its
/// player of those kinds with `AffectsWholePlayer`; once, with `SingleBurst`; first
/// `StartHealingDelay` milliseconds after its last damage; and on from its start, with
/// `StartsActive`, else once its triggers are held.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniAutoHeal {
    pub(crate) amount: i32,
    pub(crate) delay_ms: f32,
    pub(crate) radius: f32,
    pub(crate) kinds: KindMask,
    pub(crate) forbidden: KindMask,
    pub(crate) skips_self: bool,
    pub(crate) whole_player: bool,
    pub(crate) single_burst: bool,
    pub(crate) start_delay_ms: f32,
    pub(crate) starts_active: bool,
}

impl IniAutoHeal {
    /// Takes the module's line of `word`, a field it reads or another.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "healingamount" => self.amount = at.int()?,
            "healingdelay" => self.delay_ms = at.real()?,
            "radius" => self.radius = at.real()?,
            "kindof" => self.kinds.set_by(at)?,
            "forbiddenkindof" => self.forbidden.set_by(at)?,
            "skipselfforhealing" => self.skips_self = at.yes()?,
            "affectswholeplayer" => self.whole_player = at.yes()?,
            "singleburst" => self.single_burst = at.yes()?,
            "starthealingdelay" => self.start_delay_ms = at.real()?,
            "startsactive" => self.starts_active = at.yes()?,
            _ => {}
        }
        Ok(())
    }
}
