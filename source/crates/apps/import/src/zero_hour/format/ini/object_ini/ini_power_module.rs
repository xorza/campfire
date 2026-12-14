use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_cash_hack::IniCashHack;
use crate::zero_hour::format::ini::object_ini::module_class::PowerClass;

/// A power module of an object, of a class that derives `SpecialPowerModule`, as its lines write
/// it: its power, `SpecialPowerTemplate`; whether its countdown starts paused, `StartsPaused`,
/// no by default, so it waits for an unpause (`SpecialPowerModule::onObjectCreated`); and the
/// fields of its class the import reads.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct IniPowerModule {
    pub(crate) power: Option<String>,
    pub(crate) paused: bool,
    pub(crate) class: PowerFields,
}

/// The fields of a power module's class the import reads.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PowerFields {
    /// A class of no field the import reads.
    Other,
    CashHack(IniCashHack),
    /// `CashBountyPower`: the share of each kill's cost its player's bounty rises to, `Bounty`,
    /// a percent, 0 by default (`CashBountyPower::onObjectCreated`).
    CashBounty {
        share: f32,
    },
    /// `SpyVisionSpecialPower`: how long its object's `SpyVisionUpdate` stays on, `BaseDuration`,
    /// and how much longer for each rider its object holds, `BonusDurationPerCaptured`, up to
    /// `MaxDuration`, each in milliseconds, 0 by default
    /// (`SpyVisionSpecialPower::doSpecialPower`).
    SpyVision {
        base_ms: f32,
        bonus_ms: f32,
        most_ms: f32,
    },
    /// `CleanupAreaPower`: how far past its object's `CleanupHazardUpdate`'s scan the cleanup of
    /// an area scans about its point, `MaxMoveDistanceFromLocation`, 0 by default
    /// (`CleanupAreaPower::doSpecialPowerAtLocation`).
    CleanupArea {
        move_range: f32,
    },
}

impl IniPowerModule {
    /// A module of `class`, of no line read.
    pub(crate) fn new(class: PowerClass) -> Self {
        let class = match class {
            PowerClass::CashHack => PowerFields::CashHack(IniCashHack::default()),
            PowerClass::CashBounty => PowerFields::CashBounty { share: 0.0 },
            PowerClass::SpyVision => PowerFields::SpyVision {
                base_ms: 0.0,
                bonus_ms: 0.0,
                most_ms: 0.0,
            },
            PowerClass::CleanupArea => PowerFields::CleanupArea { move_range: 0.0 },
            _ => PowerFields::Other,
        };
        Self {
            power: None,
            paused: false,
            class,
        }
    }

    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match (&mut self.class, word) {
            (_, "specialpowertemplate") => self.power = at.named()?.map(str::to_owned),
            (_, "startspaused") => self.paused = at.yes()?,
            (PowerFields::CashHack(hack), _) => return hack.field(word, at),
            (PowerFields::CashBounty { share }, "bounty") => *share = at.percent()?,
            (PowerFields::SpyVision { base_ms, .. }, "baseduration") => *base_ms = at.real()?,
            (PowerFields::SpyVision { bonus_ms, .. }, "bonusdurationpercaptured") => {
                *bonus_ms = at.real()?;
            }
            (PowerFields::SpyVision { most_ms, .. }, "maxduration") => *most_ms = at.real()?,
            (PowerFields::CleanupArea { move_range }, "maxmovedistancefromlocation") => {
                *move_range = at.real()?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
