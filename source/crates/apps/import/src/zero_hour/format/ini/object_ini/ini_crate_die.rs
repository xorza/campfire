use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's `CreateCrateDie`, as its lines write it: the crate templates it names, each
/// `CrateData` line's, in order, and whether its `DieMuxData` names a death, a level or a status
/// it dies by, which the import does not read (`CreateCrateDie::onDie`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniCrateDie {
    pub(crate) templates: Vec<String>,
    pub(crate) filtered: bool,
}

impl IniCrateDie {
    /// Reads a line of the module: whether it is one of its fields.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "cratedata" => self.templates.push(at.value()?.to_owned()),
            "deathtypes" | "veterancylevels" | "exemptstatus" | "requiredstatus" => {
                self.filtered = true;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
