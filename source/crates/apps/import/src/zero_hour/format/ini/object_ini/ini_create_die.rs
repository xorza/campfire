use crate::zero_hour::format::ini::death_type::DeathTypes;
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `CreateObjectDie`, as its lines write it: the creation list it makes at its
/// object's place as the object dies, `CreationList`, none for none named; the deaths it takes,
/// `DeathTypes`; whether its `DieMuxData` names a level or a status it dies by, which the
/// import does not read; and whether what it makes takes the damage its object had before it
/// died, `TransferPreviousHealth` (`CreateObjectDie::onDie`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniCreateDie {
    pub(crate) list: Option<String>,
    pub(crate) deaths: DeathTypes,
    pub(crate) filtered: bool,
    pub(crate) transfers_health: bool,
}

impl Default for IniCreateDie {
    /// The module as a `Behavior` line opens it: of no list, of every death, level and status.
    fn default() -> Self {
        Self {
            list: None,
            deaths: DeathTypes::ALL,
            filtered: false,
            transfers_health: false,
        }
    }
}

impl IniCreateDie {
    /// Reads a line of the module: whether it is one of its fields. A death type of no name the
    /// game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "creationlist" => self.list = at.named()?.map(str::to_owned),
            "transferprevioushealth" => self.transfers_health = at.yes()?,
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" | "exemptstatus" | "requiredstatus" => self.filtered = true,
            _ => return Ok(false),
        }
        Ok(true)
    }
}
