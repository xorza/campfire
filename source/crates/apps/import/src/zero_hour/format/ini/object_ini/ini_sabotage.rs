use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// The building a `Sabotage*CrateCollide` sabotages, by its class, and what it does there
/// (`isValidToExecute`, `executeCrateBehavior`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SabotageKind {
    /// `SabotagePowerPlantCrateCollide`: a power plant's player loses its power.
    PowerPlant,
    /// `SabotageMilitaryFactoryCrateCollide`: a barracks, a war factory or an airfield, but an
    /// aircraft carrier, is disabled.
    MilitaryFactory,
    /// `SabotageCommandCenterCrateCollide`: a command center's powers recharge.
    CommandCenter,
    /// `SabotageSuperweaponCrateCollide`: a superweapon's or a strategy center's powers recharge.
    Superweapon,
    /// `SabotageSupplyCenterCrateCollide`: a supply center's player loses cash to the saboteur's.
    SupplyCenter,
    /// `SabotageSupplyDropzoneCrateCollide`: a supply drop zone's player loses cash to the
    /// saboteur's.
    SupplyDropzone,
    /// `SabotageInternetCenterCrateCollide`: an internet center is disabled.
    InternetCenter,
    /// `SabotageFakeBuildingCrateCollide`: a fake building takes unresistable damage of its whole
    /// life.
    FakeBuilding,
}

/// An object's `Sabotage*CrateCollide`, as its lines write it: its kind; the milliseconds a
/// power plant's sabotage cuts its player's power, `SabotagePowerDuration`, or a factory's or an
/// internet center's disables it, `SabotageDuration`, each 0 by default; and the cash a supply
/// building's takes, `StealCashAmount`, 0 by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniSabotage {
    pub(crate) kind: SabotageKind,
    pub(crate) duration_ms: i32,
    pub(crate) cash: i32,
}

impl IniSabotage {
    pub(crate) const fn new(kind: SabotageKind) -> Self {
        Self {
            kind,
            duration_ms: 0,
            cash: 0,
        }
    }

    /// Reads a line of the module: whether it is one of its kind's fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match (self.kind, word) {
            (SabotageKind::PowerPlant, "sabotagepowerduration")
            | (SabotageKind::MilitaryFactory | SabotageKind::InternetCenter, "sabotageduration") => {
                self.duration_ms = at.int()?;
            }
            (SabotageKind::SupplyCenter | SabotageKind::SupplyDropzone, "stealcashamount") => {
                self.cash = at.int()?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
