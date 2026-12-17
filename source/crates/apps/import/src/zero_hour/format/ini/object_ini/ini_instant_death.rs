use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_die_mux::IniDieMux;

/// An object's `InstantDeathBehavior`, as its lines write it: the effect lists, the creation lists
/// and the weapons it names, each line's names added to its kind's, of each of which its die
/// plays one drawn at random; and its die test (`InstantDeathBehavior::onDie`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct IniInstantDeath {
    pub(crate) effects: Vec<String>,
    pub(crate) objects: Vec<String>,
    pub(crate) weapons: Vec<String>,
    pub(crate) mux: IniDieMux,
}

impl IniInstantDeath {
    /// Reads a line of the module: whether it is one of its fields. A death type or a level of no
    /// name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let names = at.tokens[1..].iter().map(|&name| name.to_owned());
        match word {
            "fx" => self.effects.extend(names),
            "ocl" => self.objects.extend(names),
            "weapon" => self.weapons.extend(names),
            _ => return self.mux.field(word, at),
        }
        Ok(true)
    }
}
