use crate::zero_hour::format::ini::error::IniError;
use crate::zero_hour::format::ini::ini_text::IniLine;

/// An object's crush, as `ThingTemplate` starts it: its `CrusherLevel`, what it crushes, 0 when
/// absent; its `CrushableLevel`, what crushes it, 255 when absent, "unable to be crushed by
/// anything"; and whether it has a `SquishCollide`, which any crusher squishes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IniCrush {
    pub(crate) crusher: u8,
    pub(crate) crushable: u8,
    pub(crate) squishes: bool,
}

impl Default for IniCrush {
    fn default() -> Self {
        Self {
            crusher: 0,
            crushable: u8::MAX,
            squishes: false,
        }
    }
}

impl IniCrush {
    /// The levels of a crusher the game's data gives, from 1, a soldier's crusher, to 4, a train
    /// engine's.
    pub(crate) const LEVELS: usize = 4;

    /// Reads `word`'s line `at` when it is one of its levels, a byte as `parseUnsignedByte` reads
    /// it; whether it was. An error for a level past a byte.
    pub(super) fn field(&mut self, word: &str, at: &IniLine<'_>) -> Result<bool, IniError> {
        let level = match word {
            "crusherlevel" => &mut self.crusher,
            "crushablelevel" => &mut self.crushable,
            _ => return Ok(false),
        };
        *level = u8::try_from(at.int()?).map_err(|_| IniError::Range { line: at.number })?;
        Ok(true)
    }

    /// Whether a crusher of `level` crushes or squishes it, as `canCrushOrSquish` tests them: a
    /// level above 0 that passes its crushable level, or any level above 0 of a squish.
    pub(crate) const fn crushed_by(self, level: u8) -> bool {
        level > 0 && (self.squishes || level > self.crushable)
    }

    /// Whether a crusher of any level crushes or squishes it.
    pub(crate) fn crushed(self) -> bool {
        (1..=Self::LEVELS).any(|level| {
            let level = u8::try_from(level).expect("a level is a byte");
            self.crushed_by(level)
        })
    }
}
