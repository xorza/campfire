use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::object_kinds::KindMask;

/// A crate template, a `CrateData` block, as `CrateTemplate` reads it: the chance it makes a
/// crate, `CreationChance`, 0 by default; the level of the dead object it needs, `VeterancyLevel`,
/// from 0 for regular, none for any; the kinds its killer holds every one of, `KilledByType`; the
/// science its killer's player holds, `KillerScience`, none for none; the crates it draws among,
/// `CrateObject`, each a name and its chance, in order; and whether its crate goes to the dead
/// object's player, `OwnedByMaker`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct IniCrateTemplate {
    pub(crate) chance: f32,
    pub(crate) level: Option<u8>,
    pub(crate) killed_by: KindMask,
    pub(crate) killer_science: Option<String>,
    pub(crate) crates: Vec<CrateChoice>,
    pub(crate) owned_by_maker: bool,
}

/// A crate a template draws, by its object's name, and its chance, `CrateObject = <name>
/// <chance>`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CrateChoice {
    pub(crate) name: String,
    pub(crate) chance: f32,
}

impl IniCrateTemplate {
    /// Reads a line of the block; `NotListed` for a line of no field of it, and for a level of no
    /// veterancy's name, as `INI::parseIndexList` refuses one.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<(), IniError> {
        match word {
            "creationchance" => self.chance = at.real()?,
            "veterancylevel" => {
                let levels = [("REGULAR", 0), ("VETERAN", 1), ("ELITE", 2), ("HEROIC", 3)];
                self.level = Some(at.listed(&levels)?);
            }
            "killedbytype" => self.killed_by.set_by(at)?,
            "killerscience" => self.killer_science = at.named()?.map(str::to_owned),
            "crateobject" => self.crates.push(CrateChoice {
                name: at.value()?.to_owned(),
                chance: at.real_at(2)?,
            }),
            "ownedbymaker" => self.owned_by_maker = at.yes()?,
            _ => return Err(IniError::NotListed { line: at.number }),
        }
        Ok(())
    }
}
