use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's special powers, as their modules read them: each `OCLSpecialPower`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniPowers {
    pub(crate) ocl: Vec<IniOclPower>,
}

/// An `OCLSpecialPower`: its power's template, `SpecialPowerTemplate`, the creation list it makes,
/// `OCL`, the list each science upgrades it to, `UpgradeOCL`, in their order, whether it makes
/// the list where its player aims, `CreateLocation = CREATE_AT_LOCATION`, and whether its
/// countdown starts paused, `StartsPaused`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniOclPower {
    pub(crate) power: Option<String>,
    pub(crate) list: Option<String>,
    pub(crate) upgrades: Vec<UpgradeList>,
    pub(crate) at_location: bool,
    pub(crate) paused: bool,
}

/// An `UpgradeOCL` line: the science and the creation list it makes in place of the power's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UpgradeList {
    pub(crate) science: String,
    pub(crate) list: String,
}

impl IniPowers {
    /// Starts an `OCLSpecialPower`, as the game starts it.
    pub(crate) fn open(&mut self) {
        self.ocl.push(IniOclPower::default());
    }

    /// Takes the line of `word` of the open power, a field it reads or another.
    pub(crate) fn module_field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        let power = self.ocl.last_mut().expect("a power's module is open");
        match word {
            "specialpowertemplate" => power.power = Some(at.value()?.to_owned()),
            "ocl" => power.list = Some(at.value()?.to_owned()),
            "upgradeocl" => {
                let list = at
                    .tokens
                    .get(2)
                    .ok_or(IniError::NoValue { line: at.number })?;
                power.upgrades.push(UpgradeList {
                    science: at.value()?.to_owned(),
                    list: (*list).to_owned(),
                });
            }
            "createlocation" => {
                power.at_location = at.value()?.eq_ignore_ascii_case("create_at_location");
            }
            "startspaused" => power.paused = at.yes()?,
            _ => {}
        }
        Ok(())
    }
}
