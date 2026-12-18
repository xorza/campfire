use crate::zero_hour::format::ini::death_type::{DeathType, DeathTypes};
use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;
use crate::zero_hour::format::ini::object_ini::ini_status_test::IniStatusTest;

/// A die module's `DieMuxData`, as its lines write it: the deaths it takes, `DeathTypes`; the
/// levels it takes, `VeterancyLevels`, a mask of `TheVeterancyNames` from `REGULAR`; and its
/// `RequiredStatus` and `ExemptStatus` (`DieMuxData::isDieApplicable`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IniDieMux {
    pub(crate) deaths: DeathTypes,
    pub(crate) levels: u32,
    pub(crate) status: IniStatusTest,
}

impl Default for IniDieMux {
    /// The test as a module opens it: of every death, level and status.
    fn default() -> Self {
        Self {
            deaths: DeathTypes::ALL,
            levels: Self::EVERY_LEVEL,
            status: IniStatusTest::default(),
        }
    }
}

impl IniDieMux {
    /// The levels a `VeterancyLevels` line names, `TheVeterancyNames`.
    pub(crate) const VETERANCY_LEVELS: [&str; 4] = ["regular", "veteran", "elite", "heroic"];

    /// The mask of every level.
    pub(crate) const EVERY_LEVEL: u32 = (1 << Self::VETERANCY_LEVELS.len()) - 1;

    /// Takes the line of `word`: whether it is one of its fields. A death type or a level of no
    /// name the game lists fails the read.
    pub(crate) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        match word {
            "deathtypes" => self.deaths = DeathTypes::read(at)?,
            "veterancylevels" => self.levels = at.flags_from_all(&Self::VETERANCY_LEVELS)?,
            _ => return Ok(self.status.field(word, at)),
        }
        Ok(true)
    }

    /// Whether it takes a unit of the first level, `REGULAR`.
    pub(crate) const fn regular(&self) -> bool {
        self.levels & 1 != 0
    }

    /// Whether it takes a unit of each level.
    pub(crate) const fn every_level(&self) -> bool {
        self.levels == Self::EVERY_LEVEL
    }

    /// Whether it tests a level or a status, beside its deaths.
    pub(crate) const fn filtered(&self) -> bool {
        !self.every_level() || !self.status.is_empty()
    }

    /// Whether it takes a death of `death` of an object of the first level that holds no status.
    pub(crate) const fn applies_to(&self, death: DeathType) -> bool {
        self.deaths.contains(death) && self.regular() && self.status.required.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zero_hour::format::ini::ini_text::IniText;

    #[test]
    fn a_die_mux_reads_its_deaths_its_levels_and_its_statuses() {
        let text = IniText::of(
            b"DeathTypes = NONE +CRUSHED\nVeterancyLevels = ALL -REGULAR\n\
              ExemptStatus = UNDER_CONSTRUCTION\nFX = x",
        );
        let mut mux = IniDieMux::default();
        assert!(!mux.filtered());
        assert!(mux.applies_to(DeathType::Normal));
        let lines = text.lines();
        let read: Vec<bool> = (lines.iter())
            .map(|at| mux.field(&at.tokens[0].to_ascii_lowercase(), &at).unwrap())
            .collect();
        assert_eq!(read, [true, true, true, false]);
        assert_eq!(mux.levels, 0b1110);
        assert!(!mux.regular());
        assert!(!mux.every_level());
        assert!(mux.filtered());
        assert!(mux.deaths.contains(DeathType::Crushed));
        assert!(!mux.deaths.contains(DeathType::Normal));
        // Of the first level no more, it takes no crush of one.
        assert!(!mux.applies_to(DeathType::Crushed));
        assert_eq!(mux.status.exempt.len(), 1);
    }
}
