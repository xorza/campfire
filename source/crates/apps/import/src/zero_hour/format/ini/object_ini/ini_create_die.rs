use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_die_mux::IniDieMux;

/// An object's `CreateObjectDie`, as its lines write it: the creation list it makes at its
/// object's place as the object dies, `CreationList`, none for none named; its die test; and
/// whether what it makes takes the damage its object had before it died,
/// `TransferPreviousHealth` (`CreateObjectDie::onDie`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniCreateDie {
    pub(crate) list: Option<String>,
    pub(crate) mux: IniDieMux,
    pub(crate) transfers_health: bool,
}

impl IniCreateDie {
    /// Reads a line of the module: whether it is one of its fields. A death type or a level of no
    /// name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "creationlist" => self.list = at.named()?.map(str::to_owned),
            "transferprevioushealth" => self.transfers_health = at.yes()?,
            _ => return self.mux.field(word, at),
        }
        Ok(true)
    }
}
