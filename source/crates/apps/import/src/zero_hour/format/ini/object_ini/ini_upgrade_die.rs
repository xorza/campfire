use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `UpgradeDie`, as its lines write it: the upgrade it removes from its producer as
/// its object dies, `UpgradeToRemove`, none for none named; the deaths it takes, `DeathTypes`;
/// and whether its `DieMuxData` names a level or a status it dies by, which the import does not
/// read (`UpgradeDie::onDie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniUpgradeDie {
    pub(crate) upgrade: Option<String>,
    pub(crate) deaths: DeathTypes,
    pub(crate) filtered: bool,
}

impl Default for IniUpgradeDie {
    /// The module as a `Behavior` line opens it: of no upgrade, of every death, level and
    /// status.
    fn default() -> Self {
        Self {
            upgrade: None,
            deaths: DeathTypes::ALL,
            filtered: false,
        }
    }
}

impl IniUpgradeDie {
    /// Reads a line of the module: whether it is one of its fields. A death type of no name the
    /// game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "upgradetoremove" => self.upgrade = Some(at.value()?.to_owned()),
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" | "exemptstatus" | "requiredstatus" => self.filtered = true,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
